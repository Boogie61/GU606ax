//! Telemetri — hepsi hwmon'dan. **asusd sıfır telemetri sunuyor.**
//!
//! Ölçülmüş iki kural:
//!
//! * **Fan `acpi_fan`'dan okunur.** `asus` hwmon'u WMI değerini 0xffff maskeleyip
//!   100 ile çarpıyor: 375/375 örnekte `asus = floor(acpi/100)·100`. Gürültü
//!   tabanı acpi'de 6,7 RPM, asus'ta ≥28,9 RPM. GPU fanı için `asus` zorunlu.
//! * **dGPU sıcaklığı YOK.** hwmon'da nvidia sensörü yok; NVML'de var ama okuma
//!   kartı uyandırır ve kart sürenin ~%92'si askıda. Sessiz yoklama asla.

use crate::sysfs;

#[derive(Debug, Clone, Default)]
pub struct Telemetri {
    /// Paket sıcaklığı (°C) — `coretemp/temp1_input`.
    pub pkg_temp: Option<f64>,
    /// CPU fanı (RPM) — `acpi_fan`, 100 kat çözünürlük.
    pub cpu_fan: Option<i64>,
    /// GPU fanı (RPM) — yalnız `asus` hwmon'unda var.
    pub gpu_fan: Option<i64>,
    /// Pil gücü (W). Pozitif = deşarj.
    pub pil_watt: Option<f64>,
    /// Pil doluluğu (%).
    pub pil_yuzde: Option<i64>,
    /// Pil sağlığı (%) — `charge_full / charge_full_design`.
    pub pil_saglik: Option<f64>,
    /// Şarj eşiği (%). Ölçüldü: 60–100 arası her değer tutuyor, kafes yok.
    pub sarj_siniri: Option<i64>,
    /// dGPU çalışma durumu — kartı **uyandırmadan** okunur.
    pub dgpu_durum: Option<String>,
}

impl Telemetri {
    pub fn topla() -> Telemetri {
        let mut t = Telemetri::default();

        if let Some(c) = sysfs::hwmon("coretemp") {
            t.pkg_temp = sysfs::oku_i64(c.join("temp1_input")).map(|v| v as f64 / 1000.0);
        }

        // CPU fanı: önce acpi_fan (yüksek çözünürlük), yoksa asus'a düş.
        t.cpu_fan = sysfs::hwmon("acpi_fan")
            .and_then(|f| sysfs::oku_i64(f.join("fan1_input")))
            .or_else(|| sysfs::hwmon("asus").and_then(|a| sysfs::oku_i64(a.join("fan1_input"))));

        // GPU fanı yalnız asus hwmon'unda.
        t.gpu_fan = sysfs::hwmon("asus").and_then(|a| sysfs::oku_i64(a.join("fan2_input")));

        let bat = std::path::Path::new("/sys/class/power_supply/BAT1");
        if bat.exists() {
            // charge_* (µAh) kullanılıyor, energy_* DEĞİL.
            let i = sysfs::oku_i64(bat.join("current_now"));
            let v = sysfs::oku_i64(bat.join("voltage_now"));
            if let (Some(i), Some(v)) = (i, v) {
                t.pil_watt = Some((i as f64) * (v as f64) / 1e12);
            }
            t.pil_yuzde = sysfs::oku_i64(bat.join("capacity"));
            let full = sysfs::oku_i64(bat.join("charge_full"));
            let design = sysfs::oku_i64(bat.join("charge_full_design"));
            if let (Some(f), Some(d)) = (full, design)
                && d > 0
            {
                t.pil_saglik = Some(100.0 * f as f64 / d as f64);
            }
            t.sarj_siniri = sysfs::oku_i64(bat.join("charge_control_end_threshold"));
        }

        // dGPU: yalnız runtime_status. nvidia-smi/NVML kartı uyandırır.
        t.dgpu_durum = sysfs::pci_vendor("0x10de")
            .and_then(|p| sysfs::oku(p.join("power/runtime_status")).ok());

        t
    }
}

/// Özel fan eğrisi devrede mi.
///
/// ⚠️ Semantik **ters belgelenmişti**: `1` = özel eğri AÇIK, `2` = firmware,
/// `3` = fabrikayı yeniden oku + kapat. Ölçüm 2026-07-31: ikisi de `2`, yani
/// özel eğri hiç devrede değildi. `1` yazınca fan 2699 → 4465 RPM'e çıktı.
pub fn ozel_egri_acik() -> Option<bool> {
    let h = sysfs::hwmon("asus_custom_fan_curve")?;
    Some(sysfs::oku_i64(h.join("pwm1_enable"))? == 1)
}

/// EPP — asusd sunmuyor, doğrudan sysfs'ten okunur.
pub fn epp() -> Option<String> {
    sysfs::oku("/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference").ok()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn telemetri_temel_alanlari_doluyor() {
        let t = Telemetri::topla();
        assert!(t.pkg_temp.is_some(), "paket sıcaklığı okunamadı");
        assert!(t.cpu_fan.is_some(), "CPU fanı okunamadı");
        assert!(t.pil_yuzde.is_some(), "pil okunamadı");
    }

    #[test]
    fn dgpu_sicakligi_hwmon_da_yok() {
        // Üç bağımsız yoldan doğrulandı; regresyon olarak sabitleniyor.
        // nvidia bir hwmon açarsa bu test patlamalı ve strateji güncellenmeli.
        let var = (0..32).any(|i| {
            sysfs::oku(format!("/sys/class/hwmon/hwmon{i}/name"))
                .is_ok_and(|n| n.contains("nvidia") || n.contains("gpu"))
        });
        assert!(!var, "nvidia hwmon çıkmış — §Faz 5 dGPU kuralı gözden geçirilmeli");
    }
}
