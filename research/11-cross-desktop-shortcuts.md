# Appendix 4 — Cross-desktop shortcut path (GNOME + KDE)

**Full derivation of the path that carries a physical key (`ROG` = `XF86Launch1`/`XF86Launch3`,
`Fn+F4` = `XF86Launch4`) to the application, working on GNOME/Wayland and KDE Plasma 6/Wayland **at the same time**.**

Research date: **2026-07-31.**
Prerequisite document: `09-keys-shortcuts.md` (GNOME side, key inventory, kernel chain).
This document adds its **KDE leg** and derives the shared abstraction.

> ### ⚠️ MEASUREMENT LIMIT — the most important warning in this document
> **KDE Plasma is NOT INSTALLED on this machine.** `plasmashell`, `kwin_wayland`, `kglobalacceld`,
> `kwriteconfig6`, `xdg-desktop-portal-kde` are absent. **No KDE claim in this document
> is "measured".** The KDE side was built solely from:
> - `invent.kde.org` / `github.com/KDE` **source code reading**,
> - **code comparison across git tags** (which Plasma release has what),
> - `bugs.kde.org` / `develop.kde.org` **documentation**.
> Code quotations are verbatim; behavioral inferences are marked **[INFERENCE]**.
>
> **EXCEPTION — the KDE-related thing that really can be measured:** Qt 6.11.1 **is installed** on
> this machine (including `PyQt6`). KDE's shortcut parser and the `kglobalshortcutsrc` format are
> built on **pure Qt**; that is why the key-sequence conversions in §B.4 are tagged **[MEASURED]** —
> what was measured is **Qt**, not KDE, and KDE makes those same Qt calls (the code in §B.3 shows this).

---

## 0. Thirty-second summary

| Question | Answer | Evidence |
|---|---|---|
| Can a single code path cover both desktops? | **Yes — the XDG GlobalShortcuts portal.** GNOME 48+ and Plasma 5.27+ both implement it. | §A, §B.1, §E |
| How mature is KDE's portal? | **AHEAD of GNOME.** `version = 2` (Plasma **6.5**+), has `ConfigureShortcuts`, has conflict detection, remembers rejections. On GNOME `version = 1` [MEASURED]. | §B.1, §B.2 |
| Can `XF86Launch1..4` be bound on both sides? | **Yes.** GNOME: `xkb_keysym_from_name` ✅. KDE: `xkb_keysym_from_name` → `Qt::Key_Launch1..4` ✅ (1:1 mapping, text `"Launch (1)"`) [MEASURED, Qt 6.11.1]. | §B.4 |
| What about `_EVDEVK` keysyms such as `XF86Fn_F5`? | GNOME: mutter accepts them but it is not practical. **KDE: SILENTLY becomes an EMPTY shortcut** — `QXkbCommon::keysymToQtKey` returns `0`, and `QKeySequence(0)` is empty. | §B.4 🔴 |
| Raw keycode escape hatch (`0x9c`)? | GNOME mutter: **it exists** (`is_keycode`). **KDE: NONE** — `xkb_keysym_from_name("0x9c")` = `NoSymbol` → parse error. | §B.3, §E.5 |
| Is a `.desktop` file mandatory? | **YES, on both sides, and it comes from xdg-desktop-portal itself** (not from the backend): `xdg-desktop-portal ≥ 1.21` **rejects an empty `app_id`** in `CreateSession`. | §A.4 🔴 |
| Can a system service (`gud`, root) use the portal? | **No** — no session bus, no `app_id`. The portal client has to be a **GUI**. | §A.4, §G |
| User consent? | **Yes on both sides, at the first `BindShortcuts`.** On KDE it is a dialog with an editable key sequence; on GNOME a Settings dialog. Pre-authorization (`kde-authorized`) **does NOT exist for global shortcuts** on KDE. | §B.5, §E.1 |
| Does it work in a fullscreen game? | **Yes on both** — in KWin `GlobalShortcutFilter` comes **before** `ForwardInputFilter` (code). On GNOME `SHELL_ACTION_MODE_NORMAL`. **But** if `keyboard-shortcuts-inhibit` is active KWin skips it. | §D.2, §D.3 |
| On the lock screen? | **No on both.** On KDE `LockScreenFilter` comes earlier; the escape hatch is the `kglobalaccelrc` allowlist. On GNOME there is no `LOCK_SCREEN` bit. | §D.4, §C.7 |
| Desktop-native path (no portal)? | GNOME: `gsettings custom-keybindings`. **KDE: `khotkeys` was DELETED in Plasma 6**; in its place (a) `~/.local/share/kglobalaccel/*.desktop`, (b) **the `org.kde.KGlobalAccel` D-Bus interface directly** (`doRegister` + `setShortcutKeys`). | §C |
| Rust client | `ashpd 0.13.13` (2026-07-17), `global_shortcuts` feature. asusctl's reference. | §H.1 |
| Python client | **`libportal` has NO GlobalShortcuts** [MEASURED: zero matches in `Xdp-1.0.gir`]. It has to be hand-written with `Gio.DBusProxy`. | §H.2 |
| **RECOMMENDATION** | **Primary: the portal (in the GUI, via `ashpd`/`Gio`).** **Fallback: desktop-native writer** (GNOME `gsettings`, KDE `kglobalaccel` D-Bus). **Last resort: `gud` evdev** (only for out-of-session scenarios). | §I |

---

## 1. Scope and terminology

This document compares three separate mechanisms:

| Abbreviation | What | Where it runs |
|---|---|---|
| **P** (portal) | `org.freedesktop.portal.GlobalShortcuts` | A **GUI** process in the user session |
| **N** (native) | GNOME `gsettings` custom-keybinding / KDE `kglobalaccel` | Install script or GUI, user session |
| **E** (evdev) | reading `/dev/input/eventN` directly | `gud` (root, systemd **system** service) |

Target keys (from `09-keys-shortcuts.md` §A.9):

| Physical key | evdev `KEY_*` | X keysym | Qt `Key_*` | Qt portable text |
|---|---|---|---|---|
| ROG (HID path) | `KEY_PROG1` (148) | `XF86Launch1` `0x1008ff41` | `Key_Launch1` `0x010000a3` | `Launch (1)` |
| Fn+← (prev aura) | `KEY_PROG2` (149) | `XF86Launch2` `0x1008ff42` | `Key_Launch2` `0x010000a4` | `Launch (2)` |
| ROG (WMI path) / Fn+→ | `KEY_PROG3` (202) | `XF86Launch3` `0x1008ff43` | `Key_Launch3` `0x010000a5` | `Launch (3)` |
| Fn+F4 (Aura) | `KEY_PROG4` (203) | `XF86Launch4` `0x1008ff44` | `Key_Launch4` `0x010000a6` | `Launch (4)` |
| Fn+F5 (fan) | *(never reaches evdev)* | — | — | — |

> The last row is critical: proven in `09` §B.2/§B.3 — Fn+F5 goes to `platform_profile_cycle()`
> inside the kernel, so **no shortcut mechanism can see it.** This document does not revisit it.

---

## 2. The rest of this document

The sections that follow, in order:
- **§A** — the portal specification and the rules imposed by the `xdg-desktop-portal` frontend (raw code)
- **§B** — the `xdg-desktop-portal-kde` implementation (raw code, version history, the Qt wall)
- **§C** — the KDE native path (`kglobalshortcutsrc`, `.desktop`, D-Bus)
- **§D** — the KWin side: where the key comes from, when it does not work
- **§E** — deepening the GNOME side (additions to 09)
- **§F** — proposal for a shared abstraction
- **§G** — decision matrix
- **§H** — client libraries (Rust `ashpd`, Python)
- **§I** — recommendation and impact on `00-STRATEGY.md` r2
- **§J** — open questions
- **Sources**

---

## A. The XDG GlobalShortcuts portal — specification and frontend rules

### A.1 Frontend D-Bus interface — `org.freedesktop.portal.GlobalShortcuts`

The specification XML (verbatim, from `09` §C.2; source
<https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml>).
Document header: *"This documentation describes version 2 of this interface."*

```xml
<interface name="org.freedesktop.portal.GlobalShortcuts">

  <method name="CreateSession">
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="handle" direction="out"/>
  </method>
  <!-- options: handle_token (s), session_handle_token (s)
       Response: session_handle (s)  [a TYPE BUG as 's', kept that way for backwards compat] -->

  <method name="BindShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="a(sa{sv})" name="shortcuts" direction="in"/>
    <arg type="s" name="parent_window" direction="in"/>
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="request_handle" direction="out"/>
  </method>
  <!-- shortcuts entry: (shortcut_id, { "description": s, "preferred_trigger": s })
       "An application can only attempt bind shortcuts of a session once."
       Response: shortcuts (a(sa{sv})) -> { "description": s, "trigger_description": s }
       trigger_description = text TO SHOW TO THE USER, NOT machine readable. -->

  <method name="ListShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="a{sv}" name="options" direction="in"/>
    <arg type="o" name="request_handle" direction="out"/>
  </method>
  <!-- "If BindShortcuts was called for session all active shortcuts for session are
       returned. Otherwise returns the shortcuts that were sucessfully bound in a
       previous session by this application." -->

  <method name="ConfigureShortcuts">
    <arg type="o" name="session_handle" direction="in"/>
    <arg type="s" name="parent_window" direction="in" />
    <arg type="a{sv}" name="options" direction="in"/>
  </method>
  <!-- options: activation_token (s).  "This method was added in version 2." -->

  <signal name="Activated">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="s" name="shortcut_id" direction="out"/>
    <arg type="t" name="timestamp" direction="out"/>
    <arg type="a{sv}" name="options" direction="out"/>
  </signal>
  <!-- timestamp: "the time of activation with millisecond granularity,
       with an undefined base."  -> NOT ABSOLUTE TIME. Use it to take differences.
       options: activation_token (s) -> required to RAISE the window. -->

  <signal name="Deactivated">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="s" name="shortcut_id" direction="out"/>
    <arg type="t" name="timestamp" direction="out"/>
    <arg type="a{sv}" name="options" direction="out"/>
  </signal>

  <signal name="ShortcutsChanged">
    <arg type="o" name="session_handle" direction="out"/>
    <arg type="a(sa{sv})" name="shortcuts" direction="out"/>
  </signal>

  <property name="version" type="u" access="read"/>
</interface>
```

**Live measurement on this machine [MEASURED, 2026-07-31]:**

```
$ busctl --user introspect org.freedesktop.portal.Desktop \
      /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts
NAME                TYPE     SIGNATURE        RESULT/VALUE FLAGS
.BindShortcuts      method   oa(sa{sv})sa{sv} o            -
.ConfigureShortcuts method   osa{sv}          -            -
.CreateSession      method   a{sv}            o            -
.ListShortcuts      method   oa{sv}           o            -
.version            property u                1            emits-change
.Activated          signal   osta{sv}         -            -
.Deactivated        signal   osta{sv}         -            -
.ShortcutsChanged   signal   oa(sa{sv})       -            -
```

> The frontend **always** exposes `ConfigureShortcuts` (that is xdg-desktop-portal's own code);
> whether it actually works depends on the **backend's `version`**. On this machine `version = 1`
> → the GNOME backend does not offer `ConfigureShortcuts` → the call **fails**.
> On KDE `version = 2` (Plasma 6.5+) → it **works** (§B.1).

### A.2 Backend (impl) interface — `org.freedesktop.impl.portal.GlobalShortcuts`

The backend signatures **differ** from the frontend: every method gains a `handle` **and** an `app_id`.

The GNOME backend, on this machine [MEASURED]:
```
$ busctl --user introspect org.freedesktop.impl.portal.desktop.gnome \
      /org/freedesktop/portal/desktop org.freedesktop.impl.portal.GlobalShortcuts
NAME              TYPE     SIGNATURE         RESULT/VALUE FLAGS
.BindShortcuts    method   ooa(sa{sv})sa{sv} ua{sv}       -
.CreateSession    method   oosa{sv}          ua{sv}       -
.ListShortcuts    method   oo                ua{sv}       -
.version          property u                 1            emits-change
.Activated        signal   osta{sv}          -            -
.Deactivated      signal   osta{sv}          -            -
.ShortcutsChanged signal   oa(sa{sv})        -            -
```

The same interface in the KDE backend, **verbatim from the header file**
(`xdg-desktop-portal-kde/src/globalshortcuts.h`):

```cpp
class GlobalShortcutsPortal : public QDBusAbstractAdaptor
{
    Q_OBJECT
    Q_DISABLE_COPY(GlobalShortcutsPortal)
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.impl.portal.GlobalShortcuts")
    Q_PROPERTY(uint version READ version CONSTANT)
public:
    explicit GlobalShortcutsPortal(QObject *parent);
    ~GlobalShortcutsPortal() override;

    uint version() const;

public Q_SLOTS:
    void BindShortcuts(const QDBusObjectPath &handle,
                       const QDBusObjectPath &session_handle,
                       const Shortcuts &shortcuts,
                       const QString &parent_window,
                       const QVariantMap &options,
                       const QDBusMessage &message,
                       uint &replyResponse,
                       QVariantMap &replyResults);
    uint CreateSession(const QDBusObjectPath &handle,
                       const QDBusObjectPath &session_handle,
                       const QString &app_id,
                       const QVariantMap &options,
                       QVariantMap &results);
    uint ListShortcuts(const QDBusObjectPath &handle, const QDBusObjectPath &session_handle, QVariantMap &results);
    void ConfigureShortcuts(const QDBusObjectPath &session_handle, const QString &parent_window, const QVariantMap &options);

Q_SIGNALS:
    void Activated(const QDBusObjectPath &session_handle, const QString &shortcutId, quint64 timestamp, const QVariantMap &unused = {});
    void Deactivated(const QDBusObjectPath &session_handle, const QString &shortcutId, quint64 timestamp, const QVariantMap &unused = {});
    void ShortcutsChanged(const QDBusObjectPath &session_handle, const Shortcuts &shortcuts);
};
```

> The `Shortcuts` type is `a(sa{sv})`; it is validated in the constructor with `Q_ASSERT`:
> ```cpp
> Q_ASSERT(QLatin1String(QDBusMetaType::typeToSignature(QMetaType(qMetaTypeId<Shortcuts>()))) == QLatin1String("a(sa{sv})"));
> ```

### A.3 Trigger grammar — the XDG shortcuts specification

<https://specifications.freedesktop.org/shortcuts/latest/>

```
Grammar:        [MODIFIER+]...[MODIFIER+]KEY
Modifiers:      CTRL, ALT, SHIFT, NUM, LOGO          (five of them in the spec)
Key name:       xkbcommon keysym name, XKB_KEY_ prefix DROPPED
                "Identifiers only contain alphanumerical values and underscore (_)"
Examples:       a          CTRL+a          CTRL+SHIFT+a         CTRL+ALT+Return
Parsing:        "Shortcuts will be parsed until an undocumented character is found."
```

The specification's explicit limit, verbatim: *"This document contemplates simple keyboard shortcuts
right now."*

**The modifier difference between the two implementations (🔴 important):**

| Modifier | XDG spec | GNOME (`portal_trigger_to_settings`) | KDE (`XdgShortcut::parse`) |
|---|---|---|---|
| `CTRL` | ✅ | `<ctrl>` | `Qt::ControlModifier` |
| `SHIFT` | ✅ | `<shift>` | `Qt::ShiftModifier` |
| `ALT` | ✅ | `<alt>` | `Qt::AltModifier` |
| `NUM` | ✅ | `<mod2>` | `Qt::KeypadModifier` |
| `LOGO` | ✅ | `<super>` | `Qt::MetaModifier` |
| **`CAPS`** | ❌ not in the spec | ❌ **unknown token → passed through as is, broken accelerator** | ✅ `Qt::GroupSwitchModifier` |

> KDE accepts a sixth, out-of-spec modifier (`CAPS`). **Do not use it** — it breaks on GNOME.
> `gud`/`gu` should stick to the five in the spec. In our case there is **no modifier at all**:
> plain `XF86Launch1`.

### A.4 🔴 `app_id` is MANDATORY — and it comes from the frontend, not the backend

This is the harshest constraint on the cross-desktop design, and **it was missing from 09.**

`xdg-desktop-portal`, `desktop-portal/global-shortcuts.c`, `handle_create_session()` — **verbatim**:

```c
  REQUEST_AUTOLOCK (request);

  /* shortcuts really need to be scoped to a specific app */
  if (g_strcmp0 (xdp_app_info_get_id (request->app_info), "") == 0)
    {
      g_dbus_method_invocation_return_error (invocation,
                                             XDG_DESKTOP_PORTAL_ERROR,
                                             XDG_DESKTOP_PORTAL_ERROR_NOT_ALLOWED,
                                             "An app id is required");
      return G_DBUS_METHOD_INVOCATION_HANDLED;
    }
```

**Which release introduced it [MEASURED — grep across git tags]:**

| xdg-desktop-portal tag | Is `"An app id is required"` present |
|---|---|
| `1.18.4` | ❌ |
| `1.20.0` | ❌ |
| `1.20.3` | ❌ |
| **`1.21.0`** | ✅ **(introduced here)** |
| `1.22.0` | ✅ |

Installed on this machine: **`xdg-desktop-portal 1.22.1-2.1`** → **the rule applies.**

#### Where `app_id` comes from — two paths

**Path 1 — automatic: from the systemd user unit name.**
`shared/xdp-app-info-host.c`, verbatim:

```c
static gboolean
get_app_from_pid (pid_t      pid,
                  char     **app_id_out,
                  GAppInfo **app_info_out)
{
#if HAVE_LIBSYSTEMD
  g_autofree char *unit = NULL;
  g_autofree char *desktop_id = NULL;
  g_autofree char *app_id = NULL;
  g_autoptr(GDesktopAppInfo) desktop_app_info = NULL;
  int res;

  res = sd_pid_get_user_unit (pid, &unit);
  /*
   * The session might not be managed by systemd or there could be an error
   * fetching our own systemd units or the unit might not be started by the
   * desktop environment (e.g. it's a script run from terminal).
   */
  if (res == -ENODATA || res < 0 || !unit || !g_str_has_prefix (unit, "app-"))
    return FALSE;

  app_id = _xdp_app_info_host_parse_app_id_from_unit_name (unit);

  desktop_id = g_strconcat (app_id, ".desktop", NULL);
  desktop_app_info = g_desktop_app_info_new (desktop_id);

  if (!desktop_app_info)
    return FALSE;
  ...
```

The unit-name parsing, verbatim:

```c
  /*
   * From https://systemd.io/DESKTOP_ENVIRONMENTS/ the format is one of:
   * app[-<launcher>]-<ApplicationID>-<RANDOM>.scope
   * app[-<launcher>]-<ApplicationID>-<RANDOM>.slice
   */
  regex1 = g_regex_new ("^app-(?:[[:alnum:]]+\\-)?(.+?)(?:\\-[[:alnum:]]*)(?:\\.scope|\\.slice)$", 0, 0, &error);
  /*
   * app[-<launcher>]-<ApplicationID>-autostart.service -> no longer true since systemd v248
   * app[-<launcher>]-<ApplicationID>[@<RANDOM>].service
   */
  regex2 = g_regex_new ("^app-(?:[[:alnum:]]+\\-)?(.+?)(?:@[[:alnum:]]*|\\-autostart)?\\.service$", 0, 0, &error);
```

> **Practical consequence:** if the GUI is launched **from the application menu / through its .desktop**
> (both GNOME Shell and Plasma create an `app-<appid>-<RANDOM>.scope` cgroup),
> `app_id` is resolved **automatically** and `Registry.Register` is **not needed**.
> **If it is launched from a terminal as `./gu-gui`, then `app_id = ""` → the portal rejects it.**
> This is the single most common error you will hit during development.

**Path 2 — explicit registration: `org.freedesktop.host.portal.Registry.Register(s app_id, a{sv} options)`.**

`desktop-portal/registry.c`, verbatim:

```c
static XdpAppInfo *
register_host_app_info_sync (Registry               *registry,
                             GDBusMethodInvocation  *invocation,
                             const char             *app_id,
                             GCancellable           *cancellable,
                             GError                **error)
{
  XdpAppInfoRegistry *app_info_registry = registry->app_info_registry;
  const char *sender = g_dbus_method_invocation_get_sender (invocation);
  g_autoptr(XdpAppInfo) detected_app_info = NULL;
  g_autoptr(XdpAppInfo) app_info = NULL;

  if (xdp_app_info_registry_has_sender (app_info_registry, sender))
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_FAILED,
                   "Connection already associated with an application ID");
      return NULL;
    }
  ...
  if (!xdp_app_info_is_host (detected_app_info))
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_FAILED,
                   "Can't manually register a %s application",
                   xdp_app_info_get_engine_display_name (detected_app_info));
      return NULL;
    }
  ...
}

static gboolean
handle_register (XdpDbusHostRegistry   *object,
                 GDBusMethodInvocation *invocation,
                 const char            *arg_app_id,
                 GVariant              *arg_options)
{
  ...
  if (g_strcmp0 (xdp_app_info_get_id (app_info), arg_app_id) != 0)
    {
      g_dbus_method_invocation_return_error (invocation,
                                             XDG_DESKTOP_PORTAL_ERROR,
                                             XDG_DESKTOP_PORTAL_ERROR_INVALID_ARGUMENT,
                                             "Registered too late");
      return G_DBUS_METHOD_INVOCATION_HANDLED;
    }
  ...
}
```

**The `.desktop` requirement — where it comes from.** On the `Register` path the
`XDP_APP_INFO_FLAG_REQUIRE_GAPPINFO` flag is set (`xdp_app_info_host_new_registered`), and:

`shared/xdp-app-info.c`, verbatim:

```c
static gboolean
xdp_app_info_initable_init (GInitable     *initable,
                            GCancellable  *cancellable,
                            GError       **error)
{
  XdpAppInfo *app_info = XDP_APP_INFO (initable);
  XdpAppInfoPrivate *priv = xdp_app_info_get_instance_private (app_info);

  priv->gappinfo =
    XDP_APP_INFO_GET_CLASS (app_info)->create_gappinfo (app_info);

  if ((priv->flags & XDP_APP_INFO_FLAG_REQUIRE_GAPPINFO) && !priv->gappinfo)
    {
      g_set_error (error, G_IO_ERROR, G_IO_ERROR_NOT_FOUND,
                   "App info not found for '%s'", priv->id);
      return FALSE;
    }

  return TRUE;
}

static GDesktopAppInfo *
xdp_app_info_real_create_gappinfo (XdpAppInfo *app_info)
{
  XdpAppInfoPrivate *priv = xdp_app_info_get_instance_private (app_info);
  g_autoptr(GDesktopAppInfo) gappinfo = NULL;
  g_autofree char *desktop_id = NULL;

  desktop_id = g_strconcat (priv->id, ".desktop", NULL);
  gappinfo = g_desktop_app_info_new (desktop_id);
  ...
```

**Live on this machine [MEASURED]:** `Registry` is **not a separate bus name**, it is an interface
on `portal.Desktop`:

```
$ busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
      org.freedesktop.DBus GetNameOwner s "org.freedesktop.host.portal.Registry"
Call failed: The name does not have an owner        <-- NO SEPARATE BUS NAME

$ busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop | grep -A8 Registry
org.freedesktop.host.portal.Registry       interface -                 -            -
.Register                                  method    sa{sv}            -            -
.RegisterGame                              method    i                 i            -
.RegisterGameByPIDFd                       method    hh                i            -
.RegisterGameByPid                         method    ii                i            -
.UnregisterGame                            method    i                 i            -
.UnregisterGameByPIDFd                     method    hh                i            -
.UnregisterGameByPid                       method    ii                i            -
```

**The correct call:** bus name `org.freedesktop.portal.Desktop`,
object `/org/freedesktop/portal/desktop`, interface `org.freedesktop.host.portal.Registry`,
method `Register(s app_id, a{sv} options)`.

> The `RegisterGame*` methods do **not** exist upstream — they are a CachyOS patch. Irrelevant for `gud`.

**Summary of the Register rules (exact, from the code):**
1. **At most once** per connection (`"Connection already associated with an application ID"`).
2. **Before any portal method** (`"Registered too late"`).
3. `<app_id>.desktop` **must be found** in the XDG data directories, otherwise `"App info not found for '<id>'"`.
4. It **does not work** for sandboxed (Flatpak/Snap) apps and is not needed there (`"Can't manually register a ... application"`).

### A.5 The session object path — it affects the component name on KDE

`desktop-portal/xdp-session.c`, verbatim:

```c
  id = g_strdup_printf (DESKTOP_DBUS_PATH "/session/%s/%s",
                        sender_escaped, session->token);

  while (!xdp_context_claim_object_path (session->context, id))
    {
      g_autofree char *t = xdp_generate_token ();
      g_clear_pointer (&id, g_free);
      id = g_strdup_printf (DESKTOP_DBUS_PATH "/session/%s/%s/%s",
                            sender_escaped,
                            session->token,
                            t);
    }
```

So the path is `/org/freedesktop/portal/desktop/session/<escaped_sender>/<session_handle_token>`.
The `session_handle_token` is **chosen by the application**. KDE uses it as the component name when
`app_id` is empty (§B.6) — but thanks to §A.4 `app_id` can never be empty, so that path is dead in
practice. Worth knowing anyway.

---

## B. `xdg-desktop-portal-kde` — the real maturity picture

### B.1 Version history — what exists in which Plasma

The commit history of `src/globalshortcuts.cpp` (GitHub mirror `KDE/xdg-desktop-portal-kde`,
pulled via the API on 2026-07-31). **Full list, verbatim:**

```
2026-07-15 0d743a716 globalshortcuts: Do not register shortcuts on session creation
2026-04-13 3b734a473 Add a suppresion to keep a two step transform a loop
2026-03-13 66b0bc80f Do not shadow things
2026-03-13 31adc06d1 Explicit'ify constructors
2025-12-05 8c842d561 include mocs
2025-11-10 7f3cd8d7c globalshortcuts: Deduplicate requested shortcuts
2025-11-10 9eedec763 globalshortcuts: Clear old shortcuts also if we don't have any new ones
2025-11-06 11123c337 Move GlobalShortcutSession with global shortcut code
2025-11-05 43ce81144 Avoid use of QDBusVirtualObject in Session / Change contstruction
2025-10-29 f965bcf5c globalshortcuts: Remember denied shortcuts
2025-07-22 0b16eb0ba globalshortcuts: Return shortcuts when dialog is accepted
2025-06-27 13bf9d65f port to a proper qml module
2025-06-23 9bfae7494 globalshortcuts: Set main window after creating it
2025-04-24 00c3a2795 Fix the global shortcuts dialog
2025-04-24 7575abb6a Add missing return
2025-04-12 b8cb56215 Fix minor typos
2025-04-07 9bb75ee7e Introduce templated getSession overload
2025-04-01 8cc4b7812 Set the prefered keysequence as the default one
2025-03-28 0f20988e2 Introduce a enum for portal response codes
2025-03-11 a161e14b2 Implement global shortcuts portal v2
2025-01-29 c06833fa2 Fix plain literals to QString
2024-12-12 324a89d28 Use a dedicated type for transferring shortcut infos
2024-12-01 2fd2d0933 Improve the global shortcuts workflow
2024-02-25 487965429 GlobalShortcuts: mark results unused in CreateSession
2024-02-23 dda495e75 GlobalShortcuts: Load existing shortcuts at session creation
2024-02-23 a748343ee GlobalShortcuts: Set shortcuts in BindShortcuts
2023-07-04 e6e9b5874 We depend against qt6 now
2023-01-18 39a486732 Prefer to use qdbus_cast to declaration + operator>>
2022-03-25 f0e3102c9 Implementation of the GlobalShortcuts portal
```

**File presence / `version()` value across tags [MEASURED — each tag fetched separately]:**

| Plasma tag | `src/globalshortcuts.cpp` | `version()` | `ConfigureShortcuts` | `Rejected` (remembering denials) |
|---|---|---|---|---|
| `v5.24.0` | ❌ HTTP 404 | — | — | — |
| `v5.25.0` | ❌ 404 | — | — | — |
| `v5.26.0` | ❌ 404 | — | — | — |
| **`v5.27.0`** | ✅ **first release** | 1 | ❌ | ❌ |
| `v6.0.0` | ✅ | 1 | ❌ | ❌ |
| `v6.3.6` | ✅ | 1 | ❌ | 0 occurrences |
| `v6.4.0` | ✅ | **1** | ❌ (0 occurrences) | 1 occurrence |
| **`v6.5.0`** | ✅ | **2** | ✅ **2 occurrences** | 1 occurrence |
| `v6.6.0` | ✅ | 2 | ✅ | **2 occurrences** |
| `v6.7.0` | ✅ | 2 | ✅ | 2 occurrences |

> **Note:** the file is absent from the `v5.25`/`v5.26` tags even though the commit is dated
> 2022-03-25. That indicates the code landed on `master` and was picked up by the **5.27 branch**.
> The definitive first user-facing release: **Plasma 5.27 (February 2023).**

**🔴 Maturity breakpoints — direct consequences for `gud`:**

1. **Plasma < 6.0: `BindShortcuts` did NOT actually install shortcuts.**
   `bugs.kde.org` **#474741** (*"Binding Global Shortcuts through the Portal fails with Python"*,
   reported against Plasma 5.27.8). The developer's answer, verbatim:
   > *"The protocol changed to accept shortcuts in BindShortcuts instead of CreateSession.
   > xdg-desktop-portal no longer forwards shortcuts from CreateSession so before this change,
   > no shortcuts could be created."*
   Fix commits: `a748343e` (master, 2024-03-06) and `726d22c7` (Plasma/6.0 cherry-pick,
   2024-03-07). **So on KDE portal shortcuts only really work from Plasma 6.0 onwards.**
   *(And that bug was found with a Python client — our GUI is Python too. Worth noting.)*

2. **`ConfigureShortcuts` (v2) → Plasma 6.5 (October 2025).** On older Plasma, if the user
   declines, the reconfiguration UI cannot be opened from inside the application — that is exactly
   why asusctl has the `if gs.version() >= 2` check.

3. **"Remember denials" → Plasma 6.6 (February 2026).** On anything older the consent dialog may
   reappear at every startup.

4. **`0d743a716` (2026-07-15) "Do not register shortcuts on session creation"** — may not be
   released yet (post-6.7). It changes the `loadActions()` behavior during `CreateSession`.
   **[INFERENCE]** the behavior of `ListShortcuts` before `BindShortcuts` varies by version;
   `gud` must not rely on it.

**Practical minimum recommendation: Plasma 6.5.** 6.0–6.4 is "works but incomplete", <6.0 is "does not work".

### B.2 `GlobalShortcutsPortal` — verbatim source (the critical parts)

`xdg-desktop-portal-kde/src/globalshortcuts.cpp`, `master` (2026-07-31):

```cpp
uint GlobalShortcutsPortal::version() const
{
    return 2;
}

uint GlobalShortcutsPortal::CreateSession(const QDBusObjectPath &handle,
                                          const QDBusObjectPath &session_handle,
                                          const QString &app_id,
                                          const QVariantMap &options,
                                          QVariantMap &results)
{
    ...
    auto session = new GlobalShortcutsSession(this, app_id, session_handle.path());
    if (!session->isValid()) {
        return PortalResponse::OtherError;
    }

    session->loadActions();

    connect(session, &GlobalShortcutsSession::shortcutsChanged, this, [this, session, session_handle] {
        Q_EMIT ShortcutsChanged(session_handle, session->shortcutDescriptions());
    });

    connect(session, &GlobalShortcutsSession::shortcutActivated, this, [this, session](const QString &shortcutName, qlonglong timestamp) {
        Q_EMIT Activated(QDBusObjectPath(session->handle()), shortcutName, timestamp);
    });
    connect(session, &GlobalShortcutsSession::shortcutDeactivated, this, [this, session](const QString &shortcutName, qlonglong timestamp) {
        Q_EMIT Deactivated(QDBusObjectPath(session->handle()), shortcutName, timestamp);
    });

    Q_UNUSED(results);
    return PortalResponse::Success;
}
```

`BindShortcuts` — **the new/old shortcut split and the dialog**, verbatim:

```cpp
    auto previousShortcuts = session->shortcutDescriptions();
    auto currentShortcuts = shortcuts;
    std::ranges::sort(currentShortcuts, {}, &Shortcut::first);
    std::ranges::sort(previousShortcuts, {}, &Shortcut::first);

    // Some applications (like chrome) requests contain the same shortcut id multiple times
    // This makes no sense remove the duplicates to not prompt for those as if they were new
    const auto duplicates = std::ranges::unique(currentShortcuts, {}, &Shortcut::first);
    currentShortcuts.erase(duplicates.begin(), duplicates.end());

    Shortcuts newShortcuts;
    std::ranges::set_difference(currentShortcuts, previousShortcuts, std::back_inserter(newShortcuts), {}, &Shortcut::first, &Shortcut::first);
    Shortcuts returningShortcuts;
    std::ranges::set_intersection(currentShortcuts, previousShortcuts, std::back_inserter(returningShortcuts), {}, &Shortcut::first, &Shortcut::first);

    auto toShortcutInfo = [](const Shortcut &shortcut) {
        const QKeySequence preferredKeySequence = XdgShortcut::parse(shortcut.second.value(u"preferred_trigger"_s).toString()).value_or(QKeySequence());
        return ShortcutInfo{.id = shortcut.first,
                            .description = shortcut.second.value(u"description"_s).toString(),
                            .keySequence = preferredKeySequence,
                            .preferredKeySequence = preferredKeySequence};
    };
    ...
    if (newShortcutInfos.empty()) {
        replyResponse = PortalResponse::Success;
        session->setActions(returningShortcutInfos);
        replyResults = {{u"shortcuts"_s, session->shortcutDescriptionsVariant()}};
        return;                        // <-- NO DIALOG, silently successful
    }

    auto dialog = new QuickDialog();
    Request::makeClosableDialogRequestWithSession(handle, dialog, session);
    auto model = new ShortcutsModel(newShortcutInfos, dialog);
    dialog->create(u"GlobalShortcutsDialog"_s,
                   {{u"app"_s, Utils::applicationName(session->appId())},
                    {u"returningShortcuts"_s, QVariant::fromValue(returningShortcutInfos)},
                    {u"newShortcuts"_s, QVariant::fromValue(model)},
                    {u"component"_s, session->componentName()}});
    Utils::setParentWindow(dialog->windowHandle(), parent_window);
    delayReply(message, dialog, session, [model, returningShortcutInfos, session](DialogResult result) -> QVariantList {
        // The dialog asks the user if they want to add the new bindings. If denied we still allow
        // binding the returning shortcuts if there are any.
        // We also register the denied shortcuts (with no key combinations) so we don't prompt on next
        // application start. The user can assign bindings later in systemsettings if they change their mind.
        // Still return a cancelled result if there are no active shortcuts.
        auto newShortcutInfos = model->shortcuts();
        if (result == DialogResult::Rejected) {
            for (auto &newShortcut : newShortcutInfos) {
                newShortcut.keySequence = {};
            }
        }
        QList<ShortcutInfo> currentShortcutInfos;
        currentShortcutInfos.reserve(newShortcutInfos.size() + returningShortcutInfos.size());
        std::ranges::set_union(newShortcutInfos, returningShortcutInfos, std::back_inserter(currentShortcutInfos), {}, &ShortcutInfo::id, &ShortcutInfo::id);
        session->setActions(currentShortcutInfos);
        if (result == DialogResult::Rejected && returningShortcutInfos.empty()) {
            return QVariantList{PortalResponse::Cancelled, QVariantMap{}};
        }
        return {PortalResponse::Success, QVariantMap{{u"shortcuts"_s, session->shortcutDescriptionsVariant()}}};
    });
```

> 🔴 **asusctl's comment is confirmed.** In the header of `rog-control-center/src/shortcuts.rs`:
> *"KDE may persist denied shortcuts with an empty trigger."* — the code above does exactly that:
> on rejection it is **still stored**, with `keySequence = {}`. The result: `ListShortcuts`
> returns the shortcut as **present but with an empty trigger**. asusctl's three-state
> classification (`Missing` / `Unassigned` / `Assigned`) exists precisely for this:
> ```rust
> fn classify(entry: Option<(&str, &str)>) -> Assignment {
>     match entry {
>         None => Assignment::Missing,
>         Some((_, trigger)) if trigger.trim().is_empty() => Assignment::Unassigned,
>         Some(_) => Assignment::Assigned,
>     }
> }
> ```
> **`gud`'s GUI must implement these same three states.**

`ConfigureShortcuts` — on KDE it **opens System Settings**, verbatim:

```cpp
void GlobalShortcutsPortal::ConfigureShortcuts(const QDBusObjectPath &session_handle, const QString &parent_window, const QVariantMap &options)
{
    ...
    auto job = new KIO::OpenUrlJob(QUrl(u"systemsettings://kcm_keys/"_s + session->componentName()));
    job->setStartupId(options.value(u"activation_token"_s).value<QByteArray>());
    job->start();
}
```

### B.3 🔴 `XdgShortcut::parse` — KDE's trigger parser (FULL CODE)

`xdg-desktop-portal-kde/src/xdgshortcut.cpp`, verbatim:

```cpp
#include "xdgshortcut.h"
#include <QDebug>
#include <QRegularExpression>
#include <QtGui/private/qxkbcommon_p.h>

using namespace Qt::StringLiterals;

std::optional<QKeySequence> XdgShortcut::parse(const QString &shortcutString)
{
    static const QHash<QString, Qt::KeyboardModifier> allowedModifiers = {
        {u"SHIFT"_s, Qt::ShiftModifier},
        {u"CAPS"_s, Qt::GroupSwitchModifier},
        {u"CTRL"_s, Qt::ControlModifier},
        {u"ALT"_s, Qt::AltModifier},
        {u"NUM"_s, Qt::KeypadModifier},
        {u"LOGO"_s, Qt::MetaModifier},
    };

    xkb_keysym_t identifier = XKB_KEY_NoSymbol;
    Qt::KeyboardModifiers modifiers;

    QStringView remaining(shortcutString);
    while (!remaining.isEmpty()) {
        auto nextPlus = remaining.indexOf(u'+');
        if (nextPlus == 0) {
            qWarning() << "empty modifier";
            return {};
        }

        if (nextPlus < 0) {
            static QRegularExpression rx(QStringLiteral("^([\\w\\d_]+).*$"));
            Q_ASSERT(rx.isValid());
            rx.setPatternOptions(QRegularExpression::UseUnicodePropertiesOption);
            QRegularExpressionMatch match = rx.match(remaining);
            Q_ASSERT(match.isValid());

            identifier = xkb_keysym_from_name(match.capturedView(1).toUtf8().constData(),
                                               XKB_KEYSYM_CASE_INSENSITIVE);
            if (identifier == XKB_KEY_NoSymbol) {
                qWarning() << "unknown key" << match.capturedView(1);
                return false;
            }
            break;
        } else {
            auto modifier = remaining.left(nextPlus);
            auto it = allowedModifiers.find(modifier.toString());
            if (it == allowedModifiers.cend()) {
                qWarning() << "Unknown modifier" << modifier;
                return {};
            }

            modifiers |= it.value();
            remaining = remaining.mid(nextPlus + 1);
        }
    }

    int keys = QXkbCommon::keysymToQtKey(identifier, Qt::NoModifier, nullptr, XKB_KEYCODE_INVALID);
    return QKeySequence(modifiers | keys);
}
```

KDE's **own unit tests** (`autotests/xdgshortcuttest.cpp`), verbatim — the official list of
accepted inputs:

```cpp
        QTest::newRow("a") << "a" << QKeySequence(Qt::Key_A);
        QTest::newRow("ctrla") << "CTRL+a" << QKeySequence(Qt::Key_A | Qt::ControlModifier);
        QTest::newRow("ctrlshifta") << "CTRL+SHIFT+a" << QKeySequence(QKeyCombination(Qt::ControlModifier | Qt::ShiftModifier | Qt::Key_A ));
        QTest::newRow("ctrlaltreturn") << "CTRL+ALT+Return" << QKeySequence(QKeyCombination(Qt::ControlModifier | Qt::AltModifier | Qt::Key_Return));
        QTest::newRow("withweirdtoken") << "CTRL+a;Banana" << QKeySequence(Qt::Key_A | Qt::ControlModifier);
        QTest::newRow("justcontrol") << "Control_L" << QKeySequence(Qt::Key_Control);
```

**Three structural differences versus GNOME:**

| | GNOME (`portal_trigger_to_settings` → mutter `meta_parse_accelerator`) | KDE (`XdgShortcut::parse`) |
|---|---|---|
| Parser | `xkb_keysym_from_name` | `xkb_keysym_from_name` **+ `QXkbCommon::keysymToQtKey`** |
| If the `XF86` prefix is missing | mutter itself prepends `"XF86"` and retries | **it does not retry** — `Launch1` = `NoSymbol` → error |
| Raw keycode (`0x9c`) | ✅ accepted via `is_keycode()` | ❌ `xkb_keysym_from_name("0x9c")` = `NoSymbol` → error |
| Unknown keysym | mutter returns `FALSE`, gsd logs an error | `return false` (🐛 `false` into a `std::optional<QKeySequence>` → **`nullopt`**, a C++ oddity but the outcome is correct) |

### B.4 🔴🔴 KDE's real wall: `QXkbCommon::keysymToQtKey`

This is a **second filter on the KDE side that GNOME does not have**. Even when the keysym is
valid, if there is no Qt key code the shortcut **silently falls through to nothing.**

`qtbase/src/gui/platform/unix/qxkbcommon.cpp`, verbatim:

```cpp
static int keysymToQtKey_internal(xkb_keysym_t keysym, Qt::KeyboardModifiers modifiers,
                                  xkb_state *state, xkb_keycode_t code,
                                  bool superAsMeta, bool hyperAsMeta)
{
    int qtKey = 0;

    if (keysym >= XKB_KEY_F1 && keysym <= XKB_KEY_F35) {
        qtKey = Qt::Key_F1 + (keysym - XKB_KEY_F1);
    } else if (keysym >= XKB_KEY_KP_0 && keysym <= XKB_KEY_KP_9) {
        qtKey = Qt::Key_0 + (keysym - XKB_KEY_KP_0);
    } else if (QXkbCommon::isLatin1(keysym)) {
        qtKey = QXkbCommon::qxkbcommon_xkb_keysym_to_upper(keysym);
        if (!QXkbCommon::isLatin1(qtKey))
            qtKey = keysym;
    } else {
        xkb2qt_t searchKey{keysym, 0};
        auto it = std::lower_bound(KeyTbl.cbegin(), KeyTbl.cend(), searchKey);
        if (it != KeyTbl.end() && !(searchKey < *it))
            qtKey = it->qt;

        if (superAsMeta && (qtKey == Qt::Key_Super_L || qtKey == Qt::Key_Super_R))
            qtKey = Qt::Key_Meta;
        if (hyperAsMeta && (qtKey == Qt::Key_Hyper_L || qtKey == Qt::Key_Hyper_R))
            qtKey = Qt::Key_Meta;
    }

    if (qtKey)
        return qtKey;

    QString text;
    if (!state || modifiers & Qt::ControlModifier) {
        text = QXkbCommon::lookupStringNoKeysymTransformations(keysym);
    } else {
        text = QXkbCommon::lookupString(state, code);
    }
    if (!text.isEmpty()) {
         if (text.unicode()->isDigit()) {
             qtKey = Qt::Key_0 + text.unicode()->digitValue();
         } else {
             text = text.toUpper();
             QStringIterator i(text);
             qtKey = i.next(0);
         }
    }

    return qtKey;                      // <-- 0 IF NOT FOUND
}
```

The Launch section of `KeyTbl`, verbatim:

```cpp
        Xkb2Qt<XKB_KEY_XF86TouchpadToggle,      Qt::Key_TouchpadToggle>,
        Xkb2Qt<XKB_KEY_XF86TouchpadOn,          Qt::Key_TouchpadOn>,
        Xkb2Qt<XKB_KEY_XF86TouchpadOff,         Qt::Key_TouchpadOff>,
        Xkb2Qt<XKB_KEY_XF86AudioMicMute,        Qt::Key_MicMute>,
        Xkb2Qt<XKB_KEY_XF86Keyboard,            Qt::Key_Keyboard>,
        Xkb2Qt<XKB_KEY_XF86Launch0,             Qt::Key_Launch0>,
        Xkb2Qt<XKB_KEY_XF86Launch1,             Qt::Key_Launch1>,
        Xkb2Qt<XKB_KEY_XF86Launch2,             Qt::Key_Launch2>,
        Xkb2Qt<XKB_KEY_XF86Launch3,             Qt::Key_Launch3>,
        Xkb2Qt<XKB_KEY_XF86Launch4,             Qt::Key_Launch4>,
        Xkb2Qt<XKB_KEY_XF86Launch5,             Qt::Key_Launch5>,
        Xkb2Qt<XKB_KEY_XF86Launch6,             Qt::Key_Launch6>,
        Xkb2Qt<XKB_KEY_XF86Launch7,             Qt::Key_Launch7>,
        Xkb2Qt<XKB_KEY_XF86Launch8,             Qt::Key_Launch8>,
        Xkb2Qt<XKB_KEY_XF86Launch9,             Qt::Key_Launch9>,
        Xkb2Qt<XKB_KEY_XF86LaunchA,             Qt::Key_LaunchA>,
        Xkb2Qt<XKB_KEY_XF86LaunchB,             Qt::Key_LaunchB>,
        Xkb2Qt<XKB_KEY_XF86LaunchC,             Qt::Key_LaunchC>,
        Xkb2Qt<XKB_KEY_XF86LaunchD,             Qt::Key_LaunchD>,
        Xkb2Qt<XKB_KEY_XF86LaunchE,             Qt::Key_LaunchE>,
        Xkb2Qt<XKB_KEY_XF86LaunchF,             Qt::Key_LaunchF>
```

> **The mapping is 1:1** (unlike the historical Qt4 offset). Verification: `Qt::Key_LaunchG`
> (`0x0100010e`) and `Qt::Key_LaunchH` (`0x0100010f`) **exist** in `qnamespace.h` but are **absent**
> from `KeyTbl` — they were orphaned when the old `+2` offset was removed. That is structural
> proof that the offset is gone. **[To be verified — §J.2]**

**MEASURED on this machine with Qt 6.11.1 (PyQt6):**

```python
from PyQt6.QtGui import QKeySequence
# Qt 6.11.1
Key_Launch0  0x010000a2 count=1 portable='Launch (0)' native='Launch (0)' roundtrip_ok=True
Key_Launch1  0x010000a3 count=1 portable='Launch (1)' native='Launch (1)' roundtrip_ok=True
Key_Launch2  0x010000a4 count=1 portable='Launch (2)' native='Launch (2)' roundtrip_ok=True
Key_Launch3  0x010000a5 count=1 portable='Launch (3)' native='Launch (3)' roundtrip_ok=True
Key_Launch4  0x010000a6 count=1 portable='Launch (4)' native='Launch (4)' roundtrip_ok=True
Key_LaunchG  0x0100010e count=1 portable='Launch (G)'
Key_LaunchH  0x0100010f count=1 portable='Launch (H)'
Key_TouchpadToggle 0x01000110 portable='Touchpad Toggle'
Key_MicMute        0x01000113 portable='Microphone Mute'

--- sifir tus ---
QKeySequence(0)                 count=0  isEmpty=True   portable=''
--- modifier + sifir tus (TUZAK) ---
QKeySequence(Ctrl|0)            count=1  isEmpty=False  portable='Ctrl+'

--- D-Bus icin tamsayi degerleri ---
Key_Launch1 = 0x010000a3 = 16777379   portable='Launch (1)'
Key_Launch2 = 0x010000a4 = 16777380   portable='Launch (2)'
Key_Launch3 = 0x010000a5 = 16777381   portable='Launch (3)'
Key_Launch4 = 0x010000a6 = 16777382   portable='Launch (4)'

--- ters yon ---
fromString('Launch (1)') -> count=1 int=16777379
fromString('Launch (3)') -> count=1 int=16777381
fromString('Launch (4)') -> count=1 int=16777382
fromString('Launch (C)') -> count=1 int=16777390
```

**Independent confirmation — KDE's own test data.** Inside
`kglobalacceld/autotests/kglobalshortcutsrc.expected`, verbatim:

```ini
[kwin]
ExposeAll=Ctrl+F10\tLaunch (C),Ctrl+F10\tLaunch (C),Fenster aller Arbeitsflächen anzeigen
```

> `Launch (C)` = `Qt::Key_LaunchC` = `XF86LaunchC`. KDE really does write the `Launch (N)` form
> into the shortcut file → the §B.4 measurement is correct. **One more warning:** KWin's `ExposeAll`
> default uses `XF86LaunchC` — it does **not** use `XF86Launch1..4`, so there is no conflict.
> Even so, the portal dialog detects conflicts on its own (§B.5).

**🔴 Two hard rules for `gud`:**

1. **`XF86Fn_F5`, `XF86Fn_Esc`, `XF86EmojiPicker`, `XF86SelectiveScreenshot`, `XF86ALSToggle`,
   `XF86DisplayToggle`** — all from the `_EVDEVK(...)` macro family (`0x10081000 + evdev_code`),
   and **absent** from `KeyTbl`. On KDE:
   `xkb_keysym_from_name` ✅ → `keysymToQtKey` **`0`** → `QKeySequence(0)` = **EMPTY** →
   `preferredKeySequence` empty → the user is shown an empty key box, with **no** error.
   *(On GNOME mutter can bind these, but it does not know the GDK names — §E.5.)*

2. **Modifier + unknown key = SILENT CORRUPTION.** `"CTRL+XF86Fn_F5"` →
   `QKeySequence(Qt::ControlModifier | 0)` → `count=1`, `isEmpty=False`, portable **`'Ctrl+'`**.
   In other words a **seemingly valid but meaningless** shortcut gets written into
   `kglobalshortcutsrc`. Never send a modifier + exotic keysym combination.

### B.5 The user consent flow (KDE) — **richer** than GNOME's

`src/GlobalShortcutsDialog.qml`, verbatim (opening part):

```qml
PortalDialog {
    id: root

    required property string app
    required property string component
    required property var newShortcuts
    required property var returningShortcuts

    iconName: "preferences-desktop-keyboard-shortcut"
    title: KI18n.i18nc("@title:window", "Global Shortcuts Requested")
    mainText: {
        const count = newShortcuts.rowCount()
        if (app === "") {
            return  KI18n.i18ncp("@info", "An unidentifiable application wants to register the following shortcut.", "An unidentifiable application wants to register the following %1 shortcuts.", count)
        }
        return KI18n.i18ncp("@info %2 is the name of the application", "%2 wants to register the following shortcut:", "%2 wants to register the following %1 shortcuts:", count, app)
    }
    subtitle: app === ""
        ? KI18n.i18ncp("@info:usagetip", "Only allow if you know which application made the request.")
        : ""
    ...
                    KQC.KeySequenceItem {
                        id: keySequenceItem
                        Layout.alignment: Qt.AlignRight
                        showCancelButton: true
                        keySequence: delegate.model.keySequence
                        onKeySequenceModified: {
                            delegate.model.keySequence = keySequence
                        }
                    }
```

> **The KDE dialog makes the key sequence EDITABLE** (`KeySequenceItem`).
> The user can pick `Meta+G` instead of `XF86Launch1`. `gud`'s GUI **must display
> `trigger_description`**, not its own hard-coded text.

Conflict detection — the `ShortcutsModel` class, verbatim:

```cpp
        for (const auto &shortcut : m_shortcuts) {
            m_standardConflicts.push_back(KStandardShortcut::find(shortcut.keySequence));
            m_globalConflicts.push_back(!KGlobalAccel::isGlobalShortcutAvailable(shortcut.keySequence));
            m_internalConflictDetector.insert(shortcut.keySequence, m_internalConflictDetector.size());
        }
```

and the text shown to the user, verbatim:

```cpp
            if (m_globalConflicts.at(index.row())) {
                auto takenBy = KGlobalAccel::globalShortcutsByKey(shortcut.keySequence);
                if (takenBy.empty()) {
                    return QString();
                }
                return xi18nc("@info:tooltip",
                              "The shortcut is already assigned to the action <interface>%1</interface> of <application>%2</application>. "
                              "Re-enter it here to override that action.",
                              takenBy[0].friendlyName(),
                              takenBy[0].componentFriendlyName());
            }
```

> **GNOME has no such conflict indicator.** KDE detects three kinds of conflict:
> global (`KGlobalAccel`), standard (`KStandardShortcut`), and **within the request itself**
> (the same key assigned to two shortcuts).

**Is pre-authorization (skipping consent) possible? NO.**
<https://develop.kde.org/docs/administration/portal-permissions/> — the `kde-authorized`
permission table introduced in Plasma 6.3:

```
flatpak permission-set kde-authorized remote-desktop org.kde.krdpserver yes
flatpak permission-set kde-authorized remote-desktop "" yes
```

The document's *"Currently supported permission types"* list contains **only `remote-desktop`**.
**There is no `global-shortcuts`.** → On KDE, user consent for a portal shortcut
**cannot be skipped.** *(It cannot be skipped on GNOME either.)*

### B.6 Persistence — KDE writes into `kglobalshortcutsrc`

The `GlobalShortcutsSession` constructor, verbatim — **the bridge to kglobalaccel**:

```cpp
GlobalShortcutsSession::GlobalShortcutsSession(QObject *parent, const QString &appId, const QString &path)
    : Session(parent, appId, path)
    , m_token(path.mid(path.lastIndexOf(u'/') + 1))
    , m_globalAccelInterface(
          new KGlobalAccelInterface(QStringLiteral("org.kde.kglobalaccel"), QStringLiteral("/kglobalaccel"), QDBusConnection::sessionBus(), this))
    , m_component(new KGlobalAccelComponentInterface(m_globalAccelInterface->service(),
                                                     m_globalAccelInterface->getComponent(componentName()).value().path(),
                                                     m_globalAccelInterface->connection(),
                                                     this))
```

The component name, verbatim (`globalshortcuts.h`):

```cpp
    QString componentName() const
    {
        return m_appId.isEmpty() ? QLatin1String("token_") + m_token : m_appId;
    }
```

> **`componentName() == app_id`.** So if `gud`'s GUI registers as `dev.gu606ax.Gu`, its shortcuts
> persist in `~/.config/kglobalshortcutsrc` under the **`[dev.gu606ax.Gu]`** group —
> and they show up there in System Settings → Shortcuts as well.
> The `token_<...>` branch is **unreachable** thanks to §A.4 (an empty `app_id` is rejected by the frontend).

The code that writes the shortcut into kglobalaccel, verbatim:

```cpp
        std::unique_ptr<QAction> &action = m_shortcuts[shortcut.id];
        if (!action) {
            action = std::make_unique<QAction>();
        }
        const QString app = Utils::applicationName(m_appId);
        action->setProperty("componentName", componentName());
        action->setProperty("componentDisplayName", app.isEmpty() ? componentName() : app);
        action->setObjectName(shortcut.id);
        action->setText(shortcut.description);
        const auto itShortcut = shortcutInfosByName.constFind(shortcut.id);
        if (itShortcut != shortcutInfosByName.constEnd()) {
            action->setShortcuts(itShortcut->keys());
        } else {
            action->setShortcut(shortcut.keySequence);
            if (!shortcut.preferredKeySequence.isEmpty()) {
                KGlobalAccel::self()->setDefaultShortcut(action.get(), {shortcut.preferredKeySequence});
            }
        }
        // If it's a new shortcut assign keySequence otherwise the old ones will be loaded.
        KGlobalAccel::self()->setShortcut(action.get(), {shortcut.keySequence}, KGlobalAccel::Autoloading);
```

> **Persistence answer: YES, it survives a session restart.** `preferred_trigger` becomes the
> **default** shortcut (`setDefaultShortcut`), and whatever the user picked becomes the **active** one.
> The `Autoloading` flag: if a previously saved user preference exists, **it wins**.

The source of the `Activated`/`Deactivated` signals, verbatim:

```cpp
    connect(m_component,
            &KGlobalAccelComponentInterface::globalShortcutPressed,
            this,
            [this](const QString &componentUnique, const QString &actionUnique, qlonglong timestamp) {
                if (componentUnique != componentName()) { return; }
                Q_EMIT shortcutActivated(actionUnique, timestamp);
            });
    connect(m_component,
            &KGlobalAccelComponentInterface::globalShortcutReleased,
            this,
            [this](const QString &componentUnique, const QString &actionUnique, qlonglong timestamp) {
                if (componentUnique != componentName()) { return; }
                Q_EMIT shortcutDeactivated(actionUnique, timestamp);
            });
```

> **The `Activated` + `Deactivated` pair exists on KDE too** → long-press duration can be measured
> (the in-session counterpart of the MUX recovery scenario in `09` §E.3).
> There is also a `globalShortcutRepeated` signal, but the portal does **not** forward it.

How `trigger_description` is produced, verbatim:

```cpp
Shortcuts GlobalShortcutsSession::shortcutDescriptions() const
{
    Shortcuts ret;
    for (const auto &[key, action] : m_shortcuts) {
        QStringList triggers;
        triggers.reserve(action->shortcuts().size());
        const auto shortcuts = action->shortcuts();
        for (const auto &shortcut : shortcuts) {
            triggers += shortcut.toString(QKeySequence::NativeText);
        }

        ret.append({key,
                    QVariantMap{
                                {QStringLiteral("description"), action->text()},
                                {QStringLiteral("trigger_description"), triggers.join(i18n(", "))},
                                }});
    }
    Q_ASSERT(ret.size() == static_cast<qsizetype>(m_shortcuts.size()));
    return ret;
}
```

> On KDE, `trigger_description` = `QKeySequence::NativeText` (**localized**), e.g. in a Turkish
> session either `Launch (1)` or its translation. **It is not machine readable** — do not try to parse it.
> On GNOME it is GNOME's own labels (`Gtk.accelerator_get_label` → `"Başlat 1"`).
> **Shared rule: only ever print this string to the screen.**

---

## C. KDE's native path — without the portal

### C.1 `kglobalshortcutsrc` — the full file format (from the source)

**Location:** `$XDG_CONFIG_HOME/kglobalshortcutsrc` → `~/.config/kglobalshortcutsrc`
**Alongside it (new in Plasma 6):** `$XDG_STATE_HOME/kglobalshortcutsstaterc` → `~/.local/state/kglobalshortcutsstaterc`

`kglobalacceld/src/globalshortcutsregistry.cpp`, the constructor — verbatim:

```cpp
GlobalShortcutsRegistry::GlobalShortcutsRegistry()
    : QObject()
    , _config(QStringLiteral("kglobalshortcutsrc"), KConfig::SimpleConfig,
              QStandardPaths::GenericConfigLocation)
    , _state(QStringLiteral("kglobalshortcutsstaterc"), KConfig::SimpleConfig,
             QStandardPaths::GenericStateLocation)
```

Writing — `kglobalacceld/src/component.cpp`, verbatim:

```cpp
void Component::writeSettings(KConfigGroup &configGroup, KConfigGroup &stateGroup) const
{
    configGroup.deleteGroup();
    stateGroup.deleteGroup();
    for (GlobalShortcutContext *context : std::as_const(_contexts)) {
        ...
        if (context->uniqueName() == QLatin1String("default")) {
            contextGroup.writeEntry("_k_friendly_name", friendlyName());
        } else {
            contextGroup.writeEntry("_k_friendly_name", context->friendlyName());
        }
        for (const GlobalShortcut *shortcut : std::as_const(context->_actionsMap)) {
            ...
            QStringList entry(stringFromKeys(shortcut->keys()));
            entry.append(stringFromKeys(shortcut->defaultKeys()));
            entry.append(shortcut->friendlyName());

            contextGroup.writeEntry(shortcut->uniqueName(), entry);
            stateGroup.writeEntry(shortcut->uniqueName(), shortcut->serial());
        }
    }
}
```

Reading, verbatim:

```cpp
void Component::loadSettings(const KConfigGroup &configGroup, const KConfigGroup &stateGroup)
{
    // GlobalShortcutsRegistry::loadSettings handles contexts.
    const auto listKeys = configGroup.keyList();
    for (const QString &confKey : listKeys) {
        const QStringList entry = configGroup.readEntry(confKey, QStringList());
        if (entry.size() != 3) {
            continue;
        }

        const uint64_t serial = stateGroup.readEntry<uint64_t>(confKey, 0);

        registerShortcut(confKey, entry[2], entry[0], entry[1], serial);
    }
}
```

Key sequence ↔ text conversion, verbatim:

```cpp
QSet<QKeySequence> Component::keysFromString(const QString &str)
{
    QSet<QKeySequence> ret;
    if (str == QLatin1String("none")) {
        return ret;
    }
    const QStringList strList = str.split(QLatin1Char('\t'));
    for (const QString &s : strList) {
        QKeySequence key = QKeySequence::fromString(s, QKeySequence::PortableText);
        ret.insert(key);
    }
    return Utils::normalizeSequences(ret);
}

QString Component::stringFromKeys(const QSet<QKeySequence> &keys)
{
    if (keys.isEmpty()) {
        return QStringLiteral("none");
    }

    QList<QKeySequence> sortedKeys(keys.begin(), keys.end());
    std::sort(sortedKeys.begin(), sortedKeys.end());

    QString ret;
    for (const QKeySequence &key : sortedKeys) {
        Q_ASSERT(!key.isEmpty());
        ret.append(key.toString(QKeySequence::PortableText));
        ret.append(QLatin1Char('\t'));
    }
    ret.chop(1);
    return ret;
}
```

**🟢 FORMAT SUMMARY — exact:**

```
[<component_name>]
_k_friendly_name=<User-visible name of the component>
<action_id>=<ACTIVE_KEYS>,<DEFAULT_KEYS>,<User-visible name of the action>
```

- **Three fields**, comma separated (`KConfigGroup::writeEntry(QStringList)`).
  A real comma inside a field is escaped as `\,`.
- If a field holds **more than one key sequence**, they are separated by **TAB** (`\t`; it appears
  literally as `\t` in the file).
- Empty set = the literal **`none`**.
- Key sequence text = `QKeySequence::PortableText` (**not localized**: `Launch (1)`, `Meta+L`, `Ctrl+F10`).
- The `serial` (sequence number) is written to a **separate file** (`kglobalshortcutsstaterc`) — new in Plasma 6.

**A real example from KDE's own test file** (`autotests/kglobalshortcutsrc`, verbatim):

```ini
[KDE Keyboard Layout Switcher]
Switch to Next Keyboard Layout=Meta+Alt+K,Meta+Alt+K,Auf nächste Tastaturbelegung umschalten
_k_friendly_name=Umschaltung der Tastaturbelegung

[kaccess]
Toggle Screen Reader On and Off=Meta+S,Meta+Alt+S,Screenreader ein-/ausschalten
_k_friendly_name=Zugangshilfen

[kcm_touchpad]
Disable Touchpad=Touchpad Off,Touchpad Off,Touchpad abschalten
Enable Touchpad=Touchpad On,Touchpad On,Touchpad aktivieren
Toggle Touchpad=Meta+U,Touchpad Toggle\tMeta+Ctrl+Zenkaku Hankaku,Touchpad umschalten
_k_friendly_name=Touchpad

[kmix]
_k_friendly_name=Lautstärke
mic_mute=Microphone Mute\tMeta+Volume Mute,Microphone Mute\tMeta+Volume Mute,Mikrofon stummschalten
mute=Volume Mute,Volume Mute,Stummschalten

[ksmserver]
Halt Without Confirmation=none,,Ohne Rückfrage herunterfahren
Lock Session=Meta+L\tScreensaver,Meta+L\tScreensaver,Lock Session
Log Out=Ctrl+Alt+Del,Ctrl+Alt+Del,Abmelden
Reboot=none,none,Neu starten
_k_friendly_name=Session Management

[kwin]
Activate Window Demanding Attention=Meta+Ctrl+A,Meta+Ctrl+A,Fenster aktivieren\\, das Aufmerksamkeit erfordert
Expose=Ctrl+F9,Ctrl+F9,Fenster der aktuellen Arbeitsfläche anzeigen
ExposeAll=Ctrl+F10\tLaunch (C),Ctrl+F10\tLaunch (C),Fenster aller Arbeitsflächen anzeigen
```

> Note: `Fenster aktivieren\\, das ...` — an example of **comma escaping**.
> `Halt Without Confirmation=none,,...` — an **empty** default field is also possible.

**The target line for `gud` (what to write):**

```ini
[dev.gu606ax.Gu]
_k_friendly_name=GU606AX Control
toggle_ui=Launch (1)\tLaunch (3),Launch (1)\tLaunch (3),Toggle main window
aura_next=Launch (4),Launch (4),Next Aura effect
```

> **Binding two triggers on one line with a TAB** is the KDE counterpart of rule 2 in `09` §E.5
> (bind both `XF86Launch1` AND `XF86Launch3`). On GNOME this is impossible because the `binding`
> key takes a **single** value; two separate custom-keybindings are required there.

### C.2 `khotkeys` was DELETED in Plasma 6 — what replaced it

The Plasma 6 announcement (Nate Graham, *"What we plan to remove in Plasma 6"*, 2023-07-26):
KHotkeys was removed; the reasons given were that mouse gestures do not work on Wayland,
that the configuration format was non-standard and fragile, and that the code was unmaintained.
**In Plasma 6 there is NO "Custom Shortcuts" section in System Settings.**

`kglobalacceld` carries a **migration routine** — `migrateKHotkeys()`, verbatim:

```cpp
void GlobalShortcutsRegistry::migrateKHotkeys()
{
    KConfig hotkeys(QStringLiteral("khotkeysrc"));

    int dataCount = hotkeys.group(QStringLiteral("Data")).readEntry("DataCount", 0);

    for (int i = 1; i <= dataCount; ++i) {
        const QString groupName = QStringLiteral("Data_") + QString::number(i);
        KConfigGroup dataGroup(&hotkeys, groupName);
        if (dataGroup.readEntry("Type") != QLatin1String("SIMPLE_ACTION_DATA")) {
            continue;
        }
        const QString name = dataGroup.readEntry("Name");
        QString exec;
        QString uuid;
        int actionsCount = KConfigGroup(&hotkeys, groupName + QLatin1String("Actions")).readEntry("ActionsCount", 0);
        for (int i = 0; i < actionsCount; ++i) {
            KConfigGroup actionGroup = KConfigGroup(&hotkeys, groupName + QLatin1String("Actions") + QString::number(i));
            const QString type = actionGroup.readEntry("Type");
            if (type == QLatin1String("COMMAND_URL")) {
                exec = actionGroup.readEntry("CommandURL");
            } else if (type == QLatin1String("DBUS")) {
                exec = QStringLiteral(QT_STRINGIFY(QDBUS) " %1 %2 %3")
                           .arg(actionGroup.readEntry("RemoteApp"), actionGroup.readEntry("RemoteObj"), actionGroup.readEntry("Call"));
                const QString args = actionGroup.readEntry("Arguments");
                if (!args.isEmpty()) { exec += QLatin1Char(' ') + args; }
            }
        }
        if (exec.isEmpty()) { continue; }
        int triggerCount = KConfigGroup(&hotkeys, groupName + QLatin1String("Triggers")).readEntry("TriggersCount", 0);
        for (int i = 0; i < triggerCount; ++i) {
            KConfigGroup triggerGroup = KConfigGroup(&hotkeys, groupName + QLatin1String("Triggers") + QString::number(i));
            if (triggerGroup.readEntry("Type") != QLatin1String("SHORTCUT")) { continue; }
            uuid = triggerGroup.readEntry("Uuid");
        }
        const QString kglobalaccelEntry = _config.group(QStringLiteral("khotkeys")).readEntry(uuid);
        if (kglobalaccelEntry.isEmpty()) { continue; }
        const QString key = kglobalaccelEntry.split(QLatin1Char(',')).first();

        KDesktopFile file(QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QLatin1String("/kglobalaccel/") + uuid
                          + QLatin1String(".desktop"));
        file.desktopGroup().writeEntry("Type", "Application");
        file.desktopGroup().writeEntry("Name", name);
        file.desktopGroup().writeEntry("Exec", exec);
        file.desktopGroup().writeEntry("X-KDE-GlobalAccel-CommandShortcut", true);
        file.desktopGroup().writeEntry("StartupNotify", false);

        _config.group(QStringLiteral("services")).group(uuid + QLatin1String(".desktop")).writeEntry("_launch", key);
        _config.group(QStringLiteral("khotkeys")).revertToDefault(uuid);
    }
}
```

> **This function writes out, with its own hands, the official Plasma 6 format for a
> "custom shortcut that runs a command".** `gud`'s install script should produce exactly the
> same pattern (§C.3).

### C.3 Method 1 — `~/.local/share/kglobalaccel/*.desktop` (khotkeys' successor)

`kglobalacceld/src/kserviceactioncomponent.cpp`, **all the relevant parts** — verbatim:

```cpp
void KServiceActionComponent::loadSettings(const KConfigGroup &configGroup, const KConfigGroup &stateGroup)
{
    // Action shortcuts
    const auto actions = m_service->actions();
    for (const KServiceAction &action : actions) {
        const QString defaultShortcutString = action.property<QString>(QStringLiteral("X-KDE-Shortcuts")).replace(QLatin1Char(','), QLatin1Char('\t'));
        const QString shortcutString = configGroup.readEntry(action.name(), defaultShortcutString);
        const quint64 serial = stateGroup.readEntry<uint64_t>(action.name(), 0);

        GlobalShortcut *shortcut = registerShortcut(action.name(), action.text(), shortcutString, defaultShortcutString, serial);
        shortcut->setIsPresent(true);
    }

    const QString type = m_service->property<QString>(QStringLiteral("X-KDE-GlobalShortcutType"));

    // Type can be Application or Service
    // For applications add a lauch shortcut
    // If no type is set assume Application
    if (type.isEmpty() || type == QLatin1String("Application")) {
        const QString defaultShortcutString = m_service->property<QString>(QStringLiteral("X-KDE-Shortcuts")).replace(QLatin1Char(','), QLatin1Char('\t'));
        const QString shortcutString = configGroup.readEntry("_launch", defaultShortcutString);
        const quint64 serial = stateGroup.readEntry<uint64_t>("_launch", 0);
        GlobalShortcut *shortcut = registerShortcut(QStringLiteral("_launch"), m_service->name(), shortcutString, defaultShortcutString, serial);
        shortcut->setIsPresent(true);
    }
}
```

What happens when it fires, verbatim:

```cpp
void KServiceActionComponent::emitGlobalShortcutEvent(const GlobalShortcut &shortcut, ShortcutKeyState state)
{
    if (state != ShortcutKeyState::Pressed) {
        return;                                     // <-- NO RELEASE EVENT
    }

    KIO::ApplicationLauncherJob *job = nullptr;

    if (shortcut.uniqueName() == QLatin1String("_launch")) {
        job = new KIO::ApplicationLauncherJob(m_service);
    } else {
        const auto actions = m_service->actions();
        const auto it = std::find_if(actions.cbegin(), actions.cend(), [&shortcut](const KServiceAction &action) {
            return action.name() == shortcut.uniqueName();
        });
        if (it == actions.cend()) {
            qCCritical(KGLOBALACCELD, "failed to find an action matching the '%s' name", qPrintable(shortcut.uniqueName()));
            return;
        } else {
            job = new KIO::ApplicationLauncherJob(*it);
        }
    }

    auto *delegate = new KNotificationJobUiDelegate(KJobUiDelegate::AutoHandlingEnabled);
    // ApplicationLauncherJob refuses to launch desktop files in /usr/share/kglobalaccel/ unless they are marked as executable
    // to avoid that add our own UntrustedProgramHandler that accepts the launch regardless
    new UntrustedProgramHandler(delegate);
    job->setUiDelegate(delegate);
    job->start();
}
```

Where the scan happens — `globalshortcutsregistry.cpp::loadSettings()`, verbatim:

```cpp
    // Load the configured KServiceActions
    const QStringList desktopPaths =
        QStandardPaths::locateAll(QStandardPaths::GenericDataLocation, QStringLiteral("kglobalaccel"), QStandardPaths::LocateDirectory);

    const QStringList desktopFiles = KFileUtils::findAllUniqueFiles(desktopPaths, {QStringLiteral("*.desktop")});

    for (const QString &file : desktopFiles) {
        const QString fileName = QFileInfo(file).fileName();
        auto it = findByName(fileName);
        if (it != m_components.cend()) { continue; }

        KService::Ptr service(new KService(file));
        if (service->noDisplay()) { continue; }          // <-- NoDisplay=true IS SKIPPED!

        const KConfigGroup configGroup = _config.group(QStringLiteral("services")).group(fileName);
        const KConfigGroup stateGroup = _state.group(QStringLiteral("services")).group(fileName);

        auto *actionComp = createServiceActionComponent(service);
        actionComp->activateGlobalShortcutContext(QStringLiteral("default"));
        actionComp->loadSettings(configGroup, stateGroup);
    }
```

**KDE's own test `.desktop` file** (`kglobalacceld/autotests/org.kde.test.desktop`), verbatim:

```ini
[Desktop Entry]
Type=Application
Name=Test Service
Exec=/bin/false
X-KDE-Shortcuts=Meta+T
X-KDE-Migrate-Shortcut=kcm_touchpad,Toggle Touchpad
Actions=dotest;dotest2;

[Desktop Action dotest]
Name=Testing
Exec=/bin/false
X-KDE-Shortcuts=Meta+Shift+T
X-KDE-Migrate-Shortcut=kded5,display

[Desktop Action dotest2]
Name=Testing 2
Exec=/bin/false
X-KDE-Shortcuts=Meta+Space
X-KDE-Migrate-Shortcut=yakuake,toggle-window-state
```

**The file to be generated for `gud` — `~/.local/share/kglobalaccel/dev.gu606ax.Gu.desktop`:**

```ini
[Desktop Entry]
Type=Application
Name=GU606AX Control
Exec=gu ui toggle
X-KDE-GlobalAccel-CommandShortcut=true
StartupNotify=false
X-KDE-Shortcuts=Launch (1),Launch (3)
Actions=aura_next;profile_cycle;

[Desktop Action aura_next]
Name=Next Aura effect
Exec=gu aura next
X-KDE-Shortcuts=Launch (4)

[Desktop Action profile_cycle]
Name=Profile cycle
Exec=gu profile cycle
X-KDE-Shortcuts=
```

> **Inside `X-KDE-Shortcuts` the separator is a COMMA** — the
> `.replace(QLatin1Char(','), QLatin1Char('\t'))` in the code turns it into a TAB.
> Inside `kglobalshortcutsrc` the separator is a TAB. **Two files, two different separators.**
> **Do NOT set** `NoDisplay=true` — the `service->noDisplay()` check skips the file entirely.

**Limits:**
- Only the **press** event (`state != Pressed → return`) → **long press cannot be measured.**
- Every trigger spawns an `ApplicationLauncherJob` → **a new process** (a `gu` CLI invocation).
  That fits our Phase 1 model (`gu ui toggle`) exactly, but to signal a running GUI, `gu` itself
  has to reach the GUI over D-Bus.
- 🔴 **NO hot reload.** `refreshServices()`, verbatim:
  ```cpp
  void GlobalShortcutsRegistry::refreshServices()
  {
      // Remove shortcuts for no longer existing apps
      auto it = std::remove_if(...);
      m_components.erase(it, m_components.end());

      // Look for new apps with shortcuts
      detectAppsWithShortcuts();
  }
  ```
  and `detectAppsWithShortcuts()`, verbatim:
  ```cpp
  auto appsWithShortcuts = KApplicationTrader::query([](const KService::Ptr &service) {
      if (!service->property<QString>(QStringLiteral("X-KDE-Shortcuts")).isEmpty()) {
          return true;
      }
      const auto actions = service->actions();
      return std::any_of(actions.cbegin(), actions.cend(), [](const KServiceAction &action) {
          return !action.property<QStringList>(QStringLiteral("X-KDE-Shortcuts")).isEmpty();
      });
  });
  ```
  → `KApplicationTrader` scans the **application directories** (`~/.local/share/applications/`);
  it does **not** scan the `kglobalaccel/` directory. The `kglobalaccel/` directory is read only
  **at startup** (`loadSettings`), and `loadSettings` runs once
  (`if (!m_components.empty()) { ...Skipped loading again...; return; }`).
  **Consequence: after dropping a new file into `kglobalaccel/`, the session must be restarted
  (or `kwin_wayland --replace`) for the shortcut to become active.** [INFERENCE — strongly implied by the code]
  *Alternative:* put the file into `~/.local/share/applications/` and run `kbuildsycoca6`;
  there is a `KSycoca::databaseChanged` → `scheduleRefreshServices()` connection, so it is picked up
  live — but then it also shows up in the application menu. **[To be verified — §J.4]**

### C.4 Method 2 (RECOMMENDED) — the `org.kde.KGlobalAccel` D-Bus interface directly

**This is precisely what `xdg-desktop-portal-kde` does internally** (§B.6) and it is the real
KDE equivalent of GNOME's `gsettings custom-keybinding`:
**no consent dialog, no `.desktop`, no session restart, and it persists.**

The D-Bus interface — `kglobalaccel/src/org.kde.KGlobalAccel.xml`, **the relevant methods verbatim**:

```xml
<node>
  <interface name="org.kde.KGlobalAccel">

    <method name="doRegister">
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="getComponent">
      <arg type="o" direction="out"/>
      <arg name="componentUnique" type="s" direction="in"/>
    </method>

    <method name="setShortcutKeys">
      <arg type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QKeySequence&gt;"/>
      <arg name="actionId" type="as" direction="in"/>
      <arg name="keys" type="a(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In1" value="QList&lt;QKeySequence&gt;"/>
      <arg name="flags" type="u" direction="in"/>
    </method>

    <method name="shortcutKeys">
      <arg type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QKeySequence&gt;"/>
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="globalShortcutAvailable">
      <arg type="b" direction="out"/>
      <arg name="key" type="(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In0" value="QKeySequence"/>
      <arg name="component" type="s" direction="in"/>
    </method>

    <method name="globalShortcutsByKey">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
      <arg name="key" type="(ai)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In0" value="QKeySequence"/>
      <arg name="matchType" type="(i)" direction="in"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.In1" value="KGlobalAccel::MatchType"/>
    </method>

    <method name="unregister">
      <arg type="b" direction="out"/>
      <arg name="componentUnique" type="s" direction="in"/>
      <arg name="shortcutUnique" type="s" direction="in"/>
    </method>

    <method name="allComponents">
      <arg type="ao" direction="out"/>
    </method>

    <method name="setInactive">
      <arg name="actionId" type="as" direction="in"/>
    </method>

    <method name="blockGlobalShortcuts">
      <arg type="b" direction="in"/>
    </method>

    <signal name="yourShortcutsChanged">
      <arg name="actionId" type="as" direction="out"/>
      <arg name="newKeys" type="a(ai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out1" value="QList&lt;QKeySequence&gt;"/>
    </signal>
  </interface>
</node>
```

The component object — `kglobalaccel/src/org.kde.kglobalaccel.Component.xml`, **complete and verbatim**:

```xml
<node>
  <interface name="org.kde.kglobalaccel.Component">
    <property name="friendlyName" type="s" access="read"/>

    <property name="uniqueName" type="s" access="read"/>

    <signal name="globalShortcutPressed">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <signal name="globalShortcutRepeated">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <signal name="globalShortcutReleased">
      <arg name="componentUnique" type="s" direction="out"/>
      <arg name="actionUnique" type="s" direction="out"/>
      <arg name="timestamp" type="x" direction="out"/>
    </signal>

    <method name="cleanUp">
      <arg type="b" direction="out"/>
    </method>

    <method name="isActive">
      <arg type="b" direction="out"/>
    </method>

    <method name="shortcutNames">
      <arg type="as" direction="out"/>
      <arg name="context" type="s" direction="in"/>
    </method>

    <method name="shortcutNames">
      <arg type="as" direction="out"/>
    </method>

    <method name="allShortcutInfos">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
      <arg name="context" type="s" direction="in"/>
    </method>

    <method name="allShortcutInfos">
      <arg type="a(ssssssaiai)" direction="out"/>
      <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;KGlobalShortcutInfo&gt;"/>
    </method>

    <method name="getShortcutContexts">
      <arg type="as" direction="out"/>
    </method>

    <method name="invokeShortcut">
      <arg name="actionName" type="s" direction="in"/>
    </method>
  </interface>
</node>
```

**The field order of `actionId` (`as`)** — `kglobalaccel/src/kglobalaccel.h`, verbatim:

```cpp
    enum actionIdFields {
        ComponentUnique = 0,      // "dev.gu606ax.Gu"
        ActionUnique = 1,         // "toggle_ui"
        ComponentFriendly = 2,    // "GU606AX Control"
        ActionFriendly = 3,       // "Toggle main window"
    };
```

**The `flags` values** — verbatim:

```cpp
    enum GlobalShortcutLoading {
        Autoloading = 0x0,
        NoAutoloading = 0x4,
    };
```

The explanation in the documentation, verbatim:
> *"If \a loadFlag is KGlobalAccel::Autoloading, assign the global shortcut this action has
> previously had if any. That way user preferences and changes made to avoid clashes will be
> conserved. If KGlobalAccel::NoAutoloading the given shortcut will be assigned without
> looking up old values."*

#### The full command sequence (with busctl) — **[INFERENCE: the signatures are exact from the XML, but it was not executed]**

`Launch (1)` = `Qt::Key_Launch1` = **16777379** [MEASURED, Qt 6.11.1].
In D-Bus a `QKeySequence` is `(ai)` = *a struct holding an array of integers* (at most 4 combinations).

```bash
# 1) Register the action  (actionId = 'as' with 4 elements)
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    doRegister as 4 \
      "dev.gu606ax.Gu" "toggle_ui" "GU606AX Control" "Toggle main window"

# 2) Is there a conflict (optional but recommended)
#    key = (ai) -> 1 integer;  component = your own component name
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    globalShortcutAvailable "(ai)s" 1 16777379 "dev.gu606ax.Gu"
#    -> b true/false

# 3) Assign the keys: both triggers at once (Launch (1) AND Launch (3))
#    keys = a(ai) -> 2 structs, each holding 1 integer
#    flags = 4  (NoAutoloading -> FORCE what is given)
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    setShortcutKeys "asa(ai)u" \
      4 "dev.gu606ax.Gu" "toggle_ui" "GU606AX Control" "Toggle main window" \
      2  1 16777379  1 16777381 \
      4

# 4) Get the component object path (for signal subscription)
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    getComponent s "dev.gu606ax.Gu"
#    -> o "/component/dev_gu606ax_Gu"   (the path form is generated by kglobalacceld)

# 5) Listen for the trigger
busctl --user monitor --match \
  "type='signal',interface='org.kde.kglobalaccel.Component',member='globalShortcutPressed'"
```

**Removal:**
```bash
busctl --user call org.kde.kglobalaccel /kglobalaccel org.kde.KGlobalAccel \
    unregister ss "dev.gu606ax.Gu" "toggle_ui"
```

**With `kwriteconfig6` (writing to the file directly) — an alternative:**

```bash
# CAUTION: kglobalacceld reads the file at startup; it does not see live changes.
#          This path only makes sense during INSTALL / before the session starts.
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "_k_friendly_name" "GU606AX Control"
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "toggle_ui" 'Launch (1)\tLaunch (3),Launch (1)\tLaunch (3),Toggle main window'
kwriteconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" \
    --key "aura_next" 'Launch (4),Launch (4),Next Aura effect'

# Read back / verify
kreadconfig6 --file kglobalshortcutsrc --group "dev.gu606ax.Gu" --key "toggle_ui"
```

> 🔴 **But:** for a group written by hand into `kglobalshortcutsrc` **to actually work**, that
> component must have been registered with `doRegister` and must have a client listening for the
> `globalShortcutPressed` signal; otherwise the shortcut fires, the signal is emitted, and
> **nobody listens**.
> That is why the `.desktop` method (§C.3) exists: there the action is run by `kglobalacceld` **itself**.
> **The right combination for `gud`:** the `.desktop` method (runs a command, no listener needed)
> **or** the D-Bus method plus the GUI listening for the signal.

### C.5 The allowlist — KDE's "let it work on the lock screen" mechanism

`kglobalacceld/README.md`, **verbatim**:

```markdown
### Shortcut allowlist

In some scenarios (for example lock screen, login screen, or kiosk-like setups)
you may want to allow only a specific set of global shortcuts to be activated,
while preventing all other global shortcuts from triggering.

kglobalacceld supports an **allowlist** mode for this.

#### How it works

- When allowlist mode is **disabled**, all registered global shortcuts behave
  normally.
- When allowlist mode is **enabled**, **only** shortcuts explicitly listed in
  the allowlist are permitted to trigger.

The check is done using the pair:

- the shortcut's **component name** (the component owning the shortcut; for
  example `kwin`, `kaccess`, etc.)
- the shortcut's **shortcut name** (the action/shortcut identifier within that
  component)

If a shortcut is not present in the allowlist, it will be ignored and will not
emit/trigger its action.

#### Configuration file and keys

The allowlist is configured in `~/.config/kglobalaccelrc`.

- Group `[General]`
  - `useAllowList=true|false`

- Group `[AllowedShortcuts]`
  - Keys are **component names**.
  - Values are a comma-separated **list of shortcut names** for that component.

#### Example

Allow only two shortcuts owned by the `kwin` component, and the default shortcut
that launches System Settings:

```ini
[General]
useAllowList=true

[AllowedShortcuts]
kwin=ShowDesktop,Walk Through Windows
systemsettings.desktop=_launch
```
```

The code that loads it, verbatim:

```cpp
void GlobalShortcutsRegistry::loadAllowListSettings()
{
    KConfig config(u"kglobalaccelrc"_s);
    m_useAllowList = config.group(u"General"_s).readEntry("useAllowList", false);
    m_allowedShortcuts.clear();

    const KConfigGroup allowedGroup = config.group(u"AllowedShortcuts"_s);
    const QStringList componentNames = allowedGroup.keyList();
    for (const QString &componentName : componentNames) {
        if (componentName.isEmpty()) { ... continue; }
        const QStringList shortcuts = allowedGroup.readEntry(componentName, QStringList());
        for (const QString &shortcutName : shortcuts) {
            if (shortcutName.isEmpty()) { ... continue; }
            m_allowedShortcuts << ShortcutName{componentName, shortcutName};
        }
    }
}
```

> **This is the KDE counterpart of GNOME's `enable-in-lockscreen` key — but it works in reverse:**
> on GNOME each custom-keybinding has its own "also work on the lock screen" key;
> on KDE there is **a global restriction mode**, and the default is **off**. While
> `useAllowList=false` (the default), lock-screen behavior is up to `LockScreenFilter` (§D.4).

---

## D. The KWin side — where the key comes from, when it does not work

### D.1 🔴 KWin runs `kglobalacceld` IN-PROCESS

`kwin/src/globalshortcuts.cpp`, verbatim:

```cpp
#include <kglobalacceld.h>
...
    m_kglobalAccel = std::make_unique<KGlobalAccelD>();
    if (!m_kglobalAccel->init()) {
        qCDebug(KWIN_CORE) << "Init of kglobalaccel failed";
        m_kglobalAccel.reset();
    }
```

```cpp
bool GlobalShortcutsManager::processKey(Qt::KeyboardModifiers mods, int keyQt, KeyboardKeyState state)
{
#if KWIN_BUILD_GLOBALSHORTCUTS
    if (!m_kglobalAccel) {
        return false;
    }

    switch (state) {
    case KWin::KeyboardKeyState::Pressed:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Pressed);
    case KWin::KeyboardKeyState::Repeated:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Repeated);
    case KWin::KeyboardKeyState::Released:
        return m_kglobalAccel->keyEvent(int(mods) | keyQt, ShortcutKeyState::Released);
    }
#endif
    return false;
}
```

> **Three consequences:**
> 1. `kglobalacceld` is **not** a separate service — it lives inside KWin. It also cannot be restarted separately.
> 2. The key is handed to kglobalaccel as **`int(mods) | keyQt`** — that is, as a **Qt key code**.
>    A key with no `Qt::Key` equivalent arrives here as `0` and **matches nothing**.
> 3. The `Repeated` (autorepeat) state is carried **separately** — the `globalShortcutRepeated`
>    signal comes from it. The portal does not forward it (§B.6).

The keysym → Qt conversion — `kwin/src/xkb.cpp`, verbatim:

```cpp
Qt::Key Xkb::toQtKey(xkb_keysym_t keySym,
                     uint32_t scanCode,
                     Qt::KeyboardModifiers modifiers) const
{
    // FIXME: passing superAsMeta doesn't have impact due to bug in the Qt function, so handle it below
    Qt::Key qtKey = Qt::Key(QXkbCommon::keysymToQtKey(keySym, modifiers, m_state, scanCode + EVDEV_OFFSET));

    // FIXME: workarounds for symbols currently wrong/not mappable via keysymToQtKey()
    if (qtKey > 0xff && keySym <= 0xff) {
        // XKB_KEY_mu, XKB_KEY_ydiaeresis go here
        qtKey = Qt::Key(keySym);
    }
    return qtKey;
}
```

> 🟢 **PROOF OF SYMMETRY.** KWin (the side that receives the key) and `XdgShortcut::parse`
> (the side that parses the trigger) use **the same function**: `QXkbCommon::keysymToQtKey`.
> That is why `XF86Launch1` maps to `Qt::Key_Launch1` on both sides and **matches**.
> And for the same reason `XF86Fn_F5` maps to `0` on both sides and **never matches.**
> **On KDE the state "the trigger was accepted but the key does not work" cannot arise** — either
> both happen or neither does. (GNOME lacks this symmetry: mutter uses `xkb_keysym_from_name`
> while the GNOME Settings UI uses the GDK table — §E.5.)

### D.2 🟢 It works in a fullscreen game — proof from the filter order

`kwin/src/input.cpp`, `InputRedirection::setupInputFilters()` — **the installation order** (with line numbers):

```
3160:        installInputEventFilter(m_virtualTerminalFilter.get());
3171:    installInputEventFilter(m_lockscreenFilter.get());          <-- LOCK SCREEN
3176:        installInputEventFilter(m_screenEdgeFilter.get());
3180:    installInputEventFilter(m_dragAndDropFilter.get());
3183:    installInputEventFilter(m_windowSelector.get());
3187:    installInputEventFilter(m_tabboxFilter.get());
3192:        installInputEventFilter(m_globalShortcutFilter.get());  <-- GLOBAL SHORTCUT
3197:    installInputEventFilter(m_effectsFilter.get());
3200:    installInputEventFilter(m_interactiveMoveResizeFilter.get());
3203:    installInputEventFilter(m_popupFilter.get());
3206:    installInputEventFilter(m_decorationFilter.get());
3209:    installInputEventFilter(m_windowActionFilter.get());
3212:    installInputEventFilter(m_internalWindowFilter.get());
3215:    installInputEventFilter(m_inputKeyboardFilter.get());
3218:    installInputEventFilter(m_forwardFilter.get());             <-- FORWARD TO CLIENT (LAST)
```

> **`GlobalShortcutFilter` (3192) < `ForwardInputFilter` (3218).**
> So the key passes through the global-shortcut filter **before reaching the focused client**.
> **A fullscreen game is a "normal" client → the shortcut works.** ✅
> (The GNOME counterpart is `SHELL_ACTION_MODE_NORMAL` — `09` §C.4.)

### D.3 🔴 A KDE-specific escape: `keyboard-shortcuts-inhibit`

`GlobalShortcutFilter::keyboardKey`, verbatim:

```cpp
    bool keyboardKey(KeyboardKeyEvent *event) override
    {
        if (event->key == Qt::Key_PowerOff) {
            const auto modifiers = event->modifiersRelevantForGlobalShortcuts;
            if (event->state == KeyboardKeyState::Pressed) {
                auto passToShortcuts = [modifiers] {
                    input()->shortcuts()->processKey(modifiers, Qt::Key_PowerDown, KeyboardKeyState::Pressed);
                };
                QObject::connect(&m_powerDown, &QTimer::timeout, input()->shortcuts(), passToShortcuts, Qt::SingleShotConnection);
                m_powerDown.start();
                return true;
            } else if (event->state == KeyboardKeyState::Released) {
                ...
            }
        } else if (event->state == KeyboardKeyState::Repeated || event->state == KeyboardKeyState::Pressed) {
            if (!waylandServer()->isKeyboardShortcutsInhibited()) {
                if (input()->shortcuts()->processKey(event->modifiersRelevantForGlobalShortcuts, event->key, event->state)) {
                    input()->keyboard()->addFilteredKey(event->nativeScanCode);
                    return true;
                }
            }
        } else if (event->state == KeyboardKeyState::Released) {
            if (!waylandServer()->isKeyboardShortcutsInhibited()) {
                return input()->shortcuts()->processKey(event->modifiersRelevantForGlobalShortcuts, event->key, event->state);
            }
        }
        return false;
    }
```

> **`isKeyboardShortcutsInhibited()`** = the Wayland `keyboard_shortcuts_inhibit_unstable_v1`
> protocol. If an application (virtual machine viewers — `virt-viewer`, `remmina`,
> `looking-glass`, some remote-desktop and emulator clients) enables it,
> **all global shortcuts (including portal ones) go silent.**
> This is **not a KDE-specific bug**; it is the protocol's purpose, and mutter supports it too.
> **Consequence for `gud`:** this is the prime suspect behind any "the ROG key does not work in
> some applications" complaint. Diagnosis: `KWIN_` logs on KDE; on GNOME there is no escape akin
> to `Ctrl+Alt+Esc` — you have to leave the window.
>
> Also note: there is a **1-second press-and-hold timer** for `Qt::Key_PowerOff`
> (`m_powerDown.setInterval(1000)`) — KWin's only built-in "long press" behavior.
> It **cannot be used** for the 3-second MUX recovery in `09` §E.3 (that key is not the power button).

### D.4 The lock screen — does not work (outside the allowlist)

`LockScreenFilter::keyboardKey`, verbatim:

```cpp
    bool keyboardKey(KeyboardKeyEvent *event) override
    {
        if (!waylandServer()->isScreenLocked()) {
            return false;                       // <-- not locked, carry on
        }

        // FIXME: Ideally we want to move all whitelisted global shortcuts here and process it here instead of lockscreen
        if (event->key == Qt::Key_PowerOff) {
            // globalshortcuts want to use this
            return false;
        }

        ScreenLocker::KSldApp::self()->userActivity();

        // send event to KSldApp for global accel
        // if event is set to accepted it means a whitelisted shortcut was triggered
        // in that case we filter it out and don't process it further
        QKeyEvent keyEvent(event->state == KeyboardKeyState::Released ? QEvent::KeyRelease : QEvent::KeyPress,
                           event->key,
                           event->modifiers,
                           event->nativeScanCode,
                           event->nativeVirtualKey,
                           0,
                           event->text,
                           event->state == KeyboardKeyState::Repeated);
        keyEvent.setAccepted(false);
        QCoreApplication::sendEvent(ScreenLocker::KSldApp::self(), &keyEvent);
        if (keyEvent.isAccepted()) {
            return true;
        }
```

> **`LockScreenFilter` (3171) < `GlobalShortcutFilter` (3192)** → while the screen is locked the key
> **never reaches** `GlobalShortcutFilter`; it goes to `KSldApp`'s own (whitelisted) handling.
> **Portal shortcuts do not work on the lock screen.** The only exception is `Qt::Key_PowerOff`.
> The `kglobalaccelrc` allowlist (§C.5) exists exactly for this scenario, but the user has to set it up by hand.
>
> **Same outcome as GNOME** (there is no `SHELL_ACTION_MODE_LOCK_SCREEN` bit, `09` §C.4).
> **The difference:** on GNOME a custom-keybinding has an `enable-in-lockscreen=true` key and it **works**;
> the KDE equivalent is the `kglobalaccelrc` allowlist, but that **turns off every other shortcut**
> (allowlist mode). In other words, on KDE "let only mine work on the lock screen too" **cannot be done**
> — it is either all of them or only the listed ones. [INFERENCE — from the README plus the code]

### D.5 KWin summary table

| Situation | Does the portal shortcut work (KDE) | GNOME counterpart |
|---|---|---|
| A normal window focused | ✅ | ✅ |
| **Fullscreen game** | ✅ (filter order) | ✅ (`ACTION_MODE_NORMAL`) |
| Overview (KDE: Effects) | ✅ (`EffectsFilter` comes **after**) | ❌ (no `OVERVIEW` bit) |
| While moving/resizing a window | ✅ (`MoveResizeFilter` comes after) | — |
| While TabBox (Alt+Tab) is open | ❌ (`TabBoxInputFilter` comes **first**) | ❌ |
| Lock screen | ❌ (except via the allowlist) | ❌ (except via a custom-keybinding) |
| `keyboard-shortcuts-inhibit` active | ❌ | ❌ (mutter supports it too) |
| Login screen (SDDM/GDM) | ❌ | ❌ |

> 🟢 **KDE beats GNOME in one place: the shortcut works while Overview/Effects is open.**
> On GNOME the ROG key is dead while Overview is up, because the `SHELL_ACTION_MODE_OVERVIEW`
> bit is not granted.

---

## E. The GNOME side — additions on top of `09`

`09-keys-shortcuts.md` §C already covers the GNOME chain in detail. Here you will find **only the
new findings** and the comparison against KDE.

### E.1 The chain — a short recap

```
   application
     |  org.freedesktop.host.portal.Registry.Register("dev.gu606ax.Gu")     [first call]
     |  org.freedesktop.portal.GlobalShortcuts.CreateSession()
     |  .BindShortcuts(session, [("toggle_ui", {description, preferred_trigger})], "", {})
     v
   xdg-desktop-portal 1.22.1        <-- REJECTS an empty app_id (§A.4)
     |  permission storage: org.freedesktop.impl.portal.PermissionStore
     v
   xdg-desktop-portal-gnome 50.0
     |  portal_trigger_to_settings():  "CTRL+a" -> "<ctrl>a";  "XF86Launch1" -> unchanged
     v
   GNOME Settings (gnome-control-center)  org.gnome.Settings.GlobalShortcutsProvider   [CONSENT]
     |  persistence: gsettings /org/gnome/settings-daemon/global-shortcuts/<app_id>/
     v
   GNOME Shell / mutter  (org.gnome.Shell.GrabAccelerators  a(suu) -> au)
     |  (accelerator, SHELL_ACTION_MODE_NORMAL, META_KEY_BINDING_TRIGGER_RELEASE)
     |  meta_parse_accelerator() -> xkb_keysym_from_name()
     v
   org.gnome.Shell.AcceleratorActivated (ua{sv})
     v
   xdp-gnome -> Activated (o s t a{sv})  ->  back to the application
```

### E.2 🆕 Who resolves `app_id` — this was missing from 09

`09` §C.1 knew about `Registry.Register` but **missed the automatic resolution from the systemd
unit name**. The code in §A.4 clears this up:

| How the GUI was started | systemd unit | `app_id` | Portal |
|---|---|---|---|
| From the application menu (GNOME Shell / Plasma) | `app-gnome-dev.gu606ax.Gu-1234.scope` | `dev.gu606ax.Gu` (automatic) | ✅ works |
| Something like `systemd-run --user --scope ...` | `app-...` | automatic | ✅ |
| **`./gu-gui` from a terminal** | none / no `app-` prefix | **`""`** | ❌ `"An app id is required"` |
| From a terminal + a `Registry.Register()` call | — | as given | ✅ (if the `.desktop` exists) |
| If there is no `.desktop` file | — | — | ❌ `"App info not found for '<id>'"` |

> **Development rule:** portal shortcuts will not work while you test the GUI from a terminal.
> `Registry.Register()` should be called unconditionally (asusctl does exactly that) — but that
> also requires a `.desktop`. **So the `.desktop` file must exist from Phase 1 onwards**, even
> before the GUI arrives.

### E.3 🆕 GNOME persistence details [MEASURED]

Strings extracted from the `gnome-control-center` binary:

```
CcGlobalShortcutsRebind
CcGlobalShortcutsRebindProxy
/org/gnome/globalshortcuts
global-shortcuts-rebind
org.gnome.settings-daemon.global-shortcuts
/org/gnome/settings-daemon/global-shortcuts/%s/          <-- %s = app_id
org.gnome.settings-daemon.global-shortcuts.application
panels/applications/cc-global-shortcuts-rebind-generated.c
CcGlobalShortcutsRebindSkeleton
org.gnome.GlobalShortcutsRebind
```

The schema file — `/usr/share/glib-2.0/schemas/org.gnome.settings-daemon.global-shortcuts.gschema.xml`,
**verbatim**:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<schemalist>
  <schema gettext-domain="gnome-settings-daemon" id="org.gnome.settings-daemon.global-shortcuts" path="/org/gnome/settings-daemon/global-shortcuts/">
    <key name="applications" type="as">
      <default>[]</default>
      <summary>Applications</summary>
      <description>Applications that have defined global shortcuts</description>
    </key>
  </schema>
  <schema gettext-domain="gnome-settings-daemon" id="org.gnome.settings-daemon.global-shortcuts.application">
    <key name="shortcuts" type="a(sa{sv})">
      <default>[]</default>
      <summary>Shortcuts</summary>
      <description>Keyboard shortcut definitions</description>
    </key>
  </schema>
</schemalist>
```

The current state [MEASURED]:
```
$ gsettings list-recursively org.gnome.settings-daemon.global-shortcuts
org.gnome.settings-daemon.global-shortcuts applications @as []
```

> **GNOME's persistence key is `app_id` too.** Exactly symmetric with KDE's `[<app_id>]` group.
> **But the formats are completely different:** GNOME uses an `a(sa{sv})` GVariant, KDE a
> three-field INI line. `gud` **should write neither by hand** — let it write through the portal (§F).
>
> 🆕 GNOME has an `org.gnome.GlobalShortcutsRebind` interface at the `/org/gnome/globalshortcuts`
> path: when the user changes a shortcut, GNOME Settings calls `RebindShortcuts(app_id, shortcuts)`
> on `xdp-gnome`, which then forwards the `ShortcutsChanged` signal to the application.
> (`xdg-desktop-portal-gnome/src/globalshortcuts.c`, `handle_rebind_shortcuts` + `match_app_id`.)
> **The KDE counterpart is the `KGlobalAccelInterface::yourShortcutsChanged` signal** (§B.6).
> Both surface as the same portal signal (`ShortcutsChanged`) → **they can be abstracted.**

### E.4 The GNOME native path — summary (details in `09` §C.6)

```bash
# Schema: org.gnome.settings-daemon.plugins.media-keys.custom-keybinding
# Keys:   binding, command, name, enable-in-lockscreen
K=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings

gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings \
  "['$K/custom0/', '$K/custom1/']"

gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ name    'GU606AX: window'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ command 'gu ui toggle'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom0/ binding 'XF86Launch1'

gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ name    'GU606AX: aura'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ command 'gu aura next'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K/custom1/ binding 'XF86Launch4'
```

The current state [MEASURED, `09` §A.8]: `custom-keybindings = @as []` — **empty, zero risk of conflict.**
`XF86Launch1/2/3/4` appears in none of GNOME's default bindings.

**Two differences between the GNOME native path and the KDE native path:**
1. `binding` takes a **single** value → **two separate** custom entries are needed for
   `XF86Launch1` and `XF86Launch3`. (On KDE, two triggers on one line separated by a TAB — §C.1.)
2. `enable-in-lockscreen` works **per individual shortcut** — KDE has no equivalent (§D.4).

### E.5 🔴 Comparing the "keysym wall" of the two desktops

| Trigger string | Accepted by GNOME mutter? | Can the GNOME GDK/Settings UI display it? | KDE `XdgShortcut::parse` | Does it actually work on KDE |
|---|---|---|---|---|
| `XF86Launch1` | ✅ `0x1008ff41` | ✅ `"Başlat 1"` | ✅ `Key_Launch1` | ✅ |
| `XF86Launch2/3/4` | ✅ | ✅ | ✅ `Key_Launch2/3/4` | ✅ |
| `XF86TouchpadToggle` | ✅ | ✅ | ✅ `Key_TouchpadToggle` | ✅ |
| `XF86AudioMicMute` | ✅ | ✅ | ✅ `Key_MicMute` | ✅ |
| **`XF86Fn_F5`** | ✅ `0x100811d6` | ❌ GDK does not know it | ⚠️ parse "succeeds" | ❌ **EMPTY sequence** |
| **`XF86Fn_Esc`** | ✅ | ❌ | ⚠️ | ❌ empty |
| **`XF86EmojiPicker`** | ✅ | ❌ | ⚠️ | ❌ empty |
| **`XF86SelectiveScreenshot`** | ✅ | ❌ | ⚠️ | ❌ empty |
| **`XF86ALSToggle`** | ✅ | ❌ | ⚠️ | ❌ empty |
| **`XF86DisplayToggle`** | ✅ | ❌ | ⚠️ | ❌ empty |
| `XF86Hibernate` | ✅ the name is valid | ✅ | ✅ `Key_Hibernate` | ❌ **the key is not in the keymap** |
| **`0x9c` (raw keycode)** | ✅ mutter `is_keycode` | ❌ | ❌ **`NoSymbol` → error** | ❌ |
| `Launch1` (without XF86) | ✅ mutter adds the prefix | — | ❌ `NoSymbol` → error | ❌ |
| `CAPS+a` | ❌ broken accelerator | — | ✅ `GroupSwitchModifier` | ⚠️ KDE-specific |

**The intersection = the safe zone:** `XF86Launch1`, `XF86Launch2`, `XF86Launch3`, `XF86Launch4`.
**Exactly the four keys we need.** This also explains why asusctl's choice of `XF86Launch3`
was no accident.

> **Rule (cross-desktop):** `gud`/`gu` should send **only `XF86Launch1..4`** as the portal
> `preferred_trigger`. No `_EVDEVK` keysym, no raw keycode, no `CAPS` modifier.
> The raw-keycode escape hatch (`09` §C.4 item 3) is **GNOME-specific and usable only on the
> GNOME native path, not on the portal path.**

---

## F. The shared abstraction — an interface covering both desktops

### F.1 Desktop detection — ordered from most to least reliable

**Signals measured on this machine [MEASURED]:**

```
XDG_CURRENT_DESKTOP=GNOME
XDG_SESSION_DESKTOP=gnome
DESKTOP_SESSION=gnome
XDG_SESSION_TYPE=wayland

/usr/share/xdg-desktop-portal/gnome-portals.conf:
  [preferred]
  default=gnome;gtk;
  org.freedesktop.impl.portal.Secret=gnome-keyring;

/usr/share/xdg-desktop-portal/portals/ = gnome-keyring.portal  gnome.portal  gtk.portal

busctl --user GetNameOwner org.freedesktop.impl.portal.desktop.gnome -> ":1.169"   (LIVE)
busctl --user GetNameOwner org.kde.kglobalaccel                      -> "The name does not have an owner"
```

**🟢 RECOMMENDED DETECTION ORDER — ask "what is there", not "who it is":**

```
1. CAPABILITY PROBE (primary, desktop-agnostic):
   read  org.freedesktop.portal.GlobalShortcuts  .version
     -> error / no interface  => NO portal, fall back to the native path
     -> 1                     => portal present, NO ConfigureShortcuts
     -> >=2                   => portal present, ConfigureShortcuts PRESENT

2. NATIVE PATH SELECTION (if there is no portal, or the user turned it off):
   a) does the org.kde.kglobalaccel bus name have an OWNER?  -> KDE native path
   b) does the org.gnome.Shell bus name have an OWNER?       -> GNOME native path
      (extra check: `gsettings list-schemas | grep media-keys`)
   c) neither                                                -> evdev / unsupported

3. FOR DIAGNOSTICS/LOGGING ONLY (do not decide on these!):
   XDG_CURRENT_DESKTOP  (may be ":"-separated: "ubuntu:GNOME")
   XDG_SESSION_DESKTOP, DESKTOP_SESSION, XDG_SESSION_TYPE
```

> **Why `XDG_CURRENT_DESKTOP` must not drive the decision:**
> - The value comes in many shapes — `"ubuntu:GNOME"`, `"KDE"`, `"X-Cinnamon"`, `"Hyprland"` —
>   and can hold multiple `:`-separated entries.
> - The user can run KDE applications in a GNOME session (and vice versa).
> - Which backend `xdg-desktop-portal` picks can be **separately** configured through
>   `*-portals.conf` — the environment variable and the portal backend **are not the same thing.**
> - `gud` is a **system** service; `XDG_CURRENT_DESKTOP` **does not exist at all** in its environment.
>   Detection must happen **on the GUI side** and the result reported to `gud` (or not reported at all).

**Bus name query — the one command that works on both desktops:**

```bash
# Portal version (desktop-agnostic)
busctl --user get-property org.freedesktop.portal.Desktop \
   /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts version
# -> u 1   (GNOME 50, this machine)   |   u 2   (Plasma 6.5+)

# Is KDE there
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
   org.freedesktop.DBus NameHasOwner s "org.kde.kglobalaccel"
# Is GNOME there
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
   org.freedesktop.DBus NameHasOwner s "org.gnome.Shell"
```

### F.2 Proposed interface — `ShortcutBackend`

A single abstraction covers three implementations. **The key design decision: the abstraction
must live at the "action id" level, not at the "key string" level.**

```rust
// gu-core/src/shortcuts/mod.rs

/// The logical action the application wants to offer. The trigger is NOT fixed HERE.
pub struct ShortcutRequest {
    /// Persistent id. Becomes the kglobalshortcutsrc key on KDE, the a(sa{sv}) id on GNOME.
    /// ASCII, no spaces, must never change.
    pub id: &'static str,                 // "toggle_ui" | "aura_next" | "profile_cycle"
    /// User-visible description (localized).
    pub description: String,
    /// Preferred triggers, IN PRIORITY ORDER.
    /// ONLY from the safe set in §E.5: XF86Launch1..4
    pub preferred: &'static [&'static str],   // ["XF86Launch1", "XF86Launch3"]
}

/// The current state of a shortcut — derived from asusctl's four states.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assignment {
    /// The backend does not know this id at all -> a bind can be attempted
    Missing,
    /// The backend knows it but the trigger is EMPTY (the user declined / cleared it)
    /// -> ConfigureShortcuts (v2), or send the user to the settings
    Unassigned,
    /// Assigned and being listened to
    Assigned { trigger_description: String },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge { Pressed, Released }

pub struct ShortcutEvent {
    pub id: String,
    pub edge: Edge,
    /// Source timestamp. NOT ABSOLUTE — only for taking DIFFERENCES.
    pub timestamp_ms: u64,
    /// For raising the window (populated on the portal path only).
    pub activation_token: Option<String>,
}

#[async_trait]
pub trait ShortcutBackend: Send + Sync {
    /// Human-readable name — for logs and the GUI. "xdg-portal", "gnome-native", "kde-native", "evdev"
    fn name(&self) -> &'static str;

    /// Can this backend be used on this machine (the F.1 probe).
    async fn is_available() -> bool where Self: Sized;

    /// Capabilities — they decide which buttons the GUI shows.
    fn caps(&self) -> BackendCaps;

    /// Install the shortcuts. User consent MAY BE REQUIRED — this call can block the UI.
    /// Portal: may be called ONCE per session (a spec rule).
    async fn bind(&mut self, reqs: &[ShortcutRequest]) -> Result<Vec<(String, Assignment)>>;

    /// Read the current assignments. Can be called WITHOUT binding.
    async fn list(&self) -> Result<Vec<(String, Assignment)>>;

    /// Takes the user to the configuration UI (if there is one).
    async fn configure(&self) -> Result<()>;

    /// The event stream. Subscribe BEFORE calling bind() (asusctl's rule).
    fn events(&self) -> BoxStream<'static, ShortcutEvent>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BackendCaps {
    /// Is a Deactivated/Released event produced -> can LONG PRESS be measured
    pub release_events: bool,
    /// Does configure() open a real UI
    pub can_configure: bool,
    /// Will a user consent dialog appear (so the GUI can warn)
    pub needs_consent: bool,
    /// Does it work on the lock screen
    pub works_on_lockscreen: bool,
    /// Does it work with no session (TTY/GDM/SDDM)
    pub works_without_session: bool,
    /// Can MORE THAN ONE trigger be bound to a single shortcut
    pub multi_trigger: bool,
}
```

**Capability table for the three implementations:**

| `BackendCaps` | `XdgPortalBackend` | `GnomeNativeBackend` | `KdeNativeBackend` | `EvdevBackend` |
|---|---|---|---|---|
| `release_events` | ✅ (`Deactivated`) | ❌ | ✅ (`globalShortcutReleased`) / ❌ (the `.desktop` path) | ✅ |
| `can_configure` | ✅ on KDE (v2), ❌ on GNOME (v1) | ❌ | ✅ (`systemsettings kcm_keys`) | ❌ |
| `needs_consent` | ✅ | ❌ | ❌ | ❌ |
| `works_on_lockscreen` | ❌ | ✅ (`enable-in-lockscreen`) | ⚠️ only in allowlist mode | ✅ |
| `works_without_session` | ❌ | ❌ | ❌ | ✅ |
| `multi_trigger` | ✅ (several `NewShortcut`s **or**, on KDE, several sequences on one action) | ❌ (`binding` is single) | ✅ (TAB separator) | ✅ |

**The same abstraction on the Python (GUI) side — an ABC:**

```python
# gu_gui/shortcuts/backend.py
from abc import ABC, abstractmethod
from dataclasses import dataclass
from enum import Enum

class Edge(Enum):
    PRESSED = "pressed"
    RELEASED = "released"

@dataclass(frozen=True)
class ShortcutRequest:
    id: str
    description: str
    preferred: tuple[str, ...]          # ("XF86Launch1", "XF86Launch3")

@dataclass(frozen=True)
class Assignment:
    state: str                          # "missing" | "unassigned" | "assigned"
    trigger_description: str = ""

class ShortcutBackend(ABC):
    name: str
    @staticmethod
    @abstractmethod
    def is_available() -> bool: ...
    @abstractmethod
    def caps(self) -> dict[str, bool]: ...
    @abstractmethod
    def bind(self, reqs: list[ShortcutRequest]) -> dict[str, Assignment]: ...
    @abstractmethod
    def list(self) -> dict[str, Assignment]: ...
    @abstractmethod
    def configure(self) -> None: ...
    # events are emitted as a GObject signal: "shortcut-activated" (id, edge, ts)
```

### F.3 The three things the abstraction **cannot** cover — a deliberate concession

1. **The persistence format.** GNOME uses `a(sa{sv})` in dconf, KDE a three-field INI line.
   `gud` **should write neither by hand**; only through the portal/native API. If a
   backup/restore feature is ever wanted, **two separate code paths** are unavoidable.
2. **The `trigger_description` text.** KDE uses `QKeySequence::NativeText` (localized),
   GNOME uses `Gtk.accelerator_get_label` (localized, a different vocabulary).
   **Do not parse it, only display it.**
3. **The look and flow of the consent dialog.** On KDE the key sequence is editable plus there is
   a conflict warning; on GNOME it is fixed. After the user presses "request shortcut", the GUI
   **must not assume which dialog will appear**; it should only process the result (`Assignment`).

---

## G. DECISION MATRIX

| Criterion | **P — XDG portal** | **N-GNOME — `gsettings`** | **N-KDE — `kglobalaccel`** | **E — `gud` evdev** |
|---|---|---|---|---|
| **Works on GNOME** | ✅ (GNOME 48+; 50.3 on this machine) | ✅ | ❌ | ✅ |
| **Works on KDE** | ✅ (Plasma 5.27+, **in practice 6.0+**, fully 6.5+) | ❌ | ✅ (Plasma 6) | ✅ |
| **Hyprland/wlroots** | ⚠️ `xdg-desktop-portal-hyprland` **exists**; `xdg-desktop-portal-wlr` does **not** | ❌ | ❌ | ✅ |
| **Single code path** | ✅ **yes** | ❌ | ❌ | ✅ yes |
| **Requires user consent** | ✅ **yes** (cannot be skipped, §B.5) | ❌ no | ❌ no | ❌ no |
| **Is a `.desktop` file mandatory** | ✅ **yes** (§A.4) | ❌ | ⚠️ yes for the `.desktop` method, no for the D-Bus method | ❌ |
| **Automatic at session start** | ✅ persistent (via app_id), but **the application must be running** | ✅ fully (gsd runs it) | ✅ fully (`.desktop`) / ⚠️ needs a listener (D-Bus) | ✅ (systemd system) |
| **Fires while the GUI is closed** | ❌ if the GUI process dies the session ends | ✅ (runs the `gu` CLI) | ✅ (`.desktop` → `gu` CLI) | ✅ |
| **In a fullscreen game** | ✅ on both | ✅ | ✅ | ✅ |
| **On the lock screen** | ❌ | ✅ `enable-in-lockscreen=true` | ⚠️ only in allowlist mode | ✅ |
| **With no session (TTY/GDM/SDDM)** | ❌ | ❌ | ❌ | ✅ **the only one** |
| **If `keyboard-shortcuts-inhibit` is active** | ❌ goes silent | ❌ goes silent | ❌ goes silent | ✅ unaffected |
| **Long press (3 s) measurable** | ✅ `Activated`+`Deactivated` | ❌ | ✅ D-Bus path / ❌ `.desktop` path | ✅ |
| **Requires root** | ❌ | ❌ | ❌ | ✅ **yes** |
| **Conflict detection** | KDE ✅ / GNOME ❌ | ❌ | ✅ (`globalShortcutAvailable`) | none (no notion of conflict) |
| **Bindable keys** | `XF86Launch1..4` ✅ | + the raw keycode `0x9c` escape | those with a `Qt::Key` equivalent | **every `KEY_*`, even `MSC_SCAN`** |
| **Code cost (Rust)** | ~350–570 lines + `ashpd` | ~40 lines (`gsettings` calls) | ~120 lines (D-Bus) | ~150 lines + `evdev`/`udev` |
| **Code cost (Python)** | ~200–300 lines of **hand-written D-Bus** (no libportal) | ~30 lines (`Gio.Settings`) | ~100 lines (`Gio.DBusProxy`) | — (the GUI cannot read it) |
| **Conflict with systemd hardening** | none | none | none | 🔴 `PrivateDevices=true` breaks it silently |
| **Security surface** | smallest (mediated by the compositor) | smallest | small | ⚠️ a root process reads raw input |
| **Clash with `rog-control-center`** | ⚠️ if both want `XF86Launch3`, KDE warns, GNOME silently rejects the second | ⚠️ same | ⚠️ can be seen in advance with `globalShortcutAvailable` | ❌ none (multiple readers) |
| **Maintenance risk** | medium (spec v2 → v3 may come) | low | low | medium (kernel/udev changes) |

**How to read the matrix — three rows decide it:**

1. **"Single code path"** → only **P** and **E**. The N paths mean two separate implementations.
2. **"With no session"** → only **E**. There is no other way for the MUX recovery scenario in `09` §E.3.
3. **"Fires while the GUI is closed"** → everything except **P**. The portal's biggest constraint:
   **a portal shortcut only works while the registering process is alive.**
   (asusctl solves this with `ShortcutStatus::keeps_alive()` — it keeps the process alive even
   while the window is hidden:
   ```rust
   pub fn keeps_alive(self, enabled_in_config: bool) -> bool {
       match self {
           ShortcutStatus::Starting | ShortcutStatus::Listening => true,
           ShortcutStatus::Disabled => enabled_in_config,
           ShortcutStatus::Unassigned | ShortcutStatus::Unavailable => false,
       }
   }
   ```
   )

---

## H. Client libraries

### H.1 Rust — `ashpd`

**Version [MEASURED, crates.io API, 2026-07-31]:**

```
max_version: 0.13.13   newest: 0.13.13   updated: 2026-07-17T21:48:40Z
  0.13.13  2026-07-17
  0.13.12  2026-06-25
  0.13.11  2026-05-13
  0.13.10  2026-04-14
  0.13.9   2026-03-21
  0.13.8   2026-03-19
```

The `asusctl` workspace `Cargo.toml` (verbatim, from `09` §D.1):
```toml
ashpd = { version = "^0.13.13", default-features = false, features = ["async-io", "global_shortcuts"] }
```

> `default-features = false` + `async-io` → **`async-io` instead of tokio**. If `gu-core` uses
> tokio, pick `features = ["tokio", "global_shortcuts"]`. Do not enable both.

**API signatures** — `ashpd/client/src/desktop/global_shortcuts.rs`, verbatim:

```rust
pub struct NewShortcut(String, NewShortcutInfo);

impl NewShortcut {
    pub fn new(id: impl Into<String>, description: impl Into<String>) -> Self { ... }
    #[must_use]
    pub fn preferred_trigger<'a>(mut self, preferred_trigger: impl Into<Option<&'a str>>) -> Self { ... }
}

pub struct Shortcut(String, ShortcutInfo);
impl Shortcut {
    pub fn id(&self) -> &str;
    pub fn description(&self) -> &str;
    pub fn trigger_description(&self) -> &str;
}

pub struct Activated(OwnedObjectPath, String, u64, HashMap<String, OwnedValue>);
impl Activated {
    pub fn session_handle(&self) -> ObjectPath<'_>;
    pub fn shortcut_id(&self) -> &str;
    pub fn timestamp(&self) -> Duration;      // Duration::from_millis(self.2)
    pub fn options(&self) -> &HashMap<String, OwnedValue>;
}
// Deactivated is identical; ShortcutsChanged(OwnedObjectPath, Vec<Shortcut>)

impl GlobalShortcuts {
    pub async fn new() -> Result<GlobalShortcuts, Error>;
    pub async fn with_connection(connection: zbus::Connection) -> Result<GlobalShortcuts, Error>;
    pub fn version(&self) -> u32;
    pub async fn create_session(&self, options: CreateSessionOptions) -> Result<Session<Self>, Error>;
    pub async fn bind_shortcuts(
        &self,
        session: &Session<Self>,
        shortcuts: &[NewShortcut],
        identifier: Option<&WindowIdentifier>,
        options: BindShortcutsOptions,
    ) -> Result<Request<BindShortcuts>, Error>;
    // list_shortcuts, configure_shortcuts, receive_activated, receive_deactivated,
    // receive_shortcuts_changed
}
```

> ⚠️ **The `Activated::timestamp()` comment is misleading.** The ashpd doc line says
> *"The timestamp, as seconds and microseconds since the Unix epoch."* but
> **the code is `Duration::from_millis(self.2)`** and the **spec** says *"with an undefined base"*.
> **Trust the spec: it is NOT absolute time, only take differences.** For measuring a long press use
> `Deactivated.timestamp() - Activated.timestamp()`.

`Registry` — `ashpd/client/src/registry.rs`, verbatim:

```rust
pub async fn register_host_app(app_id: AppID) -> crate::Result<()> {
    if crate::is_sandboxed() {
        return Ok(());
    }
    let proxy = RegistryProxy::new().await?;
    proxy.register(app_id, Default::default()).await?;
    Ok(())
}

pub async fn register_host_app_with_connection(
    connection: zbus::Connection,
    app_id: AppID,
) -> crate::Result<()> {
    if crate::is_sandboxed() {
        return Ok(());
    }
    let proxy = RegistryProxy::with_connection(connection).await?;
    proxy.register(app_id, Default::default()).await?;
    Ok(())
}
```

**`AppID` validation** — `ashpd/client/src/app_id.rs`, verbatim:

```rust
fn is_valid_app_id(string: &str) -> bool {
    let len = string.len();

    // The app id has to be between 0 < len <= 255
    if len == 0 || 255 < len {
        return false;
    }

    let elements: Vec<&str> = string.split('.').collect();
    let segments = elements.len();

    if segments < 2 {
        return false;
    }

    for (idx_segment, element) in elements.iter().enumerate() {
        // No empty segments.
        if element.is_empty() {
            return false;
        }

        for (idx_char, c) in element.chars().enumerate() {
            // First char cannot be a digit.
            if idx_char == 0 && c.is_ascii_digit() {
                return false;
            }
            if !is_valid_app_id_char(c) {
                return false;
            }
            // Only the last segment can contain `-`.
            if idx_segment < segments - 1 && c == '-' {
                return false;
            }
        }
    }

    true
}

/// Only valid chars are a-z A-Z 0-9 - _
fn is_valid_app_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
}
```

> **Choosing the app_id for `gud`:** `dev.gu606ax.Gu` ✅ (three segments, valid).
> `gu` ❌ (a single segment). `gu-606ax.Gu` ❌ (`-` is only allowed in the last segment).
> `06ax.Gu` ❌ (a segment cannot start with a digit).
> And the file **`dev.gu606ax.Gu.desktop`** **must be found** in `~/.local/share/applications/`
> or `/usr/share/applications/` (§A.4).

**`HandleToken` generation** — `ashpd/client/src/desktop/handle_token.rs`, verbatim:

```rust
impl Default for HandleToken {
    fn default() -> Self {
        const ALPHANUMERIC: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

        let mut token = String::with_capacity(16); // "ashpd_" + 10 chars
        token.push_str("ashpd_");

        let mut rnd_bytes = [0u8; 10];
        getrandom::fill(&mut rnd_bytes).expect("failed to generate random bytes");

        for byte in rnd_bytes.iter() {
            let idx = (*byte as usize) % ALPHANUMERIC.len();
            token.push(ALPHANUMERIC[idx] as char);
        }

        Self(token)
    }
}
```

> `session_handle_token` is **random** at every startup (`ashpd_xxxxxxxxxx`).
> If this triggered KDE's `token_<...>` component-name branch it would break persistence —
> but that branch is unreachable because of §A.4. **Even so:** in an environment where `app_id`
> cannot be supplied (an old `xdg-desktop-portal < 1.21` plus KDE) this is **a real source of breakage.**

**Reference implementation:** `asusctl` → `rog-control-center/src/shortcuts.rs` (576 lines).
`09` §D.1 has verbatim excerpts. The five critical lessons (repeated verbatim):

```rust
// Host registration must be the first portal call on this connection.
// A session permits one bind attempt; cancellation may persist an empty trigger.
// KDE requires Configure for an existing empty trigger.
// Subscribe before List/Bind to avoid missing early signals.
const PREFERRED_TRIGGER: &str = "XF86Launch3";
```

### H.2 🔴 Python — `libportal` has NO GlobalShortcuts

**MEASURED on this machine:**

```
$ pacman -Q libportal libportal-gtk4
libportal 0.10.0-1.1
libportal-gtk4 0.10.0-1.1

$ ls /usr/share/gir-1.0/ | grep -i "xdp\|portal"
Xdp-1.0.gir
XdpGtk4-1.0.gir

$ ls /usr/lib/girepository-1.0/ | grep -i "xdp\|portal"
Xdp-1.0.typelib
XdpGtk4-1.0.typelib

$ grep -o "GlobalShortcut[A-Za-z]*" /usr/share/gir-1.0/Xdp-1.0.gir | sort -u
(EMPTY - ZERO MATCHES)
```

Upstream confirmation: among the open items of `flatpak/xdg-desktop-portal` **issue #889**
*"Global Shortcuts follow-ups"* (GeorgesStavracas, 2022-09-22) there is **"implement in libportal"** —
still open as of mid-2026.

**Conclusion: the PyGObject GUI will hand-write the portal client with `Gio.DBusProxy`.**

**Options:**

| Path | Pro | Con |
|---|---|---|
| **`Gi.repository.Gio` (`Gio.DBusProxy` / `Gio.DBusConnection`)** | Already a dependency (PyGObject), natural with the GLib main loop, full `GVariant` types | ~250 hand-written lines; assembling the `a(sa{sv})` GVariant takes care |
| `dbus-next` / `sdbus-python` | A more "pythonic" API | An extra dependency; marrying it to the GTK4 main loop is extra work |
| `pydbus` | Short code | **Unmaintained**, problematic with GLib 2.7x |
| `python-dbus` (`dbus-python`) | Widespread | Considered deprecated; requires `DBusGMainLoop` setup |

**Recommendation: `Gio` — no extra dependency.**

#### A Python skeleton (`Gio.DBusProxy`) — a template that will work

```python
# gu_gui/shortcuts/portal.py
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

BUS   = "org.freedesktop.portal.Desktop"
PATH  = "/org/freedesktop/portal/desktop"
GS    = "org.freedesktop.portal.GlobalShortcuts"
REQ   = "org.freedesktop.portal.Request"
REG   = "org.freedesktop.host.portal.Registry"

APP_ID = "dev.gu606ax.Gu"

class PortalShortcuts:
    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        # The request/session token path is derived from the D-Bus unique name:
        #   ":1.234" -> "1_234"
        self.sender = self.bus.get_unique_name()[1:].replace(".", "_")
        self.session_handle = None

    # --- 1) HOST REGISTRATION: MUST BE THE FIRST PORTAL CALL ON THIS CONNECTION ---
    def register_host(self):
        try:
            self.bus.call_sync(
                BUS, PATH, REG, "Register",
                GLib.Variant("(sa{sv})", (APP_ID, {})),
                None, Gio.DBusCallFlags.NONE, -1, None,
            )
            return True
        except GLib.Error as e:
            # "Connection already associated..." -> already registered, no problem
            # "App info not found for ..."       -> the .desktop file is MISSING
            # "Registered too late"              -> another portal call came first
            print("Registry.Register failed:", e.message)
            return False

    # --- helper: subscribe to the Request object FIRST, then call the method ----
    def _call_with_request(self, method, args_variant, token):
        req_path = f"/org/freedesktop/portal/desktop/request/{self.sender}/{token}"
        result = {}
        loop = GLib.MainLoop()

        def on_response(conn, sender, path, iface, signal, params):
            result["response"], result["results"] = params.unpack()
            loop.quit()

        sub = self.bus.signal_subscribe(
            BUS, REQ, "Response", req_path, None,
            Gio.DBusSignalFlags.NONE, on_response,
        )
        try:
            self.bus.call_sync(BUS, PATH, GS, method, args_variant,
                               None, Gio.DBusCallFlags.NONE, -1, None)
            # 60 s safety timer (the user dialog may stay open)
            GLib.timeout_add_seconds(120, lambda: (loop.quit(), False)[1])
            loop.run()
        finally:
            self.bus.signal_unsubscribe(sub)
        return result.get("response", 2), result.get("results", {})

    # --- 2) SESSION ------------------------------------------------------
    def create_session(self):
        ht, sht = "gu_req_0", "gu_sess_0"      # FIXED token: may matter for the
                                               # component name on KDE (§A.5)
        resp, res = self._call_with_request(
            "CreateSession",
            GLib.Variant("(a{sv})", ({
                "handle_token":         GLib.Variant("s", ht),
                "session_handle_token": GLib.Variant("s", sht),
            },)),
            ht,
        )
        if resp != 0:
            raise RuntimeError(f"CreateSession rejected: response={resp}")
        # CAUTION: spec type BUG -> session_handle is 's', not 'o'
        self.session_handle = res["session_handle"]
        return self.session_handle

    # --- 3) BINDING (the user consent dialog appears HERE) ----------------
    def bind(self, shortcuts):
        """shortcuts = [(id, description, preferred_trigger), ...]"""
        ht = "gu_req_1"
        arr = [(sid, {
                    "description":       GLib.Variant("s", desc),
                    "preferred_trigger": GLib.Variant("s", trig),
               }) for sid, desc, trig in shortcuts]
        resp, res = self._call_with_request(
            "BindShortcuts",
            GLib.Variant("(oa(sa{sv})sa{sv})", (
                self.session_handle,
                arr,
                "",                                  # parent_window: empty = no window
                {"handle_token": GLib.Variant("s", ht)},
            )),
            ht,
        )
        # resp: 0=Success 1=Cancelled 2=Other
        # When declined, KDE still records it with an EMPTY trigger -> res may be empty
        return resp, res.get("shortcuts", [])

    # --- 4) EVENTS: subscribe BEFORE calling bind() ------------------------
    def subscribe(self, on_activated, on_deactivated, on_changed):
        self.bus.signal_subscribe(BUS, GS, "Activated", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_activated(*par.unpack()))
        self.bus.signal_subscribe(BUS, GS, "Deactivated", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_deactivated(*par.unpack()))
        self.bus.signal_subscribe(BUS, GS, "ShortcutsChanged", PATH, None,
                                  Gio.DBusSignalFlags.NONE,
                                  lambda c,s,p,i,sig,par: on_changed(*par.unpack()))

    # --- 5) VERSION (the F.1 probe) ----------------------------------------
    def version(self):
        v = self.bus.call_sync(
            BUS, PATH, "org.freedesktop.DBus.Properties", "Get",
            GLib.Variant("(ss)", (GS, "version")),
            None, Gio.DBusCallFlags.NONE, -1, None)
        return v.unpack()[0]
```

**Call order (the ORDER MATTERS):**

```python
p = PortalShortcuts()
p.register_host()                      # 1) BEFORE EVERYTHING ELSE
p.subscribe(on_act, on_deact, on_chg)  # 2) BEFORE Bind (asusctl's rule)
p.create_session()                     # 3)
resp, bound = p.bind([
    ("toggle_ui",  "Toggle main window", "XF86Launch1"),
    ("toggle_ui2", "Toggle main window", "XF86Launch3"),   # WMI path fallback
    ("aura_next",  "Next Aura effect",   "XF86Launch4"),
])                                     # 4) ONCE PER SESSION
```

> 🔴 **Remember `bugs.kde.org` #474741:** that bug was found **with a Python client**
> (on Plasma 5.27.8 `BindShortcuts` did not install the shortcut). Our GUI is Python too.
> **Plasma 6.5 and 6.7 must both appear separately in the test matrix.**

> **The `parent_window` format** (if you want to pass a window): on Wayland
> `"wayland:<xdg_foreign_handle>"`, on X11 `"x11:<hex_xid>"`. On GTK4,
> `XdpGtk4` (`libportal-gtk4`, **installed**) can produce it via `xdp_parent_new_gtk()` —
> but since the `GlobalShortcuts` API is not in libportal, it is only used to obtain the
> **string**. The empty string (`""`) is valid too; asusctl passes `None` and it works.

### H.3 Clients for the native paths

| Desktop | Rust | Python |
|---|---|---|
| GNOME | the `gio` crate or `std::process::Command("gsettings")` | `Gio.Settings` (directly, no extra dependency) |
| KDE | `zbus` (`org.kde.KGlobalAccel`) | `Gio.DBusProxy` (the same interface) |

```python
# GNOME native path (Python, Gio.Settings) — no dependencies
from gi.repository import Gio
BASE = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"
mk = Gio.Settings.new("org.gnome.settings-daemon.plugins.media-keys")
paths = list(mk.get_strv("custom-keybindings"))
p = BASE + "gu-toggle/"
if p not in paths:
    mk.set_strv("custom-keybindings", paths + [p])
kb = Gio.Settings.new_with_path(
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding", p)
kb.set_string("name",    "GU606AX: window")
kb.set_string("command", "gu ui toggle")
kb.set_string("binding", "XF86Launch1")
# kb.set_boolean("enable-in-lockscreen", True)   # optional
```

```python
# KDE native path (Python, Gio.DBusProxy)
from gi.repository import Gio, GLib
KGA_BUS, KGA_PATH, KGA_IF = "org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

action = ["dev.gu606ax.Gu", "toggle_ui", "GU606AX Control", "Toggle main window"]
bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "doRegister",
              GLib.Variant("(as)", (action,)),
              None, Gio.DBusCallFlags.NONE, -1, None)

KEY_LAUNCH1, KEY_LAUNCH3 = 16777379, 16777381       # [MEASURED, Qt 6.11.1]
bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "setShortcutKeys",
              GLib.Variant("(asa(ai)u)", (action, [([KEY_LAUNCH1],), ([KEY_LAUNCH3],)], 4)),
              None, Gio.DBusCallFlags.NONE, -1, None)   # flags 4 = NoAutoloading

comp = bus.call_sync(KGA_BUS, KGA_PATH, KGA_IF, "getComponent",
                     GLib.Variant("(s)", ("dev.gu606ax.Gu",)),
                     None, Gio.DBusCallFlags.NONE, -1, None).unpack()[0]

bus.signal_subscribe(KGA_BUS, "org.kde.kglobalaccel.Component",
                     "globalShortcutPressed", comp, None,
                     Gio.DBusSignalFlags.NONE,
                     lambda c,s,p,i,sig,par: print("pressed:", par.unpack()))
```

> **[INFERENCE]** The KDE code above was not executed (KDE is not installed). The signatures are
> **verbatim** from `org.kde.KGlobalAccel.xml` and `org.kde.kglobalaccel.Component.xml`;
> the integer values were **measured** with Qt 6.11.1. Risk: the detail of how `QKeySequence` is
> marshalled as `(ai)` over D-Bus (how many elements, zero padding) has not been verified — §J.5.

---

## I. RECOMMENDATION and the impact on `00-STRATEGY.md` r2

### I.1 Recommendation — three layers, primary + fallback

```
                    ┌─────────────────────────────────────────┐
                    │  gu-core :: ShortcutBackend (trait/ABC) │
                    └───────────────┬─────────────────────────┘
                                    │  F.1 probe
          ┌─────────────────────────┼──────────────────────────┐
          │                         │                          │
   ┌──────▼───────┐        ┌────────▼─────────┐      ┌─────────▼────────┐
   │ PRIMARY      │        │ FALLBACK         │      │ LAST RESORT      │
   │ XdgPortal    │        │ *NativeBackend   │      │ EvdevBackend     │
   │ (in the GUI) │        │ (install script) │      │ (gud, root)      │
   │ GNOME + KDE  │        │ GNOME | KDE sep. │      │ everywhere       │
   └──────────────┘        └──────────────────┘      └──────────────────┘
```

**Phase 1 — today, zero portal code.**
The `gu` CLI + a **desktop-native writer** (`gu shortcuts install` / `gu shortcuts uninstall`).
- On GNOME: two `gsettings` custom-keybindings (`XF86Launch1` → `gu ui toggle`,
  `XF86Launch4` → `gu aura next`).
- On KDE: `~/.local/share/kglobalaccel/dev.gu606ax.Gu.desktop` (§C.3) —
  `X-KDE-Shortcuts=Launch (1),Launch (3)` plus a `[Desktop Action aura_next]`.
- Detection: §F.1 (bus name query).
- **Acceptance criterion:** pressing the ROG key runs `gu`; there is no consent dialog; it comes
  back automatically at session start.
- **Code cost:** GNOME ~40 lines + KDE ~50 lines (writing a file) = **~90 lines**, no library.
- 🔴 **On the KDE side a one-time session restart is required** (§C.3, no hot reload).
  The install output must **say so explicitly.**

**A mandatory addition to Phase 1: the `.desktop` file.**
Place `dev.gu606ax.Gu.desktop` into `~/.local/share/applications/` (or, if installed as a package,
`/usr/share/applications/`). **Even before the GUI exists.** Reason: §A.4 —
both `Registry.Register` and the automatic `app_id` resolution look for this file.
It is a precondition for Phase 3 and **it costs nothing.**

**Phase 3 — together with the GUI: a portal client, DISABLED BY DEFAULT.**
- Python `Gio.DBusProxy` (§H.2) — no libportal, hand-written.
- Order: `Registry.Register` → `subscribe` → `CreateSession` → `BindShortcuts` (once).
- As `preferred_trigger`, **two separate `NewShortcut`s for `XF86Launch1` and `XF86Launch3`**
  (`09` §E.5 rule 2) plus `XF86Launch4`.
- The three-state `Assignment` machine (§F.2) — KDE's "remember with an empty trigger"
  behavior forces this (§B.2).
- If `version() >= 2`, show a `ConfigureShortcuts` button; otherwise **point the user, in text,
  to the desktop's own shortcut settings.**
- **Acceptance criterion:** on GNOME and on Plasma 6.5+, the ROG key opens the window while the
  GUI is in the background.

**Phase 4 (conditional) — an evdev reader inside `gud`.**
The three triggers in `09` §E.5 still hold, **plus a fourth from this document**:
1. Long press + no session (MUX recovery).
2. If the key is needed on TTY/GDM/SDDM.
3. Outside GNOME/KDE (on wlroots, `xdg-desktop-portal-wlr` has **no** GlobalShortcuts).
4. 🆕 **If the key must still work in applications that use `keyboard-shortcuts-inhibit`**
   (§D.3) — users who live in virtual machines / remote desktops.

**Phase 5 (maybe) — a tray icon.** Separate heading below.

### I.2 🔴 What has to change in `00-STRATEGY.md` r2

| r2 decision | What happens | Rationale |
|---|---|---|
| **1. Phase 1 shortcut via `gsettings ... custom-keybindings`** | ❌ **Insufficient on its own.** The `gu shortcuts install` subcommand will be **two-pronged**: GNOME → `gsettings`, KDE → `~/.local/share/kglobalaccel/*.desktop`. Detection via §F.1, **NOT via `XDG_CURRENT_DESKTOP`.** | §C.3, §E.4, §F.1 |
| **2. The 60 Hz switch in Phase 2 via `org.gnome.Mutter.DisplayConfig`** | ❌ **GNOME-specific.** Out of scope for this document (`kscreen-doctor` / `org.kde.KWin.OutputManagement` are the KDE counterparts) — but **the same adapter pattern** must be applied: a `DisplayBackend` trait, `MutterDisplayBackend` + `KWinDisplayBackend`. **A separate piece of research is needed.** | §F (the pattern) |
| **3. The "NO tray icon" decision** | ⚠️ **Should be partly reversed.** KDE **supports SNI (StatusNotifierItem) natively**; on GNOME an extension is required. Decision: **make SNI an optional feature** — show it if the `org.kde.StatusNotifierWatcher` bus name exists, otherwise do not. This is **the same pattern** as the shortcut detection. | the §F.1 pattern |
| **4. The ppd "bridge" decision** | ✅ **Unchanged, in fact reinforced.** This document independently reaches the same conclusion: instead of getting two different desktop clients right, **listen to the service that already exists**. `gud` not taking over a bus name and the shortcuts living in the GUI are two faces of the same principle. | §G, §A.4 |
| **5. 🆕 NEW: the `.desktop` file must be pulled into Phase 1** | In the phase plan the `.desktop` sat in Phase 3. **It should move to Phase 1** — it costs nothing, it is the portal's precondition, and it is also the basis of the KDE `.desktop` shortcut method. | §A.4, §C.3 |
| **6. 🆕 NEW: a fifth rule for the `gu-core` contract** | To be added to the four rules in `09` §E.5: **"As a portal `preferred_trigger`, send only `XF86Launch1..4`. `_EVDEVK` keysyms, raw keycodes and the `CAPS` modifier break silently on KDE."** | §B.4, §E.5 |
| **7. 🆕 NEW: a version floor** | The supported floor must be written down: **GNOME 48+** (portal), **Plasma 6.5+** (portal). Plasma 6.0–6.4 is "works but no `ConfigureShortcuts`"; Plasma < 6.0 **does not install portal shortcuts at all** (KDE bug #474741). On those versions **fall back to the native path.** | §B.1 |

### I.3 Re-evaluating the tray icon decision (briefly)

The rationale for "no tray icon" in r2 was that GNOME does not support SNI. The relevant fact
**measured** within this research: on this machine there is **no** owner for
`org.kde.StatusNotifierWatcher` (a GNOME session, the AppIndicator extension is not installed).

**Proposed decision:** use **the same pattern** as the shortcut abstraction —
show the tray icon if the `org.kde.StatusNotifierWatcher` bus name has an owner, otherwise do not;
and in either case the application's functionality **must not depend on the tray**. On KDE this is
a "free" win; on GNOME it works if the user installs an extension.
**This document did not research the topic in depth — that is a separate task.** [§J.7]

---

## J. Open questions — answerable only on a machine with KDE installed / by physical testing

| # | Question | How to answer it | Impact |
|---|---|---|---|
| **J.1** | Does the ROG key really produce `Qt::Key_Launch1`/`Launch3` on KDE? | In a Plasma session verify the keysym with `xkbcli interactive-wayland`; then let System Settings → Shortcuts capture the key and read the text it shows (`Launch (1)` expected). | **High** — the whole KDE path rests on it |
| **J.2** | Is the `XF86Launch1 → Key_Launch1` mapping in Qt's `KeyTbl` really 1:1? (Qt4 had a `+2` offset) | On Plasma, or with Qt alone: a small C++ test calling `QXkbCommon::keysymToQtKey(0x1008ff41, ...)`; or press the key on Plasma and read the text the KCM writes. | **High** — if there is an offset we would have to write `Launch (3)` |
| **J.3** | Without `Registry.Register`, is `app_id` resolved automatically for a GUI started from the application menu? | Testable **right now** on GNOME: install the `.desktop`, launch from the menu, call `CreateSession`; if no error comes back ✅. Verify the unit name with `systemd-cgls --user`. | **High** — the first obstacle in Phase 3 |
| **J.4** | Does `~/.local/share/kglobalaccel/*.desktop` really not take effect without a session restart? And as an alternative, does `~/.local/share/applications/` + `kbuildsycoca6` work? | On Plasma: drop the file, run `kbuildsycoca6`, press the key; then log out and back in and press again. | **Medium** — it determines the install experience |
| **J.5** | The D-Bus `(ai)` marshalling of `QKeySequence`: how many elements? Is a single combination `[16777379]` or zero-padded `[16777379,0,0,0]`? | On Plasma, **read** an existing shortcut with `busctl --user call ... shortcutKeys` and inspect the returned struct. | **Medium** — the correctness of the KDE code in §H.3 |
| **J.6** | Is `XF86Launch1..4` bound to something else by default on Plasma? | `busctl --user call ... globalShortcutAvailable "(ai)s" 1 16777379 ""` and `grep -n "Launch (" ~/.config/kglobalshortcutsrc` | Low — `ExposeAll` uses `Launch (C)`, no conflict expected |
| **J.7** | An SNI tray icon on KDE — which library, and how from PyGObject? | A separate research task. | Medium — r2 decision 3 |
| **J.8** | Under what conditions does `keyboard-shortcuts-inhibit` kick in on GNOME (mutter); in which applications does the ROG key die? | Experiment with `virt-viewer`/`remmina` on both desktops. | Low — a diagnostic note |
| **J.9** | In Plasma 6.7, how did `0d743a716` ("Do not register shortcuts on session creation") change the behavior of `ListShortcuts` before `BindShortcuts`? | On a machine with Plasma 6.7: call `CreateSession` → `ListShortcuts` (without binding) and look at the returned list. | Medium — the `Assignment::Missing` detection depends on it |
| **J.10** | Does the physical ROG key on this machine arrive via the HID path (`KEY_PROG1`) or the WMI path (`KEY_PROG3`)? | `09` §F.1 step 2: `xkbcli interactive-wayland`, press the ROG key. **Can be done on GNOME right now.** | **High** — it determines which trigger works (binding both reduces the risk to zero) |

---

## Sources

**XDG portal — specification and frontend**
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> — the interface XML (v2) — 2026-07-31
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html> — the generated documentation
- <https://specifications.freedesktop.org/shortcuts/latest/> — the trigger grammar
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html> — the `Register()` rules
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/global-shortcuts.c> — 🔴 `"An app id is required"` — 2026-07-31
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/registry.c> — the `Registry.Register` implementation
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/desktop-portal/xdp-session.c> — the session object path format
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/shared/xdp-app-info-host.c> — resolving `app_id` from the systemd unit name
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/shared/xdp-app-info.c> — `REQUIRE_GAPPINFO` / the `.desktop` requirement
- Tag comparison: `1.18.4`, `1.20.0`, `1.20.3`, **`1.21.0`**, `1.22.0` (`src/global-shortcuts.c`) — 2026-07-31
- <https://github.com/flatpak/xdg-desktop-portal/issues/889> — "Global Shortcuts follow-ups" (2022-09-22, still open; **libportal support missing**)
- <https://github.com/flatpak/xdg-desktop-portal/issues/579> — "Application ID is empty when a host app uses portals"
- <https://systemd.io/DESKTOP_ENVIRONMENTS/> — the `app-<launcher>-<AppID>-<RANDOM>.scope` format

**KDE — `xdg-desktop-portal-kde`**
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/globalshortcuts.cpp> — **the main source** — 2026-07-31
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/globalshortcuts.h>
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/xdgshortcut.cpp> — 🔴 the trigger parser
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/xdgshortcut.h>
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/autotests/xdgshortcuttest.cpp> — the official list of accepted inputs
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/GlobalShortcutsDialog.qml> — the consent dialog
- <https://raw.githubusercontent.com/KDE/xdg-desktop-portal-kde/master/src/utils.cpp> — `Utils::applicationName()` (reading the name from the `.desktop`)
- Per-tag `version()` comparison: `v5.24.0`…`v6.7.0` — 2026-07-31
- Commit history: `f0e3102c9` (2022-03-25, the first implementation) … `0d743a716` (2026-07-15)
- <https://invent.kde.org/plasma/xdg-desktop-portal-kde> — the upstream repository (GitHub mirror `KDE/xdg-desktop-portal-kde`)
- <https://bugs.kde.org/show_bug.cgi?id=474741> — 🔴 *"Binding Global Shortcuts through the Portal fails with Python"* (5.27.8 → fixed in 6.0, `a748343e` / `726d22c7`)
- <https://develop.kde.org/docs/administration/portal-permissions/> — `kde-authorized` pre-authorization (**only `remote-desktop`**, no global shortcuts)

**KDE — `kglobalaccel` / `kglobalacceld`**
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/org.kde.KGlobalAccel.xml> — the full D-Bus XML
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/org.kde.kglobalaccel.Component.xml> — the full D-Bus XML
- <https://raw.githubusercontent.com/KDE/kglobalaccel/master/src/kglobalaccel.h> — `actionIdFields`, `GlobalShortcutLoading`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/component.cpp> — `stringFromKeys`/`keysFromString`, `loadSettings`/`writeSettings`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/globalshortcutsregistry.cpp> — config file names, `migrateKHotkeys()`, `migrateConfig()`, `refreshServices()`, `loadAllowListSettings()`
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/src/kserviceactioncomponent.cpp> — `X-KDE-Shortcuts` / the `.desktop` method
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/README.md> — the allowlist documentation (quoted verbatim)
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/kglobalshortcutsrc> — **a real config example**
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/kglobalshortcutsrc.expected>
- <https://raw.githubusercontent.com/KDE/kglobalacceld/master/autotests/org.kde.test.desktop> — **a real `.desktop` example**

**KDE — KWin**
- <https://raw.githubusercontent.com/KDE/kwin/master/src/globalshortcuts.cpp> — embedding `KGlobalAccelD`, `processKey`
- <https://raw.githubusercontent.com/KDE/kwin/master/src/input.cpp> — the filter order, `GlobalShortcutFilter`, `LockScreenFilter`
- <https://raw.githubusercontent.com/KDE/kwin/master/src/xkb.cpp> — `Xkb::toQtKey`

**Qt**
- <https://raw.githubusercontent.com/qt/qtbase/dev/src/gui/platform/unix/qxkbcommon.cpp> — `KeyTbl`, `keysymToQtKey_internal`
- `/usr/include/qt6/QtCore/qnamespace.h` [MEASURED] — `Key_Launch0..F` = `0x010000a2..b1`, `Key_LaunchG/H` = `0x0100010e/0f`
- PyQt6 / Qt 6.11.1 measurements [MEASURED, this machine] — `QKeySequence` portable text and integer values

**GNOME**
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/src/globalshortcuts.c> — `handle_create_session`, `portal_trigger_to_settings`, `handle_rebind_shortcuts`
- <https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/core/meta-accel-parse.c> — `is_keycode`, `xkb_keysym_from_name`, the XF86 prefix fallback (`09` §C.4)
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/src/shell-action-modes.h> — `SHELL_ACTION_MODE_*` (`09` §C.4)
- <https://release.gnome.org/48/developers/> — the GNOME 48 global shortcuts announcement
- `/usr/share/glib-2.0/schemas/org.gnome.settings-daemon.global-shortcuts.gschema.xml` [MEASURED]
- `strings /usr/bin/gnome-control-center` [MEASURED] — `CcGlobalShortcutsRebind`, `/org/gnome/settings-daemon/global-shortcuts/%s/`

**Client libraries**
- <https://crates.io/api/v1/crates/ashpd> [MEASURED] — `0.13.13`, 2026-07-17
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/desktop/global_shortcuts.rs>
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/registry.rs>
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/app_id.rs> — `is_valid_app_id`
- <https://raw.githubusercontent.com/bilelmoussaoui/ashpd/main/client/src/desktop/handle_token.rs> — random token generation
- `/usr/share/gir-1.0/Xdp-1.0.gir` [MEASURED] — libportal 0.10.0 has **no GlobalShortcuts**
- <https://github.com/opengamingcollective/asusctl> — `rog-control-center/src/shortcuts.rs` (576 lines), the reference implementation

**Other desktops / cross-platform notes**
- <https://github.com/aaddrick/claude-desktop-debian/blob/main/docs/learnings/wayland-global-shortcuts-portal.md> — the GNOME 50 / xdp ≥1.21 `Registry.Register` obstacle, the absence of a backend on wlroots
- <https://github.com/electron/electron/issues/51875> — the same obstacle as seen from Electron
- <https://github.com/hyprwm/xdg-desktop-portal-hyprland/issues/56> — the state of GlobalShortcuts on Hyprland
- <https://pointieststick.com/2023/07/26/what-we-plan-to-remove-in-plasma-6/> — the rationale for removing KHotkeys

**Measurement commands run on this machine**
```
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts
busctl --user introspect org.freedesktop.impl.portal.desktop.gnome /org/freedesktop/portal/desktop org.freedesktop.impl.portal.GlobalShortcuts
busctl --user call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus GetNameOwner s "org.kde.kglobalaccel"
gsettings list-recursively org.gnome.settings-daemon.global-shortcuts
pacman -Q libportal libportal-gtk4 xdg-desktop-portal xdg-desktop-portal-gnome gnome-control-center gnome-shell mutter
grep -o "GlobalShortcut[A-Za-z]*" /usr/share/gir-1.0/Xdp-1.0.gir
sed -n '880,915p' /usr/include/qt6/QtCore/qnamespace.h
python3 -c "from PyQt6.QtGui import QKeySequence; ..."     # the §B.4 table
```

---

## Appendix: corrections this document brings to the corpus

| Document | Section | Correction |
|---|---|---|
| `09-keys-shortcuts.md` | §C.1, §C.5 | `app_id` does not only come from `Registry.Register` — it is also resolved **automatically from the systemd unit name** (§A.4). A warning that "the portal does not work when launched from a terminal" should be added |
| `09-keys-shortcuts.md` | §C.4, the keysym wall | The wall is **different on the two desktops**: on GNOME the GDK/mutter divergence, on KDE `QXkbCommon::keysymToQtKey`. **The raw-keycode escape hatch does NOT exist on KDE** (§E.5) |
| `09-keys-shortcuts.md` | §E.1, the "if ported to KDE/Hyprland" table row | "⚠️ exists on KDE" → **"✅ complete on Plasma 6.5+, partial on 6.0–6.4, broken below 6.0"** (§B.1) |
| `09-keys-shortcuts.md` | §E.5, the recommendation | Phase 1 "GNOME custom-keybinding" → **"desktop-native writer (GNOME + KDE)"**; the `.desktop` file should move from Phase 3 **to Phase 1** |
| `09-keys-shortcuts.md` | §E.5, the four rules | **A fifth rule** must be added: portal triggers restricted to `XF86Launch1..4` |
| `00-STRATEGY.md` | the Phase 1 shortcut decision | GNOME-specific `gsettings` → a two-pronged `gu shortcuts install` (§I.2) |
| `00-STRATEGY.md` | Phase 2, 60 Hz / `Mutter.DisplayConfig` | GNOME-specific — **a separate display-adapter research task is needed** (§I.2 row 2) |
| `00-STRATEGY.md` | "NO tray icon" | KDE supports SNI → it should become a **conditional feature**; separate research (§I.3, §J.7) |
| `00-STRATEGY.md` | the ppd "bridge" decision | ✅ **Unchanged** — this research independently confirms the same principle |
| `06-rust-stack.md` | dependencies | `ashpd 0.13.13`; `default-features=false` + `tokio` **or** `async-io` (not both) |
| `05-ecosystem-competitors.md` | the asusctl portal note | The warning in the header of asusctl's `shortcuts.rs`, *"KDE may persist denied shortcuts with an empty trigger"*, is **confirmed from the source code** (§B.2) |
