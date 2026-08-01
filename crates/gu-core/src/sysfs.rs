//! sysfs access — **an index is never cached.**
//!
//! The `platform-profile-N`, `hwmonN`, `hidrawN`, `cooling_deviceN` and
//! `constraint_N` numbers all move around within a single session (measured
//! twice in one session on 2026-07-30). Every lookup in this module is redone
//! from scratch on every call.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Read a file, dropping trailing whitespace.
pub fn read(path: impl AsRef<Path>) -> io::Result<String> {
    Ok(fs::read_to_string(path)?.trim_end().to_string())
}

/// Read as a number. `None` if the file is missing or is not a number.
pub fn read_i64(path: impl AsRef<Path>) -> Option<i64> {
    read(path).ok()?.split_whitespace().next()?.parse().ok()
}

/// Write. The error is **not swallowed** — the caller sees the errno (`Outcome::Rejected`).
pub fn write(path: impl AsRef<Path>, value: &str) -> io::Result<()> {
    fs::write(path, value.as_bytes())
}

/// In a family of directories, find the member whose `field` file contains `value`.
fn find(pattern: &str, field: &str, value: &str) -> Option<PathBuf> {
    let (root, prefix) = pattern.rsplit_once('/')?;
    let mut candidates: Vec<PathBuf> = fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|g| g.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(prefix))
        })
        .collect();
    candidates.sort();
    candidates
        .into_iter()
        .find(|p| read(p.join(field)).is_ok_and(|v| v == value))
}

/// Resolve the hwmon node **by name**: `asus`, `asus_custom_fan_curve`, `acpi_fan`,
/// `coretemp`, `BAT1`, `ACAD`…
pub fn hwmon(name: &str) -> Option<PathBuf> {
    find("/sys/class/hwmon/hwmon", "name", name)
}

/// Resolve the platform-profile provider by name.
///
/// This machine has **two** providers and the aggregate ACPI node is their
/// intersection:
/// ```text
/// asus-wmi          [quiet balanced performance]
/// SoC Power Slider  [low-power balanced performance]
/// intersection      [balanced performance]      ← quiet is NOT here
/// ```
pub fn platform_profile(name: &str) -> Option<PathBuf> {
    find("/sys/class/platform-profile/platform-profile-", "name", name)
}

/// Resolve a powercap zone. `control_type`: `intel-rapl` | `intel-rapl-mmio`.
pub fn powercap(control_type: &str, zone: &str) -> Option<PathBuf> {
    find(&format!("/sys/class/powercap/{control_type}:"), "name", zone)
}

/// Resolve the constraint index **by name** — `constraint_0` is never hard-coded.
/// `name`: `long_term` | `short_term` | `peak_power`.
pub fn constraint(zone: &Path, name: &str) -> Option<usize> {
    (0..8).find(|i| read(zone.join(format!("constraint_{i}_name"))).is_ok_and(|v| v == name))
}

/// Find a PCI device from its vendor id — the address is **never hard-coded**.
/// On this machine the dGPU is at `02:00.0`; `01:00.0` is the NVMe SSD.
pub fn pci_vendor(vendor: &str) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = fs::read_dir("/sys/bus/pci/devices")
        .ok()?
        .flatten()
        .map(|g| g.path())
        .collect();
    candidates.sort();
    candidates
        .into_iter()
        .find(|p| read(p.join("vendor")).is_ok_and(|v| v == vendor))
}

/// The `asus-nb-wmi` platform node. The `ppt_*` attributes here **exist and are 644**;
/// the `asus-armoury` path that returns ENODEV is a separate thing.
pub fn asus_nb_wmi(attr: &str) -> PathBuf {
    Path::new("/sys/devices/platform/asus-nb-wmi").join(attr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hwmon_found_by_name() {
        // These definitely exist on this machine. If they do not, the hardware
        // changed → the test failing is the correct behavior (§11 regression rule).
        assert!(hwmon("coretemp").is_some(), "no coretemp hwmon");
        assert!(hwmon("asus").is_some(), "no asus hwmon");
    }

    #[test]
    fn asus_wmi_provider_offers_quiet() {
        let n = platform_profile("asus-wmi").expect("no asus-wmi platform-profile");
        let choices = read(n.join("choices")).unwrap();
        assert!(
            choices.contains("quiet"),
            "no quiet on the asus-wmi node: {choices}"
        );
    }

    #[test]
    fn aggregate_acpi_node_has_no_quiet() {
        // Regression test for the intersection rule. If the `hidden_choices` patch
        // lands upstream **this test must fail** — that means goal §K3 has been reached.
        let s = read("/sys/firmware/acpi/platform_profile_choices").unwrap();
        assert!(!s.contains("quiet"), "quiet showed up on the aggregate node: {s}");
    }

    #[test]
    fn rapl_mmio_tree_present() {
        assert!(
            powercap("intel-rapl-mmio", "package-0").is_some(),
            "no intel-rapl-mmio:0 — RAPL writes would go down a single tree"
        );
    }
}
