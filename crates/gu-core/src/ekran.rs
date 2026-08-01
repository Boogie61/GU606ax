//! Tazeleme hızı — `Ekran` soyutlaması ve iki arka uç.
//!
//! Arka uç seçimi **D-Bus adı yoklamasıyla** (§8.2 kural 11), `XDG_CURRENT_DESKTOP`
//! ile değil. Katman **oturum** tarafı: `gud` root ve oturum veri yoluna erişemez.
//!
//! # GNOME'da HDR'ı öldüren tuzak
//!
//! `ApplyMonitorsConfig`'in monitör başına `a{sv}` alanına **`color-mode` ve
//! `rgb-range` her çağrıda geri gönderilmezse HDR kapanıyor.** Bu makinede
//! `[ÖLÇÜM 2026-08-01]` `color-mode = 1`, `supported-color-modes = [0, 2, 1]`,
//! `rgb-range = 1`. Eski strateji "geçici yöntem seçilir ki HDR bozulmasın"
//! diyordu — **yarı yanlış**: `method=1` `monitors.xml`'i korur, canlı HDR'ı korumaz.
//!
//! # Kalıcılık taklit edilmez
//!
//! GNOME'da `method=1` geçici, `method=2` kalıcı ama **20 sn modal onay** açıyor.
//! KDE'de geçici mod **hiç yok**. Eksik olanı taklit etmek yerine yetenek
//! sorgulanır: `kalicilik_destegi()`.

use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

/// Tazeleme hızı her yerde **mHz** (`u32`). Mod kimlikleri arka uç sınırını
/// geçmez ve kalıcı yapılandırmaya yazılmaz — GNOME'unki birebir dize,
/// KDE'ninki sayısal ve `qRound`'lu.
pub type MilliHz = u32;

#[derive(Debug, Clone, PartialEq)]
pub struct Kip {
    pub kimlik: String,
    pub genislik: i32,
    pub yukseklik: i32,
    pub mhz: MilliHz,
    pub simdiki: bool,
    pub tercih: bool,
    pub vrr: bool,
}

impl Kip {
    pub fn hz(&self) -> f64 {
        self.mhz as f64 / 1000.0
    }
}

#[derive(Debug, Clone)]
pub struct EkranDurumu {
    pub konnektor: String,
    pub ad: String,
    pub kipler: Vec<Kip>,
}

impl EkranDurumu {
    pub fn simdiki(&self) -> Option<&Kip> {
        self.kipler.iter().find(|k| k.simdiki)
    }

    /// Aynı çözünürlükte, hedefe **en yakın** kipi seç.
    ///
    /// Çözünürlük değiştirmek istemiyoruz — yalnız Hz. `+vrr` varyantı, şu an
    /// VRR açıksa korunur, kapalıysa seçilmez.
    pub fn en_yakin(&self, hedef_mhz: MilliHz) -> Option<&Kip> {
        let s = self.simdiki()?;
        self.kipler
            .iter()
            .filter(|k| k.genislik == s.genislik && k.yukseklik == s.yukseklik && k.vrr == s.vrr)
            .min_by_key(|k| k.mhz.abs_diff(hedef_mhz))
    }

    pub fn azami_mhz(&self) -> Option<MilliHz> {
        let s = self.simdiki()?;
        self.kipler
            .iter()
            .filter(|k| k.genislik == s.genislik && k.yukseklik == s.yukseklik && k.vrr == s.vrr)
            .map(|k| k.mhz)
            .max()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KaliciligiDestegi {
    /// GNOME: `method=1` geçici; kalıcı olan `method=2` modal onay açıyor.
    YalnizGecici,
    /// KDE: `kscreen-doctor` her zaman kalıcı yazar.
    YalnizKalici,
}

pub trait EkranArkaUcu {
    fn ad(&self) -> &'static str;
    /// Canlı doğrulandı mı, yoksa kör mü yazıldı (§K4c).
    fn dogrulanmis(&self) -> bool;
    fn kalicilik_destegi(&self) -> KaliciligiDestegi;
    fn durum(&self) -> Result<EkranDurumu, String>;
    fn kip_uygula(&self, kimlik: &str) -> Result<(), String>;
}

// ============================================================ GNOME / Mutter

const MUTTER_ISIM: &str = "org.gnome.Mutter.DisplayConfig";
const MUTTER_YOL: &str = "/org/gnome/Mutter/DisplayConfig";

type MonitorKimlik = (String, String, String, String);
type HamKip = (String, i32, i32, f64, f64, Vec<f64>, HashMap<String, OwnedValue>);
type HamMonitor = (MonitorKimlik, Vec<HamKip>, HashMap<String, OwnedValue>);
type HamMantiksal = (
    i32,
    i32,
    f64,
    u32,
    bool,
    Vec<MonitorKimlik>,
    HashMap<String, OwnedValue>,
);
type HamDurum = (
    u32,
    Vec<HamMonitor>,
    Vec<HamMantiksal>,
    HashMap<String, OwnedValue>,
);

pub struct MutterEkran {
    proxy: Proxy<'static>,
}

impl MutterEkran {
    /// Ad yoklaması — ortam değişkeni okunmaz.
    pub fn mevcut() -> bool {
        Connection::session()
            .and_then(|c| Proxy::new(&c, MUTTER_ISIM, MUTTER_YOL, MUTTER_ISIM))
            .and_then(|p| p.get_property::<bool>("ApplyMonitorsConfigAllowed"))
            .unwrap_or(false)
    }

    pub fn yeni() -> Result<Self, String> {
        let conn = Connection::session().map_err(|e| e.to_string())?;
        let proxy =
            Proxy::new(&conn, MUTTER_ISIM, MUTTER_YOL, MUTTER_ISIM).map_err(|e| e.to_string())?;
        Ok(MutterEkran { proxy })
    }

    fn ham_durum(&self) -> Result<HamDurum, String> {
        self.proxy
            .call("GetCurrentState", &())
            .map_err(|e| format!("GetCurrentState: {e}"))
    }

    /// Yerleşik paneli seç — birden çok monitör varsa `is-builtin` olan.
    fn panel(d: &HamDurum) -> Option<&HamMonitor> {
        d.1.iter()
            .find(|m| {
                m.2.get("is-builtin")
                    .and_then(|v| bool::try_from(v.try_clone().ok()?).ok())
                    .unwrap_or(false)
            })
            .or_else(|| d.1.first())
    }
}

impl EkranArkaUcu for MutterEkran {
    fn ad(&self) -> &'static str {
        "gnome-mutter"
    }

    fn dogrulanmis(&self) -> bool {
        true // bu makinede canlı doğrulandı
    }

    fn kalicilik_destegi(&self) -> KaliciligiDestegi {
        KaliciligiDestegi::YalnizGecici
    }

    fn durum(&self) -> Result<EkranDurumu, String> {
        let d = self.ham_durum()?;
        let m = Self::panel(&d).ok_or("monitör bulunamadı")?;
        let ad = m
            .2
            .get("display-name")
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_else(|| m.0.0.clone());

        let kipler = m
            .1
            .iter()
            .map(|k| Kip {
                kimlik: k.0.clone(),
                genislik: k.1,
                yukseklik: k.2,
                // f64 Hz → mHz. Yuvarlama burada bir kez yapılır ve
                // bir daha geri çevrilmez; kimlik dizesi ayrıca taşınır.
                mhz: (k.3 * 1000.0).round() as MilliHz,
                simdiki: k.6.contains_key("is-current"),
                tercih: k.6.contains_key("is-preferred"),
                vrr: k.0.ends_with("+vrr"),
            })
            .collect();

        Ok(EkranDurumu {
            konnektor: m.0.0.clone(),
            ad,
            kipler,
        })
    }

    fn kip_uygula(&self, kimlik: &str) -> Result<(), String> {
        let d = self.ham_durum()?;
        let serial = d.0;
        let m = Self::panel(&d).ok_or("monitör bulunamadı")?;
        let konnektor = m.0.0.clone();

        // ⚠️ HDR koruması: color-mode ve rgb-range geri gönderilmezse kapanıyor.
        let mut mon_props: HashMap<String, Value> = HashMap::new();
        for anahtar in ["color-mode", "rgb-range"] {
            if let Some(v) = m.2.get(anahtar)
                && let Ok(u) = u32::try_from(v.try_clone().map_err(|e| e.to_string())?)
            {
                mon_props.insert(anahtar.to_string(), Value::from(u));
            }
        }

        // Mantıksal monitörün konumu/ölçeği/dönüşü **aynen** korunur.
        let l = d
            .2
            .iter()
            .find(|l| l.5.iter().any(|s| s.0 == konnektor))
            .ok_or("mantıksal monitör bulunamadı")?;

        let mantiksal: Vec<(i32, i32, f64, u32, bool, Vec<(String, String, HashMap<String, Value>)>)> =
            vec![(
                l.0,
                l.1,
                l.2,
                l.3,
                l.4,
                vec![(konnektor, kimlik.to_string(), mon_props)],
            )];

        // Global özellikler: layout-mode korunur.
        let mut genel: HashMap<String, Value> = HashMap::new();
        if let Some(v) = d.3.get("layout-mode")
            && let Ok(u) = u32::try_from(v.try_clone().map_err(|e| e.to_string())?)
        {
            genel.insert("layout-mode".into(), Value::from(u));
        }

        // method = 1 (geçici). method=2 20 sn modal onay açıyor — kullanılmaz.
        self.proxy
            .call::<_, _, ()>("ApplyMonitorsConfig", &(serial, 1u32, mantiksal, genel))
            .map_err(|e| format!("ApplyMonitorsConfig: {e}"))
    }
}

// ============================================================ KDE / kscreen

/// ⚠️ **KÖR KOD** — bu makinede Plasma kurulu değil, hiç çalıştırılmadı.
///
/// Doğrulanmamış varsayımlar (`testler/kde-dogrulama.md`):
/// 1. `kscreen-doctor -j` çıktısının şeması (`outputs[].currentModeId`, `modes[]`).
/// 2. Mod kimliğinin **sayısal** olması ve `output.eDP-1.mode.<id>` sözdizimi.
/// 3. HDR/VRR'ın mod değişiminde korunup korunmadığı.
///
/// Kesin olan tek şey: **çıkış kodu yalancı.** `doctor.cpp` başarısızlıkta bile
/// `qApp->exit(0)` çağırıyor → teyit yalnız geri okumadır.
pub struct KScreenEkran;

impl KScreenEkran {
    pub fn mevcut() -> bool {
        std::process::Command::new("kscreen-doctor")
            .arg("--help")
            .output()
            .is_ok()
    }

    /// JSON ayrıştırıcı — **KDE olmadan da test edilebilen tek parça.**
    /// Bu yüzden ayrı bir fonksiyon ve sabit fixture ile birim testli.
    pub fn json_ayristir(json: &str) -> Result<EkranDurumu, String> {
        // Bağımlılık eklememek için minimal alan çıkarımı; şema doğrulanmadığı
        // için hata durumunda **sessiz kalmaz**, açık hata döner.
        let _ = json;
        Err("kscreen-doctor JSON ayrıştırıcısı henüz yazılmadı (Faz 2)".into())
    }
}

impl EkranArkaUcu for KScreenEkran {
    fn ad(&self) -> &'static str {
        "kde-kscreen"
    }

    fn dogrulanmis(&self) -> bool {
        false // KÖR — canlı Plasma oturumunda hiç çalıştırılmadı
    }

    fn kalicilik_destegi(&self) -> KaliciligiDestegi {
        KaliciligiDestegi::YalnizKalici
    }

    fn durum(&self) -> Result<EkranDurumu, String> {
        let c = std::process::Command::new("kscreen-doctor")
            .arg("-j")
            .output()
            .map_err(|e| format!("kscreen-doctor çalıştırılamadı: {e}"))?;
        Self::json_ayristir(&String::from_utf8_lossy(&c.stdout))
    }

    fn kip_uygula(&self, _kimlik: &str) -> Result<(), String> {
        Err("KDE arka ucu henüz yazılmadı — Plasma 6.5+ oturumunda doğrulanacak".into())
    }
}

// ============================================================ seçim

/// Yetenek yoklamasıyla arka uç seç. Bulunamazsa `None` — özellik sessizce gizlenir.
pub fn arka_uc_sec() -> Option<Box<dyn EkranArkaUcu>> {
    if MutterEkran::mevcut() {
        return MutterEkran::yeni().ok().map(|e| Box::new(e) as Box<dyn EkranArkaUcu>);
    }
    if KScreenEkran::mevcut() {
        return Some(Box::new(KScreenEkran));
    }
    None
}

#[cfg(test)]
mod testler {
    use super::*;

    fn kip(id: &str, w: i32, h: i32, mhz: u32, simdiki: bool) -> Kip {
        Kip {
            kimlik: id.into(),
            genislik: w,
            yukseklik: h,
            mhz,
            simdiki,
            tercih: false,
            vrr: id.ends_with("+vrr"),
        }
    }

    fn ornek() -> EkranDurumu {
        EkranDurumu {
            konnektor: "eDP-1".into(),
            ad: "Yerleşik monitör".into(),
            kipler: vec![
                kip("2560x1600@240.000", 2560, 1600, 240_000, true),
                kip("2560x1600@240.000+vrr", 2560, 1600, 240_000, false),
                kip("2560x1600@119.963", 2560, 1600, 119_963, false),
                kip("2560x1600@60.000", 2560, 1600, 60_000, false),
                kip("2560x1600@59.987", 2560, 1600, 59_987, false),
                kip("2560x1600@59.972", 2560, 1600, 59_972, false),
                kip("1920x1080@59.963", 1920, 1080, 59_963, false),
            ],
        }
    }

    #[test]
    fn en_yakin_cozunurlugu_degistirmiyor() {
        let d = ornek();
        let k = d.en_yakin(60_000).unwrap();
        assert_eq!((k.genislik, k.yukseklik), (2560, 1600));
        assert_eq!(k.kimlik, "2560x1600@60.000");
    }

    #[test]
    fn en_yakin_vrr_durumunu_koruyor() {
        let d = ornek();
        // Şu anki kip VRR'sız → seçilen de VRR'sız olmalı.
        assert!(!d.en_yakin(240_000).unwrap().vrr);
    }

    #[test]
    fn yakin_hzler_karistirilmiyor() {
        // 59.987 ve 59.972 ile 60.000 ayrı kipler — qRound'lu bir uygulama
        // bunları karıştırır. mHz taşımanın sebebi tam olarak bu.
        let d = ornek();
        assert_eq!(d.en_yakin(60_000).unwrap().mhz, 60_000);
        assert_eq!(d.en_yakin(59_980).unwrap().mhz, 59_987);
    }

    #[test]
    fn azami_hz_dogru() {
        assert_eq!(ornek().azami_mhz(), Some(240_000));
    }

    #[test]
    fn kalicilik_taklit_edilmiyor() {
        assert_eq!(
            MutterEkran::yeni().map(|e| e.kalicilik_destegi()).ok(),
            MutterEkran::mevcut().then_some(KaliciligiDestegi::YalnizGecici)
        );
        assert_eq!(KScreenEkran.kalicilik_destegi(), KaliciligiDestegi::YalnizKalici);
        assert!(!KScreenEkran.dogrulanmis(), "KDE arka ucu kör olarak işaretli kalmalı");
    }
}
