//! `gu` — the GU606AX control tool (Phase 1).
//!
//! Root **is not required**: profile writes go through ppd, Aura through asusd,
//! everything else is reading.

mod agent;
mod json;

use gu_core::feedback::{Icon, Notification, ShowResult};
use gu_core::profile::{self, Profile};
use gu_core::sensor::{self, Telemetry};
use gu_core::shortcut::{self, Binding, Key};
use gu_core::{Aura, Outcome, PowerSource, aura, display, intent};
use std::process::ExitCode;

const USAGE: &str = "\
gu — GU606AX control tool

USAGE
    gu status                                  the machine's full state
    gu profile [name|cycle]                    power profile (quiet|balanced|performance)
    gu aura [mode|cycle|status]                keyboard lighting effect
    gu aura color <hex> [<hex2>]               effect color (ff0000)
    gu aura speed|direction|brightness <v>     effect speed / direction / brightness (0-3)
    gu display [60|max|status]                 refresh rate
    gu shortcut install|uninstall|status       hardware key bindings
    gu agent [--install|--uninstall|--once]    power source automation (systemd --user)
    gu rule [<source>.<field>=<value>]         automation rules
    gu gpu [hybrid|integrated|mux]             GPU mode (through supergfxd)
    gu fan [...]                               fan curves (Quiet/Balanced/Performance/Manual)
    gu power [tcc <n>]                         power levers; the tcc write needs root
    gu json                                    full state + rules (the GUI reads this)

OPTIONS
    -q, --quiet                        single-line output (for calls from a shortcut)
    -b, --notify                       also show the result as a desktop notification
    -h, --help                         this text

KEYS (measured with xkbcli)
    ROG   → XF86Launch1   → gu profile cycle
    Fn+F4 → XF86Launch3   → gu aura cycle
    Fn+F5/F2/F3 cannot be bound — hid-asus swallows them at the HID level.

NOTE
    After every write the effect is verified by reading back; a command's return
    value does not count as proof. For the profile the confirmation is
    `throttle_thermal_policy`.";

fn main() -> ExitCode {
    // `gu status | head` used to panic on EPIPE — Rust's println! panics on a
    // broken pipe and std has no stable way to turn that off.
    // Restoring SIGPIPE to the default is the correct CLI behavior: the process
    // ends silently.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };

    let argv: Vec<String> = std::env::args().skip(1).collect();
    let quiet = flag(&argv, "-q", "--quiet");
    let notify = flag(&argv, "-b", "--notify");
    let arg: Vec<&str> = argv
        .iter()
        .map(String::as_str)
        .filter(|a| !a.starts_with('-'))
        .collect();

    if flag(&argv, "-h", "--help") || arg.first() == Some(&"help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    match arg.first().copied() {
        None | Some("status") => {
            status();
            ExitCode::SUCCESS
        }
        Some("profile") => cmd_profile(arg.get(1).copied(), quiet, notify),
        Some("aura") => cmd_aura(arg.get(1).copied(), arg.get(2..).unwrap_or(&[]), quiet, notify),
        Some("display") => cmd_display(arg.get(1).copied(), quiet),
        Some("shortcut") => cmd_shortcut(arg.get(1).copied()),
        Some("rule") => cmd_rule(&arg[1..]),
        Some("gpu") => cmd_gpu(arg.get(1).copied(), argv.iter().any(|a| a == "--confirm")),
        Some("fan") => cmd_fan(arg.get(1..).unwrap_or(&[])),
        Some("power") => cmd_power(arg.get(1..).unwrap_or(&[])),
        Some("json") => {
            println!("{}", serde_json::to_string_pretty(&json::dump()).unwrap_or_default());
            ExitCode::SUCCESS
        }
        Some("agent") => ExitCode::from(match argv.iter().find(|a| a.starts_with("--")).map(String::as_str) {
            Some("--install") => agent::install() as u8,
            Some("--uninstall") => agent::uninstall() as u8,
            Some("--once") => agent::run(true) as u8,
            _ => agent::run(false) as u8,
        }),
        Some(other) => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn flag(argv: &[String], short: &str, long: &str) -> bool {
    argv.iter().any(|a| a == short || a == long)
}

fn notify(summary: &str, body: &str, icon: Icon, channel: &str) {
    let Ok(n) = Notification::connect() else { return };
    let previous = intent::notification_id(channel);
    if let ShowResult::Accepted(id) = n.show(summary, body, icon, previous) {
        intent::write_notification_id(channel, id);
    }
}

// ---------------------------------------------------------------- profile
fn cmd_profile(target: Option<&str>, quiet: bool, notify: bool) -> ExitCode {
    let active = profile::active();

    let Some(request) = target else {
        match active {
            Some(p) => println!("{p}"),
            None => {
                eprintln!("could not read the active profile (no throttle_thermal_policy)");
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    };

    let p = if request == "cycle" {
        // Intent lock: if a transition is in flight, continue from it, not from ttp.
        let base = intent::read("profile")
            .and_then(|s| Profile::parse(&s))
            .or(active)
            .unwrap_or(Profile::Balanced);
        base.next()
    } else {
        match Profile::parse(request) {
            Some(p) => p,
            None => {
                eprintln!("unknown profile: {request} (quiet|balanced|performance|cycle)");
                return ExitCode::from(2);
            }
        }
    };
    intent::write("profile", p.name());

    let source = PowerSource::detect();
    if p == Profile::Performance && !source.turbo_allowed() && !quiet {
        eprintln!("warning: source {source} — turbo is not meaningful on this source");
    }

    let result = profile::apply(p, 400);

    if notify {
        let icon = match p {
            Profile::Quiet => Icon::Quiet,
            Profile::Balanced => Icon::Balanced,
            Profile::Performance => Icon::Performance,
        };
        let t = Telemetry::collect();
        let body = match (t.battery_percent, result.is_success()) {
            (Some(y), true) => format!("{source} · battery {y}%"),
            (_, false) => format!("{}", result),
            (None, true) => format!("{source}"),
        };
        crate::notify(p.label(), &body, icon, "profile-notification");
    }

    if quiet {
        println!("{} {}", result.symbol(), p.label());
    } else {
        println!("{} {} — {}", result.symbol(), p.label(), result);
        if let Outcome::Reverted { culprit, .. } = &result {
            eprintln!("  culprit that overwrote the setting: {culprit}");
        }
    }

    if result.is_success() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

// ---------------------------------------------------------------- aura
fn cmd_aura(request: Option<&str>, extra: &[&str], quiet: bool, notify: bool) -> ExitCode {
    let a = match Aura::connect() {
        Ok(a) => a,
        Err(_) => {
            eprintln!("the asusd Aura object was not found (is asusd running?)");
            return ExitCode::FAILURE;
        }
    };

    match request {
        None | Some("status") => {
            let m = a.mode_num().unwrap_or(0);
            let d = a.supported().unwrap_or_default();
            println!("mode       {} ({})", aura::mode_name(m), m);
            println!(
                "supported  {}",
                d.iter()
                    .map(|&n| format!("{} ({n})", aura::mode_name(n)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            if d.len() <= 1 {
                eprintln!(
                    "\nwarning: a single mode — /etc/asusd/asusd_user_ledmodes.ron may be missing"
                );
            }
            if let Ok(e) = a.effect() {
                print!("color      #{}", aura::format_hex(e.color1));
                if aura::is_two_color(e.mode_num) {
                    print!("  second #{}", aura::format_hex(e.color2));
                }
                println!();
                if aura::uses_speed(e.mode_num) {
                    println!("speed/dir  {} / {}", e.speed, e.direction);
                }
            }
            println!("brightness {}/3", a.brightness().unwrap_or(0));
            ExitCode::SUCCESS
        }
        Some("cycle") => match a.cycle() {
            Ok(new_mode) => {
                let name = aura::mode_name(new_mode);
                if notify {
                    crate::notify("Keyboard lighting", &name, Icon::Aura, "aura-notification");
                }
                println!("{}{name}", if quiet { "" } else { "✔ " });
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("could not change the effect: {e}");
                ExitCode::FAILURE
            }
        },
        Some("color") => {
            let hexes: Vec<&str> = extra.iter().copied().collect();
            let c1 = hexes.first().and_then(|h| aura::parse_hex(h));
            let c2 = hexes.get(1).and_then(|h| aura::parse_hex(h));
            if c1.is_none() && c2.is_none() {
                eprintln!("usage: gu aura color <ff0000> [<0000ff>]");
                return ExitCode::from(2);
            }
            match a.set_color(c1, c2) {
                Ok(e) => {
                    // set_color polls after the write until it reaches the target;
                    // the returned value is the effect that was REALLY read.
                    let applied = c1.is_none_or(|r| r == e.color1) && c2.is_none_or(|r| r == e.color2);
                    println!(
                        "{} {} · color #{}",
                        if applied { "✔" } else { "✘ NO EFFECT —" },
                        aura::mode_name(e.mode_num),
                        aura::format_hex(e.color1)
                    );
                    if aura::is_two_color(e.mode_num) {
                        println!("  second color #{}", aura::format_hex(e.color2));
                    }
                    if applied { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                Err(e) => {
                    eprintln!("could not set the color: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("speed") => {
            let Some(v) = extra.first() else {
                eprintln!("usage: gu aura speed <Low|Med|High>");
                return ExitCode::from(2);
            };
            let matched = aura::SPEEDS.iter().find(|h| h.eq_ignore_ascii_case(v));
            match matched {
                Some(h) => match a.set_speed(h) {
                    Ok(e) => { println!("✔ speed {}", e.speed); ExitCode::SUCCESS }
                    Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
                },
                None => { eprintln!("speed: {}", aura::SPEEDS.join("|")); ExitCode::from(2) }
            }
        }
        Some("direction") => {
            let Some(v) = extra.first() else {
                eprintln!("usage: gu aura direction <{}>", aura::DIRECTIONS.join("|"));
                return ExitCode::from(2);
            };
            match aura::DIRECTIONS.iter().find(|y| y.eq_ignore_ascii_case(v)) {
                Some(y) => match a.set_direction(y) {
                    Ok(e) => { println!("✔ direction {}", e.direction); ExitCode::SUCCESS }
                    Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
                },
                None => { eprintln!("direction: {}", aura::DIRECTIONS.join("|")); ExitCode::from(2) }
            }
        }
        Some("brightness") => {
            let Some(v) = extra.first().and_then(|v| v.parse::<u32>().ok()) else {
                eprintln!("usage: gu aura brightness <0-3>");
                return ExitCode::from(2);
            };
            match a.set_brightness(v) {
                Ok(()) => {
                    println!("✔ brightness {}/3", a.brightness().unwrap_or(v));
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("{e}"); ExitCode::FAILURE }
            }
        }
        Some(n) => match n.parse::<u32>() {
            Ok(m) => match a.set_mode(m) {
                Ok(()) => {
                    println!("✔ {}", aura::mode_name(m));
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("could not set mode {m}: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(_) => {
                eprintln!("usage: gu aura [status|cycle|<mode number>]");
                ExitCode::from(2)
            }
        },
    }
}

// ---------------------------------------------------------------- GPU mode
fn cmd_gpu(request: Option<&str>, confirmed: bool) -> ExitCode {
    use gu_core::gpu::{Gpu, GpuMode};

    let g = match Gpu::connect() {
        Ok(g) => g,
        Err(_) => {
            eprintln!("supergfxd was not found (systemctl status supergfxd)");
            return ExitCode::FAILURE;
        }
    };

    let Some(request) = request else {
        let now = g.mode().unwrap_or(GpuMode::Other(99));
        println!("mode       {} ({})", now.label(), now.name());
        println!("           {}", now.description());
        if let Ok(d) = g.supported() {
            println!(
                "supported  {}",
                d.iter().map(|m| m.name()).collect::<Vec<_>>().join(", ")
            );
        }
        if let Ok(Some(b)) = g.pending_mode() {
            println!("⏳ pending {} — {}", b.label(),
                g.pending_action().map(|e| e.label()).unwrap_or(""));
        }
        println!(
            "supergfxd  {} · {}",
            g.version().unwrap_or_default(),
            g.vendor().unwrap_or_default()
        );
        return ExitCode::SUCCESS;
    };

    let Some(m) = GpuMode::parse(request) else {
        eprintln!("mode: hybrid | integrated | mux");
        return ExitCode::from(2);
    };
    if let Ok(d) = g.supported()
        && !d.contains(&m)
    {
        eprintln!("{} is not supported on this machine", m.label());
        return ExitCode::FAILURE;
    }
    if m.is_risky() && !confirmed {
        eprintln!("⚠ {} is RISKY.", m.label());
        eprintln!("  MUX was tried on this machine and the screen stayed dark; recovery");
        eprintln!("  is hard because it needs a screen. If you still want it:");
        eprintln!("      gu gpu mux --confirm");
        return ExitCode::from(2);
    }

    match g.set_mode(m) {
        Ok(e) => {
            println!("✔ {} requested", m.label());
            let t = e.label();
            if !t.is_empty() {
                println!("  ⏳ {t}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("could not change it: {e}");
            ExitCode::FAILURE
        }
    }
}

// ---------------------------------------------------------------- fan curve
fn cmd_fan(arg: &[&str]) -> ExitCode {
    use gu_core::fan::{self, CurveSet, Fan};

    let array = |a: &[u8; fan::POINTS]| {
        a.iter().map(|v| format!("{v:>4}")).collect::<Vec<_>>().join("")
    };

    match arg {
        [] | ["status"] => {
            println!(
                "mode: {}   (manual = a single curve independent of the profile)",
                if fan::is_manual() { "MANUAL" } else { "automatic" }
            );
            println!("active set: {}", fan::active_set(profile::active()).label());
            for k in CurveSet::ALL {
                println!("\n{}", k.label());
                for f in [Fan::Cpu, Fan::Gpu] {
                    let e = fan::curve(k, f);
                    println!("  {} °C:{}", f.name(), array(&e.temp));
                    println!("  {}  %:{}", " ".repeat(f.name().len() - 1), array(&e.percent));
                }
            }
            println!("\nTo change:  sudo gu fan <set> <cpu|gpu> <8 temperatures> <8 percents>");
            println!("Example:    sudo gu fan manual cpu 0,55,60,65,70,75,80,85 0,5,15,25,35,50,70,90");
            println!("Mode:       sudo gu fan mode manual   |   sudo gu fan mode auto");
            ExitCode::SUCCESS
        }
        ["mode", m] => {
            let manual = match *m {
                "manual" => true,
                "auto" => false,
                _ => {
                    eprintln!("mode: manual | auto");
                    return ExitCode::from(2);
                }
            };
            match fan::set_manual(manual) {
                Ok(()) => {
                    println!("✔ mode: {}", if manual { "MANUAL" } else { "automatic" });
                    println!("  gud applies it on the next round (≤10 s)");
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("could not write: {e} (sudo may be required)"); ExitCode::FAILURE }
            }
        }
        ["reset", k, f] => {
            let (Some(k), Some(f)) = (CurveSet::parse(k), parse_fan(f)) else {
                eprintln!("usage: sudo gu fan reset <set> <cpu|gpu>");
                return ExitCode::from(2);
            };
            match fan::delete_curve(k, f) {
                Ok(()) => { println!("✔ {} / {} returned to the default", k.label(), f.name()); ExitCode::SUCCESS }
                Err(e) => { eprintln!("{e} (sudo may be required)"); ExitCode::FAILURE }
            }
        }
        [k, f] => {
            let (Some(k), Some(f)) = (CurveSet::parse(k), parse_fan(f)) else {
                eprintln!("set: quiet|balanced|performance|manual · fan: cpu|gpu");
                return ExitCode::from(2);
            };
            let e = fan::curve(k, f);
            println!("{} / {}", k.label(), f.name());
            println!("  °C:{}", array(&e.temp));
            println!("   %:{}", array(&e.percent));
            ExitCode::SUCCESS
        }
        [k, f, temp, percent] => {
            let (Some(k), Some(f)) = (CurveSet::parse(k), parse_fan(f)) else {
                eprintln!("set: quiet|balanced|performance|manual · fan: cpu|gpu");
                return ExitCode::from(2);
            };
            let (Some(t), Some(y)) = (parse_eight(temp), parse_eight(percent)) else {
                eprintln!("temperature and percent must be 8 values each, comma separated");
                return ExitCode::from(2);
            };
            let mut e = fan::Curve { temp: t, percent: y };
            let clamped = e.apply_safety();
            if let Err(h) = e.validate() {
                eprintln!("invalid curve: {h}");
                return ExitCode::from(2);
            }
            match fan::save_curve(k, f, &e) {
                Ok(()) => {
                    println!("✔ {} / {} saved", k.label(), f.name());
                    println!("  °C:{}", array(&e.temp));
                    println!("   %:{}", array(&e.percent));
                    if clamped {
                        println!("  ⚠ points above 70 °C were raised by the (T−70)×1.2 safety rule");
                    }
                    println!("  gud applies it on the next round (≤10 s)");
                    ExitCode::SUCCESS
                }
                Err(e) => { eprintln!("{e} (sudo may be required)"); ExitCode::FAILURE }
            }
        }
        _ => {
            eprintln!("usage: gu fan [status | <set> <fan> [<8 °C> <8 %>] | mode <manual|auto> | reset <set> <fan>]");
            ExitCode::from(2)
        }
    }
}

fn parse_fan(s: &str) -> Option<gu_core::fan::Fan> {
    match s.trim().to_ascii_lowercase().as_str() {
        "cpu" => Some(gu_core::fan::Fan::Cpu),
        "gpu" => Some(gu_core::fan::Fan::Gpu),
        _ => None,
    }
}

fn parse_eight(s: &str) -> Option<[u8; gu_core::fan::POINTS]> {
    let v: Vec<u8> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (v.len() == gu_core::fan::POINTS).then(|| {
        let mut a = [0u8; gu_core::fan::POINTS];
        a.copy_from_slice(&v);
        a
    })
}

// ---------------------------------------------------------------- power levers
fn cmd_power(arg: &[&str]) -> ExitCode {
    use gu_core::lever;

    if arg.first() == Some(&"tcc") {
        let Some(t) = lever::tcc_offset() else {
            eprintln!("there is no TCC Offset node");
            return ExitCode::FAILURE;
        };
        let Some(v) = arg.get(1) else {
            println!("TCC Offset: {} / {}", t.current, t.max);
            println!("  raising it = lowering the temperature ceiling = quieter");
            println!("  usage: sudo gu power tcc <0..{}>", lever::TCC_REASONABLE_MAX);
            return ExitCode::SUCCESS;
        };
        let Ok(n) = v.parse::<i64>() else {
            eprintln!("a number was expected: {v}");
            return ExitCode::from(2);
        };
        if n > lever::TCC_REASONABLE_MAX {
            eprintln!(
                "⚠ {n} is above the reasonable upper bound of {} — lowering the ceiling\n\
                 that far keeps the machine permanently throttled. max_state being {}\n\
                 does not mean this is safe.",
                lever::TCC_REASONABLE_MAX,
                t.max
            );
            return ExitCode::from(2);
        }
        return match lever::tcc_write(n) {
            Ok(()) => {
                // EFFECT confirmation: read back. The real effect is measured under load.
                let readback = lever::tcc_offset().map(|t| t.current);
                if readback == Some(n) {
                    println!("✔ TCC Offset {} → {n}", t.current);
                    println!("  effect confirmation under load: ./tests/f6-tcc.sh");
                    ExitCode::SUCCESS
                } else {
                    println!("✘ written but the read-back is {readback:?} — NO EFFECT");
                    ExitCode::FAILURE
                }
            }
            Err(e) => {
                eprintln!("could not write: {e}");
                if unsafe { libc::geteuid() } != 0 {
                    eprintln!("  (root is required: sudo gu power tcc {n})");
                }
                ExitCode::FAILURE
            }
        };
    }
    if let Some(b) = arg.first() {
        eprintln!("unknown subcommand: {b} (tcc)");
        return ExitCode::from(2);
    }

    println!("RAPL");
    for b in lever::rapl_zones() {
        println!(
            "  {:<16} {:<10} energy: {}",
            b.control_type,
            b.name,
            if b.energy_readable { "readable" } else { "0400 — root" }
        );
        for k in &b.constraints {
            let p = k.window_us.map(|w| format!("{:.1} s", w as f64 / 1e6)).unwrap_or("-".into());
            let note = match k.name.as_str() {
                "long_term" => "  ← PL1, operating limit",
                "peak_power" => "  ← PL4, PROTECTION CEILING (not a target)",
                _ => "",
            };
            println!("      {:<12} {:>6.1} W   window {p}{note}", k.name, k.limit_w);
        }
    }

    println!("\nTCC OFFSET  (lowers the temperature ceiling — the quietness lever candidate)");
    match lever::tcc_offset() {
        Some(t) => println!("  {} / {}   ({})", t.current, t.max, t.path.display()),
        None => println!("  not found"),
    }

    println!("\nUNCORE");
    match lever::uncore() {
        Some(u) => println!(
            "  {} MHz   (range {}–{} MHz)",
            u.current_khz.map(|v| v / 1000).unwrap_or(0),
            u.min_khz.map(|v| v / 1000).unwrap_or(0),
            u.max_khz.map(|v| v / 1000).unwrap_or(0)
        ),
        None => println!("  not found"),
    }

    println!("\nPPT  (the asus-nb-wmi platform node — the armoury path is ENODEV)");
    for (a, v) in lever::ppt_read() {
        match v {
            Some(v) => println!("  {a:<20} {v}"),
            None => println!("  {a:<20} none"),
        }
    }
    println!("  ⚠ the units are unknown (5/5/5/5/75 — cannot be watts); no write until the unit is resolved");

    println!("\nMEASUREMENT INFRASTRUCTURE");
    println!(
        "  perf PMU        {}",
        if lever::perf_pmu_ready() { "ready — threshold 3.323 W (5 s)" } else { "MISSING (perf_event_paranoid > 0)" }
    );
    println!(
        "  debugfs WMI     {}",
        if lever::wmi_debugfs_present() { "present" } else { "missing or root required" }
    );
    println!("\n⚠ The only writable lever right now is TCC: `sudo gu power tcc <n>`.");
    println!("  RAPL writes will be measured with the real adapter plugged in — a 110 W test at 60 W is meaningless.");
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------- rule
fn cmd_rule(arg: &[&str]) -> ExitCode {
    use gu_core::rule::{self, HzTarget, ProfileTarget};

    if arg.first() == Some(&"--reset") || arg.first() == Some(&"reset") {
        return match rule::reset() {
            Ok(()) => {
                println!("✔ the rules were returned to the defaults");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("✘ {e}");
                ExitCode::FAILURE
            }
        };
    }

    // Assignment: <source>.<field>=<value>
    if let Some(assignment) = arg.iter().find(|a| a.contains('=')) {
        let (key, value) = assignment.split_once('=').unwrap();
        return match rule::write_rule(key.trim(), value.trim()) {
            Ok(()) => {
                println!("✔ {key} = {value}");
                println!("  file: {}", rule::rule_file().display());
                println!("  the agent applies it on the next source change;");
                println!("  to try it right away: gu agent --once");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("✘ {e}");
                ExitCode::from(2)
            }
        };
    }

    // List
    let current = PowerSource::detect();
    println!("file: {}", rule::rule_file().display());
    println!();
    println!("{:<10} {:<10} {:<12} {:<12}", "source", "hz", "hz_quiet", "profile");
    println!("{:-<10} {:-<10} {:-<12} {:-<12}", "", "", "", "");
    for name in rule::SOURCES {
        let Some(k) = rule::source_from_key(name) else { continue };
        let r = rule::rule(&k);
        let defaults = rule::default_rule(&k);
        let symbol = if k.key() == current.key() { "◀ now" } else { "" };
        let d = |changed: bool| if changed { "*" } else { " " };
        println!(
            "{:<10} {:<10} {:<12} {:<12} {}",
            name,
            format!("{}{}", r.hz.human(), d(r.hz != defaults.hz)),
            format!(
                "{}{}",
                r.hz_quiet.map(|h| h.human()).unwrap_or("none".into()),
                d(r.hz_quiet != defaults.hz_quiet)
            ),
            format!(
                "{}{}",
                match r.profile {
                    ProfileTarget::Remember => rule::remembered(&k)
                        .map(|p| format!("remember ({})", p.name()))
                        .unwrap_or("remember (none yet)".into()),
                    ProfileTarget::Leave => "leave".into(),
                    ProfileTarget::Fixed(p) => p.name().into(),
                },
                d(r.profile != defaults.profile)
            ),
            symbol
        );
    }
    println!();
    println!("* = changed from the default");
    println!();
    println!("hz / hz_quiet : max | leave | <mHz>   (60000 = 60 Hz) | none");
    println!("profile       : remember | leave | quiet | balanced | performance");
    println!("hz_quiet only applies while the active profile is Quiet.");
    println!();
    println!("example: gu rule battery.hz_quiet=60000");
    println!("         gu rule ac_weak.profile=leave");
    let _ = HzTarget::Max;
    ExitCode::SUCCESS
}

// ---------------------------------------------------------------- display
fn cmd_display(request: Option<&str>, quiet: bool) -> ExitCode {
    let Some(b) = display::select_backend() else {
        eprintln!("no display backend was found (Mutter or kscreen-doctor is required)");
        return ExitCode::FAILURE;
    };
    let d = match b.status() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("could not read the display state: {e}");
            return ExitCode::FAILURE;
        }
    };

    match request {
        None | Some("status") => {
            println!(
                "backend        {} ({}, {})",
                b.name(),
                if b.verified() { "verified" } else { "BLIND" },
                match b.persistence_support() {
                    display::PersistenceSupport::TemporaryOnly => "temporary only",
                    display::PersistenceSupport::PersistentOnly => "persistent only",
                }
            );
            println!("monitor        {} ({})", d.name, d.connector);
            match d.current() {
                Some(m) => println!(
                    "current        {}×{} @ {:.3} Hz{}",
                    m.width,
                    m.height,
                    m.hz(),
                    if m.vrr { "  +vrr" } else { "" }
                ),
                None => println!("current        could not be read"),
            }
            if let (Some(s), Some(max)) = (d.current(), d.max_mhz()) {
                let available: Vec<String> = d
                    .modes
                    .iter()
                    .filter(|m| {
                        m.width == s.width && m.height == s.height && m.vrr == s.vrr
                    })
                    .map(|m| format!("{:.3}", m.hz()))
                    .collect();
                println!("same resolution {} modes: {}", available.len(), available.join(", "));
                println!("max            {:.3} Hz", max as f64 / 1000.0);
            }
            ExitCode::SUCCESS
        }
        Some(target) => {
            let mhz = match target {
                "max" => match d.max_mhz() {
                    Some(m) => m,
                    None => {
                        eprintln!("the maximum rate could not be determined");
                        return ExitCode::FAILURE;
                    }
                },
                s => match s.parse::<f64>() {
                    Ok(v) if v > 0.0 => (v * 1000.0).round() as u32,
                    _ => {
                        eprintln!("usage: gu display [status|max|<Hz>]");
                        return ExitCode::from(2);
                    }
                },
            };
            let Some(m) = d.nearest(mhz).cloned() else {
                eprintln!("no suitable mode was found");
                return ExitCode::FAILURE;
            };
            if m.current {
                println!("✔ already {:.3} Hz", m.hz());
                return ExitCode::SUCCESS;
            }
            if let Err(e) = b.apply_mode(&m.id) {
                eprintln!("✘ {e}");
                return ExitCode::FAILURE;
            }
            // EFFECT confirmation: read back. The return value does not count as
            // proof — on KDE the exit code lies, on GNOME the call can be
            // swallowed silently.
            std::thread::sleep(std::time::Duration::from_millis(300));
            let readback = b.status().ok().and_then(|d| d.current().cloned());
            match readback {
                Some(c) if c.mhz == m.mhz => {
                    println!("{}{:.3} Hz", if quiet { "" } else { "✔ " }, c.hz());
                    ExitCode::SUCCESS
                }
                Some(c) => {
                    println!("✘ written but NO EFFECT — still {:.3} Hz", c.hz());
                    ExitCode::FAILURE
                }
                None => {
                    println!("? applied, could not be read back");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

// ---------------------------------------------------------------- shortcut
fn cmd_shortcut(sub: Option<&str>) -> ExitCode {
    let Some(b) = shortcut::select_backend() else {
        eprintln!(
            "no shortcut backend was found.\n\
             GNOME needs gsettings, KDE needs the XDG portal (Plasma 6.5+)."
        );
        return ExitCode::FAILURE;
    };

    let self_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "gu".into());

    let bindings = [
        (Key::Rog, format!("{self_path} profile cycle -q -b")),
        (Key::FnF4, format!("{self_path} aura cycle -q -b")),
    ];

    match sub {
        None | Some("status") => {
            println!(
                "backend       {} ({})",
                b.name(),
                if b.verified() { "verified" } else { "BLIND — not tested live" }
            );
            for (t, _) in &bindings {
                let d = match b.status(*t) {
                    Binding::Ours(c) => format!("ours → {c}"),
                    Binding::Foreign { name, command } => format!("FOREIGN: {name} → {command}"),
                    Binding::Unbound => "not bound".into(),
                };
                println!("{:<8} {:<14} {d}", t.id(), t.keysym());
            }
            ExitCode::SUCCESS
        }
        Some("install") => {
            let mut error = false;
            for (t, command) in &bindings {
                match b.install(*t, command) {
                    Ok(()) => println!("✔ {} → {command}", t.keysym()),
                    Err(e) => {
                        eprintln!("✘ {}: {e}", t.keysym());
                        error = true;
                    }
                }
            }
            if !error {
                println!("\nPress the ROG key and try it. To remove: gu shortcut uninstall");
            }
            if error { ExitCode::FAILURE } else { ExitCode::SUCCESS }
        }
        Some("uninstall") => {
            for (t, _) in &bindings {
                match b.remove(*t) {
                    Ok(()) => println!("✔ {} removed", t.keysym()),
                    Err(e) => eprintln!("✘ {}: {e}", t.keysym()),
                }
            }
            ExitCode::SUCCESS
        }
        Some(x) => {
            eprintln!("unknown subcommand: {x} (install|uninstall|status)");
            ExitCode::from(2)
        }
    }
}

// ---------------------------------------------------------------- status
fn status() {
    let t = Telemetry::collect();
    let source = PowerSource::detect();

    println!("POWER");
    println!("  source         {source}");
    if let (Some(y), Some(w)) = (t.battery_percent, t.battery_watt) {
        let direction = if source.is_ac() { "charging/supply" } else { "discharge" };
        print!("  battery        {y}%  {w:.1} W {direction}");
        if let Some(s) = t.battery_health {
            print!("  · health {s:.0}%");
        }
        if let Some(l) = t.charge_limit {
            print!("  · limit {l}%");
        }
        println!();
    }

    println!("\nPROFILE");
    let active = profile::active();
    print!("  active         ");
    match active {
        Some(p) => println!("{}  (ttp={})", p.label(), p.expected_ttp()),
        None => println!("could not be read"),
    }
    if let Some(s) = profile::read_sysfs() {
        let agrees = if Some(s) == active { "" } else { "  ⚠ DRIFT" };
        println!("  asus-wmi       {s}{agrees}");
    }
    println!("  epp            {}", sensor::epp().unwrap_or("-".into()));
    match gu_core::ppd::Ppd::connect().and_then(|p| p.active()) {
        Ok(a) => {
            let expected = active.map(|p| p.ppd_name()).unwrap_or("");
            let agrees = if a == expected { "" } else { "  ⚠ DRIFT" };
            println!("  ppd            {a}{agrees}");
        }
        Err(_) => println!("  ppd            could not be reached"),
    }

    println!("\nTHERMAL");
    if let Some(c) = t.pkg_temp {
        println!("  package        {c:.0} °C");
    }
    match (t.cpu_fan, t.gpu_fan) {
        (Some(c), Some(g)) => println!("  fans           cpu {c} rpm · gpu {g} rpm"),
        (Some(c), None) => println!("  fans           cpu {c} rpm"),
        _ => {}
    }
    println!(
        "  custom curve   {}",
        match sensor::custom_curve_on() {
            Some(true) => "on (pwm1_enable=1)",
            Some(false) => "off — firmware curve",
            None => "could not be read",
        }
    );

    println!("\nAURA");
    match Aura::connect() {
        Ok(a) => {
            let m = a.mode_num().unwrap_or(0);
            let d = a.supported().unwrap_or_default();
            println!("  mode           {} ({m})", aura::mode_name(m));
            println!("  supported      {} effects", d.len());
        }
        Err(_) => println!("  the asusd Aura object was not found"),
    }

    println!("\nSHORTCUT");
    match shortcut::select_backend() {
        Some(b) => {
            println!("  backend        {}", b.name());
            for key in [Key::Rog, Key::FnF4] {
                let d = match b.status(key) {
                    Binding::Ours(_) => "ours",
                    Binding::Foreign { .. } => "foreign",
                    Binding::Unbound => "not bound",
                };
                println!("  {:<14} {d}", key.keysym());
            }
        }
        None => println!("  no backend was found"),
    }

    println!("\nGPU");
    println!(
        "  dGPU           {}",
        t.dgpu_status.as_deref().unwrap_or("not found")
    );
    println!("  temp           none (no nvidia sensor in hwmon; NVML wakes the card)");
}
