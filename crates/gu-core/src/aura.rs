//! Aura (klavye RGB) — asusd D-Bus sarmalayıcısı.
//!
//! **Sınır donanım değil, veri dosyasıydı.** `/usr/share/asusd/aura_support.ron`
//! içinde GU603/GU604/GU605 var, GU606 yok → asusd `basic_modes: [Static]`'e
//! düşüyordu. Dokuz satırlık `/etc/asusd/asusd_user_ledmodes.ron` bunu kaldırdı
//! ve `SupportedBasicModes` `[0]` → `[0,1,2,3,10]` oldu (2026-08-01, gözle teyitli).
//!
//! Nesne yolu **`/xyz/ljones/aura/19b6_2_4`** — eski belgelerdeki
//! `/xyz/ljones/asusd/aura/19b6` "Unknown object" döndürüyor.

use zbus::blocking::{Connection, Proxy};

pub const ISIM: &str = "xyz.ljones.Asusd";
pub const ARAYUZ: &str = "xyz.ljones.Aura";

pub struct Aura {
    proxy: Proxy<'static>,
}

impl Aura {
    /// Aura nesnesini **keşfederek** bağlan — yol ürün kimliğine göre değişiyor
    /// (`19b6_2_4`), sabit yazılmaz.
    pub fn baglan() -> zbus::Result<Self> {
        // asusd **system** bus'ta yaşıyor.
        let conn = Connection::system()?;
        for yol in Self::yollari_bul(&conn) {
            if let Ok(p) = Proxy::new(&conn, ISIM, yol.clone(), ARAYUZ)
                && p.get_property::<u32>("LedMode").is_ok()
            {
                return Ok(Aura { proxy: p });
            }
        }
        Err(zbus::Error::Unsupported)
    }

    fn yollari_bul(conn: &Connection) -> Vec<String> {
        // Introspect ile /xyz/ljones/aura altındaki çocukları bul.
        let mut bulunan = Vec::new();
        if let Ok(p) = Proxy::new(
            conn,
            ISIM,
            "/xyz/ljones/aura",
            "org.freedesktop.DBus.Introspectable",
        ) && let Ok(xml) = p.call::<_, _, String>("Introspect", &())
        {
            for parca in xml.split("<node name=\"").skip(1) {
                if let Some(ad) = parca.split('"').next() {
                    bulunan.push(format!("/xyz/ljones/aura/{ad}"));
                }
            }
        }
        bulunan
    }

    pub fn mod_no(&self) -> zbus::Result<u32> {
        self.proxy.get_property("LedMode")
    }

    pub fn mod_ayarla(&self, m: u32) -> zbus::Result<()> {
        Ok(self.proxy.set_property("LedMode", m)?)
    }

    /// asusd'nin **gerçekten desteklediğini bildirdiği** modlar.
    /// `[0]` dönüyorsa veri dosyası eksik demektir.
    pub fn desteklenen(&self) -> zbus::Result<Vec<u32>> {
        self.proxy.get_property("SupportedBasicModes")
    }

    pub fn parlaklik(&self) -> zbus::Result<u32> {
        self.proxy.get_property("Brightness")
    }

    pub fn desteklenen_parlaklik(&self) -> zbus::Result<Vec<u32>> {
        self.proxy.get_property("SupportedBrightness")
    }

    /// Etkin efektin tüm verisi: `(mod, bölge, renk1, renk2, hız, yön)`.
    ///
    /// ⚠️ Yazarken **mod alanı da gider** — yani rengi değiştirmek için önce
    /// okuyup sonra geri yazmak gerekir, yoksa mod da sıfırlanır.
    pub fn efekt(&self) -> zbus::Result<Efekt> {
        let d: EfektHam = self.proxy.get_property("LedModeData")?;
        Ok(Efekt::from(d))
    }

    pub fn efekt_ayarla(&self, e: &Efekt) -> zbus::Result<()> {
        Ok(self.proxy.set_property("LedModeData", e.ham())?)
    }

    /// Yaz ve **etkisini doğrula** — asusd özelliği asenkron uyguluyor.
    ///
    /// Ölçüldü 2026-08-01: `set_property` hemen dönüyor ama `LedModeData` geri
    /// okuması bir süre **eski değeri** veriyor. Tek örnekleme "yazma tutmadı"
    /// yanılgısı üretir; profil tarafındaki aynı yarışın Aura hâli.
    ///
    /// Dönen: gerçekten okunan efekt. Beklenenle aynıysa yazma etkili olmuştur.
    pub fn efekt_ayarla_dogrula(&self, e: &Efekt, azami_ms: u64) -> zbus::Result<Efekt> {
        self.efekt_ayarla(e)?;
        const ADIM: u64 = 40;
        let mut gecen = 0;
        loop {
            let okunan = self.efekt()?;
            if (okunan.renk1, okunan.renk2, &okunan.hiz, &okunan.yon)
                == (e.renk1, e.renk2, &e.hiz, &e.yon)
                || gecen >= azami_ms
            {
                return Ok(okunan);
            }
            std::thread::sleep(std::time::Duration::from_millis(ADIM));
            gecen += ADIM;
        }
    }

    /// Yalnız rengi değiştir — mod, hız ve yön korunur.
    pub fn renk_ayarla(&self, renk1: Option<Rgb>, renk2: Option<Rgb>) -> zbus::Result<Efekt> {
        let mut e = self.efekt()?;
        if let Some(r) = renk1 {
            e.renk1 = r;
        }
        if let Some(r) = renk2 {
            e.renk2 = r;
        }
        self.efekt_ayarla_dogrula(&e, 1200)
    }

    pub fn hiz_ayarla(&self, hiz: &str) -> zbus::Result<Efekt> {
        let mut e = self.efekt()?;
        e.hiz = hiz.to_string();
        self.efekt_ayarla_dogrula(&e, 1200)
    }

    pub fn yon_ayarla(&self, yon: &str) -> zbus::Result<Efekt> {
        let mut e = self.efekt()?;
        e.yon = yon.to_string();
        self.efekt_ayarla_dogrula(&e, 1200)
    }

    /// Her modun **kendi kayıtlı** rengi var — asusd mod başına saklıyor.
    pub fn tum_efektler(&self) -> zbus::Result<Vec<(u32, Efekt)>> {
        let m: std::collections::HashMap<u32, EfektHam> =
            self.proxy.call("AllModeData", &())?;
        let mut v: Vec<(u32, Efekt)> = m.into_iter().map(|(k, d)| (k, Efekt::from(d))).collect();
        v.sort_by_key(|(k, _)| *k);
        Ok(v)
    }

    pub fn parlaklik_ayarla(&self, p: u32) -> zbus::Result<()> {
        Ok(self.proxy.set_property("Brightness", p)?)
    }

    /// Desteklenen modlar arasında sıradakine geç. Dönen: yeni mod.
    pub fn dongu(&self) -> zbus::Result<u32> {
        let modlar = self.desteklenen()?;
        if modlar.is_empty() {
            return Err(zbus::Error::Unsupported);
        }
        let simdiki = self.mod_no().unwrap_or(modlar[0]);
        let i = modlar.iter().position(|&m| m == simdiki).unwrap_or(usize::MAX);
        let yeni = modlar[i.wrapping_add(1) % modlar.len()];
        self.mod_ayarla(yeni)?;
        Ok(yeni)
    }
}

pub type Rgb = (u8, u8, u8);
/// D-Bus'taki ham biçim: `(uu(yyy)(yyy)ss)`.
type EfektHam = (u32, u32, Rgb, Rgb, String, String);

/// Bir efektin tam tanımı. `renk2` yalnız iki renkli efektlerde (Nefes, Yıldız)
/// anlamlı; tek renkli efektlerde yazılır ama kullanılmaz.
#[derive(Debug, Clone, PartialEq)]
pub struct Efekt {
    pub mod_no: u32,
    pub bolge: u32,
    pub renk1: Rgb,
    pub renk2: Rgb,
    pub hiz: String,
    pub yon: String,
}

impl From<EfektHam> for Efekt {
    fn from(d: EfektHam) -> Self {
        Efekt { mod_no: d.0, bolge: d.1, renk1: d.2, renk2: d.3, hiz: d.4, yon: d.5 }
    }
}

impl Efekt {
    fn ham(&self) -> EfektHam {
        (
            self.mod_no,
            self.bolge,
            self.renk1,
            self.renk2,
            self.hiz.clone(),
            self.yon.clone(),
        )
    }
}

pub const HIZLAR: [&str; 3] = ["Low", "Med", "High"];
pub const YONLER: [&str; 4] = ["Right", "Left", "Up", "Down"];

/// `ff0000` / `#ff0000` → `(255, 0, 0)`.
pub fn hex_coz(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&s[0..2], 16).ok()?,
        u8::from_str_radix(&s[2..4], 16).ok()?,
        u8::from_str_radix(&s[4..6], 16).ok()?,
    ))
}

pub fn hex_yaz(r: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", r.0, r.1, r.2)
}

/// Bu efekt ikinci rengi kullanıyor mu.
pub fn iki_renkli(mod_no: u32) -> bool {
    matches!(mod_no, 1 | 4) // Nefes, Yıldız
}

/// Bu efekt hız parametresi kullanıyor mu.
pub fn hizli(mod_no: u32) -> bool {
    !matches!(mod_no, 0) // Sabit dışında hepsi
}

/// Mod numarasının insan okunur adı (asusctl `AuraModeNum` enum'u).
/// Bilinmeyen numara için ham sayı döner — uydurma yapılmaz.
pub fn mod_adi(m: u32) -> String {
    match m {
        0 => "Sabit".into(),
        1 => "Nefes".into(),
        2 => "Gökkuşağı döngü".into(),
        3 => "Gökkuşağı dalga".into(),
        4 => "Yıldız".into(),
        5 => "Yağmur".into(),
        6 => "Vurgu".into(),
        7 => "Lazer".into(),
        8 => "Dalgacık".into(),
        10 => "Nabız".into(),
        11 => "Kuyruklu yıldız".into(),
        12 => "Flaş".into(),
        n => format!("mod {n}"),
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn hex_gidip_geliyor() {
        for h in ["ff0000", "00ff00", "0000ff", "a5c3e1", "000000", "ffffff"] {
            assert_eq!(hex_yaz(hex_coz(h).unwrap()), h);
        }
    }

    #[test]
    fn hex_bicimleri() {
        assert_eq!(hex_coz("#ff8800"), Some((255, 136, 0)));
        assert_eq!(hex_coz(" ff8800 "), Some((255, 136, 0)));
        assert_eq!(hex_coz("ff88"), None, "kısa dize reddedilmeli");
        assert_eq!(hex_coz("zzzzzz"), None);
    }

    #[test]
    fn iki_renkli_yalniz_nefes_ve_yildiz() {
        assert!(iki_renkli(1));
        assert!(iki_renkli(4));
        for m in [0, 2, 3, 10] {
            assert!(!iki_renkli(m), "mod {m} tek renkli olmalı");
        }
    }

    #[test]
    fn sabit_efekt_hiz_kullanmiyor() {
        assert!(!hizli(0));
        assert!(hizli(1));
        assert!(hizli(3));
    }
}
