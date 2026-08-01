//! Target state per power source — **configured by the user.**
//!
//! This module does not impose an opinion. The defaults are a reasonable starting
//! point and all of them can be changed from `~/.config/gu/rules`; the Phase 5 GUI
//! edits the same file, it does not keep a separate copy.
//!
//! The file format is deliberately as simple as possible — `source.field=value` lines:
//! ```text
//! ac_strong.hz=max
//! ac_strong.profile=remember
//! battery.hz=max
//! battery.hz_quiet=60000
//! ```
//!
//! `hz` / `hz_quiet` : `max` · `leave` · integer mHz (60000 = 60 Hz)
//! `profile`         : `remember` · `leave` · `quiet|balanced|performance`
//!
//! `hz_quiet` takes the place of `hz` **when the active profile is `quiet`** — that
//! is the "only lower it for extra power saving" behavior.

use crate::display::MilliHz;
use crate::power_source::PowerSource;
use crate::profile::Profile;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HzTarget {
    /// The panel's highest.
    Max,
    /// A specific rate (mHz).
    Fixed(MilliHz),
    /// **Leave** the display alone.
    Leave,
}

impl HzTarget {
    pub fn parse(s: &str) -> Option<HzTarget> {
        match s.trim() {
            "max" => Some(HzTarget::Max),
            "leave" | "-" => Some(HzTarget::Leave),
            n => n.parse::<MilliHz>().ok().map(HzTarget::Fixed),
        }
    }
    pub fn write(&self) -> String {
        match self {
            HzTarget::Max => "max".into(),
            HzTarget::Leave => "leave".into(),
            HzTarget::Fixed(m) => m.to_string(),
        }
    }
    pub fn human(&self) -> String {
        match self {
            HzTarget::Max => "max".into(),
            HzTarget::Leave => "leave".into(),
            HzTarget::Fixed(m) => format!("{:.0} Hz", *m as f64 / 1000.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProfileTarget {
    /// Apply the profile last chosen by hand on that source.
    Remember,
    Fixed(Profile),
    /// **Leave** the profile alone.
    Leave,
}

impl ProfileTarget {
    pub fn parse(s: &str) -> Option<ProfileTarget> {
        match s.trim() {
            "remember" => Some(ProfileTarget::Remember),
            "leave" | "-" => Some(ProfileTarget::Leave),
            n => Profile::parse(n).map(ProfileTarget::Fixed),
        }
    }
    pub fn write(&self) -> String {
        match self {
            ProfileTarget::Remember => "remember".into(),
            ProfileTarget::Leave => "leave".into(),
            ProfileTarget::Fixed(p) => p.name().into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceRule {
    pub hz: HzTarget,
    /// Takes the place of `hz` while the active profile is `quiet`. `None` → same as `hz`.
    pub hz_quiet: Option<HzTarget>,
    pub profile: ProfileTarget,
}

/// **The defaults — a starting point, not an imposition.**
///
/// On no source is the refresh rate lowered by itself; the only exception is
/// dropping to 60 Hz on battery **and** while the user is on the Quiet profile.
/// On every source the profile behaves as "whatever you last chose on that source".
pub fn default_rule(k: &PowerSource) -> SourceRule {
    match k {
        PowerSource::AcStrong { .. } | PowerSource::AcWeak { .. } => SourceRule {
            hz: HzTarget::Max,
            hz_quiet: None,
            profile: ProfileTarget::Remember,
        },
        PowerSource::Battery => SourceRule {
            hz: HzTarget::Max,
            hz_quiet: Some(HzTarget::Fixed(60_000)),
            profile: ProfileTarget::Remember,
        },
    }
}

pub const SOURCES: [&str; 3] = ["ac_strong", "ac_weak", "battery"];

/// A sample `PowerSource` from a key — used only for rule lookup.
pub fn source_from_key(key: &str) -> Option<PowerSource> {
    match key {
        "ac_strong" => Some(PowerSource::AcStrong { watt: None }),
        "ac_weak" => Some(PowerSource::AcWeak { watt: 0.0 }),
        "battery" => Some(PowerSource::Battery),
        _ => None,
    }
}

/// The configuration merged over the defaults.
pub fn rule(k: &PowerSource) -> SourceRule {
    let mut r = default_rule(k);
    let a = k.key();
    for (key, value) in read_all() {
        let Some((source, field)) = key.split_once('.') else {
            continue;
        };
        if source != a {
            continue;
        }
        match field {
            "hz" => {
                if let Some(v) = HzTarget::parse(&value) {
                    r.hz = v;
                }
            }
            "hz_quiet" => {
                r.hz_quiet = if value.trim() == "none" {
                    None
                } else {
                    HzTarget::parse(&value)
                };
            }
            "profile" => {
                if let Some(v) = ProfileTarget::parse(&value) {
                    r.profile = v;
                }
            }
            _ => {}
        }
    }
    r
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub hz: HzTarget,
    pub profile: Option<Profile>,
    pub remembered: bool,
}

/// The target to apply for this source.
///
/// `hz_quiet` kicks in when the profile **about to be applied** is Quiet — that is,
/// the order of the decision is: profile first, then the Hz that depends on it.
pub fn target(k: &PowerSource) -> Target {
    let r = rule(k);
    let (profile, remembered) = match r.profile {
        ProfileTarget::Leave => (None, false),
        ProfileTarget::Fixed(p) => (Some(p), false),
        ProfileTarget::Remember => match remembered(k) {
            Some(p) => (Some(p), true),
            None => (None, false),
        },
    };

    let in_quiet = profile == Some(Profile::Quiet)
        || (profile.is_none() && crate::profile::active() == Some(Profile::Quiet));

    let hz = match (in_quiet, r.hz_quiet) {
        (true, Some(h)) => h,
        _ => r.hz,
    };

    Target { hz, profile, remembered }
}

// ---------------------------------------------------------------- files
fn config_dir() -> PathBuf {
    let root = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/tmp".into())).join(".config")
        });
    let d = root.join("gu");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn rule_file() -> PathBuf {
    config_dir().join("rules")
}

fn remembered_file() -> PathBuf {
    config_dir().join("remembered")
}

fn read_lines(p: PathBuf) -> Vec<(String, String)> {
    std::fs::read_to_string(p)
        .unwrap_or_default()
        .lines()
        .filter(|s| !s.trim_start().starts_with('#'))
        .filter_map(|s| {
            let (a, b) = s.split_once('=')?;
            Some((a.trim().to_string(), b.trim().to_string()))
        })
        .collect()
}

fn read_all() -> Vec<(String, String)> {
    read_lines(rule_file())
}

/// Write a single rule — the GUI and `gu rule` use the same path.
pub fn write_rule(key: &str, value: &str) -> Result<(), String> {
    let (source, field) = key
        .split_once('.')
        .ok_or("format: <source>.<field>=<value>")?;
    if !SOURCES.contains(&source) {
        return Err(format!("unknown source: {source} ({})", SOURCES.join("|")));
    }
    match field {
        "hz" | "hz_quiet" => {
            if value != "none" && HzTarget::parse(value).is_none() {
                return Err(format!("invalid hz: {value} (max|leave|<mHz>|none)"));
            }
        }
        "profile" => {
            if ProfileTarget::parse(value).is_none() {
                return Err(format!(
                    "invalid profile: {value} (remember|leave|quiet|balanced|performance)"
                ));
            }
        }
        _ => return Err(format!("unknown field: {field} (hz|hz_quiet|profile)")),
    }

    let mut all = read_all();
    match all.iter_mut().find(|(a, _)| a == key) {
        Some(g) => g.1 = value.to_string(),
        None => all.push((key.to_string(), value.to_string())),
    }
    let text: String = std::iter::once(
        "# gu rules — edited by `gu rule` or the GUI.\n\
         # hz / hz_quiet : max | leave | <mHz>   (60000 = 60 Hz)\n\
         # profile       : remember | leave | quiet | balanced | performance\n\
         # hz_quiet only applies while the active profile is Quiet.\n"
            .to_string(),
    )
    .chain(all.iter().map(|(a, b)| format!("{a}={b}\n")))
    .collect();
    std::fs::write(rule_file(), text).map_err(|e| e.to_string())
}

pub fn reset() -> Result<(), String> {
    std::fs::remove_file(rule_file())
        .or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- remembering
pub fn remembered(k: &PowerSource) -> Option<Profile> {
    read_lines(remembered_file())
        .into_iter()
        .find(|(a, _)| a == k.key())
        .and_then(|(_, b)| Profile::parse(&b))
}

pub fn remember(k: &PowerSource, p: Profile) {
    let mut all = read_lines(remembered_file());
    match all.iter_mut().find(|(a, _)| a == k.key()) {
        Some(g) => g.1 = p.name().to_string(),
        None => all.push((k.key().to_string(), p.name().to_string())),
    }
    let text: String = all.iter().map(|(a, b)| format!("{a}={b}\n")).collect();
    let _ = std::fs::write(remembered_file(), text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hz_never_drops_by_itself_on_any_source() {
        // User requirement: stay at 240 Hz even on weak AC.
        for k in [
            PowerSource::AcStrong { watt: None },
            PowerSource::AcWeak { watt: 60.0 },
            PowerSource::Battery,
        ] {
            assert_eq!(default_rule(&k).hz, HzTarget::Max, "hz must be max for {k}");
        }
    }

    #[test]
    fn sixty_hz_only_on_battery_and_in_quiet() {
        assert_eq!(
            default_rule(&PowerSource::Battery).hz_quiet,
            Some(HzTarget::Fixed(60_000))
        );
        assert_eq!(default_rule(&PowerSource::AcWeak { watt: 60.0 }).hz_quiet, None);
        assert_eq!(default_rule(&PowerSource::AcStrong { watt: None }).hz_quiet, None);
    }

    #[test]
    fn the_default_imposes_no_profile() {
        for k in [
            PowerSource::AcStrong { watt: None },
            PowerSource::AcWeak { watt: 60.0 },
            PowerSource::Battery,
        ] {
            assert_eq!(default_rule(&k).profile, ProfileTarget::Remember);
        }
    }

    #[test]
    fn parsing_round_trips() {
        for s in ["max", "leave", "60000", "240000"] {
            assert_eq!(HzTarget::parse(s).unwrap().write(), s);
        }
        for s in ["remember", "leave", "quiet", "balanced", "performance"] {
            assert_eq!(ProfileTarget::parse(s).unwrap().write(), s);
        }
    }

    #[test]
    fn invalid_values_are_rejected() {
        assert!(HzTarget::parse("nonsense").is_none());
        assert!(ProfileTarget::parse("nonsense").is_none());
    }
}
