//! Visible feedback — notifications and (later) the OSD.
//!
//! Three measured desktop differences are written straight into the code:
//!
//! * `expire_timeout` is **ignored entirely on GNOME** — we cannot control the duration.
//! * `replaces_id` **does not bypass** KDE's `ExcessNotificationGeneration` limit;
//!   notifications in quick succession can be swallowed.
//! * on KDE an `urgency=2` (critical) notification **never dismisses itself** → critical
//!   is never used for a profile change.
//!
//! That is why `show()` returns a value: we **cannot know whether the notification
//! was seen**, only that it was accepted.

use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

/// Application id — must match the `.desktop` file's basename **exactly**
/// (the portal's `Registry.Register` requires it).
pub const APP_ID: &str = "dev.gu606ax.Gu";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShowResult {
    /// The server accepted it. **Visibility is not guaranteed.**
    Accepted(u32),
    /// There is no notification server, or it could not be reached.
    NoServer,
}

/// Icon name for a profile/effect.
///
/// **[MEASUREMENT 2026-08-01]** The `battery-profile-powersave-symbolic` and
/// `speedometer-symbolic` names the design suggested **resolve in no theme at all**.
/// The real Adwaita names are the three below — all present.
#[derive(Debug, Clone, Copy)]
pub enum Icon {
    Quiet,
    Balanced,
    Performance,
    Aura,
}

impl Icon {
    pub fn name(&self) -> &'static str {
        match self {
            Icon::Quiet => "power-profile-power-saver-symbolic",
            Icon::Balanced => "power-profile-balanced-symbolic",
            Icon::Performance => "power-profile-performance-symbolic",
            Icon::Aura => "keyboard-brightness-symbolic",
        }
    }
}

pub struct Notification {
    proxy: Proxy<'static>,
}

impl Notification {
    pub fn connect() -> zbus::Result<Self> {
        let conn = Connection::session()?;
        Ok(Notification {
            proxy: Proxy::new(
                &conn,
                "org.freedesktop.Notifications",
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
            )?,
        })
    }

    /// If `replaces_id` is given the same bubble is updated — pressing the ROG key
    /// three times does not pile up three notifications.
    pub fn show(
        &self,
        summary: &str,
        body: &str,
        icon: Icon,
        replaces_id: u32,
    ) -> ShowResult {
        let mut hints: HashMap<&str, Value> = HashMap::new();
        hints.insert("desktop-entry", Value::from(APP_ID));
        // urgency 0 = low. **Never 2 (critical)** — it never dismisses on KDE.
        hints.insert("urgency", Value::from(0u8));
        hints.insert("transient", Value::from(true));
        // KDE marks this as "user action feedback"; it expects a real boolean
        // variant, not a string.
        hints.insert("x-kde-user-action-feedback", Value::from(true));

        let result: zbus::Result<u32> = self.proxy.call(
            "Notify",
            &(
                "gu",
                replaces_id,
                icon.name(),
                summary,
                body,
                Vec::<&str>::new(),
                hints,
                2000i32, // GNOME ignores this, KDE honors it
            ),
        );

        match result {
            Ok(id) => ShowResult::Accepted(id),
            Err(_) => ShowResult::NoServer,
        }
    }
}

/// Runtime state directory — `replaces_id` and the intent lock live here.
pub fn runtime_dir() -> std::path::PathBuf {
    let root = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let d = std::path::Path::new(&root).join("gu");
    let _ = std::fs::create_dir_all(&d);
    d
}
