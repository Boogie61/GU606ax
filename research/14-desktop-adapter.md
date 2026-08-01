# 14 — Desktop adapter layer (GNOME 50 + KDE Plasma 6)

**Date:** 2026-08-01
**Input:** `research/10-kde-power-powerdevil.md`, `11-cross-desktop-shortcuts.md`,
`12-cross-desktop-display.md`, `13-cross-desktop-tray-notifications.md` (~9,700 lines) +
`00-STRATEGY.md` r2 + measurements taken on this machine on 2026-08-01 for this document.
**Goal:** turn r2's K4 decision (*"the target desktops are GNOME **and** KDE Plasma"*)
into an implementable design, and list exactly which r2 items will change.

> **Tags:** `[MEASUREMENT]` = run on this machine today ·
> `[SOURCE]` = upstream source code was read · `[INFERENCE]` = not verified.
> **KDE IS NOT INSTALLED on this machine.** No KDE behaviour in this document
> is "measured" — all of it is `[SOURCE]` or `[INFERENCE]`.

---

## 0. Thirty-second summary

1. **The "desktop adapter" is not one layer but four separate dimensions**, and
   the four differ wildly in cost. For the power profile no adapter is needed
   **at all** (both desktops read the same ppd surface); for the tray a **single
   implementation** suffices (`ksni`); for the display **two backends** are
   mandatory; for feedback **two backends** as well, but the second is optional.
2. **NO KDE-specific code will be written for shortcuts.** The XDG
   GlobalShortcuts portal works on both desktops; the portal client **can be
   tested on GNOME today**. A floor is declared: **Plasma 6.5+**. That single
   decision erases ~80% of the planned blind code (11 §G decision matrix, the
   `KdeNativeBackend` row).
3. **The portal client lives in `gu agent` (systemd --user), not in the GUI.**
   A portal shortcut only works while the registering process is alive (11 §G);
   the agent already has to stay up for Phase 2's Hz automation. That is why
   r2 §Phase 5's sentence *"portal client in the GUI"* is being corrected.
4. **Two abstraction proposals were drawn wrong and are corrected here:**
   `Persistence` (12 §4.2) stopped being a call parameter and became a
   **capability query**; `Feedback::show` (13 §5.1) **gained a return value**
   (`ShowResult`), because on KDE the OSD can be swallowed silently and
   "no error returned" ≠ "the user saw it".
5. **Blind-code budget ~75 lines** (running the kscreen-doctor command ~40, the
   `osdService` call ~20, the portal `configure()` v2 path ~15). All of it is
   flagged `verified: false`, and `gu doctor` **states this plainly** to the
   user.
6. **Do NOT install Plasma yet.** Until Phase 2 is finished on GNOME there is
   nothing to install it for. When it is installed: **not** `plasma-meta` but a
   minimal 7-package set (137 packages / 196.6 MiB `[MEASUREMENT]`), and **under
   a separate `kdetest` user** — because `/home` is a separate btrfs subvolume
   and snapper **only has a `root` configuration** `[MEASUREMENT]`, so polluting
   `~/.config` cannot be undone.
7. **The fourth dimension all four documents missed: icon names.** None of the
   three icon names proposed in 13 §2.1 **resolve in any theme** `[MEASUREMENT]`.
   The adapter's fourth table is in §2.7 of this document.

---

## 1. Decision summary — one table

| subsystem | GNOME path | KDE Plasma 6 path | shared abstraction | adapter needed? |
|---|---|---|---|---|
| **Power profile** (read/write/hold) | system bus `org.freedesktop.UPower.PowerProfiles` | **same** (Plasma 6.3+; ≤6.2 `net.hadess.PowerProfiles`) | **NONE** — a single code path | ❌ **no** |
| **Power profile — OSD** | none (`ShowOSD` closed off by an allow-list `[MEASUREMENT]`) | `org.kde.osdService.powerProfileChanged(s)` — unguarded `[SOURCE]` | `Feedback` trait (§2.3) | ✅ yes, small |
| **Shortcut** | `gsettings org.gnome.settings-daemon.plugins.media-keys custom-keybindings` (primary) | **XDG portal** (`org.freedesktop.portal.GlobalShortcuts`) | `ShortcutBackend` trait (§2.4) | ✅ yes, but **no KDE-specific code** |
| **Display Hz** | `org.gnome.Mutter.DisplayConfig` (zbus) | `kscreen-doctor -j` + numeric mode id (subprocess) | `Display` trait (§2.2) | ✅ yes, **two real backends** |
| **Notification** | `org.freedesktop.Notifications` (gnome-shell 50.3) | **same** (Plasma) — behavioural differences are closed with hints | one code path + a shared hint set | ⚠️ half — one code path, two behaviour notes |
| **Tray (SNI)** | needs an extension (`appindicatorsupport`) | `kded6` module, always on `[SOURCE]` | `ksni` 0.3.6 — **a single `impl Tray`** | ❌ no (capability probe only) |
| **Icon names** | Adwaita `power-profile-*-symbolic` `[MEASUREMENT]` | Breeze `battery-profile-powersave` / `speedometer` `[SOURCE]` | `IconSet` mapping table (§2.7) | ✅ yes — **absent from all four documents** |
| **Color scheme (theme)** | `org.freedesktop.portal.Settings` `Read("org.freedesktop.appearance","color-scheme")` `[MEASUREMENT: v v u 1]` | **same** | one code path | ❌ no |
| **Session agent startup** | `~/.config/autostart/*.desktop` → gnome-session (`app-gnome-<id>-<pid>.scope` `[MEASUREMENT]`) | `~/.config/autostart/*.desktop` → `xdg-desktop-autostart.target` | a single `.desktop` file | ❌ no (except the §7.2 pitfall) |

**How to read the table — three rows are decisive:**

- **The power-profile row** cancels r2's most expensive fear: both desktops read
  the same system-bus surface, so **code written on GNOME today runs unchanged
  on KDE**. What is risky is not the code but the **order / length / `Driver`
  field** of ppd's `Profiles` array — and that can be measured today with
  `busctl` (10 §5.4-4, `gu doctor`).
- **The shortcut row** was reduced to a *support decision*: if the portal exists
  on both sides, no KDE-specific code is needed. The floor is declared as
  **Plasma 6.5+**.
- **The display row** is the only genuine "two backends" area — and even there
  the KDE side's **JSON parser is 100% testable without KDE installed**
  (fixed fixture).

---

## 2. Interface definitions

### 2.1 Layer map — which code lives where, and why

```
┌─ system bus (root) ───────────────────────────────────────────────┐
│  gud                                                              │
│    · sysfs writes (fan curve, ttp, EPP)                           │
│    · LISTENS to ppd (PropertiesChanged), writes quiet itself      │
│    · ksni tray icon (optional, OFF by default)                    │
│    ⛔ NEVER TOUCHES THE DISPLAY  ⛔ NO SHORTCUTS  ⛔ NO PORTAL      │
│    ⚠️ no session-bus access → no org.kde.osdService either         │
└───────────────────────────────────────────────────────────────────┘
┌─ session bus (user) ──────────────────────────────────────────────┐
│  gu agent  (same `gu` binary, `gu agent` subcommand,              │
│             ~/.config/autostart/dev.gu606ax.Gu-agent.desktop)     │
│    · Display trait  (mutter D-Bus / kscreen-doctor)               │
│    · ShortcutBackend (portal or gsettings)  ← PROCESS MUST LIVE   │
│    · Feedback trait (FdoNotify / KdeOsd)                          │
│    · UPower + ucsi-source-psy watcher                             │
│    · publishes org.gu606ax.Session @ /org/gu606ax/Session         │
│  gu CLI    (one-shot: `gu profile`, `gu display 60`, `gu doctor`) │
│  GUI       (Python/GTK4) → org.gu606ax.Session + org.gu606ax.Gud  │
└───────────────────────────────────────────────────────────────────┘
```

**Three rules, all three justified:**

1. **A root daemon cannot reach session-bus APIs** — this is not a preference
   but a structural limit. `gud` runs as root; there is no
   `DBUS_SESSION_BUS_ADDRESS`, no `WAYLAND_DISPLAY`, no `XDG_RUNTIME_DIR`.
   Connecting to the `/run/user/1000/bus` socket as root is technically
   possible, but the question of **which user's which session** has no answer,
   and `kscreen-doctor` is undefined for root
   (12 §4.3). → **Display, shortcuts, OSD, portal: all on the session side.**
2. **The portal client lives in the agent, not the GUI.** A portal shortcut only
   works while the registering process is alive (11 §G, `keeps_alive()`). The
   GUI may be closed; the agent is not. This means the sentence *"portal client
   in the GUI"* in r2 §Phase 5 must be corrected.
3. **Traits live in `gu-core`, backends in `gu-core`'s submodules.**
   The Python GUI never calls a desktop API itself — it calls
   `org.gu606ax.Session`. That way we avoid the trap of "writing the GNOME side
   with PyGObject and the KDE side with subprocess" (two abstractions in two
   languages) (12 §4.3).

**File layout:**

```
crates/gu-core/src/
  desktop/mod.rs           DesktopCapabilities probe (§3), IconSet (§2.7)
  display/mod.rs           trait Display + types + backend selection
  display/mutter.rs        zbus → org.gnome.Mutter.DisplayConfig
  display/kscreen.rs       JSON parser (TESTABLE) + command (BLIND)
  feedback/mod.rs          trait Feedback, ShowResult
  feedback/fdo.rs          org.freedesktop.Notifications  (both desktops)
  feedback/kde_osd.rs      org.kde.osdService             (BLIND, off by default)
  shortcut/mod.rs          trait ShortcutBackend, Assignment, BackendCaps
  shortcut/portal.rs       XDG GlobalShortcuts  (both desktops, tested on GNOME)
  shortcut/gnome.rs        gsettings custom-keybindings
crates/gu-cli/src/
  agent.rs                 `gu agent` — org.gu606ax.Session server
gud/src/tray.rs            ksni (optional, off by default)
packaging/dev.gu606ax.Gu.desktop        application entry (portal app_id + notifications)
packaging/dev.gu606ax.Gu-agent.desktop  autostart entry (agent)
packaging/icons/hicolor/...             our own icons (§2.7)
```

### 2.2 `Display` — the **corrected** form of 12 §4.2

12 §4.2 made `Persistence` a call parameter and hid the two backends' **disjoint**
support sets behind the same signature: on GNOME `Persistent` →
`Unsupported`, on KDE `Temporary` → the backend **fakes it** by saving the old
mode and writing it back. The fake writes `kwinoutputconfig.json` twice and
races KWin's own restore on hotplug/suspend. **A capability difference must not
be hidden; it must be askable:**

```rust
// gu-core/src/display/mod.rs

/// The refresh rate is millihertz (mHz) everywhere. It is KDE's native unit and
/// carries GNOME's f64 losslessly. 240.000 Hz -> 240_000 mHz.
pub type MilliHz = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vrr { Off, On, Auto }                   // KDE: never/always/automatic

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode { Default, Bt2100, SdrNative }     // GNOME color-mode 0/1/2
                                                      // KDE: (hdr, wcg) pair

#[derive(Clone, Debug)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: MilliHz,
    pub vrr_capable: bool,       // GNOME: is there a "+vrr" twin
    pub preferred: bool,
    pub current: bool,
}

#[derive(Clone, Debug)]
pub struct DisplayState {
    pub connector: String,           // "eDP-1"
    pub internal: bool,
    pub current: Mode,
    pub modes: Vec<Mode>,
    pub color_mode: ColorMode,
    pub vrr: Vrr,
    pub min_hz: Option<MilliHz>,     // GNOME "min-refresh-rate" = 48 [MEASUREMENT]
}

/// 🔴 CHANGED — the enum is no longer a call parameter, it is a CAPABILITY QUERY.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersistenceSupport {
    /// GNOME: method=1 does not write to disk; method=2 opens a 20 s modal dialog
    /// -> NO silent persistence.
    TemporaryOnly,
    /// KDE: Workspace::applyOutputConfiguration calls storeConfig()
    /// UNCONDITIONALLY after every successful apply -> NO temporary mode.
    PersistentOnly,
    Both,
    Neither,
}

/// Undo token — faking is left to the CALLER, not to the BACKEND.
#[derive(Clone, Debug)]
pub struct UndoToken {
    pub connector: String,
    pub previous_hz: MilliHz,
    pub previous_vrr: Vrr,
    pub previous_color_mode: ColorMode,
}

/// The display counterpart of r2 §8.1's five-state Outcome.
#[derive(Debug)]
pub enum DisplayOutcome {
    Applied { token: UndoToken },
    WrittenNoEffect,             // command accepted, read-back UNCHANGED
    WrittenEffectUnmeasurable,   // read-back failed (kscreen-doctor -j error)
    Unsupported,
    Error(String),
}

pub trait Display: Send + Sync {
    fn status(&self) -> Result<Vec<DisplayState>, Error>;

    /// Picks the mode NEAREST to the target. It does NOT look for an exact match —
    /// on this panel 59.972 / 59.987 / 60.000 are three separate modes [MEASUREMENT].
    /// The GNOME backend sends color-mode + rgb-range back ON EVERY CALL.
    fn apply_hz(&self, connector: &str, target: MilliHz, vrr: Option<Vrr>)
        -> DisplayOutcome;

    /// Tests validity without applying. GNOME: method=0. KDE: the mode list.
    fn validate(&self, connector: &str, target: MilliHz) -> bool;

    /// The application's own undo path — the fake is NOT IN THE BACKEND.
    fn undo(&self, token: &UndoToken) -> DisplayOutcome;

    /// GNOME: MonitorsChanged (D-Bus). KDE: polling [INFERENCE].
    fn watch_changes(&self, callback: Box<dyn Fn() + Send>);

    fn persistence_support(&self) -> PersistenceSupport;
    fn backend_name(&self) -> &'static str;  // "gnome-mutter" | "kde-kscreen-doctor"

    /// 🔴 NEW — has this backend actually been RUN on a real desktop.
    /// `gu doctor` and `gu display status` STATE this to the user.
    fn verified(&self) -> bool;
}
```

**Why the `Persistence` parameter was removed:** the two backends' support sets
are disjoint. Had the parameter stayed, the caller would always have to carry
the possibility of `Unsupported`, and on the KDE side a silent fake (two disk
writes + a race with KWin) would kick in. Now:

- On GNOME `apply_hz` is **always temporary** (`method=1`). Persistence lives in
  the application's own config file + re-applying at startup.
- On KDE `apply_hz` is **always persistent** (the protocol has no temporary
  flag). Whoever wants to undo calls `undo(token)` — explicitly, aware of the
  two disk writes.
- `persistence_support()` is what lets the GUI show or hide the "revert when
  plugged into AC" checkbox.

**Backend selection** (kept from 12 §4.2, with `verified` added):

```rust
pub fn display_backend() -> Result<Box<dyn Display>, Error> {
    if dbus_name_present(SESSION, "org.gnome.Mutter.DisplayConfig") {
        return Ok(Box::new(MutterDisplay::new()?));      // verified() = true
    }
    if dbus_name_present(SESSION, "org.kde.KWin") {
        let path = which("kscreenctl").or_else(|| which("kscreen-doctor"))
            .ok_or(Error::NoTool("kscreen-doctor is not installed (package: libkscreen)"))?;
        return Ok(Box::new(KScreenDisplay::new(path)?)); // verified() = false
    }
    Err(Error::UnsupportedDesktop)
}
```

**Session D-Bus interface** (from 12 §6.3, **split off** from
`org.gu606ax.Gud`):

```
org.gu606ax.Display    (SESSION bus, name org.gu606ax.Session, path /org/gu606ax/Session)
  property  Connector     s
  property  CurrentHz     u      (mHz)
  property  ModesHz       au     (mHz, descending)
  property  ColorMode     s      "default"|"bt2100"|"sdr-native"
  property  Vrr           s      "off"|"on"|"auto"
  property  Backend       s      "gnome-mutter"|"kde-kscreen-doctor"
  property  BackendVerified   b  ← NEW
  method    ApplyHz(u target_mhz)     → (s result, s detail)
  method    UndoHz()                  → (s result, s detail)
  method    ValidateHz(u target_mhz)  → b
  signal    DisplayChanged(a{sv})
```

### 2.3 `Feedback` — the **corrected** form of 13 §5.1

13 §5.1's signature is `fn show(&self, kind: FeedbackKind)` — no return value.
Yet the same document says two things in its own pitfall list: (a) on KDE, if
`~/.config/plasmashellrc` has `[OSD] Enabled=false`, `showText` **returns
successfully but nothing appears on screen** (at the top of `init()`:
`if (!readEntry("Enabled", true)) return false;`), (b) KDE **rejects** a
byte-identical notification within 1 second with
`org.freedesktop.Notifications.Error.ExcessNotificationGeneration`, and
`replaces_id` does not get around it. In other words, **visibility can never be
verified**, and that belongs in the signature, not in a comment:

```rust
// gu-core/src/feedback/mod.rs

pub enum FeedbackKind {
    /// ppd_name can ONLY be "power-saver" | "balanced" | "performance".
    /// KDE's powerProfileChanged() draws an EMPTY OSD for an unknown string [SOURCE].
    ProfileChanged { ppd_name: &'static str, label: String, detail: Option<String> },
    Info  { icon: Icon, text: String },
    Error { icon: Icon, summary: String, body: String },
}

/// 🔴 NEW — "no error returned" NEVER means "the user saw it".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShowResult {
    /// FDO notification: the server returned a valid id.
    Sent { id: u32 },
    /// The DEFAULT answer of the KDE OSD path. The call returned OK, but
    /// [OSD] Enabled=false may be set, or the System Tray may have been removed.
    VisibilityUnknown,
    /// KDE ExcessNotificationGeneration or some other server rejection.
    /// ⚠️ Rapid ROG-key presses land here — they WILL BE SWALLOWED.
    Rejected(String),
    /// Neither org.kde.plasmashell nor org.freedesktop.Notifications is present.
    NoBackend,
}

pub trait Feedback: Send + Sync {
    fn show(&self, kind: FeedbackKind) -> ShowResult;
    fn backend_name(&self) -> &'static str;   // "fdo-notify" | "kde-osd" | "null"
    fn verified(&self) -> bool;               // kde-osd: false
}
```

The `VisibilityUnknown` variant has exactly one job: to stop `gu doctor` from
lying that *"the OSD works"*. `gu doctor` output: *"Feedback backend: kde-osd —
call accepted, visibility cannot be verified (check plasmashellrc [OSD]
Enabled)"*.

**Mapping table** (13 §5.3, kept verbatim):

| `FeedbackKind` | KDE backend | GNOME / FDO backend |
|---|---|---|
| `ProfileChanged` (known ppd name) | `osdService.powerProfileChanged(ppd_name)` — icon+translation from KDE | `Notify(transient, urgency=1, replaces_id, timeout=2000)` |
| `ProfileChanged` (custom label) | `osdService.showText(icon, "Quiet · 60 W")` | the same `Notify` |
| `Info` | `osdService.showText(icon, text)` | `Notify(transient)` |
| `Error` | **`Notify`** (**not** the OSD) + `urgency=2` + an action button | `Notify` + `urgency=2` |

⚠️ **`urgency=2` only for genuine errors.** On KDE, `setUrgency()` sets
`timeout=0` for Critical → the notification **never disappears**. Never use it
for a profile change.

**Shared hint set** — on every call, without detecting the desktop (an unknown
hint is silently ignored on both sides):

```
desktop-entry               = "dev.gu606ax.Gu"     ← the §7.1 contradiction, fixed
transient                   = true                 (false for errors)
urgency                     = 1                    (2 for errors)
x-kde-user-action-feedback  = <b> true             ← a real 'b' variant, NOT a string
x-kde-display-appname       = "GU606AX"
expire_timeout              = 2000                 (KDE honours it, GNOME ignores it)
```

`x-kde-user-action-feedback` bypasses KDE's Do Not Disturb filter (`return true`
**before** the urgency filter inside `filterAcceptsRow()`) — in a fullscreen
game KDE enters DND by default (`WhenFullscreen` defaults to `true`), so this is
the only way to see feedback when the ROG key is pressed. As required by 13 §8's
open question, a **genuine `b`-typed variant is sent via `zbus`**, not
`Hint::Custom` (a string).

### 2.4 `ShortcutBackend` — kept from 11 §F.2, **with two implementations**

11 §F.2's interface was drawn correctly and is **kept** — especially the
three-state `Assignment`, because KDE **persistently records a rejected shortcut
with an empty trigger** (`if (result == Rejected) newShortcut.keySequence = {};`)
and the binary (present/absent) model breaks right there.

```rust
// gu-core/src/shortcut/mod.rs   (from 11 §F.2, unchanged)

pub struct ShortcutRequest {
    pub id: &'static str,                     // "profile_cycle" | "aura_cycle"
    pub description: String,
    /// ONLY XF86Launch1..4. Rationale: the rule below §2.4.
    pub preferred: &'static [&'static str],
}

pub enum Assignment {
    Missing,                                   // the backend does not know this id
    Unassigned,                                // it knows it, but the trigger is EMPTY
    Assigned { trigger_description: String },  // localized text, DO NOT PARSE
}

pub enum Edge { Pressed, Released }

pub struct ShortcutEvent {
    pub id: String,
    pub edge: Edge,
    /// NOT ABSOLUTE — only for DIFFERENCES (long-press measurement).
    pub timestamp_ms: u64,
    pub activation_token: Option<String>,      // filled only on the portal path
}

#[async_trait]
pub trait ShortcutBackend: Send + Sync {
    fn name(&self) -> &'static str;
    async fn is_available() -> bool where Self: Sized;
    fn caps(&self) -> BackendCaps;
    /// Portal: may be called ONCE per session (spec rule).
    async fn bind(&mut self, reqs: &[ShortcutRequest])
        -> Result<Vec<(String, Assignment)>>;
    async fn list(&self) -> Result<Vec<(String, Assignment)>>;
    async fn configure(&self) -> Result<()>;
    /// Must be subscribed to BEFORE bind() (the asusctl rule).
    fn events(&self) -> BoxStream<'static, ShortcutEvent>;
    fn verified(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BackendCaps {
    pub release_events: bool,        // can a long press be measured
    pub can_configure: bool,
    pub needs_consent: bool,
    pub works_on_lockscreen: bool,
    pub works_without_session: bool,
    pub multi_trigger: bool,
}
```

**🔴 Two implementations to be written — NO `KdeNativeBackend`:**

| implementation | GNOME | KDE | testability |
|---|---|---|---|
| `GnomeNativeBackend` (gsettings) | ✅ **primary** | ❌ | ✅ today |
| `XdgPortalBackend` (portal) | ✅ fallback + dev environment | ✅ **primary** | ✅ **today, on GNOME** (`version = 1` `[MEASUREMENT]`) |
| ~~`KdeNativeBackend`~~ | — | ~~Plasma 6.0–6.4~~ | ❌ **WILL NOT BE WRITTEN** |
| `EvdevBackend` | — | — | Phase 8, does not exist without one of the three triggers |

**Why `KdeNativeBackend` is not being written — four stacked unverified
assumptions:**

1. `(ai)` marshalling in the `setShortcutKeys(as, a(ai), u)` call: is a single
   combination `[16777379]`, or `[16777379,0,0,0]` for QKeySequence's 4 slots?
   11 §H.3 explicitly marked this as `[INFERENCE — the signatures are certain
   from the XML, it was not run]` (open question J.5).
2. The object-path form returned by `getComponent()` (`/component/dev_gu606ax_Gu`)
   — the generation rule (dot→underscore) was never shown from source.
3. That the actionId for `doRegister(as)` has 4 elements, and the field order.
4. `~/.local/share/kglobalaccel/*.desktop` is not hot-loaded (J.4); the
   `kbuildsycoca6` escape hatch was never tried.

All four produce **silent failure**: the call returns OK, the key is pressed,
nothing happens. **The alternative is free:** Arch/CachyOS ships Plasma **6.7.3**
today `[MEASUREMENT: pacman -Si plasma-desktop → 6.7.3-1]`; the portal works
fully on 6.5+ (version=2, `ConfigureShortcuts`). **Floor: Plasma 6.5+.**

**Invariant (to be added to r2 §8.2 as rule 11):**

> Send **only `XF86Launch1..4`** as the portal `preferred_trigger`.
> Keysyms from the `_EVDEVK` family (`XF86Fn_F5`, `XF86ALSToggle`, …) turn into
> a **silently empty shortcut** on KDE because `QXkbCommon::keysymToQtKey`
> returns 0; a raw keycode (`0x9c`) cannot be parsed by KDE at all; the `CAPS`
> modifier produces a broken accelerator on GNOME. Modifier + unknown key =
> **silent corruption** (`Ctrl+0` → portable text `"Ctrl+"`, looks valid, means
> nothing).

**Qt mapping — open question J.2 IS CLOSED BY SOURCE CODE.** `qtbase/src/gui/
platform/unix/qxkbcommon.cpp` KeyTbl: `Xkb2Qt<XKB_KEY_XF86Launch0,
Qt::Key_Launch0>, Xkb2Qt<XKB_KEY_XF86Launch1, Qt::Key_Launch1>, …` — the +2 shift
from Qt4 **does not exist in Qt6; the mapping is 1:1**. Local verification
`[MEASUREMENT, PyQt6 6.11]`: `Key_Launch1..4 = 16777379..82`, portable text
`"Launch (1)".."Launch (4)"`. No need to install KDE.

**A shortcut that will NOT be installed on KDE:** PowerDevil already offers a
ppd profile cycle via `Meta+B` and `Qt::Key_Battery` (KGlobalAccel component
`powerdevil`, action `powerProfile`). On KDE, gud/agent **does not install a
profile-cycle shortcut** — only `XF86Launch1/3` (ROG) and `XF86Launch4`
(Fn+F4, Aura).

### 2.5 Power profile — **NO abstraction**, and that is deliberate

Both desktops read the same system-bus `org.freedesktop.UPower.PowerProfiles`
surface. A `trait PowerBackend` **will not be written**. Instead there are
**contract rules** (10 §5.4, `gud`'s bridge mode):

1. **NEVER write ppd's `ActiveProfile`** (gud). If you do, it falls out of sync
   with GNOME's `last-selected-power-profile` GSetting and KDE's
   `configuredProfile`, and ppd **drops all holds**.
2. **Listen to `PropertiesChanged`**; treat an `ActiveProfile` change as the
   event source; write `quiet` to the `asus-wmi` class node yourself.
3. **Automation uses `HoldProfile`**, not `ActiveProfile`.
   `ApplicationId = "dev.gu606ax.Gu"` (a matching `.desktop` is mandatory — KDE
   resolves the icon+name via `KService::serviceByStorageId(id + ".desktop")`;
   GNOME's g-c-c shows it, Quick Settings does not).
   `Reason` is **shown directly to the user** → write it in plain language.
   Only `power-saver` and `performance` can be held.
4. The `gu` CLI (a user command) **may write** `ActiveProfile` — that is user
   intent, and dropping the holds is the correct behaviour there.

**`gu doctor` — seven checks** (10 §5.4-4; six of them are desktop-independent
and **can be run on GNOME today**):

| # | check | what happens on failure |
|---|---|---|
| 1 | Is the `Profiles` order `power-saver, balanced, performance` | on KDE the mouse-wheel + `Meta+B` direction breaks, while the slider keeps looking correct |
| 2 | Is the `Profiles` length 3 | KDE draws the slider as a FIXED `from:0,to:2` → dragging to a nonexistent position → "Failed to activate X mode" |
| 3 | Is the first element's `Driver` `"placeholder"` | PowerDevil **empties the profile list entirely** (it does not look at the other elements) |
| 4 | Is `net.hadess.PowerProfiles` owned **as well** | Plasma ≤6.2 only looks for that name → the power mode disappears |
| 5 | If `/etc/tuned/ppd.conf` exists, is the order correct | the root cause of NixOS#482325 (the INI generator sorts alphabetically) |
| 6 | How many owners does `charge_control_end_threshold` have | on this machine already **two** (asusd + UPower 1.91.3); **three** once KDE is installed |
| 7 | If KDE is present, are the `powermanagementprofilesrc` `PowerProfile` keys empty | if they are filled, every AC/battery transition calls `setProfile()` → gud's hold is dropped |

⚠️ The group names in check 7 are `[INFERENCE]` (from the `$(ProfileId)` +
`Performance` hierarchy in the kcfg). **A check that looks for the wrong group
name always reports "clean" and misses the real conflict** — until it is
verified in a Plasma session, `gu doctor` must print that line with a
`[NOT VERIFIED]` tag.

**Charge threshold:** gud **must not write it itself**. On this machine asusd
(`xyz.ljones.ChargeControlEndThreshold`) + UPower 1.91.3 already write it; once
KDE is installed PowerDevil becomes the third writer **and does not rewrite it
at boot** (bug 450551 is open). If a write is needed, go through asusd's D-Bus.

### 2.6 Tray — a single `impl Tray`, no adapter

`ksni` 0.3.6 (zbus 5, **no GTK**, rust-version 1.80) covers both desktops with a
single `impl Tray` inside `gud`. No adapter is needed; the only thing required
is a **capability probe**: is `org.kde.StatusNotifierWatcher` owned on the
session bus. `[MEASUREMENT 2026-08-01]` on this machine it **is owned**
(`b true`) — because the `appindicatorsupport` extension is enabled. So **the
SNI code is testable on GNOME today; it is not blind.**

⚠️ **One claim in document 13 was falsified today** `[MEASUREMENT]`: the
`gnome-shell-extension-appindicator` package is **NOT INSTALLED** on this
machine (`pacman -Q` errors out); the extension lives under
`~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/`,
installed by hand from extensions.gnome.org. So the current setup is exactly the
third-party path the document wanted to exclude in order to call it "not
fragile"; it may break in the GNOME 51 transition.
→ One line in the README: `sudo pacman -S gnome-shell-extension-appindicator`
(in the official `extra` repository, `1:64-1`).

**Rules (from 13 §6.2):** **OFF** by default; never the primary interface;
`ItemIsMenu = false`; an "Open window" entry in the menu **under all
circumstances** (the GNOME extension never reads `ItemIsMenu` and a left click
opens the menu; on KDE a left click calls `Activate()`);
`assume_sni_available = false` (so we do not wait forever on GNOME when the
extension is absent); give up silently via `watcher_offline(reason) -> true`.

### 2.7 🔴 Icon names — **the fourth dimension all four documents missed**

13 §2.1/§3.9 proposes `battery-profile-powersave-symbolic`,
`speedometer-symbolic`, `battery-profile-performance-symbolic`.
`[MEASUREMENT 2026-08-01]` **none of the three exist in Adwaita.** The real
names in Adwaita:

```
/usr/share/icons/Adwaita/symbolic/status/power-profile-balanced-symbolic.svg
/usr/share/icons/Adwaita/symbolic/status/power-profile-performance-symbolic.svg
/usr/share/icons/Adwaita/symbolic/status/power-profile-power-saver-symbolic.svg
```

The names in Breeze, on the other hand, come **without** `-symbolic`
(`battery-profile-powersave`, `speedometer`) `[SOURCE, unverified — Breeze is not
installed]`. The proposed names do not resolve in any theme → the SNI icon, the
notification icon and `osdService.showText(icon, …)` **come out empty in all
three places.**

**Solution — two layers:**

```rust
// gu-core/src/desktop/icon.rs

/// A logical icon. The string is NEVER used directly.
#[derive(Clone, Copy, Debug)]
pub enum Icon { Quiet, Balanced, Performance, Fan, Warning, App }

impl Icon {
    /// Priority order: our own icon → the desktop's icon → a generic fallback.
    /// The caller uses the first name that RESOLVES (GTK: IconTheme::has_icon,
    /// ksni: the Icon::Name list, D-Bus: the first name).
    pub fn candidates(&self, d: Desktop) -> &'static [&'static str] {
        match (self, d) {
            (Icon::Quiet, Desktop::Gnome) => &[
                "dev.gu606ax.Gu-quiet-symbolic",
                "power-profile-power-saver-symbolic",   // [MEASUREMENT] EXISTS in Adwaita
                "battery-symbolic",
            ],
            (Icon::Quiet, Desktop::Kde) => &[
                "dev.gu606ax.Gu-quiet",
                "battery-profile-powersave",            // [SOURCE] Breeze
                "battery",
            ],
            (Icon::Balanced, Desktop::Gnome) => &[
                "dev.gu606ax.Gu-balanced-symbolic",
                "power-profile-balanced-symbolic", "battery-symbolic"],
            (Icon::Balanced, Desktop::Kde) => &[
                "dev.gu606ax.Gu-balanced", "speedometer", "battery"],
            (Icon::Performance, Desktop::Gnome) => &[
                "dev.gu606ax.Gu-performance-symbolic",
                "power-profile-performance-symbolic", "battery-symbolic"],
            (Icon::Performance, Desktop::Kde) => &[
                "dev.gu606ax.Gu-performance", "battery-profile-performance", "battery"],
            // Fan / Warning / App are similar
            _ => &["dev.gu606ax.Gu"],
        }
    }
}
```

**And install our own icons** (`packaging/icons/hicolor/symbolic/status/` →
`/usr/share/icons/hicolor/…`). The `dev.gu606ax.Gu-*` names resolve in every
theme and bypass the adapter entirely. Desktop-specific names are only tried
second, as a **native-look** preference.

⚠️ **Exception — `powerProfileChanged(s)`:** this call **does not take** an icon
name; KDE uses its own icon and its own translation. So on KDE there is **no
icon problem at all** for the profile OSD. The problem only applies to
`showText(icon, text)`, the SNI and notifications.

### 2.8 The Python (GUI) side — protocols

The GUI **never calls a desktop API itself**. Only three things are direct:
(a) the `org.gu606ax.Session` and `org.gu606ax.Gud` proxies, (b) the color-scheme
portal, (c) GTK's own icon theme.

```python
# gu_gui/desktop.py
from gi.repository import Gio, GLib

def color_scheme() -> int:
    """0 = no preference, 1 = dark, 2 = light.
    THE SAME PATH ON BOTH DESKTOPS. DO NOT use gsettings — it is absent on Plasma.
    [MEASUREMENT 2026-08-01, this machine]: v v u 1"""
    p = Gio.DBusProxy.new_for_bus_sync(
        Gio.BusType.SESSION, Gio.DBusProxyFlags.NONE, None,
        "org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings", None)
    v = p.call_sync("Read",
        GLib.Variant("(ss)", ("org.freedesktop.appearance", "color-scheme")),
        Gio.DBusCallFlags.NONE, -1, None)
    return v.unpack()[0]   # the nested variant is unwrapped
    # To watch for changes: subscribe to the "SettingChanged" signal.
```

The Python counterpart of `ShortcutBackend` (the ABC in 11 §F.2) **will not be
written** — shortcuts live entirely in the agent. The GUI only reads and
displays `org.gu606ax.Session`'s `ShortcutStatus a{s(ss)}` property and calls the
`InstallShortcut()` / `ConfigureShortcut()` methods.

---

## 3. Desktop detection and the capability probe

### 3.1 One rule

> **Decisions are NEVER made from `XDG_CURRENT_DESKTOP`.** It is only logged.

Rationale (from 11 §F.1, consistent across all four documents):
- The value has many shapes and may be `:`-separated (`"ubuntu:GNOME"`,
  `"GNOME-Classic:GNOME"`).
- The user can run a KDE application inside a GNOME session.
- Which backend `xdg-desktop-portal` picks can be configured **separately** via
  `*-portals.conf` — the environment variable and the portal backend are **not
  the same thing**.
- `gud` is a **system** service; `XDG_CURRENT_DESKTOP` **does not exist at all**
  in its environment.

### 3.2 Probe table — the exact commands

All of these were run on this machine today `[MEASUREMENT 2026-08-01]`:

| what we ask | command | on this machine |
|---|---|---|
| Is the shortcut portal present / which version | `busctl --user get-property org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version` | **`u 1`** (GNOME 50 · Plasma 6.5+ → `u 2`) |
| Is this a KDE session | `busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus NameHasOwner s "org.kde.Solid.PowerManagement"` | `b false` |
| Is GNOME Shell present | … `NameHasOwner s "org.gnome.Shell"` | `b true` |
| Is the KDE OSD present | … `NameHasOwner s "org.kde.plasmashell"` | `b false` |
| Display backend | … `NameHasOwner s "org.gnome.Mutter.DisplayConfig"` / `"org.kde.KWin"` | mutter |
| Is an SNI host present | … `NameHasOwner s "org.kde.StatusNotifierWatcher"` | **`b true`** (extension) |
| Notification server | `busctl --user call … org.freedesktop.Notifications … GetServerInformation` | `"gnome-shell" "GNOME" "50.3" "1.2"` |
| KDE display tool | `which kscreen-doctor kscreenctl` | absent |

### 3.3 Probe code

```rust
// gu-core/src/desktop/mod.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop { Gnome, Kde, Unknown }

#[derive(Clone, Debug)]
pub struct DesktopCapabilities {
    pub desktop: Desktop,            // only for the ICON SET and the LOG
    pub portal_shortcut_version: Option<u32>,   // None | 1 | >=2
    pub gsettings_media_keys: bool,
    pub kde_osd: bool,               // org.kde.plasmashell
    pub sni_watcher: bool,           // org.kde.StatusNotifierWatcher
    pub display_backend: Option<&'static str>,
    pub notification_server: Option<(String, String)>,  // (name, version)
    /// LOG only. Never decide from it.
    pub xdg_current_desktop: Option<String>,
}

pub fn probe(session: &zbus::Connection) -> DesktopCapabilities {
    let has = |n: &str| dbus_name_present(session, n);

    // 1) Desktop identity — from TWO independent markers, both of them bus names
    let desktop = if has("org.kde.Solid.PowerManagement") || has("org.kde.KWin") {
        Desktop::Kde
    } else if has("org.gnome.Shell") || has("org.gnome.Mutter.DisplayConfig") {
        Desktop::Gnome
    } else { Desktop::Unknown };

    // 2) CAPABILITY — ask "what is there", not "who are you"
    DesktopCapabilities {
        desktop,
        portal_shortcut_version: portal_version(session, "GlobalShortcuts"),
        gsettings_media_keys: schema_present("org.gnome.settings-daemon.plugins.media-keys"),
        kde_osd:     has("org.kde.plasmashell"),
        sni_watcher: has("org.kde.StatusNotifierWatcher"),
        display_backend: if has("org.gnome.Mutter.DisplayConfig") { Some("gnome-mutter") }
                         else if has("org.kde.KWin") { Some("kde-kscreen-doctor") }
                         else { None },
        notification_server: fdo_server_info(session).ok(),
        xdg_current_desktop: std::env::var("XDG_CURRENT_DESKTOP").ok(),
    }
}
```

### 3.4 Backend selection rules — "use the feature if it is there, hide it silently if not"

```
SHORTCUT:
  desktop == Gnome  &&  gsettings_media_keys         -> GnomeNativeBackend
  portal_shortcut_version >= 1                       -> XdgPortalBackend
  otherwise                                          -> disabled; the GUI shows
                                                        "not supported on this
                                                         desktop" + the reason

DISPLAY:
  display_backend == Some("gnome-mutter")            -> MutterDisplay
  display_backend == Some("kde-kscreen-doctor")
     && which("kscreen-doctor"|"kscreenctl")         -> KScreenDisplay
  display_backend == Some("kde-...") && no tool      -> Error::NoTool
                                                        (package name shown to the user)
  None                                               -> the Hz feature is HIDDEN

FEEDBACK:
  kde_osd && config.kde_osd_enabled                  -> KdeOsdFeedback
  notification_server.is_some()                      -> FdoNotifyFeedback
  otherwise                                          -> NullFeedback (log only)

TRAY:
  config.tray_enabled && sni_watcher                 -> ksni spawn
  config.tray_enabled && !sni_watcher                -> spawn IS NOT ATTEMPTED;
                                                        the GUI shows a one-line
                                                        install hint (pacman command)
  default                                            -> OFF
```

**The "hide it silently" principle:** an unsupported feature **raises no error
and shows no button**. The only exception is when the user explicitly asks for
that feature (e.g. flips the tray switch) — then **why it does not work** + a
one-line fix are shown. This is the visibility side of r2's "do not automate
silently" principle.

### 3.5 Dynamic re-selection

For `org.kde.plasmashell` and `org.freedesktop.Notifications`, **subscribe to the
`NameOwnerChanged` signal** and re-select the backend when ownership changes.
Reason (13 §5.2): if `gud`/the agent starts **before** plasmashell, the wrong
backend is chosen and the OSD is never used. KDE's SNI watcher is **phase 1** in
`kded6`, so that one is not a problem — this only applies to the OSD and
notifications.

The same is needed for `org.gnome.Mutter.DisplayConfig` / `org.kde.KWin` (the
compositor may restart), but there is one extra thing there: on GNOME,
`MonitorsChanged` must be listened to and the **temporary 60 Hz re-applied**
(on suspend/resume/hotplug the 240 Hz from `monitors.xml` comes back).

---

## 4. Blind-code policy

### 4.1 Risk classification — per subsystem

| subsystem | KDE-specific lines | testable today? | blind risk |
|---|---|---|---|
| Power profile (ppd) | **0** | ✅ fully (busctl) | **NONE** |
| Tray (`ksni`) | **0** | ✅ **the watcher is owned on this machine** `[MEASUREMENT]` | **NONE** |
| Notification (FDO) | 0 (hints only) | ✅ on GNOME | **LOW** — the KDE-specific behaviours (ExcessNotificationGeneration, expire_timeout) are only *additions*, they do not break anything |
| Shortcut — portal | 0 | ✅ **on GNOME, `version = 1`** `[MEASUREMENT]` | **LOW** — only the `configure()` (v2) path is blind |
| Shortcut — kglobalaccel | ~200 | ❌ | 🔴 **HIGH → WILL NOT BE WRITTEN** |
| Display — JSON parser | ~80 | ✅ **with a fixed fixture** | **NONE** |
| Display — running the command | ~40 | ❌ | 🟡 **MEDIUM but noisy** — the read-back shows the wrong mode; it does not pass silently |
| OSD — `osdService` | ~20 | ❌ | 🟡 **MEDIUM and SILENT** — `[OSD] Enabled=false` swallows the call |

### 4.2 Decision

> **Blind-code budget: ~75 lines.** Accepted.

**To be written now:**

1. **All three traits** (`Display`, `Feedback`, `ShortcutBackend`) + the probe
   layer. There is no reason to postpone the abstraction: the **shape** of the
   KDE backends is no longer guesswork — four documents read the KDE source.
   *"We are not abstracting without knowing the KDE reality; we know it, we just
   have not run it."*
2. `MutterDisplay` — complete.
3. `KScreenDisplay::parse_json()` — **complete and unit-tested** (fixed fixture).
   Running the command is **not** `todo!()`; it is written, but with
   `verified() = false`.
4. `FdoNotifyFeedback` — complete, tested on GNOME.
5. `KdeOsdFeedback` — written, but **OFF by default via configuration**
   (`[feedback] kde_osd = false`). Turning it on requires human-eye verification
   in a Plasma session.
6. `GnomeNativeBackend` + `XdgPortalBackend` — both complete, both tested on
   GNOME.
7. The `ksni` tray — **not blind**; written and tested today.
8. `IconSet` — complete; the Adwaita side was measured, the Breeze side is the
   second link of the fallback chain (if it does not resolve, our own icon takes
   over).

**Not to be written:**

- `KdeNativeBackend` (kglobalaccel) — the Plasma 6.5+ floor has been declared.
- Faking `Persistence` (inventing a temporary mode on KDE) — made explicit with
  `undo()` instead.
- KDE-specific power-profile code — not needed.
- KDE-specific tray code — not needed.

### 4.3 The flagging mechanism — three layers

**(a) In the code.** `fn verified(&self) -> bool` in every backend, plus a
mandatory block at the top of the file:

```rust
//! ⚠️ BLIND CODE — as of 2026-08-01 it has NEVER been run in a Plasma session.
//! Basis: research/12-cross-desktop-display.md §2.3, §2.6 (source code was read).
//! Unverified assumptions:
//!   1. `kscreen-doctor output.eDP-1.mode.<N>` accepts a numeric id
//!   2. A mode change does not touch HDR/VRR (delta protocol) [INFERENCE]
//!   3. The exit code is 0 on an apply failure ("applying config failed!" on stdout)
//! Once verified: this block is deleted, `verified()` becomes true,
//! and a dated result is written into `tests/kde-verification.md`.
#![doc = "status: NOT_VERIFIED"]
```

**(b) At runtime.** `gu doctor` and `gu display status` **state it plainly**:

```
Display backend : kde-kscreen-doctor   ⚠️ NEVER TESTED
Feedback        : kde-osd              ⚠️ visibility cannot be verified
Shortcut        : xdg-portal (v2)      ✔ (the configure() path was not tested)
```

**(c) In the repository.** `tests/kde-verification.md` — one line per blind
assumption, three columns: *assumption · how to verify · result (date)*. When a
Plasma session is finally opened, this file is run top to bottom. It **must
exist** even while empty; every commit that adds blind code adds a line to it.

### 4.4 Open questions that can be closed on GNOME today

These do not require Plasma and **will be done during Phases 1–2**:

| # | question | method | time |
|---|---|---|---|
| J.10 | Is the ROG key `XF86Launch1` or `XF86Launch3` | `xkbcli interactive-wayland` `[MEASUREMENT: /usr/bin/xkbcli is installed]`, press the key | 2 min |
| J.3 | Does the portal `app_id` resolve automatically with a `.desktop` + launching from the menu | install the `.desktop`, launch from the menu, call `CreateSession`. `[MEASUREMENT]` on this machine the scope form is `app-gnome-<AppID>-<PID>.scope` — so the mechanism works | 30 min |
| — | ppd `Profiles` order/length/`Driver` | `busctl --system get-property … Profiles` | 1 min |
| — | SNI: does `ksni` actually show up | the watcher is owned `[MEASUREMENT]`, spawn `ksni` | 1 h |
| — | Sending the `x-kde-user-action-feedback` `b` variant | send it via zbus, confirm GNOME ignores it | 15 min |
| — | The portal `bind()` + `Activated` flow end to end | GNOME 50, version=1 | 2 h |
| J.2 | Is Qt's `XF86LaunchN → Key_LaunchN` 1:1 | **CLOSED** — `qxkbcommon.cpp` KeyTbl `[SOURCE]` + PyQt6 `[MEASUREMENT]` | — |

**Three things that require Plasma and cannot be automated** (all of them need
human eyes): that `osdService.showText` actually draws something on screen ·
that `kscreen-doctor` preserves HDR/VRR across a mode change ·
the `Meta+B` / slider behaviour.

---

## 5. The Plasma installation decision

### 5.1 Decision

> **DO NOT INSTALL IT NOW.** Trigger: **after** the `KScreenDisplay` command path
> + `KdeOsdFeedback` have been written, i.e. **at the end of Phase 2**. When it
> is installed: **not** `plasma-meta` but the minimal set, and **under a separate
> `kdetest` user**.

**Why not install it now:** there would be nothing to test once installed. The
six measurements in §4.4 do not require Plasma and must be finished first. On
top of that, installation risks polluting `~/.config`, and that risk is
**irreversible** (§5.3).

**Alternative — a VM.** The `kglobalaccel` marshalling, the `kscreen-doctor`
JSON and the `osdService` behaviour can all be measured in a QEMU virtual
machine. The only thing that must be installed on bare metal is **whether the
ROG key makes it through KWin (J.1)** — and its keysym side can be closed on
GNOME today with `xkbcli`, while the Qt-mapping side was already closed from
source (§2.4). **If the VM is chosen, the bare-metal risk drops to zero.**

### 5.2 Installation commands

```fish
# 0) SAFETY NET  (snapper + limine-snapper-sync are installed on this machine)
sudo snapper -c root create -d "plasma-oncesi"
pacman -Qq  | sort > ~/plasma-oncesi-tum.txt
pacman -Qqe | sort > ~/plasma-oncesi-explicit.txt

# 1) MINIMAL INSTALL — 137 packages / 196.6 MiB  [MEASUREMENT 2026-08-01, via --print]
sudo pacman -S --needed plasma-desktop kscreen kglobalacceld \
     xdg-desktop-portal-kde plasma-pa plasma-nm breeze
```

`plasma-desktop` already pulls in `plasma-workspace` + `kwin` + `powerdevil` +
`systemsettings` + `polkit-kde-agent` + `kded` `[MEASUREMENT: pacman -Si]`.
This set contains **NONE of drkonqi, discover, plasma-login-manager,
print-manager, plasma-welcome, krdp, kwallet-pam, spectacle** `[MEASUREMENT: the
dry-run package list was scanned]`.

**Why not `plasma-meta`** (212 packages / 462 MiB) — three concrete side
effects:

- 🔴 **`drkonqi` changes coredump handling system-wide.**
  `/usr/lib/systemd/system/systemd-coredump@.service.wants/drkonqi-coredump-processor@.service`
  is a **`.wants` symlink** — no `systemctl enable` is needed; it becomes active
  the moment the package is installed and **affects crashes in the GNOME session
  too**. Your crash behaviour while developing `gud`/the GUI changes.
- 🟡 `plasma-login-manager` → `plasmalogin.service` + PAM files. Arch packages
  do not enable services, so GDM stays. **Never type `systemctl enable
  plasmalogin`.**
- 🟡 `discover`, `print-manager`, `plasma-welcome`, `spectacle` → mimetype /
  default-application / menu pollution.

### 5.3 🔴 The most important step: a separate test user

```fish
sudo useradd -m -G wheel -s /usr/bin/fish kdetest
sudo passwd kdetest
# GDM -> "Switch user" -> kdetest -> gear icon -> "Plasma (Wayland)"
# ALL KDE measurements with this user. NEVER take your main account into Plasma.
```

**Why this is mandatory** `[MEASUREMENT]`: `/` = the `@` subvolume, **`/home` =
the `@home` subvolume**, and `/etc/snapper/configs/` contains **only `root`**.
In other words, **a snapper snapshot DOES NOT PROTECT `~/.config`.** If you log
into Plasma once with your main user, `kdeglobals`, `kwinrc`,
`kwinoutputconfig.json`, `kglobalshortcutsrc`, `plasma*rc`,
`powermanagementprofilesrc` are created and may also affect how Qt applications
look under GNOME. `userdel -r` deletes `kdetest`'s home directory cleanly.

### 5.4 Verify after installation, before entering Plasma

```fish
systemctl is-enabled display-manager          # should be gdm.service
systemctl is-enabled plasmalogin              # should be disabled/not-found
ls /usr/lib/systemd/system/systemd-coredump@.service.wants/ 2>/dev/null  # EMPTY
ls /usr/share/wayland-sessions/               # gnome.desktop + plasma.desktop
cat /usr/share/xdg-desktop-portal/gnome-portals.conf   # should be UNCHANGED
grep -L "OnlyShowIn=KDE" /etc/xdg/autostart/*.desktop  # autostarts that will leak into GNOME
```

**Portal conflict — NONE, and the reasoning is measured** `[MEASUREMENT]`:

```
/usr/share/xdg-desktop-portal/gnome-portals.conf:
  [preferred]
  default=gnome;gtk;
/usr/share/xdg-desktop-portal/portals/gnome.portal:  UseIn=gnome
```

`xdg-desktop-portal` first looks for a `<desktop>-portals.conf` for every name in
`XDG_CURRENT_DESKTOP`. In a GNOME session `gnome-portals.conf` is found, and
`default=gnome;gtk;` **never** picks the kde backend. **The GNOME side is
protected.**

⚠️ **A weakness in the other direction:** Arch's `xdg-desktop-portal-kde 6.7.3-1`
package places **only `portals/kde.portal`** under
`/usr/share/xdg-desktop-portal/`; there is **no `kde-portals.conf`**. In a Plasma
session the choice falls back to the old `UseIn=KDE` mechanism. It works, but it
is fragile; if the portal misbehaves on Plasma, **this is the first place to
look**. If necessary:

```fish
mkdir -p ~/.config/xdg-desktop-portal
printf '[preferred]\ndefault=kde\n' > ~/.config/xdg-desktop-portal/kde-portals.conf
```

### 5.5 Rollback

```fish
# a) Packages
sudo pacman -Rns plasma-desktop kscreen kglobalacceld \
     xdg-desktop-portal-kde plasma-pa plasma-nm breeze
sudo pacman -Rns (pacman -Qtdq)      # orphan sweep; REPEAT until the output is empty

# b) Check for leftovers
comm -13 ~/plasma-oncesi-tum.txt (pacman -Qq | sort | psub)

# c) Test user + home directory
sudo userdel -r kdetest

# d) FINAL escape hatch (for / only — /home NOT INCLUDED)
sudo snapper -c root list
sudo snapper -c root undochange <before>..<after>
#   or boot into the "plasma-oncesi" snapshot from the limine bootloader
```

### 5.6 The list to run in the first session after installation

The first version of `tests/kde-verification.md` (in the kdetest session, in one
sitting):

1. `xkbcli interactive-wayland` → ROG key → keysym; **is the text shown in
   System Settings `"Launch (1)"`** (J.1).
2. **Save** the raw `kscreen-doctor -j` output **to a file** → it becomes the
   real fixture for the `KScreenDisplay` unit test.
3. `kscreen-doctor output.eDP-1.mode.<N>` with a numeric id at 60 Hz → check
   with `-j` whether `hdr`/`wcg`/`vrrPolicy` **stayed unchanged**.
4. Apply a failing mode → is the exit code really 0, is
   `applying config failed!` on stdout.
5. `gdbus call --session --dest org.kde.plasmashell --object-path
   /org/kde/osdService --method org.kde.osdService.showText "battery" "gu test"`
   → **does anything appear on screen** (by eye).
6. `…powerProfileChanged "performance"` → does KDE's own OSD appear.
7. Is the `~/.config/plasmashellrc` `[OSD] Enabled` default really `true`.
8. Portal `version` → is it `u 2`; does `ConfigureShortcuts` work.
9. Read the `shortcutKeys` structure of an **existing shortcut** with
   `busctl --user get-property org.kde.KGlobalAccel …` → the real `(ai)` form
   (J.5). *(Even if `KdeNativeBackend` is never written, this information should
   be recorded in the document.)*
10. The real `powermanagementprofilesrc` group names (`gu doctor` check 7).
11. How many writers `charge_control_end_threshold` has once KDE is installed,
    and what happens at boot.

---

## 6. `00-STRATEGY.md` (r2) — the full list of items that will change

The list below **will be applied directly**. Line numbers refer to r2 as of
2026-08-01.

---

### 6.1 · §K4 (lines 194–202) — the locked decision

**OLD:**
> **K4 · Target desktops: GNOME **and** KDE Plasma.** … will be rewritten with a
> separate research round; results in `research/10..14`.
> ⚠️ **KDE is not installed on this machine** … The KDE backend to be written
> cannot be tested — the "blind code" policy will be set in an appendix to §K4.

**NEW:**
> **K4 · Target desktops: GNOME **and** KDE Plasma 6.5+.** The research is
> complete (`research/10..14`, ~9,700 lines). The design is in
> `research/14-desktop-adapter.md`.
> **Four conclusions:**
> 1. **The adapter is not one layer but four dimensions.** For the power profile
>    no adapter is **needed** (both desktops read the same ppd system-bus
>    surface); for the tray a single `impl` suffices (`ksni`); for the display
>    two real backends are mandatory; for feedback two backends, the second one
>    optional.
> 2. **NO KDE-specific shortcut code WILL BE WRITTEN.** The XDG GlobalShortcuts
>    portal works on both desktops and **can be tested on GNOME today**
>    (`version = 1` [MEASUREMENT]). **Floor: Plasma 6.5+** (6.0–6.4 partial,
>    <6.0 does not register a portal shortcut at all).
> 3. **Blind-code budget ~75 lines**: running the `kscreen-doctor` command
>    (~40), the `org.kde.osdService` call (~20), the portal `configure()` v2
>    path (~15). Each is flagged with `verified() = false`; `gu doctor` **states
>    this plainly** to the user; `tests/kde-verification.md` tracks every blind
>    assumption line by line.
> 4. **Plasma will not be installed until the end of Phase 2**; when it is,
>    not `plasma-meta` but a minimal 7-package set (137 packages / 196.6 MiB
>    [MEASUREMENT]) and **under a separate `kdetest` user** — `/home` is a
>    separate subvolume and snapper only has a `root` configuration
>    [MEASUREMENT], so polluting `~/.config` cannot be undone. Details:
>    `14-desktop-adapter.md` §5.

---

### 6.2 · §2 "Non-goals" (lines 266–270) — add one item

**ADD:**
> - Desktops other than GNOME and KDE (Hyprland, Sway, XFCE). The code does
>   **not block** them — the portal and FDO notifications may well work there —
>   but they are not tested and there is no `Display` backend (neither mutter
>   nor KWin supports `wlr-output-management`). On an unsupported desktop the
>   relevant features are **hidden silently**; no error is raised.

---

### 6.3 · §4 C6 (line 347) — the tray decision

**OLD:**
> | C6 | **Tray icon** present in r1 Phase 2 | **Removed** (all three proposals agree) | GNOME's official `status-icons` extension is XEmbed-only (X11); the thing that works is the third-party `appindicatorsupport`; libayatana GTK3 → a second toolkit inside a GTK4 application |

**NEW:**
> | C6 | **Tray icon** present in r1 Phase 2 | **CONDITIONALLY ACCEPTED:** `ksni` 0.3.6 inside `gud`, enabled via configuration, **OFF by default**, never the primary interface | The old rationale turned out to hold **only for the Python/GTK4 path**: `libayatana-appindicator` really does pull in GTK3, and GTK4 has no `Gtk.Menu`. But `ksni` (zbus 5, **no GTK**) runs inside `gud` and **covers both desktops with a single `impl Tray`**. `[MEASUREMENT 2026-08-01]` `org.kde.StatusNotifierWatcher` **is owned** on this machine → the SNI code can be tested on GNOME today. On KDE, SNI is a `kded6` module (phase 1, always on). Detection: the watcher bus name. Details: `13` §6.2, `14` §2.6 |

---

### 6.4 · §5.2 "what to borrow" table (line 371) — the `notify-rust` rationale + two new rows

**OLD:**
> | **`notify-rust` 4.18** | TAKE | `org.gnome.Shell.ShowOSD` is closed off by a three-name allow-list; `libmutter-18` has no layer-shell |

**NEW (three rows):**
> | **`notify-rust` 4.18** | TAKE | **The only path on GNOME** (`ShowOSD` is closed off by a three-name `DBusSenderChecker` `[MEASUREMENT: "Call failed: Access denied"]`; `libmutter-18` has no layer-shell). **On KDE `org.kde.osdService.showText` is PREFERRED** — unguarded (`registerObject(… ExportAllSlots \| ExportAllSignals)`, no polkit), centre-screen, does not pile up, never passes through the notification filter. ⚠️ the `x-kde-user-action-feedback` hint must be sent as a **genuine `b` variant** → by hand with `zbus`, not with `Hint::Custom` (a string) |
> | **`ksni` 0.3.6** | TAKE (conditional) | The only path for a tray icon; **zbus 5, NO GTK dependency**, weight `gud` already carries. With `watcher_offline(reason) -> true` it gives up silently on GNOME when the extension is absent. `assume_sni_available = false` must stay |
> | **`ashpd` 0.13.13** | TAKE (Phase 2+) | The XDG GlobalShortcuts portal — **the same code on both desktops**. ⚠️ `is_valid_app_id`: at least two segments, a segment cannot start with a digit. app_id = `dev.gu606ax.Gu` |

---

### 6.5 · §6.1 ownership table (lines 394–403) — fix two rows, add two rows

**OLD (two rows):**
> | display Hz | nobody | **`gu`/GUI (session)** | session | session |
> | keys | nobody | **gsettings + `gu`** | + portal | + portal |

**NEW (four rows):**
> | display Hz | nobody | **`gu agent` (session, `Display` trait)** | agent | agent |
> | keys | nobody | **GNOME: gsettings · KDE: portal** (both inside `gu agent`) | agent | agent |
> | notification / OSD | nobody | **`gu agent` (`Feedback` trait)** | agent | agent |
> | tray (SNI) | nobody | — (off) | **gud (`ksni`, off by default)** | gud |

**ADD (below the table):**
> ⚠️ **`gud` cannot reach the session bus.** None of the display, shortcut,
> portal and OSD areas can live in `gud` — there is no
> `DBUS_SESSION_BUS_ADDRESS`, no `WAYLAND_DISPLAY`, no `XDG_RUNTIME_DIR`, and
> `kscreen-doctor` is undefined for root. This is not a preference but a
> structural limit (`12` §4.3).
> The tray (SNI) is the exception: `ksni` finds
> `org.kde.StatusNotifierWatcher` over **its own** session connection — which is
> why `gud` needs session-bus access in order to carry the tray; **if it cannot
> get it, the tray moves to the agent as well** (to be decided in Phase 3,
> `[OPEN]`).

---

### 6.6 · §8.2 invariants (lines 536–562) — three new rules

**ADD:**
> 11. 🆕 **Desktop detection is NOT done with `XDG_CURRENT_DESKTOP` — it is done
>     with a D-Bus name probe.** KDE: `org.kde.Solid.PowerManagement` /
>     `org.kde.KWin`; GNOME: `org.gnome.Shell` /
>     `org.gnome.Mutter.DisplayConfig`; OSD: `org.kde.plasmashell`;
>     SNI: `org.kde.StatusNotifierWatcher`. The environment variable is only
>     written to the **log**. Rationale: the value has many shapes
>     (`"ubuntu:GNOME"`), the user may run mixed applications, the portal choice
>     can be configured separately via `*-portals.conf`, and **it does not exist
>     at all in `gud`'s environment**.
>     In addition, `NameOwnerChanged` is watched for `org.kde.plasmashell` and
>     `org.freedesktop.Notifications`, and the backend is **re-selected**.
> 12. 🆕 **Only `XF86Launch1..4` are requested as shortcut triggers.**
>     `_EVDEVK` keysyms (`XF86Fn_F5`, `XF86ALSToggle`, …) turn into a **silently
>     empty shortcut** on KDE because `QXkbCommon::keysymToQtKey` returns 0; a
>     raw keycode (`0x9c`) cannot be parsed on KDE; the `CAPS` modifier produces
>     a broken accelerator on GNOME.
> 13. 🆕 **The refresh rate is kept as mHz (`u32`) everywhere**; mode ids (a
>     string on GNOME, a number generated **client-side** with
>     `static uint id = 1` on KDE) **do not cross** the backend boundary and are
>     **never written** into persistent configuration — the
>     `(width, height, mHz)` triple is stored instead.

---

### 6.7 · §9 D-Bus interface (lines 608–628) — the display line is split off

**OLD (line 627):**
> ```
> org.gu606ax.Display     method   ApplyHz(u)               (on the session side)
> ```

**NEW:** this line is **REMOVED** from the `org.gu606ax.Gud` block; a new
section is added after that block ends:

> ### The session side — a separate process, a separate bus
>
> `gud` is root and on the **system** bus; the display/shortcut/OSD parts have to
> live on the session bus. The two are **different processes with different
> privileges**.
> Name `org.gu606ax.Session` (**session** bus, `/org/gu606ax/Session`),
> owned by `gu agent` (the same `gu` binary, `systemd --user` /
> `~/.config/autostart`).
>
> ```
> org.gu606ax.Display
>   property  Connector          s
>   property  CurrentHz          u        (mHz)
>   property  ModesHz            au       (mHz, descending)
>   property  ColorMode          s        "default"|"bt2100"|"sdr-native"
>   property  Vrr                s        "off"|"on"|"auto"
>   property  Backend            s        "gnome-mutter"|"kde-kscreen-doctor"
>   property  BackendVerified    b
>   method    ApplyHz(u target_mhz)     → (s result, s detail)
>   method    UndoHz()                  → (s result, s detail)
>   method    ValidateHz(u target_mhz)  → b
>   signal    DisplayChanged(a{sv})
>
> org.gu606ax.Shortcut
>   property  Backend            s        "gnome-native"|"xdg-portal"
>   property  Status             a{s(ss)} id → (status, trigger_text)
>   method    Install()               → (s result, s detail)
>   method    Configure()             → (s result, s detail)
>   signal    ShortcutTriggered(s id, s edge)
>
> org.gu606ax.Desktop
>   property  Capabilities       a{sv}    the probe output from §3.3
> ```
>
> ⚠️ The `ApplyHz` signature is `(u) → (s result, s detail)` — as required by
> §9's rule that *"anything requiring authority becomes a method and returns
> `(s result, s detail)`"*. `kscreen-doctor`'s **lying exit code** is precisely
> the reason `WrittenEffectUnmeasurable` exists.

---

### 6.8 · §7 repository layout (lines 476–492) — new paths

**ADD (under `crates/gu-core/`):**
> ```
>     gu-core/src/desktop/       probe, IconSet                          (Phase 1)
>     gu-core/src/display/       trait Display + mutter.rs + kscreen.rs  (Phase 2)
>     gu-core/src/feedback/      trait Feedback + fdo.rs + kde_osd.rs    (Phase 1)
>     gu-core/src/shortcut/      trait ShortcutBackend + portal.rs
>                                + gnome.rs   (NO kde.rs — §K4-2)        (Phase 1)
>     gu-cli/src/agent.rs        `gu agent` — org.gu606ax.Session        (Phase 2)
>   packaging/dev.gu606ax.Gu.desktop        application entry  ← PULLED INTO PHASE 1
>   packaging/dev.gu606ax.Gu-agent.desktop  autostart entry
>   packaging/icons/hicolor/                our own icons (§14 §2.7)
>   tests/kde-verification.md               THE BLIND-ASSUMPTION LEDGER
> ```

---

### 6.9 · Phase 1 — the "Notification" item (lines 695–697)

**OLD:**
> - **Notification:** `notify-send`/`notify-rust`, `replaces_id` + `transient` +
>   `urgency=low`. Text: *"Quiet — 60 W USB-C, battery 81%"*.
>   Without `replaces_id`, pressing the ROG key three times piles up three
>   notifications.

**NEW:**
> - **Notification / feedback:** through the `gu-core::feedback::Feedback` trait.
>   In Phase 1, **only `FdoNotifyFeedback`** (`notify-rust` 4.18) — it works on
>   both desktops and is tested on GNOME today.
>   `replaces_id` + `transient=true` + `urgency=1` + `expire_timeout=2000`.
>   Text: *"Quiet — 60 W USB-C, battery 81%"*.
>   The shared hint set to be sent on every call:
>   `desktop-entry="dev.gu606ax.Gu"`, `x-kde-user-action-feedback=<b>true`
>   (bypasses Do Not Disturb on KDE; GNOME ignores it silently),
>   `x-kde-display-appname="GU606AX"`.
>   ⚠️ Three behavioural differences to be written into the code:
>   (a) `expire_timeout` is **ignored entirely** on GNOME
>   (`messageTray.js NOTIFICATION_TIMEOUT = 4000` is a constant), while on KDE it
>   is the real duration;
>   (b) KDE rejects a **byte-identical** notification within 1 s with
>   `ExcessNotificationGeneration`, and `replaces_id` **does not get around it**
>   → rapid ROG-key presses land here, and the error **will be swallowed**
>   (a `debug` log at most);
>   (c) on KDE `urgency=2` **never dismisses** the notification (`setUrgency()`
>   sets `timeout=0`) → **never use critical** for a profile change.
>   `Feedback::show` **returns a `ShowResult`** — the `VisibilityUnknown`
>   variant stops `gu doctor` from lying that "the OSD works".
> - **Icon names are resolved from the `Icon` enum**; the string is never
>   hard-coded. `[MEASUREMENT 2026-08-01]` the valid names in Adwaita are
>   `power-profile-{power-saver,balanced,performance}-symbolic`;
>   in Breeze they come **without** `-symbolic` and differ
>   (`battery-profile-powersave`, `speedometer`). Fallback chain: our own icon →
>   the desktop's icon → a generic one.

---

### 6.10 · Phase 1 — the "Shortcut" item (lines 698–700)

**OLD:**
> - **Shortcut:** two custom-keybindings via `gsettings`: **`XF86Launch1` AND
>   `XF86Launch3`** → `gu profile cycle` … `XF86Launch4` (Fn+F4) is split off to
>   Aura in Phase 3.

**NEW:**
> - **Shortcut:** the `gu-core::shortcut::ShortcutBackend` trait, with **two
>   implementations**:
>   - **`GnomeNativeBackend`** (primary on GNOME): `gsettings
>     org.gnome.settings-daemon.plugins.media-keys custom-keybindings`.
>     Because `binding` **takes a single value**, `XF86Launch1` and
>     `XF86Launch3` need **two separate custom entries**. Whether the ROG key
>     comes from WMI or from HID has not been physically verified; binding both
>     costs one line.
>     `XF86Launch4` (Fn+F4) is split off to Aura in Phase 3.
>   - **`XdgPortalBackend`** (primary on KDE, fallback plus the **development
>     environment** on GNOME): `org.freedesktop.portal.GlobalShortcuts`.
>     `[MEASUREMENT]` on this machine `version = 1`, i.e. **it can be tested on
>     GNOME today**.
>   - **`KdeNativeBackend` WILL NOT BE WRITTEN** (§K4-2). Floor: Plasma 6.5+.
>   - Backend selection is by **capability probe**, not by
>     `XDG_CURRENT_DESKTOP`.
>   - On KDE **no profile-cycle shortcut IS INSTALLED**: PowerDevil already
>     offers `Meta+B` and `Qt::Key_Battery` (KGlobalAccel component
>     `powerdevil`, action `powerProfile`). Only the ROG key and Fn+F4 are
>     installed.
>   - The three-state `Assignment{Missing, Unassigned, Assigned}` is
>     **mandatory**: KDE **persistently records a rejected shortcut with an empty
>     trigger**, and the binary model breaks there.
>   - `trigger_description` is **never parsed, only displayed** (it is localized
>     text on both sides).
> - 🆕 **`dev.gu606ax.Gu.desktop` was pulled from Phase 3 into Phase 1**, at zero
>   cost. Portal `app_id` resolution, `Registry.Register`, KDE's
>   `KService::serviceByStorageId()` hold resolution and the notification's
>   `desktop-entry` hint all depend on this single file.
>   `[MEASUREMENT 2026-08-01]` on this machine GNOME's scope form is
>   `app-gnome-<AppID>-<PID>.scope` → the automatic `app_id` resolution
>   mechanism works. ⚠️ **For a process started from a terminal the `app_id`
>   stays empty** and `xdg-desktop-portal >= 1.21` **rejects** `CreateSession`
>   with *"An app id is required"* — the most common error you will hit during
>   development. Fix: make `Registry.Register` the **first portal call** on the
>   connection.

---

### 6.11 · Phase 1 — exit criteria (lines 707–710)

**ADD (at the end of the existing criteria):**
> - `gu doctor` runs the **seven ppd checks** from §14 §2.5 and reports the
>   `Profiles` order/length/`Driver` field (measurable today, without KDE
>   installed).
> - `gu doctor` states which desktop backends it selected and **whether each one
>   is verified**.
> - The shortcut backend is selected without reading `XDG_CURRENT_DESKTOP`
>   (a code-review criterion).

---

### 6.12 · Phase 1 "Remaining work" note (lines 736–739)

**OLD:**
> **Remaining work (waiting on KDE research):** shortcut binding, notifications,
> the `gu aura` wrapper.

**NEW:**
> **Remaining work (KDE research is COMPLETE — `research/14-desktop-adapter.md`):**
> the `desktop` probe module · the `Feedback` trait + `FdoNotifyFeedback` ·
> the `ShortcutBackend` trait + `GnomeNativeBackend` + `XdgPortalBackend` ·
> `dev.gu606ax.Gu.desktop` · the `Icon` mapping table · the `gu aura` wrapper.
> **Two measurements to do first (both today, no Plasma needed):**
> (1) the ROG key's keysym via `xkbcli interactive-wayland` (J.10);
> (2) automatic portal `app_id` resolution by installing the `.desktop` and
> launching from the menu (J.3).

---

### 6.13 · Phase 2 — the display item (lines 748–752)

**OLD:**
> - `gu display 60|max|auto`: `org.gnome.Mutter.DisplayConfig` — serial + mode id
>   from `GetCurrentState`, then `ApplyMonitorsConfig`. **Session bus, no root**
>   (`ApplyMonitorsConfigAllowed = true` [MEASURED]).
>   ⚠️ The `+vrr` variant is **preserved**; the **temporary** (non-persistent)
>   method is chosen so that `monitors.xml` and HDR `colormode: bt2100` are not
>   broken.

**NEW:**
> - `gu display 60|max|auto|status`: through the `gu-core::display::Display`
>   trait, with **two backends**. Selection is by **D-Bus name probe**
>   (`org.gnome.Mutter.DisplayConfig` / `org.kde.KWin`), **not** by
>   `XDG_CURRENT_DESKTOP`. Layer: `gu agent` (session). **`gud` never touches
>   the display.**
> - **GNOME:** `GetCurrentState` → serial + mode id + `color-mode` +
>   `rgb-range`; `ApplyMonitorsConfig(serial, method=1, …,
>   {"color-mode": <u>, "rgb-range": <u>})`.
>   🔴 **If `color-mode` is not resent on every call, HDR TURNS OFF**
>   (`color-mode 1 → 0`) `[MEASUREMENT]`. The cause is
>   `MetaColorMode color_mode = META_COLOR_MODE_DEFAULT;` in
>   `meta-monitor-manager.c` plus the overwrite via `g_variant_lookup`. The same
>   applies to `rgb-range`.
>   **r2's sentence "the temporary method is chosen so HDR is not broken" was
>   half wrong:** `method=1` preserves `monitors.xml`, it **does not preserve
>   live HDR.**
>   `method=2` is **not used** — `request_persistent_confirmation()` opens a 20 s
>   modal confirmation dialog and the confirmation is not exposed on D-Bus.
>   The mode id requires a **byte-exact string** match: `"2560x1600@60"` →
>   `InvalidArgs`, `"2560x1600@60.000"` is correct.
>   ⚠️ `MonitorsChanged` is watched: a `method=1` configuration **is lost** on
>   suspend/resume/hotplug (`ensure_configured()` applies `monitors.xml` first)
>   → re-applying is mandatory.
> - **KDE:** read with `kscreen-doctor -j` → pick the **NUMERIC `id`** of the
>   mode nearest to the target → `kscreen-doctor output.eDP-1.mode.<N>`.
>   The mode name (`WxH@Hz`) is **not used**: `findMode()` matches with `qRound`,
>   and on this panel 60.000 / 59.987 / 59.972 **all three round to `@60`**.
>   The exit code **lies** (it prints `applying config failed!` and calls
>   `exit(0)`) → stdout is searched **and** the state is read back with `-j`.
>   HDR/VRR is not affected by a mode change (delta protocol) `[INFERENCE]`, but
>   every apply **is written** to `~/.config/kwinoutputconfig.json`;
>   **there is no such thing as a "temporary mode" on KDE** → undoing is the
>   application's responsibility (`Display::undo(token)`).
> - `Persistence` is **a capability query, not a call parameter**
>   (`persistence_support() -> PersistenceSupport`): GNOME `TemporaryOnly`,
>   KDE `PersistentOnly`. Nothing is **faked**; undoing is an explicit method.
> - Rules (unchanged): BATTERY → 60 Hz + remembered (quiet by default);
>   AC_WEAK → 60/120 Hz + balanced (**never performance**);
>   AC_STRONG → 240 Hz + remembered.
> - Trigger: `gu agent` (`systemd --user` + `~/.config/autostart`), UPower
>   `OnBattery` + a `ucsi-source-psy-*` change, with a **2 s settle delay**.

---

### 6.14 · Phase 2 — exit criteria (lines 758–763)

**ADD:**
> - [ ] On GNOME, after 240→60→240, `color-mode == 1` in `GetCurrentState`,
>       **10/10** — the most critical regression test.
> - [ ] `~/.config/monitors.xml` is **byte-for-byte unchanged** (the `method=1`
>       verification) — measured today, must become an automated test.
> - [ ] After suspend/resume on battery it is **still 60 Hz** (i.e. the
>       `MonitorsChanged` re-apply works).
> - [ ] `gu display status` states **which backend it uses and whether that
>       backend is verified**.
> - [ ] The KDE backend's **JSON parser** is unit-tested with a fixed fixture and
>       correctly separates the 59.972 / 59.987 / 60.000 triple — **this is the
>       only thing testable without KDE installed**.
> - [ ] `gu agent` starts by itself at login via
>       `~/.config/autostart/dev.gu606ax.Gu-agent.desktop`, and the portal
>       shortcut lives for the agent's whole lifetime.

---

### 6.15 · Phase 5 — the GUI item (lines 856–860)

**OLD:**
> **NO tray icon** (§4 C6). The portal client is **in the GUI**, not in `gud`:
> the portal lives on the session bus and a root system daemon has no session
> bus — this is an independent justification of the Rust/Python split. **The
> `.desktop` file is mandatory** (`Registry.Register` requires the app_id to
> match the `.desktop` basename).
> `ashpd` GlobalShortcuts is **OFF by default**; the gsettings path stays
> primary.

**NEW:**
> **The portal client lives in `gu agent`, NOT in the GUI** — the portal's
> harshest constraint is *"a shortcut only works while the registering process
> is alive"*. The GUI may close; the agent does not, and the agent is already up
> permanently for Phase 2's Hz automation.
> (r2's rationale — *"the portal lives on the session bus, a root daemon has no
> session bus"* — **is correct and still fully applies**; only its conclusion
> changes from the GUI to the agent.)
> **`dev.gu606ax.Gu.desktop` is installed in Phase 1** (§Phase 1).
> **On GNOME the `gsettings` path stays primary**; the portal is **primary on
> KDE**, and a fallback + development environment on GNOME.
> **Tray icon:** `ksni` inside `gud`, **OFF by default**, turned on with a switch
> in the GUI; if `org.kde.StatusNotifierWatcher` is unowned, flipping the switch
> shows **a one-line install hint, not an error**
> (`sudo pacman -S gnome-shell-extension-appindicator`). The menu contains an
> "Open window" entry under all circumstances (`ItemIsMenu` is never read by the
> GNOME extension). The tooltip is **not made the only source of information**
> (the GNOME extension deliberately dropped the `ToolTip` property from its XML).
> **The color scheme** is read via `org.freedesktop.portal.Settings`
> `Read("org.freedesktop.appearance","color-scheme")` — **NOT via gsettings**
> (that schema does not exist on Plasma). `[MEASUREMENT]` on this machine
> `v v u 1`. The `SettingChanged` signal is subscribed to.

---

### 6.16 · Phase 8 (d) — the GNOME OSD (line 946)

**OLD:**
> **(d) A real GNOME OSD** — an optional Shell extension.

**NEW:**
> **(d) A real GNOME OSD** — an optional Shell extension. **It matters more
> now:** how good the OSD experience is on KDE is now known from source
> (`org.kde.osdService` is unguarded, centre-screen, does not pile up, never
> passes through the notification filter), and the gap on GNOME has become
> concrete (`ShowOSD` → *"Call failed: Access denied"* `[MEASUREMENT]`;
> `libmutter-18` has no layer-shell; `gtk4-layer-shell` is not installed).
>
> **(e) The KDE OSD backend (`KdeOsdFeedback`)** — **written** in Phase 2 but
> **OFF by default** (`[feedback] kde_osd = false`). Turning it on requires
> **eyes-on** verification in a real Plasma session: with
> `~/.config/plasmashellrc` `[OSD] Enabled=false`, `showText` **is swallowed
> silently** and returns success → *"no error returned"* does not count as
> verification. Once verified, `verified()` becomes true and the default flips
> to on.

---

### 6.17 · §12 Rejected items (lines 996–997) — two rows change, three are added

**OLD:**
> | **Tray (SNI) icon** | GNOME's official extension does not support SNI; the thing that works is a third-party add-on; libayatana is GTK3 |
> | **Our own OSD window** | `ShowOSD` is closed off by an allow-list; `libmutter-18` has no layer-shell; `gtk4-layer-shell` is not installed |

**NEW:**
> | ~~**Tray (SNI) icon**~~ | **REMOVED FROM THE REJECTED LIST** → §4 C6 "conditionally accepted". What was rejected is only the **Python/GTK4 + `libayatana-appindicator`** path (GTK3 = a second toolkit, GTK4 has no `Gtk.Menu`) and the `tray-icon` crate (it wants `gtk` + `libxdo` + `libappindicator`). What is accepted: **`ksni`** inside `gud`, with no GTK dependency |
> | **Our own OSD window** | `ShowOSD` is closed off by an allow-list `[MEASUREMENT]`; `libmutter-18` has no layer-shell; `gtk4-layer-shell` is not installed. **On KDE it is unnecessary anyway** — `org.kde.osdService` exists and is unguarded |
> | 🆕 **`KdeNativeBackend` (kglobalaccel D-Bus / `.desktop` shortcut)** | Four stacked unverified assumptions (`(ai)` marshalling, the `getComponent()` path form, the `doRegister` field order, `.desktop` hot-loading), and **all of them produce silent failure**. The portal works fully on Plasma 6.5+ and **can be tested on GNOME today** → the Plasma 6.5+ floor was declared |
> | 🆕 **Faking `Persistence` in the display abstraction** | Inventing a "temporary mode" on KDE means two `kwinoutputconfig.json` writes + a race with KWin's own hotplug restore. The capability is **askable** (`persistence_support()`) and undoing is **an explicit method** |
> | 🆕 **Desktop detection via `XDG_CURRENT_DESKTOP`** | It has many shapes, it can be changed by the user, it is not the same thing as the portal choice, and **it does not exist at all in `gud`'s environment**. Replaced by a D-Bus name probe (§8.2 rule 11) |
> | 🆕 **The icon names proposed in 13 §2.1** | `battery-profile-powersave-symbolic` / `speedometer-symbolic` / `battery-profile-performance-symbolic` — **`[MEASUREMENT]` none of the three exist in Adwaita**, and they resolve in no theme. Replaced by the `Icon` enum + our own icons (§14 §2.7) |

---

### 6.18 · §11 Regression suite — new assertions

**ADD (to the "New assertions" list):**
> - the ppd `Profiles` **order** is `power-saver, balanced, performance` and its
>   **length is 3** (KDE `Meta+B` / mouse-wheel direction + the `from:0,to:2`
>   slider)
> - `Profiles[0].Driver != "placeholder"` (PowerDevil empties the list entirely)
> - `net.hadess.PowerProfiles` is owned **as well** (Plasma ≤6.2 compatibility)
> - `power-profile-{power-saver,balanced,performance}-symbolic` **exist** in
>   Adwaita — a live test of the second link in the icon fallback chain
> - after applying 60 Hz on GNOME, `color-mode` is **still 1**
> - the `xdg-desktop-portal` `GlobalShortcuts` `version` property **can be read**
>   (if it cannot, the portal path is completely closed)
> - `~/.config/monitors.xml` is **unchanged** after a `method=1` call

---

### 6.19 · §13 Open-ends table — new rows

**ADD:**
> | 16 | **Is the ROG key `XF86Launch1` or `XF86Launch3`?** (settling §13-7) | `xkbcli interactive-wayland` `[MEASUREMENT: installed]`, press the key | **Phase 1, today** |
> | 17 | **Does the portal `app_id` resolve automatically?** (J.3) | install the `.desktop`, launch from the menu, call `CreateSession` | **Phase 1, today** |
> | 18 | **Does `kscreen-doctor` really preserve HDR/VRR across a mode change?** | Plasma session, `tests/kde-verification.md` item 3 | end of Phase 2 |
> | 19 | **Does `osdService.showText` really draw anything on screen?** — in principle this cannot be closed by an automated test (it is swallowed silently) | Plasma session, **eyes on** | end of Phase 2 |
> | 20 | **The real `powermanagementprofilesrc` group names** — `gu doctor`'s check 7 rests on this `[INFERENCE]`; a check that looks for the wrong group name **always reports "clean"** | Plasma session | end of Phase 2 |
> | 21 | **The real `(ai)` form of `org.kde.KGlobalAccel.shortcutKeys`** (J.5) — should be recorded even if `KdeNativeBackend` is never written | **read** an existing shortcut in a Plasma session | end of Phase 2 |
> | 22 | **Does the tray (`ksni`) belong in `gud` or in the agent?** If `gud` cannot reach the session bus, neither can SNI | try connecting from `gud` to `org.kde.StatusNotifierWatcher` | Phase 3 |
> | 23 | **Should `gnome-shell-extension-appindicator` be installed from the package?** `[MEASUREMENT]` currently it is **a hand-installed v64**, the package is not installed → it may break on GNOME 51 | `sudo pacman -S gnome-shell-extension-appindicator` (official `extra`) | Phase 3, user's call |

---

## 7. Topics the four documents missed

This section collects topics that never appear in 10–13 but would break the
implementation.

### 7.1 🔴 The `app_id` / `desktop-entry` contradiction — **across documents**

Document 11 says `.desktop` = `dev.gu606ax.Gu.desktop`, app_id =
`dev.gu606ax.Gu`, and shows the `[dev.gu606ax.Gu]` group in
`kglobalshortcutsrc`. Document 13 writes `desktop-entry = "gu606ax"` as the
notification hint. **These two MUST match:** KDE looks it up with
`KService::serviceByStorageId(desktopEntry + ".desktop")`, and GNOME ties the
notification to the application by that name. Since no file called
`gu606ax.desktop` will exist, per-app notification settings and history grouping
on KDE, and the application icon on GNOME, **will not work**.

> **Decision: `dev.gu606ax.Gu` everywhere.** The portal app_id, the `.desktop`
> basename, the notification `desktop-entry` hint, the ppd `HoldProfile`
> `ApplicationId`, the `ksni` app id, the icon prefix — all the same string.

### 7.2 🔴 How the session agent will be started

Document 12 requires a session agent that listens to `MonitorsChanged` and
re-applies 60 Hz, but **does not say how it is to be started**.

**Pitfall:** `graphical-session.target` is a **passive** target;
`WantedBy=graphical-session.target` **must not be written**
(systemd.io/DESKTOP_ENVIRONMENTS).

**The only way that works on both desktops:** `~/.config/autostart/*.desktop`.

`[MEASUREMENT 2026-08-01, this machine]` — on GNOME the mechanism is
**different but the result is the same**: `systemd-xdg-autostart-generator`
does generate the units
(`/run/user/1000/systemd/generator.late/app-*@autostart.service` exist), but
`xdg-desktop-autostart.target` is **inactive**; gnome-session starts the
autostart applications itself and gives them the
`app-gnome-<AppID>-<PID>.scope` naming — which is exactly what the portal
`app_id` resolution wants. On Plasma, `plasma-workspace` pulls in
`xdg-desktop-autostart.target`.
**On both paths `~/.config/autostart/*.desktop` works.**

⚠️ **Two separate `.desktop` files are needed**; one file cannot do both jobs:
- `~/.local/share/applications/dev.gu606ax.Gu.desktop` — the **application
  entry** (visible in the menu, **no** `NoDisplay`; portal/KService/notification
  resolution comes from here).
- `~/.config/autostart/dev.gu606ax.Gu-agent.desktop` — the **agent**
  (`NoDisplay=true`, `X-GNOME-Autostart-enabled=true`, `Exec=gu agent`).

### 7.3 🟡 `WAYLAND_DISPLAY` / propagating the session environment

`kscreen-doctor` does not run without `WAYLAND_DISPLAY`;
`org.gnome.Mutter.DisplayConfig` needs the session bus. GNOME propagates the
environment through `gnome-session`, Plasma through
`dbus-update-activation-environment --systemd --all` +
`~/.config/plasma-workspace/env/*.sh` — **their timings differ**. If the agent
starts before the compositor, it breaks differently on each desktop.

> **Rule:** at startup, if `WAYLAND_DISPLAY` and `DBUS_SESSION_BUS_ADDRESS` are
> missing, the agent **does not error out; it waits**; it selects the `Display`
> backend **on first use** (lazily) and re-selects it on `NameOwnerChanged`.
> Since the `~/.config/autostart` path runs after the compositor, this should
> not cause trouble in practice `[INFERENCE]`.

### 7.4 🟡 The Plasma **X11** session

Document 12's claim that *"on KDE the display configuration is not on D-Bus but
in the Wayland protocol"* is **true only for the Wayland session**. Under
`plasma-x11-session` (an optional package) libkscreen falls back to the
**XRandR** backend; `~/.local/share/kscreen/` is used instead of
`kwinoutputconfig.json`, and there are no VRR/HDR fields. GNOME has **no** X11
session (`[MEASUREMENT]` the `/usr/share/xsessions/` directory does not even
exist), but KDE does.

> **Rule:** `KScreenDisplay` checks `XDG_SESSION_TYPE`; if it is `x11` it
> returns `DisplayOutcome::Unsupported` and the GUI hides the Hz feature.

### 7.5 🟡 The polkit agent and the TTY path

On GNOME the polkit agent is embedded in `gnome-shell`; on Plasma it is a
separate process, `polkit-kde-agent-1` (a `plasma-desktop` dependency
`[MEASUREMENT: pacman -Si]`). The desktop side is transparent. **But when the
`gu` CLI is run from a TTY there is no agent on either desktop** → either a
`pkttyagent` wrapper or a `polkit-1/rules.d/` rule granting `yes` to the `wheel`
group is required. The four documents mention polkit only in the context of
"a `.policy` file is needed in the takeover scenario"; they **never address the
runtime agent difference**.

---

## 8. Sources

**Measurements taken on this machine on 2026-08-01 for this document:**

```
busctl --user get-property org.freedesktop.portal.Desktop \
  /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version
  -> u 1
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
  org.freedesktop.DBus NameHasOwner s "org.kde.StatusNotifierWatcher"   -> b true
busctl --user call org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
  org.freedesktop.portal.Settings Read ss "org.freedesktop.appearance" "color-scheme"
  -> v v u 1
pacman -Q gnome-shell-extension-appindicator     -> error: package not found
ls ~/.local/share/gnome-shell/extensions/        -> appindicatorsupport@rgcjonas.gmail.com (hand-installed)
ls /usr/share/icons/Adwaita/symbolic/status/ | grep power-profile
  -> power-profile-{balanced,performance,power-saver}-symbolic.svg
   (battery-profile-* and speedometer-symbolic ABSENT)
which xkbcli                                     -> /usr/bin/xkbcli
ls /etc/snapper/configs/                         -> root   (only; /home out of scope)
ls /usr/share/wayland-sessions/                  -> gnome.desktop gnome-classic.desktop
ls /usr/share/xsessions/                         -> directory ABSENT
pacman -Si plasma-desktop                        -> 6.7.3-1, Conflicts With: None
pacman -S --print (minimal set)                  -> 137 packages, 196.6 MiB
   (drkonqi / discover / plasma-login-manager / print-manager / plasma-welcome
    / krdp / kwallet-pam / spectacle → NONE OF THEM)
systemctl --user is-active xdg-desktop-autostart.target  -> inactive
   (but the app-*@autostart.service units DO exist under generator.late/;
    gnome-session starts them itself: app-gnome-<AppID>-<PID>.scope)
```

**Upstream source documents:** `research/10-kde-power-powerdevil.md`
(2,418 lines), `11-cross-desktop-shortcuts.md` (3,191),
`12-cross-desktop-display.md` (1,929),
`13-cross-desktop-tray-notifications.md` (2,123). The source-code basis for
every KDE claim in this document is in those files; it is not repeated here.

**Upstream claims independently verified in this document:**
`qtbase/src/gui/platform/unix/qxkbcommon.cpp` KeyTbl → `XF86LaunchN →
Key_LaunchN` is **1:1** (J.2 closed) · PyQt6 6.11 `Key_Launch1..4 =
16777379..82`, portable text `"Launch (1)".."Launch (4)"`.

---

*This document is the implementation design for `00-STRATEGY.md` r2's K4
decision. The list in §6 will be applied directly to r2; once applied, the r2
revision becomes **r3**.*
