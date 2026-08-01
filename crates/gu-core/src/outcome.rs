//! The write contract — the distinguishing piece of this project.
//!
//! On this machine a write has **five** distinct outcomes, and the type system
//! must not paper over them:
//!
//! * a `gpu_mux_mode` write sticks and nothing happens
//! * a RAPL write is silently accepted, the embedded controller does not enforce it
//! * a fan curve read-back comes from the **driver's RAM cache** — it verifies nothing
//! * asusd reverts EPP *after* we write it
//! * with no measurement instrument, "no effect" and "could not measure" blur together
//!
//! `asus-profil-oto` worked wrong for months because it logged its **intent**
//! into the journal, not the read-back. This enum exists so we do not repeat it.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Written, read back, effect measured with a difference **above the threshold**.
    Applied(Effect),
    /// Written, read back, effect measured and it stayed **below** the threshold.
    WrittenNoEffect(Effect),
    /// Written, read back, but the effect **could not be measured**. Not to be confused with "no effect".
    WrittenEffectUnmeasurable(MeasurementBlocker),
    /// The write was rejected. ENODEV 19, EACCES 13, ENOTSUP 95.
    Rejected(i32),
    /// Written, then **overwritten by someone else**. A failure with a time dimension.
    Reverted { culprit: String, found: String },
}

impl Outcome {
    /// Single-character marker shown to the user.
    pub fn symbol(&self) -> &'static str {
        match self {
            Outcome::Applied(_) => "✔",
            Outcome::WrittenNoEffect(_) => "✘",
            Outcome::WrittenEffectUnmeasurable(_) => "?",
            Outcome::Rejected(_) => "⊘",
            Outcome::Reverted { .. } => "↺",
        }
    }

    pub fn is_success(&self) -> bool {
        matches!(self, Outcome::Applied(_))
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Applied(e) => write!(f, "applied ({e})"),
            Outcome::WrittenNoEffect(e) => write!(f, "written but NO EFFECT ({e})"),
            Outcome::WrittenEffectUnmeasurable(s) => write!(f, "written, effect unmeasurable — {s}"),
            Outcome::Rejected(e) => write!(f, "rejected (errno {e}: {})", errno_name(*e)),
            Outcome::Reverted { culprit, found } => {
                write!(f, "written, then REVERTED (culprit: {culprit}, found: {found})")
            }
        }
    }
}

pub fn errno_name(e: i32) -> &'static str {
    match e {
        1 => "EPERM",
        13 => "EACCES",
        16 => "EBUSY",
        19 => "ENODEV",
        22 => "EINVAL",
        95 => "ENOTSUP",
        _ => "?",
    }
}

/// A measured effect. The threshold travels in the `threshold` field so the
/// decision stays auditable.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
    pub metric: &'static str,
    pub a_mean: f64,
    pub b_mean: f64,
    pub threshold: f64,
    pub n_repeats: u32,
}

impl Effect {
    /// Threshold-free, instant confirmation — for zero-cost levers like the profile and EPP.
    pub fn instant(metric: &'static str, expected: f64, found: f64) -> Self {
        Effect { metric, a_mean: expected, b_mean: found, threshold: 0.0, n_repeats: 1 }
    }

    pub fn delta(&self) -> f64 {
        self.b_mean - self.a_mean
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.threshold == 0.0 {
            write!(f, "{}={}", self.metric, self.b_mean)
        } else {
            write!(
                f,
                "{}: {:+.1} (threshold {:.1}, n={})",
                self.metric,
                self.delta(),
                self.threshold,
                self.n_repeats
            )
        }
    }
}

/// **Why** the effect could not be measured. Without this, `WrittenNoEffect` lies.
#[derive(Debug, Clone, PartialEq)]
pub enum MeasurementBlocker {
    /// The sensor does not exist in hardware — e.g. dGPU temperature (absent from hwmon, NVML wakes the card).
    NoInstrument(&'static str),
    /// Insufficient permission — `energy_uj` is 0400, `/dev/cpu/*/msr` is 0600.
    NoPermission(&'static str),
    /// A precondition is unmet — 60 W adapter, dGPU asleep, no measurement tool.
    PreconditionUnmet(String),
    /// The noise floor for this lever has never been measured.
    ThresholdUndetermined(&'static str),
}

impl fmt::Display for MeasurementBlocker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MeasurementBlocker::NoInstrument(s) => write!(f, "no instrument: {s}"),
            MeasurementBlocker::NoPermission(s) => write!(f, "no permission: {s}"),
            MeasurementBlocker::PreconditionUnmet(s) => write!(f, "precondition unmet: {s}"),
            MeasurementBlocker::ThresholdUndetermined(s) => write!(f, "threshold undetermined: {s}"),
        }
    }
}
