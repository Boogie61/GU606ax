//! Güç kaynağı — **üç durumlu**.
//!
//! İki durumlu (AC / pil) model bu makinede yanılıyor. Ölçüm, 2026-07-31:
//! ```text
//! ACAD                        type=Mains  online=1   ← "fişte" diyor
//! ucsi-source-psy-USBC000:001 type=USB    online=1   ← gerçek kaynak: 20 V × 3 A = 60 W
//! ```
//! Makine o an **turbo profildeydi ve fanlar dönüyordu.** 60 W'lık bir kaynakta
//! turbo, hem anlamsız hem de pili şarj etmiyor ("Not charging", %81).
//!
//! Ayrıca ölçüm harness'i için kritik: yük altında paket gücü 43,9 W'tan
//! 34,9 W'a düştü — PL1 sysfs'te 110 W yazarken. Sınırlayan PL1 değil, adaptör.

use crate::sysfs;
use std::fmt;
use std::path::Path;

/// 100 W altındaki USB-C PD kaynakları "zayıf" sayılır: bu makinenin gerçek
/// adaptörü barrel/240 W sınıfı, USB-C PD ise en fazla 100 W verebiliyor.
pub const ZAYIF_ESIK_W: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub enum GucKaynagi {
    /// Gerçek adaptör: Mains var, USB-C PD yok ya da ≥ 100 W.
    AcGuclu { watt: Option<f64> },
    /// Mains görünüyor ama arkasında zayıf bir USB-C PD kaynağı var.
    AcZayif { watt: f64 },
    Pil,
}

impl GucKaynagi {
    pub fn algila() -> Self {
        Self::algila_kokten(Path::new("/sys/class/power_supply"))
    }

    /// Kök yolu enjekte edilebilir — sahte bir ağaç üzerinde test edilebilsin diye.
    pub fn algila_kokten(kok: &Path) -> Self {
        let mains = mains_online(kok);
        let pd = usb_pd_watt(kok);

        match (mains, pd) {
            (false, _) => GucKaynagi::Pil,
            (true, Some(w)) if w < ZAYIF_ESIK_W => GucKaynagi::AcZayif { watt: w },
            (true, w) => GucKaynagi::AcGuclu { watt: w },
        }
    }

    pub fn ac_mi(&self) -> bool {
        !matches!(self, GucKaynagi::Pil)
    }

    /// Bu kaynakta turbo profile izin var mı?
    ///
    /// §0'daki canlı hatayı kapatan tek kural: 60 W USB-C'de `performance` yok.
    pub fn turbo_serbest(&self) -> bool {
        matches!(self, GucKaynagi::AcGuclu { .. })
    }

    /// Kaynak başına hatırlanan profil anahtarı (`performance_ac_guclu` deseni).
    pub fn anahtar(&self) -> &'static str {
        match self {
            GucKaynagi::AcGuclu { .. } => "ac_guclu",
            GucKaynagi::AcZayif { .. } => "ac_zayif",
            GucKaynagi::Pil => "pil",
        }
    }
}

impl fmt::Display for GucKaynagi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GucKaynagi::AcGuclu { watt: Some(w) } => write!(f, "AC güçlü ({w:.0} W)"),
            GucKaynagi::AcGuclu { watt: None } => write!(f, "AC güçlü (adaptör)"),
            GucKaynagi::AcZayif { watt } => write!(f, "AC ZAYIF ({watt:.0} W USB-C)"),
            GucKaynagi::Pil => write!(f, "pil"),
        }
    }
}

/// `type=Mains` **ve** `online=1` olan bir kaynak var mı.
///
/// Yalnız `online`'a bakmak yetmez: `ucsi-source-psy-*` de `online=1` diyor ve
/// bir USB-C aygıt takılınca profil değiştirirsin.
fn mains_online(kok: &Path) -> bool {
    let Ok(girisler) = std::fs::read_dir(kok) else {
        return false;
    };
    girisler.flatten().any(|g| {
        let p = g.path();
        sysfs::oku(p.join("type")).is_ok_and(|t| t == "Mains")
            && sysfs::oku_i64(p.join("online")) == Some(1)
    })
}

/// Bağlı USB-C PD kaynaklarının en yükseğinin gücü (W).
fn usb_pd_watt(kok: &Path) -> Option<f64> {
    let girisler = std::fs::read_dir(kok).ok()?;
    girisler
        .flatten()
        .map(|g| g.path())
        .filter(|p| {
            sysfs::oku(p.join("type")).is_ok_and(|t| t == "USB")
                && sysfs::oku_i64(p.join("online")) == Some(1)
        })
        .filter_map(|p| {
            let v = sysfs::oku_i64(p.join("voltage_now"))?;
            let i = sysfs::oku_i64(p.join("current_max"))
                .or_else(|| sysfs::oku_i64(p.join("current_now")))?;
            let w = (v as f64) * (i as f64) / 1e12;
            (w > 0.0).then_some(w)
        })
        .max_by(|a, b| a.total_cmp(b))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn algilama_patlamiyor() {
        let k = GucKaynagi::algila();
        // Pil'de turbo serbest olmamalı; bu her durumda geçerli.
        if matches!(k, GucKaynagi::Pil) {
            assert!(!k.turbo_serbest());
        }
    }

    #[test]
    fn zayif_ac_turboya_izin_vermez() {
        let k = GucKaynagi::AcZayif { watt: 60.0 };
        assert!(k.ac_mi(), "zayıf AC yine de AC'dir");
        assert!(!k.turbo_serbest(), "60 W'ta turbo serbest olmamalı");
    }

    #[test]
    fn guclu_ac_turboya_izin_verir() {
        assert!(GucKaynagi::AcGuclu { watt: None }.turbo_serbest());
        assert!(GucKaynagi::AcGuclu { watt: Some(240.0) }.turbo_serbest());
    }
}
