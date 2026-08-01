//! Power source — **three-state**.
//!
//! A two-state (AC / battery) model gets this machine wrong. Measurement, 2026-07-31:
//! ```text
//! ACAD                        type=Mains  online=1   ← claims "plugged in"
//! ucsi-source-psy-USBC000:001 type=USB    online=1   ← the real source: 20 V × 3 A = 60 W
//! ```
//! The machine was **on the turbo profile with the fans spinning** at that moment.
//! On a 60 W source turbo is both meaningless and not charging the battery
//! ("Not charging", 81%).
//!
//! Also critical for the measurement harness: under load the package power fell
//! from 43.9 W to 34.9 W while sysfs reported PL1 at 110 W. The limiter was not
//! PL1, it was the adapter.

use crate::sysfs;
use std::fmt;
use std::path::Path;

/// USB-C PD sources under 100 W count as "weak": this machine's real adapter is
/// a barrel/240 W class one, while USB-C PD can supply at most 100 W.
pub const WEAK_THRESHOLD_W: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub enum PowerSource {
    /// The real adapter: Mains present, no USB-C PD or ≥ 100 W.
    AcStrong { watt: Option<f64> },
    /// Mains appears present but there is a weak USB-C PD source behind it.
    AcWeak { watt: f64 },
    Battery,
}

impl PowerSource {
    pub fn detect() -> Self {
        Self::detect_from_root(Path::new("/sys/class/power_supply"))
    }

    /// The root path is injectable so this can be tested against a fake tree.
    pub fn detect_from_root(root: &Path) -> Self {
        let mains = mains_online(root);
        let pd = usb_pd_watt(root);

        match (mains, pd) {
            (false, _) => PowerSource::Battery,
            (true, Some(w)) if w < WEAK_THRESHOLD_W => PowerSource::AcWeak { watt: w },
            (true, w) => PowerSource::AcStrong { watt: w },
        }
    }

    pub fn is_ac(&self) -> bool {
        !matches!(self, PowerSource::Battery)
    }

    /// Is the turbo profile allowed on this source?
    ///
    /// The single rule that closes the live bug in §0: no `performance` on 60 W USB-C.
    pub fn turbo_allowed(&self) -> bool {
        matches!(self, PowerSource::AcStrong { .. })
    }

    /// The per-source remembered-profile key (the `performance_ac_strong` pattern).
    pub fn key(&self) -> &'static str {
        match self {
            PowerSource::AcStrong { .. } => "ac_strong",
            PowerSource::AcWeak { .. } => "ac_weak",
            PowerSource::Battery => "battery",
        }
    }
}

impl fmt::Display for PowerSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PowerSource::AcStrong { watt: Some(w) } => write!(f, "AC strong ({w:.0} W)"),
            PowerSource::AcStrong { watt: None } => write!(f, "AC strong (adapter)"),
            PowerSource::AcWeak { watt } => write!(f, "AC WEAK ({watt:.0} W USB-C)"),
            PowerSource::Battery => write!(f, "battery"),
        }
    }
}

/// Is there a source with `type=Mains` **and** `online=1`.
///
/// Looking at `online` alone is not enough: `ucsi-source-psy-*` also reports
/// `online=1`, and you would switch profiles whenever a USB-C device is plugged in.
fn mains_online(root: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(root) else {
        return false;
    };
    entries.flatten().any(|g| {
        let p = g.path();
        sysfs::read(p.join("type")).is_ok_and(|t| t == "Mains")
            && sysfs::read_i64(p.join("online")) == Some(1)
    })
}

/// Power of the strongest connected USB-C PD source (W).
fn usb_pd_watt(root: &Path) -> Option<f64> {
    let entries = std::fs::read_dir(root).ok()?;
    entries
        .flatten()
        .map(|g| g.path())
        .filter(|p| {
            sysfs::read(p.join("type")).is_ok_and(|t| t == "USB")
                && sysfs::read_i64(p.join("online")) == Some(1)
        })
        .filter_map(|p| {
            let v = sysfs::read_i64(p.join("voltage_now"))?;
            let i = sysfs::read_i64(p.join("current_max"))
                .or_else(|| sysfs::read_i64(p.join("current_now")))?;
            let w = (v as f64) * (i as f64) / 1e12;
            (w > 0.0).then_some(w)
        })
        .max_by(|a, b| a.total_cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_does_not_panic() {
        let k = PowerSource::detect();
        // On battery turbo must not be allowed; this holds in every case.
        if matches!(k, PowerSource::Battery) {
            assert!(!k.turbo_allowed());
        }
    }

    #[test]
    fn weak_ac_does_not_allow_turbo() {
        let k = PowerSource::AcWeak { watt: 60.0 };
        assert!(k.is_ac(), "weak AC is still AC");
        assert!(!k.turbo_allowed(), "turbo must not be allowed at 60 W");
    }

    #[test]
    fn strong_ac_allows_turbo() {
        assert!(PowerSource::AcStrong { watt: None }.turbo_allowed());
        assert!(PowerSource::AcStrong { watt: Some(240.0) }.turbo_allowed());
    }
}
