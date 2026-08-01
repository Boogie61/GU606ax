//! Görünür geri bildirim — bildirim ve (ilerde) OSD.
//!
//! Üç ölçülmüş masaüstü farkı doğrudan koda yazılıyor:
//!
//! * `expire_timeout` **GNOME'da tamamen yok sayılıyor** — süreyi biz yönetemeyiz.
//! * KDE'nin `ExcessNotificationGeneration` kısıtını `replaces_id` **atlatmıyor**;
//!   hızlı ardışık bildirim yutulabilir.
//! * KDE'de `urgency=2` (critical) bildirimi **hiç söndürmüyor** → profil
//!   değişiminde asla critical kullanılmaz.
//!
//! Bu yüzden `goster()` bir dönüş değeri veriyor: bildirimin **görünüp
//! görünmediğini bilemeyiz**, yalnız kabul edildiğini biliriz.

use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

/// Uygulama kimliği — `.desktop` dosyasının basename'iyle **birebir** aynı
/// olmak zorunda (portal `Registry.Register` bunu şart koşuyor).
pub const APP_ID: &str = "dev.gu606ax.Gu";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GosterimSonucu {
    /// Sunucu kabul etti. **Görünürlük garanti değil.**
    Kabul(u32),
    /// Bildirim sunucusu yok ya da erişilemedi.
    SunucuYok,
}

/// Profil/efekt için ikon adı.
///
/// **[ÖLÇÜM 2026-08-01]** Tasarımın önerdiği `battery-profile-powersave-symbolic`
/// ve `speedometer-symbolic` **hiçbir temada çözülmüyor**. Adwaita'daki gerçek
/// adlar aşağıdaki üçü — hepsi mevcut.
#[derive(Debug, Clone, Copy)]
pub enum Ikon {
    Sessiz,
    Dengeli,
    Performans,
    Aura,
}

impl Ikon {
    pub fn ad(&self) -> &'static str {
        match self {
            Ikon::Sessiz => "power-profile-power-saver-symbolic",
            Ikon::Dengeli => "power-profile-balanced-symbolic",
            Ikon::Performans => "power-profile-performance-symbolic",
            Ikon::Aura => "keyboard-brightness-symbolic",
        }
    }
}

pub struct Bildirim {
    proxy: Proxy<'static>,
}

impl Bildirim {
    pub fn baglan() -> zbus::Result<Self> {
        let conn = Connection::session()?;
        Ok(Bildirim {
            proxy: Proxy::new(
                &conn,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            )?,
        })
    }

    /// `replaces_id` verilirse aynı balon güncellenir — ROG tuşuna üç kez basınca
    /// üç bildirim birikmez.
    pub fn goster(
        &self,
        ozet: &str,
        govde: &str,
        ikon: Ikon,
        replaces_id: u32,
    ) -> GosterimSonucu {
        let mut ipuclari: HashMap<&str, Value> = HashMap::new();
        ipuclari.insert("desktop-entry", Value::from(APP_ID));
        // urgency 0 = low. **Asla 2 (critical)** — KDE'de hiç sönmüyor.
        ipuclari.insert("urgency", Value::from(0u8));
        ipuclari.insert("transient", Value::from(true));
        // KDE bunu "kullanıcı eylemi geri bildirimi" olarak işaretliyor; gerçek
        // boolean varyantı bekliyor, dize değil.
        ipuclari.insert("x-kde-user-action-feedback", Value::from(true));

        let sonuc: zbus::Result<u32> = self.proxy.call(
            "Notify",
            &(
                "gu",
                replaces_id,
                ikon.ad(),
                ozet,
                govde,
                Vec::<&str>::new(),
                ipuclari,
                2000i32, // GNOME yok sayıyor, KDE uyguluyor
            ),
        );

        match sonuc {
            Ok(id) => GosterimSonucu::Kabul(id),
            Err(_) => GosterimSonucu::SunucuYok,
        }
    }
}

/// Çalışma zamanı durum dizini — `replaces_id` ve niyet kilidi burada.
pub fn calisma_dizini() -> std::path::PathBuf {
    let kok = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let d = std::path::Path::new(&kok).join("gu");
    let _ = std::fs::create_dir_all(&d);
    d
}
