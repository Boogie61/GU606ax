//! Telemetry — all of it from hwmon. **asusd offers zero telemetry.**
//!
//! Two measured rules:
//!
//! * **Read the fan from `acpi_fan`.** The `asus` hwmon masks the WMI value with
//!   0xffff and multiplies it by 100: in 375/375 samples `asus = floor(acpi/100)·100`.
//!   The noise floor is 6.7 RPM on acpi and ≥28.9 RPM on asus. For the GPU fan
//!   `asus` is mandatory.
//! * **There is NO dGPU temperature.** There is no nvidia sensor in hwmon; NVML has
//!   one, but reading it wakes the card and the card is suspended ~92% of the time.
//!   Never poll it quietly.

use crate::sysfs;

#[derive(Debug, Clone, Default)]
pub struct Telemetry {
    /// Package temperature (°C) — `coretemp/temp1_input`.
    pub pkg_temp: Option<f64>,
    /// CPU fan (RPM) — `acpi_fan`, 100× resolution.
    pub cpu_fan: Option<i64>,
    /// GPU fan (RPM) — only present on the `asus` hwmon.
    pub gpu_fan: Option<i64>,
    /// Battery power (W). Positive = discharge.
    pub battery_watt: Option<f64>,
    /// Battery charge (%).
    pub battery_percent: Option<i64>,
    /// Battery health (%) — `charge_full / charge_full_design`.
    pub battery_health: Option<f64>,
    /// Charge limit (%). Measured: every value between 60 and 100 sticks, no lattice.
    pub charge_limit: Option<i64>,
    /// dGPU runtime status — read **without waking** the card.
    pub dgpu_status: Option<String>,
}

impl Telemetry {
    pub fn collect() -> Telemetry {
        let mut t = Telemetry::default();

        if let Some(c) = sysfs::hwmon("coretemp") {
            t.pkg_temp = sysfs::read_i64(c.join("temp1_input")).map(|v| v as f64 / 1000.0);
        }

        // CPU fan: acpi_fan first (higher resolution), fall back to asus.
        t.cpu_fan = sysfs::hwmon("acpi_fan")
            .and_then(|f| sysfs::read_i64(f.join("fan1_input")))
            .or_else(|| sysfs::hwmon("asus").and_then(|a| sysfs::read_i64(a.join("fan1_input"))));

        // The GPU fan is only on the asus hwmon.
        t.gpu_fan = sysfs::hwmon("asus").and_then(|a| sysfs::read_i64(a.join("fan2_input")));

        let bat = std::path::Path::new("/sys/class/power_supply/BAT1");
        if bat.exists() {
            // charge_* (µAh) is used, NOT energy_*.
            let i = sysfs::read_i64(bat.join("current_now"));
            let v = sysfs::read_i64(bat.join("voltage_now"));
            if let (Some(i), Some(v)) = (i, v) {
                t.battery_watt = Some((i as f64) * (v as f64) / 1e12);
            }
            t.battery_percent = sysfs::read_i64(bat.join("capacity"));
            let full = sysfs::read_i64(bat.join("charge_full"));
            let design = sysfs::read_i64(bat.join("charge_full_design"));
            if let (Some(f), Some(d)) = (full, design)
                && d > 0
            {
                t.battery_health = Some(100.0 * f as f64 / d as f64);
            }
            t.charge_limit = sysfs::read_i64(bat.join("charge_control_end_threshold"));
        }

        // dGPU: runtime_status only. nvidia-smi/NVML wakes the card.
        t.dgpu_status = sysfs::pci_vendor("0x10de")
            .and_then(|p| sysfs::read(p.join("power/runtime_status")).ok());

        t
    }
}

/// Is the custom fan curve engaged.
///
/// ⚠️ The semantics were **documented backwards**: `1` = custom curve ON, `2` =
/// firmware, `3` = re-read the factory curve + turn off. Measurement 2026-07-31:
/// both were `2`, so the custom curve was never engaged at all. Writing `1` took
/// the fan from 2699 to 4465 RPM.
pub fn custom_curve_on() -> Option<bool> {
    let h = sysfs::hwmon("asus_custom_fan_curve")?;
    Some(sysfs::read_i64(h.join("pwm1_enable"))? == 1)
}

/// EPP — asusd does not expose it, so it is read straight from sysfs.
pub fn epp() -> Option<String> {
    sysfs::read("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telemetry_basic_fields_are_populated() {
        let t = Telemetry::collect();
        assert!(t.pkg_temp.is_some(), "could not read the package temperature");
        assert!(t.cpu_fan.is_some(), "could not read the CPU fan");
        assert!(t.battery_percent.is_some(), "could not read the battery");
    }

    #[test]
    fn dgpu_temperature_absent_from_hwmon() {
        // Verified along three independent paths; pinned here as a regression.
        // If nvidia ever opens a hwmon this test must fail and the strategy updated.
        let found = (0..32).any(|i| {
            sysfs::read(format!("/sys/class/hwmon/hwmon{i}/name"))
                .is_ok_and(|n| n.contains("nvidia") || n.contains("gpu"))
        });
        assert!(!found, "an nvidia hwmon appeared — the §Phase 5 dGPU rule needs review");
    }
}
