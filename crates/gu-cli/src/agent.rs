//! `gu agent` — the long-lived process that sits on the session side.
//!
//! **Why here and not in `gud`:** the display (Mutter/KWin), the portal shortcut and
//! the OSD all live on the **session** bus; a root system daemon has no session bus.
//! This is a structural boundary, not a preference.
//!
//! **Why polling and not signals:** a source change has two independent signs —
//! `ACAD/online` (UPower reports this) and the `ucsi-source-psy-*` watt (UPower does
//! **not** report it, it changes silently when the USB-C power contract is
//! renegotiated). The reliable way to catch both is a 1 s poll; the cost is not
//! measurable (a few sysfs reads).
//!
//! **Settle delay:** a source change is not applied until it has stayed stable for
//! 2 s. So the profile does not jump while the plug goes in and out.

use gu_core::display;
use gu_core::profile;
use gu_core::rule::{self, HzTarget};
use gu_core::PowerSource;
use std::time::{Duration, Instant};

/// A source is not applied until it has stayed stable for this long.
const SETTLE: Duration = Duration::from_secs(2);
/// A profile we wrote ourselves does not count as a "user choice" within this window.
const SELF_WRITE_WINDOW: Duration = Duration::from_secs(6);
const TICK: Duration = Duration::from_millis(1000);

pub fn run(once: bool) -> i32 {
    let mut last_applied: Option<PowerSource> = None;
    let mut pending: Option<(PowerSource, Instant)> = None;
    let mut last_profile = profile::active();
    let mut self_wrote_at: Option<Instant> = None;

    log("agent started");

    loop {
        let source = PowerSource::detect();

        // --- source change: with the settle delay ---
        let changed = last_applied.as_ref() != Some(&source);
        if changed {
            match &pending {
                Some((b, _)) if *b == source => {}
                _ => pending = Some((source.clone(), Instant::now())),
            }
        } else {
            pending = None;
        }

        let ready = pending
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() >= SETTLE);

        if ready || (once && last_applied.is_none()) {
            apply(&source);
            last_applied = Some(source.clone());
            pending = None;
            self_wrote_at = Some(Instant::now());
            last_profile = profile::active();
        }

        // --- learn if the user changed the profile by hand ---
        let current = profile::active();
        if current != last_profile {
            let ours = self_wrote_at.is_some_and(|t| t.elapsed() < SELF_WRITE_WINDOW);
            if !ours && let Some(p) = current {
                rule::remember(&source, p);
                log(&format!("learned: {} → {}", source.key(), p.name()));
            }
            last_profile = current;
        }

        if once {
            return 0;
        }
        std::thread::sleep(TICK);
    }
}

fn apply(source: &PowerSource) {
    let t = rule::target(source);
    log(&format!(
        "source {} → profile {} ({}), hz {}",
        source,
        t.profile.map(|p| p.name()).unwrap_or("leave"),
        if t.remembered { "remembered" } else { "rule" },
        t.hz.human()
    ));

    // Profile — through ppd, with effect confirmation. Skipped when `leave`.
    match t.profile {
        Some(p) => {
            let s = profile::apply(p, 0);
            log(&format!("  profile: {} {}", s.symbol(), s));
        }
        None => log("  profile: left alone"),
    }

    // Display — silently skipped when there is no backend (§8.2 rule 11).
    let Some(b) = display::select_backend() else {
        log("  display: no backend, skipped");
        return;
    };
    let Ok(d) = b.status() else {
        log("  display: state could not be read");
        return;
    };
    let target_mhz = match t.hz {
        HzTarget::Leave => {
            log("  display: left alone");
            return;
        }
        HzTarget::Max => match d.max_mhz() {
            Some(m) => m,
            None => return,
        },
        HzTarget::Fixed(m) => m,
    };
    let Some(m) = d.nearest(target_mhz).cloned() else {
        return;
    };
    if m.current {
        log(&format!("  display: already {:.3} Hz", m.hz()));
        return;
    }
    match b.apply_mode(&m.id) {
        Ok(()) => {
            std::thread::sleep(Duration::from_millis(300));
            let readback = b.status().ok().and_then(|d| d.current().cloned());
            match readback {
                Some(c) if c.mhz == m.mhz => log(&format!("  display: ✔ {:.3} Hz", c.hz())),
                Some(c) => log(&format!("  display: ✘ NO EFFECT — still {:.3} Hz", c.hz())),
                None => log("  display: ? could not be read back"),
            }
        }
        Err(e) => log(&format!("  display: ✘ {e}")),
    }
}

fn log(m: &str) {
    // Goes to the systemd --user journal; read with `journalctl --user -u gu-agent`.
    println!("gu-agent: {m}");
}

// ---------------------------------------------------------------- install
const UNIT: &str = "\
[Unit]
Description=gu agent — profile and refresh rate by power source
# Session bus access is required; a graphical session is expected.
After=graphical-session.target
PartOf=graphical-session.target

[Service]
Type=simple
ExecStart=%h/.local/bin/gu agent
Restart=on-failure
RestartSec=5

[Install]
WantedBy=graphical-session.target
";

const DESKTOP_ENTRY: &str = "\
[Desktop Entry]
Type=Application
Name=gu
Comment=GU606AX control tool
Categories=System;Settings;HardwareSettings;
Exec=gu-gui
Icon=power-profile-balanced-symbolic
Terminal=false
Categories=System;Settings;
NoDisplay=false
";

pub fn install() -> i32 {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
    let bin_d = format!("{home}/.local/bin");
    let unit_d = format!("{home}/.config/systemd/user");
    let app_d = format!("{home}/.local/share/applications");
    for d in [&bin_d, &unit_d, &app_d] {
        let _ = std::fs::create_dir_all(d);
    }

    // Copy ourselves to ~/.local/bin/gu — the systemd unit wants a fixed path.
    let source = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("could not find my own path: {e}");
            return 1;
        }
    };
    let target = format!("{bin_d}/gu");
    if source.display().to_string() != target {
        if let Err(e) = std::fs::copy(&source, &target) {
            eprintln!("could not copy → {target}: {e}");
            return 1;
        }
        println!("✔ {target}");
    }

    let unit = format!("{unit_d}/gu-agent.service");
    if let Err(e) = std::fs::write(&unit, UNIT) {
        eprintln!("could not write the unit: {e}");
        return 1;
    }
    println!("✔ {unit}");

    // .desktop — the portal requires `Registry.Register` to match the app_id's
    // basename, so it was pulled from Phase 3 back to Phase 1.
    let desktop = format!("{app_d}/{}.desktop", gu_core::feedback::APP_ID);
    if let Err(e) = std::fs::write(&desktop, DESKTOP_ENTRY) {
        eprintln!("could not write .desktop: {e}");
        return 1;
    }
    println!("✔ {desktop}");

    for args in [
        vec!["--user", "daemon-reload"],
        vec!["--user", "enable", "--now", "gu-agent.service"],
    ] {
        let o = std::process::Command::new("systemctl").args(&args).status();
        match o {
            Ok(s) if s.success() => {}
            _ => eprintln!("warning: systemctl {} failed", args.join(" ")),
        }
    }

    println!("\nStatus:    systemctl --user status gu-agent");
    println!("Journal:   journalctl --user -u gu-agent -f");
    println!("Uninstall: gu agent --uninstall");
    0
}

pub fn uninstall() -> i32 {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home".into());
    for args in [
        vec!["--user", "disable", "--now", "gu-agent.service"],
        vec!["--user", "daemon-reload"],
    ] {
        let _ = std::process::Command::new("systemctl").args(&args).status();
    }
    let _ = std::fs::remove_file(format!("{home}/.config/systemd/user/gu-agent.service"));
    println!("✔ gu-agent uninstalled (the binary and the .desktop remain)");
    0
}
