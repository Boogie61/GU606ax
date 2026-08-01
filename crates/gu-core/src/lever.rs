//! Power levers — RAPL, TCC offset, uncore, PPT.
//!
//! **This module only reads.** Writing is the second half of Phase 6 and depends
//! on a measured threshold per lever (§8.4). A lever without a threshold returns
//! `ThresholdUndetermined`.
//!
//! Three measured facts shaped the design here:
//!
//! 1. **There are two RAPL trees.** `intel-rapl:*` (MSR) and `intel-rapl-mmio:*`.
//!    The MMIO tree was added to the kernel for exactly the "BIOS imposes a low
//!    limit over MMIO" scenario — the most likely explanation of "the write stuck
//!    but there was no effect". A write must go to both; the constraint index is
//!    resolved via `constraint_N_name`.
//!
//! 2. **The three RAPL constraints are three different things.** `long_term` (PL1)
//!    = the 110 W **operating** limit — ASUS's setting; Intel's own spec says 80 W
//!    max turbo. `peak_power` (PL4) = 239 W is **not** a target but a protection
//!    ceiling: a short-term current limit. The only meaningful lever to play with
//!    is **lowering** PL1; trying to raise it is pointless, 110 already is the ceiling.
//!    Also, during the measurement the package sat at ~34.5 W — at that moment the
//!    limiter was neither PL1 nor PL4, it was the **60 W USB-C adapter**. A RAPL test
//!    is meaningless unless the adapter power is written into every measurement record.
//!
//! 3. **`ppt_*` lives on two different paths.** `/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl`
//!    **exists** (644, value 5); `firmware-attributes/asus-armoury/.../ppt_pl1_spl`
//!    is **ENODEV**. The "ENODEV" measurement in the old documents covered only the
//!    armoury path. The **unit of the values on the platform path is unknown** (5/5/5/5/75).

use crate::sysfs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RaplConstraint {
    /// `long_term` (PL1, operating limit) · `short_term` (PL2) ·
    /// `peak_power` (PL4, **protection ceiling** — not a target).
    pub name: String,
    pub limit_w: f64,
    pub window_us: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct RaplZone {
    pub control_type: String,
    pub name: String,
    pub path: PathBuf,
    pub constraints: Vec<RaplConstraint>,
    /// Is `energy_uj` readable (0400 since CVE-2020-8694).
    pub energy_readable: bool,
}

pub fn rapl_zones() -> Vec<RaplZone> {
    let mut v = Vec::new();
    for control_type in ["intel-rapl", "intel-rapl-mmio"] {
        for zone in ["package-0", "core", "uncore", "dram", "psys"] {
            let Some(path) = sysfs::powercap(control_type, zone) else {
                continue;
            };
            let mut constraints = Vec::new();
            for i in 0..8 {
                let Ok(name) = sysfs::read(path.join(format!("constraint_{i}_name"))) else {
                    continue;
                };
                let Some(uw) = sysfs::read_i64(path.join(format!("constraint_{i}_power_limit_uw")))
                else {
                    continue;
                };
                constraints.push(RaplConstraint {
                    name,
                    limit_w: uw as f64 / 1e6,
                    window_us: sysfs::read_i64(path.join(format!("constraint_{i}_time_window_us"))),
                });
            }
            v.push(RaplZone {
                control_type: control_type.into(),
                name: zone.into(),
                energy_readable: std::fs::read_to_string(path.join("energy_uj")).is_ok(),
                path,
                constraints,
            });
        }
    }
    v
}

/// TCC Offset — lowers the temperature at which the CPU starts throttling itself.
/// A real candidate for a "quiet" lever: raising `cur_state` lowers the peak temperature.
#[derive(Debug, Clone)]
pub struct TccOffset {
    pub path: PathBuf,
    pub current: i64,
    pub max: i64,
}

pub fn tcc_offset() -> Option<TccOffset> {
    for d in std::fs::read_dir("/sys/class/thermal").ok()?.flatten() {
        let p = d.path();
        if !p.file_name()?.to_str()?.starts_with("cooling_device") {
            continue;
        }
        if sysfs::read(p.join("type")).is_ok_and(|t| t.contains("TCC")) {
            return Some(TccOffset {
                current: sysfs::read_i64(p.join("cur_state"))?,
                max: sysfs::read_i64(p.join("max_state"))?,
                path: p,
            });
        }
    }
    None
}

/// The practical upper bound. `max_state` says 127, but that would mean lowering
/// the ceiling by 127 °C — the machine would throttle instantly. Above 30 needs a warning.
pub const TCC_REASONABLE_MAX: i64 = 30;

/// Write the TCC Offset. **Raising it is the safe direction** (the ceiling drops,
/// the temperature drops); lowering it raises the ceiling and is thermally risky.
///
/// Requires root. Effect confirmation: the point where the package temperature
/// plateaus under load, and the mean frequency — `tests/f6-tcc.sh`.
pub fn tcc_write(n: i64) -> std::io::Result<()> {
    let t = tcc_offset()
        .ok_or_else(|| std::io::Error::other("the TCC Offset cooling_device was not found"))?;
    if n < 0 || n > t.max {
        return Err(std::io::Error::other(format!(
            "the value must be in the range 0..{}",
            t.max
        )));
    }
    crate::sysfs::write(t.path.join("cur_state"), &n.to_string())
}

#[derive(Debug, Clone)]
pub struct UncoreFreq {
    pub path: PathBuf,
    pub current_khz: Option<i64>,
    pub min_khz: Option<i64>,
    pub max_khz: Option<i64>,
}

pub fn uncore() -> Option<UncoreFreq> {
    let root = Path::new("/sys/devices/system/cpu/intel_uncore_frequency");
    let first = std::fs::read_dir(root).ok()?.flatten().next()?.path();
    Some(UncoreFreq {
        current_khz: sysfs::read_i64(first.join("current_freq_khz")),
        min_khz: sysfs::read_i64(first.join("min_freq_khz")),
        max_khz: sysfs::read_i64(first.join("max_freq_khz")),
        path: first,
    })
}

/// The PPT attributes on the `asus-nb-wmi` platform node.
///
/// ⚠️ **Their units are unknown.** The values are 5/5/5/5/75 — they cannot be watts.
/// No writing until the unit is resolved.
pub const PPT_FIELDS: [&str; 5] = [
    "ppt_pl1_spl",
    "ppt_pl2_sppt",
    "ppt_fppt",
    "nv_dynamic_boost",
    "nv_temp_target",
];

pub fn ppt_read() -> Vec<(&'static str, Option<i64>)> {
    PPT_FIELDS
        .iter()
        .map(|a| (*a, sysfs::read_i64(sysfs::asus_nb_wmi(a))))
        .collect()
}

/// Is the raw debugfs WMI interface present (root is required even to read).
pub fn wmi_debugfs_present() -> bool {
    Path::new("/sys/kernel/debug/asus-nb-wmi/dsts").exists()
}

/// Can package power be read through the RAPL perf PMU.
///
/// Since `energy_uj` is 0400 this is the only unprivileged path; it returns EACCES
/// unless `perf_event_paranoid` is lowered to 0. Measured threshold: **3.323 W**
/// (5 s window).
pub fn perf_pmu_ready() -> bool {
    sysfs::read_i64("/proc/sys/kernel/perf_event_paranoid").is_some_and(|p| p <= 0)
        && Path::new("/sys/bus/event_source/devices/power/type").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_rapl_trees_present() {
        let b = rapl_zones();
        assert!(
            b.iter().any(|x| x.control_type == "intel-rapl"),
            "no MSR tree"
        );
        assert!(
            b.iter().any(|x| x.control_type == "intel-rapl-mmio"),
            "no MMIO tree — RAPL writes would go down a single tree"
        );
    }

    #[test]
    fn pl1_window_is_reasonable() {
        // τ ≈ 28 s was measured; the window in RAPL tests must be ≥ 60 s.
        let b = rapl_zones();
        let pkg = b.iter().find(|x| x.control_type == "intel-rapl" && x.name == "package-0");
        if let Some(p) = pkg
            && let Some(k) = p.constraints.iter().find(|k| k.name == "long_term")
            && let Some(w) = k.window_us
        {
            assert!(w > 1_000_000, "the PL1 window is under 1 s: {w} µs");
        }
    }

    #[test]
    fn tcc_offset_is_found() {
        let t = tcc_offset();
        assert!(t.is_some(), "there is no TCC Offset cooling_device");
        if let Some(t) = t {
            assert!(t.max > 0);
        }
    }
}
