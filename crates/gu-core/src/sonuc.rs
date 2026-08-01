//! Yazma sözleşmesi — projenin ayırt edici parçası.
//!
//! Bu makinede bir yazmanın **beş** ayrı sonucu var ve tip sistemi bunu
//! görmezden gelmemeli:
//!
//! * `gpu_mux_mode` yazması tutar, hiçbir şey olmaz
//! * RAPL yazması sessizce kabul edilir, gömülü denetleyici zorlamaz
//! * fan eğrisi geri okuması **sürücü RAM cache'inden** gelir — doğrulamaz
//! * asusd EPP'yi yazdıktan *sonra* geri alır
//! * ölçüm aracı yoksa "etki yok" ile "ölçemedim" karışır
//!
//! `asus-profil-oto` aylarca yanlış çalıştı çünkü günlüğe **niyetini** basıyordu,
//! geri okumayı değil. Bu enum onu tekrarlamamak için var.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Sonuc {
    /// Yazıldı, geri okundu, etki **eşiği aşan** bir farkla ölçüldü.
    Uygulandi(Etki),
    /// Yazıldı, geri okundu, etki ölçüldü ve eşiğin **altında** kaldı.
    YazildiEtkiYok(Etki),
    /// Yazıldı, geri okundu, ama etki **ölçülemedi**. "Etki yok" ile karıştırılamaz.
    YazildiEtkiOlculemedi(OlcumEngeli),
    /// Yazma reddedildi. ENODEV 19, EACCES 13, ENOTSUP 95.
    Reddedildi(i32),
    /// Yazıldı, sonra **başkası ezdi**. Zaman boyutlu hata.
    GeriAlindi { fail: String, bulunan: String },
}

impl Sonuc {
    /// Kullanıcıya gösterilecek tek harflik işaret.
    pub fn isaret(&self) -> &'static str {
        match self {
            Sonuc::Uygulandi(_) => "✔",
            Sonuc::YazildiEtkiYok(_) => "✘",
            Sonuc::YazildiEtkiOlculemedi(_) => "?",
            Sonuc::Reddedildi(_) => "⊘",
            Sonuc::GeriAlindi { .. } => "↺",
        }
    }

    pub fn basarili(&self) -> bool {
        matches!(self, Sonuc::Uygulandi(_))
    }
}

impl fmt::Display for Sonuc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sonuc::Uygulandi(e) => write!(f, "uygulandı ({e})"),
            Sonuc::YazildiEtkiYok(e) => write!(f, "yazıldı ama ETKİ YOK ({e})"),
            Sonuc::YazildiEtkiOlculemedi(s) => write!(f, "yazıldı, etki ölçülemedi — {s}"),
            Sonuc::Reddedildi(e) => write!(f, "reddedildi (errno {e}: {})", errno_adi(*e)),
            Sonuc::GeriAlindi { fail, bulunan } => {
                write!(f, "yazıldı, sonra GERİ ALINDI (fail: {fail}, bulunan: {bulunan})")
            }
        }
    }
}

pub fn errno_adi(e: i32) -> &'static str {
    match e {
        1 => "EPERM",
        13 => "EACCES",
        16 => "EBUSY",
        19 => "ENODEV",
        22 => "EINVAL",
        95 => "ENOTSUP",
        _ => "?",
    }
}

/// Ölçülmüş etki. Eşik `esik` alanında taşınır ki karar denetlenebilir olsun.
#[derive(Debug, Clone, PartialEq)]
pub struct Etki {
    pub metrik: &'static str,
    pub a_ortalama: f64,
    pub b_ortalama: f64,
    pub esik: f64,
    pub n_tekrar: u32,
}

impl Etki {
    /// Eşiksiz, anlık teyit — profil ve EPP gibi maliyetsiz kollar için.
    pub fn anlik(metrik: &'static str, beklenen: f64, bulunan: f64) -> Self {
        Etki { metrik, a_ortalama: beklenen, b_ortalama: bulunan, esik: 0.0, n_tekrar: 1 }
    }

    pub fn fark(&self) -> f64 {
        self.b_ortalama - self.a_ortalama
    }
}

impl fmt::Display for Etki {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.esik == 0.0 {
            write!(f, "{}={}", self.metrik, self.b_ortalama)
        } else {
            write!(
                f,
                "{}: {:+.1} (eşik {:.1}, n={})",
                self.metrik,
                self.fark(),
                self.esik,
                self.n_tekrar
            )
        }
    }
}

/// Etkinin **neden** ölçülemediği. Bu bilgi olmadan `YazildiEtkiYok` yalan söyler.
#[derive(Debug, Clone, PartialEq)]
pub enum OlcumEngeli {
    /// Sensör donanımda yok — ör. dGPU sıcaklığı (hwmon'da yok, NVML kartı uyandırır).
    EnstrumanYok(&'static str),
    /// İzin yetmiyor — `energy_uj` 0400, `/dev/cpu/*/msr` 0600.
    IzinYok(&'static str),
    /// Ön koşul sağlanmıyor — 60 W adaptör, dGPU uykuda, ölçüm aracı yok.
    OnKosulYok(String),
    /// Gürültü tabanı bu kol için hiç ölçülmedi.
    EsikBelirlenmedi(&'static str),
}

impl fmt::Display for OlcumEngeli {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OlcumEngeli::EnstrumanYok(s) => write!(f, "enstrüman yok: {s}"),
            OlcumEngeli::IzinYok(s) => write!(f, "izin yok: {s}"),
            OlcumEngeli::OnKosulYok(s) => write!(f, "ön koşul yok: {s}"),
            OlcumEngeli::EsikBelirlenmedi(s) => write!(f, "eşik belirlenmedi: {s}"),
        }
    }
}
