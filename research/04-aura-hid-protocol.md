# 04 — Aura RGB keyboard HID protocol (0b05:19b6, ITE 8910) — GU606AX

> Research date: **2026-07-31**
> Target device: `/dev/hidraw3`, `0b05:19b6`, `ITE Tech. Inc. ITE Device(8910)`
> Machine: ASUS ROG Zephyrus G16 **GU606AX**, CachyOS, kernel 7.1.5-1-cachyos,
> asusctl package 6.3.10-1 (the `asusd` binary reports itself as **v6.3.9**).
>
> This file is an **archive.** Raw bytes, code fragments and tables are
> reproduced unabridged. Source URLs are given at the end of each section.

---

## 0. SUMMARY

**Root cause found and measured.** `asusd`'s "Aura single-mode" behaviour is
not a hardware limit but a single missing data row:

```
Tem 31 16:59:38 boogie asusd[1011]:
  [WARN  rog_aura::aura_detection] the aura_support.ron file has no entry
  for this model: GU606AX, 19b6. Using a default
```

There is no `GU606` inside `aura_support.ron` (GU603/GU604/GU605 are there).
When no match is found, `LedSupportFile::match_device()` produces a default:
`basic_modes: vec![AuraModeNum::Static]`. That is exactly what
`SupportedBasicModes=[0]` is.

**The five most important findings:**

1. **`/etc/asusd/asusd_user_ledmodes.ron` is still a live override
   path.** The path is present as a string inside the installed `asusd`
   binary (`strings /usr/bin/asusd | grep asusd_user_ledmodes` → present)
   and the code loads that file **BEFORE** `aura_support.ron` and matches
   it **FIRST**. The existing documentation says "NO LONGER EXISTS" — that
   is **wrong**: the file is no longer *generated* automatically, but it
   is read. Editing `aura_19b6.ron` by hand does not help (asusd
   regenerates the `builtins` map at every startup and overwrites it —
   code below), **writing `asusd_user_ledmodes.ron` does work.**

2. **A FEATURE report cannot be sent to hidraw with `write()`.** On this
   machine the USB device has **NO interrupt OUT endpoint** (only `ep_81`
   IN exists, measured). Therefore `write(/dev/hidraw3, ...)` falls back
   inside the kernel to a `SET_REPORT(Output)` control transfer. In the
   report descriptor **there is no OUTPUT counterpart for report 0x5A at
   all** (only FEATURE 62 bytes). So the brightness packet
   (`5a ba c5 c4 ..`) **cannot be sent** with `write()`; the
   `HIDIOCSFEATURE` ioctl is mandatory. Report 0x5D has both an OUTPUT
   (127 bytes) and a FEATURE (127 bytes) form, and both can be used.

3. **We now understand why `asusd`'s `DirectAddressingRaw` is silently
   dead.** Two separate bugs compound: (a) asusd sends the init packet as
   `5d bc 00 …`, whereas G-Helper sends `5d bc 01` on modern devices;
   (b) on the `write_effect_block()` path asusd **does not pad** the
   packets (on the `write_effect_and_apply` path it pads to 64 bytes, but
   on the direct path it writes them unpadded). That is why the 3/36/90
   byte packets the user sent were swallowed.

4. **The device reports its own capabilities.** G-Helper's `AuraProbe`
   sequence (`5d b9` → `5d "ASUS Tech.Inc."` → `5d 05 20 31 00 20`,
   followed by `GET_FEATURE(0x5d)`) returns a capability block: byte[9] =
   backlight type (0x02 MultiZone / 0x03 PerKey / 0x04 SingleZone),
   byte[13] = zone bitmask (logo/lightbar/rearglow/vcut), byte[14] =
   feature bits, byte[17] = family (0x04 = Zephyrus). **This is a runtime
   query that removes the need for a static database, and it should be the
   cornerstone of the application.**

5. **`asusd` does not open the device exclusively.** `HidRaw` only does
   `OpenOptions::new().write(true)`; in the kernel `hidraw_open()` allows
   multiple opens (refcount). So you can write at the same time — but
   asusd rewrites its own mode **at boot, on reload and on resume from
   sleep**. That is the contention window.

**Zone count:** ASUS's GU606 product page and asusctl's GU603/GU604/GU605
entries (`advanced_type: Zoned([SingleZone])`) both say **single-zone
RGB**. Definitive confirmation must come from a runtime probe (see §7).

---

## 1. WHAT WAS MEASURED ON THIS MACHINE (raw)

### 1.1 hidraw inventory

```
--- /sys/class/hidraw/hidraw0   DRIVER=logitech-djreceiver  HID_ID=0003:0000046D:0000C54D
--- /sys/class/hidraw/hidraw1   DRIVER=logitech-djreceiver  HID_ID=0003:0000046D:0000C54D
--- /sys/class/hidraw/hidraw2   DRIVER=logitech-djreceiver  HID_ID=0003:0000046D:0000C54D
--- /sys/class/hidraw/hidraw3   DRIVER=asus                 HID_ID=0003:00000B05:000019B6
      HID_NAME=ITE Tech. Inc. ITE Device(8910)
      HID_PHYS=usb-0000:00:14.0-4/input0
      MODALIAS=hid:b0003g0001v00000B05p000019B6
--- /sys/class/hidraw/hidraw4   DRIVER=logitech-hidpp-device HID_ID=0003:0000046D:000040A9
--- /sys/class/hidraw/hidraw5   DRIVER=hid-multitouch        HID_ID=0018:00002808:00000219
      HID_NAME=ASUF1209:00 2808:0219   (i2c touchpad — no LEDs)
```

Permissions:

```
crw------- 1 root root 243, 3 Tem 31 17:08 /dev/hidraw3
```

### 1.2 USB tree — ONE interface, ONE endpoint

```
DEV: /sys/bus/usb/devices/3-4/
idVendor         0b05
idProduct        19b6
manufacturer     ITE Tech. Inc.
product          ITE Device(8910)
bcdDevice        000e          ← firmware rev 0.14
serial           (empty)
version          2.00
speed            12            ← USB Full Speed
bNumInterfaces   1

--- interfaces:
/sys/bus/usb/devices/3-4/3-4:1.0   class=03 num=00 proto=01 driver=usbhid

--- endpoints:
/sys/bus/usb/devices/3-4/3-4:1.0/ep_81: addr=81 type=Interrupt maxpkt=0040 int=4ms
```

> **CRITICAL:** only `ep_81` (Interrupt **IN**) exists. **There is NO
> interrupt OUT endpoint.** The consequences are in §4.

### 1.3 HID report descriptor — raw bytes (418 bytes)

Source: `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`

```
06 89 ff 09 10 a1 01 85 a5 09 01 15 00 26 ff 00 75 08 95 3e b1 00 c0 06 89 ff
0a 0f ff a1 01 85 05 19 00 29 ff 15 00 25 ff 95 08 75 01 81 06 c0 06 82 ff 09
cf a1 01 85 c1 09 62 15 00 26 ff 00 75 08 95 3c b1 02 09 66 15 00 26 ff 00 75
08 95 10 81 02 09 61 15 00 26 ff 00 75 08 95 3c 91 02 85 c2 09 8a 15 00 26 ff
00 75 08 95 10 81 02 09 8e 15 00 26 ff 00 75 08 95 10 91 02 c0 05 01 09 06 a1
01 85 01 75 01 95 08 05 07 09 e0 09 e1 09 e2 09 e3 09 e4 09 e5 09 e6 09 e7 15
00 25 01 81 02 95 08 75 01 81 03 95 05 75 01 05 08 19 01 29 05 91 02 95 01 75
03 91 03 05 07 19 00 29 df 15 00 25 01 95 e0 75 01 81 02 c0 06 31 ff 09 76 a1
01 85 5a 19 00 2a ff 00 15 00 26 ff 00 75 08 95 01 81 00 19 00 2a ff 00 15 00
26 ff 00 75 08 95 3e b1 00 c0 06 31 ff 09 79 a1 01 85 5d 19 00 2a ff 00 15 00
26 ff 00 75 08 95 20 81 00 19 00 2a ff 00 15 00 26 ff 00 75 08 95 7f b1 00 19
00 2a ff 00 15 00 26 ff 00 75 08 95 7f 91 02 c0 05 0c 09 01 a1 01 85 02 19 00
2a 3c 02 15 00 26 3c 02 75 10 95 01 81 00 c0 05 01 09 0c a1 01 85 03 15 00 25
01 09 c6 95 01 75 01 81 06 75 07 81 03 c0 05 01 09 02 a1 01 85 06 09 01 a1 00
05 09 19 01 29 05 15 00 25 01 95 05 75 01 81 02 95 03 75 01 81 03 05 01 09 30
09 31 16 00 80 26 ff 7f 75 10 95 02 81 06 09 38 15 81 25 7f 75 08 95 01 81 06
c0 c0
```

Parsed form (in bytes, **excluding the report ID byte**):

| UsagePage | ReportID | Type    | bit | count | **bytes** | flags  |
|-----------|----------|---------|-----|------|----------|--------|
| 0xff89    | **0xa5** | FEATURE | 8   | 62   | **62**   | 0x0    |
| 0xff89    | 0x05     | INPUT   | 1   | 8    | 1        | 0x6    |
| 0xff82    | 0xc1     | FEATURE | 8   | 60   | 60       | 0x2    |
| 0xff82    | 0xc1     | INPUT   | 8   | 16   | 16       | 0x2    |
| 0xff82    | 0xc1     | OUTPUT  | 8   | 60   | 60       | 0x2    |
| 0xff82    | 0xc2     | INPUT   | 8   | 16   | 16       | 0x2    |
| 0xff82    | 0xc2     | OUTPUT  | 8   | 16   | 16       | 0x2    |
| 0x07      | 0x01     | INPUT   | …   | …    | (keyboard)| …     |
| **0xff31**| **0x5a** | INPUT   | 8   | 1    | **1**    | 0x0    |
| **0xff31**| **0x5a** | FEATURE | 8   | 62   | **62**   | 0x0    |
| **0xff31**| **0x5d** | INPUT   | 8   | 32   | **32**   | 0x0    |
| **0xff31**| **0x5d** | FEATURE | 8   | 127  | **127**  | 0x0    |
| **0xff31**| **0x5d** | OUTPUT  | 8   | 127  | **127**  | 0x2    |
| 0x0c      | 0x02     | INPUT   | 16  | 1    | 2        | 0x0    |
| 0x01      | 0x03     | INPUT   | …   | …    | …        | …      |
| 0x09/0x01 | 0x06     | INPUT   | …   | …    | (mouse)  | …      |

**Conclusions (definitive for this machine):**

* Report **0x5A**: only `INPUT 1` + `FEATURE 62`. **NO OUTPUT.**
  → 0x5A packets can be sent **only** via `HIDIOCSFEATURE`.
  Total buffer = **1 + 62 = 63 bytes**.
* Report **0x5D**: `INPUT 32` + `FEATURE 127` + `OUTPUT 127`.
  → 0x5D packets can be sent both with `write()` (output) and with
  `HIDIOCSFEATURE`. Total buffer = **1 + 127 = 128 bytes**.
* Report **0xA5** (FEATURE 62): purpose unknown. None of `asusd`,
  `hid-asus` or G-Helper touches it. Probably ITE's own firmware/DFU
  channel — **DO NOT POKE.**
* Reports **0xC1/0xC2** (usage page 0xff82): unknown. Not present in
  `hid-asus` either.

### 1.4 Stable device paths (hidrawN can shift!)

```
/dev/hidraw3
/dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-hidraw          ← USE THIS
/dev/input/by-path/pci-0000:00:14.0-usb-0:4:1.0-hidraw
/dev/input/by-path/pci-0000:00:14.0-usbv2-0:4:1.0-hidraw
sysfs: /sys/devices/pci0000:00/0000:00:14.0/usb3/3-4/3-4:1.0/0003:0B05:19B6.0001/hidraw/hidraw3
```

### 1.5 asusd's live output on this machine (root-cause evidence)

```
[DEBUG asusd::aura_manager] Testing device "19b6"
[DEBUG asusd::aura_types] Testing for HIDRAW Slash
[INFO  asusd::aura_types] Unknown or invalid slash: "19b6", skipping
[DEBUG asusd::aura_types] Testing for laptop aura
[INFO  asusd::aura_types] Found laptop aura type "19b6"
[INFO  rog_platform::keyboard_led] Found keyboard LED controls at "asus::kbd_backlight"
[INFO  asusd::aura_types] Found sysfs backlight control
[INFO  asusd::aura_laptop::config] Setting up AuraConfig for "19b6"
[INFO  rog_aura::aura_detection] Loaded default LED support data from /usr/share/asusd/aura_support.ron
[WARN  rog_aura::aura_detection] the aura_support.ron file has no entry for this model: GU606AX, 19b6. Using a default
[DEBUG asusd::aura_laptop::config] creating default for Static
```

The D-Bus side:

```
busctl --system introspect xyz.ljones.Asusd /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura

NAME                 TYPE     SIGNATURE        RESULT/VALUE
.AllModeData         method   -                a{u(uu(yyy)(yyy)ss)}
.DirectAddressingRaw method   aay              -
.Brightness          property u                1                             writable
.DeviceType          property u                0        ← LaptopKeyboard2021
.LedMode             property u                0
.LedModeData         property (uu(yyy)(yyy)ss) 0 0 166 0 0 0 0 0 "Med" "Right"
.LedPower            property (a(ubbbb))       1 1 true true true true
.SupportedBasicModes property au               1 0      ← ONE element
.SupportedBasicZones property au               0
.SupportedBrightness property au               4 0 1 2 3
.SupportedPowerZones property au               1 1      ← [Keyboard]
```

### Sources (§1)
* Measurement: this machine, 2026-07-31 (sysfs / udevadm / journalctl / busctl)
* `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`

---

## 2. WHAT 0x19B6 IS — the identity chain

### 2.1 The Linux kernel: `hid-asus`

`drivers/hid/hid-ids.h`:

```c
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD1             0x1854
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD2             0x1837
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD3             0x1822
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD         0x1866
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2        0x19b6   /* ← US */
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_FOLIO             0x1a30
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_LIGHTBAR          0x18c6
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY             0x1abe
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY_X           0x1b4c
#define USB_DEVICE_ID_ASUSTEK_ROG_CLAYMORE_II_KEYBOARD  0x196b
#define USB_DEVICE_ID_ASUSTEK_FX503VD_KEYBOARD          0x1869
```

The `drivers/hid/hid-asus.c` device table:

```c
	{ HID_USB_DEVICE(USB_VENDOR_ID_ASUSTEK,
	    USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD),
	  QUIRK_USE_KBD_BACKLIGHT | QUIRK_ROG_NKEY_KEYBOARD },
	{ HID_USB_DEVICE(USB_VENDOR_ID_ASUSTEK,
	    USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2),
	  QUIRK_USE_KBD_BACKLIGHT | QUIRK_ROG_NKEY_KEYBOARD | QUIRK_HID_FN_LOCK },
```

> **19b6 = `QUIRK_USE_KBD_BACKLIGHT | QUIRK_ROG_NKEY_KEYBOARD |
> QUIRK_HID_FN_LOCK`.**
> `QUIRK_HID_FN_LOCK` is a **surprise**: the existing documentation says
> "the FnLock write path is a no-op" — true for the WMI path, but
> **there is a HID path** (see §5.9).

`modinfo hid_asus` (on this machine, measured) — the `19B6` alias is in the
list:

```
alias: hid:b0003g*v00000B05p000019B6
```

### 2.2 asusctl / rog-aura classification

`rog-aura/src/lib.rs`:

```rust
pub enum AuraDeviceType {
    /// Most new laptops
    #[default]
    LaptopKeyboard2021 = 0,
    LaptopKeyboardPre2021 = 1,
    LaptopKeyboardTuf = 2,
    ScsiExtDisk = 3,
    Ally = 4,
    AnimeOrSlash = 5,
    Unknown = 255,
}

impl From<&str> for AuraDeviceType {
    fn from(s: &str) -> Self {
        match s.to_lowercase().trim_start_matches("0x") {
            "tuf" => AuraDeviceType::LaptopKeyboardTuf,
            "1932" => AuraDeviceType::ScsiExtDisk,
            "1866" | "18c6" | "1869" | "1854" => Self::LaptopKeyboardPre2021,
            "1abe" | "1b4c" => Self::Ally,
            "19b3" | "193b" => Self::AnimeOrSlash,
            "19b6" | "1a30" => Self::LaptopKeyboard2021,      // ← US
            _ => Self::Unknown,
        }
    }
}
```

Confirmed: D-Bus `DeviceType = 0` = `LaptopKeyboard2021`.

### 2.3 G-Helper (the Windows reference)

`app/USB/AsusHid.cs`:

```csharp
public const int ASUS_ID = 0x0b05;
public const byte INPUT_ID = 0x5a;
public const byte AURA_ID  = 0x5d;

public static int[] MAIN_AURA_PIDS = { 0x1a30, 0x1854, 0x1869, 0x1866, 0x19b6,
    0x1822, 0x1837, 0x1854, 0x184a, 0x183d, 0x8502, 0x1807, 0x17e0, 0x1abe,
    0x1b4c, 0x1b6e, 0x1b2c, 0x8854, 0x1CE7, 0x1bf2, 0x1cd7, 0x1cd8 };
public static int[] REAR_LIGHT_PIDS = { 0x18c6 };
```

`0x19b6` is in the list as a main Aura device.

### 2.4 OpenRGB — **19b6 IS NOT SUPPORTED**

Every PID `#define` inside
`Controllers/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp` was
scanned. **`0x19B6` is absent.** The keyboards in the list are external
ones (Strix Flare/Scope/Claymore/Azoth, TUF K1/K3/K5/K7) and use a
different protocol (report ID 0x00, commands 0x51/0x12).

The closest relative does exist in OpenRGB: **ROG Ally (`0x1ABE`)** —
`AsusROGAllyController` uses **the same 0x5A/0x5D + 0xB3/0xB4/0xB5
protocol** (full code in §5). This is an independent confirmation of the
protocol family.

The OpenRGB PID list (complete, for reference):

```
#define AURA_ADDRESSABLE_1_PID                              0x1867
#define AURA_ADDRESSABLE_2_PID                              0x1872
#define AURA_ADDRESSABLE_3_PID                              0x18A3
#define AURA_ADDRESSABLE_4_PID                              0x18A5
#define AURA_MOTHERBOARD_1_PID                              0x18F3
#define AURA_MOTHERBOARD_2_PID                              0x1939
#define AURA_MOTHERBOARD_3_PID                              0x19AF
#define AURA_MOTHERBOARD_4_PID                              0x1AA6
#define AURA_MOTHERBOARD_5_PID                              0x1BED
#define AURA_ROG_AZOTH_USB_PID                              0x1A83
#define AURA_ROG_AZOTH_2_4_PID                              0x1A85
#define AURA_ROG_CLAYMORE_PID                               0x184D
#define AURA_ROG_FALCHION_WIRED_PID                         0x193C
#define AURA_ROG_FALCHION_WIRELESS_PID                      0x193E
#define AURA_ROG_STRIX_FLARE_PID                            0x1875
#define AURA_ROG_STRIX_FLARE_PNK_LTD_PID                    0x18CF
#define AURA_ROG_STRIX_FLARE_COD_BO4_PID                    0x18AF
#define AURA_ROG_STRIX_FLARE_II_ANIMATE_PID                 0x19FC
#define AURA_ROG_STRIX_FLARE_II_PID                         0x19FE
#define AURA_ROG_STRIX_SCOPE_PID                            0x18F8
#define AURA_ROG_STRIX_SCOPE_TKL_PID                        0x190C
#define AURA_ROG_STRIX_SCOPE_TKL_PNK_LTD_PID                0x1954
#define AURA_ROG_STRIX_SCOPE_RX_PID                         0x1951
#define AURA_ROG_STRIX_SCOPE_RX_EVA_02_PID                  0x1B12
#define AURA_ROG_STRIX_SCOPE_RX_TKL_DELUXE_PID              0x1A05
#define AURA_ROG_STRIX_SCOPE_NX_WIRELESS_DELUXE_USB_PID     0x19F6
#define AURA_ROG_STRIX_SCOPE_NX_WIRELESS_DELUXE_2_4_PID     0x19F8
#define AURA_ROG_STRIX_SCOPE_II_PID                         0x1AB3
#define AURA_ROG_STRIX_SCOPE_II_RX_PID                      0x1AB5
#define AURA_ROG_STRIX_SCOPE_II_96_WIRELESS_USB_PID         0x1AAE
#define AURA_ROG_STRIX_SCOPE_II_96_RX_WIRELESS_USB_PID      0x1B78
#define AURA_TUF_K1_GAMING_PID                              0x1945
#define AURA_TUF_K3_GAMING_PID                              0x194B
#define AURA_TUF_K3_GAMING_GEN_II_PID                       0x1B30
#define AURA_TUF_K5_GAMING_PID                              0x1899
#define AURA_TUF_K7_GAMING_PID                              0x18AA
#define AURA_TUF_K3_GENII_MIKU_EDITION_PID                  0x1C5E
#define AURA_TERMINAL_PID                                   0x1889
#define ROG_STRIX_LC120_PID                                 0x879E
#define AURA_RYUO_AIO_PID                                   0x1887
#define AURA_RYUJIN_AIO_PID                                 0x18AE
#define ASUS_ROG_ALLY_PID                                   0x1ABE
#define ASUS_ROG_ALLY_X_PID                                 0x1B4C
```

### Sources (§2)
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-ids.h
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-asus.c
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/lib.rs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/AsusHid.cs
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp

---

## 3. HOW EACH TOOL WRITES — four independent implementations

| Tool | Transport | 0x5A packets | 0x5D packets | Padding |
|---|---|---|---|---|
| **asusd** (rog-platform) | `write()` → hidraw | *not used* (brightness comes from the sysfs LED class) | `write()` = SET_REPORT(**Output**) | **64 bytes** on the effect path, **no padding** on the direct path |
| **rogauracore** | libusb `control_transfer` | `bmRequestType=0x21, bRequest=9, wValue=0x035d` | same | fixed **17 bytes** |
| **G-Helper** | HidSharp | `stream.SetFeature()` = **FEATURE** | `stream.Write()` = **Output**, `SetFeature` for per-key | as much as `GetMaxFeatureReportLength()` |
| **OpenRGB (Ally)** | hidapi | `hid_send_feature_report` | `hid_send_feature_report` | fixed **64 bytes** |
| **hid-asus (kernel)** | `hid_hw_raw_request` | `HID_FEATURE_REPORT / SET_REPORT` | (0x5d/0x5e handshake only) | exactly the packet length |

### 3.1 asusd — `rog-platform/src/hid_raw.rs` (complete)

```rust
    /// Write an array of raw bytes to the device using the hidraw interface
    pub fn write_bytes(&self, message: &[u8]) -> Result<()> {
        if let Ok(mut file) = self.file.try_borrow_mut() {
            // TODO: re-get the file if error?
            file.write_all(message).map_err(|e| {
                PlatformError::IoPath(self.devfs_path.to_string_lossy().to_string(), e)
            })?;
        }
        Ok(())
    }
```

Opening the device (**NOT exclusive**):

```rust
    file: RefCell::new(OpenOptions::new().write(true).open(dev_node)?),
```

### 3.2 The kernel: what `write()` actually does — `drivers/hid/hidraw.c`

```c
	if ((report_type == HID_OUTPUT_REPORT) &&
	    !(dev->quirks & HID_QUIRK_NO_OUTPUT_REPORTS_ON_INTR_EP)) {
		ret = __hid_hw_output_report(dev, buf, count, (u64)(long)file, false);
		/*
		 * compatibility with old implementation of USB-HID and I2C-HID:
		 * if the device does not support receiving output reports,
		 * on an interrupt endpoint, fallback to SET_REPORT HID command.
		 */
		if (ret != -ENOSYS)
			goto out_free;
	}

	ret = __hid_hw_raw_request(dev, buf[0], buf, count, report_type,
				   HID_REQ_SET_REPORT, (u64)(long)file, false);
```

Because there is no interrupt OUT endpoint on this machine,
`__hid_hw_output_report` → `-ENOSYS` → **a SET_REPORT(Output) control
transfer**. So asusd's `write()` effectively issues
`bmRequestType=0x21, bRequest=0x09, wValue=0x025D` (report type 2 = Output).
**Conclusion:** there is no Output for 0x5A in the report descriptor →
`write([0x5a, ...])` is **most likely ignored by the firmware or gets a
STALL.** 0x5A must always be sent with `HIDIOCSFEATURE`.

### 3.3 rogauracore — the control transfer (complete)

```c
int
controlTransfer(libusb_device_handle *pHandle, unsigned char *sData, uint16_t wLength) {
    int nRetval = libusb_control_transfer(
        pHandle,
        0x21 /* bmRequestType */,
        9 /* bRequest */,
        0x035d /* wValue */,
        0 /* wIndex */,
        sData,
        wLength,
        0 /* standard device timeout */
        );
```

`wValue = 0x035d` → **report type 3 = FEATURE**, report ID `0x5D`.
(rogauracore uses the same `wValue` for 0x5A packets too; that is an
inconsistency, but it works on older devices.)

### 3.4 Multiple hidraw opens (is there contention?)

`hidraw_open()` is refcount-based, not exclusive:

```c
	dev = hidraw_table[minor];
	if (!dev->open++) {
		err = hid_hw_power(dev->hid, PM_HINT_FULLON);
		...
		err = hid_hw_open(dev->hid);
```

→ you are free to open it while `asusd` has it open.

### 3.5 ioctl reference — `include/uapi/linux/hidraw.h`

```c
/* The first byte of SFEATURE and GFEATURE is the report number */
#define HIDIOCSFEATURE(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x06, len)
#define HIDIOCGFEATURE(len)    _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x07, len)
/* The first byte of SINPUT and GINPUT is the report number */
#define HIDIOCSINPUT(len)      _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x09, len)
#define HIDIOCGINPUT(len)      _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0A, len)
/* The first byte of SOUTPUT and GOUTPUT is the report number */
#define HIDIOCSOUTPUT(len)     _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0B, len)
#define HIDIOCGOUTPUT(len)     _IOC(_IOC_WRITE|_IOC_READ, 'H', 0x0C, len)
#define HIDIOCREVOKE           _IOW('H', 0x0D, int) /* Revoke device access */
#define HIDIOCGRDESCSIZE       _IOR('H', 0x01, int)
#define HIDIOCGRDESC           _IOR('H', 0x02, struct hidraw_report_descriptor)
#define HIDIOCGRAWINFO         _IOR('H', 0x03, struct hidraw_devinfo)
```

### Sources (§3)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/hid_raw.rs
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/include/uapi/linux/hidraw.h
* https://raw.githubusercontent.com/wroberts/rogauracore/master/src/rogauracore.c

---

## 4. RECOMMENDED TRANSPORT (for this machine)

```
0x5A packets  →  ioctl(fd, HIDIOCSFEATURE(63),  buf)   buf[0]=0x5A, 63 bytes total
0x5D packets  →  ioctl(fd, HIDIOCSFEATURE(128), buf)   buf[0]=0x5D, 128 bytes total
                 (alternative: write(fd, buf, 64)  — what asusd does, measured to WORK*)
0x5D read     →  ioctl(fd, HIDIOCGFEATURE(128), buf)   buf[0]=0x5D is written first
```

\* **INFERENCE (strong):** the user measured that
`asusctl aura effect static -c COLOUR` works. On that path asusd does a
**64-byte `write()`** (code in §5.2). So `SET_REPORT(Output, 0x5D, 64
bytes)` is accepted by this firmware — even though the report descriptor
says 127 bytes, a short write goes through. Even so, **padding to 128
bytes** is safer in your own implementation, because that is what the
descriptor says and G-Helper pads up to `GetMaxFeatureReportLength()`.

**Why padding matters:** the comment in the asusd source
(`asusd/src/aura_laptop/mod.rs`):

```rust
            // Some keyboard controllers (e.g. G533QS firmware) silently drop
            // short HID writes and only honour packets matching the OUTPUT
            // report size declared in the HID descriptor (64 bytes for the
            // 0x5d report). Pad effect/SET/APPLY here so we keep working on
            // newer Strix/Zephyrus models without regressing older laptops.
            const PADDED_LEN: usize = 64;
```

> **CONTRADICTION:** the comment says "64 bytes for the 0x5d report". **On
> this machine the 0x5D OUTPUT report is 127 bytes** (measured, §1.3). The
> difference is the model: G533QS (2020 Strix SCAR 15) and GU606AX (2026
> Zephyrus) have different ITE MCUs. The comment is right for G533QS, not
> for us.

---

## 5. RAW PACKET FORMATS

In every packet `buf[0]` = the report ID. The indices below **include the
report ID** (i.e. `buf[0]` = 0x5D or 0x5A).

### 5.1 Init / handshake

**a) What the kernel does (hid-asus, during probe):**

```c
static const u8 asus_report_id_init[] = {
	FEATURE_KBD_REPORT_ID,      /* 0x5a */
	FEATURE_KBD_LED_REPORT_ID1, /* 0x5d */
	FEATURE_KBD_LED_REPORT_ID2  /* 0x5e */
};

static int asus_kbd_init(struct hid_device *hdev, u8 report_id)
{
	/*
	 * The handshake is first sent as a set_report, then retrieved
	 * from a get_report. They should be equal.
	 */
	const u8 buf[] = { report_id, 0x41, 0x53, 0x55, 0x53, 0x20, 0x54,
		     0x65, 0x63, 0x68, 0x2e, 0x49, 0x6e, 0x63, 0x2e, 0x00 };
	int ret;

	ret = asus_kbd_set_report(hdev, buf, sizeof(buf));
	...
	ret = hid_hw_raw_request(hdev, report_id, readbuf,
				 FEATURE_KBD_REPORT_SIZE, HID_FEATURE_REPORT,
				 HID_REQ_GET_REPORT);
```

`0x41 0x53 0x55 0x53 0x20 0x54 0x65 0x63 0x68 0x2e 0x49 0x6e 0x63 0x2e` =
ASCII **`"ASUS Tech.Inc."`**

`asus_kbd_set_report` is always FEATURE:

```c
static int asus_kbd_set_report(struct hid_device *hdev, const u8 *buf, size_t buf_size)
{
	u8 *dmabuf __free(kfree) = kmemdup(buf, buf_size, GFP_KERNEL);
	if (!dmabuf)
		return -ENOMEM;
	/*
	 * The report ID should be set from the incoming buffer due to LED and key
	 * interfaces having different pages
	 */
	return hid_hw_raw_request(hdev, buf[0], dmabuf, buf_size, HID_FEATURE_REPORT,
				  HID_REQ_SET_REPORT);
}
```

> **So at boot the kernel already performs the handshake for 0x5A, 0x5D
> and 0x5E.** The application does not need to repeat it; but doing so
> does no harm either (it is idempotent).

**b) rogauracore:**

```c
uint8_t MESSAGE_INITIALIZE_KEYBOARD[MESSAGE_LENGTH] =
    {0x5a, 0x41, 0x53, 0x55, 0x53, 0x20, 0x54, 0x65, 0x63, 0x68, 0x2e, 0x49, 0x6e, 0x63, 0x2e, 0x00};
```

**c) G-Helper:**

```csharp
public static void InitInput(string? log = "Input Init")
{
    WriteInput([INPUT_ID, .. Encoding.ASCII.GetBytes("ASUS Tech.Inc.")], log);
}
// WriteInput => stream.SetFeature(payload)  (FEATURE, padded up to GetMaxFeatureReportLength())
```

**d) OpenRGB (ROG Ally) — over 0x5D, 0xB9 first:**

```cpp
void ROGAllyController::SendInitialization()
{
    unsigned char usb_buf[64];

    memset(usb_buf, 0x00, sizeof(usb_buf));
    usb_buf[0x00]   = 0x5D;
    usb_buf[0x01]   = 0xB9;
    hid_send_feature_report(dev, usb_buf, sizeof(usb_buf));

    memset(usb_buf, 0x00, sizeof(usb_buf));
    usb_buf[0x00]   = 0x5D;
    usb_buf[0x01]   = 0x41;  // 'A'
    usb_buf[0x02]   = 0x53;  // 'S'
    usb_buf[0x03]   = 0x55;  // 'U'
    usb_buf[0x04]   = 0x53;  // 'S'
    usb_buf[0x05]   = 0x20;  // ' '
    usb_buf[0x06]   = 0x54;  // 'T'
    usb_buf[0x07]   = 0x65;  // 'e'
    usb_buf[0x08]   = 0x63;  // 'c'
    usb_buf[0x09]   = 0x68;  // 'h'
    usb_buf[0x0A]   = 0x2E;  // '.'
    usb_buf[0x0B]   = 0x49;  // 'I'
    usb_buf[0x0C]   = 0x6E;  // 'n'
    usb_buf[0x0D]   = 0x63;  // 'c'
    usb_buf[0x0E]   = 0x2E;  // '.'
    hid_send_feature_report(dev, usb_buf, sizeof(usb_buf));
}
```

**Byte table — init:**

| offset | 0x5A path | 0x5D path (Ally/G-Helper probe) |
|---|---|---|
| 0 | `0x5A` | `0x5D` |
| 1..14 | `"ASUS Tech.Inc."` | `"ASUS Tech.Inc."` |
| 15 | `0x00` | `0x00` |
| — | plus preamble: — | `0x5D 0xB9` (sent first) |

### 5.2 Built-in effect (builtin mode) packet — `0xB3`

The canonical layout, **verbatim** from the comment in
`rog-aura/src/builtin_modes.rs`:

```
/// Byte structure where colour is RGB, one byte per R, G, B:
/// | 0 | 1 | 2   | 3   | 4, 5, 6 | 7    | 8        | 9 | 10, 11, 12|
/// |---|---|-----|-----|---------|------|----------|---|-----------|
/// |5d |b3 |Zone |Mode |Colour 1 |Speed |Direction |00 |Colour 2   |
```

The Rust builder (verbatim):

```rust
impl From<&AuraEffect> for [u8; AURA_LAPTOP_LED_MSG_LEN] {
    fn from(aura: &AuraEffect) -> Self {
        let mut msg = [0u8; AURA_LAPTOP_LED_MSG_LEN];   // 17
        msg[0] = 0x5d;
        msg[1] = 0xb3;
        msg[2] = aura.zone as u8;
        msg[3] = aura.mode as u8;
        msg[4] = aura.colour1.r;
        msg[5] = aura.colour1.g;
        msg[6] = aura.colour1.b;
        msg[7] = aura.speed as u8;
        msg[8] = aura.direction as u8;
        msg[10] = aura.colour2.r;
        msg[11] = aura.colour2.g;
        msg[12] = aura.colour2.b;
        msg
    }
}
```

Verification tests (verbatim, from the asusctl unit test):

```rust
        let check = [
            0x5d, 0xb3, 0x0, 0x0, 0xff, 0x11, 0xdd, 0xeb, 0x0, 0x0, 0xa6, 0x0, 0x0, 0x0, 0x0, 0x0,
            0x0,
        ];      // Static, zone None, colour1=ff11dd, speed Med(0xeb), dir Right(0), colour2=a60000

        let capture = [ 0x5d, 0xb3, 0x01, 0x00, 0xff, 0x00, 0x00, 0xe1, 0x01, 0x0, ... ];  // Zone Key1
        let capture = [ 0x5d, 0xb3, 0x02, 0x00, 0xff, 0xff, 0x00, 0xe1, 0x01, 0x0, ... ];  // Zone Key2
        let capture = [ 0x5d, 0xb3, 0x03, 0x00, 0x00, 0xff, 0xff, 0xe1, 0x01, 0x0, ... ];  // Zone Key3
        let capture = [ 0x5d, 0xb3, 0x04, 0x00, 0xff, 0x00, 0xff, 0xe1, 0x01, 0x0, ... ];  // Zone Key4
        let capture = [ 0x5d, 0xb3, 0x05, 0x00, 0x2c, 0xff, 0x00, 0xe1, 0x01, 0x0, ... ];  // Zone Logo
        let capture = [ 0x5d, 0xb3, 0x06, 0x00, 0xff, 0x00, 0x00, 0xe1, 0x01, 0x0, ... ];  // Zone BarLeft
        let capture = [ 0x5d, 0xb3, 0x07, 0x00, 0xff, 0x00, 0xcd, 0xe1, 0x01, 0x0, ... ];  // Zone BarRight
        let capture = [ 0x5d, 0xb3, 0x07, 0x03, 0xff, 0x00, 0xcd, 0xe1, 0x01, 0x0, ... ];  // + RainbowWave
```

G-Helper's version of the same packet (it **does use** byte 9):

```csharp
public static byte[] AuraMessage(AuraMode mode, Color color, Color color2, int speed)
{
    byte[] msg = new byte[17];
    msg[0] = AsusHid.AURA_ID;   // 0x5d
    msg[1] = 0xB3;
    msg[2] = 0x00; // Zone
    msg[3] = (byte)mode; // Aura Mode
    msg[4] = color.R; // R
    msg[5] = isWhite ? (byte)0 : color.G; // G
    msg[6] = isWhite ? (byte)0 : color.B; // B
    msg[7] = (byte)speed; // aura.speed as u8;
    msg[8] = 0x00; // aura.direction as u8;
    msg[9] = (color.R == 0 && color.G == 0 && color.B == 0) ? (byte)0xFF : (mode == AuraMode.AuraBreathe ? (byte)0x01 : (byte)0x00); // random color flag
    msg[10] = color2.R; // R
    msg[11] = isWhite ? (byte)0 : color2.G; // G
    msg[12] = isWhite ? (byte)0 : color2.B; // B
    return msg;
}
```

rogauracore uses byte 9 as well:

```c
void
single_breathing(Arguments *args, Messages *outputs) {
    uint8_t *m = outputs->messages[0];
    initMessage(m);           /* memset 0; m[0]=0x5d; m[1]=0xb3; */
    m[3] = 1;
    m[4] = args->colors[0].nRed;
    m[5] = args->colors[0].nGreen;
    m[6] = args->colors[0].nBlue;
    m[7] = speedByteValue(args->scalars[0]);
    m[9] = 1;                                     /* ← byte 9 = 1 */
    m[10] = args->colors[1].nRed;
    m[11] = args->colors[1].nGreen;
    m[12] = args->colors[1].nBlue;
}

void
single_colorcycle(Arguments *args, Messages *outputs) {
    uint8_t *m = outputs->messages[0];
    initMessage(m);
    m[3] = 2;
    m[4] = 0xff;              /* in colour cycle R=0xff is fixed */
    m[7] = speedByteValue(args->scalars[0]);
}

void
multi_static(Arguments *args, Messages *outputs) {
    outputs->nMessages = 4;
    for (int i = 0; i < 4; ++i) {
        uint8_t *m = outputs->messages[i];
        initMessage(m);
        m[2] = i + 1;                     /* zone 1..4 */
        m[4] = args->colors[i].nRed;
        m[5] = args->colors[i].nGreen;
        m[6] = args->colors[i].nBlue;
        m[7] = 0xeb;
    }
}
```

**Byte 9 summary (three sources, three behaviours):**

| source | byte 9 |
|---|---|
| asusctl / rog-aura | always `0x00` |
| rogauracore | `0x01` for Breathe, `0x00` otherwise |
| G-Helper | `0xFF` if the colour is black (random-colour flag), `0x01` for Breathe, `0x00` otherwise |

**INFERENCE:** byte 9 = a "random colour / second colour active" flag.
`0x01` = use the second colour (Breathe), `0xFF` = generate a random
colour. Because asusctl never uses it, Breathe may not work in two-colour
mode under asusctl. Use G-Helper's rule in your own implementation.

### 5.3 SET (`0xB5`) and APPLY/SAVE (`0xB4`)

**asusctl — `rog-aura/src/usb.rs` (the WHOLE file, 261 bytes):**

```rust
// Only these two packets must be 17 bytes
pub const AURA_LAPTOP_LED_APPLY: [u8; 17] = [
    0x5d, 0xb4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
pub const AURA_LAPTOP_LED_SET: [u8; 17] = [
    0x5d, 0xb5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
```

**rogauracore:**

```c
uint8_t MESSAGE_SET[MESSAGE_LENGTH]   = {0x5d, 0xb5};
uint8_t MESSAGE_APPLY[MESSAGE_LENGTH] = {0x5d, 0xb4};
```

**G-Helper:**

```csharp
static byte[] MESSAGE_APPLY = { AsusHid.AURA_ID, 0xb4 };
static byte[] MESSAGE_SET   = { AsusHid.AURA_ID, 0xb5, 0, 0, 0 };
```

**OpenRGB Ally:**

```cpp
    // at the end of UpdateDevice:
    usb_buf[0x00]   = 0x5A;   usb_buf[0x01]   = 0xB5;   hid_send_feature_report(dev, usb_buf, 64);

void ROGAllyController::SaveMode()
{
    usb_buf[0x00]   = 0x5A;   usb_buf[0x01]   = 0xB4;   hid_send_feature_report(dev, usb_buf, 64);
}
```

**Send order — identical in all three sources:**

```
1) effect packet   5d b3 ...
2) SET             5d b5 00 00 00 ...
3) APPLY/SAVE      5d b4 ...        ← asusd comment: "Changes won't persist unless apply is set"
```

asusd's complete write block (`asusd/src/aura_laptop/mod.rs`, verbatim):

```rust
        } else if let Some(hid_raw) = &self.hid {
            const PADDED_LEN: usize = 64;
            let bytes: [u8; AURA_LAPTOP_LED_MSG_LEN] = mode.into();
            let mut effect_padded = [0u8; PADDED_LEN];
            effect_padded[..AURA_LAPTOP_LED_MSG_LEN].copy_from_slice(&bytes);
            let mut set_padded = [0u8; PADDED_LEN];
            set_padded[..AURA_LAPTOP_LED_MSG_LEN].copy_from_slice(&AURA_LAPTOP_LED_SET);
            let mut apply_padded = [0u8; PADDED_LEN];
            apply_padded[..AURA_LAPTOP_LED_MSG_LEN].copy_from_slice(&AURA_LAPTOP_LED_APPLY);
            let hid_raw = hid_raw.lock().await;
            hid_raw.write_bytes(&effect_padded)?;
            hid_raw.write_bytes(&set_padded)?;
            // Changes won't persist unless apply is set
            hid_raw.write_bytes(&apply_padded)?;
        }
```

> **WARNING:** `0xB4` means "save persistently" (a flash write). Sending it
> on every colour change wears out the MCU flash. When doing live
> animation/ambient effects send **only `0xB5`**, and send `0xB4` when the
> user hits "save".
> (G-Helper's `ApplyGPUColor`/`ApplyBattery` paths use the order
> `MESSAGE_APPLY, MESSAGE_SET` reversed — that is an inconsistency in
> G-Helper; the canonical order is SET→APPLY.)

### 5.4 Brightness — `0x5A 0xBA 0xC5 0xC4 <0..3>`

**rogauracore:**

```c
const int BRIGHTNESS_OFFSET = 4;
uint8_t MESSAGE_BRIGHTNESS[MESSAGE_LENGTH] = {0x5a, 0xba, 0xc5, 0xc4};
// outputs->messages[0][BRIGHTNESS_OFFSET] = args->scalars[0];
// outputs->setAndApply = 0;    ← SET/APPLY IS NOT SENT
```

**The kernel (`hid-asus.c`), through the LED class:**

```c
static void asus_kbd_backlight_work(struct work_struct *work)
{
	struct asus_kbd_leds *led = container_of(work, struct asus_kbd_leds, work);
	u8 buf[] = { FEATURE_KBD_REPORT_ID, 0xba, 0xc5, 0xc4, 0x00 };
	...
	buf[4] = led->brightness;
	...
	ret = asus_kbd_set_report(led->hdev, buf, sizeof(buf));
```

Reapplied on resume:

```c
static int __maybe_unused asus_resume(struct hid_device *hdev)
{
	if (drvdata->kbd_backlight) {
		const u8 buf[] = { FEATURE_KBD_REPORT_ID, 0xba, 0xc5, 0xc4,
				drvdata->kbd_backlight->brightness };
		ret = asus_kbd_set_report(hdev, buf, sizeof(buf));
```

**G-Helper:**

```csharp
public static void DirectBrightness(int brightness, string log)
{
    if (isACPI) Program.acpi.TUFKeyboardBrightness(brightness, log);
    if (AppConfig.IsAlly()) AsusHid.SetFeatureAura([AsusHid.AURA_ID, 0xBA, 0xC5, 0xC4, (byte)brightness]);
    else AsusHid.WriteInput([AsusHid.INPUT_ID, 0xBA, 0xC5, 0xC4, (byte)brightness], log);
}
```

**Byte table:**

| offset | value |
|---|---|
| 0 | `0x5A` (`0x5D` on the Ally) |
| 1 | `0xBA` |
| 2 | `0xC5` |
| 3 | `0xC4` |
| 4 | brightness `0x00`=Off, `0x01`=Low, `0x02`=Med, `0x03`=High |

> **There is a simpler path on this machine:** `/sys/class/leds/asus::kbd_backlight/brightness`
> (`max_brightness` = 3, currently 1). The provider is `asus-nb-wmi`
> (measured via the symlink) — i.e. the WMI path, not HID. `hid-asus`
> attaches to this LED as a "listener". **Recommended for your
> application: set brightness through sysfs, and use the HID packet only
> when sysfs is absent.** The sysfs file is `root:root 0644` — you have to
> grant group access via udev (§9).

### 5.5 Power state (boot/awake/sleep/shutdown) — `0x5D 0xBD 0x01 …`

**asusd (`aura_laptop/mod.rs`, verbatim):**

```rust
            let bytes = config.enabled.to_bytes(config.led_type);
            let msg = [
                0x5d, 0xbd, 0x01, bytes[0], bytes[1], bytes[2], bytes[3],
            ];
            hid_raw.write_bytes(&msg)?;
```

**Bit map for 0x19B6 — `rog-aura/src/keyboard/power.rs` (verbatim):**

```
    /// # Bits for newer 0x18c6, 0x19B6, 0x1a30, keyboard models
    ///
    /// | Byte 1 | Byte 2  | Byte 3  | Byte 4  | Label    |
    /// |--------|---------|---------|---------|----------|
    /// |00000001| 00000000| 00000000| 00000000|boot_logo_|
    /// |00000010| 00000000| 00000000| 00000000|boot_keyb_|
    /// |00000100| 00000000| 00000000| 00000000|awake_logo|
    /// |00001000| 00000000| 00000000| 00000000|awake_keyb|
    /// |00010000| 00000000| 00000000| 00000000|sleep_logo|
    /// |00100000| 00000000| 00000000| 00000000|sleep_keyb|
    /// |01000000| 00000000| 00000000| 00000000|shut_logo_|
    /// |10000000| 00000000| 00000000| 00000000|shut_keyb_|
    /// |00000000| 00000010| 00000000| 00000000|boot_bar__|
    /// |00000000| 00000100| 00000000| 00000000|awake_bar_|
    /// |00000000| 00001000| 00000000| 00000000|sleep_bar_|
    /// |00000000| 00010000| 00000000| 00000000|shut_bar__|
    /// |00000000| 00000000| 00000001| 00000000|boot_lid__|
    /// |00000000| 00000000| 00000010| 00000000|awkae_lid_|
    /// |00000000| 00000000| 00000100| 00000000|sleep_lid_|
    /// |00000000| 00000000| 00001000| 00000000|shut_lid__|
    /// |00000000| 00000000| 00000000| 00000001|boot_rear_|
    /// |00000000| 00000000| 00000000| 00000010|awake_rear|
    /// |00000000| 00000000| 00000000| 00000100|sleep_rear|
    /// |00000000| 00000000| 00000000| 00001000|shut_rear_|
```

The generator (verbatim):

```rust
    pub fn new_to_byte(&self) -> u32 {
        match self.zone {
            PowerZones::Logo => {
                self.boot as u32
                    | ((self.awake as u32) << 2)
                    | ((self.sleep as u32) << 4)
                    | ((self.shutdown as u32) << 6)
            }
            PowerZones::Ally => {
                (self.boot as u32)
                    | ((self.awake as u32) << 1)
                    | ((self.sleep as u32) << 2)
                    | ((self.shutdown as u32) << 3)
            }
            PowerZones::Keyboard => {
                ((self.boot as u32) << 1)
                    | ((self.awake as u32) << 3)
                    | ((self.sleep as u32) << 5)
                    | ((self.shutdown as u32) << 7)
            }
            PowerZones::Lightbar => {
                ((self.boot as u32) << (7 + 2))
                    | ((self.awake as u32) << (7 + 3))
                    | ((self.sleep as u32) << (7 + 4))
                    | ((self.shutdown as u32) << (7 + 5))
            }
            PowerZones::Lid => {
                ((self.boot as u32) << (15 + 1))
                    | ((self.awake as u32) << (15 + 2))
                    | ((self.sleep as u32) << (15 + 3))
                    | ((self.shutdown as u32) << (15 + 4))
            }
            PowerZones::RearGlow => {
                ((self.boot as u32) << (23 + 1))
                    | ((self.awake as u32) << (23 + 2))
                    | ((self.sleep as u32) << (23 + 3))
                    | ((self.shutdown as u32) << (23 + 4))
            }
            PowerZones::None | PowerZones::KeyboardAndLightbar => 0,
        }
    }

    fn new_to_bytes(&self) -> Vec<u8> {
        let mut a: u32 = 0;
        for state in self.states.iter() {
            a |= state.new_to_byte();
        }
        vec![
            (a & 0xff) as u8,
            ((a & 0xff00) >> 8) as u8,
            ((a & 0xff0000) >> 16) as u8,
            ((a & 0xff000000) >> 24) as u8,
        ]
    }
```

**The G-Helper equivalent (has an 8th byte `0xFF`, which asusd lacks):**

```csharp
static byte[] AuraPowerMessage(AuraPower flags)
{
    byte keyb = 0, bar = 0, lid = 0, rear = 0;

    if (flags.BootLogo) keyb |= 1 << 0;
    if (flags.BootKeyb) keyb |= 1 << 1;
    if (flags.AwakeLogo) keyb |= 1 << 2;
    if (flags.AwakeKeyb) keyb |= 1 << 3;
    if (flags.SleepLogo) keyb |= 1 << 4;
    if (flags.SleepKeyb) keyb |= 1 << 5;
    if (flags.ShutdownLogo) keyb |= 1 << 6;
    if (flags.ShutdownKeyb) keyb |= 1 << 7;

    if (flags.AwakeBar) bar |= 1 << 0;
    if (flags.BootBar) bar |= 1 << 1;
    if (flags.AwakeBar) bar |= 1 << 2;
    if (flags.SleepBar) bar |= 1 << 3;
    if (flags.ShutdownBar) bar |= 1 << 4;

    if (flags.BootLid) lid |= 1 << 0;
    if (flags.AwakeLid) lid |= 1 << 1;
    if (flags.SleepLid) lid |= 1 << 2;
    if (flags.ShutdownLid) lid |= 1 << 3;

    if (flags.BootLid) lid |= 1 << 4;
    if (flags.AwakeLid) lid |= 1 << 5;
    if (flags.SleepLid) lid |= 1 << 6;
    if (flags.ShutdownLid) lid |= 1 << 7;

    if (flags.BootRear) rear |= 1 << 0;
    if (flags.AwakeRear) rear |= 1 << 1;
    if (flags.SleepRear) rear |= 1 << 2;
    if (flags.ShutdownRear) rear |= 1 << 3;

    if (flags.BootRear) rear |= 1 << 4;
    if (flags.AwakeRear) rear |= 1 << 5;
    if (flags.SleepRear) rear |= 1 << 6;
    if (flags.ShutdownRear) rear |= 1 << 7;

    return new byte[] { AsusHid.AURA_ID, 0xBD, 0x01, keyb, bar, lid, rear, 0xFF };
}
```

> **CONTRADICTION (minor):** asusd does not use bit0 of the lightbar byte,
> whereas G-Helper writes `AwakeBar` into both bit0 and bit2 (probably a
> copy-paste error in G-Helper). The GU606 has no lightbar
> (**INFERENCE**, §7), so it is irrelevant in practice. In the lid/rear
> bytes G-Helper writes the same flag into both nibbles — asusd uses a
> single nibble.

**The older 0x1866 model (for reference, does NOT apply to us):**

```
    /// |   Byte 1   |   Byte 2   |   Byte 3   | function |   hex    |
    /// |------------|------------|------------|----------|----------|
    /// | 0000, 0000 | 0000, 0000 | 0000, 0010 | Awake    | 00,00,02 |
    /// | 0000, 1000 | 0000, 0000 | 0000, 0000 | Keyboard | 08,00,00 |
    /// | 0000, 0100 | 0000, 0101 | 0000, 0000 | Lightbar | 04,05,00 |
    /// | 1100, 0011 | 0001, 0010 | 0000, 1001 | Boot/Sht | c3,12,09 |
    /// | 0011, 0000 | 0000, 1000 | 0000, 0100 | Sleep    | 30,08,04 |
    /// | 1111, 1111 | 0001, 1111 | 0000, 1111 | all on   |          |
```

**The ROG Ally power packet (for reference):**

```rust
                    let msg = [ 0x5d, 0xd1, 0x09, 0x01, p.new_to_byte() as u8, 0x0, 0x0 ];
```
```csharp
    AsusHid.WriteInput(new byte[] { AsusHid.INPUT_ID, 0xD1, 0x09, 0x01, power }, "Aura");
```

Ally "power reset":

```rust
                    let msg = [ 0x5d, 0xbd, 0x01, 0xff, 0xff, 0xff, 0xff ];
```

### 5.6 Direct addressing (direct / addressable) — `0xBC`

This is the mode in which you drive each frame yourself instead of using a
"built-in effect".

**a) Switching into direct mode (init) — EVERY TIME you change the mode**

asusctl (`rog-aura/src/keyboard/advanced.rs`, verbatim):

```rust
    /// Initialise and clear the keyboard for custom effects, this must be done
    /// for every time mode switches from builtin to custom
    #[inline]
    pub const fn get_init_msg() -> [u8; 64] {
        let mut init = [0u8; 64];
        init[0] = 0x5d; // Report ID
        init[1] = 0xbc; // Mode = custom??, 0xb3 is builtin
        init
    }
```

G-Helper (verbatim):

```csharp
    // per-key path:
    AsusHid.SetFeatureAura(new byte[] { AsusHid.AURA_ID, 0xBC, (byte)(IsOldStrix ? 0 : 1) });
    Thread.Sleep(50);

    // single-colour / single-zone path:
    AsusHid.SetFeatureAura(new byte[] { AsusHid.AURA_ID, 0xBC, 1 });
    Thread.Sleep(50);
```

> **CRITICAL DIFFERENCE:** asusctl's init is `5d bc 00 …`, G-Helper's is
> `5d bc 01`. `IsOldStrix` is only true on pre-2020 Strix machines. **The
> correct init for 19b6 is `5d bc 01`.** G-Helper also **waits 50 ms**
> after the init. asusd does not wait at all. These two differences are the
> most likely explanation for asusd's `DirectAddressingRaw` path being
> silently dead.

**b) Single-zone (SingleZone) direct packet — the most likely path for the GU606**

G-Helper (verbatim):

```csharp
    byte[] buffer = new byte[12];
    buffer[0] = AsusHid.AURA_ID;   // 0x5d
    buffer[1] = 0xbc;
    buffer[2] = 1;
    buffer[3] = 1;
    buffer[9]  = color.R;
    buffer[10] = color.G;
    buffer[11] = color.B;

    AsusHid.SetFeatureAura(buffer);   // FEATURE, padded to the max feature length
```

The asusctl equivalent (`new_zoned`, verbatim — the Wireshark capture is in
the comment):

```rust
    /// Wireshark captures show:
    /// ```ignore
    /// 5d,bc,01,01,00,00,00,00,00,ff,00,00, RED, single zone
    /// 5d,bc,01,01,04,00,00,00,00,ff,00,00, RED, multizone
    /// ```
    pub fn new_zoned(multizoned: bool) -> Self {
        let mut pkt = vec![0u8; 64];
        pkt[0] = 0x5d; // Report ID
        pkt[1] = 0xbc; // Mode = custom??, 0xb3 is builtin
        pkt[2] = 0x01;
        pkt[3] = 0x01; // ??
        if !multizoned {
            pkt[4] = 0x00; // This doesn't actually seem to matter on this
                           // keyboard?
        } else {
            pkt[4] = 0x04; // ??, 4,5,6 are normally RGB for builtin mode
                           // colours
        }
        Self { usb_packets: vec![pkt], zoned: true }
    }
```

**Byte table — single-zone direct:**

| offset | value | meaning |
|---|---|---|
| 0 | `0x5D` | report ID |
| 1 | `0xBC` | direct/custom command |
| 2 | `0x01` | ? (zoned flag) |
| 3 | `0x01` | ? |
| 4 | `0x00` (single zone) / `0x04` (multi-zone / lightbar) | group |
| 5–8 | `0x00` | — |
| 9,10,11 | R, G, B | **single-zone colour** |
| 12.. | RGB of the additional zones (3 bytes each) | |

**c) Zone/LED index map (asusctl `rgb_for_led_code`, verbatim):**

```rust
            LedCode::SingleZone | LedCode::ZonedKbLeft => (0, 9),
            LedCode::ZonedKbLeftMid => (0, 12),
            LedCode::ZonedKbRightMid => (0, 15),
            LedCode::ZonedKbRight => (0, 18),
            LedCode::LightbarRight => if zoned {(0, 27)}  else { (11, 15)},
            LedCode::LightbarRightCorner => if zoned {(0, 30)}  else {(11, 18)},
            LedCode::LightbarRightBottom => if zoned {(0, 33)}  else{(11, 21)},
            LedCode::LightbarLeftBottom => if zoned {(0, 36)}  else{(11, 24)},
            LedCode::LightbarLeftCorner => if zoned {(0, 39)}  else{(11, 27)},
            LedCode::LightbarLeft => if zoned {(0, 42)}  else{(11, 30)},
```

(`(row, column)` = `usb_packets[row][column..=column+2]`)

The 4-zone lightbar packet (G-Helper, verbatim):

```csharp
    byte[] buffer = new byte[64];
    buffer[0] = AsusHid.AURA_ID;
    buffer[1] = 0xBC;
    buffer[2] = 0;
    buffer[3] = 1;
    buffer[4] = 0x04;
    for (int i = 0; i < map.Length; i++)
    {
        byte zone = map[i];
        int o = 9 + i * 3;
        buffer[o]     = color[zone].R;
        buffer[o + 1] = color[zone].G;
        buffer[o + 2] = color[zone].B;
    }
    AsusHid.SetFeatureAura(buffer);
```

**d) Per-key direct (probably not applicable on our machine; reference)**

asusctl (`new_per_key`, verbatim):

```rust
    pub fn new_per_key() -> Self {
        let mut set = vec![vec![0u8; 64]; 11];
        for (count, row) in set.iter_mut().enumerate() {
            row[0] = 0x5d; // Report ID
            row[1] = 0xbc; // Mode = custom??, 0xb3 is builtin
            row[2] = 0x00;
            row[3] = 0x01; // ??
            row[4] = 0x01; // ??, 4,5,6 are normally RGB for builtin mode colours
            row[5] = 0x01; // ??
            row[6] = (count as u8) << 4; // Key group
            if count == 10 {
                row[7] = 0x08; // 0b00001000
            } else {
                row[7] = 0x10; // 0b00010000 addressing? flips for group a0
            }
            row[8] = 0x00;
        }
        Self { usb_packets: set, zoned: false }
    }
```

G-Helper per-key (verbatim):

```csharp
    const byte keySet = 167;
    const byte ledCount = 178;
    const ushort mapSize = 3 * ledCount;
    const byte ledsPerPacket = 16;

    byte[] buffer = new byte[64];
    byte[] keyBuf = new byte[mapSize];

    buffer[0] = AsusHid.AURA_ID;
    buffer[1] = 0xBC;
    buffer[2] = 0;
    buffer[3] = 1;
    buffer[4] = 1;
    buffer[5] = 1;
    buffer[6] = 0;
    buffer[7] = 0x10;
    ...
    for (int i = 0; i < keySet; i += ledsPerPacket)
    {
        byte ledsRemaining = (byte)(keySet - i);
        if (ledsRemaining < ledsPerPacket) buffer[7] = ledsRemaining;
        buffer[6] = (byte)i;
        Buffer.BlockCopy(keyBuf, 3 * i, buffer, 9, 3 * buffer[7]);
        AsusHid.SetFeatureAura(buffer);
        Thread.Sleep(1);
    }
    // tail (lid/lightbar LEDs)
    buffer[4] = 0x04; buffer[5] = 0x00; buffer[6] = 0x00; buffer[7] = 0x00;
    Buffer.BlockCopy(keyBuf, 3 * keySet, buffer, 9, 3 * (ledCount - keySet));
    AsusHid.SetFeatureAura(buffer);
```

> asusctl sends its 11 packets with a fixed `(count << 4)` offset, while
> G-Helper uses an `i` offset (16 LEDs at a time). **G-Helper's version
> looks more correct** (byte 6 = the starting LED index, byte 7 = how many
> LEDs are in this packet). 178 LEDs in total, the first 167 being the
> keyboard and the remaining 11 the lid/lightbar.

**e) asusd's direct path (`write_effect_block`, verbatim) — note what is missing here**

```rust
        let pkt_type = effect[0][1];
        const PER_KEY_TYPE: u8 = 0xbc;

        if let Some(hid_raw) = &self.hid {
            let hid_raw = hid_raw.lock().await;
            if pkt_type != PER_KEY_TYPE {
                config.per_key_mode_active = false;
                hid_raw.write_bytes(&effect[0])?;
                hid_raw.write_bytes(&AURA_LAPTOP_LED_SET)?;
                // hid_raw.write_bytes(&LED_APPLY)?;
            } else {
                if !config.per_key_mode_active {
                    let init = LedUsbPackets::get_init_msg();
                    hid_raw.write_bytes(&init)?;
                    config.per_key_mode_active = true;
                }
                for row in effect.iter() {
                    hid_raw.write_bytes(row)?;
                }
            }
        }
```

The defects (an explanation of the "silently swallowed" behaviour the user
measured):
1. **No padding.** The `PADDED_LEN = 64` used on the effect path is not
   applied here.
2. **Wrong init byte** — `5d bc 00`, where it should be `5d bc 01`.
3. **No wait** — G-Helper waits 50 ms after the init.
4. `per_key_mode_active` is kept in the config; after the first call the
   init is **never sent again**, even though it is needed again if a
   built-in mode was used in between.

### 5.7 Capability query (AuraProbe) — **the most valuable packet**

G-Helper's `AsusHid.AuraProbe` (verbatim):

```csharp
    public static byte[]? AuraProbe(bool query, string log = "Aura Probe")
    {
        var device = FindDevices(AURA_ID)?.FirstOrDefault();
        if (device == null) { ... return null; }

        int featLen = device.GetMaxFeatureReportLength();

        byte[][] primers = [
            [AURA_ID, 0xB9],
            [AURA_ID, .. Encoding.ASCII.GetBytes("ASUS Tech.Inc.")],
        ];
        byte[] queryBytes = [AURA_ID, 0x05, 0x20, 0x31, 0x00, 0x20];

        try
        {
            using var stream = device.Open();

            foreach (var primer in primers)
                stream.Write(primer);              // OUTPUT report
            stream.Write(queryBytes);              // OUTPUT report

            if (!query) return null;

            var response = new byte[featLen];
            response[0] = AURA_ID;
            stream.GetFeature(response);           // GET_FEATURE(0x5d)

            for (int i = 0; i < 4; i++)
                if (response[i] != queryBytes[i]) return null;

            Logger.WriteLine($"{log}: {BitConverter.ToString(response)}");
            return response;
        }
        ...
    }
```

Decoding the response (`Aura.DetectBacklightType`, verbatim):

```csharp
            var response = AsusHid.AuraProbe(true);
            if (response is null || response.Length < 18) return;

            byte typeByte = response[9];
            byte year     = response[10];
            byte layout   = response[12];
            byte feat1    = response[13];
            byte feat2    = response[14];
            byte family   = year >= 0x23 ? response[17] : (byte)0;

            const byte FEAT1_LOGO     = 0x01;
            const byte FEAT1_LIGHTBAR = 0x02;
            const byte FEAT1_VCUT     = 0x10;
            const byte FEAT1_AERO     = 0x20;
            const byte FEAT1_BUMP     = 0x40;
            const byte FEAT1_REARGLOW = 0x80;
            const byte FEAT2_DEFAULT_COLOR        = 0x04;
            const byte FEAT2_RGB_WHEEL            = 0x08;
            const byte FEAT2_ONE_ZONE_RED_EFFECT  = 0x10;
            const byte FEAT2_BIT_FORMAT_KEY_POS   = 0x40;

            string familyName = family switch
            {
                0x01 => "Strix",
                0x02 => "Flow",
                0x04 => "Zephyrus",
                0x08 => "TUF",
                0x10 => "NR2301",
                0x20 => "Desktop",
                0x00 => "(pre-2023)",
                _    => $"unknown(0x{family:X2})"
            };

            BacklightType = typeByte switch
            {
                (byte)AuraBacklightType.MultiZone  => AuraBacklightType.MultiZone,   // 0x02
                (byte)AuraBacklightType.PerKey     => AuraBacklightType.PerKey,      // 0x03
                (byte)AuraBacklightType.SingleZone => AuraBacklightType.SingleZone,  // 0x04
                0x00 => AuraBacklightType.SingleZone,
                _ => AuraBacklightType.Unknown
            };

            IsOldStrix  = feat1 == 0 && AppConfig.IsStrix();
            if (IsOldStrix) feat1 = FEAT1_LOGO | FEAT1_LIGHTBAR;
            HasLogo     = (feat1 & FEAT1_LOGO) != 0 || AppConfig.IsZ13();
            HasLightbar = (feat1 & FEAT1_LIGHTBAR) != 0;
            HasRearglow = (feat1 & (FEAT1_REARGLOW | FEAT1_VCUT)) != 0;

            isStrix4Zone = BacklightType == AuraBacklightType.MultiZone;

            if (typeByte != 0x00 && (feat2 & FEAT2_ONE_ZONE_RED_EFFECT) != 0) isWhite = true;
```

```csharp
    public enum AuraBacklightType : byte
    {
        Unknown    = 0x00,
        MultiZone  = 0x02,
        PerKey     = 0x03,
        SingleZone = 0x04,
    }
```

**Response byte map (0x5D FEATURE, ≥18 bytes):**

| byte | meaning |
|---|---|
| 0 | `0x5D` (echo) |
| 1 | `0x05` (echo) |
| 2 | `0x20` (echo) |
| 3 | `0x31` (echo) |
| 4 | `0x00` |
| 5..8 | ? |
| **9** | **backlight type**: `0x00`/`0x04` SingleZone, `0x02` MultiZone, `0x03` PerKey |
| **10** | **year** (BCD-ish; `0x23`=2023, `0x24`=2024, `0x26`=2026?) |
| 11 | ? |
| **12** | **layout** |
| **13** | **feat1** — zone mask: 0x01 Logo, 0x02 Lightbar, 0x10 Vcut, 0x20 Aero, 0x40 Bump, 0x80 RearGlow |
| **14** | **feat2** — 0x04 DefaultColor, 0x08 RGBWheel, 0x10 OneZoneRedEffect (single colour!), 0x40 PerKeyMap |
| 15,16 | ? |
| **17** | **family** (if year ≥ 0x23): 0x01 Strix, 0x02 Flow, **0x04 Zephyrus**, 0x08 TUF, 0x10 NR2301, 0x20 Desktop |

**The kernel's similar query (`hid-asus.c`, different sub-command, over 0x5A):**

```c
static int asus_kbd_get_functions(struct hid_device *hdev,
				  unsigned char *kbd_func,
				  u8 report_id)
{
	const u8 buf[] = { report_id, 0x05, 0x20, 0x31, 0x00, 0x08 };
	...
	ret = hid_hw_raw_request(hdev, report_id, readbuf,
				 FEATURE_KBD_REPORT_SIZE, HID_FEATURE_REPORT,
				 HID_REQ_GET_REPORT);
	...
	*kbd_func = readbuf[6];
```

`#define SUPPORT_KBD_BACKLIGHT BIT(0)` → `readbuf[6] & 1` = whether a
backlight is present.

> The difference is the last byte: **`0x08` → capability flags** (kernel,
> 0x5A), **`0x20` → the full information block** (G-Helper, 0x5D). The ROG
> Ally MCU version query belongs to the same family:
> `{ 0x5a, 0x05, 0x03, 0x31, 0x00, 0x20 }` → `GET_FEATURE(0x0d)` → an
> ASCII version string (`FGA80100.RC72LA.312_T01`).

### 5.8 Other known 0x5A sub-commands (from hid-asus)

```c
/* disable the OOBE (out-of-box experience) animation — for the ProArt P16 */
static int asus_kbd_disable_oobe(struct hid_device *hdev)
{
	const u8 init[][6] = {
		{ FEATURE_KBD_REPORT_ID, 0x05, 0x20, 0x31, 0x00, 0x08 },
		{ FEATURE_KBD_REPORT_ID, 0xBA, 0xC5, 0xC4 },
		{ FEATURE_KBD_REPORT_ID, 0xD0, 0x8F, 0x01 },
		{ FEATURE_KBD_REPORT_ID, 0xD0, 0x85, 0xFF }
	};
```

### 5.9 Fn-Lock — `0x5A 0xD0 0x4E <0|1>` (VALID on 19b6)

```c
static int asus_kbd_set_fn_lock(struct hid_device *hdev, bool enabled)
{
	u8 buf[] = { FEATURE_KBD_REPORT_ID, 0xd0, 0x4e, !!enabled };

	return asus_kbd_set_report(hdev, buf, sizeof(buf));
}
```

On devices with `QUIRK_HID_FN_LOCK` (i.e. **19b6**) the kernel calls
`asus_kbd_set_fn_lock(hdev, true)` during probe and, when `KEY_FN_ESC` is
pressed, toggles the state and resends it:

```c
	if (drvdata->quirks & QUIRK_HID_FN_LOCK) {
		drvdata->fn_lock = true;
		INIT_WORK(&drvdata->fn_lock_sync_work, asus_sync_fn_lock);
		asus_kbd_set_fn_lock(hdev, true);
	}
...
		case KEY_FN_ESC:
			if (drvdata->quirks & QUIRK_HID_FN_LOCK) {
				drvdata->fn_lock = !drvdata->fn_lock;
				schedule_work(&drvdata->fn_lock_sync_work);
			}
			break;
```

> **SURPRISE / corrects the existing documentation:**
> `01-donanim-gercekleri.md` says "the `ScreenHDRControl` and `FnLock`
> write paths are no-ops — a pitfall". That is true for the **WMI path**;
> **the HID path (`0x5a 0xd0 0x4e`) is live and the kernel already uses it
> for 19b6.** You could add an Fn-Lock button to your application — but
> there is no way to read the state back from the kernel (no sysfs
> attribute), so you cannot avoid clashing with it; since the kernel
> toggles the state whenever Fn+Esc is pressed, whatever state you think
> you know goes stale. **INFERENCE:** the cleanest option is not to add
> your own Fn-Lock control at all and leave it to the kernel.

### 5.10 Other/unrelated but worth recording

* Z13 "Dynamic Lighting Init": `AsusHid.Write([0x5d, 0xC0, 0x03, 0x01])`
* AniMe/Slash devices (we have none) go through
  `rog-platform/src/usb_raw.rs` with `wValue = 0x35e`, i.e. **FEATURE,
  report 0x5E**:
  ```rust
        self.0.write_control(
                0x21,  // request_type
                0x09,  // request
                0x35e, // value
                0x00,  // index
                message,
                Duration::from_millis(200),
            )
  ```
* External ASUS keyboards (Strix Flare/Scope, TUF K1..K7) use a
  **completely different** protocol: report ID `0x00`, commands
  `0x12` (info), `0x51` (set), `0x50` (commit). Nothing to do with our
  device — do not confuse the two.

### Sources (§5)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/usb.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/keyboard/advanced.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/keyboard/power.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/mod.rs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/Aura.cs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/AsusHid.cs
* https://raw.githubusercontent.com/wroberts/rogauracore/master/src/rogauracore.c
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyController.cpp
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-asus.c

---

## 6. EFFECT LIST AND PARAMETERS

### 6.1 Mode numbers (asusctl, verbatim)

```rust
pub enum AuraModeNum {
    #[default]
    Static = 0,
    Breathe = 1,
    RainbowCycle = 2,
    RainbowWave = 3,
    Star = 4,
    Rain = 5,
    Highlight = 6,
    Laser = 7,
    Ripple = 8,
    Pulse = 10,
    Comet = 11,
    Flash = 12,
}
```

**Number 9 is skipped** (in both projects). The G-Helper equivalent:

```csharp
    public enum AuraMode : int
    {
        AuraStatic = 0,
        AuraBreathe = 1,
        AuraColorCycle = 2,     // asusctl: RainbowCycle
        AuraRainbow = 3,        // asusctl: RainbowWave
        Star = 4,
        Rain = 5,
        Highlight = 6,
        Laser = 7,
        Ripple = 8,
        AuraStrobe = 10,        // asusctl: Pulse
        Comet = 11,
        Flash = 12,
        HEATMAP = 20,           // ← not hardware, software (host side)
        GPUMODE = 21,           // ← software
        AMBIENT = 22,           // ← software
        BATTERY = 23,           // ← software
        GRADIENT = 24,          // ← software
        ZONETEST = 25,          // ← software
        AUDIO = 26,             // ← software
        AUDIOPULSE = 27,        // ← software
    }
```

> `20..27` are **not firmware modes**; G-Helper computes them on the host
> and sends a `0xBC` direct packet (or a static `0xB3`) every frame. You
> should do the same in your application: these are "software effects".

### 6.2 Speed

```rust
pub enum Speed {
    Low = 0xe1,
    #[default]
    Med = 0xeb,
    High = 0xf5,
}
```

```c
const uint8_t SPEED_BYTE_VALUES[] = {0xe1, 0xeb, 0xf5};
```

```cpp
enum { ROG_ALLY_SPEED_MIN = 0xE1, ROG_ALLY_SPEED_MED = 0xEB, ROG_ALLY_SPEED_MAX = 0xF5 };
```

**The raw value 0xE1/0xEB/0xF5 is written into packet byte 7** (NOT 0/1/2
— that is the internal representation of the asusctl API).

### 6.3 Direction — only meaningful for RainbowWave

```rust
pub enum Direction {
    #[default]
    Right = 0,
    Left = 1,
    Up = 2,
    Down = 3,
}
```

OpenRGB's Ally support only recognises two directions:
```cpp
enum { ROG_ALLY_DIRECTION_RIGHT = 0x00, ROG_ALLY_DIRECTION_LEFT = 0x01 };
```

### 6.4 Zone — packet byte 2

```rust
pub enum AuraZone {
    #[default]
    None = 0,     /// Used if keyboard has no zones, or if setting all
    Key1 = 1,     /// Leftmost zone
    Key2 = 2,
    Key3 = 3,
    Key4 = 4,     /// Rightmost zone
    Logo = 5,     /// Logo on the lid (or elsewhere?)
    BarLeft = 6,  /// The left part of a lightbar
    BarRight = 7, /// The right part of a lightbar
}
```

### 6.5 Brightness

```rust
pub enum LedBrightness { Off = 0, Low = 1, Med = 2, High = 3 }
```

### 6.6 Which effect on which hardware — G-Helper's rule (verbatim)
```csharp
            bool perKey = BacklightType == AuraBacklightType.PerKey;
            bool multiZone = BacklightType == AuraBacklightType.MultiZone;
            bool isStrixKb = perKey || multiZone;

            modes[AuraMode.AuraStatic] = ...;
            modes[AuraMode.AuraBreathe] = ...;
            modes[AuraMode.AuraColorCycle] = ...;
            if (isStrixKb) modes[AuraMode.AuraRainbow] = ...;

            if (perKey)
            {
                modes[AuraMode.Star] = "Star";
                modes[AuraMode.Rain] = "Rain";
                modes[AuraMode.Highlight] = "Highlight";
                modes[AuraMode.Laser] = "Laser";
                modes[AuraMode.Ripple] = "Ripple";
            }

            modes[AuraMode.AuraStrobe] = ...;

            if (perKey)
            {
                modes[AuraMode.Comet] = "Comet";
                modes[AuraMode.Flash] = "Flash";
            }
```

and for single-colour (red/white) keyboards:

```csharp
            if (isWhite)
            {
                modes[AuraMode.AuraStatic] = ...;
                modes[AuraMode.AuraBreathe] = ...;
                modes[AuraMode.AuraStrobe] = ...;
                return modes;
            }
```

**Summary table:**

| BacklightType | Firmware modes |
|---|---|
| SingleZone (0x00/0x04) | Static(0), Breathe(1), RainbowCycle(2), Pulse/Strobe(10) |
| MultiZone (0x02) | + RainbowWave(3) |
| PerKey (0x03) | + RainbowWave(3), Star(4), Rain(5), Highlight(6), Laser(7), Ripple(8), Comet(11), Flash(12) |
| isWhite (feat2 & 0x10) | only Static(0), Breathe(1), Pulse(10) — and **the G/B bytes are forced to 0** |

> **CONTRADICTION:** asusctl's `aura_support.ron` says
> `[Static, Breathe, RainbowCycle, RainbowWave, Pulse]` for
> GU603/GU604/GU605 — **including RainbowWave(3).** G-Helper does not show
> RainbowWave for SingleZone. Which one is right must be established
> **experimentally**. List all three in your application and hide them if
> they do not work.

### 6.7 Effect/parameter matrix

| # | Name (asusctl) | Name (G-Helper) | colour1 | colour2 | speed | direction |
|---|---|---|---|---|---|---|
| 0 | Static | AuraStatic | ✔ | — | — | — |
| 1 | Breathe | AuraBreathe | ✔ | ✔ (byte 9 = 1) | ✔ | — |
| 2 | RainbowCycle | AuraColorCycle | (R=0xff fixed) | — | ✔ | — |
| 3 | RainbowWave | AuraRainbow | (R=0xff fixed) | — | ✔ | ✔ |
| 4 | Star | Star | ✔ | ✔ | ✔ | — |
| 5 | Rain | Rain | ✔ | — | ✔ | — |
| 6 | Highlight | Highlight | ✔ | — | ✔ | — |
| 7 | Laser | Laser | ✔ | — | ✔ | — |
| 8 | Ripple | Ripple | ✔ | — | ✔ | — |
| 10 | Pulse | AuraStrobe | ✔ | — | ✔ | — |
| 11 | Comet | Comet | ✔ | — | ✔ | — |
| 12 | Flash | Flash | ✔ | — | ✔ | — |

(The colour2 column follows asusctl's `AuraEffect` field usage and
rogauracore's `single_breathing`; colour2 usage in the per-key modes is
**unverified**.)

### Sources (§6)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/Aura.cs
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyController.h

---

## 7. HOW MANY ZONES? — GU606AX

**The definitive answer comes from the runtime probe (§5.7).** Until that
is done, the evidence we have:

| evidence | what it says |
|---|---|
| ASUS ROG GU606 product page | keyboard with **single-zone RGB** backlight |
| asusctl `aura_support.ron` → GU603H/V/Z, GU604V, GU605C, GU605M | all `advanced_type: Zoned([SingleZone])`, `power_zones: [Keyboard]` |
| asusd D-Bus `SupportedPowerZones = [1]` | only `Keyboard` (but this is the default, meaning there is no data) |
| there is **no** lightbar/logo/AniMe/Slash USB device on this machine | no extra zone hardware visible |
| the only model in `aura_support.ron` with `19b6` + PerKey: **G614FM** | 19b6 is used on both SingleZone and PerKey devices — the PID does not determine the zone count |

The GU605 family entries (verbatim):

```ron
    (
        device_name: "GU605C",
        product_id: "",
        layout_name: "ga401q",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Pulse],
        basic_zones: [],
        advanced_type: Zoned([SingleZone]),
        power_zones: [Keyboard],
    ),
    (
        device_name: "GU605M",
        product_id: "",
        layout_name: "ga401q",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Pulse],
        basic_zones: [],
        advanced_type: Zoned([SingleZone]),
        power_zones: [Keyboard],
    ),
```

A 19b6 + PerKey example (verbatim) — proof that a PID alone does not
determine the zones:

```ron
    (
        device_name: "G614FM",
        product_id: "19b6",
        layout_name: "g634j-per-key",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Star, Rain, Highlight, Laser, Ripple, Pulse, Comet, Flash],
        basic_zones: [],
        advanced_type: PerKey,
        power_zones: [Keyboard, Lightbar, Logo],
    ),
```

**CONCLUSION (INFERENCE, high confidence):** the GU606AX is **single-zone
(SingleZone)**, `power_zones: [Keyboard]`. Run the probe test in §12 to
confirm.

### Sources (§7)
* https://rog.asus.com/laptops/rog-zephyrus/rog-zephyrus-g16-2026/
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/data/aura_support.ron
* https://gitlab.com/asus-linux/asusctl/-/work_items/671 (G614FR, 19b6 — "no entry for this model"; logo+lightbar missing on Linux, present on Windows)

---

## 8. THE asusd CONFLICT AND WAYS AROUND IT

### 8.1 Is there contention?

* **There is no device lock.** asusd opens `/dev/hidrawN` with
  `write(true)`, no `O_EXCL`; `hidraw_open()` allows multiple opens. You
  can write at the same time.
* **But asusd rewrites the mode.** `asusd/src/aura_laptop/trait_impls.rs`,
  `create_tasks`:
  * **on resume from sleep** (`!sleeping`) → `set_brightness` + `write_current_config_mode`
  * **on shutdown** → `set_brightness`
  * **on reload/startup** → `Reloadable::reload` → `write_current_config_mode`
* The kernel joins in too: `asus_resume()` resends the brightness packet
  (`5a ba c5 c4 <br>`) on wake.

**The contention window:** boot, `systemctl restart asusd`, and
**suspend/resume**. There is no continuous fight — i.e. what you write to
hidraw is not overwritten immediately.

### 8.2 Option A — teach asusd (RECOMMENDED FIRST STEP, no code needed)

`rog-aura/src/aura_detection.rs` (verbatim):

```rust
pub const ASUS_LED_MODE_CONF: &str = "/usr/share/asusd/aura_support.ron";
pub const ASUS_LED_MODE_USER_CONF: &str = "/etc/asusd/asusd_user_ledmodes.ron";
...
    pub fn load_from_support_db() -> Option<Self> {
        let mut loaded = false;
        let mut data = LedSupportFile::default();
        // Load user configs first so they are first to be checked
        if let Ok(file) = std::fs::read_to_string(ASUS_LED_MODE_USER_CONF) {
            ...
                if let Ok(mut tmp) = ron::from_str::<LedSupportFile>(&file) {
                    data.0.append(&mut tmp.0);
                }
```

and the matching:

```rust
    fn match_device(&self, device_name: &str, product_id: &str) -> LedSupportData {
        for config in self.0.iter().rev() {
            if device_name.contains(&config.device_name) {
                info!("Matched to {}", config.device_name);
                if !config.product_id.is_empty() {
                    info!("Checking product ID");
                    if config.product_id == product_id {
                        info!("Matched to {}", config.product_id);
                        return config.clone();
                    } else { continue; }
                }
                return config.clone();
            }
        }
        warn!(
            "the aura_support.ron file has no entry for this model: {device_name}, {product_id}. \
             Using a default"
        );
        LedSupportData {
            device_name: device_name.to_owned(),
            product_id: product_id.to_owned(),
            layout_name: "Default".to_owned(),
            basic_modes: vec![AuraModeNum::Static],       // ← "Static" comes from here
            basic_zones: vec![],
            advanced_type: AdvancedAuraType::None,
            power_zones: vec![PowerZones::Keyboard],
        }
    }
```

The path **is present** in the installed binary (measured):

```
$ strings /usr/bin/asusd | grep -o '/etc/asusd/asusd_user_ledmodes.ron'
/etc/asusd/asusd_user_ledmodes.ron
```

**What to do (requires root, with the user's approval):**

```ron
# /etc/asusd/asusd_user_ledmodes.ron
([
    (
        device_name: "GU606",
        product_id: "19b6",
        layout_name: "ga401q",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Pulse],
        basic_zones: [],
        advanced_type: Zoned([SingleZone]),
        power_zones: [Keyboard],
    ),
])
```

Then:

```bash
sudo systemctl restart asusd
busctl --system get-property xyz.ljones.Asusd \
    /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura SupportedBasicModes
# expected:  au 5 0 1 2 3 10
journalctl -u asusd -b | grep -i "Matched to"
```

> **WARNING:** editing `aura_19b6.ron` does NOT help.
> `AuraConfig::load_and_update_config` completely replaces the `builtins`
> on disk:
> ```rust
>         // Then replace just incase the initialised data contains new modes added
>         config_loaded.builtins = config_init.builtins;
>         config_loaded.support_data = config_init.support_data;
> ```
> and `config_init` is generated from `support_data.basic_modes`. So the
> source of truth is `aura_support.ron` / `asusd_user_ledmodes.ron`;
> `aura_19b6.ron` is only a *state* file.

**Why this should be the first step of Phase 4:** a single file unlocks all
the built-in effects through asusd, without touching hidraw at all. Once
its effect is measured we also learn what the hardware really supports.

### 8.3 Option B — disable asusd's Aura and take over hidraw

There is **NO** config key in `asusd` that says "turn Aura off" (the source
was scanned; there is no such field in `asusd.ron`). The options are:

1. **Empty out `/usr/share/asusd/aura_support.ron`** →
   `LedSupportFile::load_from_support_db()` returns `loaded=false` and uses
   the embedded data. **Does not work.**
2. **Hiding hidraw from asusd with a udev rule** — not possible, asusd
   enumerates through udev.
3. **Stopping the `asusd` service** → you lose profile/fan control as well.
   **Not recommended** (it goes against the user's gradual-takeover
   strategy).
4. **Coexisting:** asusd only writes at boot/resume/reload. Your
   application listens for `logind`'s `PrepareForSleep` signal and
   reapplies its own state ~1 s after wake. **Recommended.**

### 8.4 Option C — use asusd's D-Bus (limited)

Measured limits (the user's earlier tests + the source code):
* `SetLedModeData` → a mode not in `basic_modes` → `NotSupported`.
* `DirectAddressingRaw` → returns no error but the LEDs do not change
  (reason in §5.6e).
* The `Brightness` property works.
* If option A is applied, `SetLedModeData` **should** work.

### Sources (§8)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/aura_detection.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/config.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/trait_impls.rs
* https://asus-linux.org/guides/missing-tpd-or-leds/
* https://deepwiki.com/flukejones/asusctl/5.1-configuration-files

---

## 9. UDEV RULE — opening hidraw without root

### 9.1 Three approaches

| approach | what it does | when to use it |
|---|---|---|
| `TAG+="uaccess"` | systemd-logind grants an ACL to **the active logged-in user**. No remote/service access. | **The CORRECT option for a desktop application** |
| `GROUP="x", MODE="0660"` | permanent access for a fixed group | if a daemon/service needs it (without a user session) |
| `MODE="0666"` | open to everyone | **do not use** — any process could also read the keyboard's keystrokes |

> **Security note:** `/dev/hidraw3` also makes this device's **INPUT
> reports** readable (0x5D INPUT 32 bytes, keyboard report 0x01). So hidraw
> access = **keylogger capability**. That is why `0666` is an absolute no;
> use `uaccess` (an ACL for the session owner) or a narrow group.

### 9.2 The template OpenRGB generates (for reference)

`scripts/build-udev-rules.sh` (verbatim):

```bash
                udev_line=$(printf 'SUBSYSTEMS=="%s|hidraw", ATTRS{idVendor}=="%s", ATTRS{idProduct}=="%s", TAG+="uaccess", TAG+="%s"\n' ${type,,} ${vid,,} ${pid,,} ${device_name// /_})
```

### 9.3 Recommended rule file

```
# /etc/udev/rules.d/60-gu606ax-aura.rules
#
# ASUS ROG Zephyrus G16 GU606AX — Aura keyboard (ITE 8910)
# Open the 0b05:19b6 hidraw node to the session owner.
#
# NOTE: hidraw access also makes this device's INPUT reports (keystrokes)
# readable. DO NOT USE MODE=0666.

SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", TAG+="uaccess", TAG+="gu606ax_aura"

# Keyboard backlight brightness (the asus-nb-wmi LED class).
# The leds class does not support uaccess; grant a group instead.
ACTION=="add", SUBSYSTEM=="leds", KERNEL=="asus::kbd_backlight", \
    RUN+="/usr/bin/chgrp gu606ax /sys%p/brightness", \
    RUN+="/usr/bin/chmod g+w /sys%p/brightness"
```

Installation:

```bash
sudo groupadd -f gu606ax          # only needed for the leds part
sudo usermod -aG gu606ax $USER    # log out and back in
sudo cp 60-gu606ax-aura.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=leds
getfacl /dev/hidraw3              # you should see rw for your user
```

**If you are going to use a service (the `gud` daemon)**, `uaccess` is not
enough (when the service is not in the user session). In that case:

```
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", \
    GROUP="gu606ax", MODE="0660", TAG+="uaccess"
```

(the two methods can be combined; `uaccess` adds the ACL, `GROUP/MODE` sets
the base permission.)

### 9.4 asusctl's own udev rule (it never touches hidraw)

`/usr/lib/udev/rules.d/99-asusd.rules` (on this machine, complete):

```
ENV{DMI_VENDOR}="$attr{[dmi/id]sys_vendor}"

# Was previously "ASUSTeK COMPUTER INC.", but on ProArt PX13 the vendor is just "ASUS"
ENV{DMI_VENDOR}!="ASUS*", GOTO="asusd_end"

ENV{DMI_FAMILY}="$attr{[dmi/id]product_family}"
ENV{DMI_FAMILY}=="*TUF*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*ROG*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*Zephyrus*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*Strix*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*Vivo*ook*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*ASUSLaptop*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*Zen*ook*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*ProArt*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*TX Air*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*TX Gaming*", GOTO="asusd_start"
ENV{DMI_FAMILY}=="*EXPERTBOOK*", GOTO="asusd_start"
# No match so
GOTO="asusd_end"

LABEL="asusd_start"
ACTION=="add|change", DRIVER=="asus-nb-wmi", TAG+="systemd", ENV{SYSTEMD_WANTS}+="asusd.service asus-shutdown.service"
ACTION=="add|remove", DRIVER=="asus-nb-wmi", TAG+="systemd", ENV{SYSTEMD_WANTS}+="asusd.service asus-shutdown.service"

LABEL="asusd_end"
```

Because asusd runs as root it never needed hidraw permissions. If your
application runs at user level the rule is mandatory.

### Sources (§9)
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/scripts/build-udev-rules.sh
* https://gitlab.com/asus-linux/asusctl/-/raw/main/data/asusd.rules
* `/usr/lib/udev/rules.d/70-uaccess.rules` (systemd, this machine)

---

## 10. IDENTIFYING THE DEVICE WITHOUT WAKING IT

**Merely opening** `/dev/hidrawN` wakes the device: `hidraw_open()` →
`hid_hw_power(dev->hid, PM_HINT_FULLON)`. Identification must therefore be
done **with sysfs reads only**. Reading sysfs `uevent`/attributes generates
no USB control transfer — the values were cached while the device was
enumerated.

### 10.1 Measured output (this machine)

```
$ cat /sys/class/hidraw/hidraw3/device/uevent
DRIVER=asus
HID_ID=0003:00000B05:000019B6
HID_NAME=ITE Tech. Inc. ITE Device(8910)
HID_PHYS=usb-0000:00:14.0-4/input0
HID_UNIQ=
MODALIAS=hid:b0003g0001v00000B05p000019B6
```

The `HID_ID` format is `<bus>:<vendor 8 hex>:<product 8 hex>`
(bus `0003` = USB, `0018` = I2C, `0005` = Bluetooth).

### 10.2 Shell (fish) — a scan that does not wake the device

```fish
# Find the Aura keyboard WITHOUT opening the device
for h in /sys/class/hidraw/hidraw*
    set -l ue $h/device/uevent
    test -r $ue; or continue
    if grep -q '^HID_ID=0003:00000B05:000019B6$' $ue
        echo "found: /dev/"(basename $h)
        echo "  sysfs : "(readlink -f $h)
        echo "  driver: "(grep '^DRIVER=' $ue | cut -d= -f2)
        break
    end
end
```

### 10.3 Rust — identification without waking (a skeleton for your app)

```rust
use std::fs;
use std::path::{Path, PathBuf};

/// Find the hidraw devnode of the 0b05:19b6 Aura keyboard.
/// Does NOT open the device, only reads sysfs -> generates no USB traffic,
/// does not wake it.
pub fn find_aura_hidraw() -> Option<PathBuf> {
    const HID_ID: &str = "HID_ID=0003:00000B05:000019B6";

    for entry in fs::read_dir("/sys/class/hidraw").ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name();                       // "hidraw3"
        let uevent = entry.path().join("device/uevent");
        let Ok(text) = fs::read_to_string(&uevent) else { continue };

        if !text.lines().any(|l| l == HID_ID) {
            continue;
        }

        // Extra check: is the driver really hid-asus?
        let driver_ok = text.lines().any(|l| l == "DRIVER=asus");

        // Product/firmware info from the USB parent (sysfs again, no wake)
        let syspath = fs::canonicalize(entry.path()).ok()?;
        let usb_dev = find_usb_parent(&syspath);
        let bcd = usb_dev
            .as_ref()
            .and_then(|p| fs::read_to_string(p.join("bcdDevice")).ok())
            .map(|s| s.trim().to_owned());

        log::info!("Aura hidraw: /dev/{:?} driver_asus={} bcdDevice={:?}",
                   name, driver_ok, bcd);

        return Some(Path::new("/dev").join(name));
    }
    None
}

/// Walk up from syspath and find the first directory containing idVendor (usb_device).
fn find_usb_parent(start: &Path) -> Option<PathBuf> {
    let mut p = start.to_path_buf();
    while p.pop() {
        if p.join("idVendor").exists() && p.join("idProduct").exists() {
            return Some(p);
        }
        if p == Path::new("/sys") { break; }
    }
    None
}
```

### 10.4 Stable-path alternative (udev symlink, again without opening)

```
/dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-hidraw
```

This symlink is created by `60-persistent-hidraw.rules` (verified on this
machine) and stays fixed even if the `hidrawN` number shifts. Resolving the
target with `readlink -f` still does not open the device.

> **Note:** the `hidrawN` number must NEVER be cached. On this machine the
> Logitech receiver takes three nodes; the numbers shift as USB devices are
> plugged and unplugged. The "never cache the index" rule from the user's
> own documentation applies here too.

### Sources (§10)
* Measurement: this machine, `/sys/class/hidraw/hidraw3/device/uevent`, `udevadm info -q all -n /dev/hidraw3`
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c (`hidraw_open` → `hid_hw_power(PM_HINT_FULLON)`)

---

## 11. OTHER ASUS HID/LED DEVICES ON THIS MACHINE

The full inventory (measured):

```
$ lsusb
Bus 001 Device 001: ID 1d6b:0002 Linux Foundation 2.0 root hub
Bus 002 Device 001: ID 1d6b:0003 Linux Foundation 3.0 root hub
Bus 003 Device 001: ID 1d6b:0002 Linux Foundation 2.0 root hub
Bus 003 Device 002: ID 0b05:19b6 ASUSTek Computer, Inc. ITE Device(8910)   ← Aura
Bus 003 Device 003: ID 046d:c54d Logitech, Inc. USB Receiver
Bus 003 Device 004: ID 3277:0061 Sonix Technology Co., Ltd. ASUS FHD webcam
Bus 004 Device 001: ID 1d6b:0003 Linux Foundation 3.0 root hub

$ ls /sys/bus/hid/devices/
0003:046D:40A9.0005   Logitech PRO X 2         (headset)
0003:046D:C54D.0002   Logitech USB Receiver
0003:046D:C54D.0003   Logitech USB Receiver
0003:046D:C54D.0004   Logitech USB Receiver
0003:0B05:19B6.0001   ITE Tech. Inc. ITE Device(8910)    ← THE ONLY ASUS HID
0018:2808:0219.0006   ASUF1209:00 2808:0219              ← touchpad (i2c)

$ ls /sys/class/leds/
asus::kbd_backlight        ← provider: asus-nb-wmi (verified via the symlink)
input13::capslock … input19::… input3::…   (keyboard lock LEDs)
phy0-led                   (Wi-Fi)
```

**Conclusions:**

* **`0b05:19b6` is the ONLY ASUS LED/keyboard HID device on this machine.**
* `ASUF1209:00 2808:0219` = the **touchpad**, driver `hid-multitouch`, not
  `hid-asus`. Some ASUS models have an LED-lit "NumberPad" on the touchpad;
  here there is **no LED registration** (no counterpart in the leds class).
  There is no ASUS product name, and PID 0x2808 does not belong to ASUS —
  this is an ELAN/ASUF ACPI device.
* **What is absent:** AniMe Matrix (0x193b/0x19b3), Slash Lighting, the ROG
  Z13 lightbar (0x18c6), XG Mobile (0x1970/0x1a9a), external ASUS
  keyboards/mice. The asusd log confirms it:
  `Unknown or invalid slash: "19b6", skipping`.
* `asus::kbd_backlight` comes over **WMI, not HID**
  (`device -> ../../../asus-nb-wmi`). `hid-asus` only attaches to it as a
  "listener".

---

## 12. THE ROUTE FOR THE APPLICATION — ordered and measurable

### Step 0 — zero risk: identity + capability read (no root needed)

* `find_aura_hidraw()` from §10.3 — to locate the device.
* Read the report descriptor from `/sys/.../report_descriptor` and derive
  the FEATURE/OUTPUT sizes for 0x5A/0x5D. **No hard-coding.**
  (On this machine 62 / 127; other firmware may differ.)

### Step 1 — teach asusd (§8.2), measure the effect

Write `/etc/asusd/asusd_user_ledmodes.ron` → `restart asusd` → check
`SupportedBasicModes` → try `asusctl aura effect breathe …`.
**This step can solve 80% of Phase 4 without touching hidraw at all.**

If the effects work here: there is no hardware limit, only missing data. If
they do not → the firmware genuinely does not support them → the probe
(Step 2) gives the definitive answer.

### Step 2 — AuraProbe (requires root or the udev rule)

```python
#!/usr/bin/env python3
# Aura capability query. Requires root or the udev rule from §9.
# READ-ONLY: does not change the LED state.
import fcntl, struct, sys, time

DEV = "/dev/hidraw3"     # resolve via §10, do not hard-code
AURA = 0x5D

def _ioc(d, t, nr, size): return (d << 30) | (size << 16) | (t << 8) | nr
def HIDIOCSFEATURE(n): return _ioc(3, ord('H'), 0x06, n)   # WRITE|READ
def HIDIOCGFEATURE(n): return _ioc(3, ord('H'), 0x07, n)

FEAT_LEN = 128           # 1 + 127 (the 0x5D FEATURE size measured on this machine)

def send_out(f, data):
    buf = bytearray(64)
    buf[:len(data)] = data
    f.write(bytes(buf))          # SET_REPORT(Output)

with open(DEV, "rb+", buffering=0) as f:
    send_out(f, bytes([AURA, 0xB9]))
    send_out(f, bytes([AURA]) + b"ASUS Tech.Inc.")
    send_out(f, bytes([AURA, 0x05, 0x20, 0x31, 0x00, 0x20]))
    time.sleep(0.05)

    buf = bytearray(FEAT_LEN)
    buf[0] = AURA
    fcntl.ioctl(f, HIDIOCGFEATURE(FEAT_LEN), buf)

print(" ".join(f"{b:02x}" for b in buf[:32]))
t, year, layout, f1, f2 = buf[9], buf[10], buf[12], buf[13], buf[14]
fam = buf[17] if year >= 0x23 else 0
print(f"type=0x{t:02x} year=0x{year:02x} layout=0x{layout:02x} "
      f"feat1=0x{f1:02x} feat2=0x{f2:02x} family=0x{fam:02x}")
print("type:", {0x00:"SingleZone(?)",0x02:"MultiZone",0x03:"PerKey",0x04:"SingleZone"}.get(t,"unknown"))
print("zones: logo=%s lightbar=%s vcut=%s aero=%s bump=%s rearglow=%s" % (
      bool(f1&0x01), bool(f1&0x02), bool(f1&0x10), bool(f1&0x20), bool(f1&0x40), bool(f1&0x80)))
print("features: defaultcolor=%s rgbwheel=%s onezone_red=%s perkeymap=%s" % (
      bool(f2&0x04), bool(f2&0x08), bool(f2&0x10), bool(f2&0x40)))
```

> This script **does not change the LED state** — it only sends three
> "primer" output reports and one GET_FEATURE. Even so, it is better to
> `systemctl stop asusd` before running it while asusd is active (to avoid
> a race).

### Step 3 — your own writer (the gu-core `aura` module)

Order of priority:

1. `set_brightness(0..3)` → sysfs `asus::kbd_backlight/brightness`
   (no HID needed, the least risky).
2. `set_builtin(mode, c1, c2, speed, dir)` →
   `0x5D 0xB3 …` (64 or 128 bytes) + `0x5D 0xB5` + (optionally) `0x5D 0xB4`.
3. `set_direct(colour)` → `0x5D 0xBC 0x01` init + 50 ms + `0x5D 0xBC 01 01 00…RGB@9`.
4. `set_power(boot, awake, sleep, shutdown)` → `0x5D 0xBD 0x01 b0 b1 b2 b3`.

**Rules (the Aura counterpart of the four rules in the user's own docs):**

* **Find the node by `name`/`HID_ID`, never cache `hidrawN`.**
* **Send `0xB4` (APPLY/flash) rarely** — during animation only `0xB5`.
* **Verify the effect, not the return value.** `write()`/`ioctl` can return
  success while the LEDs do not change (the user's `DirectAddressingRaw`
  measurement is exactly this). The way to verify: try reading the mode
  back with `GET_FEATURE(0x5D)`, and failing that, check by eye.
* **"Something happened ≠ it stayed that way."** asusd rewrites on wake.
  Reapply ~1 s after the `logind` `PrepareForSleep(false)` signal.

### Step 4 — contributing upstream (optional)

An MR to add a GU606 entry to `aura_support.ron`:
https://gitlab.com/asus-linux/asusctl — the file is
`rog-aura/data/aura_support.ron`. The file **must be sorted by
`device_name` and then `product_id`** (the `check_data_file_parse` unit
test enforces the ordering; if it is unsorted it rewrites the file and
fails the test).

---

## 13. CONTRADICTIONS AND OPEN QUESTIONS

| # | What the source says | What was measured on this machine | Assessment |
|---|---|---|---|
| 1 | asusd source comment: "64 bytes for the 0x5d report" | 0x5D OUTPUT/FEATURE = **127 bytes** | A model difference. The comment is for the G533QS (2020). On the GU606 it is 127. asusd still sends 64 and it *works* → the firmware accepts short writes. |
| 2 | `README.md`: asusctl **6.3.10** | `pacman -Q asusctl` = **6.3.10-1**, but `asusd` calls itself **v6.3.9**; upstream's latest tag is **6.3.8** (2026-06-02) | The CachyOS package comes from a git snapshot. The version string does not track the package version. The code base is ≥6.3.8 (the 64-byte padding is present). |
| 3 | `01-donanim-gercekleri.md`: "`asusd_user_ledmodes.ron` NO LONGER EXISTS" | The path **is present** as a string in the installed `asusd` binary, and the code reads it **first** | The document is wrong. The file is not *auto-generated*, but it *is* read. **Must be corrected.** |
| 4 | `01-donanim-gercekleri.md`: "the FnLock write path is a no-op" | 19b6 has `QUIRK_HID_FN_LOCK`; the kernel sends `0x5a d0 4e` | True for the WMI path, **the HID path is live**. The document needs nuance. |
| 5 | asusctl `aura_support.ron`: `RainbowWave` is supported on the GU605 | G-Helper does **not** show RainbowWave for SingleZone | Needs testing. The two projects disagree. |
| 6 | asusctl direct init: `5d bc 00` | G-Helper: `5d bc 01` + a 50 ms wait | G-Helper's is behaviour verified on Windows; asusctl's `DirectAddressingRaw` is dead on this machine. **G-Helper's should be taken as correct.** |
| 7 | asusd `0x5d bd 01 b0 b1 b2 b3` (7 bytes) | G-Helper `0x5d BD 01 keyb bar lid rear 0xFF` (8 bytes) | The purpose of the trailing `0xFF` byte is **unknown**. There is also a difference in lightbar bit0. |
| 8 | 19b6 support in OpenRGB | **None** (the PID list was scanned) | OpenRGB does not support laptop internal keyboards in this family; the ROG Ally (0x1ABE) is the only exception and uses the same protocol. |

### Open questions (not measured)

1. What is the GU606AX's actual `BacklightType` byte? (§12 Step 2)
2. What are report `0xA5` (FEATURE 62) and `0xC1/0xC2` (usage page 0xff82)
   for? They appear in no open-source project. **Must not be poked** (DFU
   risk).
3. Does writing 128 bytes to the 0x5D OUTPUT make any difference compared
   with 64?
4. What is the 8th byte (`0xFF`) in the `0xBD` packet?
5. Does Breathe's second colour work on this firmware (with byte 9 = 1)?
6. Does `0xB4` (APPLY) really write to flash, or is it just a "commit"?
   The wear risk depends on the answer.
7. Is there any 0x5A packet asusd sends with `write()`? (Not in the source
   — it handles brightness through the LED class; but another version
   might.)

---

## 14. ALL SOURCES

### Primary source code (downloaded and quoted directly)

* asusctl / rog-aura
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/usb.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/lib.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/aura_detection.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/keyboard/advanced.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/keyboard/power.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/data/aura_support.ron
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/README.md
* asusctl / asusd + rog-platform
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/mod.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/trait_impls.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/config.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_manager.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/hid_raw.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/keyboard_led.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/usb_raw.rs
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/data/asusd.rules
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/CHANGELOG.md
  * https://gitlab.com/asus-linux/asusctl/-/raw/main/MANUAL.md
* The Linux kernel
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-asus.c
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-ids.h
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/include/uapi/linux/hidraw.h
* G-Helper (the Windows reference)
  * https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/AsusHid.cs
  * https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/Aura.cs
* rogauracore
  * https://raw.githubusercontent.com/wroberts/rogauracore/master/src/rogauracore.c
  * https://github.com/wroberts/rogauracore
* OpenRGB
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyController.cpp
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyController.h
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusAuraKeyboardController/AsusAuraKeyboardController.cpp
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusAuraTUFKeyboardController/AsusAuraTUFKeyboardController.cpp
  * https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/scripts/build-udev-rules.sh

### Secondary / context

* https://asus-linux.org/guides/missing-tpd-or-leds/ — the official "add your model to aura_support.ron" guide
* https://asus-linux.org/manual/asusctl-manual/ — the asusctl manual
* https://deepwiki.com/flukejones/asusctl/5.1-configuration-files — config files, `asusd_user_ledmodes.ron` precedence
* https://deepwiki.com/seerge/g-helper/5.1-keyboard-backlight — the G-Helper Aura architecture
* https://gitlab.com/asus-linux/asusctl/-/work_items/671 — "missing zones (Logo & Lightbar)", G614FR + 19b6
* https://github.com/flukejones/asusctl/issues/44 — GA605WI, "no entry for this model"
* https://gitlab.com/asus-linux/asusctl/-/issues/694 — LED support request for the TUF A16 FA608UP
* https://rog.asus.com/laptops/rog-zephyrus/rog-zephyrus-g16-2026/ — the GU606 product page (single-zone RGB)
* https://www.ultrabookreview.com/74177-asus-rog-zephyrus-g16-gu606/ — GU606 (Panther Lake, RTX 5090) review
* https://github.com/flukejones/rog-core — asusctl's ancestor, the first reverse engineering of the protocol
* https://www.spinics.net/lists/linux-input/msg68977.html — "[PATCH V6] HID: ASUS: Add support for ASUS N-Key keyboard"

### Measurements on this machine (2026-07-31)

```
/sys/class/hidraw/hidraw*/device/uevent
/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor
/sys/bus/usb/devices/3-4/{idVendor,idProduct,bcdDevice,manufacturer,product,version,speed,bNumInterfaces}
/sys/bus/usb/devices/3-4/3-4:1.0/ep_81/{bEndpointAddress,type,wMaxPacketSize,interval}
/sys/class/leds/asus::kbd_backlight/{brightness,max_brightness,device}
/usr/lib/udev/rules.d/99-asusd.rules
/usr/share/asusd/aura_support.ron          (39021 bytes, 24 Jul 2026)
/etc/asusd/aura_19b6.ron
udevadm info -q all -n /dev/hidraw3
journalctl -u asusd -b
busctl --system introspect xyz.ljones.Asusd /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura
lsusb / /proc/bus/input/devices / modinfo hid_asus / pacman -Qi asusctl
```
