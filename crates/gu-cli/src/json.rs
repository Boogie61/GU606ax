//! `gu json` — the GUI's single data source.
//!
//! The GUI does not parse text output. When `gud` arrives in Phase 4 the body of
//! this function turns into D-Bus; not a single line changes in the GUI.
//!
//! **Rule:** every number here must be **read back**, not intent.

use gu_core::fan::{self, CurveSet, Fan};
use gu_core::rule::{self, HzTarget, ProfileTarget};
use gu_core::{Aura, PowerSource, aura, display, profile, sensor, shortcut};
use serde_json::{Value, json};

pub fn dump() -> Value {
    let t = sensor::Telemetry::collect();
    let source = PowerSource::detect();
    let active = profile::active();

    json!({
        "power": {
            "source": source.key(),
            "source_label": source.to_string(),
            "ac": source.is_ac(),
            "watt": match &source {
                PowerSource::AcStrong { watt } => *watt,
                PowerSource::AcWeak { watt } => Some(*watt),
                PowerSource::Battery => None,
            },
            "turbo_allowed": source.turbo_allowed(),
            "battery": {
                "percent": t.battery_percent,
                "watt": t.battery_watt,
                "health": t.battery_health,
                "charge_limit": t.charge_limit,
            },
        },
        "profile": {
            "active": active.map(|p| p.name()),
            "active_label": active.map(|p| p.label()),
            "ttp": profile::ttp(),
            "sysfs": profile::read_sysfs().map(|p| p.name()),
            "epp": sensor::epp(),
            "ppd": gu_core::ppd::Ppd::connect().and_then(|p| p.active()).ok(),
            "choices": ["quiet", "balanced", "performance"],
        },
        "thermal": {
            "pkg_temp": t.pkg_temp,
            "cpu_fan": t.cpu_fan,
            "gpu_fan": t.gpu_fan,
            "custom_curve": sensor::custom_curve_on(),
        },
        "gpu": gpu_dump(&t),
        "aura": aura_dump(),
        "display": display_dump(),
        "shortcut": shortcut_dump(),
        "rules": rule_dump(),
        "fan": fan_dump(),
    })
}

fn gpu_dump(t: &sensor::Telemetry) -> Value {
    use gu_core::gpu::Gpu;
    let base = json!({
        "dgpu_status": t.dgpu_status,
        // There is no nvidia sensor in hwmon; NVML wakes the card → never read.
        "temp": Value::Null,
    });
    let Ok(g) = Gpu::connect() else {
        let mut v = base;
        v["supergfxd"] = Value::Bool(false);
        return v;
    };
    let now = g.mode().ok();
    let mut v = base;
    v["supergfxd"] = Value::Bool(true);
    v["mode"] = json!(now.map(|m| m.name()));
    v["mode_label"] = json!(now.map(|m| m.label()));
    v["description"] = json!(now.map(|m| m.description()));
    v["supported"] = json!(
        g.supported().unwrap_or_default().iter()
            .map(|m| json!({"name": m.name(), "label": m.label(),
                            "description": m.description(), "risky": m.is_risky()}))
            .collect::<Vec<_>>()
    );
    v["pending"] = json!(g.pending_mode().ok().flatten().map(|m| m.label()));
    v["pending_action"] = json!(g.pending_action().ok().map(|e| e.label()));
    v["version"] = json!(g.version().ok());
    v
}

fn aura_dump() -> Value {
    match Aura::connect() {
        Ok(a) => {
            let e = a.effect().ok();
            let m = a.mode_num().ok();
            json!({
                "present": true,
                "mode": m,
                "mode_name": m.map(aura::mode_name),
                "brightness": a.brightness().ok(),
                "brightness_choices": a.supported_brightness().unwrap_or_default(),
                "color1": e.as_ref().map(|e| aura::format_hex(e.color1)),
                "color2": e.as_ref().map(|e| aura::format_hex(e.color2)),
                "speed": e.as_ref().map(|e| e.speed.clone()),
                "direction": e.as_ref().map(|e| e.direction.clone()),
                "two_color": m.map(aura::is_two_color),
                "uses_speed": m.map(aura::uses_speed),
                "speeds": aura::SPEEDS,
                "directions": aura::DIRECTIONS,
                "modes": a.supported().unwrap_or_default().iter()
                    .map(|&n| json!({"num": n, "name": aura::mode_name(n)}))
                    .collect::<Vec<_>>(),
            })
        }
        Err(_) => json!({ "present": false }),
    }
}

fn display_dump() -> Value {
    let Some(b) = display::select_backend() else {
        return json!({ "present": false });
    };
    let Ok(d) = b.status() else {
        return json!({ "present": false, "backend": b.name() });
    };
    let s = d.current();
    // Only the current resolution and VRR variant — there is no point in sending
    // 356 modes to the GUI, the user does not change the resolution.
    let modes: Vec<Value> = match s {
        Some(s) => d
            .modes
            .iter()
            .filter(|m| m.width == s.width && m.height == s.height && m.vrr == s.vrr)
            .map(|m| json!({"mhz": m.mhz, "hz": m.hz(), "current": m.current}))
            .collect(),
        None => vec![],
    };
    json!({
        "present": true,
        "backend": b.name(),
        "verified": b.verified(),
        "monitor": d.name,
        "connector": d.connector,
        "current_mhz": s.map(|m| m.mhz),
        "vrr": s.map(|m| m.vrr),
        "max_mhz": d.max_mhz(),
        "modes": modes,
    })
}

fn shortcut_dump() -> Value {
    let Some(b) = shortcut::select_backend() else {
        return json!({ "present": false });
    };
    let d = |t: shortcut::Key| match b.status(t) {
        shortcut::Binding::Ours(c) => json!({"status": "ours", "command": c}),
        shortcut::Binding::Foreign { name, command } => {
            json!({"status": "foreign", "name": name, "command": command})
        }
        shortcut::Binding::Unbound => json!({"status": "unbound"}),
    };
    json!({
        "present": true,
        "backend": b.name(),
        "verified": b.verified(),
        "rog": d(shortcut::Key::Rog),
        "fnf4": d(shortcut::Key::FnF4),
    })
}

fn fan_dump() -> Value {
    let mut sets = serde_json::Map::new();
    for k in CurveSet::ALL {
        let mut fans = serde_json::Map::new();
        for f in [Fan::Cpu, Fan::Gpu] {
            let e = fan::curve(k, f);
            fans.insert(
                f.name().to_string(),
                json!({ "temp": e.temp, "percent": e.percent }),
            );
        }
        sets.insert(
            k.name().to_string(),
            json!({ "name": k.label(), "fans": Value::Object(fans) }),
        );
    }
    json!({
        "manual": fan::is_manual(),
        "active_set": fan::active_set(profile::active()).name(),
        "cpu_enabled": fan::is_enabled(Fan::Cpu),
        "gpu_enabled": fan::is_enabled(Fan::Gpu),
        "gud_enabled": std::path::Path::new("/etc/gu/fan-curve").exists(),
        "points": fan::POINTS,
        "safety_threshold_c": fan::SAFETY_THRESHOLD_C,
        "sets": Value::Object(sets),
    })
}

fn rule_dump() -> Value {
    let mut m = serde_json::Map::new();
    for name in rule::SOURCES {
        let Some(k) = rule::source_from_key(name) else { continue };
        let r = rule::rule(&k);
        let v = rule::default_rule(&k);
        m.insert(
            name.to_string(),
            json!({
                "hz": r.hz.write(),
                "hz_label": r.hz.human(),
                "hz_is_default": r.hz == v.hz,
                "hz_quiet": r.hz_quiet.map(|h| h.write()),
                "hz_quiet_label": r.hz_quiet.map(|h| h.human()),
                "hz_quiet_is_default": r.hz_quiet == v.hz_quiet,
                "profile": r.profile.write(),
                "profile_is_default": r.profile == v.profile,
                "remembered": rule::remembered(&k).map(|p| p.name()),
            }),
        );
    }
    json!({
        "file": rule::rule_file().display().to_string(),
        "sources": Value::Object(m),
        "fields": {
            "hz": ["max", "leave", "<mHz>"],
            "profile": ["remember", "leave", "quiet", "balanced", "performance"],
        },
        // So the type check stays at compile time.
        "_types": [HzTarget::Max.write(), ProfileTarget::Remember.write()],
    })
}
