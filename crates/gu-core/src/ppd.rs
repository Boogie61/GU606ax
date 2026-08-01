//! `power-profiles-daemon` client.
//!
//! **Why we write through ppd** (§K2): ppd stays the owner of the bus, and the
//! GNOME and KDE power widgets keep working untouched. Taking over the bus name
//! means *impersonating* ppd, which would require satisfying the expectations of
//! two different desktop clients at once.
//!
//! ⚠️ **The interface name** is `org.freedesktop.UPower.PowerProfiles`. The
//! `net.hadess.PowerProfiles` **interface from the old documents does not exist in
//! ppd 0.30** — only the old object path (`/net/hadess/PowerProfiles`) remains.
//! Measured 2026-08-01:
//! ```text
//! net.hadess.PowerProfiles ActiveProfile → "no such interface"
//! org.freedesktop.UPower.PowerProfiles ActiveProfile → s "performance"
//! ```

use zbus::blocking::{Connection, Proxy};

pub const NAME: &str = "org.freedesktop.UPower.PowerProfiles";
pub const PATH: &str = "/org/freedesktop/UPower/PowerProfiles";
pub const INTERFACE: &str = "org.freedesktop.UPower.PowerProfiles";

pub struct Ppd {
    proxy: Proxy<'static>,
}

impl Ppd {
    pub fn connect() -> zbus::Result<Self> {
        let conn = Connection::system()?;
        Ok(Ppd { proxy: Proxy::new(&conn, NAME, PATH, INTERFACE)? })
    }

    pub fn active(&self) -> zbus::Result<String> {
        self.proxy.get_property("ActiveProfile")
    }

    pub fn set(&self, profile: &str) -> zbus::Result<()> {
        // set_property returns an fdo::Error; it is wrapped so the caller sees a single error type.
        Ok(self.proxy.set_property("ActiveProfile", profile)?)
    }

    /// The field where ppd reports that it dropped a lever (non-empty means trouble).
    pub fn degraded(&self) -> zbus::Result<String> {
        self.proxy.get_property("PerformanceDegraded")
    }

    /// The profile names ppd offers. **The order matters** — KDE powerdevil
    /// depends on it (NixOS/nixpkgs#482325).
    pub fn profiles(&self) -> zbus::Result<Vec<String>> {
        let raw: Vec<std::collections::HashMap<String, zbus::zvariant::OwnedValue>> =
            self.proxy.get_property("Profiles")?;
        Ok(raw
            .iter()
            .filter_map(|m| m.get("Profile")?.downcast_ref::<String>().ok())
            .collect())
    }
}
