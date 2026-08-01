//! Platform profili — okuma, yazma ve **etki teyidi**.
//!
//! Üç ölçülmüş kural bu modülü belirliyor:
//!
//! 1. **Quiet'e toplu ACPI düğümünden ulaşılamaz.** O düğüm iki sağlayıcının
//!    (`asus-wmi` + `SoC Power Slider`) kesişimi ve `quiet` kesişimde yok.
//!    Yazma yolu ppd, teyit yolu `throttle_thermal_policy`.
//! 2. **Yazmanın dönüş değeri kanıt değil.** Teyit `ttp` geri okumasıdır.
//! 3. **Yazma tuttuktan sonra bozulabilir** — asusd profil düğümünü izliyor ve
//!    `platform_profile_linked_epp` açıksa EPP'yi kendi eşlemesinden yeniden
//!    uyguluyor. Bu yüzden yazımdan sonra ikinci bir geri okuma yapılır.

use crate::ppd::Ppd;
use crate::sonuc::{Etki, OlcumEngeli, Sonuc};
use crate::sysfs;
use std::fmt;
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profil {
    Quiet,
    Balanced,
    Performance,
}

impl Profil {
    pub const HEPSI: [Profil; 3] = [Profil::Quiet, Profil::Balanced, Profil::Performance];

    pub fn ayristir(s: &str) -> Option<Profil> {
        match s.trim().to_ascii_lowercase().as_str() {
            "quiet" | "sessiz" | "power-saver" | "low-power" => Some(Profil::Quiet),
            "balanced" | "dengeli" => Some(Profil::Balanced),
            "performance" | "performans" | "turbo" => Some(Profil::Performance),
            _ => None,
        }
    }

    pub fn ad(&self) -> &'static str {
        match self {
            Profil::Quiet => "quiet",
            Profil::Balanced => "balanced",
            Profil::Performance => "performance",
        }
    }

    pub fn turkce(&self) -> &'static str {
        match self {
            Profil::Quiet => "Sessiz",
            Profil::Balanced => "Dengeli",
            Profil::Performance => "Performans",
        }
    }

    /// ppd'deki karşılığı. ASUS'a özel Quiet, ppd'nin `power-saver`ının **altına**
    /// maplenir — dördüncü profil olarak değil (GNOME üç profil kafesi).
    pub fn ppd_adi(&self) -> &'static str {
        match self {
            Profil::Quiet => "power-saver",
            Profil::Balanced => "balanced",
            Profil::Performance => "performance",
        }
    }

    /// `throttle_thermal_policy`'de beklenen değer — **etkinin kanıtı budur**.
    /// Ölçüldü: quiet=2, balanced=0, performance=1.
    pub fn beklenen_ttp(&self) -> i64 {
        match self {
            Profil::Balanced => 0,
            Profil::Performance => 1,
            Profil::Quiet => 2,
        }
    }

    pub fn sonraki(&self) -> Profil {
        match self {
            Profil::Quiet => Profil::Balanced,
            Profil::Balanced => Profil::Performance,
            Profil::Performance => Profil::Quiet,
        }
    }
}

impl fmt::Display for Profil {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.ad())
    }
}

/// `throttle_thermal_policy` — etki teyidinin tek kaynağı.
pub fn ttp() -> Option<i64> {
    sysfs::oku_i64(sysfs::asus_nb_wmi("throttle_thermal_policy"))
}

/// `asus-wmi` sağlayıcı düğümünden okunan profil (toplu düğümden **değil**).
pub fn oku_sysfs() -> Option<Profil> {
    let n = sysfs::platform_profile("asus-wmi")?;
    Profil::ayristir(&sysfs::oku(n.join("profile")).ok()?)
}

/// `ttp`'den türetilen profil — sürücünün gerçekte ne uyguladığı.
pub fn etkin() -> Option<Profil> {
    match ttp()? {
        0 => Some(Profil::Balanced),
        1 => Some(Profil::Performance),
        2 => Some(Profil::Quiet),
        _ => None,
    }
}

/// Profili ppd üzerinden uygula ve **etkisini doğrula**.
///
/// İki ölçülmüş davranışı hesaba katar:
///
/// * **İki adımlı power-saver.** `performance`'tan doğrudan `power-saver`
///   istenince ppd geçişi iptal edip `balanced`'a düşüyor; `balanced`'tan
///   istenince tutuyor. O yüzden önce `balanced` yazılır.
/// * **Geç bozulma.** Yazma tuttuktan sonra başka bir daemon üstüne yazabiliyor;
///   `bekle_ms` sonra ikinci bir geri okuma yapılır.
pub fn uygula(hedef: Profil, bekle_ms: u64) -> Sonuc {
    let ppd = match Ppd::baglan() {
        Ok(p) => p,
        Err(_) => {
            return Sonuc::YazildiEtkiOlculemedi(OlcumEngeli::OnKosulYok(
                "power-profiles-daemon D-Bus'ta yok".into(),
            ));
        }
    };

    let onceki = etkin();

    // İki adımlı geçiş — yalnız gerektiğinde.
    if hedef == Profil::Quiet && onceki == Some(Profil::Performance) {
        let _ = ppd.ayarla(Profil::Balanced.ppd_adi());
        sleep(Duration::from_millis(120));
    }

    if let Err(e) = ppd.ayarla(hedef.ppd_adi()) {
        return Sonuc::Reddedildi(dbus_errno(&e));
    }

    // ETKİ teyidi — **tek örnekleme değil, yoklama.**
    //
    // Ölçüldü 2026-08-01: aynı geçiş (performance → quiet) bir denemede 150 ms'de
    // tutmadı, bir sonrakinde tuttu. Sebep yolun asenkron olması: ppd `power-saver`ı
    // hemen kabul ediyor, ama `quiet`i asus-wmi düğümüne yazan `asus-ppd-izle`
    // köprüsü D-Bus sinyalini bekliyor. Sabit bir uyku bu yarışı kaybediyor.
    let Some(t) = bekle_ttp(hedef.beklenen_ttp(), 1500) else {
        return Sonuc::YazildiEtkiOlculemedi(OlcumEngeli::EnstrumanYok(
            "throttle_thermal_policy okunamadı",
        ));
    };

    let etki = Etki::anlik("ttp", hedef.beklenen_ttp() as f64, t as f64);
    if t != hedef.beklenen_ttp() {
        return Sonuc::YazildiEtkiYok(etki);
    }

    // Geç bozulma denetimi (tuzak 3b'nin zaman boyutu).
    if bekle_ms > 0 {
        sleep(Duration::from_millis(bekle_ms));
        if let Some(t2) = ttp()
            && t2 != hedef.beklenen_ttp()
        {
            return Sonuc::GeriAlindi {
                fail: suclu_tahmini(),
                bulunan: format!("ttp={t2}"),
            };
        }
    }

    Sonuc::Uygulandi(etki)
}

/// `ttp` hedefe ulaşana kadar yokla; ulaşmazsa **son okunan** değeri döndür.
///
/// Erken çıkış: hedefe ulaşıldığı anda döner, yani hızlı yolda gecikme yok.
fn bekle_ttp(hedef: i64, azami_ms: u64) -> Option<i64> {
    const ADIM_MS: u64 = 40;
    let mut gecen = 0;
    loop {
        let t = ttp()?;
        if t == hedef || gecen >= azami_ms {
            return Some(t);
        }
        sleep(Duration::from_millis(ADIM_MS));
        gecen += ADIM_MS;
    }
}

/// Ayarı kimin ezmiş olabileceğine dair **isimlendirilmiş tahmin**.
/// Kesin fail tespiti Faz 4'te (`gud` nöbet tutarken) mümkün olacak.
fn suclu_tahmini() -> String {
    let mut adaylar = Vec::new();
    for (birim, ad) in [
        ("asusd.service", "asusd"),
        ("power-profiles-daemon.service", "ppd"),
        ("asus-ppd-izle.service", "asus-ppd-izle"),
    ] {
        if std::process::Command::new("systemctl")
            .args(["is-active", "--quiet", birim])
            .status()
            .is_ok_and(|s| s.success())
        {
            adaylar.push(ad);
        }
    }
    if adaylar.is_empty() {
        "bilinmiyor".into()
    } else {
        adaylar.join(" | ")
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
mod testler {
    use super::*;

    #[test]
    fn ttp_esleme_asimetrik_degil() {
        // Okuma ve yazma enum'ları farklı olsa da bizim ttp eşlememiz tek yönlü
        // ve ölçülmüş: quiet=2, balanced=0, performance=1.
        assert_eq!(Profil::Quiet.beklenen_ttp(), 2);
        assert_eq!(Profil::Balanced.beklenen_ttp(), 0);
        assert_eq!(Profil::Performance.beklenen_ttp(), 1);
    }

    #[test]
    fn dongu_uc_adimda_kapaniyor() {
        let mut p = Profil::Quiet;
        for _ in 0..3 {
            p = p.sonraki();
        }
        assert_eq!(p, Profil::Quiet);
    }

    #[test]
    fn quiet_ppd_de_power_saver() {
        assert_eq!(Profil::Quiet.ppd_adi(), "power-saver");
    }

    #[test]
    fn etkin_profil_okunabiliyor() {
        assert!(etkin().is_some(), "ttp okunamadı — asus-nb-wmi yok mu?");
    }
}
