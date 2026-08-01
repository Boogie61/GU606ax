//! GPU mode — **a supergfxd client**, not our own implementation.
//!
//! Strategy §12 explicitly rejects our own GPU mode code: supergfxd's `StagedAction`
//! chain works, and rewriting the riskiest code in the ecosystem for an MPL-2.0
//! feature that changes twice a year is a bad trade. All we do here is **wrap** it —
//! ownership stays with supergfxd.
//!
//! `[MEASUREMENT 2026-08-01]` on this machine:
//! ```text
//! Mode      = 0        → Hybrid
//! Supported = [1,0,5]  → Integrated, Hybrid, AsusMuxDgpu
//! Vendor    = "Nvidia" · Version 5.2.7
//! ```

use zbus::blocking::{Connection, Proxy};

pub const NAME: &str = "org.supergfxctl.Daemon";
pub const PATH: &str = "/org/supergfxctl/Gfx";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuMode {
    Hybrid,
    Integrated,
    MuxDgpu,
    Other(u32),
}

impl GpuMode {
    pub fn from_code(n: u32) -> GpuMode {
        match n {
            0 => GpuMode::Hybrid,
            1 => GpuMode::Integrated,
            5 => GpuMode::MuxDgpu,
            n => GpuMode::Other(n),
        }
    }

    pub fn code(&self) -> u32 {
        match self {
            GpuMode::Hybrid => 0,
            GpuMode::Integrated => 1,
            GpuMode::MuxDgpu => 5,
            GpuMode::Other(n) => *n,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            GpuMode::Hybrid => "hybrid",
            GpuMode::Integrated => "integrated",
            GpuMode::MuxDgpu => "mux",
            GpuMode::Other(_) => "?",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            GpuMode::Hybrid => "Hybrid",
            GpuMode::Integrated => "Integrated (iGPU only)",
            GpuMode::MuxDgpu => "MUX — dGPU direct",
            GpuMode::Other(_) => "unknown",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            GpuMode::Hybrid => "The dGPU wakes when needed and suspends when idle. The default.",
            GpuMode::Integrated => "The dGPU is fully off — the longest battery life. Requires logging out.",
            GpuMode::MuxDgpu => "The display connects directly to the dGPU. Requires a reboot.",
            GpuMode::Other(_) => "",
        }
    }

    pub fn parse(s: &str) -> Option<GpuMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "hybrid" => Some(GpuMode::Hybrid),
            "integrated" | "igpu" => Some(GpuMode::Integrated),
            "mux" | "asusmuxdgpu" | "ultimate" => Some(GpuMode::MuxDgpu),
            _ => None,
        }
    }

    /// **MUX is risky.** Strategy §12: "of the two independent obstacles the second
    /// was never solved (EDID removed, the mode list came back, the screen still
    /// dark). The benefit is fictional, the risk is real." Hence it asks for a
    /// separate confirmation.
    pub fn is_risky(&self) -> bool {
        matches!(self, GpuMode::MuxDgpu)
    }
}

/// The action expected from the user after a mode change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    LogOut,
    Reboot,
    NoAction,
    Other(u32),
}

impl Action {
    pub fn from_code(n: u32) -> Action {
        match n {
            0 => Action::LogOut,
            1 => Action::Reboot,
            4 => Action::NoAction,
            n => Action::Other(n),
        }
    }
    pub fn label(&self) -> &'static str {
        match self {
            Action::LogOut => "you need to log out and back in",
            Action::Reboot => "you need to reboot",
            Action::NoAction => "",
            Action::Other(_) => "an unknown action is expected",
        }
    }
}

pub struct Gpu {
    proxy: Proxy<'static>,
}

impl Gpu {
    pub fn connect() -> zbus::Result<Self> {
        let conn = Connection::system()?;
        Ok(Gpu { proxy: Proxy::new(&conn, NAME, PATH, NAME)? })
    }

    /// Is supergfxd running — a name probe.
    pub fn available() -> bool {
        Self::connect().and_then(|g| g.mode_num()).is_ok()
    }

    fn call<T>(&self, m: &str) -> zbus::Result<T>
    where
        T: for<'d> zbus::zvariant::Type + serde::de::DeserializeOwned,
    {
        self.proxy.call(m, &())
    }

    pub fn mode_num(&self) -> zbus::Result<u32> {
        self.call("Mode")
    }

    pub fn mode(&self) -> zbus::Result<GpuMode> {
        Ok(GpuMode::from_code(self.mode_num()?))
    }

    pub fn supported(&self) -> zbus::Result<Vec<GpuMode>> {
        let v: Vec<u32> = self.call("Supported")?;
        Ok(v.into_iter().map(GpuMode::from_code).collect())
    }

    pub fn pending_mode(&self) -> zbus::Result<Option<GpuMode>> {
        let n: u32 = self.call("PendingMode")?;
        Ok((n != 6).then(|| GpuMode::from_code(n)))
    }

    pub fn pending_action(&self) -> zbus::Result<Action> {
        Ok(Action::from_code(self.call("PendingUserAction")?))
    }

    pub fn vendor(&self) -> zbus::Result<String> {
        self.call("Vendor")
    }

    pub fn version(&self) -> zbus::Result<String> {
        self.call("Version")
    }

    /// Change the mode. Returns: the action expected from the user.
    ///
    /// supergfxd does the authorization itself (polkit); root is not required.
    pub fn set_mode(&self, m: GpuMode) -> zbus::Result<Action> {
        let n: u32 = self.proxy.call("SetMode", &(m.code()))?;
        Ok(Action::from_code(n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_enum_mapping() {
        // Cross-verified with the supergfxctl CLI: Mode=0 → "Hybrid",
        // Supported=[1,0,5] → [Integrated, Hybrid, AsusMuxDgpu].
        assert_eq!(GpuMode::from_code(0), GpuMode::Hybrid);
        assert_eq!(GpuMode::from_code(1), GpuMode::Integrated);
        assert_eq!(GpuMode::from_code(5), GpuMode::MuxDgpu);
    }

    #[test]
    fn code_round_trips() {
        for m in [GpuMode::Hybrid, GpuMode::Integrated, GpuMode::MuxDgpu] {
            assert_eq!(GpuMode::from_code(m.code()), m);
        }
    }

    #[test]
    fn only_mux_is_risky() {
        assert!(GpuMode::MuxDgpu.is_risky());
        assert!(!GpuMode::Hybrid.is_risky());
        assert!(!GpuMode::Integrated.is_risky());
    }
}
