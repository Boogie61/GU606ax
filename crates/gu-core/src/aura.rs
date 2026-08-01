//! Aura (keyboard RGB) — an asusd D-Bus wrapper.
//!
//! **The limit was not the hardware, it was a data file.** `/usr/share/asusd/aura_support.ron`
//! lists GU603/GU604/GU605 but not GU606 → asusd fell back to `basic_modes: [Static]`.
//! A nine-line `/etc/asusd/asusd_user_ledmodes.ron` removed that and turned
//! `SupportedBasicModes` from `[0]` into `[0,1,2,3,10]` (2026-08-01, confirmed visually).
//!
//! The object path is **`/xyz/ljones/aura/19b6_2_4`** — the
//! `/xyz/ljones/asusd/aura/19b6` from the old documents returns "Unknown object".

use zbus::blocking::{Connection, Proxy};

pub const NAME: &str = "xyz.ljones.Asusd";
pub const INTERFACE: &str = "xyz.ljones.Aura";

pub struct Aura {
    proxy: Proxy<'static>,
}

impl Aura {
    /// Connect by **discovering** the Aura object — the path varies with the product
    /// id (`19b6_2_4`) and is never hard-coded.
    pub fn connect() -> zbus::Result<Self> {
        // asusd lives on the **system** bus.
        let conn = Connection::system()?;
        for path in Self::find_paths(&conn) {
            if let Ok(p) = Proxy::new(&conn, NAME, path.clone(), INTERFACE)
                && p.get_property::<u32>("LedMode").is_ok()
            {
                return Ok(Aura { proxy: p });
            }
        }
        Err(zbus::Error::Unsupported)
    }

    fn find_paths(conn: &Connection) -> Vec<String> {
        // Find the children under /xyz/ljones/aura through Introspect.
        let mut found = Vec::new();
        if let Ok(p) = Proxy::new(
            conn,
            NAME,
            "/xyz/ljones/aura",
            "org.freedesktop.DBus.Introspectable",
        ) && let Ok(xml) = p.call::<_, _, String>("Introspect", &())
        {
            for part in xml.split("<node name=\"").skip(1) {
                if let Some(name) = part.split('"').next() {
                    found.push(format!("/xyz/ljones/aura/{name}"));
                }
            }
        }
        found
    }

    pub fn mode_num(&self) -> zbus::Result<u32> {
        self.proxy.get_property("LedMode")
    }

    pub fn set_mode(&self, m: u32) -> zbus::Result<()> {
        Ok(self.proxy.set_property("LedMode", m)?)
    }

    /// The modes asusd **actually reports as supported**.
    /// If it returns `[0]` the data file is missing.
    pub fn supported(&self) -> zbus::Result<Vec<u32>> {
        self.proxy.get_property("SupportedBasicModes")
    }

    pub fn brightness(&self) -> zbus::Result<u32> {
        self.proxy.get_property("Brightness")
    }

    pub fn supported_brightness(&self) -> zbus::Result<Vec<u32>> {
        self.proxy.get_property("SupportedBrightness")
    }

    /// All the data of the active effect: `(mode, zone, color1, color2, speed, direction)`.
    ///
    /// ⚠️ **The mode field goes along on a write** — so to change the color you must
    /// read first and write back, otherwise the mode is reset too.
    pub fn effect(&self) -> zbus::Result<AuraEffect> {
        let d: RawAuraEffect = self.proxy.get_property("LedModeData")?;
        Ok(AuraEffect::from(d))
    }

    pub fn set_effect(&self, e: &AuraEffect) -> zbus::Result<()> {
        Ok(self.proxy.set_property("LedModeData", e.raw())?)
    }

    /// Write and **verify the effect** — asusd applies the property asynchronously.
    ///
    /// Measured 2026-08-01: `set_property` returns immediately but the `LedModeData`
    /// read-back keeps returning the **old value** for a while. A single sample
    /// produces the "the write did not stick" illusion; it is the Aura version of the
    /// same race on the profile side.
    ///
    /// Returns: the effect actually read. If it matches the expected one the write took effect.
    pub fn set_effect_verified(&self, e: &AuraEffect, max_ms: u64) -> zbus::Result<AuraEffect> {
        self.set_effect(e)?;
        const STEP: u64 = 40;
        let mut elapsed = 0;
        loop {
            let read_back = self.effect()?;
            if (read_back.color1, read_back.color2, &read_back.speed, &read_back.direction)
                == (e.color1, e.color2, &e.speed, &e.direction)
                || elapsed >= max_ms
            {
                return Ok(read_back);
            }
            std::thread::sleep(std::time::Duration::from_millis(STEP));
            elapsed += STEP;
        }
    }

    /// Change only the color — the mode, speed and direction are preserved.
    pub fn set_color(&self, color1: Option<Rgb>, color2: Option<Rgb>) -> zbus::Result<AuraEffect> {
        let mut e = self.effect()?;
        if let Some(r) = color1 {
            e.color1 = r;
        }
        if let Some(r) = color2 {
            e.color2 = r;
        }
        self.set_effect_verified(&e, 1200)
    }

    pub fn set_speed(&self, speed: &str) -> zbus::Result<AuraEffect> {
        let mut e = self.effect()?;
        e.speed = speed.to_string();
        self.set_effect_verified(&e, 1200)
    }

    pub fn set_direction(&self, direction: &str) -> zbus::Result<AuraEffect> {
        let mut e = self.effect()?;
        e.direction = direction.to_string();
        self.set_effect_verified(&e, 1200)
    }

    /// Every mode has **its own stored** color — asusd keeps them per mode.
    pub fn all_effects(&self) -> zbus::Result<Vec<(u32, AuraEffect)>> {
        let m: std::collections::HashMap<u32, RawAuraEffect> =
            self.proxy.call("AllModeData", &())?;
        let mut v: Vec<(u32, AuraEffect)> =
            m.into_iter().map(|(k, d)| (k, AuraEffect::from(d))).collect();
        v.sort_by_key(|(k, _)| *k);
        Ok(v)
    }

    pub fn set_brightness(&self, p: u32) -> zbus::Result<()> {
        Ok(self.proxy.set_property("Brightness", p)?)
    }

    /// Step to the next supported mode. Returns: the new mode.
    pub fn cycle(&self) -> zbus::Result<u32> {
        let modes = self.supported()?;
        if modes.is_empty() {
            return Err(zbus::Error::Unsupported);
        }
        let current = self.mode_num().unwrap_or(modes[0]);
        let i = modes.iter().position(|&m| m == current).unwrap_or(usize::MAX);
        let new_mode = modes[i.wrapping_add(1) % modes.len()];
        self.set_mode(new_mode)?;
        Ok(new_mode)
    }
}

pub type Rgb = (u8, u8, u8);
/// The raw D-Bus form: `(uu(yyy)(yyy)ss)`.
type RawAuraEffect = (u32, u32, Rgb, Rgb, String, String);

/// The full definition of an effect. `color2` is only meaningful for two-color
/// effects (Breathe, Star); on single-color effects it is written but unused.
#[derive(Debug, Clone, PartialEq)]
pub struct AuraEffect {
    pub mode_num: u32,
    pub zone: u32,
    pub color1: Rgb,
    pub color2: Rgb,
    pub speed: String,
    pub direction: String,
}

impl From<RawAuraEffect> for AuraEffect {
    fn from(d: RawAuraEffect) -> Self {
        AuraEffect { mode_num: d.0, zone: d.1, color1: d.2, color2: d.3, speed: d.4, direction: d.5 }
    }
}

impl AuraEffect {
    fn raw(&self) -> RawAuraEffect {
        (
            self.mode_num,
            self.zone,
            self.color1,
            self.color2,
            self.speed.clone(),
            self.direction.clone(),
        )
    }
}

pub const SPEEDS: [&str; 3] = ["Low", "Med", "High"];
pub const DIRECTIONS: [&str; 4] = ["Right", "Left", "Up", "Down"];

/// `ff0000` / `#ff0000` → `(255, 0, 0)`.
pub fn parse_hex(s: &str) -> Option<Rgb> {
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

pub fn format_hex(r: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", r.0, r.1, r.2)
}

/// Does this effect use the second color.
pub fn is_two_color(mode_num: u32) -> bool {
    matches!(mode_num, 1 | 4) // Breathe, Star
}

/// Does this effect take a speed parameter.
pub fn uses_speed(mode_num: u32) -> bool {
    !matches!(mode_num, 0) // everything except Static
}

/// The human-readable name of a mode number (the asusctl `AuraModeNum` enum).
/// For an unknown number it returns the raw value — nothing is invented.
pub fn mode_name(m: u32) -> String {
    match m {
        0 => "Static".into(),
        1 => "Breathe".into(),
        2 => "Rainbow cycle".into(),
        3 => "Rainbow wave".into(),
        4 => "Star".into(),
        5 => "Rain".into(),
        6 => "Highlight".into(),
        7 => "Laser".into(),
        8 => "Ripple".into(),
        10 => "Pulse".into(),
        11 => "Comet".into(),
        12 => "Flash".into(),
        n => format!("mode {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trips() {
        for h in ["ff0000", "00ff00", "0000ff", "a5c3e1", "000000", "ffffff"] {
            assert_eq!(format_hex(parse_hex(h).unwrap()), h);
        }
    }

    #[test]
    fn hex_formats() {
        assert_eq!(parse_hex("#ff8800"), Some((255, 136, 0)));
        assert_eq!(parse_hex(" ff8800 "), Some((255, 136, 0)));
        assert_eq!(parse_hex("ff88"), None, "a short string must be rejected");
        assert_eq!(parse_hex("zzzzzz"), None);
    }

    #[test]
    fn two_color_is_only_breathe_and_star() {
        assert!(is_two_color(1));
        assert!(is_two_color(4));
        for m in [0, 2, 3, 10] {
            assert!(!is_two_color(m), "mode {m} must be single-color");
        }
    }

    #[test]
    fn static_effect_does_not_use_speed() {
        assert!(!uses_speed(0));
        assert!(uses_speed(1));
        assert!(uses_speed(3));
    }
}
