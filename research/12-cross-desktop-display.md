# 12 — Cross-desktop DISPLAY: 240 Hz ↔ 60 Hz (GNOME + KDE Plasma 6)

> Research date: **2026-07-31**
> Machine: ASUS ROG Zephyrus G16 **GU606AX** · CachyOS · kernel `7.1.5-1-cachyos`
> Panel: **Samsung ATNA60HU06-0**, 2560×1600, 240 Hz OLED, HDR (BT.2100), VRR (min 48 Hz)
> Session: **GNOME Shell 50.3 / mutter 50.3 / Wayland**
>
> ⚠️ **KDE Plasma is NOT INSTALLED on this machine.** There is no `plasmashell`,
> `kwin_wayland`, `kscreen-doctor` or `kwriteconfig6`; `/usr/share/wayland-sessions/`
> contains only `gnome.desktop` + `gnome-classic.desktop`. **No KDE claim in this
> document is a measurement** — every one of them comes from reading upstream source
> code, protocol XML, and bug reports.
>
> **Evidence levels:** `[MEASURED]` = executed directly on this machine in this session ·
> `[SOURCE]` = upstream code/protocol/issue, URL given · `[INFERENCE]` = interpretation
> derived from reading code, not tried.

---

## SUMMARY

There are eight findings; **five of them directly change the Phase 2 text of strategy r2.**

### 1. ⚠️ On GNOME, HDR **turns itself OFF** when the mode changes — `color-mode` must be re-sent on every call `[MEASURED]`

r2 §Phase 2 said this:

> ⚠️ The `+vrr` variant is **preserved**; the **temporary** (non-persistent) method is
> chosen so that `monitors.xml` and HDR `colormode: bt2100` are not disturbed.

**This is half wrong.** `method=1` (temporary) really does preserve `monitors.xml`
`[MEASURED]` — but it **does not preserve the live HDR state.** If the monitor property
dictionary of `ApplyMonitorsConfig` has no `color-mode`, mutter takes it as
`META_COLOR_MODE_DEFAULT` (=0) and turns HDR off. Measured verbatim on this machine:

```
--> ApplyMonitorsConfig(method=1 TEMPORARY, mode=2560x1600@60.000, color-mode GONDERILMEDI)
MOD      : 2560x1600@240.000 -> 2560x1600@60.000
COLORMODE: 1 -> 0  *** BOZULDU ***
```

When `color-mode` is sent, it is preserved:

```
--> ApplyMonitorsConfig(method=1 TEMPORARY, mode=2560x1600@60.000, color-mode GONDERILDI)
MOD      : 2560x1600@240.000 -> 2560x1600@60.000
COLORMODE: 1 -> 1  KORUNDU
```

The reason in the source (`meta-monitor-manager.c`):
```c
MetaColorMode color_mode = META_COLOR_MODE_DEFAULT;   /* ← default */
...
if (g_variant_lookup (properties_variant, "color-mode", "u", &color_mode_value))
  color_mode = color_mode_value;
```

The same holds for `rgb-range` (`META_OUTPUT_RGB_RANGE_UNKNOWN`).
**Rule: the `color-mode` and `rgb-range` read from GetCurrentState are sent back on
every ApplyMonitorsConfig call.**

### 2. On KDE it is **exactly the opposite** — the protocol is delta-based, HDR/VRR are preserved automatically `[SOURCE]`

`kde_output_configuration_v2` carries every property as a separate request, and on the
KWin server side `OutputChangeSet` is built **entirely from `std::optional`** fields.
A field that is not sent does not change. The libkscreen client side also sends only
**what changed** (`waylandoutputdevice.cpp`, `setWlConfig`):

```cpp
// mode
const ModePtr mode = output->currentMode();
if (mode->id() != modeId()) {
    changed = true;
    wlConfig->mode(object(), deviceModeFromId(mode->id())->object());
}
...
if ((output->capabilities() & Output::Capability::HighDynamicRange) && (m_hdrEnabled == 1) != output->isHdrEnabled()) {
    wlConfig->set_high_dynamic_range(object(), output->isHdrEnabled());
    changed = true;
}
```

So `kscreen-doctor output.eDP-1.mode.N` **does not touch HDR or VRR.**
The two desktops behave in **opposite** ways at this point — the first job of the
abstraction layer is to hide that difference.

### 3. On KDE **there is no such thing as a "temporary mode"** — every mode change is written to disk `[SOURCE]`

`Workspace::applyOutputConfiguration()` calls `m_outputConfigStore->storeConfig(...)`
**unconditionally** after every successful apply, and that in turn does a `save()` to
`~/.config/kwinoutputconfig.json`:

```cpp
auto error = kwinApp()->outputBackend()->applyOutputChanges(config);
if (error != OutputConfigurationError::None) {
    return error;
}
updateOutputs();
m_outputConfigStore->storeConfig(backendOutputs, m_lidSwitchTracker->isLidClosed());
```

There is no `persistent` flag in the protocol, no `method` argument, and no equivalent
in KWin's D-Bus. **On the KDE side, a "revertible temporary mode" is the application's
own responsibility:** remember the original mode yourself, write it back yourself.

### 4. On GNOME, `method=2` (persistent) **cannot be used** for automation — a 20-second confirmation dialog appears `[SOURCE]`

In mutter, `method=2` triggers `request_persistent_confirmation()`: a 20-second
countdown starts and gnome-shell opens the **"Keep these display settings?" modal
dialog**. If the user does not say "Keep Changes", mutter goes back to the old mode via
`restore_previous_config()`. For a background service this is unacceptable.
**Automation is forced to use `method=1`.**

### 5. A desktop API is **MANDATORY** — going straight down to DRM/KMS is architecturally impossible `[SOURCE]`

Kernel `drivers/gpu/drm/drm_ioctl.c`:
```c
DRM_IOCTL_DEF(DRM_IOCTL_MODE_SETCRTC, drm_mode_setcrtc, DRM_MASTER),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_ATOMIC, drm_mode_atomic_ioctl, DRM_MASTER),
```
The `DRM_MASTER` flag is there, and in `drm_auth.c`, `drm_setmaster_ioctl()`:
```c
if (dev->master)
    return -EBUSY;
```
There can be only **one** master at a time on a device node, and that is the
compositor. Not even `root` can take it away (`-EBUSY`). As for
`wlr-output-management-unstable-v1`, it is supported by **neither mutter nor KWin**
(KWin's `src/wayland/protocols/` directory contains only `wlr-layer-shell-unstable-v1`).
xdg-desktop-portal has no display-configuration interface
(`/usr/share/xdg-desktop-portal/portals/gnome.portal` `[MEASURED]`).
**Conclusion: there is no escape from writing two separate backends.**

### 6. ⚠️ `kscreen-doctor output.X.mode.WxH@Hz` is **ambiguous** on this panel — the numeric mode id must be used `[SOURCE]`

`doctor.cpp` builds the mode name with two decimals when **listing** and with rounding
when **matching**:

```cpp
/* showOutputs() — listing */
auto name = QStringLiteral("%1x%2@%3").arg(..., QString::number(mode->refreshRate(), 'f', 2));

/* findMode() — matching */
auto name = QStringLiteral("%1x%2@%3").arg(..., QString::number(qRound(mode->refreshRate())));
```

Two consequences:
1. `kscreen-doctor -o` prints `2560x1600@240.00` but `mode.2560x1600@240.00`
   **does not match**; `mode.2560x1600@240` does.
2. On this panel all three of `60.000`, `59.987`, `59.972` become
   **`2560x1600@60`** after `qRound`. `findMode` returns the first match →
   **which 60 Hz mode gets applied is undefined.** The same applies to `119.963` /
   `119.935` → `@120`.

**Rule: in the KDE backend the mode is always selected by numeric `id`** (read from the
`-j` JSON), never by the `WxH@Hz` string.

### 7. ⚠️ `kscreen-doctor` returns **0 even when the apply fails** `[SOURCE]`

`doctor.cpp`, `configReceived()`:
```cpp
const auto ret = applyConfig();
if (!ret.has_value()) {
    cout << "applying config failed! " << ret.error() << "\n";
}
qApp->exit(0);      // ← 0 no matter what
```
Parse errors (`exit(2/3/5/9)`) do return non-zero, but **a driver rejection / KWin error
returns 0.** Effect confirmation must be done by looking for `applying config failed!`
on stdout **and** by reading back. (The "five-state Outcome" philosophy of r2 §8 applies
here verbatim: the return value is a liar, the read-back is what counts.)

### 8. Automatic Hz based on battery/AC **does not exist on either desktop** — zero risk of conflict `[MEASURED + SOURCE]`

| desktop | status | evidence |
|---|---|---|
| GNOME | no such feature; the request has been open since 2022, tagged `2. Needs Design`, last updated 2022-04-15 | mutter#2122; the output of `gsettings list-recursively org.gnome.settings-daemon.plugins.power` contains **no key at all** related to Hz `[MEASURED]` |
| KDE | no such feature; the request is `CONFIRMED`, opened 2026-01-04 | bugs.kde.org #514146 (systemsettings/kcm_powerdevilprofilesconfig); PowerDevil's `daemon/actions/bundled/` directory contains only the brightness / dim / dpms / buttons / powerprofile / runscript / suspend actions — **no refresh** |

So this feature is the application's **real added value**, and it does not compete with
any desktop component.

---

## 0. Verification environment `[MEASURED]`

```
GNOME Shell        50.3
mutter             50.3-1.2
XDG_SESSION_TYPE   wayland
WAYLAND_DISPLAY    wayland-0
DBUS_SESSION_BUS_ADDRESS  unix:path=/run/user/1000/bus

DRM devices:
  crw-rw----+ 1 root video  226,0   /dev/dri/card0        ← Intel/xe, the panel is here
  crw-rw----+ 1 root video  226,1   /dev/dri/card1        ← NVIDIA
  crw-rw-rw-  1 root render 226,128 /dev/dri/renderD128
  crw-rw-rw-  1 root render 226,129 /dev/dri/renderD129

KDE packages (NOT installed, version available in the repo):
  extra/plasma-workspace  6.7.3-1
  extra/libkscreen        6.7.3-1     (kscreen-doctor is in this package)
  extra/kscreen           6.7.3-1
```

During the tests `~/.config/monitors.xml` was backed up; all tests were done with
`method=1` (temporary) and **the file did not change** (`diff` empty). At the end of the
tests the system was returned to the 240 Hz + `color-mode=1` (HDR) state.

---

## 1. GNOME — `org.gnome.Mutter.DisplayConfig`

### 1.1 Live introspection XML `[MEASURED]`

`gdbus introspect --session --dest org.gnome.Mutter.DisplayConfig
--object-path /org/gnome/Mutter/DisplayConfig --xml`:

```xml
<interface name="org.gnome.Mutter.DisplayConfig">
  <method name="GetResources">
    <arg type="u" name="serial" direction="out"/>
    <arg type="a(uxiiiiiuaua{sv})" name="crtcs" direction="out"/>
    <arg type="a(uxiausauaua{sv})" name="outputs" direction="out"/>
    <arg type="a(uxuudu)" name="modes" direction="out"/>
    <arg type="i" name="max_screen_width" direction="out"/>
    <arg type="i" name="max_screen_height" direction="out"/>
  </method>
  <method name="ApplyConfiguration">
    <arg type="u" name="serial" direction="in"/>
    <arg type="b" name="persistent" direction="in"/>
    <arg type="a(uiiiuaua{sv})" name="crtcs" direction="in"/>
    <arg type="a(ua{sv})" name="outputs" direction="in"/>
  </method>
  <method name="ChangeBacklight">
    <annotation name="org.freedesktop.DBus.Deprecated" value="true"/>
    <arg type="u" name="serial" direction="in"/>
    <arg type="u" name="output" direction="in"/>
    <arg type="i" name="value" direction="in"/>
    <arg type="i" name="new_value" direction="out"/>
  </method>
  <method name="SetBacklight">
    <arg type="u" name="serial" direction="in"/>
    <arg type="s" name="connector" direction="in"/>
    <arg type="i" name="value" direction="in"/>
  </method>
  <method name="GetCrtcGamma">
    <arg type="u" name="serial" direction="in"/>
    <arg type="u" name="crtc" direction="in"/>
    <arg type="aq" name="red" direction="out"/>
    <arg type="aq" name="green" direction="out"/>
    <arg type="aq" name="blue" direction="out"/>
  </method>
  <method name="SetCrtcGamma">
    <arg type="u" name="serial" direction="in"/>
    <arg type="u" name="crtc" direction="in"/>
    <arg type="aq" name="red" direction="in"/>
    <arg type="aq" name="green" direction="in"/>
    <arg type="aq" name="blue" direction="in"/>
  </method>
  <method name="GetCurrentState">
    <arg type="u" name="serial" direction="out"/>
    <arg type="a((ssss)a(siiddada{sv})a{sv})" name="monitors" direction="out"/>
    <arg type="a(iiduba(ssss)a{sv})" name="logical_monitors" direction="out"/>
    <arg type="a{sv}" name="properties" direction="out"/>
  </method>
  <method name="ApplyMonitorsConfig">
    <arg type="u" name="serial" direction="in"/>
    <arg type="u" name="method" direction="in"/>
    <arg type="a(iiduba(ssa{sv}))" name="logical_monitors" direction="in"/>
    <arg type="a{sv}" name="properties" direction="in"/>
  </method>
  <method name="SetOutputCTM">
    <arg type="u" name="serial" direction="in"/>
    <arg type="u" name="output" direction="in"/>
    <arg type="(ttttttttt)" name="ctm" direction="in"/>
  </method>
  <signal name="MonitorsChanged"/>
  <property type="(uaa{sv})" name="Backlight" access="read"/>
  <property type="i" name="PowerSaveMode" access="readwrite"/>
  <property type="b" name="PanelOrientationManaged" access="read"/>
  <property type="b" name="ApplyMonitorsConfigAllowed" access="read"/>
  <property type="b" name="NightLightSupported" access="read"/>
  <property type="b" name="HasExternalMonitor" access="read"/>
</node>
```

> `GetResources` / `ApplyConfiguration` are the **old (X11-era) API.** On Wayland you use
> `GetCurrentState` / `ApplyMonitorsConfig`. r2 picked the right API.

### 1.2 The `GetCurrentState` schema — upstream documentation `[SOURCE]`

From the comment in `data/dbus-interfaces/org.gnome.Mutter.DisplayConfig.xml`, complete:

```
@monitors  a((ssss)a(siiddada{sv})a{sv})   — connected physical monitors
  * s connector : connector name (HDMI-1, DP-1, eDP-1 …)
  * s vendor    : vendor
  * s product   : product name
  * s serial    : product serial number
  * a(siiddada{sv}) modes:
      * s  id                : mode id (STRING — to be sent back verbatim)
      * i  width             : physical pixel width
      * i  height            : physical pixel height
      * d  refresh rate      : refresh rate
      * d  preferred scale   : computed preferred scale
      * ad supported scales  : the scales this mode supports
      * a{sv} properties:
          - "is-current"        (b)
          - "is-preferred"      (b)
          - "is-interlaced"     (b)
          - "refresh-rate-mode" (s) : "variable" | "fixed"  (absent means "fixed")
  * a{sv} properties:
      - "width-mm"  (i)
      - "height-mm" (i)
      - "is-underscanning" (b)
      - "max-screen-size" (ii)
      - "is-builtin" (b)
      - "display-name" (s)
      - "privacy-screen-state" (bb)
      - "min-refresh-rate" (i)   : lowest refresh while VRR is enabled
      - "is-for-lease" (b)
      - "color-mode" (u)
      - "supported-color-modes" (au)
      - "rgb-range" (u)

Color modes:       0 : default     1 : BT.2100
RGB quantization:  1 : auto        2 : full        3 : limited

@logical_monitors  a(iiduba(ssss)a{sv})
  * i x, * i y, * d scale, * u transform, * b primary,
  * a(ssss) monitors: (connector, vendor, product, serial)
  * a{sv} properties

transform: 0=normal 1=90° 2=180° 3=270° 4=flipped 5=90°flipped 6=180°flipped 7=270°flipped

@properties
  * "layout-mode" (u)                    : 1=logical  2=physical
  * "supports-changing-layout-mode" (b)
  * "global-scale-required" (b)
```

⚠️ **Documentation gap:** the XML comment lists the color modes as `0` and `1`, but
`src/backends/meta-output.h` defines three values and this machine supports all three:

```c
enum _MetaColorMode
{
  META_COLOR_MODE_DEFAULT    = 0,
  META_COLOR_MODE_BT2100     = 1,
  META_COLOR_MODE_SDR_NATIVE = 2,
};

typedef enum _MetaOutputRGBRange
{
  META_OUTPUT_RGB_RANGE_UNKNOWN = 0,
  META_OUTPUT_RGB_RANGE_AUTO,      /* 1 */
  META_OUTPUT_RGB_RANGE_FULL,      /* 2 */
  META_OUTPUT_RGB_RANGE_LIMITED,   /* 3 */
} MetaOutputRGBRange;
```

`sdr-native` was added in GNOME 50 (correct presentation of SDR content on wide-gamut
displays).

### 1.3 This machine's raw `GetCurrentState` output `[MEASURED]`

**48,805 bytes** in total, 18 modes at 2560×1600 (9 fixed + 9 `+vrr`), plus a large
number of lower resolutions overall. The panel property dictionary and the logical
monitor:

```
serial = uint32 2

monitor spec = ('eDP-1', 'SDC', 'ATNA60HU06-0 ', '0x00000000')
                                  ↑ THE TRAILING SPACE IS REAL — do not trim!

monitor properties = {
  'is-builtin':            <true>,
  'display-name':          <'Yerleşik monitör'>,
  'min-refresh-rate':      <48>,
  'is-for-lease':          <false>,
  'color-mode':            <uint32 1>,           ← BT.2100 = HDR ON
  'supported-color-modes': <[uint32 0, 2, 1]>,   ← default, sdr-native, bt2100
  'rgb-range':             <uint32 1>            ← auto
}

logical_monitors = [ (0, 0, 1.25, uint32 0, true,
                      [('eDP-1','SDC','ATNA60HU06-0 ','0x00000000')], {}) ]

properties = { 'layout-mode': <uint32 1>, 'supports-changing-layout-mode': <true> }
```

The **complete list** of 2560×1600 mode ids (these exact strings will be used):

```
2560x1600@240.000        2560x1600@240.000+vrr      (240.00021362304688 Hz)
2560x1600@164.965        2560x1600@164.965+vrr      (164.96502685546875)
2560x1600@143.956        2560x1600@143.956+vrr      (143.95622253417969)
2560x1600@119.963        2560x1600@119.963+vrr      (119.96276092529297)
2560x1600@119.935        2560x1600@119.935+vrr
2560x1600@89.950         2560x1600@89.950+vrr
2560x1600@60.000         2560x1600@60.000+vrr
2560x1600@59.987         2560x1600@59.987+vrr
2560x1600@59.972         2560x1600@59.972+vrr
```

Supported scales of the 240 Hz mode:
`[1.0, 1.25, 1.3333333730697632, 1.6666666269302368, 2.0, 2.5, 2.6666667461395264, 3.3333332538604736]`
The current scale is **1.25**.

The `+vrr` variant is **a separate mode id**; it carries
`{'refresh-rate-mode': <'variable'>}` in its property dictionary. The fixed variant's
dictionary is empty. **The currently active mode is `2560x1600@240.000` — that is, NOT
`+vrr`, so VRR is off** `[MEASURED]`.

### 1.4 The `ApplyMonitorsConfig` schema `[SOURCE]`

```
@serial  : the serial number obtained from GetCurrentState
@method  : 0 = verify      (validate, do not apply)
           1 = temporary   (apply, do NOT write to disk)
           2 = persistent  (apply and write to monitors.xml — OPENS A CONFIRMATION DIALOG)

@logical_monitors  a(iiduba(ssa{sv}))
  * i  layout x
  * i  layout y
  * d  scale
  * u  transform
  * b  primary
  * a(ssa{sv}) monitors:
      * s connector
      * s monitor mode ID
      * a{sv} monitor properties:
          - "underscanning" (b)
          - "color-mode"    (u)   ← "Defaults to default." ⚠️
          - "rgb-range"     (u)   ← read in the code, not written in the XML documentation

@properties  a{sv}
  * "layout-mode"       (u)
  * "monitors-for-lease" (a(ssss))
```

### 1.5 ⚠️ The `color-mode` pitfall — source + measurement

`src/backends/meta-monitor-manager.c`, `create_monitor_config_from_variant()`:

```c
MetaColorMode color_mode = META_COLOR_MODE_DEFAULT;
uint32_t color_mode_value;
MetaOutputRGBRange rgb_range = META_OUTPUT_RGB_RANGE_UNKNOWN;
uint32_t rgb_range_value;

g_variant_get (monitor_config_variant, "(ss@a{sv})", &connector, &mode_id, &properties_variant);
...
if (g_variant_lookup (properties_variant, "color-mode", "u", &color_mode_value))
  color_mode = color_mode_value;

if (g_variant_lookup (properties_variant, "rgb-range", "u", &rgb_range_value))
  rgb_range = rgb_range_value;
...
monitor_config = g_new0 (MetaMonitorConfig, 1);
*monitor_config = (MetaMonitorConfig) {
  .monitor_spec         = monitor_spec,
  .mode_spec            = monitor_mode_spec,
  .enable_underscanning = enable_underscanning,
  .color_mode           = color_mode,
  .rgb_range            = rgb_range,
};
```

`ApplyMonitorsConfig` is a **full-state** API: everything that is not sent falls back to
its default. The measurement is in §SUMMARY-1.

### 1.6 `~/.config/monitors.xml` — the actual content on this machine `[MEASURED]`

```xml
<monitors version="2">
  <configuration>
    <layoutmode>logical</layoutmode>
    <logicalmonitor>
      <x>0</x>
      <y>0</y>
      <scale>1.25</scale>
      <primary>yes</primary>
      <monitor>
        <monitorspec>
          <connector>eDP-1</connector>
          <vendor>SDC</vendor>
          <product>ATNA60HU06-0 </product>
          <serial>0x00000000</serial>
        </monitorspec>
        <mode>
          <width>2560</width>
          <height>1600</height>
          <rate>240.000</rate>
        </mode>
        <colormode>bt2100</colormode>
      </monitor>
    </logicalmonitor>
  </configuration>
</monitors>
```

The element names on the writer side in `meta-monitor-config-store.c` `[SOURCE]`:

| element | values |
|---|---|
| `<colormode>` | `bt2100` · `sdr-native` · (absent means default) |
| `<rgbrange>` | `auto` · `full` · `limited` |
| `<ratemode>` | `variable` (written only in VRR mode) |

```c
g_string_append_printf (buffer, "%s<rgbrange>%s</rgbrange>\n", ...);
...
color_mode_str = "bt2100";      /* META_COLOR_MODE_BT2100 */
color_mode_str = "sdr-native";  /* META_COLOR_MODE_SDR_NATIVE */
g_string_append_printf (buffer, "%s<colormode>%s</colormode>\n", ...);
...
g_string_append_printf (buffer, "          <ratemode>variable</ratemode>\n");
```

The current file has **no** `<ratemode>` → VRR is off in the stored configuration.

### 1.7 Why `method=2` cannot be used for automation `[SOURCE]`

`meta-monitor-manager.c`:
```c
#define DEFAULT_DISPLAY_CONFIGURATION_TIMEOUT 20

static void
request_persistent_confirmation (MetaMonitorManager *manager)
{
  int timeout_s = meta_monitor_manager_get_display_configuration_timeout (manager);
  manager->persistent_timeout_id =
      g_timeout_add_seconds_once (timeout_s, save_config_timeout, manager);
  g_signal_emit (manager, signals[CONFIRM_DISPLAY_CHANGE], 0);
}

static void
save_config_timeout (gpointer user_data)
{
  MetaMonitorManager *manager = user_data;
  restore_previous_config (manager);   /* ← REVERT if not confirmed within 20 s */
  manager->persistent_timeout_id = 0;
}
```

Inside `meta_monitor_manager_handle_apply_monitors_config()`:
```c
if (method == META_MONITORS_CONFIG_METHOD_PERSISTENT)
  request_persistent_confirmation (manager);
```

The gnome-shell side (`js/ui/windowManager.js`):
```js
this._shellwm.connect('confirm-display-change', this._confirmDisplayChange.bind(this));
...
const title = _('Keep these display settings?');
this._cancelButton = this.addButton({ label: _('Revert Settings'), action: this._onFailure.bind(this), key: Clutter.KEY_Escape });
this._okButton     = this.addButton({ label: _('Keep Changes'),   action: this._onSuccess.bind(this), default: true });
```

The countdown is updated once per second in gnome-shell
(*"Settings changes will revert in %d seconds"*). Confirmation is **not exposed** on
D-Bus — it is only possible through gnome-shell's `complete_display_change(true)` call.
In other words, **an external client cannot confirm `method=2`.**

### 1.8 `serial` semantics and error formats `[MEASURED + SOURCE]`

`serial` **does not increment on every ApplyMonitorsConfig**; it increments only when
the hardware state is re-read (`manager->serial++` inside
`meta_monitor_manager_real_read_current_state()`). On this machine it was still `2`
after dozens of applies `[MEASURED]`.

Error messages `[MEASURED]`:

```
[stale serial]
GDBus.Error:org.freedesktop.DBus.Error.AccessDenied:
    The requested configuration is based on stale information

[invalid mode id '2560x1600@60']
GDBus.Error:org.freedesktop.DBus.Error.InvalidArgs:
    Invalid mode '2560x1600@60' specified
```

→ **The mode id requires an exact string match**; writing `240.000` instead of `240` is
mandatory. There is no rounding or normalization (unlike KDE).

`method=0` (verify) does not apply, it only validates `[MEASURED]` — the cheap answer to
"is this mode valid on this machine?".

### 1.9 Latency measurement `[MEASURED]`

Return time of the `ApplyMonitorsConfig` D-Bus call, 3 round trips:

```
tur1 -> 2560x1600@60.000              9.1 ms
tur1 -> 2560x1600@240.000             9.2 ms
tur2 -> 2560x1600@60.000             10.7 ms
tur2 -> 2560x1600@240.000            26.4 ms
tur3 -> 2560x1600@60.000             13.7 ms
tur3 -> 2560x1600@240.000             9.4 ms
```

`GetCurrentState` reflects the new mode **28.4 ms** after a 240→60 transition.
The screen did not blank; the mode switch is not visually noticeable.

⚠️ One outlier of **1262 ms** was observed once (in the 60→240 direction, right after
back-to-back error tests). So **the 25 s D-Bus timeout is sufficient, but the call is
blocking** — it must be invoked asynchronously from the GUI main loop.

### 1.10 When a temporary (`method=1`) configuration is lost `[SOURCE / INFERENCE]`

`meta_monitor_manager_ensure_configured()` tries the following order on every event that
requires reconfiguration (hotplug, lid, resume, GPU re-read):

```c
use_stored_config = should_use_stored_config (manager);
if (use_stored_config)
  method = META_MONITORS_CONFIG_METHOD_PERSISTENT;
...
if (use_stored_config)
  {
    config = meta_monitor_config_manager_get_stored (manager->config_manager);
    ... /* monitors.xml — 240 Hz — THIS IS TRIED FIRST */
  }
/* only if that fails: current → previous → linear → fallback */
```

```c
static gboolean
should_use_stored_config (MetaMonitorManager *manager)
{
  return (manager->in_init ||
          !meta_monitor_manager_has_hotplug_mode_update (manager));
}
```

`[INFERENCE]` On a laptop panel `has_hotplug_mode_update` is normally false →
`use_stored_config` is true → **the 240 Hz in `monitors.xml` comes back on every
reconfiguration event.** A temporary 60 Hz is lost after suspend/resume, closing/opening
the lid, or plugging in an external monitor.

**Design consequence:** the session agent **must listen to the `MonitorsChanged` signal
and re-apply if necessary.** This should be added to the exit criteria of r2 §Phase 2.

### 1.11 Working reference code (verified on this machine) `[MEASURED]`

```python
#!/usr/bin/env python3
"""GNOME backend: change the mode, preserve color-mode and rgb-range."""
import gi
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

def _call(method, params=None, sig_out=None):
    return bus.call_sync(
        "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
        "org.gnome.Mutter.DisplayConfig", method, params, sig_out,
        Gio.DBusCallFlags.NONE, 25000, None)

def status():
    serial, monitors, logicals, props = _call("GetCurrentState").unpack()
    (conn, vendor, product, ser), modes, mprops = monitors[0]
    return {
        "serial": serial,
        "conn": conn,
        "modes": [(m[0], m[3], m[6].get("refresh-rate-mode") == "variable") for m in modes],
        "current": next(m[0] for m in modes if m[6].get("is-current")),
        "color_mode": mprops.get("color-mode", 0),
        "rgb_range": mprops.get("rgb-range", 0),
        "logical": logicals[0],           # (x, y, scale, transform, primary, [spec], {})
    }

def apply_hz(st, mode_id, persistent=False):
    x, y, scale, transform, primary, _spec, _p = st["logical"]
    monprops = {"color-mode": GLib.Variant("u", st["color_mode"])}
    if st["rgb_range"]:                   # 0 = UNKNOWN, do not send
        monprops["rgb-range"] = GLib.Variant("u", st["rgb_range"])
    params = GLib.Variant(
        "(uua(iiduba(ssa{sv}))a{sv})",
        (st["serial"],
         2 if persistent else 1,          # 2 → opens the 20 s CONFIRMATION DIALOG!
         [(x, y, scale, transform, primary, [(st["conn"], mode_id, monprops)])],
         {}))
    _call("ApplyMonitorsConfig", params, GLib.VariantType("()"))

# Usage
st = status()
apply_hz(st, "2560x1600@60.000")          # HDR is preserved
```

**Critical detail:** when building the GLib.Variant in nested form, embedding an
already-constructed `GLib.Variant` object into the tuple gives
`TypeError: Expected GLib.Variant, but got int`. The whole structure must be built in a
**single** `GLib.Variant(format, value)` call; only the *values* of the `a{sv}`
dictionary are `GLib.Variant` `[MEASURED]`.

---

## 2. KDE Plasma 6

### 2.1 Architecture: display configuration is **not on D-Bus, it is in the Wayland protocol** `[SOURCE]`

This is the biggest structural difference from GNOME. The **complete** method list of the
`org.kde.KWin` D-Bus interface (`src/dbusinterface.h`):

```cpp
class DBusInterface : public QObject, protected QDBusContext
{
    Q_CLASSINFO("D-Bus Interface", "org.kde.KWin")
public: // PROPERTIES
    Q_PROPERTY(bool showingDesktop READ showingDesktop NOTIFY showingDesktopChanged)
public Q_SLOTS: // METHODS
    int currentDesktop();
    Q_NOREPLY void killWindow();
    void nextDesktop();
    void previousDesktop();
    Q_NOREPLY void reconfigure();
    bool setCurrentDesktop(int desktop);
    QString supportInformation();
    QString activeOutputName();          // ← the ONLY display-related method
    Q_NOREPLY void showDebugConsole();
    Q_NOREPLY void replace();
    QVariantMap queryWindowInfo();
    QVariantMap getWindowInfo(const QString &uuid);
    Q_NOREPLY void showDesktop(bool show);
};
```

The other KWin D-Bus interfaces: `org.kde.kwin.Compositing`,
`org.kde.KWin.VirtualDesktopManager`, `org.kde.KWin.Plugins`.
**None of them has mode / refresh rate / HDR / VRR.**

The only route to display configuration is the **`kde_output_management_v2` Wayland
protocol.** What that means:

| client | route |
|---|---|
| C++ | `libkscreen` (`KF6::Screen`) |
| CLI | `kscreen-doctor` (the `src/doctor/` subdirectory of libkscreen) |
| Python | **NO direct binding** → `kscreen-doctor` subprocess |
| Rust | `wayland-client` + generation from the protocol XML (high cost) |

`[INFERENCE]` **In practice the application's KDE backend has to be a `kscreen-doctor`
subprocess.** Writing your own Wayland client means reproducing the functionality of
libkscreen's `waylandconfig.cpp` + `waylandoutputdevice.cpp` +
`waylandoutputmanagement.cpp` files (~1500 lines).

### 2.2 The `kde-output-management-v2` protocol — raw XML `[SOURCE]`

Version **22** (master, 2026-07-31). 539 lines in total. The core requests:

```xml
<interface name="kde_output_configuration_v2" version="22">
  <description summary="configure single output devices">
    outputconfiguration is a client-specific resource that can be used to ask
    the server to apply changes to available output devices.

    The client receives a list of output devices from the registry. When it wants
    to apply new settings, it creates a configuration object from the
    outputmanagement global, writes changes through this object's enable, scale,
    transform and mode calls. It then asks the server to apply these settings in
    an atomic fashion, for example through Linux' DRM interface.

    The server signals back whether the new settings have applied successfully
    or failed to apply. outputdevice objects are updated after the changes have been
    applied to the hardware and before the server side sends the applied event.
  </description>

  <enum name="error">
    <entry name="already_applied" value="0" summary="the config is already applied"/>
  </enum>

  <request name="enable">
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="enable" type="int" summary="1 to enable or 0 to disable this output"/>
  </request>

  <request name="mode">
    <description summary="switch output-device to mode">
      Sets the mode for a given output.
    </description>
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="mode" type="object" interface="kde_output_device_mode_v2" summary="the mode to apply"/>
  </request>

  <request name="scale">
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="scale" type="fixed" summary="scaling factor"/>
  </request>

  <request name="apply">
    <description summary="apply configuration changes to all output devices">
      Asks the server to apply property changes requested through this outputconfiguration
      object to all outputs on the server side.

      The output configuration can be applied only once. The already_applied protocol error
      will be posted if the apply request is called the second time.
    </description>
  </request>

  <event name="applied"/>
  <event name="failed"/>
  <event name="failure_reason"><arg name="reason" type="string"/></event>
</interface>
```

The VRR and HDR requests:

```xml
  <enum name="vrr_policy">
    <entry name="never" value="0"/>
    <entry name="always" value="1"/>
    <entry name="automatic" value="2"/>
  </enum>

  <request name="set_vrr_policy">
    <description summary="set the VRR policy">
      Set what policy the compositor should employ regarding its use of
      variable refresh rate.
    </description>
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="policy" type="uint" enum="vrr_policy"/>
  </request>

  <request name="set_high_dynamic_range" since="4">
    <description summary="change if HDR should be enabled">
      Sets whether or not the output should be set to HDR mode.
    </description>
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="enable_hdr" type="uint" summary="1 to enable, 0 to disable hdr"/>
  </request>

  <request name="set_wide_color_gamut" since="4">
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="enable_wcg" type="uint" summary="1 to enable, 0 to disable wcg"/>
  </request>

  <request name="set_sdr_brightness" since="4">
    <description summary="set the brightness for sdr content">
      Sets the brightness of standard dynamic range content in nits. Only has an effect
      while the output is in HDR mode. Note that while the value is in nits, that doesn't
      necessarily translate to the same brightness on the screen.
    </description>
    <arg name="outputdevice" type="object" interface="kde_output_device_v2"/>
    <arg name="sdr_brightness" type="uint"/>
  </request>
```

Version history (which feature arrived in which protocol version):

```
v2  set_primary_output        v13 set_replication_source
v3  set_priority              v14 set_ddc_ci_allowed
v4  set_high_dynamic_range    v15 set_max_bits_per_color
    set_sdr_brightness        v16 set_edr_policy
    set_wide_color_gamut      v17 set_sharpness
v5  set_auto_rotate_policy    v18 set_custom_modes
v6  set_icc_profile_path      v19 set_auto_brightness
v7  set_brightness_overrides  v20 set_hdr_icc_profile_path
    set_sdr_gamut_wideness        set_hdr_color_profile_source
v8  set_color_profile_source  v21 set_abm_level
v9  set_brightness            v22 kde_mode_list_v2.add_cvt
v10 set_color_power_tradeoff
v11 set_dimming
```

**The refresh rate unit is mHz** (`kde-output-device-v2.xml`):
```xml
<event name="refresh">
  <description summary="mode refresh rate">
    This event describes the mode's fixed vertical refresh rate. It is only
    sent if the mode has a fixed refresh rate.
  </description>
  <arg name="refresh" type="int" summary="vertical refresh rate in mHz"/>
</event>
```

### 2.3 `kscreen-doctor` — full syntax (the help text in the source) `[SOURCE]`

`src/doctor/main.cpp`, verbatim:

```
kscreen-doctor allows to change the screen setup from the command-line.

Setting the output configuration is done in an atomic fashion, all settings
are applied in a single command.
kscreen-doctor can be used to enable and disable outputs, to position screens,
change resolution (mode setting), etc.. You should put all your options into
a single invocation of kscreen-doctor, so they can all be applied at once.

Usage examples:

   Show output information:
   $ kscreen-doctor -o
   Output: 1 eDP-1 enabled connected Panel Modes: Modes: 1:800x600@60 [...] Geometry: 0,0 1280x800
   Output: 70 HDMI-2 enabled connected  HDMI Modes: 1:800x600@60 [...] Geometry: 1280,0 1920x1080

   Disable the hdmi output, enable the laptop panel and set it to a specific mode
   $ kscreen-doctor output.HDMI-2.disable output.eDP-1.mode.1 output.eDP-1.enable

   Position the hdmi monitor on the right of the laptop panel
   $ kscreen-doctor output.HDMI-2.position.1280,0 output.eDP-1.position.0,0

   Set resolution mode
   $ kscreen-doctor output.HDMI-2.mode.1920x1080@60

   Set scale (note: fractional scaling is only supported on wayland)
   $ kscreen-doctor output.HDMI-2.scale.2

   Set rotation (possible values: none, left, right, inverted, flipped, flipped90, flipped180, flipped270)
   $ kscreen-doctor output.HDMI-2.rotation.left

   Set HDR mode (possible values: enable, disable)
   $ kscreen-doctor output.HDMI-2.hdr.enable

   Set SDR brightness (possible values: 100-1000)
   $ kscreen-doctor output.HDMI-2.sdr-brightness.300

   Toggle HDR and wide color gamut for the current active display
   $ kscreen-doctor output.activeOutput.hdrAndWcg.toggle

   Set brightness on non HDR screens (possible values: 0-100)
   $ kscreen-doctor output.HDMI-2.brightness.10

   Set wide color gamut mode (possible values: enable, disable)
   $ kscreen-doctor output.HDMI-2.wcg.enable

   Set ICC profile path for SDR mode
   $ kscreen-doctor output.HDMI-2.iccprofile."/path/to/profile.icc"

   Set color profile source for SDR mode (possible values: sRGB, ICC, EDID)
   $ kscreen-doctor output.HDMI-2.colorProfileSource.ICC

   Set ICC profile path for HDR mode
   $ kscreen-doctor output.HDMI-2.hdrIccProfile."/path/to/profile.icc"

   Set color profile source for HDR mode (possible values: ICC, EDID)
   $ kscreen-doctor output.HDMI-2.hdrColorProfileSource.ICC

   Show dpms information:
   $ kscreen-doctor --dpms show

   Set dpms mode: (possible values: on, off)
   $ kscreen-doctor --dpms on

   Add a custom mode: (arguments: width,height,refresh rate in mHz,blanking 'reduced' or 'full')
   $ kscreen-doctor output.1.addCustomMode.1920.1080.75000.full

   Remove a custom mode: (arguments: index in the custom mode list)
   $ kscreen-doctor output.1.removeCustomMode.0
```

Flags: `-o|--outputs`, `-j|--json`, `-d|--dpms <off|on|show>`, `-h|--help`.

Error codes (comment in main.cpp):
```
2 : general parse error
3 : output id parse error
4 : mode id parse error
5 : position parse error
8 : invalid output id
9 : invalid mode id
```

The **complete** list of subcommands supported by `parseOutputArgs()` (doctor.cpp):

```
output.X.enable            output.X.disable           output.X.primary
output.X.priority.N        output.X.mode.Y            output.X.position.X,Y
output.X.scale.N           output.X.orientation.DIR   output.X.rotation.DIR
output.X.overscan.N        output.X.mirror.ID|none
output.X.hdr.enable|disable|toggle
output.X.wcg.enable|disable|toggle
output.X.hdrAndWcg.enable|disable|toggle
output.X.sdr-brightness.N          (50-10000 nit)
output.X.sdr-gamut.N               (0-100)
output.X.iccprofile.PATH           output.X.hdrIccProfile.PATH
output.X.colorProfileSource.sRGB|ICC|EDID
output.X.hdrColorProfileSource.ICC|EDID
output.X.vrrpolicy.never|always|automatic
output.X.rgbrange.automatic|full|limited
output.X.brightness.N              (0-100)
output.X.dimming.N                 (0-100)
output.X.sharpness.N               (0-100)
output.X.colorPowerTradeoff.preferEfficiency|preferAccuracy
output.X.maxbpc.N|automatic        (6-16, even)
output.X.ddcCi.allow|disallow
output.X.edrPolicy.never|always
output.X.maxBrightnessOverride.N|disable
output.X.maxAverageBrightnessOverride.N|disable
output.X.minBrightnessOverride.N|disable
output.X.addCustomMode.W.H.REFRESH_mHz[.reduced|full]
output.X.removeCustomMode.INDEX
output.X.autoBrightness.enable|disable
output.X.autoRotatePolicy.never|inTabletMode|always
output.X.abm.LEVEL                 (0-4)
```

In place of `X`: the connector name (`eDP-1`), a UUID, a numeric id, or the special
value **`activeOutput`** (it calls KWin's `org.kde.KWin.activeOutputName()` D-Bus method
to find the currently active display):

```cpp
if (outputQuery == QLatin1String("activeOutput")) {
    QDBusMessage message = QDBusMessage::createMethodCall(QStringLiteral("org.kde.KWin"),
                                                          QStringLiteral("/KWin"),
                                                          QStringLiteral("org.kde.KWin"),
                                                          QStringLiteral("activeOutputName"));
    auto reply = QDBusConnection::sessionBus().call(message);
    ...
    outputQuery = args.first().toString();
}
```

### 2.4 ⚠️ Mode-name ambiguity — evidence from the source `[SOURCE]`

**Listing** (`showOutputs()`, two decimals):
```cpp
auto name = QStringLiteral("%1x%2@%3")
                .arg(QString::number(mode->size().width()),
                     QString::number(mode->size().height()),
                     QString::number(mode->refreshRate(), 'f', 2));
if (mode == output->currentMode())    name = green + name + QLatin1Char('*') + cr;
if (mode == output->preferredMode())  name = name + QLatin1Char('!');
cout << " " << mode->id() << ":" << name << " ";
```

**Matching** (`findMode()`, rounded to an integer):
```cpp
KScreen::ModePtr Doctor::findMode(OutputPtr output, const QString &query)
{
    for (const KScreen::ModePtr &mode : output->modes()) {
        auto name = QStringLiteral("%1x%2@%3")
                        .arg(QString::number(mode->size().width()),
                             QString::number(mode->size().height()),
                             QString::number(qRound(mode->refreshRate())));
        if (mode->id() == query || name == query) {
            qCDebug(KSCREEN_DOCTOR) << "Taddaaa! Found mode" << mode->id() << name;
            return mode;
        }
    }
    cout << "Output mode " << query << " not found." << Qt::endl;
    return ModePtr();
}
```

The refresh rates KWin would report for this panel (mHz→Hz,
`CvtModeline::refreshRate()` = `(clock * 1000000LL / htotal + vtotal / 2) / vtotal`,
integer mHz):

| actual Hz (mutter) | what KDE would show | `qRound` name |
|---|---|---|
| 240.00021 | `2560x1600@240.00` | `2560x1600@240` |
| 164.96503 | `@164.97` | `@165` |
| 143.95622 | `@143.96` | `@144` |
| 119.96276 | `@119.96` | **`@120`** |
| 119.935 | `@119.94` | **`@120`** ← collision |
| 89.950 | `@89.95` | `@90` |
| 60.000 | `@60.00` | **`@60`** |
| 59.987 | `@59.99` | **`@60`** ← collision |
| 59.972 | `@59.97` | **`@60`** ← collision |

`findMode` returns the first match; because `output->modes()` is a
`QMap<QString, ModePtr>` it is traversed in **string order** (`"1", "10", "11", …, "2",
…`) — so which 60 Hz mode gets picked depends on the order in which mode ids were
assigned.

**`kscreenctl` has fixed this bug** (`util.cpp`, 0.01 Hz tolerance):
```cpp
KScreen::ModePtr mode;
for (const auto &candidate : availableModes) {
    if (candidate->size() != QSize(*width, *height)) continue;
    if (std::abs(candidate->refreshRate() - *refreshRate) < 0.01) mode = candidate;
}
return mode;
```
With that tolerance `2560x1600@60` matches only `60.000` (`59.987` is 0.013 away).

### 2.5 ⚠️ Mode ids are **generated on the client side** `[SOURCE]`

`backends/kwayland/waylandoutputdevicemode.cpp`:
```cpp
static QString nextId()
{
    static uint id = 1;
    return QString::number(id++);
}

WaylandOutputDeviceMode::WaylandOutputDeviceMode(struct ::kde_output_device_mode_v2 *object)
    : QtWayland::kde_output_device_mode_v2(object)
    , m_id(nextId())
{
}

void WaylandOutputDeviceMode::kde_output_device_mode_v2_refresh(int32_t refresh)
{
    m_refreshRate = refresh / 1000.0;      /* mHz → Hz */
}
```

So the numbers `1`, `2`, `3` … **do not come from the compositor**; every `kscreen-doctor`
process numbers the modes itself, in the order it receives them. In practice:

- Two back-to-back invocations in the same KWin session produce **the same** ids
  (KWin always sends the modes in the same order) → read them with `-j`, use them
  immediately: safe.
- If KWin restarts, if the driver changes, or if a custom mode is added, the ids
  **can shift** → storing a mode id in persistent configuration is **wrong**; store
  `WxH@Hz` and convert it to an id at the moment of use.

### 2.6 `kscreen-doctor -j` JSON keys `[SOURCE]`

The set of keys produced by `src/configserializer.cpp` (complete):

```
screen: id, maxSize, minSize, currentSize, maxActiveOutputsCount
outputs[]: id, name, type, icon, connected, enabled, priority, rotation,
           scale, pos {x,y}, size {width,height}, sizeMM {width,height},
           currentModeId, preferredModes[], clones[], edid,
           followPreferredMode, overscan, vrrPolicy, rgbRange,
           hdr, wcg, sdr-brightness, iccProfilePath, autoRotatePolicy,
           replicationSource, maxBpc, ddcCiAllowed, brightness, edrPolicy,
           modes[]: { id, name, size {width,height}, refreshRate }
tabletModeAvailable, tabletModeEngaged
```

This is the KDE backend's **read** path: `kscreen-doctor -j` → JSON → take the `id` of
the mode in `modes[]` closest to the target `refreshRate` →
`kscreen-doctor output.<name>.mode.<id>`.

### 2.7 `kscreenctl` — NEW, but **not released yet** `[SOURCE]`

It was added to the `plasma/kscreen` repository in a single commit on 2026-07-24
("kscreenctl: New utility", Vlad Zahorodnii). The last tag is **v6.7.3 (2026-07-14)** —
so `kscreenctl` is **NOT in 6.7.3**, it will arrive in 6.8 at the earliest. In the
Arch/CachyOS repositories today it is `kscreen 6.7.3-1` `[MEASURED]`.

Subcommands (`kscreenctl/command/output/`):
```
above  below  left-of  right-of  self  get-name
list-modes  set-mode  list-custom-modes  add-custom-mode  remove-custom-mode
set-enabled  toggle-enabled  set-position  set-primary  set-priority
set-rotation  set-scale  set-overscan  set-replica-of  set-rgb-range
set-hdr  toggle-hdr  set-wcg  toggle-wcg  set-hdr-and-wcg  toggle-hdr-and-wcg
set-sdr-brightness  set-sdr-gamut  set-brightness  set-dimming  set-sharpness
set-auto-brightness  toggle-auto-brightness  set-abm  set-auto-rotate
set-icc-profile  set-hdr-icc-profile  set-color-profile-source
set-hdr-color-profile-source  set-color-power-tradeoff  set-ddc-ci-allowed
set-edr-policy  set-maxbpc  set-vrr-policy
set-max-peak-brightness-override  set-max-average-brightness-override
set-min-brightness-override  calibrate-hdr
```
Top level: `identify`, `list-outputs`, `off`, `on`.

`set-mode.cpp`:
```cpp
static int run(KScreen::OutputPtr output, KScreen::ConfigPtr config)
{
    const auto mode = modeByQuery(output, arguments[0]);
    if (!mode) {
        std::println(std::cerr, "Unknown mode: {}", arguments[0].toStdString());
        return 1;
    }
    const QSize previousSize = output->explicitLogicalSizeInt();
    output->setCurrentModeId(mode->id());
    output->setSize(mode->size());
    output->setExplicitLogicalSize(config->logicalSizeForOutputInt(*output));
    snapOutputAfterResize(output, previousSize, config);
    return applyConfig(config);
}

OUTPUT_COMMAND_EXAMPLE("Set the 1920x1080@60 mode as the current mode. Note that you can also
address modes by their IDs in `list-modes` or without the refresh rate, e.g. 1920x1080",
"DP-1 set-mode 1920x1080@60")
```

Here `applyConfig` returns the **correct** exit code:
```cpp
int applyConfig(KScreen::ConfigPtr config)
{
    auto operation = new KScreen::SetConfigOperation(config);
    if (operation->exec()) {
        return 0;
    } else {
        std::println(std::cerr, "Failed to apply output configuration: {}", operation->errorString().toStdString());
        return 1;
    }
}
```

`[INFERENCE]` **Write against `kscreen-doctor` today, and probe `kscreenctl` as a second
priority in the backend** (`which kscreenctl` → prefer it if present). Their syntaxes are
completely different, but both use the same libkscreen API.

### 2.8 HDR on KDE — a mode change does not break it, but **hdr + wcg must be enabled together** `[SOURCE]`

The delta model was proved in §SUMMARY-2. An additional pitfall on top of it:
bugs.kde.org **#494157** ("Switching to HDR with kscreen-doctor does not work
(regression)", KScreen 6.1.5) was closed `RESOLVED NOT A BUG`. Comment 2 by the developer
Amine Hassane:

> `hdr.enable` alone is not enough; `wcg.enable` is needed as well — *"But this was
> always the case."*

That is what the combined `hdrAndWcg.enable|disable|toggle` command is for.
In `kscreen-doctor -j`, `hdr` and `wcg` are **separate** fields; both must be `true`.

KWin's defaults for a new display (`outputconfigurationstore.cpp`):
```cpp
.rgbRange             = ... .value_or(BackendOutput::RgbRange::Automatic),
.vrrPolicy            = ... .value_or(VrrPolicy::Never),
.highDynamicRange     = existingData.highDynamicRange.value_or(false),
.referenceLuminance   = existingData.referenceLuminance.value_or(
                            std::clamp(output->maxAverageBrightnessOverride()
                            .value_or(output->advertisedMaxAverageBrightness()
                            .value_or(200)), 200.0, 500.0)),
.wideColorGamut       = existingData.wideColorGamut.value_or(false),
.autoRotationPolicy   = ... .value_or(BackendOutput::AutoRotationPolicy::InTabletMode),
.colorProfileSource   = ... .value_or(BackendOutput::ColorProfileSource::sRGB),
.hdrColorProfileSource= ... .value_or(BackendOutput::ColorProfileSource::EDID),
.brightness           = existingData.brightness.value_or(1.0),
.colorPowerTradeoff   = ... .value_or(BackendOutput::ColorPowerTradeoff::PreferEfficiency),
.edrPolicy            = ... .value_or(BackendOutput::EdrPolicy::Always),
```

→ **On KDE, HDR and VRR are OFF on first start**; unlike GNOME, the user has to turn them
on by hand. The application must ask "is HDR currently on?", not assume it.

### 2.9 VRR on KDE — **a policy independent of the mode** `[SOURCE]`

GNOME: VRR is part of the mode id (`…+vrr`) → picking a mode also picks VRR.
KDE: VRR is a separate `vrrPolicy` field (`Never` / `Always` / `Automatic`) → a mode
change **does not touch** VRR.

This is the second big difference that has to be hidden in the abstraction:

```
GNOME:  set_refresh(60, vrr=True)  → mode_id = "2560x1600@60.000+vrr"
KDE:    set_refresh(60, vrr=True)  → output.eDP-1.mode.<id>  +  output.eDP-1.vrrpolicy.automatic
                                     (the second command only if the policy changes)
```

### 2.10 Persistence: `~/.config/kwinoutputconfig.json` — the full format `[SOURCE]`

`OutputConfigurationStore::load()`:
```cpp
const QString jsonPath = QStandardPaths::locate(QStandardPaths::ConfigLocation,
                                                QStringLiteral("kwinoutputconfig.json"));
```
`OutputConfigurationStore::save()`:
```cpp
const QString path = QStandardPaths::writableLocation(QStandardPaths::ConfigLocation)
                     + "/kwinoutputconfig.json";
```
→ `$XDG_CONFIG_HOME/kwinoutputconfig.json`, in practice `~/.config/kwinoutputconfig.json`.

The file is **a two-section JSON array**: `{"name":"outputs","data":[…]}` and
`{"name":"setups","data":[…]}`.

**All** the keys written in an `outputs[]` entry (from the source, in write order):

```
edidIdentifier, edidHash, connectorName, mstPath,
mode { flags, cvt {clock,hdisplay,hsyncStart,hsyncEnd,htotal,hskew,
                   vdisplay,vsyncStart,vsyncEnd,vtotal,vscan,flags}
             | basic {width,height,refreshRate} },
scale, transform, overscan, rgbRange, vrrPolicy, highDynamicRange,
sdrBrightness, wideColorGamut, autoRotation, iccProfilePath, hdrIccProfilePath,
maxPeakBrightnessOverride, maxAverageBrightnessOverride, minBrightnessOverride,
sdrGamutWideness, colorProfileSource, hdrColorProfileSource, brightness,
allowSdrSoftwareBrightness, colorPowerTradeoff, uuid, detectedDdcCi, allowDdcCi,
maxBitsPerColor, edrPolicy, sharpness, customModes[], automaticBrightness,
autoBrightnessCurve, abmLevel
```

String values:
```
transform  : "Normal" | "Rotated90" | "Rotated180" | "Rotated270"
             | "Flipped" | "Flipped90" | "Flipped180" | "Flipped270"
rgbRange   : "Automatic" | "Limited" | "Full"
vrrPolicy  : "Never" | "Automatic" | "Always"
autoRotation: "Never" | "InTabletMode" | "Always"
colorPowerTradeoff : "PreferEfficiency" | "PreferAccuracy"
edrPolicy  : "never" | "always"          ← lowercase! the others are capitalized
```

⚠️ **`refreshRate` is in mHz** (240 Hz → `240000`). The documentation of KWin's
`BackendOutput::refreshRate()`: *"Returns the approximate vertical refresh rate of this
output, **in mHz**."*

A `setups[]` entry:
```json
{ "lidClosed": false,
  "outputs": [ { "enabled": true, "outputIndex": 0, "priority": 0,
                 "position": {"x":0,"y":0}, "replicationSource": "" } ] }
```

**Plasma 5 legacy:** if there is no entry in `kwinoutputconfig.json`, KWin reads the
`~/.local/share/kscreen/<md5>` files and migrates them
(`src/kscreenintegration.cpp`):
```cpp
const QString kscreenJsonPath = QStandardPaths::locate(QStandardPaths::GenericDataLocation,
                                                       QStringLiteral("kscreen/") % hash);
```

### 2.11 ⚠️ Correction to the `kscreenlockerrc` claim in the task text

`~/.config/kscreenlockerrc` is the settings file of the **screen locker** — timeout,
wallpaper, "wake and lock". It has **nothing to do** with refresh rate / mode / HDR.
The persistence files of display configuration are:

| file | what | who writes it |
|---|---|---|
| `~/.config/kwinoutputconfig.json` | **the single source of truth on Plasma 6**: mode, scale, HDR, VRR, brightness | KWin, after every successful apply |
| `~/.local/share/kscreen/<md5>` | Plasma 5 legacy, **read only** (for migration) | the old kded module |
| `~/.config/kscreenlockerrc` | screen locker — **unrelated** | kscreenlocker |
| `~/.config/kwinrc` | general KWin settings (effects, tiling…) — the display mode is **not here** | KWin/systemsettings |

### 2.12 KDE's default mode selection `[SOURCE]`

What `OutputConfigurationStore::chooseMode()` picks on a new display:

```cpp
// some high refresh rate displays advertise a 60Hz mode as preferred for compatibility reasons
// ignore that and choose the highest possible refresh rate by default instead
const auto highestRefresh = std::ranges::max_element(correctSize, [](const auto &n, const auto &nPlus1) {
    return n->refreshRate() < nPlus1->refreshRate();
});
// if the preferred mode size has a refresh rate that's too low for PCs,
// allow falling back to a mode with lower resolution and a more usable refresh rate
if (highestRefresh != correctSize.end() && (*highestRefresh)->refreshRate() >= 50000) {
    return *highestRefresh;
}
```

→ On this panel KDE picks **2560×1600 @ 240 Hz** by default (it clears the 50000 mHz =
50 Hz lower bound). It also does not pick modes flagged "Generated" (CVT-generated) by
default.

---

## 3. Desktop-independent alternatives — all of them closed

### 3.1 Straight to DRM/KMS — **impossible** `[SOURCE]`

`drivers/gpu/drm/drm_ioctl.c` (torvalds/linux master, 2026-07-31):

```c
DRM_IOCTL_DEF(DRM_IOCTL_SET_MASTER,       drm_setmaster_ioctl,  0),
DRM_IOCTL_DEF(DRM_IOCTL_DROP_MASTER,      drm_dropmaster_ioctl, 0),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_GETRESOURCES,drm_mode_getresources,0),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_GETCRTC,     drm_mode_getcrtc,     0),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_SETCRTC,     drm_mode_setcrtc,     DRM_MASTER),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_GETCONNECTOR,drm_mode_getconnector,0),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_ATOMIC,      drm_mode_atomic_ioctl,DRM_MASTER),
```

**Reading is free, writing requires `DRM_MASTER`.** `drm_auth.c`:

```c
int drm_setmaster_ioctl(struct drm_device *dev, void *data, struct drm_file *file_priv)
{
	int ret;
	guard(mutex)(&dev->master_mutex);

	ret = drm_master_check_perm(dev, file_priv);
	if (ret)
		return ret;

	if (drm_is_current_master_locked(file_priv))
		return ret;

	if (dev->master)
		return -EBUSY;            /* ← IT ENDS HERE if the compositor is master */
	...
}
```

Even `root` gets `-EBUSY`. Unless the compositor does a `DROP_MASTER` (which it only
does on a VT switch), `drmModeSetCrtc` cannot be called.

**Is there a way around it?**
- **DRM lease** (`DRM_IOCTL_MODE_CREATE_LEASE`): the compositor can lease a connector to
  a client (for VR headsets). mutter supports this with the `is-for-lease` property
  `[MEASURED: false on this monitor]` — but a leased display **leaves the compositor's
  hands entirely**, and the desktop cannot be shown on it. Meaningless for a laptop
  panel.
- **Switching VTs and setting the mode on a TTY**: not possible without leaving the
  desktop session.

### 3.2 `wlr-output-management-unstable-v1` — **neither one supports it** `[SOURCE]`

The **complete** contents of KWin's `src/wayland/protocols/` directory:
```
README.md
wlr-layer-shell-unstable-v1.xml      ← ONLY this one from wlr
xx-fractional-scale-v2.xml
xx-pip-v1.xml
```
KWin's own output protocols: `src/wayland/outputmanagement_v2.cpp`,
`outputdevice_v2.cpp`, `output_order_v1.cpp` — all KDE-specific.

In mutter's `src/wayland/` directory the only output-related file is
`meta-wayland-outputs.c` (`wl_output` + `xdg-output`, **read only**); there is no
`wlr-*` at all.

KDE's rationale (bugs.kde.org #479701): the wlr protocol does not carry half of the
features of the KDE protocol, and it cannot be adapted quickly when a new feature is
added.

### 3.3 xdg-desktop-portal — there is **no** display-configuration portal `[MEASURED]`

`/usr/share/xdg-desktop-portal/portals/gnome.portal`:
```ini
[portal]
DBusName=org.freedesktop.impl.portal.desktop.gnome
Interfaces=org.freedesktop.impl.portal.Access;org.freedesktop.impl.portal.Account;
org.freedesktop.impl.portal.AppChooser;org.freedesktop.impl.portal.Background;
org.freedesktop.impl.portal.Clipboard;org.freedesktop.impl.portal.DynamicLauncher;
org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.GlobalShortcuts;
org.freedesktop.impl.portal.InputCapture;org.freedesktop.impl.portal.Lockdown;
org.freedesktop.impl.portal.Notification;org.freedesktop.impl.portal.Print;
org.freedesktop.impl.portal.RemoteDesktop;org.freedesktop.impl.portal.ScreenCast;
org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.Settings;
org.freedesktop.impl.portal.Usb;org.freedesktop.impl.portal.Wallpaper;
UseIn=gnome
```
There is no portal interface called `DisplayConfig` / `Output` / `Monitor`, not even as
a draft.

> Side note: `org.freedesktop.impl.portal.GlobalShortcuts` **exists on both GNOME and
> KDE** — this is the real cross-desktop solution to the `gsettings
> custom-keybindings` problem of r2 §Phase 1. A separate research topic; I am only
> flagging it here.

### 3.4 Conclusion

**A desktop API is mandatory.** All three routes are closed: there is a single DRM
master, the wlr protocol is unsupported, and there is no portal. The application will
write two backends.

---

## 4. Proposed common abstraction

### 4.1 Capability differences — what the abstraction has to hide

| topic | GNOME | KDE Plasma 6 | in the abstraction |
|---|---|---|---|
| transport | session D-Bus | Wayland protocol (in practice a CLI subprocess) | a backend detail |
| mode id | string, produced by the compositor (`2560x1600@240.000`) | number, produced by the **client** (`1`, `2`, …) | **never** leaks outward; a `(w, h, hz)` triple |
| matching | **exact string**, no rounding | `qRound` (doctor) / ±0.01 Hz (kscreenctl) | triple→id conversion stays in the backend |
| VRR | embedded in the mode id (`+vrr`) | a separate `vrrPolicy` field | `set_refresh(hz, vrr: Option<bool>)` |
| HDR on a mode change | **TURNS ITSELF OFF** | preserved | the backend re-sends `color-mode` |
| temporary apply | `method=1` (does not write to disk) | **NONE**, everything is written to disk | `Persistence::{Temporary, Persistent}` — on KDE `Temporary` = "remember the old one + write it back" |
| persistent apply | `method=2` → **20 s confirmation dialog** | the normal behavior | on GNOME, `Persistent` = `method=1` + write `monitors.xml` **yourself**? **NO** — see §4.4 |
| validation (dry run) | `method=0` (verify) | none | `validate()` is real on GNOME, a mode-list check on KDE |
| error reporting | D-Bus error, descriptive | `kscreen-doctor` **exit 0** + stdout | the backend confirms by reading back |
| change signal | `MonitorsChanged` (D-Bus) | `kde_output_device_v2.done` (Wayland) / polling | `watch_changes()` — polling on KDE `[INFERENCE]` |
| reverting after outside interference | `monitors.xml` comes back on hotplug/resume | does not come back, because it is persistent | re-applying is needed on both |

### 4.2 Proposed `Display` trait (Rust)

```rust
/// The refresh rate is kept in millihertz (mHz) — KDE's native unit, and it rounds
/// GNOME's f64 losslessly. 240.00021 Hz → 240_000 mHz.
pub type MilliHz = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vrr { Off, On, Automatic }            // KDE: never/always/automatic
                                               // GNOME: only Off/On are meaningful

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode { Default, Bt2100, SdrNative }     // GNOME 0/1/2
                                                      // KDE: maps to an (hdr, wcg) pair

#[derive(Clone, Debug)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hz: MilliHz,
    pub vrr_capable: bool,      // GNOME: does a "+vrr" twin exist
    pub preferred: bool,
    pub current: bool,
}

#[derive(Clone, Debug)]
pub struct DisplayState {
    pub connector: String,          // "eDP-1"
    pub builtin: bool,
    pub current: Mode,
    pub modes: Vec<Mode>,
    pub color_mode: ColorMode,
    pub vrr: Vrr,
    pub min_hz: Option<MilliHz>,    // GNOME "min-refresh-rate"
}

#[derive(Clone, Copy, Debug)]
pub enum Persistence {
    /// For the duration of the session; the old state returns after a restart.
    /// GNOME: method=1. KDE: save the old mode + write it back on exit.
    Temporary,
    /// Persistent. KDE: native. GNOME: see §4.4 — NOT SUPPORTED.
    Persistent,
}

/// The five-state Outcome of r2 §8 applies here too.
#[derive(Debug)]
pub enum Outcome {
    Applied,
    WrittenNoEffect,           // the command was accepted, the read-back is unchanged
    WrittenEffectUnmeasurable,
    Unsupported,               // e.g. Persistence::Persistent on GNOME
    Error(String),
}

pub trait Display {
    fn status(&self) -> Result<Vec<DisplayState>, Error>;

    /// Picks the mode NEAREST to the target rate (it does not look for an exact
    /// match — mandatory because of the 59.972/59.987/60.000 trio).
    fn apply_hz(&self, connector: &str, target: MilliHz,
                vrr: Option<Vrr>, p: Persistence) -> Outcome;

    /// Tests a mode's validity without applying it. GNOME: method=0.
    /// KDE: only searches the mode list. [INFERENCE]
    fn validate(&self, connector: &str, target: MilliHz) -> bool;

    /// Reports outside changes (GNOME: MonitorsChanged; KDE: polling).
    fn watch_changes(&self, callback: Box<dyn Fn() + Send>);

    fn backend_name(&self) -> &'static str;  // "gnome-mutter" | "kde-kscreen-doctor"
}
```

Backend selection (at run time, **not** a hard-coded desktop name):

```rust
pub fn display_backend() -> Result<Box<dyn Display>, Error> {
    // 1. Is the Mutter D-Bus name on the session bus? (DO NOT TRUST XDG_CURRENT_DESKTOP)
    if dbus_name_present("org.gnome.Mutter.DisplayConfig") {
        return Ok(Box::new(MutterDisplay::new()?));
    }
    // 2. Is KWin there + is kscreen-doctor installed?
    if dbus_name_present("org.kde.KWin") {
        if let Some(path) = which("kscreenctl").or_else(|| which("kscreen-doctor")) {
            return Ok(Box::new(KScreenDisplay::new(path)?));
        }
        return Err(Error::NoTool("kscreen-doctor is not installed (package: libkscreen)"));
    }
    Err(Error::UnsupportedDesktop)
}
```

> A **D-Bus name probe** must be used instead of `XDG_CURRENT_DESKTOP`: the user can run
> a KDE application inside a GNOME session, or `XDG_CURRENT_DESKTOP` can be a compound
> like `GNOME-Classic:GNOME`. A D-Bus name does not lie.

### 4.3 Which layer it should live in — **the Rust `gu` CLI, on the session side**

Three candidates and the eliminations:

| candidate | verdict | rationale |
|---|---|---|
| **`gud` (root, system bus)** | ❌ **IMPOSSIBLE** | `gud` runs as root and **has no access to the session bus**. There is no `DBUS_SESSION_BUS_ADDRESS`; connecting to the `/run/user/1000/bus` socket as root is technically possible but **wrong**: which user's which session, multiple sessions, and `kscreen-doctor` — which needs `WAYLAND_DISPLAY`/`XDG_RUNTIME_DIR` — is undefined for root. r2 already got this right in its §"display Hz → nobody / `gu`/GUI (session)" table. |
| **Python GUI** | ❌ | If the display logic is buried in the GUI, the `gu display 60` CLI and the `systemd --user` automation would have to start the GUI. On top of that, writing the GNOME side with PyGObject and the KDE side with `subprocess` means two abstractions in two languages. |
| **`gu` (Rust CLI) + `gu-core`** | ✅ | The trait lives in `gu-core`; the `gu` binary runs both as a CLI and as a `systemd --user` service; the GUI talks to it over D-Bus/subprocess. One abstraction, one test surface. |

**Concrete layout:**

```
gu-core/src/display/mod.rs       trait Display, Mode, DisplayState, Outcome, backend selection
gu-core/src/display/mutter.rs    zbus proxy → org.gnome.Mutter.DisplayConfig
gu-core/src/display/kscreen.rs   std::process::Command → kscreen-doctor -j / output.X.mode.N
gu/src/main.rs                   `gu display 60|max|auto|status`
gu/src/automation.rs             UPower + ucsi-source-psy watcher (systemd --user)
gud/                             NEVER TOUCHES THE DISPLAY
gu-gui/ (Python)                 calls gu, or listens to gu's session D-Bus
```

The `org.gu606ax.Display / ApplyHz(u)` interface from r2 §9 is kept — but **not** under
`org.gu606ax.Gud` (system bus); under a separate **session** bus name:
`org.gu606ax.Session`, `/org/gu606ax/Session`. Two different buses, two different
processes, two different privilege levels. This distinction must be explicit in the
document.

The proposed session interface:

```
org.gu606ax.Display   (session bus, /org/gu606ax/Session)
  property  Connector        s
  property  CurrentHz        u          (mHz)
  property  ModesHz          au         (mHz list, descending)
  property  ColorMode        s          "default"|"bt2100"|"sdr-native"
  property  Vrr              s          "off"|"on"|"automatic"
  property  Backend          s          "gnome-mutter"|"kde-kscreen-doctor"
  method    ApplyHz(u target_mhz, s persistence)  → (s outcome, s detail)
  method    ValidateHz(u target_mhz)              → b
  signal    DisplayChanged(a{sv})
```

### 4.4 ⚠️ `Persistence::Persistent` must be marked **unsupported** on GNOME

There are two ways to make it persistent on GNOME, and both are unacceptable:
1. `method=2` → a 20-second modal confirmation dialog (§1.7). A disaster for a power
   profile automation.
2. Writing `~/.config/monitors.xml` by hand → mutter does not guarantee it will reload
   the file, the format is versioned (`version="2"`), and r2 already says "do not touch
   monitors.xml".

**Decision: `Persistence::Persistent` returns `Outcome::Unsupported` in the GNOME
backend.** The application already has its own persistence (its own config file +
re-apply at startup) — it does not need the desktop's persistence. This also keeps the
KDE side consistent: when `Temporary` is requested on KDE, the backend stores the old
mode in its own state and writes it back on exit / when AC returns.

### 4.5 Concrete command flow of the KDE backend `[INFERENCE — not tried]`

```bash
# 1. READ
kscreen-doctor -j
#   → {"outputs":[{"name":"eDP-1","currentModeId":"1","vrrPolicy":...,
#      "hdr":true,"wcg":true,"modes":[{"id":"1","refreshRate":240.0,
#      "size":{"width":2560,"height":1600}}, ...]}]}

# 2. Pick the id of the mode closest to the target rate (on the Python/Rust side)
#    smallest |refreshRate*1000 - target_mhz|, within the same w/h

# 3. APPLY — with the NUMERIC id, NEVER with "2560x1600@60"
kscreen-doctor output.eDP-1.mode.7
#    (if VRR changes too, in the same call:)
kscreen-doctor output.eDP-1.mode.7 output.eDP-1.vrrpolicy.automatic

# 4. CONFIRM — the exit code LIES
#    a) look for "applying config failed!" on stdout
#    b) read currentModeId back with kscreen-doctor -j
#    c) verify that the hdr/wcg fields have not changed
```

If `kscreenctl` is present (Plasma ≥ 6.8):
```bash
kscreenctl eDP-1 list-modes         # "1:2560x1600@240.00*!" format
kscreenctl eDP-1 set-mode 1         # or set-mode 2560x1600@60 (±0.01 Hz tolerance)
kscreenctl eDP-1 set-vrr-policy automatic
# → the exit code IS REAL (0 = success, 1 = failure)
```

---

## 5. Automatic Hz based on battery/AC — who does what

### 5.1 GNOME: no such feature `[MEASURED + SOURCE]`

`gsettings list-recursively org.gnome.settings-daemon.plugins.power` — the **complete
output** `[MEASURED]`:
```
ambient-enabled                  true
idle-brightness                  30
idle-dim                         true
power-button-action              'suspend'
power-saver-profile-on-low-battery true
sleep-inactive-ac-timeout        900
sleep-inactive-ac-type           'suspend'
sleep-inactive-battery-timeout   900
sleep-inactive-battery-type      'suspend'
```
There is not a single key related to refresh rate. Nor is there one in
`org.gnome.mutter` (`output-luminance @a(ssssud) []` is GNOME 50's HDR luminance key,
unrelated).

**mutter#2122** "Laptop battery saving refresh rate 40Hz/60Hz":
```
state:    opened
created:  2022-01-27
updated:  2022-04-15      ← untouched for 4 years
labels:   ['2. Needs Design', '5. Monitor configuration']
comments: 15
```

### 5.2 KDE: no such feature `[SOURCE]`

The **complete** action list of PowerDevil's `daemon/actions/bundled/` directory:
```
brightnesscontrol.cpp        screenbrightnesscontrol.cpp
keyboardbrightnesscontrol.cpp
dimdisplay.cpp
dpms.cpp
handlebuttonevents.cpp
powerprofile.cpp             (→ org.freedesktop.UPower.PowerProfiles)
runscript.cpp
suspendsession.cpp
```
There is **no** refresh-rate action.

**bugs.kde.org #514146** "Option to automatically switch to lower screen refresh
rate while on battery power":
```
status:    CONFIRMED
product:   systemsettings
component: kcm_powerdevilprofilesconfig
reported:  2026-01-04
modified:  2026-01-06
```

### 5.3 Conflict assessment

**There is no risk of conflict** — neither GNOME nor KDE changes the refresh rate based
on power state. But there is an **indirect** conflict in two places:

1. If **PowerDevil's `runscript` action** is present, the user may have hooked up their
   own script. The application should warn about this at install time.
2. **KDE's persistent writes** (§SUMMARY-3): after the application drops to 60 Hz, if
   the user opens System Settings → Displays, **it will see the 60 Hz as "the user's
   choice."** If the user sets 240 Hz there, the application's "remembered AC mode"
   races with System Settings' stored record. Solution: on AC the application always
   applies the `ac_hz` value from its own configuration, not the mode the user last
   chose by hand; in `auto` mode this rule is documented.
3. **`monitors.xml` coming back on GNOME** (§1.10): 240 Hz returns after
   suspend/resume. The application listens to `MonitorsChanged` and re-applies 60 Hz if
   on battery. **This is not a conflict, but it is a mandatory trigger.**

---

## 6. Concrete impact on strategy r2

### 6.1 The Phase 2 text — what has to change

r2 §Phase 2 currently:

> - `gu display 60|max|auto`: `org.gnome.Mutter.DisplayConfig` — serial + mode id from
>   `GetCurrentState`, `ApplyMonitorsConfig`. **Session bus, no root**
>   (`ApplyMonitorsConfigAllowed = true` [MEASURED]).
>   ⚠️ The `+vrr` variant is **preserved**; the **temporary** (non-persistent) method is
>   chosen so that `monitors.xml` and HDR `colormode: bt2100` are not disturbed.

What it should be:

> - `gu display 60|max|auto`: through the `gu-core::display::Display` trait, with two
>   backends (`mutter` D-Bus / `kscreen-doctor` subprocess). The backend is chosen by a
>   **D-Bus name probe**, not by `XDG_CURRENT_DESKTOP`.
> - **GNOME:** `GetCurrentState` → serial + mode id + `color-mode` + `rgb-range`;
>   `ApplyMonitorsConfig(serial, method=1, …, {"color-mode": <u>, "rgb-range": <u>})`.
>   ⚠️ If `color-mode` **is not re-sent on every call, HDR TURNS OFF** [MEASURED].
>   `method=2` is not used (it opens a 20 s confirmation dialog).
>   ⚠️ `MonitorsChanged` is listened to; because the 240 Hz in `monitors.xml` comes back
>   after suspend/resume, a re-apply is needed.
> - **KDE:** read with `kscreen-doctor -j` → pick the **numeric id** of the mode closest
>   to the target → `kscreen-doctor output.eDP-1.mode.<id>`. The mode name (`WxH@Hz`) is
>   **not used** (on this panel three 60 Hz modes round to the same name). The exit code
>   **lies**; look for `applying config failed!` on stdout and read back with `-j`.
>   HDR/VRR are **unaffected** by a mode change (delta protocol) — but every apply is
>   **written** to `kwinoutputconfig.json`; reverting is the application's
>   responsibility.
> - Rules: BATTERY → 60 Hz + remembered (default quiet); AC_WEAK → 60/120 Hz +
>   balanced (**never performance**); AC_STRONG → 240 Hz + remembered.

### 6.2 Phase 2 exit criteria — what has to be added

In addition to the existing criteria:

- [ ] on GNOME, `color-mode == 1` in `GetCurrentState` after 240→60→240
      (10/10) — **new, the most critical regression test**
- [ ] on GNOME, `~/.config/monitors.xml` **unchanged byte for byte** (verification of
      `method=1`) — measured today, should become an automated test
- [ ] still 60 Hz on battery after suspend/resume (i.e. the `MonitorsChanged` re-apply
      works) — **new**
- [ ] `gu display status` prints which backend it is using
- [ ] in the KDE backend's unit test, the `kscreen-doctor -j` output is fed from
      **fixed data** (a fixture) and the mode selection correctly separates the
      59.972/59.987/60.000 trio — **this is the only thing testable without KDE
      installed**

### 6.3 The §9 D-Bus interface — correction

In r2 §9 the line `org.gu606ax.Display method ApplyHz(u) (on the session side)` sits
inside the `org.gu606ax.Gud` (system bus) block. **They must be separated:**
`org.gu606ax.Gud` on the system bus, `org.gu606ax.Display` on the **session** bus and
under the name `org.gu606ax.Session`. The two are different processes.

Also, the `ApplyHz(u)` signature should be
`(u target_mhz, s persistence) → (s outcome, s detail)` — in order to follow r2 §9's
rule that "everything requiring privilege becomes a method and returns
`(s outcome, s detail)`" (and `kscreen-doctor`'s lying exit code is exactly the reason
`WrittenEffectUnmeasurable` exists).

### 6.4 To be added to the §6.1 "Definitely will not work" list

- **Setting the mode directly through DRM/KMS** — `DRM_MASTER` belongs to the
  compositor, `-EBUSY`.
- **`wlr-output-management`** — supported by neither mutter nor KWin, and not planned.
- **A single cross-desktop display API** — there is no portal, and none is planned.
- **Silent persistent display configuration on GNOME** — `method=2` always opens a
  modal dialog.

---

## 7. Raw data appendices

### 7.1 GNOME test script (run on this machine) `[MEASURED]`

`/tmp/…/scratchpad/hz_test.py` — switches to 60 Hz, reverts, and reports `color-mode`.
Three scenarios were run:

```
$ python3 hz_test.py 2560x1600@60.000
COLORMODE: 1 -> 1  KORUNDU

$ python3 hz_test.py 2560x1600@60.000 nocolor
COLORMODE: 1 -> 0  *** BOZULDU ***

$ python3 hz_test.py 2560x1600@60.000+vrr
MOD: 2560x1600@240.000 -> 2560x1600@60.000+vrr
COLORMODE: 1 -> 1  KORUNDU
```

In all three, `diff ~/.config/monitors.xml <backup>` was empty → `method=1` does not
write to disk.

### 7.2 Error-behavior tests `[MEASURED]`

```
[1] method=0 VERIFY, 60 Hz
    sonra current = 2560x1600@240.000 (degismedi ✔)

[2] bayat serial (serial-1) ile method=1
    HATA: GDBus.Error:org.freedesktop.DBus.Error.AccessDenied:
          The requested configuration is based on stale information

[3] gecersiz mod kimligi '2560x1600@60'
    HATA: GDBus.Error:org.freedesktop.DBus.Error.InvalidArgs:
          Invalid mode '2560x1600@60' specified

[4] 240 -> 60 gecis suresi (method=1)
    D-Bus cagrisi dondu: 12.8 ms
    GetCurrentState yeni modu gosterdi: 28.4 ms
```

### 7.3 How KWin computes a mode's refresh rate `[SOURCE]`

`src/core/output.cpp`:
```cpp
uint32_t CvtModeline::refreshRate() const
{
    uint64_t refreshRate = (clock * 1000000LL / htotal + vtotal / 2) / vtotal;

    if (flags & DRM_MODE_FLAG_INTERLACE) refreshRate *= 2;
    if (flags & DRM_MODE_FLAG_DBLSCAN)   refreshRate /= 2;
    if (vscan > 1)                       refreshRate /= vscan;
    ...
}
```
Integer mHz. mutter presents the same mode as a `double` (240.00021…), KWin as `240000`
mHz. **The same hardware, two different numbers** — this is why the abstraction uses
mHz plus a tolerance.

### 7.4 Propagation of the Wayland environment variables into `systemd --user` `[SOURCE + MEASURED]`

On GNOME, on this machine `[MEASURED]`:
```
$ systemctl --user show-environment | grep -E "WAYLAND|XDG_RUNTIME|DBUS"
DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
WAYLAND_DISPLAY=wayland-0
```

On the Plasma side, `startkde/startplasma.cpp` treats the same variables as "session
variables" and exports them `[SOURCE]`:
```cpp
inline bool isSessionVariable(QStringView name)
{
    // Check is variable is specific to session.
    return name == "DISPLAY"_L1 || name == "XAUTHORITY"_L1 || //
        name == "WAYLAND_DISPLAY"_L1 || name == "WAYLAND_SOCKET"_L1 || //
        name.startsWith("XDG_"_L1);
}
```

→ `gu`, running as a `systemd --user` service, finds the environment it needs for
`kscreen-doctor`/D-Bus on both desktops. **`gud` (system, root) does not** — this is the
rationale of §4.3.

---

## 8. Sources

**mutter / GNOME (all fetched on 2026-07-31)**
- https://gitlab.gnome.org/GNOME/mutter/-/raw/main/data/dbus-interfaces/org.gnome.Mutter.DisplayConfig.xml
- https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/backends/meta-monitor-manager.c
- https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/backends/meta-monitor-config-store.c
- https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/backends/meta-output.h
- https://gitlab.gnome.org/GNOME/mutter/-/issues/2122 — "Laptop battery saving refresh rate 40Hz/60Hz", **opened**, 2022-01-27 / 2022-04-15, `2. Needs Design`
- https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/windowManager.js — `DisplayChangeDialog`

**libkscreen / kscreen-doctor / kscreenctl (KDE)**
- https://invent.kde.org/plasma/libkscreen/-/raw/master/src/doctor/doctor.cpp
- https://invent.kde.org/plasma/libkscreen/-/raw/master/src/doctor/main.cpp
- https://invent.kde.org/plasma/libkscreen/-/raw/master/src/configserializer.cpp
- https://invent.kde.org/plasma/libkscreen/-/raw/master/backends/kwayland/waylandoutputdevice.cpp
- https://invent.kde.org/plasma/libkscreen/-/raw/master/backends/kwayland/waylandoutputdevicemode.cpp
- https://invent.kde.org/plasma/libkscreen/-/raw/master/backends/kwayland/waylandoutputmanagement.cpp
- https://invent.kde.org/plasma/kscreen/-/raw/master/kscreenctl/main.cpp
- https://invent.kde.org/plasma/kscreen/-/raw/master/kscreenctl/util.cpp
- https://invent.kde.org/plasma/kscreen/-/raw/master/kscreenctl/command/output/set-mode.cpp
- https://invent.kde.org/plasma/kscreen/-/raw/master/kscreenctl/command/output/list-modes.cpp
- First commit: `kscreenctl: New utility`, **2026-07-24** (last tag v6.7.3, 2026-07-14 → **not in 6.7.3**)

**KWin (Plasma 6)**
- https://invent.kde.org/plasma/kwin/-/raw/master/src/outputconfigurationstore.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/wayland/outputmanagement_v2.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/outputconfiguration.h
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/backendoutput.h
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/output.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/workspace.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/kscreenintegration.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/dbusinterface.h
- `src/wayland/protocols/` directory listing (only `wlr-layer-shell-unstable-v1.xml`,
  `xx-fractional-scale-v2.xml`, `xx-pip-v1.xml`)

**Plasma Wayland protocols**
- https://invent.kde.org/libraries/plasma-wayland-protocols/-/raw/master/src/protocols/kde-output-management-v2.xml (v22)
- https://invent.kde.org/libraries/plasma-wayland-protocols/-/raw/master/src/protocols/kde-output-device-v2.xml
- https://wayland.app/protocols/kde-output-management-v2

**PowerDevil / plasma-workspace**
- https://invent.kde.org/plasma/powerdevil/-/tree/master/daemon/actions/bundled (complete action list)
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/startkde/startplasma.cpp

**Bug reports**
- https://bugs.kde.org/show_bug.cgi?id=514146 — "Option to automatically switch to lower screen refresh rate while on battery power", **CONFIRMED**, 2026-01-04
- https://bugs.kde.org/show_bug.cgi?id=494157 — "Switching to HDR with kscreen-doctor does not work", **RESOLVED NOT A BUG** (`wcg.enable` is needed as well)
- https://bugs.kde.org/show_bug.cgi?id=479701 — "Please implement wlr-gamma-control and wlr-output-* protocols"

**Kernel**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/drm_ioctl.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/drm_auth.c

**Previous research**
- `/home/boogie/Projeler/gu606ax/research/07-gu606ax-panther-lake.md` §4 (display, HDR, backlight)
- `/home/boogie/Projeler/gu606ax/00-STRATEGY.md` (r2) §Phase 2, §9
