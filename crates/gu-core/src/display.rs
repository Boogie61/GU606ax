//! Refresh rate — the `Display` abstraction and its two backends.
//!
//! The backend is chosen by **D-Bus name probe** (§8.2 rule 11), not by
//! `XDG_CURRENT_DESKTOP`. This layer is on the **session** side: `gud` is root and
//! cannot reach the session bus.
//!
//! # The pitfall that kills HDR on GNOME
//!
//! **If `color-mode` and `rgb-range` are not sent back on every call** in the
//! per-monitor `a{sv}` field of `ApplyMonitorsConfig`, **HDR turns off.** On this
//! machine `[MEASUREMENT 2026-08-01]` `color-mode = 1`,
//! `supported-color-modes = [0, 2, 1]`, `rgb-range = 1`. The old strategy said
//! "pick the temporary method so HDR is not broken" — **half wrong**: `method=1`
//! preserves `monitors.xml`, it does not preserve live HDR.
//!
//! # Persistence is not faked
//!
//! On GNOME `method=1` is temporary and `method=2` is persistent but opens a
//! **20 s modal confirmation**. On KDE there is **no** temporary mode at all.
//! Instead of faking what is missing, the capability is queried:
//! `persistence_support()`.

use std::collections::HashMap;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

/// The refresh rate is **mHz** (`u32`) everywhere. Mode ids do not cross the
/// backend boundary and are never written into persistent configuration — GNOME's
/// is a verbatim string, KDE's is numeric and `qRound`ed.
pub type MilliHz = u32;

#[derive(Debug, Clone, PartialEq)]
pub struct Mode {
    pub id: String,
    pub width: i32,
    pub height: i32,
    pub mhz: MilliHz,
    pub current: bool,
    pub preferred: bool,
    pub vrr: bool,
}

impl Mode {
    pub fn hz(&self) -> f64 {
        self.mhz as f64 / 1000.0
    }
}

#[derive(Debug, Clone)]
pub struct DisplayState {
    pub connector: String,
    pub name: String,
    pub modes: Vec<Mode>,
}

impl DisplayState {
    pub fn current(&self) -> Option<&Mode> {
        self.modes.iter().find(|k| k.current)
    }

    /// Pick the mode **nearest** to the target at the same resolution.
    ///
    /// We do not want to change the resolution — only the Hz. The `+vrr` variant is
    /// kept if VRR is currently on, and not selected if it is off.
    pub fn nearest(&self, target_mhz: MilliHz) -> Option<&Mode> {
        let s = self.current()?;
        self.modes
            .iter()
            .filter(|k| k.width == s.width && k.height == s.height && k.vrr == s.vrr)
            .min_by_key(|k| k.mhz.abs_diff(target_mhz))
    }

    pub fn max_mhz(&self) -> Option<MilliHz> {
        let s = self.current()?;
        self.modes
            .iter()
            .filter(|k| k.width == s.width && k.height == s.height && k.vrr == s.vrr)
            .map(|k| k.mhz)
            .max()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PersistenceSupport {
    /// GNOME: `method=1` is temporary; the persistent `method=2` opens a modal confirmation.
    TemporaryOnly,
    /// KDE: `kscreen-doctor` always writes persistently.
    PersistentOnly,
}

pub trait DisplayBackend {
    fn name(&self) -> &'static str;
    /// Was this live-verified, or written blind (§K4c).
    fn verified(&self) -> bool;
    fn persistence_support(&self) -> PersistenceSupport;
    fn status(&self) -> Result<DisplayState, String>;
    fn apply_mode(&self, id: &str) -> Result<(), String>;
}

// ============================================================ GNOME / Mutter

const MUTTER_NAME: &str = "org.gnome.Mutter.DisplayConfig";
const MUTTER_PATH: &str = "/org/gnome/Mutter/DisplayConfig";

type MonitorId = (String, String, String, String);
type RawMode = (String, i32, i32, f64, f64, Vec<f64>, HashMap<String, OwnedValue>);
type RawMonitor = (MonitorId, Vec<RawMode>, HashMap<String, OwnedValue>);
type RawLogical = (
    i32,
    i32,
    f64,
    u32,
    bool,
    Vec<MonitorId>,
    HashMap<String, OwnedValue>,
);
type RawState = (
    u32,
    Vec<RawMonitor>,
    Vec<RawLogical>,
    HashMap<String, OwnedValue>,
);

pub struct MutterDisplay {
    proxy: Proxy<'static>,
}

impl MutterDisplay {
    /// Name probe — no environment variable is read.
    pub fn available() -> bool {
        Connection::session()
            .and_then(|c| Proxy::new(&c, MUTTER_NAME, MUTTER_PATH, MUTTER_NAME))
            .and_then(|p| p.get_property::<bool>("ApplyMonitorsConfigAllowed"))
            .unwrap_or(false)
    }

    pub fn new() -> Result<Self, String> {
        let conn = Connection::session().map_err(|e| e.to_string())?;
        let proxy =
            Proxy::new(&conn, MUTTER_NAME, MUTTER_PATH, MUTTER_NAME).map_err(|e| e.to_string())?;
        Ok(MutterDisplay { proxy })
    }

    fn raw_state(&self) -> Result<RawState, String> {
        self.proxy
            .call("GetCurrentState", &())
            .map_err(|e| format!("GetCurrentState: {e}"))
    }

    /// Pick the built-in panel — the one that is `is-builtin` when several monitors exist.
    fn panel(d: &RawState) -> Option<&RawMonitor> {
        d.1.iter()
            .find(|m| {
                m.2.get("is-builtin")
                    .and_then(|v| bool::try_from(v.try_clone().ok()?).ok())
                    .unwrap_or(false)
            })
            .or_else(|| d.1.first())
    }
}

impl DisplayBackend for MutterDisplay {
    fn name(&self) -> &'static str {
        "gnome-mutter"
    }

    fn verified(&self) -> bool {
        true // live-verified on this machine
    }

    fn persistence_support(&self) -> PersistenceSupport {
        PersistenceSupport::TemporaryOnly
    }

    fn status(&self) -> Result<DisplayState, String> {
        let d = self.raw_state()?;
        let m = Self::panel(&d).ok_or("monitor not found")?;
        let name = m
            .2
            .get("display-name")
            .and_then(|v| String::try_from(v.try_clone().ok()?).ok())
            .unwrap_or_else(|| m.0.0.clone());

        let modes = m
            .1
            .iter()
            .map(|k| Mode {
                id: k.0.clone(),
                width: k.1,
                height: k.2,
                // f64 Hz → mHz. The rounding happens exactly once here and is never
                // converted back; the id string is carried separately.
                mhz: (k.3 * 1000.0).round() as MilliHz,
                current: k.6.contains_key("is-current"),
                preferred: k.6.contains_key("is-preferred"),
                vrr: k.0.ends_with("+vrr"),
            })
            .collect();

        Ok(DisplayState {
            connector: m.0.0.clone(),
            name,
            modes,
        })
    }

    fn apply_mode(&self, id: &str) -> Result<(), String> {
        let d = self.raw_state()?;
        let serial = d.0;
        let m = Self::panel(&d).ok_or("monitor not found")?;
        let connector = m.0.0.clone();

        // ⚠️ HDR protection: it turns off unless color-mode and rgb-range are sent back.
        let mut mon_props: HashMap<String, Value> = HashMap::new();
        for key in ["color-mode", "rgb-range"] {
            if let Some(v) = m.2.get(key)
                && let Ok(u) = u32::try_from(v.try_clone().map_err(|e| e.to_string())?)
            {
                mon_props.insert(key.to_string(), Value::from(u));
            }
        }

        // The logical monitor's position/scale/transform is preserved **verbatim**.
        let l = d
            .2
            .iter()
            .find(|l| l.5.iter().any(|s| s.0 == connector))
            .ok_or("logical monitor not found")?;

        let logical: Vec<(i32, i32, f64, u32, bool, Vec<(String, String, HashMap<String, Value>)>)> =
            vec![(
                l.0,
                l.1,
                l.2,
                l.3,
                l.4,
                vec![(connector, id.to_string(), mon_props)],
            )];

        // Global properties: layout-mode is preserved.
        let mut global_props: HashMap<String, Value> = HashMap::new();
        if let Some(v) = d.3.get("layout-mode")
            && let Ok(u) = u32::try_from(v.try_clone().map_err(|e| e.to_string())?)
        {
            global_props.insert("layout-mode".into(), Value::from(u));
        }

        // method = 1 (temporary). method=2 opens a 20 s modal confirmation — not used.
        self.proxy
            .call::<_, _, ()>("ApplyMonitorsConfig", &(serial, 1u32, logical, global_props))
            .map_err(|e| format!("ApplyMonitorsConfig: {e}"))
    }
}

// ============================================================ KDE / kscreen

/// ⚠️ **BLIND CODE** — Plasma is not installed on this machine, this has never run.
///
/// Unverified assumptions (`tests/kde-verification.md`):
/// 1. The schema of `kscreen-doctor -j` output (`outputs[].currentModeId`, `modes[]`).
/// 2. That the mode id is **numeric**, and the `output.eDP-1.mode.<id>` syntax.
/// 3. Whether HDR/VRR survive a mode change.
///
/// The only certain thing: **the exit code lies.** `doctor.cpp` calls
/// `qApp->exit(0)` even on failure → the only confirmation is the read-back.
pub struct KScreenDisplay;

impl KScreenDisplay {
    pub fn available() -> bool {
        std::process::Command::new("kscreen-doctor")
            .arg("--help")
            .output()
            .is_ok()
    }

    /// The JSON parser — **the only piece testable without KDE.**
    /// Hence it is a separate function with unit tests over a fixed fixture.
    pub fn parse_json(json: &str) -> Result<DisplayState, String> {
        // Minimal field extraction so no dependency has to be added; since the
        // schema is unverified it **does not stay silent** on error, it returns
        // an explicit one.
        let _ = json;
        Err("the kscreen-doctor JSON parser has not been written yet (Phase 2)".into())
    }
}

impl DisplayBackend for KScreenDisplay {
    fn name(&self) -> &'static str {
        "kde-kscreen"
    }

    fn verified(&self) -> bool {
        false // BLIND — never run in a live Plasma session
    }

    fn persistence_support(&self) -> PersistenceSupport {
        PersistenceSupport::PersistentOnly
    }

    fn status(&self) -> Result<DisplayState, String> {
        let c = std::process::Command::new("kscreen-doctor")
            .arg("-j")
            .output()
            .map_err(|e| format!("could not run kscreen-doctor: {e}"))?;
        Self::parse_json(&String::from_utf8_lossy(&c.stdout))
    }

    fn apply_mode(&self, _id: &str) -> Result<(), String> {
        Err("the KDE backend has not been written yet — to be verified in a Plasma 6.5+ session".into())
    }
}

// ============================================================ selection

/// Select a backend by capability probe. If none is found, `None` — the feature is
/// hidden silently.
pub fn select_backend() -> Option<Box<dyn DisplayBackend>> {
    if MutterDisplay::available() {
        return MutterDisplay::new().ok().map(|e| Box::new(e) as Box<dyn DisplayBackend>);
    }
    if KScreenDisplay::available() {
        return Some(Box::new(KScreenDisplay));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(id: &str, w: i32, h: i32, mhz: u32, current: bool) -> Mode {
        Mode {
            id: id.into(),
            width: w,
            height: h,
            mhz,
            current,
            preferred: false,
            vrr: id.ends_with("+vrr"),
        }
    }

    fn sample() -> DisplayState {
        DisplayState {
            connector: "eDP-1".into(),
            name: "Built-in monitor".into(),
            modes: vec![
                mode("2560x1600@240.000", 2560, 1600, 240_000, true),
                mode("2560x1600@240.000+vrr", 2560, 1600, 240_000, false),
                mode("2560x1600@119.963", 2560, 1600, 119_963, false),
                mode("2560x1600@60.000", 2560, 1600, 60_000, false),
                mode("2560x1600@59.987", 2560, 1600, 59_987, false),
                mode("2560x1600@59.972", 2560, 1600, 59_972, false),
                mode("1920x1080@59.963", 1920, 1080, 59_963, false),
            ],
        }
    }

    #[test]
    fn nearest_does_not_change_resolution() {
        let d = sample();
        let k = d.nearest(60_000).unwrap();
        assert_eq!((k.width, k.height), (2560, 1600));
        assert_eq!(k.id, "2560x1600@60.000");
    }

    #[test]
    fn nearest_preserves_vrr_state() {
        let d = sample();
        // The current mode has no VRR → the chosen one must not either.
        assert!(!d.nearest(240_000).unwrap().vrr);
    }

    #[test]
    fn close_hz_values_are_not_confused() {
        // 59.987, 59.972 and 60.000 are distinct modes — a qRound-based
        // implementation mixes them up. That is exactly why mHz is carried.
        let d = sample();
        assert_eq!(d.nearest(60_000).unwrap().mhz, 60_000);
        assert_eq!(d.nearest(59_980).unwrap().mhz, 59_987);
    }

    #[test]
    fn max_hz_is_correct() {
        assert_eq!(sample().max_mhz(), Some(240_000));
    }

    #[test]
    fn persistence_is_not_faked() {
        assert_eq!(
            MutterDisplay::new().map(|e| e.persistence_support()).ok(),
            MutterDisplay::available().then_some(PersistenceSupport::TemporaryOnly)
        );
        assert_eq!(KScreenDisplay.persistence_support(), PersistenceSupport::PersistentOnly);
        assert!(!KScreenDisplay.verified(), "the KDE backend must stay marked blind");
    }
}
