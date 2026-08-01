//! Hardware key → command binding.
//!
//! **[MEASUREMENT 2026-08-01, `xkbcli interactive-wayland`]** — two keys, two distinct keysyms:
//!
//! | key | keycode | keysym | evdev |
//! |---|---|---|---|
//! | ROG | `I156` | `XF86Launch1` | `KEY_PROG1` (148) |
//! | Fn+F4 | `I210` | `XF86Launch3` | `KEY_PROG3` (202) |
//!
//! This measurement cancelled a plan: the "bind both to the profile cycle" approach
//! would have hijacked Fn+F4. The two are bound to separate jobs.
//!
//! Fn+F5, Fn+F2 and Fn+F3 **cannot be bound** — `hid-asus` swallows them at the HID
//! level with `return -1` inside `asus_raw_event()`, so they never reach evdev.
//!
//! The backend is chosen by D-Bus name probe, **not** by `XDG_CURRENT_DESKTOP`
//! (§8.2 rule 11). On KDE the native `kglobalaccel` path is **not written**; the XDG
//! portal is used there instead (lower bound Plasma 6.5+).

use std::process::Command;

/// The bindable hardware keys. Only `XF86Launch1..4` — `_EVDEVK` keysyms silently
/// turn into an empty shortcut on KDE.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    /// The ROG key.
    Rog,
    /// Fn+F4 — the keyboard backlight key on ASUS.
    FnF4,
}

impl Key {
    pub fn keysym(&self) -> &'static str {
        match self {
            Key::Rog => "XF86Launch1",
            Key::FnF4 => "XF86Launch3",
        }
    }

    pub fn id(&self) -> &'static str {
        match self {
            Key::Rog => "gu-rog",
            Key::FnF4 => "gu-fnf4",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            Key::Rog => "ROG key — power profile cycle",
            Key::FnF4 => "Fn+F4 — Aura effect cycle",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Binding {
    /// Bound, and the command is ours.
    Ours(String),
    /// Bound but owned by someone else — **never hijacked**, the user is told.
    Foreign { name: String, command: String },
    Unbound,
}

pub trait ShortcutBackend {
    fn name(&self) -> &'static str;
    /// Is this backend live-verified, or was it written blind (§K4c).
    fn verified(&self) -> bool;
    fn status(&self, t: Key) -> Binding;
    fn install(&self, t: Key, command: &str) -> Result<(), String>;
    fn remove(&self, t: Key) -> Result<(), String>;
}

// ---------------------------------------------------------------- GNOME
const SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const SUB_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const PATH_PREFIX: &str = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings";

pub struct GnomeNative;

impl GnomeNative {
    /// Is the GNOME settings backend present — a **name probe**, not an environment variable.
    pub fn available() -> bool {
        Command::new("gsettings")
            .args(["get", SCHEMA, "custom-keybindings"])
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn path(t: Key) -> String {
        format!("{PATH_PREFIX}/{}/", t.id())
    }

    fn gs(args: &[&str]) -> Result<String, String> {
        let o = Command::new("gsettings")
            .args(args)
            .output()
            .map_err(|e| format!("could not run gsettings: {e}"))?;
        if !o.status.success() {
            return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
    }

    fn list() -> Vec<String> {
        let raw = Self::gs(&["get", SCHEMA, "custom-keybindings"]).unwrap_or_default();
        raw.trim_start_matches('@')
            .trim_start_matches("as ")
            .trim_matches(|c| c == '[' || c == ']')
            .split(',')
            .map(|s| s.trim().trim_matches('\'').to_string())
            .filter(|s| !s.is_empty())
            .collect()
    }

    fn write_list(paths: &[String]) -> Result<(), String> {
        let g = if paths.is_empty() {
            "@as []".to_string()
        } else {
            format!(
                "[{}]",
                paths.iter().map(|y| format!("'{y}'")).collect::<Vec<_>>().join(", ")
            )
        };
        Self::gs(&["set", SCHEMA, "custom-keybindings", &g]).map(|_| ())
    }

    fn field(path: &str, key: &str) -> String {
        Self::gs(&["get", &format!("{SUB_SCHEMA}:{path}"), key])
            .unwrap_or_default()
            .trim_matches('\'')
            .to_string()
    }
}

impl ShortcutBackend for GnomeNative {
    fn name(&self) -> &'static str {
        "gnome-gsettings"
    }

    /// Live-verified on this machine.
    fn verified(&self) -> bool {
        true
    }

    fn status(&self, t: Key) -> Binding {
        let path = Self::path(t);
        if !Self::list().contains(&path) {
            // Someone else may hold the same keysym — scan every entry.
            for other in Self::list() {
                if Self::field(&other, "binding") == t.keysym() {
                    return Binding::Foreign {
                        name: Self::field(&other, "name"),
                        command: Self::field(&other, "command"),
                    };
                }
            }
            return Binding::Unbound;
        }
        Binding::Ours(Self::field(&path, "command"))
    }

    fn install(&self, t: Key, command: &str) -> Result<(), String> {
        if let Binding::Foreign { name, command } = self.status(t) {
            return Err(format!(
                "{} is already held by '{name}' ({command}) — it was not hijacked",
                t.keysym()
            ));
        }
        let path = Self::path(t);
        let sub = format!("{SUB_SCHEMA}:{path}");
        Self::gs(&["set", &sub, "name", t.description()])?;
        Self::gs(&["set", &sub, "command", command])?;
        Self::gs(&["set", &sub, "binding", t.keysym()])?;

        let mut l = Self::list();
        if !l.contains(&path) {
            l.push(path);
            Self::write_list(&l)?;
        }
        Ok(())
    }

    fn remove(&self, t: Key) -> Result<(), String> {
        let path = Self::path(t);
        let l: Vec<String> = Self::list().into_iter().filter(|y| *y != path).collect();
        Self::write_list(&l)?;
        let sub = format!("{SUB_SCHEMA}:{path}");
        for a in ["name", "command", "binding"] {
            let _ = Self::gs(&["reset", &sub, a]);
        }
        Ok(())
    }
}

/// Select a backend by capability probe. If none is found, `None` — not an error,
/// the feature is hidden silently (§8.2 rule 11).
pub fn select_backend() -> Option<Box<dyn ShortcutBackend>> {
    GnomeNative::available().then(|| Box::new(GnomeNative) as Box<dyn ShortcutBackend>)
    // KDE: XdgPortalBackend — with `gu agent` in Phase 2. KdeNativeBackend WILL NOT BE WRITTEN.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_keysyms() {
        // Measured with xkbcli on 2026-08-01. If they change this test must fail.
        assert_eq!(Key::Rog.keysym(), "XF86Launch1");
        assert_eq!(Key::FnF4.keysym(), "XF86Launch3");
    }

    #[test]
    fn the_two_keys_have_distinct_ids() {
        assert_ne!(Key::Rog.id(), Key::FnF4.id());
        assert_ne!(Key::Rog.keysym(), Key::FnF4.keysym());
    }
}
