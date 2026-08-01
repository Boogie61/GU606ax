//! `gud` — the GU606AX system daemon.
//!
//! **It has exactly one job and nothing can replace it:** on every profile change
//! the kernel sets `custom_fan_curves[*].enabled = false`. So the custom fan curve
//! silently drops as the profile changes, and only something that keeps watch
//! continuously can fix it. That is `gud`'s reason for existing; nothing else
//! needs root.
//!
//! **Why `poll(POLLPRI)`:** `/sys/firmware/acpi/platform_profile` is the only node
//! woken up on all four of the write paths (class node, aggregate node, Fn key,
//! `ttp`). The class node's own `profile` attribute does **not** `sysfs_notify` —
//! watching that one would make us miss every path that writes quiet.
//!
//! ⚠️ **Busy-loop pitfall:** if a fresh fd is `poll`ed without reading it,
//! `POLLPRI|POLLERR` returns instantly and continuously → 100% CPU. Every round
//! reads **to EOF** first and then polls. `POLLIN` is not watched (with the sysfs
//! `DEFAULT_POLLMASK` it always looks ready).
//!
//! **The aggregate node's VALUE is not used** — since it is the intersection of two
//! providers, `quiet` is not there and it returns `custom` when the providers
//! diverge. It is only an event source; the real profile is read from
//! `throttle_thermal_policy`.

use gu_core::fan::{self, CurveSet, Fan};
use gu_core::profile::{self, Profile};
use std::fs::File;
use std::io::Read;
use std::os::unix::io::AsRawFd;
use std::time::{Duration, Instant};

const AGGREGATE: &str = "/sys/firmware/acpi/platform_profile";
/// EPP and curve state emit no signal — periodic safety net.
const PERIOD: Duration = Duration::from_secs(10);
/// So the driver can settle after a profile change.
const SETTLE_MS: u64 = 250;

fn log(m: &str) {
    println!("gud: {m}");
}

fn main() -> std::process::ExitCode {
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };

    let arg: Vec<String> = std::env::args().skip(1).collect();
    match arg.first().map(String::as_str) {
        Some("--install") => return std::process::ExitCode::from(install() as u8),
        Some("--uninstall") => return std::process::ExitCode::from(uninstall() as u8),
        Some("--once") => {
            apply(profile::active());
            return std::process::ExitCode::SUCCESS;
        }
        Some(b) => {
            eprintln!("unknown argument: {b} (--install|--uninstall|--once)");
            return std::process::ExitCode::from(2);
        }
        None => {}
    }

    if unsafe { libc::geteuid() } != 0 {
        eprintln!("gud requires root (fan curve nodes are 644 root:root)");
        return std::process::ExitCode::FAILURE;
    }

    watch()
}

fn watch() -> std::process::ExitCode {
    let Ok(mut f) = File::open(AGGREGATE) else {
        eprintln!("could not open {AGGREGATE}");
        return std::process::ExitCode::FAILURE;
    };

    log("watch started");
    let mut last = profile::active();
    apply(last);
    let mut last_periodic = Instant::now();

    loop {
        // ⚠️ Read to EOF FIRST — otherwise poll returns instantly and sets up a busy loop.
        let mut drain = String::new();
        let _ = f.read_to_string(&mut drain);
        use std::io::Seek;
        let _ = f.rewind();

        let mut pfd = libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLPRI | libc::POLLERR,
            revents: 0,
        };
        // The timeout also drives the periodic check.
        let n = unsafe { libc::poll(&mut pfd, 1, PERIOD.as_millis() as i32) };

        if n > 0 {
            // An event arrived: wait for the driver to settle, then read the REAL profile.
            std::thread::sleep(Duration::from_millis(SETTLE_MS));
            let now = profile::active();
            if now != last {
                log(&format!(
                    "profile {} → {}",
                    last.map(|p| p.name()).unwrap_or("?"),
                    now.map(|p| p.name()).unwrap_or("?")
                ));
                apply(now);
                last = now;
            } else {
                // Same profile but an event arrived — the curve may have dropped anyway.
                keep_watch(now);
            }
        } else if last_periodic.elapsed() >= PERIOD {
            keep_watch(profile::active());
            last_periodic = Instant::now();
        }
    }
}

/// Silently put the curve back if it dropped. Hot path — writes only `enable`.
fn keep_watch(p: Option<Profile>) {
    if !management_enabled() {
        return;
    }
    for f in [Fan::Cpu, Fan::Gpu] {
        if fan::is_enabled(f) == Some(false) {
            match fan::reenable(f) {
                Ok(()) => log(&format!(
                    "{} curve had dropped, put back ({})",
                    f.name(),
                    fan::active_set(p).name()
                )),
                Err(e) => log(&format!("{} could not be re-enabled: {e}", f.name())),
            }
        }
    }
}

/// Write the preset curve for the profile in full (16 values + enable last).
fn apply(p: Option<Profile>) {
    if !management_enabled() {
        log("fan curve management is off (no /etc/gu/fan-curve)");
        return;
    }
    // If manual mode is on the profile is ignored — the user's Manual curve is applied.
    let set = fan::active_set(p);
    if set != CurveSet::Manual && p.is_none() {
        log("could not read the profile, curve not applied");
        return;
    }
    for f in [Fan::Cpu, Fan::Gpu] {
        let c = fan::curve(set, f);
        match fan::write(f, &c) {
            Ok(()) => {
                // The read-back comes from the driver's cache, it VERIFIES NOTHING (pitfall 3).
                // The only valid evidence is RPM; `gu fan measure` does that.
                let enabled = fan::is_enabled(f) == Some(true);
                log(&format!(
                    "{} curve written ({}{}) enable={} — effect confirmation is done with RPM",
                    f.name(),
                    set.name(),
                    if set == CurveSet::Manual { ", profile-independent" } else { "" },
                    if enabled { "1" } else { "?" }
                ));
            }
            Err(e) => log(&format!("{} curve could not be written: {e}", f.name())),
        }
    }
}

/// Is fan curve management on. Default **off** — `gud` does not touch the fans
/// until the user turns it on explicitly.
fn management_enabled() -> bool {
    std::path::Path::new("/etc/gu/fan-curve").exists()
}

// ---------------------------------------------------------------- install
const UNIT: &str = "\
[Unit]
Description=gud — GU606AX fan curve watchman
# ⚠️ After=power-profiles-daemon.service IS NOT WRITTEN: combined with the
# After=multi-user.target in ppd's unit it closes an ordering cycle and systemd
# SILENTLY drops the start job of the service (measured on 2026-07-30).
After=dbus.service
Wants=dbus.service

[Service]
Type=simple
ExecStart=/usr/local/bin/gud
Restart=on-failure
RestartSec=5

# Hardening — if these four lines are written wrong the daemon SILENTLY becomes
# useless. In asusd.service the first two are false on purpose; someone copying
# the template blindly would 'fix' them and make the daemon inoperative.
PrivateDevices=false
ProtectKernelTunables=false
ReadWritePaths=/sys
ProtectSystem=strict
ProtectHome=yes
NoNewPrivileges=yes
RestrictAddressFamilies=AF_UNIX AF_NETLINK

[Install]
WantedBy=multi-user.target
";

fn install() -> i32 {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("install requires root:  sudo gud --install");
        return 1;
    }
    let self_path = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("could not find my own path: {e}");
            return 1;
        }
    };
    let target = "/usr/local/bin/gud";
    if self_path.display().to_string() != target
        && let Err(e) = std::fs::copy(&self_path, target)
    {
        eprintln!("could not copy → {target}: {e}");
        return 1;
    }
    println!("✔ {target}");

    if let Err(e) = std::fs::write("/etc/systemd/system/gud.service", UNIT) {
        eprintln!("could not write the unit: {e}");
        return 1;
    }
    println!("✔ /etc/systemd/system/gud.service");

    let _ = std::fs::create_dir_all("/etc/gu");
    println!("\nFan curve management is **off by default**. To turn it on:");
    println!("  sudo touch /etc/gu/fan-curve");
    println!("  sudo systemctl enable --now gud");
    println!("\nStatus:  systemctl status gud");
    println!("Journal: journalctl -u gud -f");
    0
}

fn uninstall() -> i32 {
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("uninstall requires root:  sudo gud --uninstall");
        return 1;
    }
    for a in [
        vec!["disable", "--now", "gud.service"],
        vec!["daemon-reload"],
    ] {
        let _ = std::process::Command::new("systemctl").args(&a).status();
    }
    let _ = std::fs::remove_file("/etc/systemd/system/gud.service");
    // Hand the fans back to the firmware.
    for f in [Fan::Cpu, Fan::Gpu] {
        let _ = fan::disable(f);
    }
    println!("✔ gud uninstalled, fans returned to the firmware curve");
    0
}
