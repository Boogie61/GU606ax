//! `power-profiles-daemon` istemcisi.
//!
//! **Neden ppd üzerinden yazıyoruz** (§K2): ppd bus'ın sahibi kalır, GNOME ve
//! KDE'nin kendi güç widget'ları hiç dokunmadan çalışmaya devam eder. Bus adını
//! devralmak ppd'yi *taklit etmek* demek ve iki farklı masaüstü istemcisinin
//! beklentisini birden tutturmayı gerektirir.
//!
//! ⚠️ **Arayüz adı** `org.freedesktop.UPower.PowerProfiles`. Eski belgelerdeki
//! `net.hadess.PowerProfiles` **arayüzü ppd 0.30'da yok** — yalnız eski nesne
//! yolu (`/net/hadess/PowerProfiles`) duruyor. Ölçüldü 2026-08-01:
//! ```text
//! net.hadess.PowerProfiles ActiveProfile → "gibi bir arabirim yok"
//! org.freedesktop.UPower.PowerProfiles ActiveProfile → s "performance"
//! ```

use zbus::blocking::{Connection, Proxy};

pub const ISIM: &str = "org.freedesktop.UPower.PowerProfiles";
pub const YOL: &str = "/org/freedesktop/UPower/PowerProfiles";
pub const ARAYUZ: &str = "org.freedesktop.UPower.PowerProfiles";

pub struct Ppd {
    proxy: Proxy<'static>,
}

impl Ppd {
    pub fn baglan() -> zbus::Result<Self> {
        let conn = Connection::system()?;
        Ok(Ppd { proxy: Proxy::new(&conn, ISIM, YOL, ARAYUZ)? })
    }

    pub fn aktif(&self) -> zbus::Result<String> {
        self.proxy.get_property("ActiveProfile")
    }

    pub fn ayarla(&self, profil: &str) -> zbus::Result<()> {
        // set_property fdo::Error döner; çağıranın tek bir hata tipi görmesi için sarılıyor.
        Ok(self.proxy.set_property("ActiveProfile", profil)?)
    }

    /// ppd'nin bir kolu düşürdüğünü bildirdiği alan (boş değilse sorun var).
    pub fn bozulmus(&self) -> zbus::Result<String> {
        self.proxy.get_property("PerformanceDegraded")
    }

    /// ppd'nin sunduğu profil adları. **Sıra önemlidir** — KDE powerdevil
    /// sıraya bağımlı (NixOS/nixpkgs#482325).
    pub fn profiller(&self) -> zbus::Result<Vec<String>> {
        let ham: Vec<std::collections::HashMap<String, zbus::zvariant::OwnedValue>> =
            self.proxy.get_property("Profiles")?;
        Ok(ham
            .iter()
            .filter_map(|m| m.get("Profile")?.downcast_ref::<String>().ok())
            .collect())
    }
}
