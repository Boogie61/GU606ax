//! Intent lock — for rapid successive key presses.
//!
//! The problem was measured: a `performance → quiet` transition takes ~700 ms
//! (ppd → the `asus-ppd-izle` bridge → sysfs). If the ROG key is pressed a second
//! time inside that window, `cycle` reads the **current `ttp`** — that is, it does
//! not see the transition that has not landed yet, and advances the cycle from the
//! wrong place.
//!
//! Solution: the last **intent** is kept in a short-lived file. Inside the window
//! the cycle advances from the last intent, not from the current state.
//!
//! The notification `replaces_id` lives here too — three presses must not pile up
//! three bubbles.

use crate::feedback::runtime_dir;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// A second press inside this window counts as part of "the same run".
/// The measured transition takes ~700 ms; the window is a bit over twice that.
pub const WINDOW_MS: u128 = 1800;

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

fn file(name: &str) -> PathBuf {
    runtime_dir().join(name)
}

/// Read the last intent — `None` if the window has passed.
pub fn read(name: &str) -> Option<String> {
    let content = std::fs::read_to_string(file(name)).ok()?;
    let (value, ts) = content.trim().split_once(' ')?;
    let ts: u128 = ts.parse().ok()?;
    (now_ms().saturating_sub(ts) < WINDOW_MS).then(|| value.to_string())
}

/// Record the intent. Write errors are swallowed silently — the lock is an
/// improvement, not a requirement; the app must still work without `/run`.
pub fn write(name: &str, value: &str) {
    let _ = std::fs::write(file(name), format!("{value} {}", now_ms()));
}

/// Read the notification id (no aging check — a bubble may be long-lived).
pub fn notification_id(name: &str) -> u32 {
    std::fs::read_to_string(file(name))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn write_notification_id(name: &str, id: u32) {
    let _ = std::fs::write(file(name), id.to_string());
}
