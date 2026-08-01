# 13 — Cross-desktop: tray icon, notification, OSD (GNOME + KDE Plasma 6)

**Date:** 2026-07-31
**Machine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME Shell 50.3 / Wayland
**Warning:** **KDE Plasma is not installed** on this machine. The `[MEASUREMENT]`
tag is only available for the GNOME side. Every claim about KDE rests on **source
code, D-Bus XML or configuration file reading** and is marked with `[SOURCE]`.
Unmeasured deductions are marked `INFERENCE`.

---

## Summary

**In one sentence:** on the OSD side the two desktops are **diametrically
opposed** — GNOME's `ShowOSD` is closed to you (measured: `Access denied`), while
KDE's `org.kde.osdService` is **open to everyone with no authorization check
whatsoever** and even has a ready-made `powerProfileChanged` method; on the tray
side, SNI in KDE is **part of the core infrastructure** (a kded6 module, always
on), whereas on GNOME it only works **with a third-party extension** — but that
extension is in Arch's **official `extra` repository** and is actively maintained.

| Topic | GNOME 50 | KDE Plasma 6 | Winner |
|---|---|---|---|
| **OSD** (center-of-screen indicator) | `org.gnome.Shell.ShowOSD` → **`Access denied`** (three-name allow-list) `[MEASUREMENT]` | `org.kde.osdService.showText(ss)` → **unprotected**, `ExportAllSlots` `[SOURCE]` | **KDE, by a landslide** |
| **Power profile OSD** | none (only gsd-media-keys, for itself) | `powerProfileChanged(s)` — ready-made icon+text `[SOURCE]` | **KDE** |
| **Tray (SNI)** | not in the Shell; requires the `appindicatorsupport` extension `[MEASUREMENT]` | `kded6` module, `X-KDE-Kded-autoload: true` `[SOURCE]` | **KDE** |
| **Notification** | `org.freedesktop.Notifications` present, `expire_timeout` **ignored** (fixed 4000 ms) `[MEASUREMENT+SOURCE]` | present, `expire_timeout` **honored**; the same notification within 1 s → **error** `[SOURCE]` | tie, different pitfalls |
| **Do Not Disturb (DND) bypass** | only `urgency=critical` | `x-kde-user-action-feedback=true` → **bypasses** the filter `[SOURCE]` | **KDE** |

**Recommended decision (rationale in §6):**

1. **BRING THE TRAY ICON BACK** — but **optional**, **off** by default, from
   inside `gud` via **`ksni` 0.3.6**. On GNOME, if the extension is missing,
   `ksni` already returns `Error::Watcher`/`WontShow`; give up silently and let
   the GUI keep working. The r2 §4 Q6 decision must change from **"NO tray icon"
   to "tray icon OPTIONAL"**, keeping the "not the primary interface" constraint.
2. **MAKING THE USER INSTALL AN EXTENSION ON GNOME IS ACCEPTABLE** — but only as
   `pacman -S gnome-shell-extension-appindicator` (official `extra` repository,
   version `1:64-1`), not as a pointer to extensions.gnome.org. Even so it
   **must not be mandatory**.
3. **Feedback strategy: one codebase, two paths:**
   a `Feedback` abstraction → on KDE `osdService.showText` (plus
   `powerProfileChanged` on profile change), on GNOME `Notifications.Notify`
   (`replaces_id` + `transient`). One shared code path, two backends.
4. **Always send the `x-kde-user-action-feedback` hint.** GNOME ignores it; on
   KDE the notification does not enter the history and it bypasses DND. Free win.

---

## 1. StatusNotifierItem (SNI)

### 1.1 Specification — the raw interface XML

**Source:** `KDE/kstatusnotifieritem` (KF6), `src/org.kde.StatusNotifierItem.xml`
— the file every SNI implementation (KDE, the appindicator extension, `ksni`)
takes as its reference. `[SOURCE 2026-07-31]`

```xml
<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.StatusNotifierItem">

    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="WindowId" type="i" access="read"/>

    <!-- An additional path to add to the theme search path to find the icons specified above. -->
    <property name="IconThemePath" type="s" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>

    <!-- main icon -->
    <!-- names are preferred over pixmaps -->
    <property name="IconName" type="s" access="read"/>

    <!--struct containing width, height and image data-->
    <property name="IconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <property name="OverlayIconName" type="s" access="read"/>

    <property name="OverlayIconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <!-- Requesting attention icon -->
    <property name="AttentionIconName" type="s" access="read"/>

    <!--same definition as image-->
    <property name="AttentionIconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <property name="AttentionMovieName" type="s" access="read"/>

    <!-- tooltip data -->
    <!--(iiay) is an image-->
    <property name="ToolTip" type="(sa(iiay)ss)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusToolTipStruct"/>
    </property>

    <method name="ProvideXdgActivationToken">
        <arg name="token" type="s" direction="in"/>
    </method>

    <!-- interaction: the systemtray wants the application to do something -->
    <method name="ContextMenu">
        <!-- we're passing the coordinates of the icon, so the app knows where to put the popup window -->
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="Activate">
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="SecondaryActivate">
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="Scroll">
      <arg name="delta" type="i" direction="in"/>
      <arg name="orientation" type="s" direction="in"/>
    </method>

    <!-- Signals: the client wants to change something in the status-->
    <signal name="NewTitle"></signal>
    <signal name="NewIcon"></signal>
    <signal name="NewAttentionIcon"></signal>
    <signal name="NewOverlayIcon"></signal>
    <signal name="NewMenu"></signal>
    <signal name="NewToolTip"></signal>
    <signal name="NewStatus">
      <arg name="status" type="s"/>
    </signal>

  </interface>
</node>
```

`org.kde.StatusNotifierWatcher` (same repository, `src/org.kde.StatusNotifierWatcher.xml`):

```xml
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem">
       <arg name="service" type="s" direction="in"/>
    </method>
    <method name="RegisterStatusNotifierHost">
       <arg name="service" type="s" direction="in"/>
    </method>
    <property name="RegisteredStatusNotifierItems" type="as" access="read">
       <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QStringList"/>
    </property>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
    <signal name="StatusNotifierItemUnregistered"><arg type="s"/></signal>
    <signal name="StatusNotifierHostRegistered"></signal>
    <signal name="StatusNotifierHostUnregistered"></signal>
  </interface>
</node>
```

**`Status` values:** `Passive` · `Active` · `NeedsAttention`.
**`Category` values:** `ApplicationStatus` · `Communications` ·
`SystemServices` · `Hardware`.
The correct category for the GU606AX control application is **`Hardware`**
(hardware status and control — the definition in the `ksni` docs matches exactly).

### 1.2 The KDE side — SNI is part of the core infrastructure

`[SOURCE]` `plasma-workspace/statusnotifierwatcher/statusnotifierwatcher.json`:

```json
{
    "KPlugin": { "Name": "Status Notifier Manager", ... },
    "X-KDE-DBus-ServiceName": "org.kde.StatusNotifierWatcher",
    "X-KDE-Kded-autoload": true,
    "X-KDE-Kded-load-on-demand": false,
    "X-KDE-Kded-phase": 1
}
```

This is **critical**: the watcher is loaded by **`kded6`**, not `plasmashell`, in
**phase 1** of the session, **without on-demand loading (i.e. always)**.
Consequences:

- On KDE there is **no such thing** as turning SNI off. Even if the user removes
  the System Tray plasmoid from the panel, the watcher stays up.
- Even if `gud` starts **before** plasmashell, the watcher is ready.

`statusnotifierwatcher.cpp` (verbatim, relevant parts):

```cpp
StatusNotifierWatcher::StatusNotifierWatcher(QObject *parent, const QList<QVariant> &)
    : KDEDModule(parent)
{
    setModuleName(QStringLiteral("StatusNotifierWatcher"));
    new StatusNotifierWatcherAdaptor(this);
    QDBusConnection dbus = QDBusConnection::sessionBus();
    dbus.registerObject(QStringLiteral("/StatusNotifierWatcher"), this);
    ...
}

void StatusNotifierWatcher::RegisterStatusNotifierItem(const QString &serviceOrPath)
{
    QString service;
    QString path;
    if (serviceOrPath.startsWith(QLatin1Char('/'))) {
        service = message().service();
        path = serviceOrPath;
    } else {
        service = serviceOrPath;
        path = QStringLiteral("/StatusNotifierItem");
    }
    QString notifierItemId = service + path;
    ...
}

bool StatusNotifierWatcher::IsStatusNotifierHostRegistered() const
{
    return true;      // <-- always true, hardcoded
}

int StatusNotifierWatcher::ProtocolVersion() const
{
    return 0;
}
```

**Both** registration conventions are supported: the KDE tradition (send the
service name, the path is assumed to be `/StatusNotifierItem`) and the
freedesktop/libappindicator tradition (send the path, the service is taken from
the message sender). `ksni` sends the service name — no problem.

**Visibility default** `[SOURCE]` `applets/systemtray/main.xml` +
`systemtraymodel.cpp`:

```xml
<entry name="showAllItems" type="bool"><default>false</default></entry>
<entry name="shownItems"  type="StringList"><default></default></entry>
<entry name="hiddenItems" type="StringList"><default></default></entry>
```

```cpp
Plasma::Types::ItemStatus BaseModel::calculateEffectiveStatus(bool canRender, Plasma::Types::ItemStatus status, QString itemId) const
{
    if (!canRender) return Plasma::Types::ItemStatus::HiddenStatus;

    bool forcedShown  = m_showAllItems || m_shownItems.contains(itemId);
    bool forcedHidden = m_hiddenItems.contains(itemId);
    bool isDisabledSni = m_settings->isDisabledStatusNotifier(itemId);

    if (!forcedShown && (status == Plasma::Types::ItemStatus::HiddenStatus || isDisabledSni)) {
        return Plasma::Types::ItemStatus::HiddenStatus;
    } else if (forcedShown || (!forcedHidden && status != Plasma::Types::ItemStatus::PassiveStatus)) {
        return Plasma::Types::ItemStatus::ActiveStatus;
    } else {
        return Plasma::Types::ItemStatus::PassiveStatus;
    }
}
```

→ **If you report `Status = Active`, the icon shows up directly in the panel.**
If you report `Passive` it falls into the "^" pop-up drawer. `Active` is the
right choice for us.

**Click behavior** `[SOURCE]` `applets/systemtray/qml/StatusNotifierItem.qml`:

```qml
onActivated: pos => {
    if (model.ItemIsMenu) {
        Plasmoid.openContextMenu(model.DataEngineSource, pos, taskIcon);
        return;
    }
    Plasmoid.activate(model.DataEngineSource, pos, taskIcon)
}

onContextMenu: mouse => { ... Plasmoid.openContextMenu(...) }

onClicked: mouse => {
    const pos = Plasmoid.popupPosition(taskIcon, mouse.x, mouse.y);
    switch (mouse.button) {
    ...
        Plasmoid.secondaryActivate(model.DataEngineSource, pos)
        break;
    }
}

onWheel: wheel => {
    //don't send activateVertScroll with a delta of 0, some clients seem to break (kmix)
    if (wheel.angleDelta.y !== 0) {
        Plasmoid.scroll(model.DataEngineSource, wheel.angleDelta.y, "vertical")
    }
    if (wheel.angleDelta.x !== 0) {
        Plasmoid.scroll(model.DataEngineSource, wheel.angleDelta.x, "horizontal")
    }
}
```

KDE **honors** `ItemIsMenu`, and sends the wheel orientation as
**lowercase `"vertical"`/`"horizontal"`**.

### 1.3 The GNOME side — absent from the Shell, present via an extension

**GNOME Shell itself has NO SNI/AppIndicator support.** The official
`status-icons@gnome-shell-extensions.gcampax.github.com` extension is an
**XEmbed** (legacy X11 tray) bridge, not SNI. `[SOURCE]`
`gnome-shell-extensions/extensions/status-icons/extension.js`:

```js
const STANDARD_TRAY_ICON_IMPLEMENTATIONS = [
    'bluetooth-applet', 'gnome-sound-applet', 'nm-applet',
    'gnome-power-manager', 'keyboard', 'a11y-keyboard',
    'kbd-scrolllock', 'kbd-numlock', 'kbd-capslock', 'ibus-ui-gtk',
];

export default class SysTray {
    _onTrayIconAdded(o, icon) {
        const wmClass = icon.wm_class ? icon.wm_class.toLowerCase() : '';
        ...
```

`icon.wm_class` and `Shell.TrayManager`'s `tray-icon-added` signal → **XEmbed**.
XEmbed technically does not exist under Wayland. This extension is **useless**
for us.

**The only path that works:** `appindicatorsupport@rgcjonas.gmail.com`
(`ubuntu/gnome-shell-extension-appindicator`).

`[MEASUREMENT 2026-07-31]` on this machine:

```
$ gnome-shell --version
GNOME Shell 50.3

$ gsettings get org.gnome.shell enabled-extensions
['dash-to-dock@micxgx.gmail.com', 'blur-my-shell@aunetx',
 'batt-watt-power-monitor@DarkPhilosophy', 'ding@rastersoft.com',
 'appindicatorsupport@rgcjonas.gmail.com']

$ cat ~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/metadata.json
{
  "_generated": "Generated by SweetTooth, do not edit",
  "description": "Adds AppIndicator, KStatusNotifierItem and legacy Tray icons support to the Shell",
  "gettext-domain": "AppIndicatorExtension",
  "name": "AppIndicator and KStatusNotifierItem Support",
  "settings-schema": "org.gnome.shell.extensions.appindicator",
  "shell-version": ["45","46","47","48","49","50"],
  "uuid": "appindicatorsupport@rgcjonas.gmail.com",
  "version": 64
}

$ busctl --user introspect org.kde.StatusNotifierWatcher /StatusNotifierWatcher
NAME                                TYPE      SIGNATURE RESULT/VALUE                                                FLAGS
org.kde.StatusNotifierWatcher       interface -         -                                                           -
.RegisterStatusNotifierHost         method    s         -                                                           -
.RegisterStatusNotifierItem         method    s         -                                                           -
.IsStatusNotifierHostRegistered     property  b         true                                                        emits-change
.ProtocolVersion                    property  i         0                                                           emits-change
.RegisteredStatusNotifierItems      property  as        2 ":1.166@/StatusNotifierItem" ":1.193@/StatusNotifierItem" emits-change
.StatusNotifierHostRegistered       signal    -         -                                                           -
.StatusNotifierHostUnregistered     signal    -         -                                                           -
.StatusNotifierItemRegistered       signal    s         -                                                           -
.StatusNotifierItemUnregistered     signal    s         -                                                           -

$ busctl --user list | grep StatusNotifier
org.kde.StatusNotifierWatcher   51278  gnome-shell  boogie  :1.117  user@1000.service
```

→ **SNI works in this session**, the watcher is owned by `gnome-shell` (the
extension), and two SNI items are currently registered. Note: the GNOME
extension returns the `RegisteredStatusNotifierItems` list in **`service@path`**
form, while KDE uses **`service+path`** (no `@` in between). This only matters
for people writing a *host*; we are on the *item* side, so it does not affect us.

**Maintenance status** `[SOURCE 2026-07-31]` GitHub API:

```
v65  2026-07-25   (metadata: shell-version 45..51)
v64  2026-03-21
v63  2026-02-12
v61  2025-09-18
v60  2025-05-06

recent commits:
2026-07-25  ci: Run upload on 26.04
2026-07-18  fix(metadata): add GNOME Shell version 51 support
2026-07-02  dbusMenu: Fix argument order of the child-moved signal
2026-04-16  appIndicator: Use the indicator label if no accessible description is set
```

→ The extension is **alive and maintained by Canonical/Ubuntu** (Marco Trevisan's
team). GNOME 51 support has already landed. The "it will break in the next GNOME
release" fear was weighted too heavily in r2.

**Arch packaging** `[MEASUREMENT 2026-07-31]`:

```
$ pacman -Ss appindicator
extra/gnome-shell-extension-appindicator 1:64-1
    AppIndicator/KStatusNotifierItem support for GNOME Shell
extra/libappindicator 12.10.1-1
extra/libayatana-appindicator 0.6.0-1
cachyos-extra-v3/libayatana-appindicator 0.6.0-1.1
multilib/lib32-libappindicator 12.10.1-1
```

The archlinux.org package API: `gnome-shell-extension-appindicator`, epoch 1,
version 64-1, updated 2026-03-24, with `gnome-shell` as its only dependency.
**In the official `extra` repository.** So what we tell a GNOME user is not
"install an extension from a website" but **a single `pacman` line**:

```fish
sudo pacman -S gnome-shell-extension-appindicator
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
# Wayland: logging out and back in is REQUIRED (no Shell restart)
```

### 1.4 Where the GNOME extension implements SNI incompletely — pitfalls

`[MEASUREMENT]` the installed extension's source was read
(`~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/`):

**(a) `ToolTip` is not supported — deliberately removed from the XML.**
`interfaces-xml/StatusNotifierItem.xml`, verbatim:

```xml
    <!-- tooltip data -->
    <!--(iiay) is an image-->
    <!-- We disable this as we don't support tooltip, so no need to go through it
    <property name="ToolTip" type="(sa(iiay)ss)" access="read">
        <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusToolTipStruct"/>
    </property>
    -->
```

→ **On KDE you can show "Turbo · 45 W · 78 °C" in the tooltip; on GNOME you
cannot.** Do not make the tooltip the only place that carries information.

**(b) `ItemIsMenu` is never read.** `grep -rn "ItemIsMenu" *.js interfaces-xml/*.xml`
only matches in the XML, and it is never used in the JS. The result,
`indicatorStatusIcon.js` (verbatim):

```js
    vfunc_button_press_event(event) {
        if (this._waitDoubleClickPromise)
            this._waitDoubleClickPromise.cancel();

        // if middle mouse button clicked send SecondaryActivate dbus event and do not show appindicator menu
        if (event.get_button() === Clutter.BUTTON_MIDDLE) {
            if (Main.panel.menuManager.activeMenu)
                Main.panel.menuManager._closeMenu(true, Main.panel.menuManager.activeMenu);
            this._indicator.secondaryActivate(event.get_time(), ...event.get_coords());
            return Clutter.EVENT_STOP;
        }

        if (event.get_button() === Clutter.BUTTON_SECONDARY) {
            this.menu.toggle();
            return Clutter.EVENT_PROPAGATE;
        }

        const doubleClickHandled = this._maybeHandleDoubleClick(event);
        if (doubleClickHandled === Clutter.EVENT_PROPAGATE &&
            event.get_button() === Clutter.BUTTON_PRIMARY &&
            this.menu.numMenuItems) {
            if (this._indicator.supportsActivation !== false)
                this._waitForDoubleClick().catch(logError);
            else
                this.menu.toggle();
        }
        return Clutter.EVENT_PROPAGATE;
    }
```

**Click map — different on the two desktops:**

| Action | GNOME (extension) | KDE (`ItemIsMenu=false`) | KDE (`ItemIsMenu=true`) |
|---|---|---|---|
| Left click | open the menu (waits for a double click) | `Activate(x,y)` | open the menu |
| Double click | `Activate` | — | — |
| Right click | open the menu | open the menu | open the menu |
| Middle click | `SecondaryActivate` (`XAyatanaSecondaryActivate` is tried first) | `SecondaryActivate` | `SecondaryActivate` |
| Wheel | `Scroll(dx/dy, ...)` (smooth scroll) | `Scroll(angleDelta, "vertical"/"horizontal")` | same |

**Design rule:** `Activate` and the menu must **give access to the same
information**. On GNOME the left click opens the menu, on KDE it opens the
window — you cannot paper over this difference, so **put an "Open window" entry
in the menu as well.**

**(c) The `Orientation` capitalization pitfall.** The `ksni/src/tray.rs` comment,
verbatim:

```rust
// In org.freedesktop.StatusNotifierItem it's "horizontal" and "vertical"
// In org.kde.StatusNotifierItem it's "Horizontal" and "Vertical"
#[derive(Copy, Clone, Debug, Eq, PartialEq, Type, Deserialize)]
#[zvariant(signature = "s")]
pub enum Orientation {
    #[serde(alias = "horizontal")]
    Horizontal,
    #[serde(alias = "vertical")]
    Vertical,
}
```

`ksni` accepts both spellings. If you write SNI by hand, **do not forget this**.

---

## 2. Implementation options

### 2.1 Rust: `ksni` — **recommended**

`[SOURCE 2026-07-31]` crates.io API:

```
name: ksni
newest_version: 0.3.6
updated_at: 2026-07-15T14:46:41Z
downloads: 1 120 896
repository: https://github.com/iovxw/ksni
description: A Rust implementation of the KDE/freedesktop StatusNotifierItem specification

release history:
0.3.6  2026-07-15
0.3.5  2026-06-10
0.3.4  2026-04-10
0.3.3  2025-12-19
0.3.2  2025-12-07
0.3.1  2024-12-07
0.3.0  2024-12-05
0.2.2  2024-04-27
```

Five releases in the last eight months → **actively maintained**, with releases
even after r2 was written. `asusctl`'s `rog-control-center` also uses
`ksni ^0.3.6` (archive 02, line 265) — so it is a **proven** choice in the ROG
ecosystem.

**`Cargo.toml` (verbatim, relevant parts):**

```toml
[package]
name = "ksni"
version = "0.3.6"
edition = "2021"
rust-version = "1.80"
license = "Unlicense"

[features]
default = ["tokio"]
blocking = []
node = []
tokio = ["dep:tokio", "zbus/tokio"]
async-io = ["dep:async-io", "dep:async-lock", "dep:async-executor",
            "dep:futures-lite", "dep:futures-channel", "dep:task-local",
            "zbus/async-io"]

[dependencies]
pastey = "0.2"
futures-util = "0.3"
zbus = { version = "5", default-features = false }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["rt", "macros"], optional = true }
```

**Important:** `zbus 5` — if `gud` already uses `zbus`, **no new heavy
dependency arrives**, and there is **no** GTK/GLib/libappindicator at all. At the
top of `compat.rs`:

```rust
#[cfg(all(not(feature = "async-io"), not(feature = "tokio")))]
compile_error!(r#"Either "tokio" (default) or "async-io" must be enabled."#);

#[cfg(all(feature = "async-io", feature = "tokio"))]
compile_error!(r#"Features "tokio" and "async-io" cannot be enabled at the same time."#);
```

→ The two runtimes **cannot** be enabled at the same time. If `gud` is tokio, use
`default`; if it is smol/async-std, use
`default-features = false, features = ["async-io"]`.

**The `Tray` trait (verbatim signatures, `src/lib.rs`):**

```rust
pub trait Tray: Sized + Send + 'static {
    fn id(&self) -> String;                                   // required
    fn activate(&mut self, _x: i32, _y: i32) {}
    fn secondary_activate(&mut self, _x: i32, _y: i32) {}
    fn scroll(&mut self, _delta: i32, _orientation: Orientation) {}
    fn category(&self) -> Category { /* ApplicationStatus */ }
    fn title(&self) -> String { ... }
    fn status(&self) -> Status { ... }
    fn window_id(&self) -> i32 { ... }
    fn icon_theme_path(&self) -> String { ... }
    fn icon_name(&self) -> String { ... }
    fn icon_pixmap(&self) -> Vec<Icon> { ... }
    fn overlay_icon_name(&self) -> String { ... }
    fn overlay_icon_pixmap(&self) -> Vec<Icon> { ... }
    fn attention_icon_name(&self) -> String { ... }
    fn attention_icon_pixmap(&self) -> Vec<Icon> { ... }
    fn attention_movie_name(&self) -> String { ... }
    fn tool_tip(&self) -> ToolTip { ... }
    fn text_direction(&self) -> TextDirection { ... }
    fn menu(&self) -> Vec<MenuItem<Self>> { ... }
    fn menu_about_to_show(&mut self) { ... }
    fn watcher_online(&self) {}
    fn watcher_offline(&self, reason: OfflineReason) -> bool { true }
}
```

**Two callbacks worth their weight in gold for us** — `watcher_online` /
`watcher_offline`. The doc comment, verbatim:

```rust
/// Why is the tray offline
#[derive(Debug)]
#[non_exhaustive]
pub enum OfflineReason {
    /// The [StatusNotifierWatcher] just go offline with no reason nor any error
    ///
    /// # What could cause this?
    /// - User restarted the shell in GNOME on Xorg
    ///   - In this case, the watcher will back online quickly
    /// - User disabled the tray plugin in their desktop environment
    ///   - The watcher will back, or never
    ///   - Consider setting a fallback tray
    No,
    ...
}
```

→ If a GNOME user removes the extension, `watcher_offline` is called; you can
return `false` and shut the service down, or return `true` and wait for the icon
to reappear if the extension comes back. **`gud` does not crash.**

**Error types (verbatim):**

```rust
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// D-Bus connection error
    Dbus(zbus::Error),
    /// Failed to register to the StatusNotifierWatcher
    /// Current desktop environment does not support the StatusNotifierItem specification or the
    /// plugin that adds support is not running.
    Watcher(zbus::fdo::Error),
    /// The tray was successfully created but can not be displayed due to no StatusNotifierHost exists
    WontShow,
}
```

**Setup API (verbatim):**

```rust
pub trait TrayMethods: Tray + private::Sealed {
    async fn spawn(self) -> Result<Handle<Self>, Error>;
    fn disable_dbus_name(self, disable: bool) -> TrayServiceBuilder<Self>;
    fn assume_sni_available(self, assume_available: bool) -> TrayServiceBuilder<Self>;
}
```

The `assume_sni_available(true)` doc, verbatim:

> When `true`, `Error::Watcher(ServiceUnknown("The name org.kde.StatusNotifierWatcher was
> not provided by any .service files"))` (message may vary by D-Bus implementation) and
> `Error::WontShow` are treated as "soft errors": they are routed to `Tray::watcher_offline`
> instead of causing `spawn()` to return immediately.
> Useful when your application may start before the desktop environment is fully initialized,
> but it also means the tray may never appear if SNI support is truly absent.
> **Use with caution.**

**The right usage for GU606AX:** `assume_sni_available(false)` (the default). If
`spawn()` returns an error it means the extension is missing on GNOME → `gud`
**writes one line to the log and carries on without a tray**. If we set it to
`true` we would wait forever on GNOME for nothing.

**Skeleton code (adapted to GU606AX, `ksni` 0.3.6 API):**

```rust
use ksni::{menu::*, Category, Icon, Status, ToolTip, Tray, TrayMethods, OfflineReason};

struct GuTray {
    profile: String,      // "quiet" | "balanced" | "performance"
    watt: Option<u32>,
    temp_c: Option<u32>,
}

impl Tray for GuTray {
    fn id(&self) -> String { "gu606ax".into() }

    fn title(&self) -> String { "GU606AX Control".into() }

    // Active is required for it to show DIRECTLY in the panel (see calculateEffectiveStatus)
    fn status(&self) -> Status { Status::Active }

    // "The item describes the state and control of a particular hardware"
    fn category(&self) -> Category { Category::Hardware }

    fn icon_name(&self) -> String {
        match self.profile.as_str() {
            "quiet"       => "battery-profile-powersave-symbolic",
            "balanced"    => "speedometer-symbolic",
            "performance" => "battery-profile-performance-symbolic",
            _             => "computer-symbolic",
        }.into()
    }

    // Visible on KDE; on GNOME it is NEVER requested because the extension
    // stripped the ToolTip property out of the XML -> free, but do not make it
    // the only source of information.
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
            title: format!("GU606AX — {}", self.profile),
            description: match (self.watt, self.temp_c) {
                (Some(w), Some(t)) => format!("{w} W · {t} °C"),
                _ => String::new(),
            },
        }
    }

    // On KDE the left click lands here (no ItemIsMenu = false).
    // On GNOME the DOUBLE click lands here.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = std::process::Command::new("gu").arg("gui").spawn();
    }

    // Middle click on both desktops.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        // profile cycle: quiet -> balanced -> performance -> quiet
    }

    fn scroll(&mut self, delta: i32, orientation: ksni::Orientation) {
        if orientation == ksni::Orientation::Vertical {
            // delta > 0 => one profile up
            let _ = delta;
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem { label: "Open window".into(),
                activate: Box::new(|t: &mut Self| t.activate(0, 0)), ..Default::default() }.into(),
            MenuItem::Separator,
            RadioGroup {
                selected: match self.profile.as_str() { "quiet" => 0, "balanced" => 1, _ => 2 },
                select: Box::new(|_t: &mut Self, _i| { /* D-Bus call into gud */ }),
                options: vec![
                    RadioItem { label: "Quiet".into(),    ..Default::default() },
                    RadioItem { label: "Balanced".into(), ..Default::default() },
                    RadioItem { label: "Turbo".into(),    ..Default::default() },
                ],
            }.into(),
        ]
    }

    fn watcher_offline(&self, reason: OfflineReason) -> bool {
        log::info!("SNI watcher offline ({reason:?}) — tray icon hidden, gud keeps running");
        true   // if the watcher comes back, bring the icon back
    }
}

// from inside gud:
match GuTray { profile: "balanced".into(), watt: None, temp_c: None }.spawn().await {
    Ok(handle) => { /* handle.update(|t| t.profile = new_value).await; */ }
    Err(e)     => log::info!("could not set up the tray icon ({e}); no SNI on this desktop — normal"),
}
```

**Flatpak/sandbox note (not needed today, but worth writing down):** by default
`spawn()` takes a well-known D-Bus name of the form `StatusNotifierItem-PID-ID`.
In a sandbox this fails; `disable_dbus_name(true)` is required
(`spawn_without_dbus_name()` has been **deprecated** since 0.3.4).

### 2.2 Python/GTK4: `AyatanaAppIndicator3` — **not recommended**

`[MEASUREMENT 2026-07-31]`:

```
$ python3 -c "import gi; gi.require_version('AyatanaAppIndicator3','0.1')"
Namespace AyatanaAppIndicator3 not available
$ python3 -c "import gi; gi.require_version('AppIndicator3','0.1')"
Namespace AppIndicator3 not available
$ python3 -c "import gi; gi.require_version('DbusmenuGtk3','0.4')"   # OK
$ pacman -Q libayatana-appindicator
hata: 'libayatana-appindicator' paketi bulunamadı
$ ls /usr/lib/girepository-1.0/ | grep -iE "ayatana|appind|dbusmenu"
Dbusmenu-0.4.typelib
DbusmenuGtk3-0.4.typelib
```

So it is **not installed**. The Arch package name is `libayatana-appindicator`
(`extra`, 0.6.0-1, updated 2026-06-20). The files it provides (archlinux.org
files API):

```
usr/lib/girepository-1.0/AyatanaAppIndicator3-0.1.typelib
usr/lib/libayatana-appindicator3.so
```

**Its dependencies (archlinux.org package API, verbatim):**

```
['glib2', 'glibc', 'gtk3', 'libayatana-indicator', 'libdbusmenu-glib', 'libdbusmenu-gtk3', 'libgcc']
```

→ **`gtk3` is in there.** Adding `AyatanaAppIndicator3` to a GTK4/libadwaita GUI
**loads a second toolkit into the process** (GTK3 + GTK4 in the same address
space). That is not merely "heavy", it also means:

- GTK3 and GTK4 use different icon/theme/scale pipelines → inconsistency under
  HiDPI and in dark themes;
- the `AppIndicator` menu wants a **`Gtk.Menu`** (a GTK3 object), and `Gtk.Menu`
  **does not exist** in GTK4 (it was replaced by `GMenuModel`/`Gtk.PopoverMenu`)
  → you would have to **convert the menu by hand** from the GTK4-side model into
  a GTK3 object;
- GTK3+GTK4 in the same process, both calling `gtk_init`, is officially
  unsupported.

**A third option — hand-written SNI (no dependencies):** publish
`org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` via
`Gio.DBusConnection.register_object`. GTK4 stays pure, but writing the
`dbusmenu` protocol by hand is roughly 300 lines (the assessment in archive 06
§7.6 still holds).

**Decision:** do **not** add a tray to the Python side at all.

### 2.3 Does a separate "tray helper" process make sense?

**No, it is unnecessary.** Rationale:

- `ksni`'s entire weight is `zbus` + `serde` + `futures-util`; `gud` already
  carries those. A separate process = a separate D-Bus connection, a separate
  systemd unit, a separate lifecycle, and a second IPC layer between `gud` and
  the helper.
- The radio button inside `Tray::menu()` has to be **correct at that instant**;
  inside `gud` this is free, in a separate process it means managing D-Bus
  subscriptions.
- `ksni` is updated from `gud`'s event loop through `Handle<T>` with a
  `handle.update(|t| ...)` call — one line while you are inside the process.

**The one exception (INFERENCE):** if the decision is made to package the GUI as
a Flatpak, the tray inside the sandbox requires `disable_dbus_name(true)`; since
`gud` is outside the sandbox, that problem **never arises** — so keeping it
inside `gud` is the right call for the Flatpak scenario too.

---

## 3. Notifications — `org.freedesktop.Notifications`

### 3.1 Two servers, side by side

**GNOME** `[MEASUREMENT 2026-07-31]`:

```
$ busctl --user list | grep -i notif
org.freedesktop.Notifications                 51368 gjs             boogie :1.126  user@1000.service
org.gnome.Shell.Notifications                 51368 gjs             boogie :1.126  user@1000.service
org.gtk.Notifications                         51278 gnome-shell     boogie :1.117  user@1000.service

$ busctl --user introspect org.freedesktop.Notifications /org/freedesktop/Notifications
NAME                                TYPE      SIGNATURE     RESULT/VALUE FLAGS
org.freedesktop.Notifications       interface -             -            -
.CloseNotification                  method    u             -            -
.GetCapabilities                    method    -             as           -
.GetServerInformation               method    -             ssss         -
.Notify                             method    susssasa{sv}i u            -
.ActionInvoked                      signal    us            -            -
.ActivationToken                    signal    us            -            -
.NotificationClosed                 signal    uu            -            -

$ busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
      org.freedesktop.Notifications GetCapabilities
as 6 "actions" "body" "body-markup" "icon-static" "persistence" "sound"

$ busctl --user call ... GetServerInformation
ssss "gnome-shell" "GNOME" "50.3" "1.2"
```

**KDE** `[SOURCE]` `plasma-workspace/libnotificationmanager/server_p.cpp`, verbatim:

```cpp
QStringList ServerPrivate::GetCapabilities() const
{
    // should this be configurable somehow so the UI can tell what it implements?
    return QStringList{QStringLiteral("body"),
                       QStringLiteral("body-hyperlinks"),
                       QStringLiteral("body-markup"),
                       QStringLiteral("body-images"),
                       QStringLiteral("icon-static"),
                       QStringLiteral("actions"),
                       QStringLiteral("persistence"),
                       QStringLiteral("inline-reply"),
                       QStringLiteral("sound"),
                       QStringLiteral("x-kde-urls"),
                       QStringLiteral("x-kde-origin-name"),
                       QStringLiteral("x-kde-display-appname"),

                       QStringLiteral("inhibitions")};
}

QString ServerPrivate::GetServerInformation(QString &vendor, QString &version, QString &specVersion) const
{
    vendor = QStringLiteral("KDE");
    version = QLatin1String(PROJECT_VERSION);
    specVersion = QStringLiteral("1.2");
    return QStringLiteral("Plasma");
}
```

The capabilities **disabled** on the GNOME side `[MEASUREMENT]`
(`gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/notificationDaemon.js`),
verbatim — the comment lines are **like that in the source**:

```js
    GetCapabilities() {
        return [
            'actions',
            // 'action-icons',
            'body',
            // 'body-hyperlinks',
            // 'body-images',
            'body-markup',
            // 'icon-multi',
            'icon-static',
            'persistence',
            'sound',
        ];
    }
```

**Common denominator:** `actions`, `body`, `body-markup`, `icon-static`,
`persistence`, `sound`. Rely on those. `body-hyperlinks`/`body-images`/
`action-icons` are **KDE-only**.

### 3.2 `Notify` — the signature and the behavior at each end

```
Notify(
  s   app_name,
  u   replaces_id,
  s   app_icon,
  s   summary,
  s   body,
  as  actions,        // ["id1","Label 1","id2","Label 2", ...]
  a{sv} hints,
  i   expire_timeout  // ms; -1 = let the server decide, 0 = never expire
) -> u  id
```

**Full command example (identical on both desktops):**

```fish
busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
  org.freedesktop.Notifications Notify \
  susssasa{sv}i \
  "gu" 0 "speedometer-symbolic" "Balanced mode" "45 W · fan auto" \
  0 \
  4 \
    "transient"                     b true \
    "urgency"                       y 1 \
    "desktop-entry"                 s "gu606ax" \
    "x-kde-user-action-feedback"    b true \
  2000
```

The `gdbus` form (writing the hint types is easier there):

```fish
gdbus call --session \
  --dest org.freedesktop.Notifications \
  --object-path /org/freedesktop/Notifications \
  --method org.freedesktop.Notifications.Notify \
  "gu" 0 "speedometer-symbolic" "Balanced mode" "45 W · fan auto" \
  "[]" \
  "{'transient': <true>, 'urgency': <byte 1>, 'desktop-entry': <'gu606ax'>, 'x-kde-user-action-feedback': <true>}" \
  2000
```

### 3.3 `replaces_id` — a behavioral difference

**GNOME** `[MEASUREMENT/SOURCE]` `notificationDaemon.js`, verbatim:

```js
    NotifyAsync(params, invocation) {
        let [appName, replacesId, appIcon, summary, body, actions, hints, timeout_] = params;
        ...
        let source, notification;
        if (replacesId !== 0 && this._notifications.has(replacesId)) {
            notification = this._notifications.get(replacesId);
            source = notification.source;
            id = replacesId;
        } else {
            ...
            id = this._nextNotificationId++;
            ...
        }
```

→ `replaces_id` only works **while the notification is still alive**. If you pass
`transient: true`, the object is destroyed once the banner fades (a
`NotificationClosed` signal arrives) and the next `Notify(replaces_id=old)` gets
**a new id**. That is not a problem for us — we want a new banner anyway; but
**do not forget to reset `replaces_id` when `NotificationClosed` arrives**, or
your "same id, different notification" logic will drift.

**KDE** `[SOURCE]` `server_p.cpp`:

```cpp
    const bool wasReplaced = replaces_id > 0;
    uint notificationId = 0;
    if (wasReplaced) {
        notificationId = replaces_id;
    } else { ... }
```

On KDE `replaces_id` is **accepted unconditionally** — that id is used even if it
is not in the registry.

### 3.4 **PITFALL — KDE's one-second duplicate notification rejection**

`[SOURCE]` `server_p.cpp`, verbatim:

```cpp
    // If multiple identical notifications are sent in quick succession, refuse the request
    if (m_lastNotification.applicationName() == notification.applicationName() && m_lastNotification.summary() == notification.summary()
        && m_lastNotification.body() == notification.body() && m_lastNotification.desktopEntry() == notification.desktopEntry()
        && m_lastNotification.eventId() == notification.eventId() && m_lastNotification.actionNames() == notification.actionNames()
        && m_lastNotification.icon() == notification.icon() && m_lastNotification.urls() == notification.urls()
        && m_lastNotification.created().msecsTo(notification.created()) < 1000) {
        qCDebug(NOTIFICATIONMANAGER) << "Discarding excess notification creation request";

        sendErrorReply(QStringLiteral("org.freedesktop.Notifications.Error.ExcessNotificationGeneration"),
                       QStringLiteral("Created too many similar notifications in quick succession"));
        return 0;
    }
```

**This hits us directly.** Scenario: the user taps the ROG key rapidly, taking
the profile `balanced → performance → balanced`. The third notification is
**byte-for-byte identical** to the first (same summary, body, icon) and less than
1 s has passed → a **D-Bus error reply** comes back and the id is 0.

Careful: this check runs **even if** `replaces_id` was supplied — the comparison
looks at the content, not the id.

**Consequences:**

1. The error from the `Notify` call **must be swallowed** —
   `ExcessNotificationGeneration` is not a failure, it is a normal situation. It
   arrives as `Err(...)` in `notify-rust` and as `GDBusError` in `Gio`. `gud`
   should **not even log it** (or should log it at `debug` level).
2. Putting **a varying field** in the body (e.g. the instantaneous watt value or
   the seconds) bypasses the check — but that is a dirty trick; **the right
   answer is to swallow the error.**
3. GNOME has **no** such check — every `Notify` goes through.

### 3.5 `expire_timeout` — GNOME ignores it, KDE honors it

**GNOME:** in the `NotifyAsync` signature the variable name is **`timeout_`** —
the underscore is the JS marker for "unused". It is never read anywhere in the
source. The banner duration is fixed `[MEASUREMENT]` `messageTray.js`:

```js
const NOTIFICATION_TIMEOUT = 4000;
const HIDE_TIMEOUT = 200;
const LONGER_HIDE_TIMEOUT = 600;
const MAX_NOTIFICATIONS_IN_QUEUE = 3;
const MAX_NOTIFICATIONS_PER_SOURCE = 10;
```

**KDE** `[SOURCE]` `applets/notifications/NotificationPopup.qml`:

```qml
    property int modelTimeout
    property int dismissTimeout
    property int defaultTimeout: 5000
    readonly property int effectiveTimeout: {
        if (modelTimeout === -1) {
            return defaultTimeout;
        }
        if (dismissTimeout) {
            return dismissTimeout;
        }
        return modelTimeout;
    }
```

and `applets/notifications/global/Globals.qml`:

```qml
            modelTimeout: timeout
            // Increase default timeout for notifications with a URL so you have enough time
            defaultTimeout: globals.notificationSettings.popupTimeout + (urls && urls.length > 0 ? 5000 : 0)
```

→ On KDE `expire_timeout` **is the popup duration directly**; if you pass `-1` it
falls back to the user-configured `popupTimeout`.

On KDE, `urgency = 2 (Critical)` also **zeroes out the timeout**
(`notification.cpp`, verbatim):

```cpp
void Notification::Private::setUrgency(Notifications::Urgency urgency)
{
    this->urgency = urgency;

    // Critical notifications must not time out
    // TODO should we really imply this here and not on the view side?
    // are there usecases for critical but can expire?
    // "critical updates available"?
    if (urgency == Notifications::CriticalUrgency) {
        timeout = 0;
    }
}
```

→ **`urgency = critical` produces a notification on KDE that never fades.**
**Never** use `critical` for a profile change. Use it only for genuine warnings
(e.g. "the fan curve could not be applied, fell back to safety mode").

### 3.6 Hints — which hint does what on which desktop

**The hints KDE reads** `[SOURCE]` `notification.cpp::processFdoHints`,
verbatim:

```cpp
void Notification::Private::processFdoHints(const QVariantMap &hints)
{
    auto end = hints.end();

    notifyRcName = hints.value(QStringLiteral("x-kde-appname")).toString();
    setDesktopEntry(hints.value(QStringLiteral("desktop-entry")).toString());

    const QString applicationDisplayName = hints.value(QStringLiteral("x-kde-display-appname")).toString();
    if (!applicationDisplayName.isEmpty()) {
        applicationName = applicationDisplayName;
    }

    originName = hints.value(QStringLiteral("x-kde-origin-name")).toString();
    eventId = hints.value(QStringLiteral("x-kde-eventId")).toString();

    bool ok;
    const int urgency = hints.value(QStringLiteral("urgency")).toInt(&ok); // DBus type is actually "byte"
    if (ok) {
        switch (urgency) {
        case 0: setUrgency(Notifications::LowUrgency); break;
        case 1: setUrgency(Notifications::NormalUrgency); break;
        case 2: setUrgency(Notifications::CriticalUrgency); break;
        }
    }

    resident = hints.value(QStringLiteral("resident")).toBool();
    transient = hints.value(QStringLiteral("transient")).toBool();

    userActionFeedback = hints.value(QStringLiteral("x-kde-user-action-feedback")).toBool();
    if (userActionFeedback) {
        // A confirmation of an explicit user interaction is assumed to have been seen by the user.
        read = true;
    }

    urls = QUrl::fromStringList(hints.value(QStringLiteral("x-kde-urls")).toStringList());
    replyPlaceholderText     = hints.value(QStringLiteral("x-kde-reply-placeholder-text")).toString();
    replySubmitButtonText    = hints.value(QStringLiteral("x-kde-reply-submit-button-text")).toString();
    replySubmitButtonIconName= hints.value(QStringLiteral("x-kde-reply-submit-button-icon-name")).toString();
    category = hints.value(QStringLiteral("category")).toString();
    ...
}
```

**The hints GNOME reads** `[MEASUREMENT]` `notificationDaemon.js`:

```js
        hints = {urgency: Urgency.NORMAL, ...hints};
        ...
        notification.resident = !!hints.resident;
        // 'transient' is a reserved keyword in JS, so we have to retrieve the value
        // of the 'transient' hint with hints['transient'] rather than hints.transient
        notification.isTransient = !!hints['transient'];

        const privacyScope = hints['x-gnome-privacy-scope'] || 'user';
        notification.privacyScope = privacyScope === 'system'
            ? MessageTray.PrivacyScope.SYSTEM
            : MessageTray.PrivacyScope.USER;
```

plus `desktop-entry`, `image-data`/`image-path`/`image_data`/`icon_data`,
`sound-file`, `sound-name`, `x-shell-sender`, `x-shell-sender-pid`.

| hint | GNOME 50 | KDE Plasma 6 |
|---|---|---|
| `urgency` (y) | 0/1/2 → LOW/NORMAL/CRITICAL | same; **CRITICAL → timeout=0 (never fades)** |
| `transient` (b) | does not enter the history | does not enter the history |
| `resident` (b) | supported | supported |
| `desktop-entry` (s) | application mapping + icon | application mapping + `plasmanotifyrc` group |
| `category` (s) | not read | read |
| `sound-file` / `sound-name` | supported | supported (spec) |
| `x-kde-user-action-feedback` (b) | **ignored** | **bypasses the DND filter, marked as read** |
| `x-kde-origin-name` (s) | ignored | second-line heading |
| `x-kde-display-appname` (s) | ignored | changes the displayed application name |
| `x-gnome-privacy-scope` (s) | `user`/`system` | ignored |
| `x-kde-urls` (as) | ignored | clickable file/URL list |

**Unknown hints are silently ignored on both sides** → **always send all of
them**, no desktop detection needed.

### 3.7 **KDE's Do Not Disturb mode and `x-kde-user-action-feedback`**

`[SOURCE]` `libnotificationmanager/notificationfilterproxymodel.cpp`, verbatim:

```cpp
bool NotificationFilterProxyModel::filterAcceptsRow(int source_row, const QModelIndex &source_parent) const
{
    ...
    bool ignoreBlacklist = m_ignoreBlacklistDuringInhibition && sourceIdx.data(Notifications::WasAddedDuringInhibitionRole).toBool();

    // Blacklist takes precedence over whitelist, i.e. when in doubt don't show
    if (!m_blacklistedDesktopEntries.isEmpty() && !ignoreBlacklist) { ... return false; }
    if (!m_blacklistedNotifyRcNames.isEmpty() && !ignoreBlacklist) { ... return false; }
    if (!m_whitelistedDesktopEntries.isEmpty()) { ... return true; }
    if (!m_whitelistedNotifyRcNames.isEmpty()) { ... return true; }

    const bool userActionFeedback = sourceIdx.data(Notifications::UserActionFeedbackRole).toBool();
    if (userActionFeedback) {
        return true;                      // <-- BYPASSES DND and the urgency filter
    }

    bool ok;
    const auto urgency = static_cast<Notifications::Urgency>(sourceIdx.data(Notifications::UrgencyRole).toInt(&ok));
    if (ok) {
        if (!m_urgencies.testFlag(urgency) && !ignoreBlacklist) {
            return false;
        }
    }

    // Normal Do Not Disturb filtering
    if (!m_showAddedDuringInhibition) {
        // Show critical notifications even in Do Not Disturb
        if (!m_urgencies.testFlag(urgency) && sourceIdx.data(Notifications::WasAddedDuringInhibitionRole).toBool()) {
            return false;
        }
    }
    return true;
}
```

**This is exactly the special path KDE built for our situation.** A "the user
pressed a key, tell them what happened" notification is shown even in Do Not
Disturb mode and is not counted as unread in the history.

KDE's default configuration carries the same idea `[SOURCE]`
`libnotificationmanager/plasmanotifyrc`, verbatim:

```ini
# Screenshot notifications are explicit user interactions, always show them
[Applications][org.kde.spectacle]
ShowPopupsInDndMode=true

# Power notifications are urgent enough to avoid e.g. the device turning off mid-presentation.
[Applications][org.kde.powerdevil]
ShowPopupsInDndMode=true

# Defaults for media players so their track change notifications don't accumulate in the history
[Applications][vlc]
ShowInHistory=false

# Klipper notifications might contain sensitive information
[Applications][org.kde.klipper]
ShowInHistory=false

# DrKonqi creates a tray icon, no point in being in history
[Applications][org.kde.drkonqi]
ShowInHistory=false

# Non-configurable applications don't deserve to be in history by default
[Applications][@other]
ShowInHistory=false
# Badges wouldn't work anyway
ShowBadges=false

# Keep inhibition summary out of history.
[Services][libnotificationmanager]
ShowInHistory=false
```

**Note:** `[Applications][@other] ShowInHistory=false` → notifications from
unrecognized applications (those without a `.notifyrc` entry) **do not enter the
history by default**. So on KDE our notifications do not pollute the history on
their own. If we want, we can also ship a `~/.config/plasmanotifyrc` snippet
suggesting `ShowPopupsInDndMode=true` for `gu606ax` — but
`x-kde-user-action-feedback` already does the same job from code, so **there is
no need to touch the configuration file.**

**KDE's DND settings** `[SOURCE]` `libnotificationmanager/kcfg/donotdisturbsettings.kcfg`:

```xml
<kcfg ...>
    <kcfgfile name="plasmanotifyrc" />
    <group name="DoNotDisturb">
        <entry name="Until" type="DateTime"><default></default></entry>
        <entry name="WhenScreensMirrored" type="Bool"><default>true</default></entry>
        <entry name="WhenScreenSharing"  type="Bool"><default>true</default></entry>
        <entry name="WhenFullscreen"     type="Bool"><default>true</default></entry>
        <entry name="NotificationSoundsMuted" type="Bool"><default>false</default></entry>
    </group>
</kcfg>
```

→ **On KDE a fullscreen application (a game!) turns DND on by default.** If we
want the user to see a notification when they press the ROG key while gaming,
`x-kde-user-action-feedback` is **mandatory**.

**GNOME's DND** `[MEASUREMENT]`:

```
$ gsettings get org.gnome.desktop.notifications show-banners
true
$ gsettings list-keys org.gnome.desktop.notifications
application-children
show-banners
show-in-lock-screen
$ gsettings list-keys org.gnome.desktop.notifications.application
application-id
details-in-lock-screen
enable
enable-sound-alerts
force-expanded
show-banners
show-in-lock-screen
```

On GNOME, when `show-banners=false` (Do Not Disturb), **no hint saves you** —
`messageTray.js` `_updateState()` looks directly at `show-banners`. With DND on
in GNOME the user gets no visual feedback at all. **This is another reason to use
the OSD on KDE.**

### 3.8 Action buttons (`actions`)

Both support them (`GetCapabilities` → `actions`). The contract is the same: the
`actions` array is `[id, label, id, label, ...]`; the `"default"` id is special
("when the notification itself is clicked"). When the user clicks, an
`ActionInvoked(u id, s action_key)` signal arrives.

**GNOME** `[MEASUREMENT]` `notificationDaemon.js`:

```js
        if (actions.length) {
            for (let i = 0; i < actions.length - 1; i += 2) {
                const [actionId, label] = [actions[i], actions[i + 1]];
                if (actionId === 'default') {
                    hasDefaultAction = true;
                } else {
                    notification.addAction(label, () => {
                        this._emitActivationToken(source, id);
                        this._emitActionInvoked(id, actionId);
                    });
                }
            }
        }
```

**Difference:** the `action-icons` capability is **disabled** on GNOME (commented
out) and is **not** in KDE's list either → **do not rely on either side**
interpreting the action id as an icon name; use plain-text labels.

**Recommendation:** do **not** use action buttons in the profile change
notification. The banner stays for 4-5 seconds; the user has already pressed the
key. An action button only makes sense on an error notification ("Details" →
open the GUI).

### 3.9 The Rust client: `notify-rust`

`[SOURCE 2026-07-31]` crates.io:

```
newest_version: 4.18.0   (2026-06-16)
4.17.0  2026-05-04
4.16.1  2026-04-29
4.16.0  2026-04-19
4.15.0  2026-04-14
4.14.0  2026-04-06
repository: https://github.com/hoodie/notify-rust
```

The `Hint` enum (verbatim, `src/hints.rs`):

```rust
pub enum Hint {
    ActionIcons(bool),
    Category(String),
    DesktopEntry(String),
    #[cfg(all(feature = "images_no_default_features", unix, not(target_os = "macos")))]
    ImageData(Image),
    ImagePath(String),
    Resident(bool),
    SoundFile(String),
    SoundName(String),
    SuppressSound(bool),
    Transient(bool),
    X(i32),
    Y(i32),
    Urgency(Urgency),
    /// If you want to pass something entirely different.
    Custom(String, String),
    /// A custom numerical (integer) hint
    CustomInt(String, i32),
    Invalid
}
```

**How to send `x-kde-user-action-feedback`:** `Hint::Custom` sends a **string**,
`CustomInt` sends an **i32**. On the KDE side the read is done with
`QVariant::toBool()`. Qt's `QString → bool` conversion treats the empty string,
`"0"` and a case-insensitive `"false"` as `false` and everything else as `true`;
`int → bool` treats any non-zero value as `true`. →
**`Hint::CustomInt("x-kde-user-action-feedback".into(), 1)`** is the safest
(`INFERENCE` — not verified on KDE; the definitively correct route is to send a
real `b`-typed variant via `zbus`).

```rust
use notify_rust::{Hint, Notification, Timeout, Urgency};

let handle = Notification::new()
    .appname("gu")
    .summary("Balanced mode")
    .body("45 W · fan auto")
    .icon("speedometer-symbolic")
    .hint(Hint::DesktopEntry("gu606ax".into()))
    .hint(Hint::Transient(true))
    .hint(Hint::Urgency(Urgency::Normal))
    .hint(Hint::CustomInt("x-kde-user-action-feedback".into(), 1))
    .timeout(Timeout::Milliseconds(2000))   // KDE honors it, GNOME ignores it
    .show();                                 // -> Result<NotificationHandle, Error>

// On KDE the ExcessNotificationGeneration error is NORMAL, swallow it:
match handle {
    Ok(h)  => { /* store h.id(), change it with h.update() */ }
    Err(e) => log::debug!("notification could not be sent (ignored): {e}"),
}
```

`NotificationHandle::update()` manages `replaces_id` automatically.

---

## 4. OSD — here the two desktops are diametrically opposed

### 4.1 GNOME: `org.gnome.Shell.ShowOSD` is **closed to you** — confirmed

`[MEASUREMENT 2026-07-31]` — **tested live**:

```
$ busctl --user call org.gnome.Shell /org/gnome/Shell org.gnome.Shell ShowOSD 'a{sv}' 2 \
      label s "gu test" level d 0.5
Call failed: Access denied
```

The interface is there but protected `[MEASUREMENT]`:

```
$ busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
NAME                    TYPE     SIGNATURE RESULT/VALUE FLAGS
.Eval                   method   s         bs           -
.FocusApp               method   s         -            -
.FocusSearch            method   -         -            -
.GrabAccelerator        method   suu       u            -
.GrabAccelerators       method   a(suu)    au           -
.HideMonitorLabels      method   -         -            -
.ScreenTransition       method   -         -            -
.ShowApplications       method   -         -            -
.ShowMonitorLabels      method   a{sv}     -            -
.ShowOSD                method   a{sv}     -            -
.UngrabAccelerator      method   u         b            -
.UngrabAccelerators     method   au        b            -
.Mode                   property s         "user"       emits-change
.OverviewActive         property b         false        emits-change writable
.ShellVersion           property s         "50.3"       emits-change
.AcceleratorActivated   signal   ua{sv}    -            -
.AcceleratorDeactivated signal   ua{sv}    -            -
```

The reason is `gnome-shell/js/ui/shellDBus.js` (deduced in archive 09 §E.4,
confirmed here):

```js
        this._senderChecker = new DBusSenderChecker([
            'org.gnome.Settings',
            'org.gnome.SettingsDaemon.MediaKeys',
            'org.freedesktop.impl.portal.desktop.gnome',
        ]);
```

```js
    async ShowOSDAsync([params], invocation) {
        try {
            await this._senderChecker.checkInvocation(invocation);
        } catch (e) {
            invocation.return_gerror(e);
            return;
        }
        const { connector, label, level, max_level: maxLevel, icon: serializedIcon } = params;
        ...
    }
```

**An additional door that is shut:** `libmutter-18` has no `wlr-layer-shell` and
`gtk4-layer-shell` is not installed (archive 09 measurement) → **you cannot draw
your own OSD window either.**

**The only real path to an OSD on GNOME:** writing your own GNOME Shell
extension. Because an extension runs inside the Shell process,
`Main.osdWindowManager.show(...)` can be called directly and `DBusSenderChecker`
never comes into play. That is **Phase 5+** work (the r2 §10 decision "(d) A real
GNOME OSD — optional Shell extension" is correct and should stay as it is).

### 4.2 KDE: `org.kde.osdService` — **unprotected, open to everyone**

**Service:** `org.kde.plasmashell`
**Path:** `/org/kde/osdService`
**Interface:** `org.kde.osdService`

`[SOURCE]` `plasma-workspace/shell/osd.h`, **verbatim, unabridged**:

```cpp
/*
    SPDX-FileCopyrightText: 2014 Martin Klapetek <mklapetek@kde.org>
    SPDX-License-Identifier: GPL-2.0-or-later
*/

#pragma once

#include <QObject>
#include <QQmlEngine>
#include <QString>
#include <QUrl>

#include <KConfigGroup>
#include <KConfigWatcher>
#include <KSharedConfig>

class QTimer;
class ShellCorona;

class Osd : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.osdService")
public:
    Osd(const KSharedConfig::Ptr &config, ShellCorona *corona);
    ~Osd() override;

public Q_SLOTS:
    void brightnessChanged(int percent);
    void screenBrightnessChanged(int percent, const QString &displayId, const QString &displayLabel, int priority, const QRect &screenRect);
    void keyboardBrightnessChanged(int percent);
    void volumeChanged(int percent);
    void volumeChanged(int percent, int maximumPercent);
    void microphoneVolumeChanged(int percent);
    void mediaPlayerVolumeChanged(int percent, const QString &playerName, const QString &playerIconName);
    void kbdLayoutChanged(const QString &layoutName);
    void virtualDesktopChanged(const QString &currentVirtualDesktopName);
    void touchpadEnabledChanged(bool touchpadEnabled);
    void wifiEnabledChanged(bool wifiEnabled);
    void bluetoothEnabledChanged(bool bluetoothEnabled);
    void wwanEnabledChanged(bool wwanEnabled);
    void virtualKeyboardEnabledChanged(bool virtualKeyboardEnabled);
    void powerManagementInhibitedChanged(bool inhibited);
    void powerProfileChanged(const QString &profile);
    void showText(const QString &icon, const QString &text);
    void hide();

Q_SIGNALS:
    void osdProgress(const QString &icon, const int percent, const int maximumPercent, const QString &additionalText);
    void osdText(const QString &icon, const QString &text);

private:
    bool init();

    void showProgress(const QString &icon, const int percent, const int maximumPercent, const QString &additionalText = QString(), bool showOnMobile = true);
    void showOsd();

    ShellCorona *const m_corona;
    std::shared_ptr<QQmlEngine> m_engine;
    std::unique_ptr<QObject> m_osdObject = nullptr;
    QTimer *m_osdTimer = nullptr;
    int m_timeout = 0;

    KConfigGroup m_osdConfigGroup;
    KConfigWatcher::Ptr m_configWatcher;

    struct ScreenBrightnessInfo {
        QString id;
        QString label;
        QRect screenRect;
        int priority;
        int percent;
    };
    QMap<QString, ScreenBrightnessInfo> m_screenBrightnessInfo;
};
```

**CRITICAL — there is no authorization** `[SOURCE]` `shell/osd.cpp`:

```cpp
Osd::Osd(const KSharedConfig::Ptr &config, ShellCorona *corona)
    : QObject(corona)
    , m_corona(corona)
    , m_engine(PlasmaQuick::globalEngine())
    , m_osdConfigGroup(config, u"OSD"_s)
    , m_configWatcher(KConfigWatcher::create(config))
{
    QDBusConnection::sessionBus().registerObject(u"/org/kde/osdService"_s, this, QDBusConnection::ExportAllSlots | QDBusConnection::ExportAllSignals);
}
```

`ExportAllSlots | ExportAllSignals` and **no sender check at all** — not even
`QDBusContext` is used, no polkit, no allow-list.
**Any client with access to the session bus can call `showText`.**

The body of `showText` (verbatim):

```cpp
void Osd::showText(const QString &icon, const QString &text)
{
    if (!init()) {
        return;
    }

    m_osdObject->setProperty("showingProgress", false);
    m_osdObject->setProperty("osdValue", text);
    m_osdObject->setProperty("icon", icon);

    Q_EMIT osdText(icon, text);
    showOsd();
}
```

**The one gate is `init()`** (verbatim):

```cpp
bool Osd::init()
{
    if (!m_osdConfigGroup.readEntry("Enabled", true)) {
        return false;
    }
    ...
}
```

→ If the user has written `[OSD] Enabled=false` in `~/.config/plasmashellrc`, the
OSD is never shown and **the call is silently swallowed** (no error is returned).
So a successful return from `showText` does **not** mean "the user saw it". Do
not use it as a health check.

```ini
# ~/.config/plasmashellrc
[OSD]
Enabled=true
kbdLayoutChangedEnabled=true
```

```fish
# reading whether the user has turned the OSD off (on KDE):
kreadconfig6 --file plasmashellrc --group OSD --key Enabled --default true
```

### 4.3 **There is NO method called `showPicture`**

The `showPicture` mentioned in the task text has **never existed** in
`org.kde.osdService`. Verified:

- Plasma 6 `master` `shell/osd.h` — absent (full list above).
- Plasma 5 `v5.27.11` `shell/osd.h` `[SOURCE]` — absent:

```cpp
public Q_SLOTS:
    void brightnessChanged(int percent);
    void keyboardBrightnessChanged(int percent);
    void volumeChanged(int percent);
    void volumeChanged(int percent, int maximumPercent);
    void microphoneVolumeChanged(int percent);
    void mediaPlayerVolumeChanged(int percent, const QString &playerName, const QString &playerIconName);
    void kbdLayoutChanged(const QString &layoutName);
    void virtualDesktopChanged(const QString &currentVirtualDesktopName);
    void touchpadEnabledChanged(bool touchpadEnabled);
    void wifiEnabledChanged(bool wifiEnabled);
    void bluetoothEnabledChanged(bool bluetoothEnabled);
    void wwanEnabledChanged(bool wwanEnabled);
    void virtualKeyboardEnabledChanged(bool virtualKeyboardEnabled);
    void showText(const QString &icon, const QString &text);
```

The Plasma 5 → Plasma 6 difference: 6 **added** `powerManagementInhibitedChanged`,
`powerProfileChanged`, `screenBrightnessChanged` and `hide()`; and the
`osdProgress` signal gained a `maximumPercent` argument.

**How to show a picture:** you cannot. The first argument of `showText` is an
**icon name** (freedesktop icon theme) or an absolute file path; it is passed to
the QML `icon` property. `showProgress` is **private** and not exported to
D-Bus — so you cannot call the percentage/bar OSD directly, only through the
ready-made wrappers (`brightnessChanged(i)`, `keyboardBrightnessChanged(i)`,
`volumeChanged(i)`), whose icons are **fixed**.

### 4.4 A ready-made gift: `powerProfileChanged`

`[SOURCE]` `shell/osd.cpp`, verbatim:

```cpp
void Osd::powerProfileChanged(const QString &profile)
{
    QString icon;
    QString name;
    if (profile == u"power-saver") {
        icon = QStringLiteral("battery-profile-powersave");
        name = i18nc("Power profile was changed to power save mode, keep short", "Power Save Mode");
    } else if (profile == u"balanced") {
        icon = QStringLiteral("speedometer");
        name = i18nc("Power profile was changed to balanced mode, keep short", "Balanced Power Mode");
    } else if (profile == u"performance") {
        icon = QStringLiteral("battery-profile-performance");
        name = i18nc("Power profile was changed to performance mode, keep short", "Performance Mode");
    }
    showText(icon, name);
}
```

→ This **accepts the ppd profile names verbatim** (`power-saver` / `balanced` /
`performance`) and produces, **in the user's own language** and with KDE's own
icons, **exactly the same** OSD that powerdevil shows.

If `gud` calls this when it changes the profile on KDE, the experience looks
**native** — the user will not even notice that our application drew something.

**Warning:** if you pass an unknown profile name (like our internal names such as
`quiet`), `icon` and `name` **stay empty** and an empty OSD is drawn. **Always**
map raw `ppt` profile names onto ppd names, or call `showText` with your own
text.

### 4.5 KDE OSD — the full commands

```fish
# Your own text (icon name + text):
gdbus call --session \
  --dest org.kde.plasmashell \
  --object-path /org/kde/osdService \
  --method org.kde.osdService.showText \
  "battery-profile-performance" "Turbo · 80 W"

# The same thing with busctl:
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService showText ss "speedometer" "Balanced"

# KDE's NATIVE power profile OSD (icon+text+translation come from KDE):
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService powerProfileChanged s "performance"

# Keyboard backlight percentage (progress-bar OSD, fixed icon):
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService keyboardBrightnessChanged i 66

# Close the OSD early:
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService hide

# LISTENING to OSD events (be notified when someone else shows an OSD):
gdbus monitor --session --dest org.kde.plasmashell \
  --object-path /org/kde/osdService
# signals: osdText(s icon, s text)  and  osdProgress(s icon, i percent, i maxPercent, s additionalText)
```

A reference use — powerdevil's own call `[SOURCE]`
`powerdevil/daemon/brightnessosdwidget.cpp`, verbatim:

```cpp
namespace BrightnessOSDWidget
{
void show(int percentage, PowerDevil::BrightnessControlType type)
{
    QString method;
    if (type == PowerDevil::BrightnessControlType::Keyboard) {
        method = QLatin1String("keyboardBrightnessChanged");
    } else {
        method = QLatin1String("brightnessChanged");
    }

    QDBusMessage msg = QDBusMessage::createMethodCall(QStringLiteral("org.kde.plasmashell"),
                                                      QStringLiteral("/org/kde/osdService"),
                                                      QStringLiteral("org.kde.osdService"),
                                                      method);

    msg << percentage;

    QDBusConnection::sessionBus().asyncCall(msg);
}
}
```

→ **`asyncCall`** — no reply is awaited. Let us do the same (the `no_reply` flag
in `zbus`, or fire-and-forget without waiting for the reply).

### 4.6 **The clear verdict: the OSD on KDE is far better than anything achievable on GNOME**

The task asked me to say this plainly, so here it is:

> **The experience you get on KDE Plasma 6 with `org.kde.osdService.showText` is
> MUCH better than anything you can get on GNOME with
> `org.freedesktop.Notifications`.** The difference is not aesthetic, it is structural:
>
> 1. **Position and attention.** The OSD appears in the **center** of the screen;
>    on GNOME a notification appears at the top, under the panel, small. For a
>    user who pressed a key and is waiting for feedback, the center of the screen
>    is the right place — and that is exactly what G-Helper does on Windows.
> 2. **No pile-up.** The OSD is **a single object** (`m_osdObject`); successive
>    calls update the same window and the timer is reset with
>    `m_osdTimer->stop(); ... m_osdTimer->start(m_timeout)`. The `replaces_id`
>    juggling, the queue management, the "the same notification stacked up three
>    times" problem **do not exist conceptually.**
> 3. **It does not pollute the history.** An OSD is not a notification; history,
>    badges and unread counters never come into play.
> 4. **It does not care about Do Not Disturb.** The OSD does not pass through the
>    notification filter. It is visible even when a game is fullscreen (the
>    default DND trigger on KDE!).
> 5. **It looks native.** The OSD produced by `powerProfileChanged` is **the
>    same** as powerdevil's own OSD — pixel for pixel.
> 6. **It is free.** No extension, no package, no user action. If `plasmashell`
>    is running, it works.
>
> **None** of this exists on GNOME. The best we can get on GNOME is a `transient`
> notification: 4 seconds, under the panel, invisible under DND.
> **This is an inequality and we must document it** — the honest thing is to tell
> the GNOME user "if you want this experience in full, a Shell extension is
> required".

---

## 5. Proposed shared abstraction

### 5.1 The interface

```rust
/// Inside gu-core; not tied to any desktop.
pub enum FeedbackKind {
    /// Profile changed (ppd name: "power-saver" | "balanced" | "performance")
    ProfileChanged { ppd_name: &'static str, label: String, detail: Option<String> },
    /// General information: icon name + short text
    Info { icon: String, text: String },
    /// Error / warning — on KDE this also goes out as a notification (not an OSD), urgency=critical
    Error { icon: String, summary: String, body: String },
}

pub trait Feedback: Send + Sync {
    fn show(&self, kind: FeedbackKind);
    /// for diagnostics
    fn backend_name(&self) -> &'static str;
}
```

### 5.2 Backend selection — desktop detection

Detection must be done **from the bus, not from an environment variable** (an
environment variable lies: XDG_CURRENT_DESKTOP can be changed by the user, and a
systemd user service may not inherit the environment).

```
Ordered check (at gud startup + again when the session changes):

1. Is org.kde.plasmashell on the bus?                     -> KdeOsdFeedback
   busctl --user list | grep -q '^org.kde.plasmashell '
   (better: org.freedesktop.DBus.NameHasOwner("org.kde.plasmashell"))

2. otherwise -> FdoNotifyFeedback  (everyone, GNOME included)

3. if org.freedesktop.Notifications is missing too -> NullFeedback (log only)
```

When the `org.kde.plasmashell` name ownership changes (the `NameOwnerChanged`
signal), **reselect** the backend — plasmashell can crash, and the user can
switch sessions.

### 5.3 Mapping table

| `FeedbackKind` | KDE backend | GNOME/FDO backend |
|---|---|---|
| `ProfileChanged` (known ppd name) | `osdService.powerProfileChanged(ppd_name)` | `Notify(transient, urgency=1, replaces_id, timeout=2000)` |
| `ProfileChanged` (custom label, e.g. "Turbo 80 W") | `osdService.showText(icon, "Turbo · 80 W")` | the same `Notify` |
| `Info` | `osdService.showText(icon, text)` | `Notify(transient)` |
| `Error` | **`Notify`** (not an OSD) + `urgency=2` + action button | `Notify` + `urgency=2` |

**Why is an error a notification on KDE too?** An OSD disappears in 3-5 seconds
and leaves no permanent trace. An error must be seen and must stay in the
history. **Do not use the OSD for errors.**

### 5.4 The common hint set sent at both ends

```
desktop-entry               = "gu606ax"           (application mapping on both sides)
transient                   = true                (for profile/info; FALSE for errors)
urgency                     = 1                   (2 for errors)
x-kde-user-action-feedback  = true                (KDE: bypass DND, mark as read)
x-kde-display-appname       = "GU606AX"           (the displayed name on KDE)
```

GNOME silently ignores unknown `x-kde-*` hints `[MEASUREMENT: source was read,
GNOME has no equivalent of `processFdoHints`, unrecognized hints never reach
`notification.set()`]`.

### 5.5 Implementation order

- **In Phase 1 write only `FdoNotifyFeedback`** (testable on GNOME today). Put
  the `Feedback` trait in place from the start so the KDE backend can later be
  added as a single file.
- **The KDE backend in Phase 2 or 3**, tested in a real Plasma session (a VM or a
  second session). **Do not ship it untested** — a `showText` call can be
  silently swallowed (`[OSD] Enabled=false`), so "no error was returned" does not
  count as verification.

---

## 6. Decision: should the tray icon come back?

### 6.1 The grounds for the r2 §4 Q6 decision — which of them still stand today?

| r2's rationale | Today's situation | Still standing? |
|---|---|---|
| "GNOME's official `status-icons` extension is XEmbed-only (X11)" | Confirmed: `extension.js` uses `Shell.TrayManager` + `icon.wm_class` | **Yes** |
| "The thing that works is the third-party `appindicatorsupport`" | True, but it is **in the Arch `extra` repository** (`1:64-1`) and v65 (2026-07-25) has GNOME 51 support | **Weakened** |
| "libayatana GTK3 → a second toolkit in a GTK4 application" | Confirmed (`depends: [... gtk3 ...]`) | **Yes — but only for the Python route** |
| — | `ksni` 0.3.6, no GTK, `zbus 5`, inside `gud` | **Not weighed in r2** |
| "KDE supports SNI" | Confirmed and **stronger**: a `kded6` module, always on | **Yes, strengthened** |

**The point of divergence:** r2 argued the tray in terms of adding it to the
**Python/GTK4 GUI**; the right place is in fact inside `gud` and the right tool
is `ksni`. On the `ksni` route the GTK3 problem **does not exist at all**.

### 6.2 Decision

> **Bring the tray icon back — inside `gud`, with `ksni` 0.3.6, switchable from
> the configuration, DEFAULT OFF, and never the primary interface.**

**Rationale:**

1. **On KDE its absence is a deficiency.** A Plasma user expects control from the
   system tray; SNI is core infrastructure there and requires no installation. A
   Plasma application without a tray icon feels "half done".
2. **The cost is low.** `ksni` sits on `zbus 5`; if `gud` already carries `zbus`
   there is no new heavy dependency. The code is roughly 120 lines.
3. **Failure is harmless.** If the extension is missing on GNOME, `spawn()`
   returns `Err(Watcher(...))` or `Err(WontShow)`; `gud` logs it and carries on.
   The user loses nothing.
4. **Default off**, because it clashes with the GNOME desktop design philosophy
   and will never appear for most GNOME users. Let it be turned on with
   `gu config tray=on` or with a switch in the GUI. `INFERENCE:` making the
   default **on** when KDE is detected is also defensible — but starting off on
   both desktops in the first release produces fewer surprises.
5. **Do not set `ItemIsMenu` (i.e. leave it `false`).** On KDE the left click
   opens the window (the correct behavior); on GNOME the menu opens anyway. In
   every case the menu must contain an **"Open window"** entry.

### 6.3 Is it acceptable to ask a GNOME user to install an extension?

**Yes — but under these conditions:**

- **It is not mandatory.** The application is fully functional without the
  extension. The tray icon is an "if you like" feature.
- **The installation is presented as a single `pacman` line**, **not** as a
  pointer to extensions.gnome.org:
  ```fish
  sudo pacman -S gnome-shell-extension-appindicator
  gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
  # Wayland: you need to log out and back in
  ```
- **Do not try to install it yourself, do not touch gsettings.** `gud` **does not
  write** the `enabled-extensions` list (r2's "do not perform silent automation"
  principle applies here too).
- **The message is shown only if the user tries to turn the tray on**; no warning
  appears at startup. In the GUI: *"The tray icon requires an extension on this
  desktop. To install it: `sudo pacman -S gnome-shell-extension-appindicator`"* +
  a copy button.
- **The real alternative to the tray on GNOME is not a tray** but GNOME's own
  Quick Settings power mode button (with r2 §4.3-B, `gud` is already wired to it
  through ppd). **Show that first** to a GNOME user and offer the tray second.
  That was the correct insight at the heart of r2 and it **must be preserved**.

### 6.4 What we will NOT do

- We will **not add** `AyatanaAppIndicator3` to the Python/GTK4 GUI (GTK3 = a
  second toolkit).
- We will **not use** the `tray-icon` crate (on Linux it wants `gtk` + `libxdo` +
  `libappindicator` — far heavier than `ksni`).
- We will **not write** a separate "tray helper" process (§2.3).
- We will not make the tray the **primary** interface; everything will remain
  reachable without it.
- We will not make the tooltip the **only source of information** (the GNOME
  extension stripped ToolTip out of the XML).

---

## 7. Impacts on r2 (00-STRATEGY.md)

| # | What r2 says | What it should be |
|---|---|---|
| 1 | §4 Q6: **"Tray icon — Removed"** (line 189) | **"Tray icon — OPTIONAL, `ksni` 0.3.6 inside `gud`, default off, not the primary interface"**. The "libayatana GTK3" column in the rationale table must be narrowed to apply *only to the Python route*; the `ksni` route gets its own row. |
| 2 | §Rejected: **"`notify-rust` 4.18 — TAKE"** with the rationale *"`org.gnome.Shell.ShowOSD` is closed behind a three-name allow-list"* (line 213) | The decision stays the same but the rationale must be **conditioned on the desktop**: "the only route on GNOME; **on KDE `org.kde.osdService.showText` is preferred** (unprotected, center of screen, does not pile up)". |
| 3 | §"Notification: `notify-send`/`notify-rust`, `replaces_id` + `transient`" (lines 527-529) | Stays as is, with **three additions**: (a) the `x-kde-user-action-feedback` hint will always be sent; (b) `expire_timeout` **is meaningful on KDE** (GNOME ignores it) → 2000 ms will be passed; (c) **the KDE `ExcessNotificationGeneration` error will be swallowed** (a byte-identical notification within 1 s is rejected). |
| 4 | §"NO tray icon (§4 Q6). The portal client lives in the GUI, not in `gud`" (line 659) | The first sentence changes per §7.1. The second sentence **stays exactly as is** — the tray in `gud`, the portal in the GUI; no contradiction. |
| 5 | §10 Phase 5+: **"(d) A real GNOME OSD — optional Shell extension"** (line 749) | **Stays as is and grows in importance** — because we now know how good the OSD is on KDE; the gap on GNOME has become measurable. Plus a new item: **"(e) KDE OSD backend"** — for Phase 2/3, conditional on being tested in a real Plasma session. |
| 6 | §Rejected table: the "Tray (SNI) icon" and "Own OSD window" rows (lines 799-800) | The "Tray (SNI) icon" row must be **moved out of the rejected list** into "conditionally accepted". The "Own OSD window" row **stays as is** (no layer-shell in mutter — and it is unnecessary on KDE too, because `osdService` exists). |

**A new §: "Desktop adapter layer — feedback"** should be opened and the
`Feedback` trait from §5 placed there. Together with the shortcut (Q1) and 60 Hz
(Q2) adapters this is **the same pattern**: detection from the bus, a
swappable backend, one shared code path.

---

## 8. Open questions

1. **`org.kde.osdService.showText` has not been tested in a real Plasma 6
   session.** The source code is open and clear, but there is no `[MEASUREMENT]`.
   It must be verified that in Plasma 6.4/6.5 the `Enabled` default is still
   `true` and that the QML package is present.
2. **When the `x-kde-user-action-feedback` hint is sent as type `s` or `i`, does
   KDE's `QVariant::toBool()` behave as expected?** This was inferred from Qt
   semantics, not measured. Sending a real `b` via `zbus` reduces the risk to
   zero.
3. **Which `Error` variant does `notify-rust` map the
   `ExcessNotificationGeneration` error in the KDE `Notify` reply onto?** Not
   measured. When writing the catch code, make sure all `Err` paths are
   swallowed.
4. **If KDE's System Tray plasmoid is not in the panel** (because the user
   removed it), our SNI item is nowhere visible yet `RegisterStatusNotifierItem`
   returns **successfully** (`IsStatusNotifierHostRegistered` is hardcoded to
   `true`). So on KDE there is **no** programmatic answer to the question "is the
   tray actually visible". `INFERENCE` to be verified.
5. **The GNOME extension's `Status = NeedsAttention` behavior** (attention icon,
   blinking) was not read. KDE has `PulseAnimation.qml`; the GNOME equivalent is
   unclear.
6. **If `gud` starts as a systemd user service before plasmashell**,
   `org.kde.plasmashell` is not on the bus yet → the wrong backend is selected. A
   `NameOwnerChanged` subscription solves this, but the flow must be designed and
   tested.

---

## 9. Sources

**KDE source code** (github.com/KDE mirrors, all fetched raw with `curl` from
`master` on 2026-07-31):

- https://raw.githubusercontent.com/KDE/plasma-workspace/master/shell/osd.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/shell/osd.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/v5.27.11/shell/osd.h (the Plasma 5 difference)
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.json
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/statusnotifieritemsource.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/systemtraymodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/systemtraysettings.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/main.xml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/qml/StatusNotifierItem.qml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/CMakeLists.txt
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/server_p.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notification.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notification.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/settings.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notificationfilterproxymodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/abstractnotificationsmodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/plasmanotifyrc
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/kcfg/donotdisturbsettings.kcfg
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/notifications/NotificationPopup.qml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/notifications/global/Globals.qml
- https://raw.githubusercontent.com/KDE/kstatusnotifieritem/master/src/org.kde.StatusNotifierItem.xml
- https://raw.githubusercontent.com/KDE/kstatusnotifieritem/master/src/org.kde.StatusNotifierWatcher.xml
- https://raw.githubusercontent.com/KDE/powerdevil/master/daemon/brightnessosdwidget.cpp
- https://invent.kde.org/plasma/plasma-workspace (upstream; the `-/raw/master/...` paths returned 404, so the GitHub mirror was used)

**GNOME source code:**

- `[LOCAL/MEASUREMENT]` `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/notificationDaemon.js`
- `[LOCAL/MEASUREMENT]` `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/messageTray.js`
- https://raw.githubusercontent.com/GNOME/gnome-shell-extensions/main/extensions/status-icons/extension.js
- https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/shellDBus.js (the `ShowOSD` allow-list; quoted from archive 09 §E.4)

**The GNOME AppIndicator extension:**

- https://github.com/ubuntu/gnome-shell-extension-appindicator
- https://raw.githubusercontent.com/ubuntu/gnome-shell-extension-appindicator/master/metadata.json (shell-version 45..51)
- https://api.github.com/repos/ubuntu/gnome-shell-extension-appindicator/releases (v65, 2026-07-25)
- https://raw.githubusercontent.com/ubuntu/gnome-shell-extension-appindicator/master/README.md
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://extensions.gnome.org/extension/1301/ubuntu-appindicators/ (Ubuntu's name reservation)
- `[LOCAL/MEASUREMENT]` `~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/` — `interfaces-xml/StatusNotifierItem.xml`, `indicatorStatusIcon.js`, `appIndicator.js`

**Rust crates:**

- https://crates.io/api/v1/crates/ksni (0.3.6, 2026-07-15, 1 120 896 downloads)
- https://raw.githubusercontent.com/iovxw/ksni/master/Cargo.toml
- https://raw.githubusercontent.com/iovxw/ksni/master/src/lib.rs
- https://raw.githubusercontent.com/iovxw/ksni/master/src/tray.rs
- https://raw.githubusercontent.com/iovxw/ksni/master/src/compat.rs
- https://docs.rs/ksni/latest/ksni/
- https://crates.io/api/v1/crates/notify-rust (4.18.0, 2026-06-16)
- https://raw.githubusercontent.com/hoodie/notify-rust/main/src/hints.rs
- https://lib.rs/crates/tray-icon (the rejected alternative)

**Packaging:**

- https://archlinux.org/packages/extra/any/gnome-shell-extension-appindicator/json/ (epoch 1, 64-1, 2026-03-24)
- https://archlinux.org/packages/extra/x86_64/libayatana-appindicator/json/ (0.6.0-1, 2026-06-20, `gtk3` in `depends`)
- https://archlinux.org/packages/extra/x86_64/libayatana-appindicator/files/json/ (`AyatanaAppIndicator3-0.1.typelib`)

**Specification:**

- https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/
- https://specifications.freedesktop.org/notification-spec/latest/hints.html
- https://specifications.freedesktop.org/systemtray-spec/0.4/ (the old XEmbed, historical only)

**Measurements made on this machine (2026-07-31):**

```
gnome-shell --version                                          -> GNOME Shell 50.3
gsettings get org.gnome.shell enabled-extensions
gsettings get org.gnome.desktop.notifications show-banners      -> true
gsettings --schemadir .../schemas list-recursively org.gnome.shell.extensions.appindicator
busctl --user list | grep -i notif
busctl --user list | grep StatusNotifier
busctl --user introspect org.freedesktop.Notifications /org/freedesktop/Notifications
busctl --user call ... GetCapabilities                          -> actions body body-markup icon-static persistence sound
busctl --user call ... GetServerInformation                     -> "gnome-shell" "GNOME" "50.3" "1.2"
busctl --user introspect org.kde.StatusNotifierWatcher /StatusNotifierWatcher
busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
busctl --user call org.gnome.Shell /org/gnome/Shell org.gnome.Shell ShowOSD 'a{sv}' 2 label s "gu test" level d 0.5
                                                                -> Call failed: Access denied
pacman -Ss appindicator ; pacman -Q libayatana-appindicator
ls /usr/lib/girepository-1.0/ | grep -iE "ayatana|appind|dbusmenu"
python3 -c "import gi; gi.require_version('AyatanaAppIndicator3','0.1')"  -> Namespace not available
```

**No notification was sent, no gsettings/dconf key was written, and no package
was installed.** The only call that looked like it had a side effect was
`ShowOSD`, and it was rejected with `Access denied` — nothing was drawn on the
screen.
