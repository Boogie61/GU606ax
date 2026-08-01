//! The platform profile — reading, writing and **effect confirmation**.
//!
//! Three measured rules define this module:
//!
//! 1. **Quiet cannot be reached through the aggregate ACPI node.** That node is the
//!    intersection of two providers (`asus-wmi` + `SoC Power Slider`) and `quiet`
//!    is not in the intersection. The write path is ppd, the confirmation path is
//!    `throttle_thermal_policy`.
//! 2. **The return value of a write is not proof.** The confirmation is the `ttp` read-back.
//! 3. **A write can be corrupted after it sticks** — asusd watches the profile node
//!    and, if `platform_profile_linked_epp` is on, re-applies EPP from its own
//!    mapping. That is why a second read-back is done after the write.

use crate::outcome::{Effect, MeasurementBlocker, Outcome};
use crate::ppd::Ppd;
use crate::sysfs;
use std::fmt;
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Quiet,
    Balanced,
    Performance,
}

impl Profile {
    pub const ALL: [Profile; 3] = [Profile::Quiet, Profile::Balanced, Profile::Performance];

    pub fn parse(s: &str) -> Option<Profile> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quiet" | "power-saver" | "low-power" => Some(Profile::Quiet),
            "balanced" => Some(Profile::Balanced),
            "performance" | "turbo" => Some(Profile::Performance),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Profile::Quiet => "quiet",
            Profile::Balanced => "balanced",
            Profile::Performance => "performance",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Profile::Quiet => "Quiet",
            Profile::Balanced => "Balanced",
            Profile::Performance => "Performance",
        }
    }

    /// The ppd equivalent. The ASUS-specific Quiet is mapped **underneath** ppd's
    /// `power-saver` — not as a fourth profile (GNOME's three-profile lattice).
    pub fn ppd_name(&self) -> &'static str {
        match self {
            Profile::Quiet => "power-saver",
            Profile::Balanced => "balanced",
            Profile::Performance => "performance",
        }
    }

    /// The expected value in `throttle_thermal_policy` — **this is the proof of effect**.
    /// Measured: quiet=2, balanced=0, performance=1.
    pub fn expected_ttp(&self) -> i64 {
        match self {
            Profile::Balanced => 0,
            Profile::Performance => 1,
            Profile::Quiet => 2,
        }
    }

    pub fn next(&self) -> Profile {
        match self {
            Profile::Quiet => Profile::Balanced,
            Profile::Balanced => Profile::Performance,
            Profile::Performance => Profile::Quiet,
        }
    }
}

impl fmt::Display for Profile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// `throttle_thermal_policy` — the single source of effect confirmation.
pub fn ttp() -> Option<i64> {
    sysfs::read_i64(sysfs::asus_nb_wmi("throttle_thermal_policy"))
}

/// The profile read from the `asus-wmi` provider node (**not** the aggregate node).
pub fn read_sysfs() -> Option<Profile> {
    let n = sysfs::platform_profile("asus-wmi")?;
    Profile::parse(&sysfs::read(n.join("profile")).ok()?)
}

/// The profile derived from `ttp` — what the driver actually applied.
pub fn active() -> Option<Profile> {
    match ttp()? {
        0 => Some(Profile::Balanced),
        1 => Some(Profile::Performance),
        2 => Some(Profile::Quiet),
        _ => None,
    }
}

/// Apply the profile through ppd and **verify its effect**.
///
/// It accounts for two measured behaviors:
///
/// * **Two-step power-saver.** Asking for `power-saver` directly from `performance`
///   makes ppd cancel the transition and fall back to `balanced`; asked from
///   `balanced` it sticks. So `balanced` is written first.
/// * **Late corruption.** After the write sticks another daemon can overwrite it;
///   a second read-back is done after `wait_ms`.
pub fn apply(target: Profile, wait_ms: u64) -> Outcome {
    let ppd = match Ppd::connect() {
        Ok(p) => p,
        Err(_) => {
            return Outcome::WrittenEffectUnmeasurable(MeasurementBlocker::PreconditionUnmet(
                "power-profiles-daemon is not on D-Bus".into(),
            ));
        }
    };

    let previous = active();

    // Two-step transition — only when needed.
    if target == Profile::Quiet && previous == Some(Profile::Performance) {
        let _ = ppd.set(Profile::Balanced.ppd_name());
        sleep(Duration::from_millis(120));
    }

    if let Err(e) = ppd.set(target.ppd_name()) {
        return Outcome::Rejected(dbus_errno(&e));
    }

    // EFFECT confirmation — **polling, not a single sample.**
    //
    // Measured 2026-08-01: the same transition (performance → quiet) did not stick
    // within 150 ms on one attempt and did on the next. The reason is that the path
    // is asynchronous: ppd accepts `power-saver` immediately, but the `asus-ppd-izle`
    // bridge that writes `quiet` to the asus-wmi node waits for a D-Bus signal.
    // A fixed sleep loses that race.
    let Some(t) = wait_ttp(target.expected_ttp(), 1500) else {
        return Outcome::WrittenEffectUnmeasurable(MeasurementBlocker::NoInstrument(
            "could not read throttle_thermal_policy",
        ));
    };

    let effect = Effect::instant("ttp", target.expected_ttp() as f64, t as f64);
    if t != target.expected_ttp() {
        return Outcome::WrittenNoEffect(effect);
    }

    // Late-corruption check (the time dimension of pitfall 3b).
    if wait_ms > 0 {
        sleep(Duration::from_millis(wait_ms));
        if let Some(t2) = ttp()
            && t2 != target.expected_ttp()
        {
            return Outcome::Reverted {
                culprit: culprit_guess(),
                found: format!("ttp={t2}"),
            };
        }
    }

    Outcome::Applied(effect)
}

/// Poll `ttp` until it reaches the target; if it does not, return the **last read** value.
///
/// Early exit: it returns the moment the target is reached, so there is no delay on
/// the fast path.
fn wait_ttp(target: i64, max_ms: u64) -> Option<i64> {
    const STEP_MS: u64 = 40;
    let mut elapsed = 0;
    loop {
        let t = ttp()?;
        if t == target || elapsed >= max_ms {
            return Some(t);
        }
        sleep(Duration::from_millis(STEP_MS));
        elapsed += STEP_MS;
    }
}

/// A **named guess** at who might have overwritten the setting.
/// Precise culprit detection becomes possible in Phase 4 (while `gud` keeps watch).
fn culprit_guess() -> String {
    let mut candidates = Vec::new();
    for (unit, name) in [
        ("asusd.service", "asusd"),
        ("power-profiles-daemon.service", "ppd"),
        ("asus-ppd-izle.service", "asus-ppd-izle"),
    ] {
        if std::process::Command::new("systemctl")
            .args(["is-active", "--quiet", unit])
            .status()
            .is_ok_and(|s| s.success())
        {
            candidates.push(name);
        }
    }
    if candidates.is_empty() {
        "unknown".into()
    } else {
        candidates.join(" | ")
    }
}

fn dbus_errno(e: &zbus::Error) -> i32 {
    let s = e.to_string();
    if s.contains("not supported") || s.contains("NotSupported") {
        95
    } else if s.contains("AccessDenied") || s.contains("not permitted") {
        13
    } else if s.contains("No such device") {
        19
    } else {
        22
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ttp_mapping_is_not_asymmetric() {
        // Even though the read and write enums differ, our ttp mapping is one-way
        // and measured: quiet=2, balanced=0, performance=1.
        assert_eq!(Profile::Quiet.expected_ttp(), 2);
        assert_eq!(Profile::Balanced.expected_ttp(), 0);
        assert_eq!(Profile::Performance.expected_ttp(), 1);
    }

    #[test]
    fn cycle_closes_in_three_steps() {
        let mut p = Profile::Quiet;
        for _ in 0..3 {
            p = p.next();
        }
        assert_eq!(p, Profile::Quiet);
    }

    #[test]
    fn quiet_is_power_saver_on_ppd() {
        assert_eq!(Profile::Quiet.ppd_name(), "power-saver");
    }

    #[test]
    fn active_profile_is_readable() {
        assert!(active().is_some(), "could not read ttp — is asus-nb-wmi missing?");
    }
}
