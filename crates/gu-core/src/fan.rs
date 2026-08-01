//! Fan curve — the `asus_custom_fan_curve` hwmon.
//!
//! There are four measured pitfalls in this area; all four are written into the code:
//!
//! 1. **`pwmN_enable` was documented backwards.** `1` = custom curve ON, `2` = firmware,
//!    `3` = re-read the factory curve + turn off. Measurement 2026-07-31: both were `2`,
//!    so the custom curve was never engaged. Writing `1` took the fan from 2699 to 4465 rpm.
//!
//! 2. **The lattice is `ceil`, not `floor`.** The driver reads with `raw = 255·%/100`
//!    (floor) and writes with `% = 100·raw/255` (floor). A `floor` lattice shifts 95 of
//!    the 101 percent values down on a round trip — that is exactly "the curve walking
//!    downwards". With a `ceil` lattice all 101 are stable.
//!
//! 3. **The read-back verifies nothing.** `fan_curve_show()` reads from the driver's
//!    RAM cache (`data->percents[]`) and never goes to the firmware. The only valid
//!    proof is an **RPM measurement** (`acpi_fan/fan1_input`, threshold 8 RPM, ≥90 s).
//!
//! 4. **Every profile change silently turns the curve off.** At the end of
//!    `throttle_thermal_policy_write()` the kernel sets `custom_fan_curves[*].enabled =
//!    false`. Only something that keeps watch continuously can fix that — that is
//!    `gud`'s reason to exist.
//!
//! Also: the curve values are **profile-dependent**. When the profile changes the driver
//! re-reads that profile's factory curve, so the curve you read depends on which profile
//! it was read under. If it is cached, the profile must be stored alongside it.

use crate::profile::Profile;
use crate::sysfs;
use std::io;
use std::path::{Path, PathBuf};

pub const POINTS: usize = 8;
/// Minimum duty above 70 °C: `(T − 70) × 1.2` percent.
pub const SAFETY_THRESHOLD_C: u8 = 70;
pub const SAFETY_FACTOR: f64 = 1.2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fan {
    Cpu,
    Gpu,
}

impl Fan {
    pub fn index(&self) -> usize {
        match self {
            Fan::Cpu => 1,
            Fan::Gpu => 2,
        }
    }
    pub fn name(&self) -> &'static str {
        match self {
            Fan::Cpu => "cpu",
            Fan::Gpu => "gpu",
        }
    }
}

/// Percent to a raw 0-255 value — **ceil lattice**.
pub fn percent_to_raw(y: u8) -> u8 {
    (((y.min(100) as u16) * 255 + 99) / 100) as u8
}

/// Raw 0-255 to percent — identical to the conversion the driver does (floor).
pub fn raw_to_percent(h: u8) -> u8 {
    ((h as u16) * 100 / 255) as u8
}

/// An eight-point curve. The canonical unit is **percent**; raw pwm is never persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Curve {
    pub temp: [u8; POINTS],
    pub percent: [u8; POINTS],
}

impl Curve {
    /// Apply the safety rule: every point above 70 °C must be at least
    /// `(T − 70) × 1.2` percent.
    ///
    /// ⚠️ This is enforced on the **write path**, not in the interface. G-Helper's
    /// mistake was putting the rule only in the graph drag; a curve arriving over
    /// the CLI/D-Bus stayed unprotected.
    pub fn apply_safety(&mut self) -> bool {
        let mut changed = false;
        for i in 0..POINTS {
            let t = self.temp[i];
            if t > SAFETY_THRESHOLD_C {
                let minimum = (((t - SAFETY_THRESHOLD_C) as f64) * SAFETY_FACTOR).ceil() as u8;
                if self.percent[i] < minimum {
                    self.percent[i] = minimum.min(100);
                    changed = true;
                }
            }
        }
        changed
    }

    /// Are the temperatures increasing, and the percentages non-decreasing.
    ///
    /// The firmware **does not reject** a folded curve, it reads it as nonsense —
    /// so we do the rejecting.
    pub fn validate(&self) -> Result<(), String> {
        for i in 1..POINTS {
            if self.temp[i] < self.temp[i - 1] {
                return Err(format!(
                    "temperatures must increase: point {} ({} °C) < point {} ({} °C)",
                    i + 1,
                    self.temp[i],
                    i,
                    self.temp[i - 1]
                ));
            }
            if self.percent[i] < self.percent[i - 1] {
                return Err(format!(
                    "duty must not decrease: point {} ({}%) < point {} ({}%)",
                    i + 1,
                    self.percent[i],
                    i,
                    self.percent[i - 1]
                ));
            }
        }
        if self.percent.iter().any(|&y| y > 100) {
            return Err("duty cannot exceed 100%".into());
        }
        Ok(())
    }
}

fn hwmon() -> Option<PathBuf> {
    sysfs::hwmon("asus_custom_fan_curve")
}

fn point_path(h: &std::path::Path, fan: Fan, i: usize, field: &str) -> PathBuf {
    h.join(format!("pwm{}_auto_point{}_{field}", fan.index(), i + 1))
}

/// Reads from the driver's **cache** — it does not verify the firmware (pitfall 3).
pub fn read(fan: Fan) -> Option<Curve> {
    let h = hwmon()?;
    let mut e = Curve { temp: [0; POINTS], percent: [0; POINTS] };
    for i in 0..POINTS {
        e.temp[i] = sysfs::read_i64(point_path(&h, fan, i, "temp"))? as u8;
        e.percent[i] = raw_to_percent(sysfs::read_i64(point_path(&h, fan, i, "pwm"))? as u8);
    }
    Some(e)
}

/// `pwmN_enable` — `1` custom curve on, `2` firmware, `3` read the factory curve + off.
pub fn is_enabled(fan: Fan) -> Option<bool> {
    let h = hwmon()?;
    Some(sysfs::read_i64(h.join(format!("pwm{}_enable", fan.index())))? == 1)
}

/// Write the curve and enable it **last**.
///
/// The order matters: writing `enable=1` before all 16 values have landed puts half
/// a curve into service. The error is **not swallowed** — asusctl's `write_to_device()`
/// swallows the last step with `.ok()` and still returns `Ok(())`, exactly the failure
/// `Outcome` exists to catch.
pub fn write(fan: Fan, curve: &Curve) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("no asus_custom_fan_curve hwmon"))?;
    let mut e = curve.clone();
    e.apply_safety();
    e.validate().map_err(io::Error::other)?;

    for i in 0..POINTS {
        sysfs::write(point_path(&h, fan, i, "temp"), &e.temp[i].to_string())?;
        sysfs::write(
            point_path(&h, fan, i, "pwm"),
            &percent_to_raw(e.percent[i]).to_string(),
        )?;
    }
    // LAST.
    sysfs::write(h.join(format!("pwm{}_enable", fan.index())), "1")
}

/// Turn the custom curve off, back to the firmware.
pub fn disable(fan: Fan) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("no asus_custom_fan_curve hwmon"))?;
    sysfs::write(h.join(format!("pwm{}_enable", fan.index())), "2")
}

/// Write only `enable=1` — the curve is already in place and a profile change turned it off.
/// The hot path of `gud`'s watch loop.
pub fn reenable(fan: Fan) -> io::Result<()> {
    let h = hwmon().ok_or_else(|| io::Error::other("no asus_custom_fan_curve hwmon"))?;
    sysfs::write(h.join(format!("pwm{}_enable", fan.index())), "1")
}

// ---------------------------------------------------------------- preset curves
//
// Preset curves, **not** an editor — there are four pitfalls in this area and each
// one silently produces a wrong result. If users complain about the presets, an
// editor follows.

/// The measured **factory** curves — the comparison baseline for the presets.
///
/// `[MEASUREMENT 2026-08-01]` read from the `asus_custom_fan_curve` hwmon while in
/// `pwm1_enable=2` (firmware) state. Real idle RPM (48 °C): cpu 2698, gpu 2300.
pub const FACTORY_QUIET_CPU: ([u8; POINTS], [u8; POINTS]) =
    ([0, 55, 59, 63, 67, 71, 75, 79], [0, 4, 10, 17, 21, 33, 43, 50]);

/// The preset curve for a profile and a fan.
///
/// **Design rule: quieter than the factory at idle.** In the first version the first
/// point of the `Balanced` preset was 10%; the measurement showed 2698 → **3120 rpm**
/// at idle, i.e. the curve was speeding the fan up instead of quieting it. Since the
/// whole project started from "fans spinning at idle", that was a regression.
///
/// The first two points are now **zero** — below 55 °C the fan is quieter than the
/// firmware. The load side is left to the safety rule (`(T−70)×1.2`) and a steep ramp.
pub fn preset(profile: Profile, fan: Fan) -> Curve {
    let temp = match fan {
        Fan::Cpu => [0, 55, 60, 65, 70, 75, 80, 85],
        Fan::Gpu => [0, 50, 55, 60, 65, 70, 75, 80],
    };
    let percent = match profile {
        // Completely silent at idle; once warm it stays under the factory and climbs late.
        Profile::Quiet => [0, 0, 6, 14, 24, 36, 52, 70],
        // Close to the factory but zero at idle.
        Profile::Balanced => [0, 3, 10, 20, 32, 46, 64, 82],
        // Early and hard — keeping the temperature low is the priority.
        Profile::Performance => [0, 18, 32, 48, 62, 76, 90, 100],
    };
    let mut e = Curve { temp, percent };
    e.apply_safety();
    e
}

// ---------------------------------------------------------------- configuration
//
// The curves are no longer baked into the code. `preset()` is only a **starting
// point**; as the user edits, `/etc/gu/curves` wins.
//
// Why /etc: the thing that applies the curve, `gud`, is root and a system service;
// reading the user's home directory (which user?) would be wrong. Writing requires
// root — the GUI calls it via `pkexec`.

/// The curve set the user can select. Three hardware profiles + **Manual**.
///
/// `Manual` is **not** a hardware profile: when it is selected `gud` applies this
/// curve whatever the platform profile is. The equivalent of G-Helper's "Manual" mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurveSet {
    Quiet,
    Balanced,
    Performance,
    Manual,
}

impl CurveSet {
    pub const ALL: [CurveSet; 4] = [
        CurveSet::Quiet,
        CurveSet::Balanced,
        CurveSet::Performance,
        CurveSet::Manual,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            CurveSet::Quiet => "quiet",
            CurveSet::Balanced => "balanced",
            CurveSet::Performance => "performance",
            CurveSet::Manual => "manual",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            CurveSet::Quiet => "Quiet",
            CurveSet::Balanced => "Balanced",
            CurveSet::Performance => "Performance",
            CurveSet::Manual => "Manual",
        }
    }

    pub fn parse(s: &str) -> Option<CurveSet> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quiet" => Some(CurveSet::Quiet),
            "balanced" => Some(CurveSet::Balanced),
            "performance" => Some(CurveSet::Performance),
            "manual" => Some(CurveSet::Manual),
            _ => None,
        }
    }

    /// The matching hardware profile. `Manual` has none — it is profile-independent.
    pub fn profile(&self) -> Option<Profile> {
        match self {
            CurveSet::Quiet => Some(Profile::Quiet),
            CurveSet::Balanced => Some(Profile::Balanced),
            CurveSet::Performance => Some(Profile::Performance),
            CurveSet::Manual => None,
        }
    }

    pub fn from_profile(p: Profile) -> CurveSet {
        match p {
            Profile::Quiet => CurveSet::Quiet,
            Profile::Balanced => CurveSet::Balanced,
            Profile::Performance => CurveSet::Performance,
        }
    }
}

pub const CONFIG_DIR: &str = "/etc/gu";

fn curve_file() -> PathBuf {
    Path::new(CONFIG_DIR).join("curves")
}

fn mode_file() -> PathBuf {
    Path::new(CONFIG_DIR).join("curve-mode")
}

fn lines() -> Vec<(String, String)> {
    std::fs::read_to_string(curve_file())
        .unwrap_or_default()
        .lines()
        .filter(|s| !s.trim_start().starts_with('#'))
        .filter_map(|s| {
            let (a, b) = s.split_once('=')?;
            Some((a.trim().to_string(), b.trim().to_string()))
        })
        .collect()
}

fn parse_array(s: &str) -> Option<[u8; POINTS]> {
    let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == POINTS).then(|| {
        let mut a = [0u8; POINTS];
        a.copy_from_slice(&v);
        a
    })
}

fn format_array(a: &[u8; POINTS]) -> String {
    a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",")
}

/// The curve the user saved; if there is none, `preset()`.
///
/// For `Manual` the default is `Balanced`'s preset curve — starting from an empty
/// curve would stop the fan and be dangerous.
pub fn curve(set: CurveSet, fan: Fan) -> Curve {
    let base = match set.profile() {
        Some(p) => preset(p, fan),
        None => preset(Profile::Balanced, fan),
    };
    let key = |field: &str| format!("{}.{}.{field}", set.name(), fan.name());
    let s = lines();
    let find = |field: &str| {
        s.iter()
            .find(|(a, _)| *a == key(field))
            .and_then(|(_, b)| parse_array(b))
    };
    let mut e = Curve {
        temp: find("temp").unwrap_or(base.temp),
        percent: find("percent").unwrap_or(base.percent),
    };
    // Whatever the user writes, the safety rule holds on the write path.
    e.apply_safety();
    e
}

/// Save the curve. Requires root.
pub fn save_curve(set: CurveSet, fan: Fan, e: &Curve) -> io::Result<()> {
    e.validate().map_err(io::Error::other)?;
    std::fs::create_dir_all(CONFIG_DIR)?;
    let mut all = lines();
    for (field, value) in [
        ("temp", format_array(&e.temp)),
        ("percent", format_array(&e.percent)),
    ] {
        let key = format!("{}.{}.{field}", set.name(), fan.name());
        match all.iter_mut().find(|(a, _)| *a == key) {
            Some(g) => g.1 = value,
            None => all.push((key, value)),
        }
    }
    let text: String = std::iter::once(
        "# gu fan curves — edited by `gu fan` or the GUI.\n\
         # <set>.<fan>.temp    = 8 temperatures (°C, increasing)\n\
         # <set>.<fan>.percent = 8 duties (%, non-decreasing)\n\
         # set: quiet | balanced | performance | manual\n\
         # fan: cpu | gpu\n\
         # Above 70 °C the (T-70)*1.2 minimum duty rule is enforced on the write path.\n"
            .to_string(),
    )
    .chain(all.iter().map(|(a, b)| format!("{a}={b}\n")))
    .collect();
    std::fs::write(curve_file(), text)
}

pub fn delete_curve(set: CurveSet, fan: Fan) -> io::Result<()> {
    let prefix = format!("{}.{}.", set.name(), fan.name());
    let remaining: Vec<(String, String)> =
        lines().into_iter().filter(|(a, _)| !a.starts_with(&prefix)).collect();
    let text: String = remaining.iter().map(|(a, b)| format!("{a}={b}\n")).collect();
    std::fs::write(curve_file(), text)
}

/// Is manual mode on — if so `gud` applies the Manual curve regardless of the profile.
pub fn is_manual() -> bool {
    std::fs::read_to_string(mode_file())
        .map(|s| s.trim() == "manual")
        .unwrap_or(false)
}

pub fn set_manual(on: bool) -> io::Result<()> {
    std::fs::create_dir_all(CONFIG_DIR)?;
    std::fs::write(mode_file(), if on { "manual\n" } else { "auto\n" })
}

/// The set `gud` will apply: Manual if manual mode is on, otherwise the profile's.
pub fn active_set(p: Option<Profile>) -> CurveSet {
    if is_manual() {
        CurveSet::Manual
    } else {
        p.map(CurveSet::from_profile).unwrap_or(CurveSet::Balanced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceil_lattice_is_stable_on_round_trip() {
        // The floor lattice broke 95 of the 101 values; ceil must break none.
        let broken: Vec<u8> = (0..=100).filter(|&y| raw_to_percent(percent_to_raw(y)) != y).collect();
        assert!(broken.is_empty(), "percentages broken by the ceil lattice: {broken:?}");
    }

    #[test]
    fn floor_lattice_really_does_break_things() {
        // Proof of why the old rule was wrong — the test of the claim in the document.
        let floor = |y: u8| ((y as u16 * 255) / 100) as u8;
        let broken = (0..=100u8).filter(|&y| raw_to_percent(floor(y)) != y).count();
        assert!(broken > 90, "the floor lattice should have broken more than 90 values, it broke {broken}");
    }

    #[test]
    fn safety_rule_on_the_write_path() {
        let mut e = Curve {
            temp: [0, 55, 60, 65, 70, 75, 80, 85],
            percent: [0, 0, 0, 0, 0, 0, 0, 0],
        };
        assert!(e.apply_safety());
        // 70 °C and below is free.
        assert_eq!(e.percent[4], 0, "70 °C is exactly at the threshold, it must not be clamped");
        // 75 → (75-70)*1.2 = 6
        assert_eq!(e.percent[5], 6);
        // 85 → (85-70)*1.2 = 18
        assert_eq!(e.percent[7], 18);
    }

    #[test]
    fn folded_curve_is_rejected() {
        let e = Curve {
            temp: [0, 55, 50, 65, 70, 75, 80, 85],
            percent: [0, 10, 20, 30, 40, 50, 60, 70],
        };
        assert!(e.validate().is_err(), "a decreasing temperature should have been rejected");

        let e = Curve {
            temp: [0, 55, 60, 65, 70, 75, 80, 85],
            percent: [0, 10, 5, 30, 40, 50, 60, 70],
        };
        assert!(e.validate().is_err(), "a decreasing duty should have been rejected");
    }

    #[test]
    fn preset_curves_are_valid() {
        for p in Profile::ALL {
            for f in [Fan::Cpu, Fan::Gpu] {
                let e = preset(p, f);
                assert!(e.validate().is_ok(), "{p:?}/{f:?}: {:?}", e.validate());
            }
        }
    }

    #[test]
    fn preset_curves_obey_the_safety_rule() {
        for p in Profile::ALL {
            let mut e = preset(p, Fan::Cpu);
            assert!(
                !e.apply_safety(),
                "the {p:?} preset curve violates the safety rule"
            );
        }
    }

    #[test]
    fn quieter_than_the_factory_at_idle() {
        // Regression test: in the first version Balanced's first point was 10% and the
        // idle fan went from 2698 UP to 3120 rpm. Since the project started from "fans
        // spinning at idle", that is unacceptable.
        let (factory_t, factory_p) = FACTORY_QUIET_CPU;
        for p in [Profile::Quiet, Profile::Balanced] {
            let e = preset(p, Fan::Cpu);
            assert_eq!(e.percent[0], 0, "{p:?}: duty at idle (temp 0) must be zero");
            // Around 55 °C it must not go above the factory.
            let factory55 = factory_p[factory_t.iter().position(|&t| t >= 55).unwrap()];
            assert!(
                e.percent[1] <= factory55,
                "{p:?}: {}% at 55 °C > factory {factory55}%",
                e.percent[1]
            );
        }
    }

    #[test]
    fn quiet_is_calmer_than_performance() {
        // ⚠️ Widen to u32: the performance total is 426, it overflows u8 and the test
        // was silently giving a wrong result.
        let sum = |e: &Curve| e.percent.iter().map(|&y| y as u32).sum::<u32>();
        let s = sum(&preset(Profile::Quiet, Fan::Cpu));
        let d = sum(&preset(Profile::Balanced, Fan::Cpu));
        let p = sum(&preset(Profile::Performance, Fan::Cpu));
        assert!(s < d, "quiet ({s}) must be calmer than balanced ({d})");
        assert!(d < p, "balanced ({d}) must be calmer than performance ({p})");
    }
}
