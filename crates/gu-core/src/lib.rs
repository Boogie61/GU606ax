//! `gu-core` — the GU606AX hardware layer.
//!
//! Strategy: `00-STRATEGY.md`. This entire crate is subject to the four
//! invariants in §8:
//!
//! 1. A node is resolved by `name` on every access; the index is never cached.
//! 2. ppd/asusd write first, we write second.
//! 3. EPP is applied independently of the profile.
//! 4. We verify the **effect**, not the value.

pub mod aura;
pub mod display;
pub mod fan;
pub mod feedback;
pub mod gpu;
pub mod intent;
pub mod lever;
pub mod outcome;
pub mod power_source;
pub mod ppd;
pub mod profile;
pub mod rule;
pub mod sensor;
pub mod shortcut;
pub mod sysfs;

pub use aura::Aura;
pub use feedback::{Icon, Notification};
pub use outcome::{Effect, MeasurementBlocker, Outcome};
pub use power_source::PowerSource;
pub use profile::Profile;
pub use sensor::Telemetry;
pub use shortcut::Key;
