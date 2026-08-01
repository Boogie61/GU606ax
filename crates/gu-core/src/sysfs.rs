//! sysfs erişimi — **indeks asla önbelleğe alınmaz.**
//!
//! `platform-profile-N`, `hwmonN`, `hidrawN`, `cooling_deviceN`, `constraint_N`
//! numaralarının hepsi aynı oturum içinde yer değiştiriyor (2026-07-30'da tek
//! oturumda iki kez ölçüldü). Bu modüldeki her arama, her çağrıda baştan yapılır.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Dosyayı oku, sondaki boşlukları at.
pub fn oku(yol: impl AsRef<Path>) -> io::Result<String> {
    Ok(fs::read_to_string(yol)?.trim_end().to_string())
}

/// Sayı olarak oku. Dosya yoksa ya da sayı değilse `None`.
pub fn oku_i64(yol: impl AsRef<Path>) -> Option<i64> {
    oku(yol).ok()?.split_whitespace().next()?.parse().ok()
}

/// Yaz. Hata **yutulmaz** — çağıran errno'yu görür (`Sonuc::Reddedildi`).
pub fn yaz(yol: impl AsRef<Path>, deger: &str) -> io::Result<()> {
    fs::write(yol, deger.as_bytes())
}

/// Bir dizin ailesinde `alan` dosyasının içeriği `deger`e eşit olan üyeyi bul.
fn ara(desen: &str, alan: &str, deger: &str) -> Option<PathBuf> {
    let (kok, onek) = desen.rsplit_once('/')?;
    let mut adaylar: Vec<PathBuf> = fs::read_dir(kok)
        .ok()?
        .flatten()
        .map(|g| g.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(onek))
        })
        .collect();
    adaylar.sort();
    adaylar
        .into_iter()
        .find(|p| oku(p.join(alan)).is_ok_and(|v| v == deger))
}

/// hwmon düğümünü **adıyla** çöz: `asus`, `asus_custom_fan_curve`, `acpi_fan`,
/// `coretemp`, `BAT1`, `ACAD`…
pub fn hwmon(ad: &str) -> Option<PathBuf> {
    ara("/sys/class/hwmon/hwmon", "name", ad)
}

/// platform-profile sağlayıcısını adıyla çöz.
///
/// Bu makinede **iki** sağlayıcı var ve toplu ACPI düğümü ikisinin kesişimi:
/// ```text
/// asus-wmi          [quiet balanced performance]
/// SoC Power Slider  [low-power balanced performance]
/// kesişim           [balanced performance]      ← quiet burada YOK
/// ```
pub fn platform_profile(ad: &str) -> Option<PathBuf> {
    ara("/sys/class/platform-profile/platform-profile-", "name", ad)
}

/// powercap bölgesini çöz. `denetleyici`: `intel-rapl` | `intel-rapl-mmio`.
pub fn powercap(denetleyici: &str, bolge: &str) -> Option<PathBuf> {
    ara(&format!("/sys/class/powercap/{denetleyici}:"), "name", bolge)
}

/// Kısıt indeksini **adıyla** çöz — `constraint_0` asla sabitlenmez.
/// `ad`: `long_term` | `short_term` | `peak_power`.
pub fn constraint(bolge: &Path, ad: &str) -> Option<usize> {
    (0..8).find(|i| oku(bolge.join(format!("constraint_{i}_name"))).is_ok_and(|v| v == ad))
}

/// Vendor kimliğinden PCI aygıtı bul — adres **sabit yazılmaz**.
/// Bu makinede dGPU `02:00.0`'da; `01:00.0` NVMe SSD'dir.
pub fn pci_vendor(vendor: &str) -> Option<PathBuf> {
    let mut adaylar: Vec<PathBuf> = fs::read_dir("/sys/bus/pci/devices")
        .ok()?
        .flatten()
        .map(|g| g.path())
        .collect();
    adaylar.sort();
    adaylar
        .into_iter()
        .find(|p| oku(p.join("vendor")).is_ok_and(|v| v == vendor))
}

/// `asus-nb-wmi` platform düğümü. Buradaki `ppt_*` öznitelikleri **var ve 644**;
/// ENODEV dönen `asus-armoury` yolu ayrı bir şeydir.
pub fn asus_nb_wmi(oznitelik: &str) -> PathBuf {
    Path::new("/sys/devices/platform/asus-nb-wmi").join(oznitelik)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn hwmon_adiyla_bulunur() {
        // Bu makinede kesin var olanlar. Yoksa donanım değişmiştir → testin
        // patlaması doğru davranıştır (§11 regresyon kuralı).
        assert!(hwmon("coretemp").is_some(), "coretemp hwmon yok");
        assert!(hwmon("asus").is_some(), "asus hwmon yok");
    }

    #[test]
    fn asus_wmi_saglayicisi_quiet_sunuyor() {
        let n = platform_profile("asus-wmi").expect("asus-wmi platform-profile yok");
        let secenekler = oku(n.join("choices")).unwrap();
        assert!(
            secenekler.contains("quiet"),
            "asus-wmi düğümünde quiet yok: {secenekler}"
        );
    }

    #[test]
    fn toplu_acpi_dugumunde_quiet_yok() {
        // Kesişim kuralının regresyon testi. `hidden_choices` yaması upstream'e
        // girerse **bu test patlamalı** — o zaman §K3 hedefine ulaşılmış demektir.
        let s = oku("/sys/firmware/acpi/platform_profile_choices").unwrap();
        assert!(!s.contains("quiet"), "toplu düğümde quiet çıkmış: {s}");
    }

    #[test]
    fn rapl_mmio_agaci_var() {
        assert!(
            powercap("intel-rapl-mmio", "package-0").is_some(),
            "intel-rapl-mmio:0 yok — RAPL yazımı tek ağaca inecek"
        );
    }
}
