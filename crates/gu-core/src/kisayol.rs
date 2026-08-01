//! Donanım tuşu → komut bağlaması.
//!
//! **[ÖLÇÜM 2026-08-01, `xkbcli interactive-wayland`]** — iki tuş, iki ayrı keysym:
//!
//! | tuş | keycode | keysym | evdev |
//! |---|---|---|---|
//! | ROG | `I156` | `XF86Launch1` | `KEY_PROG1` (148) |
//! | Fn+F4 | `I210` | `XF86Launch3` | `KEY_PROG3` (202) |
//!
//! Bu ölçüm bir planı iptal etti: "ikisini de profil döngüsüne bağla" yaklaşımı
//! Fn+F4'ü gasp ederdi. İkisi ayrı işlere bağlanıyor.
//!
//! Fn+F5, Fn+F2, Fn+F3 **bağlanamaz** — `hid-asus` `asus_raw_event()` içinde
//! `return -1` ile HID seviyesinde yutuluyor, evdev'e hiç çıkmıyor.
//!
//! Arka uç seçimi `XDG_CURRENT_DESKTOP` ile **değil**, D-Bus adı yoklamasıyla
//! yapılır (§8.2 kural 11). KDE'de yerel `kglobalaccel` yolu **yazılmıyor**;
//! orada XDG portalı kullanılır (alt sınır Plasma 6.5+).

use std::process::Command;

/// Bağlanabilir donanım tuşları. Yalnız `XF86Launch1..4` — `_EVDEVK` keysym'leri
/// KDE'de sessizce boş kısayola dönüşüyor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tus {
    /// ROG tuşu.
    Rog,
    /// Fn+F4 — ASUS'ta klavye aydınlatma tuşu.
    FnF4,
}

impl Tus {
    pub fn keysym(&self) -> &'static str {
        match self {
            Tus::Rog => "XF86Launch1",
            Tus::FnF4 => "XF86Launch3",
        }
    }

    pub fn kimlik(&self) -> &'static str {
        match self {
            Tus::Rog => "gu-rog",
            Tus::FnF4 => "gu-fnf4",
        }
    }

    pub fn aciklama(&self) -> &'static str {
        match self {
            Tus::Rog => "ROG tuşu — güç profili döngüsü",
            Tus::FnF4 => "Fn+F4 — Aura efekt döngüsü",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Baglama {
    /// Bağlı ve komutu bizim.
    Bizim(String),
    /// Bağlı ama başkasının — **gasp edilmez**, kullanıcıya bildirilir.
    Baskasinin { ad: String, komut: String },
    Yok,
}

pub trait KisayolArkaUcu {
    fn ad(&self) -> &'static str;
    /// Bu arka uç canlı doğrulanmış mı, yoksa kör mü yazıldı (§K4c).
    fn dogrulanmis(&self) -> bool;
    fn durum(&self, t: Tus) -> Baglama;
    fn kur(&self, t: Tus, komut: &str) -> Result<(), String>;
    fn kaldir(&self, t: Tus) -> Result<(), String>;
}

// ---------------------------------------------------------------- GNOME
const SEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const ALT_SEMA: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const YOL_ONEK: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings";

pub struct GnomeYerel;

impl GnomeYerel {
    /// GNOME ayar arka ucu var mı — **ad yoklaması**, ortam değişkeni değil.
    pub fn mevcut() -> bool {
        Command::new("gsettings")
            .args(["get", SEMA, "custom-keybindings"])
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn yol(t: Tus) -> String {
        format!("{YOL_ONEK}/{}/", t.kimlik())
    }

    fn gs(args: &[&str]) -> Result<String, String> {
        let o = Command::new("gsettings")
            .args(args)
            .output()
            .map_err(|e| format!("gsettings çalıştırılamadı: {e}"))?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn liste() -> Vec<String> {
        let ham = Self::gs(&["get", SEMA, "custom-keybindings"]).unwrap_or_default();
        ham.trim_start_matches('@')
            .trim_start_matches("as ")
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .map(|s| s.trim().trim_matches('\'').to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn liste_yaz(yollar: &[String]) -> Result<(), String> {
        let g = if yollar.is_empty() {
            "@as []".to_string()
        } else {
            format!(
                "[{}]",
                yollar.iter().map(|y| format!("'{y}'")).collect::<Vec<_>>().join(", ")
            )
        };
        Self::gs(&["set", SEMA, "custom-keybindings", &g]).map(|_| ())
    }

    fn alan(yol: &str, anahtar: &str) -> String {
        Self::gs(&["get", &format!("{ALT_SEMA}:{yol}"), anahtar])
            .unwrap_or_default()
            .trim_matches('\'')
            .to_string()
    }
}

impl KisayolArkaUcu for GnomeYerel {
    fn ad(&self) -> &'static str {
        "gnome-gsettings"
    }

    /// Bu makinede canlı doğrulandı.
    fn dogrulanmis(&self) -> bool {
        true
    }

    fn durum(&self, t: Tus) -> Baglama {
        let yol = Self::yol(t);
        if !Self::liste().contains(&yol) {
            // Başkası aynı keysym'i tutuyor olabilir — tüm girdileri tara.
            for baska in Self::liste() {
                if Self::alan(&baska, "binding") == t.keysym() {
                    return Baglama::Baskasinin {
                        ad: Self::alan(&baska, "name"),
                        komut: Self::alan(&baska, "command"),
                    };
                }
            }
            return Baglama::Yok;
        }
        Baglama::Bizim(Self::alan(&yol, "command"))
    }

    fn kur(&self, t: Tus, komut: &str) -> Result<(), String> {
        if let Baglama::Baskasinin { ad, komut } = self.durum(t) {
            return Err(format!(
                "{} zaten '{ad}' tarafından tutuluyor ({komut}) — gasp edilmedi",
                t.keysym()
            ));
        }
        let yol = Self::yol(t);
        let alt = format!("{ALT_SEMA}:{yol}");
        Self::gs(&["set", &alt, "name", t.aciklama()])?;
        Self::gs(&["set", &alt, "command", komut])?;
        Self::gs(&["set", &alt, "binding", t.keysym()])?;

        let mut l = Self::liste();
        if !l.contains(&yol) {
            l.push(yol);
            Self::liste_yaz(&l)?;
        }
        Ok(())
    }

    fn kaldir(&self, t: Tus) -> Result<(), String> {
        let yol = Self::yol(t);
        let l: Vec<String> = Self::liste().into_iter().filter(|y| *y != yol).collect();
        Self::liste_yaz(&l)?;
        let alt = format!("{ALT_SEMA}:{yol}");
        for a in ["name", "command", "binding"] {
            let _ = Self::gs(&["reset", &alt, a]);
        }
        Ok(())
    }
}

/// Yetenek yoklamasıyla arka uç seç. Bulunamazsa `None` — hata değil,
/// özellik sessizce gizlenir (§8.2 kural 11).
pub fn arka_uc_sec() -> Option<Box<dyn KisayolArkaUcu>> {
    GnomeYerel::mevcut().then(|| Box::new(GnomeYerel) as Box<dyn KisayolArkaUcu>)
    // KDE: XdgPortalBackend — `gu ajan` ile Faz 2'de. KdeNativeBackend YAZILMAYACAK.
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn olculen_keysymler() {
        // xkbcli ile 2026-08-01'de ölçüldü. Değişirse bu test patlamalı.
        assert_eq!(Tus::Rog.keysym(), "XF86Launch1");
        assert_eq!(Tus::FnF4.keysym(), "XF86Launch3");
    }

    #[test]
    fn iki_tus_ayri_kimlikte() {
        assert_ne!(Tus::Rog.kimlik(), Tus::FnF4.kimlik());
        assert_ne!(Tus::Rog.keysym(), Tus::FnF4.keysym());
    }
}
