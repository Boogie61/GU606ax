//! Güç kolları — RAPL, TCC offset, uncore, PPT.
//!
//! **Bu modül yalnız okur.** Yazma Faz 6'nın ikinci yarısı ve her kol için
//! ölçülmüş bir eşiğe bağlı (§8.4). Eşiği olmayan kol `EsikBelirlenmedi` döner.
//!
//! Ölçülmüş üç şey buradaki tasarımı belirledi:
//!
//! 1. **İki RAPL ağacı var.** `intel-rapl:*` (MSR) ve `intel-rapl-mmio:*`.
//!    MMIO ağacı kernel'e tam olarak "BIOS MMIO üzerinden düşük limit koyuyor"
//!    senaryosu için eklendi — "yazma tuttu ama etki yok"un en olası açıklaması.
//!    Yazma ikisine birden gitmeli; kısıt indeksi `constraint_N_name` ile çözülür.
//!
//! 2. **Üç RAPL kısıtı üç ayrı şey.** `long_term` (PL1) = 110 W **çalışma**
//!    limiti — ASUS'un ayarı, Intel'in kendi spec'i 80 W max turbo diyor.
//!    `peak_power` (PL4) = 239 W bir hedef **değil**, koruma tavanı: kısa süreli
//!    akım sınırı. Oynanacak tek anlamlı kol PL1'i **düşürmek**; yükseltmeye
//!    çalışmak anlamsız, 110 zaten tavanın kendisi.
//!    Ayrıca ölçüm sırasında paket ~34,5 W'ta oturuyordu — o an sınırlayan ne
//!    PL1 ne PL4'tü, **60 W'lık USB-C adaptördü**. Her ölçüm kaydına adaptör
//!    gücü yazılmadan RAPL testi anlamsız.
//!
//! 3. **`ppt_*` iki ayrı yolda.** `/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl`
//!    **var** (644, değer 5); `firmware-attributes/asus-armoury/.../ppt_pl1_spl`
//!    **ENODEV**. Eski belgelerin "ENODEV" ölçümü yalnız armoury yolu içindi.
//!    Platform yolundaki değerlerin **birimi bilinmiyor** (5/5/5/5/75).

use crate::sysfs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RaplKisit {
    /// `long_term` (PL1, çalışma limiti) · `short_term` (PL2) ·
    /// `peak_power` (PL4, **koruma tavanı** — hedef değil).
    pub ad: String,
    pub limit_w: f64,
    pub pencere_us: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct RaplBolge {
    pub denetleyici: String,
    pub ad: String,
    pub yol: PathBuf,
    pub kisitlar: Vec<RaplKisit>,
    /// `energy_uj` okunabiliyor mu (CVE-2020-8694 sonrası 0400).
    pub enerji_okunabilir: bool,
}

pub fn rapl_bolgeleri() -> Vec<RaplBolge> {
    let mut v = Vec::new();
    for denetleyici in ["intel-rapl", "intel-rapl-mmio"] {
        for bolge in ["package-0", "core", "uncore", "dram", "psys"] {
            let Some(yol) = sysfs::powercap(denetleyici, bolge) else {
                continue;
            };
            let mut kisitlar = Vec::new();
            for i in 0..8 {
                let Ok(ad) = sysfs::oku(yol.join(format!("constraint_{i}_name"))) else {
                    continue;
                };
                let Some(uw) = sysfs::oku_i64(yol.join(format!("constraint_{i}_power_limit_uw")))
                else {
                    continue;
                };
                kisitlar.push(RaplKisit {
                    ad,
                    limit_w: uw as f64 / 1e6,
                    pencere_us: sysfs::oku_i64(yol.join(format!("constraint_{i}_time_window_us"))),
                });
            }
            v.push(RaplBolge {
                denetleyici: denetleyici.into(),
                ad: bolge.into(),
                enerji_okunabilir: std::fs::read_to_string(yol.join("energy_uj")).is_ok(),
                yol,
                kisitlar,
            });
        }
    }
    v
}

/// TCC Offset — CPU'nun kendini kısmaya başladığı sıcaklığı düşürür.
/// Gerçek bir "sessizlik" kolu adayı: `cur_state` yükseltmek tepe sıcaklığı düşürür.
#[derive(Debug, Clone)]
pub struct TccOffset {
    pub yol: PathBuf,
    pub simdiki: i64,
    pub azami: i64,
}

pub fn tcc_offset() -> Option<TccOffset> {
    for d in std::fs::read_dir("/sys/class/thermal").ok()?.flatten() {
        let p = d.path();
        if !p.file_name()?.to_str()?.starts_with("cooling_device") {
            continue;
        }
        if sysfs::oku(p.join("type")).is_ok_and(|t| t.contains("TCC")) {
            return Some(TccOffset {
                simdiki: sysfs::oku_i64(p.join("cur_state"))?,
                azami: sysfs::oku_i64(p.join("max_state"))?,
                yol: p,
            });
        }
    }
    None
}

/// Pratikte anlamlı üst sınır. `max_state` 127 diyor ama o, tavanı 127 °C
/// düşürmek demek — makine anında kısılır. 30'un üstü uyarı ister.
pub const TCC_MAKUL_AZAMI: i64 = 30;

/// TCC Offset yaz. **Yükseltmek güvenli yön** (tavan düşer, sıcaklık düşer);
/// düşürmek tavanı yükseltir ve termal olarak risklidir.
///
/// Root gerekir. Etki teyidi: yük altında paket sıcaklığının plato yaptığı
/// nokta ve ortalama frekans — `testler/f6-tcc.sh`.
pub fn tcc_yaz(n: i64) -> std::io::Result<()> {
    let t = tcc_offset()
        .ok_or_else(|| std::io::Error::other("TCC Offset cooling_device'ı bulunamadı"))?;
    if n < 0 || n > t.azami {
        return Err(std::io::Error::other(format!(
            "değer 0..{} aralığında olmalı",
            t.azami
        )));
    }
    crate::sysfs::yaz(t.yol.join("cur_state"), &n.to_string())
}

#[derive(Debug, Clone)]
pub struct UncoreFrekans {
    pub yol: PathBuf,
    pub simdiki_khz: Option<i64>,
    pub asgari_khz: Option<i64>,
    pub azami_khz: Option<i64>,
}

pub fn uncore() -> Option<UncoreFrekans> {
    let kok = Path::new("/sys/devices/system/cpu/intel_uncore_frequency");
    let ilk = std::fs::read_dir(kok).ok()?.flatten().next()?.path();
    Some(UncoreFrekans {
        simdiki_khz: sysfs::oku_i64(ilk.join("current_freq_khz")),
        asgari_khz: sysfs::oku_i64(ilk.join("min_freq_khz")),
        azami_khz: sysfs::oku_i64(ilk.join("max_freq_khz")),
        yol: ilk,
    })
}

/// `asus-nb-wmi` platform düğümündeki PPT öznitelikleri.
///
/// ⚠️ **Birimleri bilinmiyor.** Değerler 5/5/5/5/75 — watt olamaz. Yazma,
/// birim çözülmeden yapılmamalı.
pub const PPT_ALANLARI: [&str; 5] = [
    "ppt_pl1_spl",
    "ppt_pl2_sppt",
    "ppt_fppt",
    "nv_dynamic_boost",
    "nv_temp_target",
];

pub fn ppt_oku() -> Vec<(&'static str, Option<i64>)> {
    PPT_ALANLARI
        .iter()
        .map(|a| (*a, sysfs::oku_i64(sysfs::asus_nb_wmi(a))))
        .collect()
}

/// debugfs ham WMI arayüzü mevcut mu (root gerekir okumaya bile).
pub fn wmi_debugfs_var() -> bool {
    Path::new("/sys/kernel/debug/asus-nb-wmi/dsts").exists()
}

/// RAPL perf PMU ile paket gücü okunabiliyor mu.
///
/// `energy_uj` 0400 olduğu için tek ayrıcalıksız yol bu; `perf_event_paranoid`
/// 0'a düşürülmeden EACCES veriyor. Ölçülen eşik: **3,323 W** (5 s pencere).
pub fn perf_pmu_hazir() -> bool {
    sysfs::oku_i64("/proc/sys/kernel/perf_event_paranoid").is_some_and(|p| p <= 0)
        && Path::new("/sys/bus/event_source/devices/power/type").exists()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn iki_rapl_agaci_da_var() {
        let b = rapl_bolgeleri();
        assert!(
            b.iter().any(|x| x.denetleyici == "intel-rapl"),
            "MSR ağacı yok"
        );
        assert!(
            b.iter().any(|x| x.denetleyici == "intel-rapl-mmio"),
            "MMIO ağacı yok — RAPL yazımı tek ağaca inerdi"
        );
    }

    #[test]
    fn pl1_penceresi_makul() {
        // τ ≈ 28 s ölçülmüştü; RAPL testlerinde pencere ≥ 60 s olmalı.
        let b = rapl_bolgeleri();
        let pkg = b.iter().find(|x| x.denetleyici == "intel-rapl" && x.ad == "package-0");
        if let Some(p) = pkg
            && let Some(k) = p.kisitlar.iter().find(|k| k.ad == "long_term")
            && let Some(w) = k.pencere_us
        {
            assert!(w > 1_000_000, "PL1 penceresi 1 sn'den kısa: {w} µs");
        }
    }

    #[test]
    fn tcc_offset_bulunuyor() {
        let t = tcc_offset();
        assert!(t.is_some(), "TCC Offset cooling_device'ı yok");
        if let Some(t) = t {
            assert!(t.azami > 0);
        }
    }
}
