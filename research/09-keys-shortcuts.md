# Appendix 2 — Hardware keys and the Wayland shortcut path

**GU606AX / CachyOS / GNOME 50.3 Wayland — the full chain from a physical key to a `gud` action**

Measurement date: **2026-07-31, 21:30–21:55.** Source-code readings come from mainline `torvalds/linux` `master` and
GNOME `main` branches, from raw files downloaded at that moment.
This document is an **archive** — tables, keymaps, D-Bus XML and code fragments are included raw.

---

## 0. Thirty-second summary

| Question | Answer | Evidence |
|---|---|---|
| How does the ROG key reach `gud`? | **XDG GlobalShortcuts portal** (GUI client) → mutter accelerator grab. Trigger string `XF86Launch1` (KEY_PROG1) or `XF86Launch3` (KEY_PROG3). | §C.3, §E |
| Does the portal actually exist on this machine? | **Yes, measured.** `org.freedesktop.portal.GlobalShortcuts` version **1**, `impl.portal.desktop.gnome` version 1, `org.gnome.Settings.GlobalShortcutsProvider` live. | §C.1 |
| What does Fn+F5 do today? | **NO event reaches evdev at all.** It goes to `platform_profile_cycle()` inside the kernel. Since both providers are `performance` today, it does **not** return `-EINVAL`; it cycles between `performance ↔ balanced` and never visits `quiet`. | §B.3, §E.2 |
| What about the `03-kernel-drivers.md` §15 claim that "it never works because the profile is custom"? | **FALSE as of today.** `platform_profile = performance` was measured, not `custom`. The condition is correct, but its precondition is not always met. | §E.2 |
| Does `gud` reading evdev as root break the compositor? | **No** — multiple readers are normal as long as `EVIOCGRAB` is not used. But the hardening rules in `asusd.service` **block** `/dev/input` access, so a unit change is mandatory. | §C.5, §E |
| How do we give visual feedback (toast/OSD) for a key? | **`org.gnome.Shell.ShowOSD` is CLOSED to you** (a three-name allow-list). The only path is `org.freedesktop.Notifications`. There is no layer-shell either. | §E.4 |
| Does `asusd` read the keys? | **No.** The binary contains **zero** occurrences of the strings `/dev/input`, `evdev`, `libinput`, `GlobalShortcuts`, `uinput`. Confirmed from source as well. Only the **GUI** (`rog-control-center`) uses the portal. | §D.1 |

**Recommendation (§E.5):** In phase 1 use a **GNOME custom keybinding + the `gu` CLI** (zero code, works immediately),
in phase 3 a **portal client inside the GUI** (asusctl's `shortcuts.rs` is a one-to-one reference),
and an evdev reader **only if an out-of-session requirement appears** (the three concrete scenarios in §E.5).

---

## A. Key inventory of this machine (unprivileged measurement)

### A.1 `/proc/bus/input/devices` — key-related devices (raw)

The full dump has 24 devices; the ones that can produce keys:

```
I: Bus=0011 Vendor=0001 Product=0002 Version=ab41
N: Name="AT Raw Set 2 keyboard"
P: Phys=isa0060/serio0/input0
S: Sysfs=/devices/platform/i8042/serio0/input/input3
H: Handlers=sysrq kbd leds event3
B: EV=120013
B: KEY=402000007 ff803078f800d001 feffffdfffcfffff fffffffffffffffe
B: MSC=10
B: LED=7

I: Bus=0003 Vendor=0b05 Product=19b6 Version=0110
N: Name="ITE Tech. Inc. ITE Device(8910)"
P: Phys=usb-0000:00:14.0-4/input0
S: Sysfs=/devices/pci0000:00/0000:00:14.0/usb3/3-4/3-4:1.0/0003:0B05:19B6.0001/input/input13
H: Handlers=sysrq kbd leds event4 rfkill mouse0
B: EV=12001f
B: KEY=733eff 0 20000 483ffff17aff32d bfd4444600000000 1f0001 1b30c730b17cc07 ffbe7bfad9715fff febeffdfffefffff fffffffffffffffe
B: REL=1943
B: ABS=10100000000
B: MSC=10
B: LED=1f

I: Bus=0019 Vendor=0000 Product=0000 Version=0000
N: Name="Asus WMI hotkeys"
P: Phys=asus-nb-wmi/input0
S: Sysfs=/devices/platform/asus-nb-wmi/input/input29
H: Handlers=kbd event11 rfkill
B: EV=100013
B: KEY=400000000000000 10000000c0000 400400000 800000000000 0 0 181606f00900c00 380027801701000 e000000000000 0
B: MSC=10

I: Bus=0019 Vendor=0000 Product=0000 Version=0000
N: Name="Intel HID events"
S: Sysfs=/devices/platform/INTC10CC:00/input/input22
H: Handlers=kbd event8 rfkill
B: EV=13
B: KEY=81000300000000 5000004000 1e294000000020 0
B: MSC=10

I: Bus=0019 Vendor=0000 Product=0000 Version=0000
N: Name="Intel HID 5 button array"
S: Sysfs=/devices/platform/INTC10CC:00/input/input23
H: Handlers=kbd event9
B: EV=13
B: KEY=2000000000000 0 0 0 0 1000000000000 0 201c000000000000 0
B: MSC=10
```

> **Both have `B: MSC=10`.** `MSC=0x10` = bit 4 = **`MSC_SCAN` is supported.**
> This is critical: the `MSC_SCAN` value **is the Windows WMI event code itself** and stays
> constant across models and kernel versions (§D.2). `gud` should recognise a key by `MSC_SCAN`, not by `KEY_*`.

### A.2 `Asus WMI hotkeys` — all 38 advertised KEY_* codes (decoded from the bitmap)

```
113 (0x71)  = KEY_MUTE                 183 (0xb7)  = KEY_F13
114 (0x72)  = KEY_VOLUMEDOWN           184 (0xb8)  = KEY_F14
115 (0x73)  = KEY_VOLUMEUP             185 (0xb9)  = KEY_F15
140 (0x8c)  = KEY_CALC                 202 (0xca)  = KEY_PROG3     <-- ROG/Armoury (WMI path)
148 (0x94)  = KEY_PROG1                203 (0xcb)  = KEY_PROG4     <-- AURA (WMI path)
149 (0x95)  = KEY_PROG2                212 (0xd4)  = KEY_CAMERA
150 (0x96)  = KEY_WWW                  215 (0xd7)  = KEY_EMAIL
152 (0x98)  = KEY_COFFEE(=SCREENLOCK)  224 (0xe0)  = KEY_BRIGHTNESSDOWN
163 (0xa3)  = KEY_NEXTSONG             225 (0xe1)  = KEY_BRIGHTNESSUP
164 (0xa4)  = KEY_PLAYPAUSE            226 (0xe2)  = KEY_MEDIA
165 (0xa5)  = KEY_PREVIOUSSONG         227 (0xe3)  = KEY_SWITCHVIDEOMODE
166 (0xa6)  = KEY_STOPCD               229 (0xe5)  = KEY_KBDILLUMDOWN
169 (0xa9)  = KEY_PHONE                230 (0xe6)  = KEY_KBDILLUMUP
237 (0xed)  = KEY_BLUETOOTH            431 (0x1af) = KEY_DISPLAYTOGGLE
238 (0xee)  = KEY_WLAN                 470 (0x1d6) = KEY_FN_F5
240 (0xf0)  = KEY_UNKNOWN              482 (0x1e2) = KEY_FN_F
247 (0xf7)  = KEY_RFKILL               530 (0x212) = KEY_TOUCHPAD_TOGGLE
248 (0xf8)  = KEY_MICMUTE              531 (0x213) = KEY_TOUCHPAD_ON
                                       560 (0x230) = KEY_ALS_TOGGLE
                                       634 (0x27a) = KEY_SELECTIVE_SCREENSHOT
```

> These 38 codes are **exactly the distinct KEY_ set of mainline `asus_nb_wmi_keymap[]`**
> (plus `KEY_UNKNOWN`). In other words, **no DMI quirk keymap is active on this machine** —
> confirmed below (§A.5).

### A.3 `ITE Tech. Inc. ITE Device(8910)` — the "special" codes coming from the ASUS vendor page

All 279 codes would be far too long; among those ≥128, the **ASUS-specific** ones (all of them match
`hid-asus`'s `asus_input_mapping()` table, §B.4):

```
140 KEY_CALC        148 KEY_PROG1   <-- ROG key (HID path, usage 0x38)
142 KEY_SLEEP       149 KEY_PROG2   <-- Fn+C Splendid / Fn+Left prev-aura (0xba/0xb2)
183 KEY_F13         202 KEY_PROG3   <-- Fn+Space Power4Gear / Fn+Right next-aura (0x5c/0xb3)
184 KEY_F14         203 KEY_PROG4   <-- Fn+F5 "fan" (0x99/0xae)  [BLOCKED AT RUNTIME]
185–194 KEY_F15..F24 (F21 = touchpad toggle, usage 0x6b)
212 KEY_CAMERA      228 KEY_KBDILLUMTOGGLE   229 KEY_KBDILLUMDOWN   230 KEY_KBDILLUMUP
245 KEY_DISPLAY_OFF 247 KEY_RFKILL           248 KEY_MICMUTE
465 KEY_FN_ESC   <-- Fn+Esc FnLock (usage 0x4e)
585 KEY_EMOJI_PICKER  <-- usage 0x7e
```

### A.4 `udevadm info` — stable path and attributes (raw)

```
### Asus WMI hotkeys
P: /devices/platform/asus-nb-wmi/input/input29/event11
N: input/event11
S: input/by-path/platform-asus-nb-wmi-event
E: ID_INPUT=1
E: ID_INPUT_KEY=1
E: ID_BUS=platform
E: ID_PATH=platform-asus-nb-wmi
E: ID_INTEGRATION=internal
E: LIBINPUT_DEVICE_GROUP=19/0/0:asus-nb-wmi
E: DMI_VENDOR=ASUS
E: DMI_FAMILY=ROG Zephyrus G16
E: TAGS=:power-switch:            <-- no "uaccess"
  ATTRS{name}=="Asus WMI hotkeys"
  ATTRS{phys}=="asus-nb-wmi/input0"
  parent: DRIVERS=="asus-nb-wmi"

### ITE Tech. Inc. ITE Device(8910)
P: /devices/pci0000:00/0000:00:14.0/usb3/3-4/3-4:1.0/0003:0B05:19B6.0001/input/input13/event4
N: input/event4
S: input/by-path/pci-0000:00:14.0-usb-0:4:1.0-event-mouse     <-- NOTE: "-event-mouse"
S: input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-event-mouse
E: ID_INPUT_MOUSE=1
E: ID_INPUT_KEYBOARD=1
E: ID_VENDOR_ID=0b05
E: ID_MODEL_ID=19b6
E: TAGS=:power-switch:            <-- no "uaccess"
  ATTRS{name}=="ITE Tech. Inc. ITE Device(8910)"
  parent 0003:0B05:19B6.0001: SUBSYSTEMS=="hid"  DRIVERS=="asus"   <-- hid-asus BOUND
  parent 3-4: idVendor=0b05 idProduct=19b6 manufacturer="ITE Tech. Inc."
```

> **Pitfall:** the by-id/by-path link of the ITE keyboard is **not** `-event-kbd` but `-event-mouse`.
> The reason is `ID_INPUT_MOUSE=1` (the device also advertises pointer axes with `REL=1943`).
> Discovery code that looks for `-event-kbd` will **not find** this keyboard.
> The hidraw of the same physical device: `/dev/input/by-path/pci-0000:00:14.0-usb-0:4:1.0-hidraw -> hidraw3`
> (i.e. Aura's hidraw3 and the keyboard's event4 are the same USB interface).

**Permissions [MEASURED]:**
```
crw-rw---- 1 root input 13, 68 /dev/input/event4     (ITE keyboard)
crw-rw---- 1 root input 13, 75 /dev/input/event11    (Asus WMI hotkeys)
getfacl: no extra ACL  (user::rw-  group::rw-  other::---)
id: uid=1000(boogie) ... 983(video),995(audio),998(wheel)   <-- NOT in the "input" group
```
`TAGS` contains no `uaccess` → logind does **not** apply a session ACL. At the user level the
GUI **cannot read** `/dev/input/event*`. `gud`, running as root, can (but see the unit block in §C.5).

### A.5 `journalctl -k` — every key-related line (raw)

```
Tem 31 16:59:33 kernel: asus 0003:0B05:19B6.0001: input,hiddev97,hidraw3: USB HID v1.10 Keyboard
                        [ITE Tech. Inc. ITE Device(8910)] on usb-0000:00:14.0-4/input0
Tem 31 16:59:36 kernel: asus_wmi: Initialization: 0x1
Tem 31 16:59:36 kernel: asus_wmi: SFUN value: 0x21
Tem 31 16:59:36 kernel: asus-nb-wmi asus-nb-wmi: Detected ATK, not ASUSWMI, use DSTS
Tem 31 16:59:36 kernel: asus-nb-wmi asus-nb-wmi: Using throttle_thermal_policy for platform_profile support
Tem 31 16:59:36 kernel: input: Asus WMI hotkeys as /devices/platform/asus-nb-wmi/input/input29
Tem 31 19:42:55 kernel: asus_wmi: Unknown key code 0xb0
Tem 31 19:42:56 kernel: asus_wmi: Unknown key code 0xb0
```

**There is NO "Identified laptop model" line** → there is no GU606AX entry in the `asus_quirks[]` DMI table
→ `quirks = &quirk_asus_unknown`, `key_wlan_event = 0` → WMI codes reach the keymap unmodified.

Module parameters [MEASURED]:
```
/sys/module/asus_wmi/parameters/fnlock_default = Y
/sys/module/asus_nb_wmi/parameters/wapf        = 0
/sys/module/asus_nb_wmi/parameters/tablet_mode_sw = 4294967295 (-1, disabled)
```

#### `0xb0` — the only measured "unmapped code" on this machine

`0xB0` does **not** exist in mainline `asus_nb_wmi_keymap[]` (it never appears in the file, §B.1),
and it does not fall into any special branch of `asus_wmi_handle_event_code()` either → `sparse_keymap_report_event()`
fails → `pr_info("Unknown key code 0x%x")`.

**Timing matters.** In the journal of the same boot, immediately before 0xb0:

```
19:42:48 kernel: Freezing user space processes
19:42:48 kernel: printk: Suspending console(s)
19:42:51 kernel: PM: suspend exit
19:42:51 systemd-sleep: System returned from sleep operation 'suspend'.
19:42:51 asusd: [DEBUG asusd] Doing on_prepare_for_sleep(false)
19:42:55 kernel: asus_wmi: Unknown key code 0xb0     <-- 4 s after wake
19:42:56 kernel: asus_wmi: Unknown key code 0xb0     <-- again 1 s later
```

**Whether this is a key press or a post-wake firmware notification is UNKNOWN.**
Two hypotheses:
- **(a) INFERENCE:** on 2026 models a new physical key (Copilot key candidate) sends 0xB0
  and the user pressed it to wake the machine. Mainline has **no** asus-nb-wmi entry for a
  Copilot key at all ("Copilot" does not appear in the file) — consistent with this hypothesis.
- **(b) INFERENCE:** 0xB0 is a post-wake EC status notification (charger/panel/EC-ready). The two events
  arriving 1 s apart and landing right next to the resume support this.
  For comparison: `0xC0` (external display connect/disconnect) and `0x79`/`0x7B` (charger) are `KE_IGNORE` in mainline.

**The discriminating test is in §F.3.** This document does **not** count 0xB0 as the ROG key — the ROG key's code is 0x38
(§B.1, §B.4) and it is already mapped.

### A.6 `hwdb` — all ASUS sections in the system (raw)

`/usr/lib/udev/hwdb.d/60-keyboard.hwdb`, lines 289–306, **verbatim**:

```
###########################################################
# Asus
###########################################################

evdev:atkbd:dmi:bvn*:bvr*:bd*:svnASUS:pn*:*
 KEYBOARD_KEY_ed=volumeup
 KEYBOARD_KEY_ee=volumedown
 KEYBOARD_KEY_ef=mute

evdev:name:Asus WMI hotkeys:dmi:bvn*:bvr*:bd*:svnASUS*:pn*M1607KA*:*
 KEYBOARD_KEY_7e=prog2                                  # Fn+F8, launch emoji keyboard

# Asus TF103C misses the home button in its PNP0C40 GPIO resources
# causing the volume-button mappings to be off by one, correct this
evdev:name:gpio-keys:phys:gpio-keys/input0:ev:3:dmi:*:svnASUSTeKCOMPUTERINC.:pnTF103C*:*
 KEYBOARD_KEY_1=volumeup

evdev:name:gpio-keys:phys:gpio-keys/input0:ev:100003:dmi:*:svnASUSTeKCOMPUTERINC.:pnTF103C*:*
 KEYBOARD_KEY_0=volumedown
```

**There is no hwdb entry at all for GU606AX.** `/etc/udev/hwdb.d/` is empty, `/etc/udev/hwdb.bin` does not exist.
`systemd 261 (261.2-1-arch)`, `/usr/lib/udev/hwdb.bin` 14.3 MB.

> The `evdev:name:Asus WMI hotkeys:...M1607KA...` line is **proof that the ASUS WMI hotkeys node
> can be remapped through hwdb** — the same pattern can be written for GU606AX (§B.5).

### A.7 GNOME / portal inventory [MEASURED]

```
GNOME Shell 50.3          mutter 50.3-1.2          gnome-settings-daemon 50.1-1.3
xdg-desktop-portal 1.22.1-2.1
xdg-desktop-portal-gnome 50.0-1.1
xdg-desktop-portal-gtk 1.15.3-1.1
libinput 1.31.3-1.1       systemd 261.2-1
XDG_SESSION_TYPE=wayland  XDG_CURRENT_DESKTOP=GNOME  WAYLAND_DISPLAY=wayland-0
```

`/usr/share/xdg-desktop-portal/portals/gnome.portal` — **verbatim**:

```ini
[portal]
DBusName=org.freedesktop.impl.portal.desktop.gnome
Interfaces=org.freedesktop.impl.portal.Access;org.freedesktop.impl.portal.Account;org.freedesktop.impl.portal.AppChooser;org.freedesktop.impl.portal.Background;org.freedesktop.impl.portal.Clipboard;org.freedesktop.impl.portal.DynamicLauncher;org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.GlobalShortcuts;org.freedesktop.impl.portal.InputCapture;org.freedesktop.impl.portal.Lockdown;org.freedesktop.impl.portal.Notification;org.freedesktop.impl.portal.Print;org.freedesktop.impl.portal.RemoteDesktop;org.freedesktop.impl.portal.ScreenCast;org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.Usb;org.freedesktop.impl.portal.Wallpaper;
UseIn=gnome
```

`/usr/share/xdg-desktop-portal/portals/gtk.portal` — **no** `GlobalShortcuts`
(`FileChooser;AppChooser;Print;Notification;Inhibit;Access;Account;Email;DynamicLauncher;Lockdown;Settings`).
`/usr/share/xdg-desktop-portal/portals/gnome-keyring.portal` — only `Secret`.

`gnome-portals.conf`: `default=gnome;gtk;` → GlobalShortcuts goes to the **gnome backend**.

### A.8 GNOME shortcut settings [MEASURED]

```
org.gnome.settings-daemon.plugins.media-keys custom-keybindings = @as []      <-- EMPTY
org.gnome.settings-daemon.global-shortcuts   applications       = @as []      <-- EMPTY
org.gnome.desktop.input-sources sources = [('xkb', 'tr')]   xkb-options = @as []
```

So **no user shortcut is defined and no application is registered through the portal.**
The field is completely clear — zero risk of collision.

The `*-static` bindings inside `org.gnome.settings-daemon.plugins.media-keys` that intersect with the ASUS keys:

```
keyboard-brightness-down-static  = ['XF86KbdBrightnessDown']
keyboard-brightness-up-static    = ['XF86KbdBrightnessUp']
keyboard-brightness-toggle-static= ['XF86KbdLightOnOff']
touchpad-toggle-static           = ['XF86TouchpadToggle', '<Ctrl><Super>XF86TouchpadToggle']
rfkill-static                    = ['XF86WLAN', 'XF86UWB', 'XF86RFKill']
mic-mute-static                  = ['XF86AudioMicMute']
control-center-static            = ['XF86Tools']
calculator-static                = ['XF86Calculator']
screensaver-static               = ['XF86ScreenSaver']
hibernate-static                 = ['XF86Suspend', 'XF86Hibernate']
```

`org.gnome.shell.keybindings`: `screen-brightness-up/down = ['XF86MonBrightnessUp/Down']`.
`org.gnome.mutter.keybindings`: `switch-monitor = ['<Super>p', 'XF86Display']`.

> **`XF86Launch1` / `XF86Launch3` / `XF86Launch4` are not used anywhere** → they are free for the ROG key
> and the Aura key.

A live error measured in the session journal (this clue is resolved in §C.4):
```
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:hibernate
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:playback-repeat
```

### A.9 **MAIN TABLE** — physical key → action chain

Columns: **physical key → which evdev device → scancode (`MSC_SCAN`) → `KEY_*` → mapped in the kernel? → does it reach the compositor? → who consumes it today**

Source: `asus_nb_wmi_keymap[]` (§B.1) + `asus_input_mapping()` (§B.4) + `asus_wmi_handle_event_code()` (§B.2)
+ `asus_raw_event()` (§B.3) + the capability bits from A.2/A.3.
🔴 = not verified by physically pressing the key (§F.3).

| # | Physical key | evdev device | scancode | `KEY_*` | Mapped in kernel? | To the compositor? | Consumer |
|---|---|---|---|---|---|---|---|
| 1 | **ROG / Armoury** | ITE `event4` (HID) | `0x38` | `KEY_PROG1` (148) | ✅ `asus_input_mapping` | ✅ **yes** → `XF86Launch1` | **nobody** (free) 🔴 |
| 1b | " (if the WMI path exists) | WMI `event11` | `0x38` | `KEY_PROG3` (202) | ✅ keymap | ✅ **yes** → `XF86Launch3` | **nobody** 🔴 |
| 2 | **Fn+F5 (fan/profile)** | — | `0xAE` | *(never produced)* | ⛔ **intercepted** | ❌ **NO** | `hid-asus` → `asus-wmi` → `platform_profile_cycle()` |
| 2b | " (older firmware) | — | `0x99` | *(never produced)* | ⛔ intercepted | ❌ no | same |
| 3 | **Fn+F4 (Aura)** | WMI `event11` | `0xB3` | `KEY_PROG4` (203) | ✅ keymap | ✅ yes → `XF86Launch4` | nobody 🔴 |
| 3b | **Fn+→ (next aura)** | ITE `event4` | `0xB3` | `KEY_PROG3` (202) | ✅ `asus_input_mapping` | ✅ yes → `XF86Launch3` | nobody 🔴 |
| 3c | **Fn+← (prev aura)** | ITE `event4` | `0xB2` | `KEY_PROG2` (149) | ✅ | ✅ → `XF86Launch2` | nobody 🔴 |
| 4 | **Fn+F3 (kbd light +)** | — | `0xC4` | *(not produced)* | ⛔ intercepted | ❌ **NO** | `asus-wmi` `NOTIFY_KBD_BRTUP` → `asus::kbd_backlight` |
| 4b | " (HID path) | ITE `event4` | usage `0xC4` | `KEY_KBDILLUMUP` | ✅ mapped **but** | ❌ **NO** | `asus_event()` `return 1` (LED registered) |
| 5 | **Fn+F2 (kbd light −)** | — | `0xC5` | *(not produced)* | ⛔ intercepted | ❌ no | `NOTIFY_KBD_BRTDWN` |
| 6 | **Fn+F7/F8 (screen −/+)** | WMI `event11` | `0x2E`/`0x2F` | `KEY_BRIGHTNESSDOWN/UP` | ✅ | ✅ yes | `gnome-shell` (`XF86MonBrightnessDown/Up`) |
| 7 | **Fn+F10 (touchpad)** | WMI `event11` | `0x6B` | `KEY_TOUCHPAD_TOGGLE` (530) | ✅ | ✅ yes | `gsd-media-keys` (`XF86TouchpadToggle`) |
| 7b | " (HID path) | ITE `event4` | usage `0x6B` | `KEY_F21` (191) | ✅ | ✅ yes | nobody |
| 8 | **Fn+F11 (sleep)** | ITE `event4` | usage `0x6C` | `KEY_SLEEP` (142) | ✅ | ✅ yes | `gsd-media-keys` (`XF86Sleep` → suspend) |
| 9 | **Fn+F12 (airplane)** | WMI `event11` | `0x88` | `KEY_RFKILL` (247) | ✅ | ✅ yes | `gsd-media-keys` (`XF86RFKill`) |
| 10 | **Mic mute (M3)** | WMI `event11` | `0x7C` | `KEY_MICMUTE` (248) | ✅ | ✅ yes | `gsd-media-keys` (`XF86AudioMicMute`) |
| 11 | **Volume −/+ (M1/M2)** | WMI `event11` | `0x31`/`0x30` | `KEY_VOLUMEDOWN/UP` | ✅ | ✅ yes | `gsd-media-keys` |
| 12 | **Fn+Esc (FnLock)** | ITE `event4` | usage `0x4E` | `KEY_FN_ESC` (465) | ✅ | ✅ yes → `XF86Fn_Esc` | `hid-asus` handles it **too** (`QUIRK_HID_FN_LOCK`, driver-internal state) |
| 12b | " (WMI path) | — | `0x4E` | *(not produced)* | ⛔ intercepted | ❌ no | `NOTIFY_FNLOCK_TOGGLE` |
| 13 | **PrtSc / CapsLock** | AT `event3` + WMI | `0x2B`/`0x2C` | — (`KE_IGNORE`) | ✅ ignored | ✅ from the AT keyboard | `gnome-shell` |
| 14 | **Camera shutter** | WMI `event11` | `0x82`/`0x85` | `KEY_CAMERA` (212) | ✅ | ✅ yes | nobody 🔴 |
| 15 | **Screen snip (Fn+Right?)** | WMI `event11` | `0x2A` | `KEY_SELECTIVE_SCREENSHOT` (634) | ✅ | ✅ but **cannot be bound** | nobody (§C.4 GDK limit) |
| 16 | **`0xB0`** ❓ | **none** | `0xB0` | — | ❌ **NOT MAPPED** | ❌ no | nobody; a `pr_info` log line 🔴 |
| 17 | Power button | `event2` (PNP0C0C) | — | `KEY_POWER` | ✅ | ✅ | `systemd-logind` |
| 18 | Lid | `event1` (PNP0C0D) | — | `SW_LID` | ✅ | ✅ | `systemd-logind` |

**Three actionable facts that fall out of the table:**
1. **The ROG key, the Fn+F4 Aura key and Fn+←/→ do nothing** — this is exactly where `gud` belongs.
2. **Fn+F5 and Fn+F2/F3 never reach evdev** — they are consumed inside the kernel. There is **no** way
   to "catch" them; you can only watch their *result* (`throttle_thermal_policy` / `asus::kbd_backlight/brightness`)
   with `poll(POLLPRI)` and react to it.
3. The remaining keys are already consumed by GNOME; leave them alone.

---

## B. Kernel side — source code

### B.1 `asus_nb_wmi_keymap[]` — COMPLETE (verbatim copy)

Source: <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-nb-wmi.c>
(downloaded 2026-07-31, 20461 bytes)

```c
static const struct key_entry asus_nb_wmi_keymap[] = {
	{ KE_KEY, ASUS_WMI_BRN_DOWN, { KEY_BRIGHTNESSDOWN } },
	{ KE_KEY, ASUS_WMI_BRN_UP, { KEY_BRIGHTNESSUP } },
	{ KE_KEY, 0x2a, { KEY_SELECTIVE_SCREENSHOT } },
	{ KE_IGNORE, 0x2b, }, /* PrintScreen (also send via PS/2) on newer models */
	{ KE_IGNORE, 0x2c, }, /* CapsLock (also send via PS/2) on newer models */
	{ KE_KEY, 0x2d, { KEY_DISPLAYTOGGLE } },
	{ KE_KEY, 0x30, { KEY_VOLUMEUP } },
	{ KE_KEY, 0x31, { KEY_VOLUMEDOWN } },
	{ KE_KEY, 0x32, { KEY_MUTE } },
	{ KE_KEY, 0x33, { KEY_SCREENLOCK } },
	{ KE_KEY, 0x35, { KEY_SCREENLOCK } },
	{ KE_KEY, 0x38, { KEY_PROG3 } }, /* Armoury Crate */
	{ KE_KEY, 0x40, { KEY_PREVIOUSSONG } },
	{ KE_KEY, 0x41, { KEY_NEXTSONG } },
	{ KE_KEY, 0x43, { KEY_STOPCD } }, /* Stop/Eject */
	{ KE_KEY, 0x45, { KEY_PLAYPAUSE } },
	{ KE_KEY, 0x4c, { KEY_MEDIA } }, /* WMP Key */
	{ KE_KEY, 0x50, { KEY_EMAIL } },
	{ KE_KEY, 0x51, { KEY_WWW } },
	{ KE_KEY, 0x55, { KEY_CALC } },
	{ KE_IGNORE, 0x57, },  /* Battery mode */
	{ KE_IGNORE, 0x58, },  /* AC mode */
	{ KE_KEY, 0x5C, { KEY_F15 } },  /* Power Gear key */
	{ KE_KEY, 0x5D, { KEY_WLAN } }, /* Wireless console Toggle */
	{ KE_KEY, 0x5E, { KEY_WLAN } }, /* Wireless console Enable */
	{ KE_KEY, 0x5F, { KEY_WLAN } }, /* Wireless console Disable */
	{ KE_KEY, 0x60, { KEY_TOUCHPAD_ON } },
	{ KE_KEY, 0x61, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD only */
	{ KE_KEY, 0x62, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT only */
	{ KE_KEY, 0x63, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT */
	{ KE_KEY, 0x64, { KEY_SWITCHVIDEOMODE } }, /* SDSP TV */
	{ KE_KEY, 0x65, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + TV */
	{ KE_KEY, 0x66, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT + TV */
	{ KE_KEY, 0x67, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT + TV */
	{ KE_KEY, 0x6B, { KEY_TOUCHPAD_TOGGLE } },
	{ KE_IGNORE, 0x6E, },  /* Low Battery notification */
	{ KE_KEY, 0x71, { KEY_F13 } }, /* General-purpose button */
	{ KE_IGNORE, 0x79, },  /* Charger type dectection notification */
	{ KE_KEY, 0x7a, { KEY_ALS_TOGGLE } }, /* Ambient Light Sensor Toggle */
	{ KE_IGNORE, 0x7B, }, /* Charger connect/disconnect notification */
	{ KE_KEY, 0x7c, { KEY_MICMUTE } },
	{ KE_KEY, 0x7D, { KEY_BLUETOOTH } }, /* Bluetooth Enable */
	{ KE_KEY, 0x7E, { KEY_BLUETOOTH } }, /* Bluetooth Disable */
	{ KE_KEY, 0x82, { KEY_CAMERA } },
	{ KE_KEY, 0x85, { KEY_CAMERA } },
	{ KE_KEY, 0x86, { KEY_PROG1 } }, /* MyASUS Key */
	{ KE_KEY, 0x88, { KEY_RFKILL  } }, /* Radio Toggle Key */
	{ KE_KEY, 0x8A, { KEY_PROG1 } }, /* Color enhancement mode */
	{ KE_KEY, 0x8C, { KEY_SWITCHVIDEOMODE } }, /* SDSP DVI only */
	{ KE_KEY, 0x8D, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + DVI */
	{ KE_KEY, 0x8E, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT + DVI */
	{ KE_KEY, 0x8F, { KEY_SWITCHVIDEOMODE } }, /* SDSP TV + DVI */
	{ KE_KEY, 0x90, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT + DVI */
	{ KE_KEY, 0x91, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + TV + DVI */
	{ KE_KEY, 0x92, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT + TV + DVI */
	{ KE_KEY, 0x93, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT + TV + DVI */
	{ KE_KEY, 0x95, { KEY_MEDIA } },
	{ KE_KEY, 0x99, { KEY_PHONE } }, /* Conflicts with fan mode switch */
	{ KE_KEY, 0X9D, { KEY_FN_F } },
	{ KE_KEY, 0xA0, { KEY_SWITCHVIDEOMODE } }, /* SDSP HDMI only */
	{ KE_KEY, 0xA1, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + HDMI */
	{ KE_KEY, 0xA2, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT + HDMI */
	{ KE_KEY, 0xA3, { KEY_SWITCHVIDEOMODE } }, /* SDSP TV + HDMI */
	{ KE_KEY, 0xA4, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT + HDMI */
	{ KE_KEY, 0xA5, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + TV + HDMI */
	{ KE_KEY, 0xA6, { KEY_SWITCHVIDEOMODE } }, /* SDSP CRT + TV + HDMI */
	{ KE_KEY, 0xA7, { KEY_SWITCHVIDEOMODE } }, /* SDSP LCD + CRT + TV + HDMI */
	{ KE_KEY, 0xAE, { KEY_FN_F5 } }, /* Fn+F5 fan mode on 2020+ */
	{ KE_KEY, 0xB3, { KEY_PROG4 } }, /* AURA */
	{ KE_KEY, 0xB5, { KEY_CALC } },
	{ KE_IGNORE, 0xC0, }, /* External display connect/disconnect notification */
	{ KE_KEY, 0xC4, { KEY_KBDILLUMUP } },
	{ KE_KEY, 0xC5, { KEY_KBDILLUMDOWN } },
	{ KE_KEY, 0xCA, { KEY_F13 } }, /* Noise cancelling on Expertbook B9 */
	{ KE_KEY, 0xCB, { KEY_F14 } }, /* Fn+noise-cancel */
	{ KE_IGNORE, 0xC6, },  /* Ambient Light Sensor notification */
	{ KE_IGNORE, 0xCF, },	/* AC mode */
	{ KE_KEY, 0xFA, { KEY_PROG2 } },           /* Lid flip action */
	{ KE_KEY, 0xBD, { KEY_PROG2 } },           /* Lid flip action on ROG xflow laptops */
	{ KE_KEY, ASUS_WMI_KEY_ARMOURY, { KEY_PROG3 } },
	{ KE_END, 0},
};
```

**Direct answers:**
- **ROG key = `0x38` → `KEY_PROG3`** (comment: `/* Armoury Crate */`).
- **Fan key = `0xAE` → `KEY_FN_F5`** — **but this line is never reached** (§B.2).
- **Aura key = `0xB3` → `KEY_PROG4`**.
- **There is no such thing as M3/M4 in the kernel.** "M4" is a **G-Helper Windows naming**; its Linux
  equivalent is the ROG key = `0x38`.
- **There is NO code for a Copilot key.** The string "Copilot" never appears in `asus-nb-wmi.c`.
  No new code has been added for 2026 models either. The `0xB0` measured on this machine is unmapped (§A.5).

Constants (`drivers/platform/x86/asus-wmi.h` + `asus-wmi.c`), verbatim:

```c
#define ASUS_WMI_KEY_IGNORE (-1)
#define ASUS_WMI_KEY_ARMOURY	0xffff01     /* synthetic code; only produced by the ROG Z13 quirk */
#define ASUS_WMI_BRN_DOWN	0x2e
#define ASUS_WMI_BRN_UP		0x2f

#define NOTIFY_BRNUP_MIN		0x11
#define NOTIFY_BRNUP_MAX		0x1f
#define NOTIFY_BRNDOWN_MIN		0x20
#define NOTIFY_BRNDOWN_MAX		0x2e
#define NOTIFY_FNLOCK_TOGGLE		0x4e
#define NOTIFY_KBD_DOCK_CHANGE		0x75
#define NOTIFY_KBD_BRTUP		0xc4
#define NOTIFY_KBD_BRTDWN		0xc5
#define NOTIFY_KBD_BRTTOGGLE		0xc7
#define NOTIFY_KBD_FBM			0x99
#define NOTIFY_KBD_TTP			0xae
#define NOTIFY_LID_FLIP			0xfa
#define NOTIFY_LID_FLIP_ROG		0xbd
#define NOTIFY_KEYSTONE			0xb4
```

`ASUS_WMI_KEY_ARMOURY` is produced only by this quirk — and **GU606AX does not get this quirk**:

```c
static struct quirk_entry quirk_asus_z13 = {
	.key_wlan_event = ASUS_WMI_KEY_ARMOURY,
	.tablet_switch_mode = asus_wmi_kbd_dock_devid,
};

static void asus_nb_wmi_key_filter(struct asus_wmi_driver *asus_wmi, int *code,
				   unsigned int *value, bool *autorelease)
{
	switch (*code) {
	case ASUS_WMI_BRN_DOWN:
	case ASUS_WMI_BRN_UP:
		if (acpi_video_handles_brightness_key_presses())
			*code = ASUS_WMI_KEY_IGNORE;
		break;
	case 0x30: /* Volume Up */
	case 0x31: /* Volume Down */
	case 0x32: /* Volume Mute */
		if (atkbd_reports_vol_keys)
			*code = ASUS_WMI_KEY_IGNORE;
		break;
	case 0x5D: /* Wireless console Toggle */
	case 0x5E: /* Wireless console Enable / Keyboard Attach, Detach */
	case 0x5F: /* Wireless console Disable / Special Key */
		if (quirks->key_wlan_event)
			*code = quirks->key_wlan_event;
		break;
	}
}
```

> There is **no "Identified laptop model" line** in `journalctl -k` → `quirks = &quirk_asus_unknown`
> → `key_wlan_event = 0` → `0x5D/0x5E/0x5F` stay as `KEY_WLAN`,
> and `ASUS_WMI_KEY_ARMOURY` is **never produced on this machine**.

### B.2 `asus_wmi_handle_event_code()` — where the code is cut off before it reaches evdev

`drivers/platform/x86/asus-wmi.c`, verbatim:

```c
static void asus_wmi_handle_event_code(int code, struct asus_wmi *asus)
{
	enum led_brightness led_value;
	unsigned int key_value = 1;
	bool autorelease = 1;

	if (asus->driver->key_filter) {
		asus->driver->key_filter(asus->driver, &code, &key_value, &autorelease);
		if (code == ASUS_WMI_KEY_IGNORE)
			return;
	}

	if (acpi_video_get_backlight_type() == acpi_backlight_vendor &&
	    code >= NOTIFY_BRNUP_MIN && code <= NOTIFY_BRNDOWN_MAX) {
		asus_wmi_backlight_notify(asus, code);
		return;
	}

	scoped_guard(spinlock_irqsave, &asus_ref.lock)
		led_value = asus->kbd_led_wk;

	if (code == NOTIFY_KBD_BRTUP) {          /* 0xc4 */
		kbd_led_set_by_kbd(asus, led_value + 1);
		return;                          /* <-- NOTHING GOES TO EVDEV */
	}
	if (code == NOTIFY_KBD_BRTDWN) {         /* 0xc5 */
		kbd_led_set_by_kbd(asus, led_value - 1);
		return;
	}
	if (code == NOTIFY_KBD_BRTTOGGLE) {      /* 0xc7 */
		if (led_value >= ASUS_EV_MAX_BRIGHTNESS)
			kbd_led_set_by_kbd(asus, 0);
		else
			kbd_led_set_by_kbd(asus, led_value + 1);
		return;
	}

	if (code == NOTIFY_FNLOCK_TOGGLE) {      /* 0x4e */
		asus->fnlock_locked = !asus->fnlock_locked;
		asus_wmi_fnlock_update(asus);
		return;
	}

	if (code == asus->tablet_switch_event_code) {
		asus_wmi_tablet_mode_get_state(asus);
		return;
	}

	if (code == NOTIFY_KEYSTONE) {           /* 0xb4 */
		if (asus->keystone_available)
			asus_wmi_keystone_notify(asus);
		return;
	}

	if (code == NOTIFY_KBD_FBM || code == NOTIFY_KBD_TTP) {   /* 0x99 || 0xae */
		if (asus->fan_boost_mode_available)
			fan_boost_mode_switch_next(asus);
		if (asus->throttle_thermal_policy_dev)
			platform_profile_cycle();
		return;                          /* <-- Fn+F5 NEVER REACHES EVDEV */
	}

	if (is_display_toggle(code) && asus->driver->quirks->no_display_toggle)
		return;

	if (!sparse_keymap_report_event(asus->inputdev, code,
					key_value, autorelease))
		pr_info("Unknown key code 0x%x\n", code);
}
```

**What this function implies (certain, from the code):**
- The codes `0xC4`, `0xC5`, `0xC7`, `0x4E`, `0x99`, `0xAE`, `0xB4` **never turn into an evdev event**;
  `KEY_FN_F5`, `KEY_PHONE`, `KEY_KBDILLUMUP/DOWN` are never produced even though they exist in the keymap.
- `0xB0` falls into no branch and is not in the keymap → `pr_info("Unknown key code 0xb0")` (measured in §A.5).

### B.3 The real path of Fn+F5: HID → WMI → `platform_profile_cycle()`

`drivers/hid/hid-asus.c`, `asus_raw_event()` — the relevant part, verbatim:

```c
#define FEATURE_KBD_REPORT_ID 0x5a
/* Special key codes */
#define ASUS_FAN_CTRL_KEY_CODE 0xae
/* Spurious HID codes sent by QUIRK_ROG_NKEY_KEYBOARD devices */
#define ASUS_SPURIOUS_CODE_0XEA 0xea
#define ASUS_SPURIOUS_CODE_0XEC 0xec
#define ASUS_SPURIOUS_CODE_0X02 0x02
#define ASUS_SPURIOUS_CODE_0X8A 0x8a
#define ASUS_SPURIOUS_CODE_0X9E 0x9e

	if (drvdata->quirks & QUIRK_ROG_NKEY_KEYBOARD) {
		if (report->id == FEATURE_KBD_REPORT_ID) {
			/*
			 * Fn+F5 fan control key - try to send WMI event to toggle fan mode.
			 * If successful, block the event from reaching userspace.
			 * If asus-wmi is unavailable or the call fails, let the event
			 * pass to userspace so it can implement its own fan control.
			 */
			if (data[1] == ASUS_FAN_CTRL_KEY_CODE) {
				int ret = asus_wmi_send_event(drvdata, ASUS_FAN_CTRL_KEY_CODE);

				if (ret == 0) {
					/* Successfully handled by asus-wmi, block event */
					return -1;
				}

				if (ret != -ENODEV)
					hid_warn(hdev, "Failed to notify asus-wmi: %d\n", ret);
			}

			/*
			 * ASUS ROG laptops send these codes during normal operation
			 * with no discernable reason. Filter them out to avoid
			 * unmapped warning messages.
			 */
			if (data[1] == ASUS_SPURIOUS_CODE_0XEA ||
			    data[1] == ASUS_SPURIOUS_CODE_0XEC ||
			    data[1] == ASUS_SPURIOUS_CODE_0X02 ||
			    data[1] == ASUS_SPURIOUS_CODE_0X8A ||
			    data[1] == ASUS_SPURIOUS_CODE_0X9E) {
				return -1;
			}
		}
		if (data[0] == 0x02 && data[1] == 0x30)
			return -1;
	}
```

**The chain (certain):** ITE keyboard HID report `0x5A`, `data[1]=0xAE` → `hid-asus` catches it
→ `asus_wmi_send_event(0xAE)` → `asus_wmi_handle_event_code(0xAE)` → the `NOTIFY_KBD_TTP` branch
→ `platform_profile_cycle()` → returns `0` → `hid-asus` **swallows the event** with `return -1`.

**There is an escape hatch:** if `asus-wmi` is not loaded (`-ENODEV`), the event **does** reach userspace
(`KEY_PROG4`, because `asus_input_mapping` maps usage `0xae` → `KEY_PROG4`). So in theory, if you unload
the `asus_wmi` module, Fn+F5 lands in evdev — but then you also lose the entire profile infrastructure.
Not practical.

`platform_profile_cycle()` — `drivers/acpi/platform_profile.c`, verbatim:

```c
int platform_profile_cycle(void)
{
	struct aggregate_choices_data data = {
		.aggregate = { [0 ... BITS_TO_LONGS(PLATFORM_PROFILE_LAST) - 1] = ~0UL },
		.count = 0,
	};
	enum platform_profile_option next = PLATFORM_PROFILE_LAST;
	enum platform_profile_option profile = PLATFORM_PROFILE_LAST;
	int err;

	scoped_cond_guard(mutex_intr, return -ERESTARTSYS, &profile_lock) {
		err = class_for_each_device(&platform_profile_class, NULL,
					    &profile, _aggregate_profiles);
		if (err)
			return err;

		if (profile == PLATFORM_PROFILE_MAX_POWER ||
		    profile == PLATFORM_PROFILE_CUSTOM ||
		    profile == PLATFORM_PROFILE_LAST)
			return -EINVAL;

		err = class_for_each_device(&platform_profile_class, NULL,
					    &data, _aggregate_choices);
		if (err)
			return err;

		/* never iterate into a custom or max power if all drivers supported it */
		clear_bit(PLATFORM_PROFILE_MAX_POWER, data.aggregate);
		clear_bit(PLATFORM_PROFILE_CUSTOM, data.aggregate);

		next = find_next_bit_wrap(data.aggregate,
					  PLATFORM_PROFILE_LAST,
					  profile + 1);

		err = class_for_each_device(&platform_profile_class, NULL, &next,
					    _store_and_notify);
		if (err)
			return err;
	}

	sysfs_notify(acpi_kobj, NULL, "platform_profile");
	return 0;
}

static int _aggregate_profiles(struct device *dev, void *data)
{
	enum platform_profile_option *profile = data;
	enum platform_profile_option val;
	int err;

	err = get_class_profile(dev, &val);
	if (err)
		return err;

	if (*profile != PLATFORM_PROFILE_LAST && *profile != val)
		*profile = PLATFORM_PROFILE_CUSTOM;    /* <-- if the two providers disagree */
	else
		*profile = val;

	return 0;
}

static int _aggregate_choices(struct device *dev, void *arg)
{
	unsigned long tmp[BITS_TO_LONGS(PLATFORM_PROFILE_LAST)];
	struct aggregate_choices_data *data = arg;
	struct platform_profile_handler *handler;

	lockdep_assert_held(&profile_lock);

	handler = to_pprof_handler(dev);
	bitmap_or(tmp, handler->choices, handler->hidden_choices, PLATFORM_PROFILE_LAST);
	bitmap_and(data->aggregate, tmp, data->aggregate, PLATFORM_PROFILE_LAST);
	data->count++;

	return 0;
}
```

Enum order (`include/linux/platform_profile.h`), verbatim:

```c
enum platform_profile_option {
	PLATFORM_PROFILE_LOW_POWER,           /* 0 */
	PLATFORM_PROFILE_COOL,                /* 1 */
	PLATFORM_PROFILE_QUIET,               /* 2 */
	PLATFORM_PROFILE_BALANCED,            /* 3 */
	PLATFORM_PROFILE_BALANCED_PERFORMANCE,/* 4 */
	PLATFORM_PROFILE_PERFORMANCE,         /* 5 */
	PLATFORM_PROFILE_MAX_POWER,           /* 6 */
	PLATFORM_PROFILE_CUSTOM,              /* 7 */
	PLATFORM_PROFILE_LAST,                /* 8 */
};
```

### B.4 `hid-asus`: the 0b05:19b6 quirks and the vendor-page mapping

`drivers/hid/hid-ids.h` — the keyboard of this machine:

```c
#define USB_VENDOR_ID_ASUSTEK                       0x0b05
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD	    0x1866
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2    0x19b6   /* <-- GU606AX */
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_LIGHTBAR      0x18c6
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY         0x1abe
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY_X       0x1b4c
```

The `drivers/hid/hid-asus.c` id table — **the quirk set applied to this machine**, verbatim:

```c
	{ HID_USB_DEVICE(USB_VENDOR_ID_ASUSTEK,
	    USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2),
	  QUIRK_USE_KBD_BACKLIGHT | QUIRK_ROG_NKEY_KEYBOARD | QUIRK_HID_FN_LOCK },
```

```c
#define QUIRK_USE_KBD_BACKLIGHT		BIT(5)
#define QUIRK_ROG_NKEY_KEYBOARD		BIT(11)
#define QUIRK_HID_FN_LOCK		BIT(14)
```

> `0x1866` (the older N-Key) does **not** get `QUIRK_HID_FN_LOCK`; `0x19b6` does. That means
> **Fn+Esc also flips a state inside the driver on this machine** (see below).

`asus_input_mapping()` — the ASUS vendor page (`HID_UP_ASUSVENDOR`) branch, verbatim:

```c
	/* ASUS-specific keyboard hotkeys and led backlight */
	if ((usage->hid & HID_USAGE_PAGE) == HID_UP_ASUSVENDOR) {
		switch (usage->hid & HID_USAGE) {
		case 0x10: asus_map_key_clear(KEY_BRIGHTNESSDOWN);	break;
		case 0x20: asus_map_key_clear(KEY_BRIGHTNESSUP);		break;
		case 0x35: asus_map_key_clear(KEY_DISPLAY_OFF);		break;
		case 0x6c: asus_map_key_clear(KEY_SLEEP);		break;
		case 0x7c: asus_map_key_clear(KEY_MICMUTE);		break;
		case 0x82: asus_map_key_clear(KEY_CAMERA);		break;
		case 0x88: asus_map_key_clear(KEY_RFKILL);			break;
		case 0xb5: asus_map_key_clear(KEY_CALC);			break;
		case 0xc4: asus_map_key_clear(KEY_KBDILLUMUP);		break;
		case 0xc5: asus_map_key_clear(KEY_KBDILLUMDOWN);		break;
		case 0xc7: asus_map_key_clear(KEY_KBDILLUMTOGGLE);	break;
		case 0x4e: asus_map_key_clear(KEY_FN_ESC);		break;
		case 0x7e: asus_map_key_clear(KEY_EMOJI_PICKER);	break;

		case 0x8b: asus_map_key_clear(KEY_PROG1);	break; /* ProArt Creator Hub key */
		case 0x6b: asus_map_key_clear(KEY_F21);		break; /* ASUS touchpad toggle */
		case 0x38: asus_map_key_clear(KEY_PROG1);	break; /* ROG key */
		case 0xba: asus_map_key_clear(KEY_PROG2);	break; /* Fn+C ASUS Splendid */
		case 0x5c: asus_map_key_clear(KEY_PROG3);	break; /* Fn+Space Power4Gear */
		case 0x99: asus_map_key_clear(KEY_PROG4);	break; /* Fn+F5 "fan" symbol */
		case 0xae: asus_map_key_clear(KEY_PROG4);	break; /* Fn+F5 "fan" symbol */
		case 0x92: asus_map_key_clear(KEY_CALC);	break; /* Fn+Ret "Calc" symbol */
		case 0xb2: asus_map_key_clear(KEY_PROG2);	break; /* Fn+Left previous aura */
		case 0xb3: asus_map_key_clear(KEY_PROG3);	break; /* Fn+Left next aura */
		case 0x6a: asus_map_key_clear(KEY_F13);		break; /* Screenpad toggle */
		case 0x4b: asus_map_key_clear(KEY_F14);		break; /* Arrows/Pg-Up/Dn toggle */
		case 0xa5: asus_map_key_clear(KEY_F15);		break; /* ROG Ally left back */
		case 0xa6: asus_map_key_clear(KEY_F16);		break; /* ROG Ally QAM button */
		case 0xa7: asus_map_key_clear(KEY_F17);		break; /* ROG Ally ROG long-press */
		case 0xa8: asus_map_key_clear(KEY_F18);		break; /* ROG Ally ROG long-press-release */

		default:
			/* ASUS lazily declares 256 usages, ignore the rest,
			 * as some make the keyboard appear as a pointer device. */
			return -1;
		}

		set_bit(EV_REP, hi->input->evbit);
		return 1;
	}
```

> **🔴 THE SAME FIRMWARE CODE GOES TO TWO DIFFERENT `KEY_*` CODES.** A pitfall never written down anywhere:
>
> | Firmware code | `asus-nb-wmi` (WMI path, `event11`) | `hid-asus` (HID path, `event4`) |
> |---|---|---|
> | `0x38` | `KEY_PROG3` (202) | `KEY_PROG1` (148) |
> | `0x5C` | `KEY_F15` (185) | `KEY_PROG3` (202) |
> | `0xB3` | `KEY_PROG4` (203) | `KEY_PROG3` (202) |
> | `0x99` / `0xAE` | `KEY_PHONE` / `KEY_FN_F5` | both `KEY_PROG4` (203) |
> | `0x6B` | `KEY_TOUCHPAD_TOGGLE` (530) | `KEY_F21` (191) |
> | `0x7E` | `KEY_BLUETOOTH` (237) | `KEY_EMOJI_PICKER` (585) |
>
> **`gud` must never rely on a single `KEY_*` code.** Either listen for both codes, or look at
> `MSC_SCAN` (= the firmware code). That is exactly what g-helper-linux does (§D.2).

`asus_event()` — where the keyboard-backlight keys are **swallowed inside the kernel**, verbatim:

```c
static int asus_event(struct hid_device *hdev, struct hid_field *field,
		      struct hid_usage *usage, __s32 value)
{
	struct asus_drvdata *drvdata = hid_get_drvdata(hdev);

	if ((usage->hid & HID_USAGE_PAGE) == HID_UP_ASUSVENDOR &&
	    (usage->hid & HID_USAGE) != 0x00 &&
	    (usage->hid & HID_USAGE) != 0xff && !usage->type) {
		hid_warn(hdev, "Unmapped Asus vendor usagepage code 0x%02x\n",
			 usage->hid & HID_USAGE);
	}

	if (usage->type == EV_KEY && value) {
		switch (usage->code) {
		case KEY_KBDILLUMUP:
			return !asus_hid_event(ASUS_EV_BRTUP);      /* returns 0 -> 1 = SWALLOW THE EVENT */
		case KEY_KBDILLUMDOWN:
			return !asus_hid_event(ASUS_EV_BRTDOWN);
		case KEY_KBDILLUMTOGGLE:
			return !asus_hid_event(ASUS_EV_BRTTOGGLE);
		case KEY_FN_ESC:
			if (drvdata->quirks & QUIRK_HID_FN_LOCK) {
				drvdata->fn_lock = !drvdata->fn_lock;
				schedule_work(&drvdata->fn_lock_sync_work);
			}
			break;                                       /* Fn+Esc is NOT swallowed, it passes through */
		}
	}
	return 0;
}
```

And `asus-wmi.c`:

```c
int asus_hid_event(enum asus_hid_event event)
{
	struct asus_wmi *asus;
	int brightness;

	guard(spinlock_irqsave)(&asus_ref.lock);
	asus = asus_ref.asus;
	if (!asus || !asus->kbd_led_registered)
		return -EBUSY;                       /* <-- IF THE LED IS NOT REGISTERED the key PASSES */
	...
	queue_work(asus->led_workqueue, &asus->kbd_led_work);
	return 0;                                    /* <-- IF THE LED IS REGISTERED the key IS SWALLOWED */
}
EXPORT_SYMBOL_GPL(asus_hid_event);
```

**On this machine `/sys/class/leds/asus::kbd_backlight` EXISTS [MEASURED]** →
`kbd_led_registered = true` → `asus_hid_event()` returns `0` →
`asus_event()` returns `1` → **`KEY_KBDILLUMUP/DOWN/TOGGLE` never reach evdev.**
This is the real kernel-side explanation of asusctl issue #763 (§D.3).

### B.5 The full procedure for mapping an unmapped scancode with `hwdb`

**Validity limit:** `hwdb` only remaps events that **reach evdev**.
`0xAE` (Fn+F5) and `0xC4/0xC5` **never reach evdev, so they cannot be rescued with hwdb.**
`hwdb` only helps for codes that produce `pr_info("Unknown key code ...")` — that is,
on this machine, **only for `0xB0`** (and only if it is a physical key, §A.5).

**File format.** `/etc/udev/hwdb.d/61-keyboard-gu606ax.hwdb` (a number above 60 = overrides):

```
# GU606AX - unmapped WMI codes
# Match pattern: evdev:name:<INPUT DEVICE NAME>:dmi:bvn*:bvr*:bd*:svn<VENDOR>*:pn<PRODUCT>*:*
# - <INPUT DEVICE NAME> = the N: Name= value in /proc/bus/input/devices (without quotes)
# - svn = /sys/class/dmi/id/sys_vendor      -> "ASUS" on this machine
# - pn  = /sys/class/dmi/id/product_name    -> "GU606AX" on this machine
# - spaces are REMOVED (svnASUSTeKCOMPUTERINC.)
# - KEYBOARD_KEY_<scancode hex, lowercase, NO 0x>=<keyname lowercase>

evdev:name:Asus WMI hotkeys:dmi:bvn*:bvr*:bd*:svnASUS*:pnGU606AX*:*
 KEYBOARD_KEY_b0=prog2
```

`<keyname>` values are the names from `linux/input-event-codes.h` with the `KEY_` prefix dropped and
lowercased (`KEY_PROG2` → `prog2`, `KEY_F13` → `f13`). Use `reserved` to silence a key.

**Applying it (to be run by the user — NOT RUN in this research):**

```bash
# 1) Verify the DMI values
cat /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_name

# 2) Write the rule
sudo install -Dm644 61-keyboard-gu606ax.hwdb /etc/udev/hwdb.d/61-keyboard-gu606ax.hwdb

# 3) Regenerate the hwdb binary
sudo systemd-hwdb update          # (formerly: udevadm hwdb --update)

# 4) Reprocess only the relevant device
sudo udevadm trigger --verbose --sysname-match="event11"
#   or the whole input subsystem:
sudo udevadm trigger --subsystem-match=input --action=change

# 5) Verify that it was applied (the KEYBOARD_KEY_* properties should appear)
udevadm info /dev/input/event11 | grep KEYBOARD_KEY

# 6) Dry-run test that the pattern matches
systemd-hwdb query "evdev:name:Asus WMI hotkeys:dmi:$(cat /sys/class/dmi/id/modalias | sed 's/^dmi://')"
```

> **Note:** `udevadm hwdb --update` has been deprecated since systemd 250;
> on systemd 261 use `systemd-hwdb update`.
> Files in `/etc/udev/hwdb.d/` shadow those in `/usr/lib/udev/hwdb.d/` **when they have the same name**,
> and merge **in numeric order** when the names differ — which is why `61-` was chosen.

---

## Sources — §A and §B

- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-nb-wmi.c> (downloaded 2026-07-31, 20461 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.c> (145108 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.h> (2436 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/hid/hid-asus.c> (44910 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/hid/hid-ids.h> (63771 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c> (18325 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_profile.h>
- Local: `/usr/lib/udev/hwdb.d/60-keyboard.hwdb` (systemd 261.2-1-arch)
- Local: `/usr/include/linux/input-event-codes.h`

---

## C. Wayland / GNOME side — the most critical part

### C.1 The portal is live on this machine [MEASURED]

`busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop org.freedesktop.portal.GlobalShortcuts`

```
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

`busctl --user introspect org.freedesktop.impl.portal.desktop.gnome /org/freedesktop/portal/desktop org.freedesktop.impl.portal.GlobalShortcuts`

```
NAME              TYPE     SIGNATURE         RESULT/VALUE FLAGS
.BindShortcuts    method   ooa(sa{sv})sa{sv} ua{sv}       -
.CreateSession    method   oosa{sv}          ua{sv}       -
.ListShortcuts    method   oo                ua{sv}       -
.version          property u                 1            emits-change
.Activated        signal   osta{sv}          -            -
.Deactivated      signal   osta{sv}          -            -
.ShortcutsChanged signal   oa(sa{sv})        -            -
```

> **🔴 AN IMPORTANT ASYMMETRY.** The front end (`org.freedesktop.portal.GlobalShortcuts`) **does offer**
> `ConfigureShortcuts`, but `version = 1`. The backend (`impl.portal.desktop.gnome`) does **not offer**
> `ConfigureShortcuts` at all, and it is also at `version = 1`.
> According to the specification, `ConfigureShortcuts` was added in **version 2**.
> asusctl's code checks exactly this: `if gs.version() >= 2` → **FALSE on this machine**.
> Consequence: **if the user declines once, or the trigger is left empty, the application cannot open the
> reconfiguration UI from inside itself.** The user has to go to GNOME Settings and fix it by hand.

`xdg-desktop-portal 1.22.1` also offers the **host application registration** interface —
but **not where you would expect it** [MEASURED]:

```
$ busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
      org.freedesktop.DBus GetNameOwner s "org.freedesktop.host.portal.Registry"
Call failed: The name does not have an owner        <-- THERE IS NO SEPARATE BUS NAME

$ busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
      | grep -A8 Registry
org.freedesktop.host.portal.Registry       interface -                 -            -
.Register                                  method    sa{sv}            -            -
.RegisterGame                              method    i                 i            -
.RegisterGameByPIDFd                       method    hh                i            -
.RegisterGameByPid                         method    ii                i            -
.UnregisterGame                            method    i                 i            -
.UnregisterGameByPIDFd                     method    hh                i            -
.UnregisterGameByPid                       method    ii                i            -
```

**The correct call:** destination = bus name `org.freedesktop.portal.Desktop`,
object = `/org/freedesktop/portal/desktop`, interface = `org.freedesktop.host.portal.Registry`,
method = `Register(s app_id, a{sv} options)`.

> The `RegisterGame*` methods do **not** exist in upstream `xdg-desktop-portal` — they look like a patch
> applied by CachyOS. **UNKNOWN:** which patch, and what it does. Irrelevant for `gud`, but worth noting:
> the portal API surface on this distribution is **wider** than upstream.

**Constraints (upstream documentation):**
- Registration can be done **at most once**; subsequent calls return an error.
- Registration must happen **before any portal method**.
- `app_id` must match the **basename** of an installed `.desktop` file.
- This interface **does not work** for sandboxed (Flatpak/Snap) applications (they do not need it anyway).

Source: <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html>

### C.2 The XDG specification — `org.freedesktop.portal.GlobalShortcuts` D-Bus XML (raw)

Source: <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> (11150 B, 2026-07-31)

Document header: *"This documentation describes version 2 of this interface."*

```xml
  <interface name="org.freedesktop.portal.GlobalShortcuts">

    <method name="CreateSession">
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="handle" direction="out"/>
    </method>
    <!-- options: handle_token (s), session_handle_token (s)
         Response: session_handle (s)  ['s' is a type BUG, kept that way for backward compatibility] -->

    <method name="BindShortcuts">
      <arg type="o" name="session_handle" direction="in"/>
      <arg type="a(sa{sv})" name="shortcuts" direction="in"/>
      <arg type="s" name="parent_window" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="request_handle" direction="out"/>
    </method>
    <!-- shortcuts entry: (shortcut_id, { "description": s, "preferred_trigger": s })
         "preferred_trigger" -> the XDG shortcuts spec format. OPTIONAL.
         "An application can only attempt bind shortcuts of a session once."
         Response: shortcuts (a(sa{sv})) -> { "description": s, "trigger_description": s }
         trigger_description = text TO BE SHOWN TO THE USER, NOT machine readable. -->

    <method name="ListShortcuts">
      <arg type="o" name="session_handle" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="request_handle" direction="out"/>
    </method>
    <!-- "If BindShortcuts was called for session all active shortcuts for session are
         returned. Otherwise returns the shortcuts that were sucessfully bound in a
         previous session by this application."
         -> PERSISTENCE LIVES HERE: bindings from a previous session are remembered by app_id. -->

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
         with an undefined base."  -> NOT AN ABSOLUTE TIME. Use it for differences.
         options: activation_token (s) -> needed to RAISE a window. -->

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

> **The `Activated` + `Deactivated` pair = press-and-hold duration can be measured.**
> This is the basis of the Linux equivalent of G-Helper's "hold M4 for 3 s" rescue shortcut (§E.3).

### C.3 The `trigger_description` / `preferred_trigger` format

**The XDG shortcuts specification** (<https://specifications.freedesktop.org/shortcuts/latest/>):

```
Grammar:      [MODIFIER+]...[MODIFIER+]KEY
Modifiers:    CTRL, ALT, SHIFT, NUM, LOGO          (the complete list, five of them)
Key name:     xkbcommon keysym name, with the XKB_KEY_ prefix DROPPED
              "Identifiers only contain alphanumerical values and underscore (_)"
Examples:     a          CTRL+a          CTRL+SHIFT+a         CTRL+ALT+Return
Parsing:      "Shortcuts will be parsed until an undocumented character is found."
```

The spec's explicit limit — verbatim: *"This document contemplates simple keyboard shortcuts
right now."* Function keys, media keys and keys without a keysym are **out of scope**,
a matter for "future versions of the spec".

**But in practice GNOME passes this through with a plain string transformation** —
`xdg-desktop-portal-gnome/src/globalshortcuts.c`, verbatim:

```c
static char *
portal_trigger_to_settings (const char *trigger)
{
  g_auto(GStrv) pieces = NULL;
  struct {
    const char *from;
    const char *to;
  } map[] = {
    { "CTRL",  "<ctrl>"  },
    { "SHIFT", "<shift>" },
    { "ALT",   "<alt>"   },
    { "NUM",   "<mod2>"  },
    { "LOGO",  "<super>" },
  };

  GString *result = g_string_new ("");

  pieces = g_strsplit (trigger, "+", 0);

  for (int i = 0; pieces[i]; i++)
    {
      int j;

      for (j = 0; j < G_N_ELEMENTS (map); j++)
        {
          if (strcmp (pieces[i], map[j].from) == 0)
            {
              g_string_append (result, map[j].to);
              break;
            }
        }
      if (j == G_N_ELEMENTS (map))
        g_string_append (result, pieces[i]);      /* <-- AN UNKNOWN PIECE PASSES THROUGH UNCHANGED */
    }

  return g_string_free_and_steal (result);
}
```

The comment block, verbatim:

```c
  /* The portal input looks like this:
   *
   * [
   *   ('id1', {'description':       <'the first shortcut'>,
   *            'preferred_trigger': <'CTRL+a'>}),
   *   ('id2', {'description':       <'the second shortcut'>,
   *            'preferred_trigger': <'SHIFT+ALT+Return'>})
   * ]
   *
   * The settings provider input looks like this:
   *
   * [
   *   ('id1', {'description':       <'the first shortcut'>,
   *            'preferred_trigger': <'<ctrl>a'>}),
   *   ('id2', {'description':       <'the second shortcut'>,
   *            'preferred_trigger': <'<shift><alt>Return'>})
   * ]
   */
```

**Conclusion:** the string `"XF86Launch3"` passes through untransformed as `"XF86Launch3"` and goes
from there to mutter's parser. This is exactly the trigger asusctl chose (§D.1).

### C.4 The complete GNOME chain and the **keysym wall**

```
   application
     |  org.freedesktop.host.portal.Registry.Register("dev.ornek.Gu")     [first call]
     |  org.freedesktop.portal.GlobalShortcuts.CreateSession()
     |  .BindShortcuts(session, [("rog_key", {description, preferred_trigger})], "", {})
     v
   xdg-desktop-portal 1.22.1  (org.freedesktop.portal.Desktop)
     |  permission storage: org.freedesktop.impl.portal.PermissionStore  [LIVE, pid 49082]
     v
   xdg-desktop-portal-gnome 50.0  (org.freedesktop.impl.portal.desktop.gnome)
     |  portal_trigger_to_settings():  "CTRL+a" -> "<ctrl>a";  "XF86Launch3" -> unchanged
     v
   GNOME Settings  (org.gnome.Settings.GlobalShortcutsProvider)          [USER CONSENT]
     |  interface: .BindShortcuts  ssa(sa{sv}) -> a(sa{sv})              [LIVE, measured]
     |  persistence: gsettings org.gnome.settings-daemon.global-shortcuts
     v
   GNOME Shell / mutter  (org.gnome.Shell.GrabAccelerators  a(suu) -> au)
     |  each accelerator: (accelerator, SHELL_ACTION_MODE_NORMAL, META_KEY_BINDING_TRIGGER_RELEASE)
     |  meta_parse_accelerator() -> xkb_keysym_from_name()
     v
   signal: org.gnome.Shell.AcceleratorActivated (ua{sv})
     v
   xdp-gnome -> Activated (o s t a{sv})  ->  back to the application
```

`xdg-desktop-portal-gnome/src/globalshortcuts.c` — the flags of the grab call, verbatim:

```c
          g_variant_builder_add (&builder, "(suu)",
                                 accel->accelerator,
                                 SHELL_ACTION_MODE_NORMAL,
                                 META_KEY_BINDING_TRIGGER_RELEASE);
```

`gnome-shell/src/shell-action-modes.h`, verbatim:

```c
typedef enum {
  SHELL_ACTION_MODE_NONE          = 0,
  SHELL_ACTION_MODE_NORMAL        = 1 << 0,   /* "when the focus is in an application window" */
  SHELL_ACTION_MODE_OVERVIEW      = 1 << 1,
  SHELL_ACTION_MODE_LOCK_SCREEN   = 1 << 2,
  SHELL_ACTION_MODE_UNLOCK_SCREEN = 1 << 3,
  SHELL_ACTION_MODE_LOGIN_SCREEN  = 1 << 4,
  SHELL_ACTION_MODE_SYSTEM_MODAL  = 1 << 5,
  SHELL_ACTION_MODE_LOOKING_GLASS = 1 << 6,
  SHELL_ACTION_MODE_POPUP         = 1 << 7,
  SHELL_ACTION_MODE_ALL = ~0,
} ShellActionMode;
```

**Where a portal shortcut DOES NOT work (certain, from the code):**
- 🔒 **The lock screen** (no `LOCK_SCREEN` bit)
- 🔓 **The unlock dialog** (no `UNLOCK_SCREEN`)
- 👤 **The GDM login screen** (no `LOGIN_SCREEN`)
- 🪟 **While the Overview is open** (no `OVERVIEW`)
- 🛡️ **While a system modal dialog is open** (polkit password box etc. — no `SYSTEM_MODAL`)
- 📋 **While a shell menu is open** (no `POPUP`)

**Where it DOES work:** while a normal window has focus — **including a fullscreen game.** Mutter handles
the accelerator itself before forwarding it to the client; fullscreen is "normal" mode.
(INFERENCE, strong from the code, but the physical test is in §F.3.)

**`META_KEY_BINDING_TRIGGER_RELEASE`** → mutter emits both the press and the release event,
which is why you get an `Activated`/`Deactivated` pair.

#### 🔴 The keysym wall — the most practical finding in this document

`mutter/src/core/meta-accel-parse.c`, verbatim:

```c
static inline gboolean
is_keycode (const gchar *string)
{
  return (string[0] == '0' &&
          string[1] == 'x' &&
          g_ascii_isxdigit (string[2]) &&
          g_ascii_isxdigit (string[3]));
}
...
          if (len >= 4 && is_keycode (accelerator))
            {
              keycode = strtoul (accelerator, NULL, 16);   /* RAW X KEYCODE */
              goto out;
            }
          else if (strcmp (accelerator, "Above_Tab") == 0)
            {
              keyval = META_KEY_ABOVE_TAB;
              goto out;
            }
          else
            {
              keyval = xkb_keysym_from_name (accelerator, XKB_KEYSYM_CASE_INSENSITIVE);
              if (keyval == XKB_KEY_NoSymbol)
                {
                  char *with_xf86 = g_strconcat ("XF86", accelerator, NULL);
                  keyval = xkb_keysym_from_name (with_xf86, XKB_KEYSYM_CASE_INSENSITIVE);
                  g_free (with_xf86);

                  if (keyval == XKB_KEY_NoSymbol)
                    return FALSE;
                }
            }
```

**mutter uses `xkb_keysym_from_name()`. GTK/GDK uses its own table.** The two diverge —
measured on this machine:

| Keysym name | `xkb_keysym_from_name` (mutter) | `Gtk.accelerator_parse` (GDK) | Present in the live keymap |
|---|---|---|---|
| `XF86Launch1` | ✅ `0x1008ff41` | ✅ `0x1008ff41` | ✅ `<I156>` |
| `XF86Launch2` | ✅ `0x1008ff42` | ✅ | ✅ `<I157>` |
| `XF86Launch3` | ✅ `0x1008ff43` | ✅ `0x1008ff43` | ✅ `<I210>` |
| `XF86Launch4` | ✅ `0x1008ff44` | ✅ | ✅ `<I211>` |
| `XF86TouchpadToggle` | ✅ `0x1008ffa9` | ✅ | ✅ (in 4 places) |
| `XF86KbdBrightnessUp/Down` | ✅ `0x1008ff05/06` | ✅ | ✅ |
| **`XF86Fn_F5`** | ✅ **`0x100811d6`** | ❌ **`parse=False`** | ✅ `<I478>` |
| **`XF86Fn_F`** | ✅ `0x100811e2` | ❌ | ✅ `<I490>` |
| **`XF86Fn_Esc`** | ✅ `0x100811d1` | ❌ | ✅ `<I473>` |
| **`XF86EmojiPicker`** | ✅ `0x10081249` | ❌ | ✅ `<I593>` |
| **`XF86ALSToggle`** | ✅ `0x10081230` | ❌ | ✅ |
| **`XF86SelectiveScreenshot`** | ✅ `0x1008127a` | ❌ | ✅ |
| **`XF86DisplayToggle`** | ✅ `0x100811af` | ❌ | ✅ |
| `XF86Hibernate` | ✅ `0x1008ffa8` | ✅ | ❌ **NOT in the keymap** |
| `XF86AudioRepeat` | ✅ `0x1008ff98` | ✅ | ❌ **NOT in the keymap** |
| `Launch3` (without XF86) | ❌ NoSymbol | — | — (mutter adds the XF86 prefix itself) |

**The reason.** `/usr/include/X11/XF86keysym.h` has two different definition styles:
```c
#define XF86XK_Launch3               0x1008ff43  /* Launch Application */   <-- plain constant
#define XF86XK_Fn_F5                    _EVDEVK(0x1d6)  /*  KEY_FN_F5 */    <-- MACRO
#define XF86XK_EmojiPicker              _EVDEVK(0x249)  /* v5.13 KEY_EMOJI_PICKER */
#define XF86XK_ALSToggle                _EVDEVK(0x230)  /* v3.13 KEY_ALS_TOGGLE */
#define XF86XK_SelectiveScreenshot      _EVDEVK(0x27a)  /* v5.6  KEY_SELECTIVE_SCREENSHOT */
#define XF86XK_DisplayToggle            _EVDEVK(0x1af)  /* v2.6.20 KEY_DISPLAYTOGGLE */
```
GDK's keysym name table **does not include the `_EVDEVK(...)` macro family**;
`libxkbcommon` does (the `0x10081000 + evdev_code` scheme).

Measured verification:
```
Gdk.keyval_from_name("XF86Fn_F5")       -> 0xffffff  (GDK_KEY_VoidSymbol)
Gdk.keyval_from_name("XF86Launch3")     -> 0x1008ff43
Gdk.keyval_name(0x100811d6)             -> "0x100811d6"   (no name, falls back to hex)
Gdk.keyval_name(0x1008ff43)             -> "Launch3"      (note: NO "XF86" prefix!)
Gtk.accelerator_name(0x1008ff43, 0)     -> "Launch3"
Gtk.accelerator_get_label(0x1008ff41,0) -> "Başlat 1"     (localized label)
Gtk.accelerator_parse("0x100811d6")     -> parse=False    (GDK does NOT accept hex keyvals)
Gtk.accelerator_parse("<Ctrl><Shift><Alt>XF86Launch1") -> ok=True mods=13
```

**Three concrete consequences of this:**

1. **Bindable keys for `gud`/`gu`:** `XF86Launch1` (ROG, HID path),
   `XF86Launch2`, `XF86Launch3` (ROG WMI path / Fn+→), `XF86Launch4` (Fn+F4 Aura).
   These are recognised by both GDK and mutter and are **not used by any GNOME function**
   (§A.8). asusctl choosing `XF86Launch3` is no coincidence.

2. **`XF86Fn_F5` can in theory be bound by mutter** (gsd passes the raw string to the Shell,
   §C.6) **but:** (a) Fn+F5 never reaches evdev anyway (§B.3), (b) GNOME Settings' shortcut
   capture UI would display this key on screen as `0x100811d6`. Unusable in practice.

3. **Escape hatch for keys without a keysym / unknown to GDK: the raw X keycode.**
   mutter accepts the `0xNN` form as an **X keycode** (`is_keycode`).
   `X keycode = evdev code + 8`:

   | `KEY_*` | evdev | X keycode | mutter accelerator string |
   |---|---|---|---|
   | `KEY_PROG1` | 148 | 156 | `0x9c` |
   | `KEY_PROG2` | 149 | 157 | `0x9d` |
   | `KEY_PROG3` | 202 | 210 | `0xd2` |
   | `KEY_PROG4` | 203 | 211 | `0xd3` |
   | `KEY_FN_F5` | 470 | 478 | `0x1de` |
   | `KEY_FN_F` | 482 | 490 | `0x1ea` |
   | `KEY_FN_ESC` | 465 | 473 | `0x1d9` |
   | `KEY_EMOJI_PICKER` | 585 | 593 | `0x251` |
   | `KEY_SELECTIVE_SCREENSHOT` | 634 | 642 | `0x282` |
   | `KEY_ALS_TOGGLE` | 560 | 568 | `0x238` |
   | `KEY_DISPLAYTOGGLE` | 431 | 439 | `0x1b7` |
   | `KEY_TOUCHPAD_TOGGLE` | 530 | 538 | `0x21a` |
   | `KEY_F13/F14/F15` | 183/184/185 | 191/192/193 | `0xbf`/`0xc0`/`0xc1` |

   A modifier + raw keycode combination such as `<Ctrl><Shift><Alt>0x9c` is also valid
   (the parser handles `<...>` blocks separately). **INFERENCE:** it should work on the portal path too,
   because `portal_trigger_to_settings()` passes an unknown piece through unchanged (§C.3) —
   but how the GNOME Settings consent dialog would display it is **UNKNOWN** (§F.3).

#### mutter can only grab a keysym that **exists in the active keymap**

The live errors from `gsd-media-keys` are the proof [MEASURED]:
```
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:hibernate
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:playback-repeat
```
`hibernate-static = ['XF86Suspend','XF86Hibernate']`, `playback-repeat-static = ['XF86AudioRepeat']`.
Scanning the compiled keymap: **`XF86Hibernate` 0 times, `XF86AudioRepeat` 0 times** —
even though the keysym name is valid, there is no keycode mapped to it in the keyboard layout, so the grab fails.

By contrast, `XF86Launch1/3/4` and `XF86Fn_F5` **are** in the compiled keymap:
```
$ xkbcli compile-keymap --layout tr | grep -E "XF86Launch[134]|XF86Fn_F5|XF86EmojiPicker"
1731:	key <I156>               {	[     XF86Launch1 ] };
1787:	key <I210>               {	[     XF86Launch3 ] };
1788:	key <I211>               {	[     XF86Launch4 ] };
1916:	key <I478>               {	[       XF86Fn_F5 ] };
1985:	key <I593>               {	[ XF86EmojiPicker ] };
```
The compiled keymap header: `minimum = 8; maximum = 709;`
(the source `keycodes/evdev` file says `maximum = 255`, but libxkbcommon extends it —
keycodes above 255 cannot be used under X11, but they **can** under Wayland. GU606AX is on Wayland.)

### C.5 Since which GNOME version, and with what consent

- **GNOME 48** was the first release: *"GNOME 48 comes with support for global shortcuts, making it possible
  for apps to register system-wide global shortcuts."*
  <https://release.gnome.org/48/developers/>
  Implementation: `xdg-desktop-portal-gnome` merge request 208 —
  <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/work_items/47>
  This machine is on **GNOME 50.3** → more than enough.
- **User consent:** shown by `org.gnome.Settings.GlobalShortcutsProvider` (the GNOME Settings process).
  On this machine it was **measured in the journal as being activated** at session start:
  ```
  Tem 31 17:00:04 systemd[2899]: Created slice Slice /app/dbus-:1.2-org.gnome.Settings.GlobalShortcutsProvider.
  Tem 31 17:00:04 systemd[2899]: Started dbus-:1.2-org.gnome.Settings.GlobalShortcutsProvider@0.service.
  ```
  Live interface: `.BindShortcuts  method  ssa(sa{sv}) -> a(sa{sv})`
- **Persistence:** `gsettings` — the schema was measured:
  ```xml
  <schema id="org.gnome.settings-daemon.global-shortcuts"
          path="/org/gnome/settings-daemon/global-shortcuts/">
    <key name="applications" type="as"><default>[]</default></key>
  </schema>
  <schema id="org.gnome.settings-daemon.global-shortcuts.application">
    <key name="shortcuts" type="a(sa{sv})"><default>[]</default></key>
  </schema>
  ```
  Right now `applications = @as []` → **no application is registered.**
- **Can keys with a keysym, such as `KEY_PROG*`, be bound?** **YES** — measured in §C.4;
  `KEY_PROG1..4` → `XF86Launch1..4`, recognised by both GDK and mutter, present in the keymap, used by nobody.
- **Can a system service / daemon use the portal?** **NO — `gud` cannot.**
  The portal lives on the **session bus** (`DBUS_SESSION_BUS_ADDRESS`); a systemd *system* service running
  as root has no session bus. On top of that, `Register()` requires an installed `.desktop`
  file. The portal client has to be **the GUI in the user session (or a user systemd
  service)**; from there it shouts to `gud` over D-Bus.
- **Is a window required?** **No.** The `parent_window` argument of `BindShortcuts` may be an empty
  string; asusctl passes `None` and it works (§D.1). So a windowless user agent can also be a
  portal client — **the `.desktop` file is mandatory, a window is not.** (INFERENCE,
  strong from asusctl's code; physical verification in §F.3.)

### C.6 Alternative: GNOME custom keybinding + the `gu` CLI

Strings measured inside the `gsd-media-keys` binary:
```
org.gnome.settings-daemon.plugins.media-keys.custom-keybinding
changed::custom-keybindings
GrabAccelerator / GrabAccelerators / UngrabAccelerator / UngrabAccelerators
AcceleratorActivated
/org/gnome/Shell    org.gnome.Shell
```
→ **custom keybindings use the same mutter grab path**, which means the same
`xkb_keysym_from_name` parser applies. The `custom-keybinding` schema has four keys:
`binding`, `command`, `name`, `enable-in-lockscreen`.

> **`enable-in-lockscreen`** — a capability the portal path **does not have**. A custom keybinding
> can also work on the lock screen. The portal is limited to `SHELL_ACTION_MODE_NORMAL`.
> This is the **only advantage** of a custom keybinding over the portal.

**Review of asusctl issue #763** — the `XF86KbdBrightnessUp/Down` regression.
<https://gitlab.com/asus-linux/asusctl/-/issues/763>
Title: *"Regression in 6.3.7: XF86KbdBrightnessUp/Down no longer forwarded to Wayland
compositor (#763)"*. The reporter (ROG Strix G16) says that after 6.3.6 → 6.3.7 the keys are
*"silently consumed by asusd and never forwarded"* and points to commit
`9cbf643b` ("deduplicate hidraw interfaces per USB parent to avoid duplicate initialization
and USB reset loop") as the cause; their theory: *"asusd correctly and exclusively owns the
hidraw device, which stops the reset loop (good) but also stops the key events from reaching
the compositor (regression)."* The requested fix: after handling the events internally, forward them to the
compositor as well, or add a configuration option that disables handling these keys. The project has been archived
(GitLab read-only, §D.1).

> **🔴 SOURCE ↔ MEASUREMENT CONTRADICTION.** The reporter's theory is technically **doubtful**:
> opening `/dev/hidrawN` does **not** shut down the hidinput/evdev path; the two run in parallel,
> and `hidraw` `open()` is not exclusive. The kernel path measured on this machine
> (§B.4) offers a much simpler and sufficient explanation:
> `asus_event()` → `asus_hid_event()` → if `asus::kbd_backlight` is registered, `return 1`
> → **the kernel swallows the event; asusd has nothing to do with it.**
> Which one is right? **Probably both, partly:** (a) asusd may have written an init packet to hidraw
> and put the keyboard into a different report mode (I did not measure this), (b) but the kernel of that
> 6.3.7-era report may not contain the current form of `asus_hid_event()` — that mechanism arrived
> with the "multiple kbd led handlers" patches (LKML, 2025-10).
> **The practical outcome for `gud` is the same:** you **cannot catch the `KEY_KBDILLUM*` keys by any path**;
> watch the `asus::kbd_backlight/brightness` file with `poll(POLLPRI)` and observe the result.

### C.7 A third way: `gud` reading `/dev/input/eventN` as root

**Rust crates:**

| Crate | Version | Used by | Note |
|---|---|---|---|
| `evdev` | `0.13.2` | **Ayuz** (`evdev = { version = "0.13.2", features = ["tokio"] }`) | Pure Rust, tokio via `into_event_stream()`; discovery via `evdev::enumerate()` |
| `input-linux` | — | — | Lower level, also usable for writing to `uinput` |
| `input` (libinput binding) | — | — | **Unsuitable:** libinput wants a session/seat, too heavy for a root daemon |

**Recommendation: the `evdev` crate.** It is what Ayuz uses on a device in the same class as this machine,
it integrates with tokio, and it fits `gu-core`'s async model.

**Are multiple readers safe? YES.** Unless `EVIOCGRAB` is used, every client that opens
`/dev/input/eventN` gets **its own copy of the events**; the kernel keeps a separate
`evdev_client` ring buffer per open file descriptor. The compositor (mutter/libinput) is unaffected.
**Independent corroborating evidence:** g-helper-linux does exactly this —
it reads with `new FileStream(dev, FileMode.Open, FileAccess.Read, FileShare.Read)` **without grabbing**
and the compositor receives the keys at the same time (§D.2). Ayuz does not grab either.
**The converse is also true:** g-helper-linux's FnLock remapper **does** call `EVIOCGRAB`, and then the
compositor **does not see** the keys — which is why it re-emits the events through `/dev/uinput`.
The code comment, verbatim:
```
/// In-process userland fn-lock remapper. While running, it grabs every
/// internal-keyboard /dev/input/event* device exclusively (EVIOCGRAB) and
/// re-emits each key event through a single /dev/uinput virtual keyboard,
```
> **Rule: `gud` must NEVER call `EVIOCGRAB`.** A grab seizes the keyboard; if `gud` crashes,
> the user is left without one. The safety boundary of this project forbids it too.

**Find the device by name (NOT by index).** The `event4`/`event11` indices shift between boots and even
on hotplug. Two robust methods:
```rust
// 1) by name with the evdev crate
for (_path, dev) in evdev::enumerate() {
    let name = dev.name().unwrap_or_default();
    if name == "Asus WMI hotkeys" { /* ... */ }
    if name == "ITE Tech. Inc. ITE Device(8910)" { /* ... */ }
}
// 2) from the stable symlink (measured on this machine)
//    /dev/input/by-path/platform-asus-nb-wmi-event                  -> event11
//    /dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-event-mouse -> event4
//    CAUTION: for the ITE there is NO "-event-kbd", it is "-event-mouse" (§A.4)
```
Even more robust — **look at the capability bit** (Ayuz's approach): search for devices that advertise
`KEY_PROG1..4`. That holds even if the name changes.

**Hotplug.** The ITE keyboard is USB (`3-4`) and can in theory be re-enumerated; after a wake
`/dev/input/eventN` may be recreated. `gud` should watch `add`/`remove` events with a `udev`
monitor (the `udev` crate, `AF_NETLINK`) and reopen the device. asusd's Aura manager
already uses this pattern (`asusd/src/aura_manager.rs`, `event.device()` + `ID_SERIAL_SHORT`).

**CONFLICT with `systemd` hardening.** `asusd.service` (installed on this machine, the relevant lines verbatim):
```ini
PrivateDevices=false          # <-- ALREADY false; if it were true /dev/input would be INVISIBLE
RestrictAddressFamilies=AF_UNIX AF_NETLINK
ProtectSystem=strict
ReadOnlyPaths=/
ReadWritePaths=/etc/asusd/
ReadWritePaths=/sys/
CapabilityBoundingSet=
AmbientCapabilities=
SystemCallFilter=@system-service
SystemCallFilter=~@privileged @resources
```

> **🔴 Three points that conflict with the hardening rules in `06-rust-stack.md`:**
>
> 1. **`PrivateDevices=true` DESTROYS `/dev/input`.** `PrivateDevices=true` replaces `/dev` with a
>    tmpfs containing only `null, zero, full, random, urandom, tty`.
>    If `gud` is going to read evdev, `PrivateDevices=false` is **mandatory** — and then all of `/dev`
>    becomes visible. The balance: `PrivateDevices=false` + `DeviceAllow=`.
> 2. **A `DeviceAllow=` allow-list is needed.** `DevicePolicy=closed` + only the nodes you need:
>    ```ini
>    DevicePolicy=closed
>    DeviceAllow=char-input r          # all of /dev/input/* READ-ONLY (major 13)
>    DeviceAllow=/dev/hidraw3 rw       # for Aura (a separate requirement)
>    ```
>    `char-input r` does not grant write permission → it is not an extra lock against `EVIOCGRAB`
>    (an `ioctl` that can work even if the fd is not writable); enforce the grab ban **in code**.
> 3. **`ReadOnlyPaths=/` + `ProtectSystem=strict` do not cover `/dev`**, but together with
>    `PrivateMounts=true` the visibility of `/dev` during namespace setup is decided by
>    `PrivateDevices`/`DeviceAllow`. The reason `asusd` can reach `/dev/hidraw3` is that
>    `PrivateDevices=false`.
>
> **Suggested extra block for `gud.service`:**
> ```ini
> PrivateDevices=false
> DevicePolicy=closed
> DeviceAllow=char-input r
> DeviceAllow=/dev/hidraw3 rw
> SupplementaryGroups=input        # unnecessary as root, but mandatory if you use User=
> ```
> **And a warning to add to `06-rust-stack.md`:** the `PrivateDevices=true` line in the
> "strictest unit" template silently deafens `gud` the moment an evdev reader is added —
> it does not error out, it simply finds no devices.

**Reading at the user level (without root).** There are two ways, **both objectionable**:
- `usermod -aG input $USER` → the user can read **every keyboard** (a keylogger surface).
  g-helper-linux's install script does exactly this.
- udev with `MODE="0666"` → **even worse**: *every* process on the machine can read all keystrokes.
  g-helper-linux's `90-ghelper.rules` file contains exactly this (§D.2).
  **`gud` must NEVER do this.**

---

## D. What the competitors do

### D.1 asusctl 6.3.10 "XDG shortcuts" — the source was found

**First of all, the repository moved.** The HEAD of `gitlab.com/asus-linux/asusctl` is frozen at **6.3.8**,
last commit `321b111` "Chore: note about project migration" (Denis Benato, 2026-06-02).
The line added to the README, verbatim:

```markdown
# OGC Migration

This project has been migrated to the [OGC](https://github.com/opengamingcollective) on
[GitHub](https://github.com/opengamingcollective/asusctl) and future development will happen there.
```

> **02-asusctl-rog.md must be updated:** the GitLab repository is an **archive**. The new address is
> <https://github.com/opengamingcollective/asusctl> (tags: `6.3.10`, `6.3.11`).
> The "archived, read-only" state of asusctl issue #763 comes from this too.

`CHANGELOG.md`, the 6.3.10 section — verbatim:

```markdown
## 6.3.10

- Add hardware monitoring section: Thanks @scardracs
- Add FA608PM Aura support: Thanks @Piedfer
- Translate about page: Thanks again @Piedfer
- Improvements to asus-shutdown: Thanks again @scardracs
- Add support for FA608WI Aura: Thanks @RPochyly
- Add Italian translation: @scardracs again!
- Update stale translations: @scardracs yet again!
- Fixes to asusd-user startup: @scardracs again
- Translate GPU page: Thanks again @scardracs
- Add support for XDG shortcuts: Thanks @voidvore        <-- THIS ONE
- Update depdendencies and cleanup: Thanks @scardracs
```

**The code: `rog-control-center/src/shortcuts.rs` (576 lines).** Exactly the reference for `gud`.
The critical fragments, verbatim:

```rust
//! XDG GlobalShortcuts portal integration for toggling the main window.
//!
//! Host registration must precede portal use and occur once per connection.
//! KDE may persist denied shortcuts with an empty trigger.

use ashpd::desktop::global_shortcuts::{
    BindShortcutsOptions, ConfigureShortcutsOptions, GlobalShortcuts, ListShortcutsOptions,
    NewShortcut, Shortcut,
};
use ashpd::desktop::CreateSessionOptions;
use ashpd::AppID;

const SHORTCUT_ID: &str = "toggle_rog";
const SHORTCUT_DESCRIPTION: &str = "Open/Close ROG Control Center";
// KEY_PROG3 (Armoury Crate) maps to XF86Launch3.
const PREFERRED_TRIGGER: &str = "XF86Launch3";
```

```rust
// Host registration must be the first portal call on this connection.
async fn init_portal(connection: &zbus::Connection) -> Option<GlobalShortcuts> {
    let app_id = match AppID::try_from(APP_ID) {
        Ok(id) => id,
        Err(err) => {
            error!("Invalid application ID {APP_ID}: {err}");
            return None;
        }
    };
    if let Err(err) = ashpd::register_host_app_with_connection(connection.clone(), app_id).await {
        error!("Host app registration failed: {err}");
        return None;
    }
    match GlobalShortcuts::with_connection(connection.clone()).await {
        Ok(proxy) => Some(proxy),
        Err(err) => {
            error!("GlobalShortcuts portal unavailable: {err}");
            None
        }
    }
}
```

```rust
// A session permits one bind attempt; cancellation may persist an empty trigger.
async fn bind_shortcut(
    gs: &GlobalShortcuts,
    session: &ashpd::desktop::Session<GlobalShortcuts>,
) -> ashpd::Result<Assignment> {
    let shortcut =
        NewShortcut::new(SHORTCUT_ID, SHORTCUT_DESCRIPTION).preferred_trigger(PREFERRED_TRIGGER);
    info!("Requesting shortcut bind via portal");
    let request = gs
        .bind_shortcuts(session, &[shortcut], None, BindShortcutsOptions::default())
        .await?;                                    /*  ^^^^ parent_window = None  */
    match request.response() {
        Ok(bound) => Ok(assignment(bound.shortcuts())),
        Err(err) => {
            info!("Shortcut bind not completed ({err}), re-reading assignments");
            query_assignment(gs, session).await
        }
    }
}
```

```rust
async fn apply_enable(
    gs: &GlobalShortcuts,
    session: &ashpd::desktop::Session<GlobalShortcuts>,
    current: &mut Assignment,
    bind_attempted: &mut bool,
    mode: EnableMode,
) -> ashpd::Result<ShortcutStatus> {
    if *current != Assignment::Assigned && mode == EnableMode::Interactive {
        match *current {
            Assignment::Missing if !*bind_attempted => {
                // A failed or cancelled bind may still persist state.
                *bind_attempted = true;
                *current = bind_shortcut(gs, session).await?;
            }
            Assignment::Unassigned if gs.version() >= 2 => {
                // KDE requires Configure for an existing empty trigger.
                if let Err(err) = gs
                    .configure_shortcuts(session, None, ConfigureShortcutsOptions::default())
                    .await
                { warn!("Could not open shortcut configuration: {err}"); }
            }
            _ => {}
        }
    }
    Ok(match current {
        Assignment::Assigned => ShortcutStatus::Listening,
        _ => ShortcutStatus::Unassigned,
    })
}
```

The event loop — **signal subscription BEFORE Bind**:
```rust
    // Subscribe before List/Bind to avoid missing early signals.
    let mut activated = gs.receive_activated().await?;
    let mut changed   = gs.receive_shortcuts_changed().await?;
    let mut closed    = session.receive_closed().await?;
    ...
            event = activated.next() => {
                match event {
                    Some(active) if active.shortcut_id() == SHORTCUT_ID => {
                        info!("Shortcut activated, toggling window");
                        if let Some(window) = window.upgrade() {
                            window.request(WindowCommand::Toggle);
                        }
                    }
```

The state machine (four states, directly copyable for `gud`):
```rust
pub enum ShortcutStatus { Disabled, Starting, Unassigned, Listening, Unavailable }

impl ShortcutStatus {
    /// Whether the app should stay alive while its window is hidden.
    pub fn keeps_alive(self, enabled_in_config: bool) -> bool {
        match self {
            ShortcutStatus::Starting | ShortcutStatus::Listening => true,
            ShortcutStatus::Disabled => enabled_in_config,
            ShortcutStatus::Unassigned | ShortcutStatus::Unavailable => false,
        }
    }
}

fn classify(entry: Option<(&str, &str)>) -> Assignment {
    match entry {
        None => Assignment::Missing,
        Some((_, trigger)) if trigger.trim().is_empty() => Assignment::Unassigned,
        Some(_) => Assignment::Assigned,
    }
}
```

The dependency (workspace `Cargo.toml`, verbatim):
```toml
ashpd = { version = "^0.13.13", default-features = false, features = ["async-io", "global_shortcuts"] }
```
`rog-control-center/Cargo.toml`: `ashpd.workspace = true`.
Configuration: `enable_global_shortcut: bool`, **default `false`** (in three places: lines 38, 96, and
`main.rs:161`). There is even a test: `test_config_without_global_shortcut_field_defaults_to_false`.

**Lessons to take away:**
1. `XF86Launch3` (KEY_PROG3) is the official preference. `gud` should also try `XF86Launch1` — because
   on this machine, if the ROG key arrives via the HID path, it becomes `KEY_PROG1` (the double-mapping pitfall in §B.4).
2. **Host registration before anything else, once per connection.**
3. **Only one `BindShortcuts` attempt per session** — the spec's rule.
   If it is cancelled, an empty trigger may persist; re-read it with `ListShortcuts`.
4. The `version >= 2` check — **`version = 1` on this machine**, so the `ConfigureShortcuts` path is dead (§C.1).
5. **Off by default.** Do not throw the portal consent dialog in the user's face on first launch.

### D.2 What asusd does with the keys: **nothing**

**Binary scan [MEASURED]:**
```
$ strings /usr/bin/asusd    | grep -icE "/dev/input|evdev|libinput|GlobalShortcuts|uinput"  -> 0
$ strings /usr/bin/asusctl  | grep -icE "..."                                               -> 0
$ strings /usr/bin/asusd-user | grep -icE "..."                                             -> 0
$ strings /usr/bin/supergfxd | grep -icE "..."                                              -> 0
```

**Source scan (OGC repository, `git clone --depth 80`) [VERIFIED]:**
```
$ grep -rn -i "ashpd|global_shortcut|GlobalShortcut" --include="*.rs" --include="*.toml" .
Cargo.toml:39:ashpd = { ... features = ["async-io", "global_shortcuts"] }
rog-control-center/Cargo.toml:24:ashpd.workspace = true
rog-control-center/src/shortcuts.rs        (576 lines)
rog-control-center/src/ui/mod.rs           (UI wiring)
rog-control-center/src/config.rs           (enable_global_shortcut)
rog-control-center/src/main.rs             (lifecycle)
--> ZERO matches under asusd/ and asusctl/

$ grep -rn -i "evdev|/dev/input|libinput|uinput" --include="*.rs" .
asusd/src/aura_manager.rs:504:  let evdev = event.device();       <-- udev::Device, NOT INPUT
asusd/src/aura_manager.rs:505:  if let Some(serial) = evdev.property_value("ID_SERIAL_SHORT")
asusd/src/aura_manager.rs:596:  let evdev = event.device();
--> nowhere else
```

The `evdev` in `asusd/src/aura_manager.rs` is merely a **variable name** — a `udev::Device`
object, used for hidraw hotplug. It has nothing to do with keys.

**Firm conclusion:** the `asusd` system daemon does **not** read keys; the portal is used **only by the
GUI in the user session**. This lines up exactly with the "a system service cannot use the portal"
finding in §C.5 and independently confirms that the `gud`+GUI split is the right architecture.

The only line in `asusd.service` that is even indirectly key-related:
```ini
# required to prevent init issues with hid_asus and MCU
ExecStartPre=/bin/sleep 1
```

### D.3 `utajum/g-helper-linux` — the evdev + `MSC_SCAN` technique

Repository: <https://github.com/utajum/g-helper-linux> (C#/.NET, Avalonia; `git clone --depth 1`, 15 MB)

**It does NOT use the portal.** It reads evdev directly. `src/Platform/Linux/Asus/LinuxAsusWmi.cs`,
verbatim (not abridged):

```csharp
    private void EventLoop()
    {
        // Find all ASUS input devices.
        // On newer kernels with the 'asus' HID driver, hotkey events come from the
        // USB N-KEY Device ("Asus Keyboard" = event8), NOT from "Asus WMI hotkeys" (event9).
        // We listen on ALL discovered ASUS input devices simultaneously using poll().
        var devices = FindAsusInputDevices();
        ...
                streams.Add(new FileStream(dev, FileMode.Open, FileAccess.Read, FileShare.Read));
        ...
    }

    private void ReadEventsFromStream(FileStream fs)
    {
        var buffer = new byte[24]; // sizeof(struct input_event) on 64-bit
        int pendingScanCode = -1;  // EV_MSC/MSC_SCAN value, reset after each EV_KEY
        while (_eventListening)
        {
            int bytesRead = fs.Read(buffer, 0, 24);
            if (bytesRead == 24)
            {
                // struct input_event: {timeval(16 bytes), __u16 type, __u16 code, __s32 value}
                ushort type  = BitConverter.ToUInt16(buffer, 16);
                ushort code  = BitConverter.ToUInt16(buffer, 18);
                int    value = BitConverter.ToInt32(buffer, 20);

                // EV_MSC (4) / MSC_SCAN (4) - capture scan code for next EV_KEY.
                // MSC_SCAN values match Windows WMI event codes and are consistent
                // across models even when KEY_* codes differ (e.g. TUF vs ROG).
                if (type == 4 && code == 4) { pendingScanCode = value; continue; }

                // EV_KEY = 1, key press = value 1
                if (type == 1 && value == 1)
                {
                    // Try MSC_SCAN first (universal across models), fall back to KEY_* code
                    string mappedKey = pendingScanCode >= 0
                        ? MapScanCodeToBindingName(pendingScanCode) : "";
                    if (mappedKey == "") mappedKey = MapLinuxKeyToBindingName(code);
                    ...
                    pendingScanCode = -1;
                }
            }
        }
    }
```

The mapping tables, verbatim:

```csharp
    internal static string MapLinuxKeyToBindingName(ushort linuxKeyCode)
    {
        return linuxKeyCode switch
        {
            // KEY_PROG1 (148) = ROG/M5 key → configurable as "m4" (Windows G-Helper naming)
            148 or 190 => "m4",
            // KEY_PROG3 (202) = Fn+F4 Aura key → configurable as "fnf4"
            202 => "fnf4",
            // KEY_PROG4 (203) = Fn+F5 / M4 performance key → configurable as "fnf5"
            203 => "fnf5",
            _ => ""
        };
    }

    internal static string MapScanCodeToBindingName(int scanCode)
    {
        return scanCode switch
        {
            56  => "m4",    // ROG/M4/M5 button (Windows event 0x38)
            179 => "fnf4",  // Fn+F4 Aura key (Windows event 0xB3)
            174 => "fnf5",  // Fn+F5 performance cycle (Windows event 0xAE)
            _ => ""
        };
    }

    internal static int MapScanCodeToLegacyEvent(int scanCode)
    {
        return scanCode switch
        {
            196 => 196, // Fn+F3 keyboard brightness up      (0xC4)
            197 => 197, // Fn+F2 keyboard brightness down     (0xC5)
            107 => 107, // Fn+F10 touchpad toggle             (0x6B)
            108 => 108, // Fn+F11 sleep                       (0x6C)
            133 => 133, // Camera toggle                      (0x85)
            136 => 136, // Fn+F12 airplane                    (0x88)
            16  => 16,  // Fn+F7 brightness down              (0x10)
            32  => 32,  // Fn+F8 brightness up                (0x20)
            78  => 78,  // Fn+ESC FnLock                      (0x4E)
            124 => 124, // Mic mute (M3)                      (0x7C)
            _ => -1
        };
    }
```

> **`MSC_SCAN` = the Windows WMI event code.** The solution that **completely eliminates** the
> "same code, two different `KEY_*`" pitfall this document found in §B.4. And on this machine both devices
> advertise `MSC_SCAN` with `B: MSC=10` (§A.1) → **the technique is applicable here.**
> `gud` should copy it verbatim: `MSC_SCAN` first, `KEY_*` as the fallback.

Device discovery: it splits the text of `/proc/bus/input/devices` on `\n\n` and extracts
`eventN` from the `H: Handlers=` line; it puts the USB keyboard at the **head** of the list (`result.Insert(0, eventDev)`)
and the WMI node at the end.

**M-key firmware remapping (`src/Input/MKeyControl.cs`)** — a capability achievable through the EC on Linux
that appears nowhere in our documents. Verbatim:

```csharp
/// Firmware (EC) rebinding of the Strix M1/M2/M3/M5 macro keys. Instead of
/// intercepting the key in software, this writes an EC opcode into the
/// keyboard controller so the key itself emits the chosen hardware function
/// (volume, backlight, media, etc.) - it keeps working the same on any DE and
/// even while g-helper is closed. Port of upstream MKeyControl (#5691).
///
/// Wire protocol (AURA HID feature reports):
///   probe:  SetFeature [AURA_ID, 0x9F, 0x02, 0x00] then GetFeature; reply
///           byte[4] = slot count, byte[5..] = per-slot default opcodes.
///   set:    SetFeature [AURA_ID, 0x9F, 0x03, 0x01, slotKey, opcode]  (0 = off)
```

The opcode table, verbatim:
```csharp
    private static readonly Dictionary<string, byte> OpcodeActions = new()
    {
        { "micmute_hw", 1 },  { "volume_down", 2 },  { "volume_up", 3 },
        { "rog", 4 },         { "mute", 5 },         { "backlight_down", 6 },
        { "backlight_up", 7 },{ "aura_previous", 8 },{ "aura_next", 9 },
        { "media_previous", 10 }, { "media_next", 11 }, { "play", 12 },
        { "media_stop", 13 }, { "performance", 14 }, { "brightness_down", 15 },
        { "brightness_up", 16 }, { "display_mode", 17 }, { "touchpad", 18 },
        { "sleep", 19 },      { "airplane", 20 },    { "calculator", 21 },
        { "screen_off", 22 },
    };
```
The slot layout, verbatim:
```csharp
    // Slot index layout by reported count. On Strix the physical M4 sits at
    // count-2 (exposed as "m5"). The last slot (count-1) is the ROG key, which
    // Linux binds through the software key-binding system ("m4" config), so we
    // deliberately do NOT firmware-map it here to avoid clashing with that.
```

> **🟢 OPPORTUNITY — completely absent from the literature.** The Aura device of this machine is `/dev/hidraw3`,
> `0b05:19b6` (the subject of `04-aura-hid-protocol.md`). Over that same hidraw, with the `0x9F` sub-command,
> it may be possible to **remap physical keys at the firmware level**. The advantage is enormous:
> **completely independent** of the compositor, the portal and permissions, and it works even while `gud` is not running.
> **UNKNOWN:** whether the GU606AX's Aura firmware answers the `0x9F 0x02` probe.
> The test is in §F.2 (a read-only probe).

**The permission model — 🔴 SECURITY WARNING.** `install/90-ghelper.rules`, verbatim:
```
# ── ASUS input devices (hotkeys) ──
# Grant read access to event devices so non-root can receive Fn-key events.
# MODE=0666 is used instead of TAG+="uaccess" because uaccess relies on
# systemd-logind seat detection which is unreliable on Fedora Atomic/Bazzite.
SUBSYSTEM=="input", ATTRS{name}=="Asus WMI hotkeys", MODE="0666"
# USB ASUS HID input devices — covers "Asus Keyboard", "ITE Tech. Inc. ITE Device(8910)", etc.
SUBSYSTEM=="input", KERNEL=="event*", ATTRS{id/vendor}=="0b05", MODE="0666"

# ── ASUS HID devices (AURA RGB keyboard control) ──
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", MODE="0666"
SUBSYSTEM=="usb", ATTRS{idVendor}=="0b05", MODE="0666"
```
The second line makes **this machine's main keyboard** (`0b05:19b6`, event4) **world-readable**.
Any local process on the machine — a browser extension, a game, a script — can **read every keystroke,
including passwords.** `gud` must never recommend this.
The install script also runs `usermod -aG input "$SUDO_USER"`
(`install/install.sh:564`), which is in the same class, though slightly narrower.

For `uinput` it wrote the more correct rule itself, in the same file:
```
KERNEL=="uinput", OPTIONS+="static_node=uinput", TAG+="uaccess", GROUP="input", MODE="0660"
```
→ `TAG+="uaccess"` + `GROUP="input"` + `0660` is the right pattern; `gud` should use this for evdev
as well (though if `gud` runs as root, none of it is needed).

### D.4 `Traciges/Ayuz` — Rust + the `evdev` crate, a plain example

Repository: <https://github.com/Traciges/Ayuz> (Rust, GTK4/relm4, 19 MB)
Dependency: `evdev = { version = "0.13.2", features = ["tokio"] }`

`src/services/fan_hotkey.rs` — verbatim (the whole thing, around 100 lines):

```rust
use evdev::{Device, EventSummary, KeyCode};

/// Raw evdev keycodes the ASUS fan/profile key may emit, depending on model
/// and kernel version. The kernel maps the same physical key differently
/// across asus-wmi revisions, so we accept any of these.
///
/// - `204` (`KEY_PROG4`) - older asus-nb-wmi mapping.
/// - `425` - historic asus-wmi mapping seen on some ROG firmware revisions.
/// - `467` (`KEY_FN_F5`) - alternative mapping seen on some firmware revisions.
/// - `482` (`KEY_FN_F`) - current asus-wmi mapping on recent kernels.
const FAN_KEYCODES: &[u16] = &[204, 425, 467, 482];

/// Locates the input device most likely to deliver the fan key.
///
/// Preference order:
/// 1. A device whose name (lower-cased) contains "asus" AND "wmi"/"hotkey" -
///    the dedicated `Asus WMI hotkeys` evdev node.
/// 2. Any keyboard device that advertises one of [`FAN_KEYCODES`].
fn find_hotkey_device() -> Option<Device> {
    let mut keyboard_fallback: Option<Device> = None;

    for (_, device) in evdev::enumerate() {
        let name = device.name().unwrap_or_default().to_lowercase();
        let is_asus_hotkeys =
            name.contains("asus") && (name.contains("wmi") || name.contains("hotkey"));

        if let Some(keys) = device.supported_keys() {
            let advertises_fan_key = FAN_KEYCODES.iter().any(|&c| keys.contains(KeyCode::new(c)));

            if is_asus_hotkeys && advertises_fan_key { return Some(device); }
            if advertises_fan_key && keyboard_fallback.is_none() { keyboard_fallback = Some(device); }
        }
    }
    keyboard_fallback
}

pub async fn run(sender: relm4::Sender<FanMsg>, enabled_rx: watch::Receiver<bool>) {
    let device = match find_hotkey_device() { Some(d) => d, None => { ...; return; } };
    let Some(mut stream) = open_event_stream(device) else { return; };

    loop {
        let event = match stream.next_event().await { Ok(ev) => ev, Err(e) => { ...; break; } };
        if let EventSummary::Key(_, key, 1) = event.destructure() {
            if FAN_KEYCODES.contains(&key.code()) && *enabled_rx.borrow() {
                sender.emit(FanMsg::CycleFromHotkey);
            }
        }
    }
}
```

The helper (`src/services/evdev_runner.rs`), verbatim:
```rust
pub fn open_event_stream(device: Device) -> Option<EventStream> {
    match device.into_event_stream() {
        Ok(s) => Some(s),
        Err(e) => { tracing::warn!(...); None }
    }
}
```
**No `EVIOCGRAB`** — it only reads. Exactly the confirmation we were looking for.

> **🔴 SOURCE ↔ MEASUREMENT CONTRADICTION — there are TWO ERRORS in Ayuz's `FAN_KEYCODES` table.**
> `/usr/include/linux/input-event-codes.h` (on this machine), verbatim:
> ```c
> #define KEY_PROG3		202
> #define KEY_PROG4		203        <-- 203, NOT 204
> #define KEY_ALL_APPLICATIONS	204    /* AC Desktop Show All Applications */
> #define KEY_FN_ESC		0x1d1      /* 465 */
> #define KEY_FN_F1		0x1d2      /* 466 */
> #define KEY_FN_F2		0x1d3      /* 467 */   <-- Ayuz says "467 = KEY_FN_F5": WRONG
> #define KEY_FN_F3		0x1d4      /* 468 */
> #define KEY_FN_F4		0x1d5      /* 469 */
> #define KEY_FN_F5		0x1d6      /* 470 */   <-- the correct value is 470
> #define KEY_FN_F		0x1e2      /* 482 */   <-- this one they got right
> ```
> - `204` → `KEY_ALL_APPLICATIONS`, **not** `KEY_PROG4` (off by one).
> - `467` → `KEY_FN_F2`, **not** `KEY_FN_F5` (off by three).
> - `425` → somewhere around `KEY_ATTENDANT_TOGGLE`; **no** mainline counterpart of the "historic asus-wmi mapping"
>   claim could be found — there is no entry in `asus_nb_wmi_keymap[]` that produces 425.
> - The table **does NOT contain `203` (the real `KEY_PROG4`) or `470` (the real `KEY_FN_F5`).**
>
> In other words, Ayuz's fan-key listener **never listens for the correct codes**; only `482`
> (`KEY_FN_F`, asus-nb-wmi `0x9D`) happens to be right. And on this machine Fn+F5 never reaches
> evdev anyway (§B.3), so this Ayuz feature **cannot work under any circumstances** on the GU606AX.
> `gud` must not copy this table.
> **The correct set for `gud`:** `MSC_SCAN ∈ {0x38, 0xB2, 0xB3}` (ROG, prev-aura, next-aura)
> — `0xAE`/`0x99` never arrive anyway.

`supportMyAsusKey` — mentioned in the README as a NixOS option
(*"Rebind MyAsus/ROG key to launch Ayuz"*), but no implementation matching that name could be found
in the source code; it probably writes a GNOME/KDE shortcut on the packaging side.
**UNKNOWN.**

### D.5 Examples that solve it with a GNOME extension / other projects

- **`asus-linux-drivers/asus-wmi-hotkeys-driver`** —
  <https://github.com/asus-linux-drivers/asus-wmi-hotkeys-driver>
  Its own description: *"Linux configurable driver for Asus WMI hotkeys. The driver works as
  middle-man, is listening for key events from specific devices and when is appropriate key
  event caught then may be handle by own way configured in config file."*
  So exactly the "evdev reader daemon" model from §C.7, with a configuration file.
  **The README returned 404 on the `main` branch** — the branch name may differ; a detailed review was not possible.
  **UNKNOWN:** whether it calls `EVIOCGRAB`, and whether it runs as root.
- **`mechakotik/rog-daemon`** — <https://github.com/mechakotik/rog-daemon>, a Linux daemon + CLI for
  ROG/TUF. Not reviewed.
- **`th3cavalry/g-helper-linux`**, **`UdayaSri0/g-helper-linux`** — forks of `utajum`'s project.
- **An example solved with a GNOME extension: NOT FOUND.** The searches turned up no project that catches
  ASUS keys with a GNOME Shell extension.
  **INFERENCE:** it is technically possible and in fact the most powerful path — an extension can call
  `global.display.grab_accelerator()` and show the real GNOME OSD with `Main.osdWindowManager.showAll()`
  (**bypassing** the `ShowOSD` ban in §E.4, because an extension runs inside the gnome-shell process).
  The price: maintenance on every GNOME release,
  plus a D-Bus bridge to `gud`.

### D.6 Competitor comparison table

| Project | Language | Key path | Grab? | Permission model | Portal? |
|---|---|---|---|---|---|
| **asusctl / rog-control-center** 6.3.10+ | Rust | **XDG GlobalShortcuts portal** (GUI only) | — | portal consent | ✅ `ashpd 0.13.13` |
| **asusd** (daemon) | Rust | **none** | — | — | ❌ |
| **g-helper-linux** (utajum) | C# | evdev, `MSC_SCAN` first, multiple devices | ❌ (listener) / ✅ (FnLock remapper) | `MODE="0666"` + the `input` group 🔴 | ❌ |
| **Ayuz** (Traciges) | Rust | `evdev` crate, discovery from the capability bit | ❌ | unspecified (probably the `input` group) | ❌ |
| **asus-wmi-hotkeys-driver** | ? | evdev "middle-man" daemon | UNKNOWN | UNKNOWN | ❌ |
| **`gud` (proposed)** | Rust | **portal (GUI) → D-Bus → `gud`** + an optional evdev fallback | ❌ never | root daemon, `DeviceAllow=char-input r` | ✅ |

---

## E. Three architecture candidates and the recommendation

### E.1 Comparison

| | **A) XDG GlobalShortcuts portal** | **B) GNOME custom keybinding + the `gu` CLI** | **C) An evdev reader inside `gud`** |
|---|---|---|---|
| **Where it runs** | GUI (user session) | gsd (user session) | `gud` (root, system) |
| **Code cost** | ~570 lines (the asusctl reference) + `ashpd` | **0 lines** — `gsettings` + a `gu` subcommand | ~150 lines + the `evdev`/`udev` crates |
| **Does it need user consent** | ✅ **Yes** — a GNOME Settings dialog, on the first bind | ❌ No (but the user sets it up by hand) | ❌ No |
| **Is a `.desktop` file mandatory** | ✅ **Yes** (for `Registry.Register`) | ❌ No | ❌ No |
| **While the session is closed (GDM / lock / logout)** | ❌ **No** (`SHELL_ACTION_MODE_NORMAL`) | ⚠️ Lock screen: **yes** with `enable-in-lockscreen=true`; logout: no | ✅ **Yes** (even on a TTY) |
| **While the Overview / a system modal is open** | ❌ No | ❌ No (same grab path) | ✅ Yes |
| **In a fullscreen game** | ✅ Yes (normal mode) | ✅ Yes | ✅ Yes |
| **If we move to X11** | ✅ Works | ✅ Works | ✅ Works |
| **If we move to KDE/Hyprland** | ⚠️ Present on KDE, absent on wlroots | ❌ GNOME-specific | ✅ **Everywhere** |
| **Does it clash with `asusd`** | ❌ No — asusd does not read keys (§D.2) | ❌ No | ❌ No |
| **Does it clash with `rog-control-center`** | ⚠️ **Yes, potentially:** if both ask for `XF86Launch3`, mutter rejects the second | ⚠️ Same | ❌ No (evdev allows multiple readers) |
| **Key bindability** | `XF86Launch1..4` ✅; `XF86Fn_F5` ❌ not practical (§C.4) | same + the **raw keycode `0x9c`/`0xd2`** escape hatch | **every `KEY_*`**, even `MSC_SCAN` |
| **Can `0xAE` (Fn+F5) be caught** | ❌ no (it never reaches evdev) | ❌ no | ❌ **no** — the kernel swallows it (§B.3) |
| **Can `0xC4/0xC5` (kbd light) be caught** | ❌ | ❌ | ❌ (the kernel swallows them, §B.4) |
| **Can a long press (3 s) be measured** | ✅ `Activated`+`Deactivated` | ❌ **No** — only the command runs | ✅ `value=1`/`value=0` + timestamps |
| **Security surface** | Smallest (the compositor mediates) | Smallest | ⚠️ a root process reads raw input; `EVIOCGRAB` forbidden |
| **Hardening conflict** | none | none | 🔴 `PrivateDevices=true` breaks it (§C.7) |
| **User setup** | a single switch in the GUI + consent | a terminal command / install script | automatic |

### E.2 What Fn+F5 does on this machine today — the definitive answer

**Measurement (2026-07-31 21:32):**
```
/sys/class/platform-profile/platform-profile-0/name    = asus-wmi
/sys/class/platform-profile/platform-profile-0/profile = performance
/sys/class/platform-profile/platform-profile-0/choices = quiet balanced performance

/sys/class/platform-profile/platform-profile-1/name    = SoC Power Slider
/sys/class/platform-profile/platform-profile-1/profile = performance
/sys/class/platform-profile/platform-profile-1/choices = low-power balanced performance

/sys/firmware/acpi/platform_profile         = performance     <-- NOT "custom"
/sys/firmware/acpi/platform_profile_choices = balanced performance
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 1
powerprofilesctl get                        = performance
```

**Step-by-step simulation** (code in §B.3):

1. Fn+F5 → ITE keyboard HID report `0x5A`, `data[1]=0xAE`.
2. `hid-asus`: `data[1] == ASUS_FAN_CTRL_KEY_CODE` → `asus_wmi_send_event(0xAE)`.
3. `asus_wmi_handle_event_code(0xAE)` → the `code == NOTIFY_KBD_TTP` branch.
   `fan_boost_mode_available` — **absent** on this machine (there is no `fan_boost_mode` sysfs node).
   `throttle_thermal_policy_dev` — **present** (dmesg: *"Using throttle_thermal_policy for
   platform_profile support"*). → `platform_profile_cycle()` is called.
4. `_aggregate_profiles`: both providers are `PERFORMANCE` → they agree →
   `profile = PLATFORM_PROFILE_PERFORMANCE (5)`.
5. **The `profile == CUSTOM` check is PASSED** → it does **not** return `-EINVAL`.
6. `_aggregate_choices`: `{QUIET,BALANCED,PERFORMANCE} ∩ {LOW_POWER,BALANCED,PERFORMANCE}`
   = `{BALANCED(3), PERFORMANCE(5)}`.
7. `clear_bit(MAX_POWER)`, `clear_bit(CUSTOM)` → no change.
8. `find_next_bit_wrap(aggregate, LAST=8, profile+1=6)` → 6 and 7 are empty → **wraps around** →
   the first set bit = **`BALANCED (3)`**.
9. `_store_and_notify` → `balanced` is written to both providers, `sysfs_notify` fires.
10. `hid-asus` `return -1` → **no event reaches evdev.**

**CONCLUSION — the verdict on the INFERENCE in `03-kernel-drivers.md` §15:**

| Claim (03-kernel-drivers.md) | Verdict |
|---|---|
| *"Fn+F5 can only cycle between balanced ↔ performance; it never visits `quiet`"* | ✅ **CONFIRMED** — steps 6/8 |
| *"If `profile == CUSTOM` it does `return -EINVAL`, so the key does nothing at all"* | ✅ The code is correct |
| *"The machine is in exactly this state right now (`platform_profile = custom`)"* | ❌ **REFUTED** — `performance` was measured at 2026-07-31 21:32 |
| The §15 table row: *"as long as it is `custom` it never works"* | ⚠️ **Conditional.** It works today. But it dies the **moment** the two providers diverge. |
| *"`asus-nb-wmi` does not report this code as an input event, you cannot catch it from evdev"* | ✅ **CONFIRMED** — and the reason is two-layered: `hid-asus` `return -1` **plus** `asus-wmi` `return` |

> **New finding (not in 03):** the block has **two** layers. `03-kernel-drivers.md` only saw the
> `asus-wmi` side. The `ASUS_FAN_CTRL_KEY_CODE` block inside `hid-asus`'s `asus_raw_event()`
> cuts it earlier, at the HID layer. This distinction matters:
> if the `asus_wmi` module were absent (`-ENODEV`), the event **would land in evdev as `KEY_PROG4`.**

> **Rule for `gud`:** do not try to catch Fn+F5. Instead, keep a `poll(POLLPRI)` on
> `/sys/firmware/acpi/platform_profile`
> (the same as `03-kernel-drivers.md` §9 rule 5) and treat it as a **"someone changed the profile
> from outside"** event: refresh your own state, show a toast (§E.4), re-enable the fan curve
> (`03` §9 rule 3). **From the user's point of view Fn+F5 thus appears to "work".**
> Additionally: `throttle_thermal_policy` **and** `platform-profile-N/profile` should both be watched;
> which of them delivers `POLLPRI` varies by model.

### E.3 The Linux equivalent of G-Helper's "hold M4 for 3 s → MUX recovery" shortcut

The Windows original (from `01-g-helper.md` §9.5, verbatim):
```csharp
if (name == "m4" && Control.ModifierKeys == (Keys.Control | Keys.Shift | Keys.Alt))
{
    Thread.Sleep(3000);
    if ((User32.GetAsyncKeyState(0x11) & User32.GetAsyncKeyState(0x10)
       & User32.GetAsyncKeyState(0x12) & 0x8000) != 0)     // held down for 3 s?
    {
        Program.acpi.DeviceSet(AsusACPI.GPUMux, 1, "MUX hybrid recovery");
        Process.Start("shutdown", "/r /t 1");
    }
    return;
}
```
The scenario: **in Ultimate/MUX mode, with no dGPU driver, the screen is black.** A blind key combination
puts the MUX back to hybrid and reboots.

**The critical property of this scenario on Linux: THERE IS NO SCREEN.** So:
- The portal (A) → ❌ **unusable.** With no screen, the GNOME session either never started or is
  at GDM; `SHELL_ACTION_MODE_NORMAL` is not satisfied.
- A GNOME custom keybinding (B) → ❌ unusable for the same reason.
- **An evdev reader (C) → ✅ the only working path.** `gud` runs as root, as a systemd system service,
  independent of the graphical session. Even on `multi-user.target`.

**Implementation sketch (`gud`, the `evdev` crate):**

```rust
// Recovery trigger: hold the ROG key for 3 s while Ctrl+Shift+Alt is held down.
// - ROG key: MSC_SCAN == 0x38  (DO NOT TRUST the KEY_* code, §B.4)
// - Modifiers: the KEY_LEFTCTRL/LEFTSHIFT/LEFTALT state from the MAIN keyboard (event4),
//   tracked either with EVIOCGKEY or with your own state machine.
//
// value semantics:  1 = press,  0 = release,  2 = repeat (autorepeat)
// CAUTION: the asus-nb-wmi sparse-keymap performs AUTORELEASE (autorelease=1),
//   so on the WMI node press/release arrive back to back within 1 ms -> DURATION CANNOT BE MEASURED.
//   For long presses use the ITE keyboard node (event4); the HID path produces a real
//   press/release.  [INFERENCE - physical test in §F.3]

const RECOVERY_HOLD: Duration = Duration::from_secs(3);

// 1) when triggered:
//    - write gpu_mux_mode = 1 (hybrid)
//      /sys/devices/platform/asus-nb-wmi/gpu_mux_mode
//      *** WARNING FROM 05-gpu-modlari.md: on this machine writing gpu_mux_mode has
//          NO handler in the firmware ("the write stuck but nothing happened").
//          Try /sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode
//          first; asus-armoury has a "pending_reboot" mechanism. ***
//    - systemctl reboot
```

**🔴 A warning specific to this machine.** `OKU-BENI.md` and `05-gpu-modlari.md` say that `gpu_mux_mode`
**has no write handler** ("no write handler in the firmware"). Which means the exact equivalent of
G-Helper's recovery action **may not work on this machine.**
`/sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode` exists [MEASURED] and
so does `pending_reboot` — the asus-armoury path should be tried.
**UNKNOWN:** whether an asus-armoury `gpu_mux_mode` write sticks on this firmware.

**Safer alternatives that serve the same purpose (recommendation):**
1. **Boot-time recovery** — if at boot `gud` sees `gpu_mux_mode == 0` (discrete) **and** the nvidia driver
   is not loaded / `/dev/nvidia*` is missing, it automatically switches back to hybrid after 30 s and reboots.
   Far more reliable than a blind key combination, and it needs no screen.
2. **A GRUB entry** — a permanent "GU606AX recovery" menu entry:
   `systemd.unit=rescue.target` + a oneshot that runs `gu gpu hybrid`.
3. If a key path is still wanted: **(C) evdev**, with a `multi-user.target` dependency.

### E.4 Visual feedback (toast/OSD) — the definitive answer

**`org.gnome.Shell.ShowOSD` IS CLOSED TO YOU.** `gnome-shell/js/ui/shellDBus.js`, verbatim:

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
        ...
        const { connector, label, level, max_level: maxLevel, icon: serializedIcon } = params;
        ...
    }
```
`DBusSenderChecker` (`js/misc/util.js`), verbatim:
```js
    async _isSenderAllowed(sender) {
        await this._initializedPromise;
        return [...this._allowlistMap.values()].includes(sender);
    }
```
→ **only the current owner of those three well-known names** may call it. `gud`, `gu`, the GTK4 GUI: no.

Live verification (the interface exists but is protected):
```
$ busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
.ShowOSD                method   a{sv}     -            -
.GrabAccelerator        method   suu       u            -
.GrabAccelerators       method   a(suu)    au           -
.UngrabAccelerator      method   u         b            -
.AcceleratorActivated   signal   ua{sv}    -            -
.ShellVersion           property s         "50.3"       emits-change
```

**There is no layer-shell either.** Measurement:
```
$ strings /usr/lib/libmutter-18.so* | grep -iE "zwlr_layer_shell|layer_shell|wlr_"
(cikti bos)
$ pacman -Q gtk4-layer-shell gtk-layer-shell
hata: 'gtk4-layer-shell' paketi bulunamadı
hata: 'gtk-layer-shell' paketi bulunamadı
```
→ mutter does not implement `wlr-layer-shell`; **you cannot draw your own OSD window.**

**Only one path remains: `org.freedesktop.Notifications` (libnotify).** Live [MEASURED]:
```
$ busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
      org.freedesktop.Notifications GetServerInformation
ssss "gnome-shell" "GNOME" "50.3" "1.2"

$ ... GetCapabilities
as 6 "actions" "body" "body-markup" "icon-static" "persistence" "sound"

$ ... introspect
.Notify              method susssasa{sv}i u
.CloseNotification   method u
.ActionInvoked       signal us
.ActivationToken     signal us
.NotificationClosed  signal uu
```

**A practical recipe for `gud`/the GUI:**
```
Notify(app_name, replaces_id, app_icon, summary, body, actions, hints, expire_timeout)
  app_name       = "GU606AX"
  replaces_id    = the id of the previous notification  <-- CRITICAL: prevents stacking
  app_icon       = theme icon name (e.g. "power-profile-performance-symbolic")
  summary        = "Performance"
  body           = "Plugged in · 45 W"          (G-Helper's "mode + power source" pattern)
  hints          = { "urgency": <byte 0>,      // 0 = low, does not disturb the tray
                     "transient": <bool true>, // does NOT pile up in the notification list
                     "category": <"device"> }
  expire_timeout = 1500   // GNOME does not honour this exactly; it only distinguishes short/long
```
> If you do not use `replaces_id`, pressing Fn+F5 three times piles up three notifications.
> The `transient` capability is **not listed** in `GetCapabilities`, but GNOME Shell does support
> this hint (it does not add the notification to the list). **INFERENCE** — a behavioural test is needed.
> The `notify-rust` crate (already present in asusctl's workspace: `notify-rust = "^4.18.0"`)
> exposes all of these fields.

**If you want the real GNOME OSD (the big indicator in the middle of the screen), the only path
is a GNOME Shell extension** — because an extension runs inside the gnome-shell process,
`Main.osdWindowManager.showAll(icon, label, level, maxLevel)` can be called directly and
`_senderChecker` never gets involved. The price is in §D.5.

**Recommendation:** in phases 1–3 use `libnotify` + `replaces_id` + `transient`. Put the OSD in the
"nice to have" category; consider it as an optional GNOME extension in phase 5.

### E.5 RECOMMENDATION

**Phase 1 (today, zero code): a GNOME custom keybinding + the `gu` CLI.**
`gu` is going to be a CLI anyway. Have the install script write two custom keybindings:
`XF86Launch1` → `gu ui toggle`, `XF86Launch4` → `gu aura next`.
It works instantly, no consent dialog, no dependency. The commands are ready in §F.1.
**Acceptance criterion:** pressing the ROG key runs `gu`.

**Phase 3 (together with the GUI): the portal client in the GUI.**
`ashpd 0.13` + `global_shortcuts`, with asusctl's `shortcuts.rs` as the reference.
The GUI needs a `.desktop` file and a `Registry.Register` call — both of which it will have anyway.
**Off by default**, with a switch in the settings (this is exactly what asusctl does).
This does **not replace** the custom keybinding, it sits alongside it: whichever the user prefers.
**Acceptance criterion:** with the GUI closed (tray/background), the ROG key opens the window.

**Phase 4+ (only if needed): an evdev reader inside `gud`.**
Add it if **one** of these three concrete triggers materialises:
1. **If a long press is needed** (MUX recovery, §E.3) — the portal's `Activated`/`Deactivated`
   can do it too, but not while the session is closed.
2. **If a key is needed outside the session** (recovery, TTY, GDM).
3. **If we are moving beyond GNOME** (KDE/Hyprland users).
Otherwise **do not add it** — a root process reading raw input, the systemd hardening conflict in §C.7
and the maintenance cost are not free.

**Architecture note — lines to add to the phase plan in `00-STRATEGY.md` §6:**

| Phase | Work to add | Dependency |
|---|---|---|
| **1** | The `gu ui toggle`, `gu profile cycle`, `gu aura next` subcommands + 2 custom keybindings in the install script | none |
| **1** | `gud`: `poll(POLLPRI)` on `/sys/firmware/acpi/platform_profile` **and** `throttle_thermal_policy` → a "changed from outside" event → a D-Bus signal | none |
| **2** | `gu-core`: a toast via `notify-rust` (`replaces_id` + `transient`) | `notify-rust` |
| **3** | GUI: an `ashpd` portal client, with `XF86Launch1` + `XF86Launch3` as redundant bindings, **off** by default | `ashpd 0.13`, `.desktop` |
| **3** | A GUI `.desktop` file (**mandatory** for `Registry.Register`) | — |
| **4?** | `gud`: an `evdev` crate reader, `MSC_SCAN` first, **never `EVIOCGRAB`** | `evdev 0.13`, `udev` |
| **4?** | `gud.service`: `PrivateDevices=false` + `DevicePolicy=closed` + `DeviceAllow=char-input r` | 🔴 a correction to `06-rust-stack.md` |
| **5?** | A GNOME Shell extension (the real OSD + an in-session grab) | — |

**Four rules to add to the `gu-core` contract:**

1. **Never identify a key by a single `KEY_*` code.** The same firmware code goes to different
   `KEY_*` values on the WMI and HID paths (the table in §B.4). Either use `MSC_SCAN`, or listen for both codes.
2. **Bind both `XF86Launch1` AND `XF86Launch3` as portal triggers.**
   Which path the ROG key arrives on has not been determined by a physical test on this machine (§F.3);
   binding both reduces the risk to zero. The extra cost: one more `NewShortcut`.
3. **Fn+F5 and Fn+F2/F3 cannot be caught — watch the result, not the key.**
   `poll(POLLPRI)` on `platform_profile` / `asus::kbd_backlight/brightness`.
4. **`EVIOCGRAB` is forbidden.** If a process that grabs crashes, the user is left without a keyboard.
   Make this a "no" criterion in code review.

---

## F. Commands for the user to run

### F.1 Completing the table in five minutes

`evtest` and `wev` are **NOT installed** [MEASURED]. `xkbcli` and `showkey` **are installed**.

```bash
# --- 0) Tool installation (optional) --------------------------------------
sudo pacman -S evtest              # classic, decodes /dev/input/eventN (needs root)
sudo pacman -S wev                 # Wayland side: shows the keysym that REACHES the compositor
sudo pacman -S libinput            # "libinput debug-events" (needs root)
# Alternative, WITHOUT INSTALLING ANYTHING:
#   raw reading with python3 (F.1.3 below) - root only
#   xkbcli interactive-wayland      - ALREADY INSTALLED, the best for the compositor side

# --- 1) Device inventory (no root needed) ---------------------------------
cat /proc/bus/input/devices
ls -l /dev/input/by-path/ /dev/input/by-id/
udevadm info -q all -n /dev/input/event11    # Asus WMI hotkeys
udevadm info -q all -n /dev/input/event4     # ITE keyboard

# --- 2) WHAT REACHES the compositor (NO root needed, the most valuable test) ---
xkbcli interactive-wayland
#   It prints in this form:  keysym [ XF86Launch1 ], keycode 156
#   Now press in turn:  ROG key | Fn+F4 | Fn+F5 | Fn+F2 | Fn+F3 | Fn+Esc | Fn+F10
#   A key that prints NOTHING = it does NOT REACH the compositor (the kernel swallowed it)
#   Exit: Esc  (or Ctrl+C)

# --- 3) WHAT ARRIVES at the kernel + MSC_SCAN (root REQUIRED) -------------
sudo evtest /dev/input/event11        # the WMI node
sudo evtest /dev/input/event4         # the ITE keyboard
#   The lines you care about:
#     Event: ... type 4 (EV_MSC), code 4 (MSC_SCAN), value 38      <-- THE FIRMWARE CODE
#     Event: ... type 1 (EV_KEY), code 148 (KEY_PROG1), value 1
#   If you do not have evtest, with nothing installed (KEY events only, MSC_SCAN included):
sudo python3 - <<'PY'
import struct, select, os
FMT="llHHi"; SZ=struct.calcsize(FMT)
paths=["/dev/input/event4","/dev/input/event11"]
fds={os.open(p,os.O_RDONLY):p for p in paths}
names={1:"EV_KEY",4:"EV_MSC"}
print("Tuslara bas, Ctrl+C ile cik.")
try:
    while True:
        r,_,_=select.select(fds,[],[])
        for fd in r:
            d=os.read(fd,SZ)
            s,us,t,c,v=struct.unpack(FMT,d)
            if t in (1,4):
                tag="MSC_SCAN" if (t==4 and c==4) else f"code={c}"
                print(f"{fds[fd]:22s} {names[t]:6s} {tag:12s} value={v} (0x{v:x})")
except KeyboardInterrupt: pass
PY

# --- 4) Kernel warnings about unmapped codes ------------------------------
sudo dmesg -w | grep -i "unknown key\|unmapped\|asus"
#   Leave it open in a separate terminal, then press the keys.
#   "asus_wmi: Unknown key code 0xNN"  -> an unmapped WMI code
#   "asus 0003:0B05:19B6.0001: Unmapped Asus vendor usagepage code 0xNN" -> an unmapped HID usage

# --- 5) Portal and GNOME state (no root needed) ---------------------------
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
       org.freedesktop.portal.GlobalShortcuts
gsettings get org.gnome.settings-daemon.plugins.media-keys custom-keybindings
gsettings get org.gnome.settings-daemon.global-shortcuts applications
xkbcli compile-keymap --layout tr | grep -E "XF86Launch|XF86Fn_"

# --- 6) Does Fn+F5 really cycle the profile (physical test) ---------------
#   Terminal 1:
watch -n0.3 'echo -n "toplu: "; cat /sys/firmware/acpi/platform_profile; \
             echo -n "asus : "; cat /sys/class/platform-profile/platform-profile-0/profile; \
             echo -n "soc  : "; cat /sys/class/platform-profile/platform-profile-1/profile; \
             echo -n "ttp  : "; cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy'
#   Terminal 2 / keyboard: press Fn+F5.
#   EXPECTED: performance -> balanced -> performance -> ...  (quiet NEVER APPEARS)
#   IF NOTHING CHANGES: either the code is not 0xAE (it could be 0xB0!), or the HID path is not intercepting.
```

### F.2 Two extra experiments that can be done without meddling

```bash
# --- A) Binding the ROG key with a GNOME custom keybinding (REVERSIBLE) ---
#   First back up the current state:
gsettings get org.gnome.settings-daemon.plugins.media-keys custom-keybindings

K=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/gu-rog/
gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "['$K']"
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K name    'GU: ROG tusu'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K command \
    'notify-send -u low -h string:x-canonical-private-synchronous:gu "GU606AX" "ROG tusu calisti"'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Launch1'
#   Press the ROG key. If no notification arrives, try the second candidate:
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Launch3'
#   If that fails too, try the RAW KEYCODE escape hatch (mutter supports it, §C.4):
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding '0x9c'   # KEY_PROG1
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding '0xd2'   # KEY_PROG3
#   And whether XF86Fn_F5 REALLY can be bound (mutter uses xkb_keysym_from_name):
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Fn_F5'
#   Watch the gsd log on every attempt:
journalctl --user -f -t gsd-media-keys
#     "Failed to grab accelerator for keybinding custom0" -> mutter rejected it

#   ROLLBACK:
gsettings reset org.gnome.settings-daemon.plugins.media-keys custom-keybindings
dconf reset -f /org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/gu-rog/

# --- B) Does the Aura firmware support M-key remapping (READ-ONLY PROBE) --
#   g-helper-linux's MKeyControl (§D.3):
#     probe = SetFeature [0x5D, 0x9F, 0x02, 0x00] -> GetFeature
#   IT INVOLVES A WRITE (SetFeature). NOT RUN in this research.
#   If the user wants to try it, READ 04-aura-hid-protocol.md FIRST; a wrong packet
#   can leave the keyboard temporarily deaf. /dev/hidraw3, root required.
```

### F.3 **Questions that can only be answered by pressing a physical key**

This document derived a great deal from source code, but the following **definitely** require key presses.
In order, most valuable first:

| # | Question | How to measure | Why it matters |
|---|---|---|---|
| **1** | **Which device does the ROG key come from, and with which code?** WMI (`event11`, `KEY_PROG3`), HID (`event4`, `KEY_PROG1`), or **both**? | F.1 step 3 + step 2 | Determines the portal trigger (`XF86Launch1` vs `XF86Launch3`). Right now **binding both** is recommended because it is unknown. |
| **2** | **Is `0xB0` a physical key or a wake notification?** | Leave `sudo dmesg -w \| grep -i unknown` open; wait 5 min **without pressing any key** → if it recurs, it is a notification. Then press every key one by one → if one produces 0xB0, it is a key. Also do a suspend/resume. | If there is an unmapped key, it can be rescued with `hwdb` (§B.5) and becomes a second shortcut for `gud`. |
| **3** | **Does Fn+F5 really cycle `performance ↔ balanced`?** | F.1 step 6 | Confirms or refutes the §E.2 simulation. If nothing changes, Fn+F5's code is not 0xAE. |
| **4** | **Do Fn+F2/F3 really never reach the compositor?** | Press them with `xkbcli interactive-wayland` open — nothing should be printed; but `/sys/class/leds/asus::kbd_backlight/brightness` should change | Confirms the "the kernel swallows it" claim in §B.4. Settles the real cause of asusctl #763. |
| **5** | **Does the Fn+F4 (Aura) key exist, and which code does it produce?** (`0xB3` → WMI `KEY_PROG4` / HID `KEY_PROG3`) | F.1 step 3 | The second shortcut candidate. The GU606AX's physical key layout appears **nowhere** in the documentation. |
| **6** | **Does the portal shortcut work in a fullscreen game?** | Bind it with F.2-A, open a game fullscreen, press it | Confirms the §C.4 `SHELL_ACTION_MODE_NORMAL` reading. Mandatory for G-Helper parity. |
| **7** | **What does the portal consent dialog look like, and how does it display a raw keycode (`0x9c`) trigger?** | Once the portal client is written in phase 3 | A UX decision: can raw keycodes be used. |
| **8** | **Can a long press be measured on the ROG key?** (the WMI node does `autorelease=1`, the HID node should give a real press/release) | Hold the ROG key for 3 s under `sudo evtest /dev/input/event4` → look at the interval between `value=1` and `value=0` | The feasibility of the MUX recovery shortcut (§E.3). |
| **9** | **Is `XF86Fn_F5` really grabbed as a custom keybinding?** | The last line of F.2-A + `journalctl --user -f -t gsd-media-keys` | Settles the practical consequence of the mutter/GDK divergence (§C.4). Even if the key never arrives, knowing the mechanism is valuable. |
| **10** | **Can `gpu_mux_mode` be written through asus-armoury?** | (needs no key, but does need root) `echo 1 \| sudo tee /sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode/current_value` then read `pending_reboot` | Whether the §E.3 recovery shortcut would actually do anything. |

**What was not done in this research (per the safety boundary):** no device was captured with `EVIOCGRAB`,
no `hwdb`/`udev` files were modified, no package was installed, nothing was written anywhere with `sudo`,
no setting was changed with `gsettings`, and neither `ShowOSD` nor `Notify` was called.
All measurements were read-only.

---

## Sources — §C, §D, §E

**Portal / specification**
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> (11150 B, 2026-07-31)
- <https://specifications.freedesktop.org/shortcuts/latest/> — the XDG shortcuts spec (trigger grammar)
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html> — `Register()` rules
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/src/globalshortcuts.c> (38644 B)
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/work_items/47> — "Implement global shortcuts (#47)"
- <https://release.gnome.org/48/developers/> — the GNOME 48 global shortcuts announcement
- <https://github.com/aaddrick/claude-desktop-debian/blob/main/docs/learnings/wayland-global-shortcuts-portal.md> — `Registry.Register` + the `.desktop` requirement, GNOME/KDE differences
- <https://github.com/electron/electron/issues/51875> — "globalShortcut on Wayland never calls the host `Registry.Register` portal handshake, so `register()` fails on xdg-desktop-portal ≥ 1.20 (GNOME 50)"

**GNOME / mutter**
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/src/shell-action-modes.h>
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/shellDBus.js> — `ShowOSD` + the `DBusSenderChecker` allow-list
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/misc/util.js> — `DBusSenderChecker._isSenderAllowed`
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/osdWindow.js> — `HIDE_TIMEOUT = 1500`
- <https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/core/meta-accel-parse.c> (12102 B) — `is_keycode`, `xkb_keysym_from_name`, the XF86 prefix fallback

**asusctl**
- <https://github.com/opengamingcollective/asusctl> — the **new main repository** (tags 6.3.10, 6.3.11)
- `rog-control-center/src/shortcuts.rs` (576 lines) — the portal reference implementation
- `CHANGELOG.md` 6.3.10: *"Add support for XDG shortcuts: Thanks @voidvore"*
- <https://gitlab.com/asus-linux/asusctl> — an **archive**, HEAD 6.3.8, commit `321b111` with the migration note
- <https://gitlab.com/asus-linux/asusctl/-/issues/763> — the XF86KbdBrightnessUp/Down regression (6.3.7), commit `9cbf643b`

**Competitors**
- <https://github.com/utajum/g-helper-linux> — `src/Platform/Linux/Asus/LinuxAsusWmi.cs`, `src/Input/MKeyControl.cs`, `src/Input/FnLockRemapper.cs`, `install/90-ghelper.rules`
- <https://github.com/Traciges/Ayuz> — `src/services/fan_hotkey.rs`, `src/services/evdev_runner.rs`, `Cargo.toml`
- <https://github.com/asus-linux-drivers/asus-wmi-hotkeys-driver> — an evdev "middle-man" daemon (README 404, could not be reviewed)
- <https://github.com/mechakotik/rog-daemon> — not reviewed
- <https://issues.chromium.org/issues/404298968> — "GlobalShortcutsPortal feature is misbehaving on Gnome 48" (**content unavailable**, login wall)

**Local measurement tools/files**
- `/proc/bus/input/devices`, `udevadm info`, `getfacl`, `busctl --user`, `gsettings`
- `xkbcli compile-keymap --layout tr` (libxkbcommon), `/usr/share/X11/xkb/{keycodes/evdev,symbols/inet}`
- `/usr/include/X11/XF86keysym.h`, `/usr/include/linux/input-event-codes.h`
- `strings` over: `/usr/bin/asusd`, `/usr/bin/asusctl`, `/usr/bin/asusd-user`, `/usr/bin/supergfxd`, `/usr/lib/gsd-media-keys`, `/usr/lib/xdg-desktop-portal`, `/usr/lib/libmutter-18.so`
- `/usr/lib/systemd/system/asusd.service`, `/usr/lib/udev/rules.d/99-asusd.rules`

---

## Appendix: corrections this document brings to the other documents in the corpus

| Document | Line/section | Correction |
|---|---|---|
| `03-kernel-drivers.md` | the §15 table row | "Fn+F5 never works as long as it is `custom`" → **conditional**; on 2026-07-31 `platform_profile = performance`, so the key should be cycling `performance↔balanced` |
| `03-kernel-drivers.md` | §1 conclusion, §10 open question 1 | The block is **two-layered**: `hid-asus` `asus_raw_event()` **plus** `asus-wmi` `handle_event_code()`. 03 only saw the second one |
| `02-asusctl-rog.md` | general | asusctl **moved to GitHub/OpenGamingCollective**; the GitLab repository is an archive (HEAD 6.3.8) |
| `02-asusctl-rog.md` | §3.10 changelog | 6.3.10 "XDG shortcuts" = `rog-control-center/src/shortcuts.rs`, **GUI only**, `PREFERRED_TRIGGER = "XF86Launch3"`, **off** by default |
| `06-rust-stack.md` | the systemd hardening section | 🔴 `PrivateDevices=true` kills an evdev reader **silently**. The `DevicePolicy=closed` + `DeviceAllow=char-input r` pattern must be added |
| `00-STRATEGY.md` | §6 phase plan | Key work appears in no phase → the §E.5 table must be added |
| `01-g-helper.md` | §9.5 M4 recovery | The Linux equivalent **cannot be done with the portal** (no session when there is no screen); use evdev or boot-time automatic recovery |
| `04-aura-hid-protocol.md` | general | 🟢 The `0x9F` sub-command = **M-key firmware remapping**. Absent from the corpus, needs research (§D.3) |
| `05-gpu-modlari.md` | MUX write | The `gpu_mux_mode` platform node has no write handler → for recovery, the `asus-armoury` + `pending_reboot` path should be tried |
| `01-donanim-gercekleri.md` | general | The ITE keyboard's `by-id` link is **not** `-event-kbd` but `-event-mouse`; discover by name/capability rather than by index |
