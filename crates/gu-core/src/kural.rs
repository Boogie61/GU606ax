//! Güç kaynağına göre hedef durum — **kullanıcı tarafından yapılandırılır.**
//!
//! Bu modül bir görüş dayatmaz. Varsayılanlar makul bir başlangıç noktasıdır ve
//! hepsi `~/.config/gu/kurallar` dosyasından değiştirilebilir; Faz 5'teki GUI
//! aynı dosyayı düzenler, ayrı bir kopya tutmaz.
//!
//! Dosya biçimi bilerek en basit hâlde — `kaynak.alan=değer` satırları:
//! ```text
//! ac_guclu.hz=azami
//! ac_guclu.profil=hatirla
//! pil.hz=azami
//! pil.hz_sessiz=60000
//! ```
//!
//! `hz` / `hz_sessiz` : `azami` · `dokunma` · mHz tamsayı (60000 = 60 Hz)
//! `profil`           : `hatirla` · `dokunma` · `quiet|balanced|performance`
//!
//! `hz_sessiz`, **etkin profil `quiet` olduğunda** `hz` yerine geçer — "yalnız
//! ekstra güç tasarrufunda düşür" davranışı budur.

use crate::ekran::MilliHz;
use crate::guc::GucKaynagi;
use crate::profil::Profil;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HzHedefi {
    /// Panelin en yükseği.
    Azami,
    /// Belirli bir hız (mHz).
    Sabit(MilliHz),
    /// Ekrana **dokunma**.
    Dokunma,
}

impl HzHedefi {
    pub fn ayristir(s: &str) -> Option<HzHedefi> {
        match s.trim() {
            "azami" | "max" => Some(HzHedefi::Azami),
            "dokunma" | "-" => Some(HzHedefi::Dokunma),
            n => n.parse::<MilliHz>().ok().map(HzHedefi::Sabit),
        }
    }
    pub fn yaz(&self) -> String {
        match self {
            HzHedefi::Azami => "azami".into(),
            HzHedefi::Dokunma => "dokunma".into(),
            HzHedefi::Sabit(m) => m.to_string(),
        }
    }
    pub fn insan(&self) -> String {
        match self {
            HzHedefi::Azami => "azami".into(),
            HzHedefi::Dokunma => "dokunma".into(),
            HzHedefi::Sabit(m) => format!("{:.0} Hz", *m as f64 / 1000.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfilHedefi {
    /// O kaynakta en son elle seçilen profili uygula.
    Hatirla,
    Sabit(Profil),
    /// Profile **dokunma**.
    Dokunma,
}

impl ProfilHedefi {
    pub fn ayristir(s: &str) -> Option<ProfilHedefi> {
        match s.trim() {
            "hatirla" | "hatırla" => Some(ProfilHedefi::Hatirla),
            "dokunma" | "-" => Some(ProfilHedefi::Dokunma),
            n => Profil::ayristir(n).map(ProfilHedefi::Sabit),
        }
    }
    pub fn yaz(&self) -> String {
        match self {
            ProfilHedefi::Hatirla => "hatirla".into(),
            ProfilHedefi::Dokunma => "dokunma".into(),
            ProfilHedefi::Sabit(p) => p.ad().into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KaynakKurali {
    pub hz: HzHedefi,
    /// Etkin profil `quiet` iken `hz` yerine geçer. `None` → aynı `hz`.
    pub hz_sessiz: Option<HzHedefi>,
    pub profil: ProfilHedefi,
}

/// **Varsayılanlar — dayatma değil, başlangıç noktası.**
///
/// Hiçbir kaynakta tazeleme hızı kendiliğinden düşürülmez; tek istisna pilde
/// **ve** kullanıcı Sessiz profildeyken 60 Hz'e inmek. Profil her kaynakta
/// "o kaynakta en son ne seçtiysen" olarak davranır.
pub fn varsayilan(k: &GucKaynagi) -> KaynakKurali {
    match k {
        GucKaynagi::AcGuclu { .. } | GucKaynagi::AcZayif { .. } => KaynakKurali {
            hz: HzHedefi::Azami,
            hz_sessiz: None,
            profil: ProfilHedefi::Hatirla,
        },
        GucKaynagi::Pil => KaynakKurali {
            hz: HzHedefi::Azami,
            hz_sessiz: Some(HzHedefi::Sabit(60_000)),
            profil: ProfilHedefi::Hatirla,
        },
    }
}

pub const KAYNAKLAR: [&str; 3] = ["ac_guclu", "ac_zayif", "pil"];

/// Anahtardan örnek `GucKaynagi` — yalnız kural aramada kullanılır.
pub fn kaynaktan(anahtar: &str) -> Option<GucKaynagi> {
    match anahtar {
        "ac_guclu" => Some(GucKaynagi::AcGuclu { watt: None }),
        "ac_zayif" => Some(GucKaynagi::AcZayif { watt: 0.0 }),
        "pil" => Some(GucKaynagi::Pil),
        _ => None,
    }
}

/// Yapılandırma + varsayılan birleşimi.
pub fn kural(k: &GucKaynagi) -> KaynakKurali {
    let mut r = varsayilan(k);
    let a = k.anahtar();
    for (anahtar, deger) in oku_hepsi() {
        let Some((kaynak, alan)) = anahtar.split_once('.') else {
            continue;
        };
        if kaynak != a {
            continue;
        }
        match alan {
            "hz" => {
                if let Some(v) = HzHedefi::ayristir(&deger) {
                    r.hz = v;
                }
            }
            "hz_sessiz" => {
                r.hz_sessiz = if deger.trim() == "yok" {
                    None
                } else {
                    HzHedefi::ayristir(&deger)
                };
            }
            "profil" => {
                if let Some(v) = ProfilHedefi::ayristir(&deger) {
                    r.profil = v;
                }
            }
            _ => {}
        }
    }
    r
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hedef {
    pub hz: HzHedefi,
    pub profil: Option<Profil>,
    pub hatirlanan: bool,
}

/// Bu kaynak için uygulanacak hedef.
///
/// `hz_sessiz`, **uygulanacak** profil Sessiz olduğunda devreye girer — yani
/// kararın sırası: önce profil, sonra ona bağlı Hz.
pub fn hedef(k: &GucKaynagi) -> Hedef {
    let r = kural(k);
    let (profil, hatirlanan) = match r.profil {
        ProfilHedefi::Dokunma => (None, false),
        ProfilHedefi::Sabit(p) => (Some(p), false),
        ProfilHedefi::Hatirla => match hatirlanan(k) {
            Some(p) => (Some(p), true),
            None => (None, false),
        },
    };

    let sessizde = profil == Some(Profil::Quiet)
        || (profil.is_none() && crate::profil::etkin() == Some(Profil::Quiet));

    let hz = match (sessizde, r.hz_sessiz) {
        (true, Some(h)) => h,
        _ => r.hz,
    };

    Hedef { hz, profil, hatirlanan }
}

// ---------------------------------------------------------------- dosyalar
fn dizin() -> PathBuf {
    let kok = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
        });
    let d = kok.join("gu");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn kural_dosyasi() -> PathBuf {
    dizin().join("kurallar")
}

fn hatirlanan_dosyasi() -> PathBuf {
    dizin().join("hatirlanan")
}

fn satirlari_oku(p: PathBuf) -> Vec<(String, String)> {
    std::fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .filter(|s| !s.trim_start().starts_with('#'))
        .filter_map(|s| {
            let (a, b) = s.split_once('=')?;
            Some((a.trim().to_string(), b.trim().to_string()))
        })
        .collect()
}

fn oku_hepsi() -> Vec<(String, String)> {
    satirlari_oku(kural_dosyasi())
}

/// Tek bir kuralı yaz — GUI ve `gu kural` aynı yolu kullanır.
pub fn kural_yaz(anahtar: &str, deger: &str) -> Result<(), String> {
    let (kaynak, alan) = anahtar
        .split_once('.')
        .ok_or("biçim: <kaynak>.<alan>=<değer>")?;
    if !KAYNAKLAR.contains(&kaynak) {
        return Err(format!("bilinmeyen kaynak: {kaynak} ({})", KAYNAKLAR.join("|")));
    }
    match alan {
        "hz" | "hz_sessiz" => {
            if deger != "yok" && HzHedefi::ayristir(deger).is_none() {
                return Err(format!("geçersiz hz: {deger} (azami|dokunma|<mHz>|yok)"));
            }
        }
        "profil" => {
            if ProfilHedefi::ayristir(deger).is_none() {
                return Err(format!(
                    "geçersiz profil: {deger} (hatirla|dokunma|quiet|balanced|performance)"
                ));
            }
        }
        _ => return Err(format!("bilinmeyen alan: {alan} (hz|hz_sessiz|profil)")),
    }

    let mut hepsi = oku_hepsi();
    match hepsi.iter_mut().find(|(a, _)| a == anahtar) {
        Some(g) => g.1 = deger.to_string(),
        None => hepsi.push((anahtar.to_string(), deger.to_string())),
    }
    let metin: String = std::iter::once(
        "# gu kuralları — `gu kural` ya da GUI düzenler.\n\
         # hz / hz_sessiz : azami | dokunma | <mHz>   (60000 = 60 Hz)\n\
         # profil         : hatirla | dokunma | quiet | balanced | performance\n\
         # hz_sessiz yalnız etkin profil Sessiz iken geçerlidir.\n"
            .to_string(),
    )
    .chain(hepsi.iter().map(|(a, b)| format!("{a}={b}\n")))
    .collect();
    std::fs::write(kural_dosyasi(), metin).map_err(|e| e.to_string())
}

pub fn sifirla() -> Result<(), String> {
    std::fs::remove_file(kural_dosyasi())
        .or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- hatırlama
pub fn hatirlanan(k: &GucKaynagi) -> Option<Profil> {
    satirlari_oku(hatirlanan_dosyasi())
        .into_iter()
        .find(|(a, _)| a == k.anahtar())
        .and_then(|(_, b)| Profil::ayristir(&b))
}

pub fn hatirla(k: &GucKaynagi, p: Profil) {
    let mut hepsi = satirlari_oku(hatirlanan_dosyasi());
    match hepsi.iter_mut().find(|(a, _)| a == k.anahtar()) {
        Some(g) => g.1 = p.ad().to_string(),
        None => hepsi.push((k.anahtar().to_string(), p.ad().to_string())),
    }
    let metin: String = hepsi.iter().map(|(a, b)| format!("{a}={b}\n")).collect();
    let _ = std::fs::write(hatirlanan_dosyasi(), metin);
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn hicbir_kaynakta_hz_kendiliginden_dusmuyor() {
        // Kullanıcı isteği: AC zayıfta da 240 Hz kalsın.
        for k in [
            GucKaynagi::AcGuclu { watt: None },
            GucKaynagi::AcZayif { watt: 60.0 },
            GucKaynagi::Pil,
        ] {
            assert_eq!(varsayilan(&k).hz, HzHedefi::Azami, "{k} için hz azami olmalı");
        }
    }

    #[test]
    fn altmis_hz_yalniz_pilde_ve_sessizde() {
        assert_eq!(
            varsayilan(&GucKaynagi::Pil).hz_sessiz,
            Some(HzHedefi::Sabit(60_000))
        );
        assert_eq!(varsayilan(&GucKaynagi::AcZayif { watt: 60.0 }).hz_sessiz, None);
        assert_eq!(varsayilan(&GucKaynagi::AcGuclu { watt: None }).hz_sessiz, None);
    }

    #[test]
    fn varsayilan_profil_dayatmiyor() {
        for k in [
            GucKaynagi::AcGuclu { watt: None },
            GucKaynagi::AcZayif { watt: 60.0 },
            GucKaynagi::Pil,
        ] {
            assert_eq!(varsayilan(&k).profil, ProfilHedefi::Hatirla);
        }
    }

    #[test]
    fn ayristirma_gidip_geliyor() {
        for s in ["azami", "dokunma", "60000", "240000"] {
            assert_eq!(HzHedefi::ayristir(s).unwrap().yaz(), s);
        }
        for s in ["hatirla", "dokunma", "quiet", "balanced", "performance"] {
            assert_eq!(ProfilHedefi::ayristir(s).unwrap().yaz(), s);
        }
    }

    #[test]
    fn gecersiz_deger_reddediliyor() {
        assert!(HzHedefi::ayristir("saçma").is_none());
        assert!(ProfilHedefi::ayristir("saçma").is_none());
    }
}
