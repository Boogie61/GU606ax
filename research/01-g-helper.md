# G-Helper deep dive — for the GU606AX control application

> Research date: **2026-07-31**
> Source: `github.com/seerge/g-helper` — shallow clone, commit
> `24370109c8e8523dcc56c2152eb5d10df1bfb878` (*"CPU Cores adjustments for all
> devices"*, 2026-07-31 19:04 +0200). So this is **code from that same day**, not an archive.
> Additional sources: mainline `asus-wmi.c`, `asus-wmi.h`, asusctl `rog-aura`,
> `utajum/g-helper-linux`, GitHub issue/discussion API.
> Live measurements taken on this machine are marked `[MEASURED 2026-07-31]`.

---

## Summary

**The six most important findings in this document:**

1. **`/sys/kernel/debug/asus-nb-wmi/` exists and can make arbitrary DEVS/DSTS/`call` invocations.**
   The claim in the existing documents that *"there is no arbitrary WMI call on Linux — this is a ceiling"*
   is **incomplete**. Through debugfs, mainline `asus-wmi.c` lets you write
   `dev_id` + `ctrl_param` and read `dsts` / `devs` / `call`, giving you **an exact
   equivalent of G-Helper's DeviceGet/DeviceSet** (root required). On this machine `CONFIG_DEBUG_FS=y`
   and debugfs is mounted `[MEASURED]`. **But it has a limit:** you can only pass 2 dword
   arguments — the 16-byte fan curve and hysteresis payloads **will not fit**
   through it. Details: §12.1.

2. **The meaning of `pwmN_enable` is written BACKWARDS in the existing documents.** Kernel source and
   live reads say: **1 = custom curve active, 2 = automatic/firmware**, 3 = revert to the factory
   default. On this machine right now `pwm1_enable=2` `pwm2_enable=2`
   (custom curve off) `[MEASURED]`. If the application writes `2` it **turns the curve off**.
   Details: §12.2.

3. **G-Helper knows about the GU606 and carries GU606AX-specific data.** `GU606` is in the
   `IsSlashLong()` list → **35-segment Slash Lighting**; `GU606` is in the
   `IsChargeLimit6080()` list → **the charge limit is rounded to 60/80/100 only**;
   and the ICC color profile table has an entry for **exactly `GU606AX`**. Details: §10.

4. **Aura's HID packet format has been decoded and cross-verified.** G-Helper and
   asusctl's `rog-aura` crate produce **byte-for-byte the same packet**:
   `[0x5D, 0xB3, zone, mode, r1,g1,b1, speed, direction, flag, r2,g2,b2]`
   + `SET(0x5D,0xB5)` + `APPLY(0x5D,0xB4)`. This machine's `0x19B6` HID
   report descriptor declares **a 127-byte feature report for report 0x5D**
   `[MEASURED]` — so the hardware path is open, the only obstacle is asusd.
   Details: §8.

5. **The "minimum duty above 70 °C" rule is NOT a write-path safety measure.**
   `dymin = (x − 70) × 1.2` exists only in the graph drag / arrow-key code in
   `Fans.cs`; `SetFanCurve()` performs no such check when writing. So
   G-Helper's only thermal protection is **at the UI level**. Details: §4.5.

6. **The exact reason the fan curve "walks downward" is in the kernel source.**
   Reading is `percents[i] = 255 * buf[i+8] / 100`, writing is `100 * percents[i] / 255`.
   Integer division in both directions produces a lattice. The set of valid pwm values is:
   `{ floor(255*p/100) : p ∈ 0..100 }`. All eight points of this machine's factory
   curve land exactly on that lattice `[MEASURED]`. Details: §4.2.

**Other highlights:** G-Helper's "custom mode" model has 20 slots numbered 3–19 and
each mode leans on a *base* mode (0/1/2) (§5); GPU mode transitions between Ultimate and
anything else **force a reboot** (§6); there is a fourth profile the kernel never exposes,
`PerformanceManual = 4` (§5.2); the battery "one shot full charge"
logic reverts itself once it passes 99% (§7.2); the backbone of the UX is the tray
menu + the `Fn+F5` cycle + a toast notification (§9).

---

## 0. Method and source reliability

| what | how |
|---|---|
| G-Helper source | `git clone --depth 1` → 133 `.cs` files, `/tmp/.../gh` |
| Kernel source | `torvalds/linux/master` → `drivers/platform/x86/asus-wmi.c` (5491 lines), `include/linux/platform_data/x86/asus-wmi.h` |
| asusctl | `gitlab.com/asus-linux/asusctl` → `rog-aura/src/{usb,builtin_modes}.rs` |
| Issue/discussion | GitHub REST API (`/search/issues`, `/issues/{n}/comments`) |
| This machine | direct sysfs reads, `report_descriptor` hexdump |

**Nothing is invented.** Unknowns are marked "UNKNOWN" or "INFERENCE".

---

## 1. How G-Helper reaches the hardware on Windows

There is exactly one door: the **`\\.\ATKACPI`** device, a Windows device node opened by
the ASUS System Control Interface driver. Raw ACPI calls are sent to it via
`DeviceIoControl`.

```csharp
const string FILE_NAME  = @"\\.\\ATKACPI";
const uint   CONTROL_CODE = 0x0022240C;

const uint DSTS = 0x53545344;   // "DSTS" little-endian ASCII
const uint DEVS = 0x53564544;   // "DEVS"
const uint INIT = 0x54494E49;   // "INIT"
const uint WDOG = 0x474F4457;   // "WDOG"
```

### 1.1 The call frame (`CallMethod`)

```csharp
protected byte[] CallMethod(uint MethodID, byte[] args)
{
    byte[] acpiBuf = new byte[8 + args.Length];
    byte[] outBuffer = new byte[16];

    BitConverter.GetBytes((uint)MethodID).CopyTo(acpiBuf, 0);      // [0..3]  method name
    BitConverter.GetBytes((uint)args.Length).CopyTo(acpiBuf, 4);   // [4..7]  arg length
    Array.Copy(args, 0, acpiBuf, 8, args.Length);                  // [8..]   arguments

    Control(CONTROL_CODE, acpiBuf, outBuffer);
    return outBuffer;
}
```

### 1.2 Read / write / presence test

```csharp
public int DeviceGet(uint DeviceID)
{
    byte[] args = new byte[8];
    BitConverter.GetBytes((uint)DeviceID).CopyTo(args, 0);
    byte[] status = CallMethod(DSTS, args);
    return BitConverter.ToInt32(status, 0) - 65536;      // 0x10000 = the "presence" bit
}

public int DeviceSet(uint DeviceID, int Status, string? logName)
{
    byte[] args = new byte[8];
    BitConverter.GetBytes((uint)DeviceID).CopyTo(args, 0);
    BitConverter.GetBytes((uint)Status).CopyTo(args, 4);
    byte[] status = CallMethod(DEVS, args);
    return BitConverter.ToInt32(status, 0);              // 1 = OK
}

public int DeviceSet(uint DeviceID, byte[] Params, string? logName)   // multi-byte variant
{
    byte[] args = new byte[4 + Params.Length];
    BitConverter.GetBytes((uint)DeviceID).CopyTo(args, 0);
    Params.CopyTo(args, 4);
    byte[] status = CallMethod(DEVS, args);
    return BitConverter.ToInt32(status, 0);
}

public bool IsSupported(uint DeviceID)
{
    if (!_supportCache.TryGetValue(DeviceID, out bool supported))
    {
        supported = DeviceGet(DeviceID) >= 0;   // returns negative when the presence bit is absent
        _supportCache[DeviceID] = supported;
    }
    return supported;
}
```

**Critical detail — the `- 65536`:** the ASUS firmware sets bit 16 of the return value
as a "this device really exists" flag. Once G-Helper subtracts 65536,
unsupported IDs come out negative. The claim in the existing documents that *"25 of the
63 device IDs have a real body in this BIOS"* is the DSDT-side counterpart of this
mechanism (`Return(0xFFFFFFFE)` = absent, `Return(0x1000x)` = present).

### 1.3 Blind scan — `ScanRange()`

G-Helper's hidden treasure: a routine that scans for unknown device IDs.

```csharp
public string ScanRange()
{
    string logFile = %APPDATA%\GHelper\scan.txt;
    for (uint i = 0x00000000; i <= 0x00160000; i += 0x10000)
        for (uint j = 0x00; j <= 0xFF; j++)
        {
            uint id = i + j;
            byte[] buf = DeviceGetLarge(id);
            uint head = BitConverter.ToUInt32(buf, 0);
            if ((head & 0x10000) == 0) continue;         // skip when there is no presence bit

            bool extra = false;                           // anything past byte 4 means a buffer return
            for (int k = 4; k < buf.Length; k++)
                if (buf[k] != 0) { extra = true; break; }

            if (extra) w.WriteLine(id.ToString("X8") + ": BUF " + BitConverter.ToString(buf));
            else       w.WriteLine(id.ToString("X8") + ": " + (head - 0x10000));
        }
}

private byte[] DeviceGetLarge(uint DeviceID, int extraIn = 8, int outSize = 40)
{
    byte[] acpiBuf = new byte[8 + 4 + extraIn];
    byte[] outBuffer = new byte[outSize];
    BitConverter.GetBytes((uint)DSTS).CopyTo(acpiBuf, 0);
    BitConverter.GetBytes((uint)(4 + extraIn)).CopyTo(acpiBuf, 4);
    BitConverter.GetBytes((uint)DeviceID).CopyTo(acpiBuf, 8);
    Control(CONTROL_CODE, acpiBuf, outBuffer);
    return outBuffer;
}
```

Range scanned: `0x00000000`–`0x001600FF`, 22 × 256 = **5632 IDs**.

> **There is a Linux equivalent (§12.1):** a shell loop that writes `dev_id` and reads `dsts`
> performs the same scan. But the `outSize=40` buffer returns are invisible through debugfs —
> `show_dsts` only prints a single `u32`.

### 1.4 Debug panel — raw DEVS exposed to the user

`Extra.cs` → if `config.json` contains `"debug": 1`, a hidden panel appears:

```csharp
private void InitACPITesting()
{
    pictureScan.Visible = true;                 // ScanRange button (always visible)
    if (!AppConfig.Is("debug")) return;
    panelACPI.Visible = true;
    textACPICommand.Text = "110034";            // default: FanHysteresis
    textACPIParam.Text   = "0x0303";
    buttonACPISend.Click += ButtonACPISend_Click;
}

private void ButtonACPISend_Click(...)
{
    int deviceID = Convert.ToInt32(textACPICommand.Text, 16);
    int status   = Convert.ToInt32(textACPIParam.Text, textACPIParam.Text.Contains("x") ? 16 : 10);
    int result   = Program.acpi.DeviceSet((uint)deviceID, status, "TestACPI ...");
    labelACPITitle.Text = "ACPI DEVS Test : " + result.ToString();
}
```

**UX lesson:** the power user gets raw access, but it is hidden by default.
Do the same in your own application — `gu debug devs 0x00110034 0x0303`.

### 1.5 Event listening

There are two paths, both Windows-specific:

```csharp
// 1) ATK4001 named event + DeviceIoControl 0x222400 / 0x222408
public void RunListener()
{
    eventHandle = CreateEvent(IntPtr.Zero, false, false, "ATK4001");
    ...
    Control(0x222400, data, outBuffer);
    while (true) {
        WaitForSingleObject(eventHandle, Timeout.Infinite);
        Control(0x222408, new byte[0], outBuffer);
        int code = BitConverter.ToInt32(outBuffer);
    }
}
// comment in their own code: "still works only with asus optimization service on"

// 2) WMI event watcher (the one actually used)
watcher.Scope = new ManagementScope("root\\wmi");
watcher.Query = new WqlEventQuery("SELECT * FROM AsusAtkWmiEvent");
```

**Linux equivalent:** `asus-nb-wmi` translates these events into **input events**
through `sparse-keymap`. So they are read as `KEY_*` from `/dev/input/eventN`,
with no need for a separate WMI listener. ACPI netlink (`acpi_listen`)
also sees some of them.

---

## 2. Full device ID table — `AsusACPI.cs` (verbatim copy)

Below is `app/AsusACPI.cs` lines 39–188, **with nothing left out**.

```csharp
    public const uint UniversalControl = 0x00100021;

    public const int Airplane = 0x88;
    public const int KB_Light_Up = 0xc4;
    public const int KB_Light_Down = 0xc5;
    public const int Brightness_Down = 0x10;
    public const int Brightness_Up = 0x20;
    public const int KB_Sleep = 0x6c;

    public const int KB_TouchpadToggle = 0x6b;
    public const int KB_MuteToggle = 0x7c;
    public const int KB_FNlockToggle = 0x4e;

    public const int KB_DUO_PgUpDn = 0x4B;
    public const int KB_DUO_SecondDisplay = 0x6A;

    public const int Touchpad_Toggle = 0x6B;

    public const int ChargerMode = 0x0012006C;

    public const int ChargerUSB = 2;
    public const int ChargerBarrel = 1;

    public const uint CPU_Fan = 0x00110013;
    public const uint GPU_Fan = 0x00110014;
    public const uint Mid_Fan = 0x00110031;

    public const uint BatteryDischarge = 0x0012005A;

    public const uint StatusMode = 0x00090031;
    public const uint PowerSavingMode = 0x00090032;

    public const uint PerformanceMode = 0x00120075; // Performance modes
    public const uint VivoBookMode = 0x00110019; // Vivobook performance modes

    public const uint GPUEcoROG = 0x00090020;
    public const uint GPUEcoVivo = 0x00090120;

    public const uint GPUXGConnected = 0x00090018;
    public const uint GPUXG = 0x00090019;

    public const uint GPUMuxROG = 0x00090016;
    public const uint GPUMuxVivo = 0x00090026;

    public const uint BatteryLimit = 0x00120057;

    public const uint ScreenOverdrive = 0x00050019;
    public const uint ScreenMiniled1 = 0x0005001E;
    public const uint ScreenMiniled2 = 0x0005002E;
    public const uint ScreenFHD = 0x0005001C;
    public const uint ScreenHDRControl = 0x00050071;

    public const uint ScreenOptimalBrightness = 0x0005002A;
    public const uint ScreenInit = 0x00050011; // ?

    public const uint DevsCPUFan = 0x00110022;
    public const uint DevsGPUFan = 0x00110023;

    public const uint DevsCPUFanCurve = 0x00110024;
    public const uint DevsGPUFanCurve = 0x00110025;
    public const uint DevsMidFanCurve = 0x00110032;

    public const uint FanHysteresis = 0x00110034;
    public const int Temp_CPU = 0x00120094;
    public const int Temp_GPU = 0x00120097;

    public const int PPT_APUA0 = 0x001200A0;  // sPPT (slow boost limit) / PL2
    public const int PPT_EDCA1 = 0x001200A1;  // CPU EDC
    public const int PPT_TDCA2 = 0x001200A2;  // CPU TDC
    public const int PPT_APUA3 = 0x001200A3;  // SPL (sustained limit) / PL1

    public const int PPT_CPUB0 = 0x001200B0;  // CPU PPT on 2022 (PPT_LIMIT_APU)
    public const int PPT_CPUB1 = 0x001200B1;  // Total PPT on 2022 (PPT_LIMIT_SLOW)

    public const int PPT_GPUC0 = 0x001200C0;  // NVIDIA GPU Boost
    public const int PPT_APUC1 = 0x001200C1;  // fPPT (fast boost limit)
    public const int PPT_GPUC2 = 0x001200C2;  // NVIDIA GPU Temp Target (75.. 87 C)

    public const uint CORES_CPU = 0x001200D2; // Intel E-core and P-core configuration in a format 0x0[E]0[P]
    public const uint CORES_MAX = 0x001200D3; // Maximum Intel E-core and P-core availability
    public const uint CORES_MIN = 0x001200D4; // Minimum Intel E-core and P-core availability

    public const uint GPU_BASE  = 0x00120099;  // Base part GPU TGP
    public const uint GPU_POWER = 0x00120098;  // Additonal part of GPU TGP

    public const int APU_MEM = 0x000600C1;

    public const int TUF_KB_BRIGHTNESS = 0x00050021;
    public const int KBD_BACKLIGHT_OOBE = 0x0005002F;

    public const int TUF_KB = 0x00100056;
    public const int TUF_KB2 = 0x0010005a;

    public const int TUF_KB_STATE = 0x00100057;

    public const int MicMuteLed = 0x00040017;
    public const int SoundMuteLed = 0x0004001C;

    public const int SlateMode = 0x00120063;
    public const int TabletState = 0x00060077;
    public const int TentState = 0x00060062;
    public const int FnLock = 0x00100023;

    public const int ScreenPadToggle = 0x00050031;
    public const int ScreenPadBrightness = 0x00050032;

    public const int CameraShutter = 0x00060078;
    public const int CameraLed = 0x00060079;
    public const int StatusLed = 0x000600C2;

    public const int BootSound = 0x00130022;

    public const int Tablet_Notebook = 0;
    public const int Tablet_Tablet = 1;
    public const int Tablet_Tent = 2;
    public const int Tablet_Rotated = 3;

    public const int PerformanceBalanced = 0;
    public const int PerformanceTurbo = 1;
    public const int PerformanceSilent = 2;
    public const int PerformanceManual = 4;

    public const int GPUModeEco = 0;
    public const int GPUModeStandard = 1;
    public const int GPUModeUltimate = 2;

    public const int MinTotal = 5;

    public static int MaxTotal = 150;
    public static int DefaultTotal = 80;

    public const int MinCPU = 5;
    public static int MaxCPU = 100;
    public const int DefaultCPU = 80;

    public const int MinGPUBoost = 5;
    public static int MaxGPUBoost = 25;

    public static int MinGPUPower = 0;
    public static int MaxGPUPower = 70;

    public const int MinGPUTemp = 75;
    public const int MaxGPUTemp = 87;

    public const int PCoreMin = 4;
    public const int ECoreMin = 0;

    public const int PCoreMax = 16;
    public const int ECoreMax = 16;
```

### 2.1 The same table, with meaning + the Linux path

| ID | G-Helper name | What it does | Linux equivalent |
|---|---|---|---|
| `0x00010001` | — | HW switch | kernel `ASUS_WMI_DEVID_HW_SWITCH` |
| `0x00040017` | `MicMuteLed` | Microphone mute LED | kernel `MICMUTE_LED`, LED class |
| `0x0004001C` | `SoundMuteLed` | Audio mute LED | **NOT** in the kernel → debugfs |
| `0x00050011` | `ScreenInit` | `?` (G-Helper doesn't know either) | `ASUS_WMI_DEVID_BACKLIGHT` |
| `0x00050019` | `ScreenOverdrive` | Panel OD | `asus-armoury/panel_od` (meaningless on OLED) |
| `0x0005001C` | `ScreenFHD` | Panel resolution cap | `ASUS_WMI_DEVID_PANEL_HD` |
| `0x0005001E` | `ScreenMiniled1` | MiniLED mode | `ASUS_WMI_DEVID_MINI_LED_MODE` (absent on OLED) |
| `0x0005002E` | `ScreenMiniled2` | MiniLED mode v2 | `MINI_LED_MODE2` |
| `0x00050021` | `TUF_KB_BRIGHTNESS` | TUF keyboard brightness | `leds/asus::kbd_backlight` |
| `0x0005002A` | `ScreenOptimalBrightness` | ALS automatic brightness | `SCREEN_AUTO_BRIGHTNESS` |
| `0x0005002F` | `KBD_BACKLIGHT_OOBE` | Turn off Vivo OOBE mode | `ASUS_WMI_DEVID_OOBE` |
| `0x00050031` | `ScreenPadToggle` | ScreenPad on/off | `SCREENPAD_POWER` (absent on this machine) |
| `0x00050032` | `ScreenPadBrightness` | ScreenPad brightness | `SCREENPAD_LIGHT` |
| `0x00050071` | `ScreenHDRControl` | HDR control | **NOT** in the kernel; a **no-op** on this machine |
| `0x00060062` | `TentState` | Tent/lid flip | `LID_FLIP` |
| `0x00060077` | `TabletState` | Tablet mode | `LID_FLIP_ROG` |
| `0x00060078` | `CameraShutter` | Camera shutter | `CAMERA_LED_NEG` |
| `0x00060079` | `CameraLed` | Camera LED | `CAMERA_LED` |
| `0x000600C1` | `APU_MEM` | RAM allocated to the iGPU | `ASUS_WMI_DEVID_APU_MEM` (asus-armoury) |
| `0x000600C2` | `StatusLed` | Status LEDs | **NOT** in the kernel → debugfs |
| `0x00090016` | `GPUMuxROG` | MUX switch | `asus-armoury/gpu_mux_mode` |
| `0x00090018` | `GPUXGConnected` | Is XG Mobile attached | `EGPU_CONNECTED` |
| `0x00090019` | `GPUXG` | XG Mobile on/off | `ASUS_WMI_DEVID_EGPU` |
| `0x00090020` | `GPUEcoROG` | dGPU on/off (Eco) | `asus-armoury/dgpu_disable` |
| `0x00090026` | `GPUMuxVivo` | Vivobook MUX | `GPU_MUX_VIVO` |
| `0x00090031` | `StatusMode` | Mode indicator (0x02/0x03) | **NOT** in the kernel |
| `0x00090032` | `PowerSavingMode` | ? unused | **NOT** in the kernel |
| `0x00090120` | `GPUEcoVivo` | Vivobook eco | **NOT** in the kernel |
| `0x00100021` | `UniversalControl` | ? unused | — |
| `0x00100023` | `FnLock` | Fn lock | `ASUS_WMI_DEVID_FNLOCK`; a **no-op** on this machine |
| `0x00100056` | `TUF_KB` | TUF RGB (b4 packet) | `TUF_RGB_MODE` |
| `0x00100057` | `TUF_KB_STATE` | TUF RGB power state | `TUF_RGB_STATE` |
| `0x0010005A` | `TUF_KB2` | TUF RGB alternative | `TUF_RGB_MODE2` |
| `0x00110013` | `CPU_Fan` | Read CPU fan RPM (÷100) | hwmon `asus/fan1_input` |
| `0x00110014` | `GPU_Fan` | Read GPU fan RPM | hwmon `asus/fan2_input` |
| `0x00110019` | `VivoBookMode` | Vivobook perf mode | `THROTTLE_THERMAL_POLICY_VIVO` |
| `0x00110022` | `DevsCPUFan` | CPU fan **range** (min,max 0-255) | **NOT** in the kernel → debugfs (2 bytes fit!) |
| `0x00110023` | `DevsGPUFan` | GPU fan range | same |
| `0x00110024` | `DevsCPUFanCurve` | CPU 8-point curve (16 bytes) | hwmon `asus_custom_fan_curve` pwm1_* |
| `0x00110025` | `DevsGPUFanCurve` | GPU curve | hwmon pwm2_* |
| `0x00110031` | `Mid_Fan` | Mid fan RPM | hwmon fan3 (absent on this machine) |
| `0x00110032` | `DevsMidFanCurve` | Mid fan curve | hwmon pwm3_* |
| `0x00110034` | `FanHysteresis` | Fan hysteresis (up/down) | **NOT** in the kernel → debugfs (2 bytes fit) |
| `0x0012005A` | `BatteryDischarge` | Battery discharge W (÷100) | `BAT1/current_now × voltage_now` |
| `0x00120057` | `BatteryLimit` | Charge limit % | `BAT1/charge_control_end_threshold` |
| `0x00120063` | `SlateMode` | Keyboard dock state | `KBD_DOCK` |
| `0x0012006C` | `ChargerMode` | Adapter type (1=barrel, 2=USB) | `ASUS_WMI_DEVID_CHARGE_MODE` |
| `0x00120075` | `PerformanceMode` | **Profile (0/1/2/4)** | `platform-profile-N/profile` |
| `0x00120094` | `Temp_CPU` | CPU temperature | `coretemp/temp1_input` |
| `0x00120097` | `Temp_GPU` | **dGPU temperature** | **NOT** in the kernel → debugfs (§13.3!) |
| `0x00120098` | `GPU_POWER` | TGP extra part | `DGPU_SET_TGP` (armoury `nv_tgp`) |
| `0x00120099` | `GPU_BASE` | TGP base | `DGPU_BASE_TGP` (`nv_base_tgp` = 95) |
| `0x001200A0` | `PPT_APUA0` | sPPT / PL2 | `asus-armoury/ppt_pl2_sppt` (ENODEV) |
| `0x001200A1` | `PPT_EDCA1` | CPU EDC | **NOT** in the kernel |
| `0x001200A2` | `PPT_TDCA2` | CPU TDC | **NOT** in the kernel |
| `0x001200A3` | `PPT_APUA3` | SPL / PL1 | `ppt_pl1_spl` (ENODEV) |
| `0x001200B0` | `PPT_CPUB0` | CPU PPT (all-AMD) | `PPT_APU_SPPT` |
| `0x001200B1` | `PPT_CPUB1` | Total PPT | `PPT_PLAT_SPPT` |
| `0x001200C0` | `PPT_GPUC0` | NV Dynamic Boost | `nv_dynamic_boost` (ENODEV) |
| `0x001200C1` | `PPT_APUC1` | fPPT | `ppt_pl3_fppt` (ENODEV) |
| `0x001200C2` | `PPT_GPUC2` | NV temperature target 75–87 | `nv_temp_target` (ENODEV) |
| `0x001200D2` | `CORES_CPU` | **E/P core count `0x[E][P]`** | **NOT** in the kernel → debugfs |
| `0x001200D3` | `CORES_MAX` | E/P upper bound | **NOT** in the kernel |
| `0x001200D4` | `CORES_MIN` | E/P lower bound | **NOT** in the kernel |
| `0x00130022` | `BootSound` | Boot sound | `asus-armoury/boot_sound` = 0 ✔ |
| — | (in the kernel, not in G-Helper) | `MCU_POWERSAVE 0x001200E2`, `PROCESSOR_STATE 0x00120012`, `LID_RESUME 0x00120031`, `KEYSTONE 0x00120091`, `LIGHTBAR 0x00050025`, `ALS_ENABLE 0x00050001` | |

**Count check:** G-Helper has **63** `uint`/`int` device ID constants
(consistent with the number in the existing documents). The number of DEVIDs defined in the kernel's
`asus-wmi.h` is **66**; the intersection is large, but each side has entries the other lacks.

---

## 3. G-Helper's model-based constant table (only the GU606-relevant rows)

`AppConfig.cs` is one giant model-quirk table. The parts that concern the GU606:

```csharp
public static bool IsSlash()      => ContainsModel("GA403") || ContainsModel("GU605")
                                  || ContainsModel("GA605") || IsSlashLong();
public static bool IsSlashLong()  => ContainsModel("GA405") || ContainsModel("GU405")
                                  || ContainsModel("GU606") || ContainsModel("GX651");   // ← GU606
public static bool IsChargeLimit6080() =>
       ContainsModel("GU405") || ContainsModel("GU606") || ContainsModel("H760")         // ← GU606
    || ContainsModel("GA403") || ContainsModel("GU605") || ContainsModel("GA605")
    || ContainsModel("GA503R") || (IsTUF() && !(...));
public static bool DynamicBoost15() =>
       ... || ContainsModel("GU606AM") || ContainsModel("GU606AP");   // ← NO AX
public static bool DynamicBoost20() =>
       ContainsModel("GU605") || ContainsModel("GA605") || ContainsModel("GU405");  // no GU606
```

The **flags derived** for the GU606AX:

| flag | value | consequence |
|---|---|---|
| `IsSlashLong()` | **true** | Slash strip is **35 segments** |
| `IsSlash()` | **true** | → `IsOLED()`, `IsLampArray()`, `IsNoDirectRGB()` are all true |
| `IsNoDirectRGB()` | **true** | the per-key/direct 0xBC packet is **not used**, `AuraMessage` falls back to static |
| `IsLampArray()` | **true** | Dynamic Lighting (LampArray HID) is attempted on Windows |
| `IsOLED()` | **true** | flicker-free dimming and OLED maintenance paths are enabled |
| `IsChargeLimit6080()` | **true** | the charge limit cannot leave **60 / 80 / 100** |
| `DynamicBoost15/20()` | **false** | `MaxGPUBoost` stays at the default **25 W** |
| `IsIntelHX()` | false | `MaxTotal` stays at **150 W** (not 175) |
| `IsCPULight()` | false | `MaxTotal` is not lowered to 90 W |
| `IsFanRequired()` | false | (GU605 is listed, GU606 is not) |
| `IsPowerRequired()` | false | (GU605M is listed, GU606 is not) |
| `IsSleepReset()` | false | (GU605MI/MV/CR are listed) |
| `IsAnimeMatrix()` | false | no AniMe — **consistent** with the existing documents |
| `NoAura()` / `IsWhite()` | false | RGB is full color |
| `IsAlly()/IsTUF()/IsProArt()/IsVivoZenPro()` | false | the `isACPI` Aura path is **closed**, the HID path is open |

> **Note:** G-Helper's model detection comes from `Win32_ComputerSystem.Model`.
> The Linux equivalent is `/sys/class/dmi/id/product_name` (and `board_name`).

---

## 4. Fan curve logic — storage, units, safety

### 4.1 The 16-byte format

```
byte 0..7   → eight temperature points, °C (0-255, but in practice 20-100)
byte 8..15  → eight duty points, PERCENT (0-100)
```

Storage (`config.json`) — a **dash-separated hex string**:

```csharp
public static void SetFanConfig(AsusFan device, byte[] curve)
    => Set(GgetParamName(device), BitConverter.ToString(curve));   // "1E-3F-44-...-5A"

public static byte[] StringToBytes(string str)
{
    String[] arr = str.Split('-');
    byte[] array = new byte[arr.Length];
    for (int i = 0; i < arr.Length; i++) array[i] = Convert.ToByte(arr[i], 16);
    return array;
}

public static string GgetParamName(AsusFan device, string paramName = "fan_profile")
{
    int mode = Modes.GetCurrent();
    string name = device switch { GPU => "gpu", Mid => "mid", XGM => "xgm", _ => "cpu" };
    return paramName + "_" + name + "_" + mode;          // e.g. "fan_profile_cpu_1"
}
```

So the key is **per mode**: `fan_profile_cpu_0`, `fan_profile_gpu_1`, …
and `_3`, `_4`, … for custom modes. This solves the "every profile has its own curve"
model in a single line. Worth copying.

### 4.2 The unit clash — and the exact reason for the "the curve walks downward" finding in the existing documents

G-Helper works in **percent**. Linux hwmon exposes **0-255**.
The kernel does the conversion, and there is **integer division in both directions**:

```c
/* read: drivers/platform/x86/asus-wmi.c : fan_curve_copy_from_buf() */
data->percents[i] = 255 * buf[i + FAN_CURVE_POINTS] / 100;

/* write: fan_curve_write() */
arg3 += (100 * percents[i]     / 255) << shift;
arg4 += (100 * percents[i + 4] / 255) << shift;
return asus_wmi_evaluate_method5(ASUS_WMI_METHODID_DEVS,
                                 data->device_id, arg1, arg2, arg3, arg4, &ret);
```

Round-trip: `pwm → floor(100·pwm/255) → % → floor(255·%/100)`.
Only values in the set `{ floor(255·p/100) : p ∈ 0..100 }` survive unchanged.

**The first 30 elements of the lattice** (p = 0..29):
```
0  2  5  7 10 12 15 17 20 22 25 28 30 33 35 38 40 43 45 48 51 53 56 58 61 63 66 68 71 73
```

**The factory curves read live on this machine `[MEASURED 2026-07-31]`**
(`hwmon7` = `asus_custom_fan_curve`, `pwm1_enable=2`, `pwm2_enable=2`,
profile = `quiet`, fans at 2100/1900 RPM):

```
CPU (pwm1):  temp=  0  55  59  63  67  71  75  79
             pwm =  2  12  28  45  56  86 112 130
             % →    1   5  11  18  22  34  44  51     (all on the lattice ✔)

GPU (pwm2):  temp=  0  49  53  57  61  65  68  71
             pwm =  2  12  28  43  56  81 102 117
             % →    1   5  11  17  22  32  40  46     (all on the lattice ✔)
```

> **This independently confirms the finding in the existing documents that "all sixteen
> factory defaults are exactly `floor(percent × 255 / 100)`"** — and now
> the reason is known from the kernel source as well.
>
> Also note: **the first point is `temp=0, pwm=2`.** G-Helper's `FixFanCurve()`
> routine exists precisely to repair degenerate points of this kind (§4.4).

### 4.3 G-Helper's write path

```csharp
public int SetFanCurve(AsusFan device, byte[] curve)
{
    if (curve.Length != 16) return -1;
    if (curve.All(singleByte => singleByte == 0)) return -1;

    int fanScale = AppConfig.Get("fan_scale", 100);
    if (fanScale != 100 && device == AsusFan.CPU) Logger.WriteLine("Custom fan scale: " + fanScale);

    for (int i = 8; i < curve.Length; i++)
        curve[i] = (byte)(Math.Max((byte)0, Math.Min((byte)100, curve[i])) * fanScale / 100);

    switch (device)
    {
        case AsusFan.GPU: return DeviceSet(DevsGPUFanCurve, curve, "FanGPU");
        case AsusFan.Mid: return DeviceSet(DevsMidFanCurve, curve, "FanMid");
        default:          return DeviceSet(DevsCPUFanCurve, curve, "FanCPU");
    }
}
```

So on every write the duty is `clamp(0,100)` and then `× fan_scale / 100`.
**`fan_scale` is a hidden config key** — it scales the whole curve globally to make things
"a bit quieter". Worth putting into your own application.

**Fallback path** — if the curve write does not stick, only the min/max range is written:

```csharp
public int SetFanRange(AsusFan device, byte[] curve)
{
    if (curve.Length != 16) return -1;
    if (curve.All(b => b == 0)) return -1;

    byte min = (byte)(curve[8]  * 255 / 100);     // ← converts to 0-255 right here!
    byte max = (byte)(curve[15] * 255 / 100);
    byte[] range = { min, max };

    return device == AsusFan.GPU
        ? DeviceSet(DevsGPUFan, range, "FanRangeGPU")     // 0x00110023
        : DeviceSet(DevsCPUFan, range, "FanRangeCPU");    // 0x00110022
}
```

> **Note:** `DevsCPUFan/DevsGPUFan` (0x00110022/23) expect **0-255**, while
> `DevsCPUFanCurve/DevsGPUFanCurve` (0x00110024/25) expect **percent**.
> Two different endpoints of the ASUS firmware use two different units.
> This is the root of the "is it 0-255 or percent" confusion in the existing documents.

### 4.4 Reading and the mode swap — ASUS's swap

```csharp
public byte[] GetFanCurve(AsusFan device, int mode = 0)
{
    uint fan_mode;
    // because it's asus, and modes are swapped here
    switch (mode)
    {
        case 1: fan_mode = 2; break;      // Turbo  → firmware 2
        case 2: fan_mode = 1; break;      // Silent → firmware 1
        default: fan_mode = 0; break;     // Balanced → 0
    }
    ...
    return DeviceGetBuffer(DevsCPUFanCurve, fan_mode);
}
```

**The profile number and the fan-curve mode number are not the same.** On the `PerformanceMode`
device 1=Turbo and 2=Silent, whereas in the `Status` field of a fan curve read
1=Silent and 2=Turbo. The kernel performs the same swap (the `mode` computation inside
`fan_curve_get_factory_default`). In your own code, **never represent these two numberings
with the same enum.**

### 4.5 `FixFanCurve()` — verbatim copy

The routine that repairs broken/colliding factory curves. This is G-Helper's implementation of
the "temperatures must not decrease" rule from the existing documents:

```csharp
public static byte[] FixFanCurve(byte[] curve)
{
    if (curve.Length != 16) throw new Exception("Incorrect curve");

    var points = new Dictionary<byte, byte>();
    byte old = 0;

    for (int i = 0; i < 8; i++)
    {
        if (curve[i] <= old) curve[i] = (byte)Math.Min(100, old + 6); // preventing 2 points in same spot from default asus profiles
        points[curve[i]] = curve[i + 8];
        old = curve[i];
    }

    var pointsFixed = new Dictionary<byte, byte>();
    bool fix = false;

    int count = 0;
    foreach (var pair in points.OrderBy(x => x.Key))
    {
        if (count == 0 && pair.Key >= 40)
        {
            fix = true;
            pointsFixed.Add(30, 0);        // add a 30 °C/0% point to a curve that starts at 40 °C
        }

        if (count != 3 || !fix)
            pointsFixed.Add(pair.Key, pair.Value);
        count++;
    }

    count = 0;
    foreach (var pair in pointsFixed.OrderBy(x => x.Key))
    {
        int x = pair.Key;

        if (AppConfig.IsClampFanDots())
        {
            int minX = 30 + (count * 10);      // point i is locked into the [30+10i, 40+10i] range
            int maxX = minX + 10;
            x = Math.Max(minX, Math.Min(maxX, x));
        }

        curve[count] = (byte)x;
        curve[count + 8] = pair.Value;
        count++;
    }

    return curve;
}
```

`IsClampFanDots()` → `IsNotFalse("fan_clamp")`, i.e. **on by default**:
the eight points are confined to the boxes
`[30-40], [40-50], [50-60], [60-70], [70-80], [80-90], [90-100], [100-110]`.

### 4.6 The 70 °C rule — where it actually LIVES

```csharp
// app/Fans.cs:1456 (moving a point with the arrow keys)
newY = Math.Max(0, Math.Min(fansMax, newY));
double dymin = (newX - 70) * 1.2;
if (newY < dymin) newY = dymin;

// app/Fans.cs:1554 (dragging with the mouse)
if (dy < 0) dy = 0;
if (dy > fansMax) dy = fansMax;
dymin = (dx - 70) * 1.2;
if (dy < dymin) dy = dymin;
```

**Both are only in `Fans.cs` — that is, the graph UI.** None of the `SetFanCurve()`,
`AutoFans()`, or `AppConfig.SetFanConfig()` paths perform this check.

**Conclusion:** the statement *"G-Helper's only thermal safety rule is a minimum duty of
(temperature − 70) × 1.2 percent above 70 °C"* is **correct but incomplete** — the rule is
applied only while the user drags a point with the mouse or keyboard. A curve written by hand
into `config.json` or imported from elsewhere **does not pass through** this filter.

The numbers:

| temperature | minimum duty |
|---|---|
| ≤70 °C | 0 % |
| 75 °C | 6 % |
| 80 °C | 12 % |
| 85 °C | 18 % |
| 90 °C | 24 % |
| 95 °C | 30 % |
| 100 °C | 36 % |

**Recommendation for your own application:** put this rule on the **write path**, not in the UI.
If you leave it as a purely visual constraint the way `Fans.cs` does, a curve arriving over
D-Bus/CLI is left unprotected.

### 4.7 Enforcing monotonicity — `AdjustAllLevels()`

The routine that drags the neighbors along when a point is moved (verbatim):

```csharp
private void AdjustAllLevels(int index, double curXVal, double curYVal, Series series)
{
    DataPoint? upperPoint = (index < series.Points.Count - 1) ? series.Points[index + 1] : null;
    DataPoint? lowerPoint = (index > 0) ? series.Points[index - 1] : null;

    if (upperPoint != null)
    {
        if (curYVal > upperPoint.YValues[0])
            for (int i = index + 1; i < series.Points.Count; i++)
            {
                DataPoint curUpper = series.Points[i];
                if (curUpper.YValues[0] >= curYVal) break;
                curUpper.YValues[0] = curYVal;
            }
        if (curXVal > upperPoint.XValue)
            for (int i = index + 1; i < series.Points.Count; i++)
            {
                DataPoint curUpper = series.Points[i];
                if (curUpper.XValue >= curXVal) break;
                curUpper.XValue = curXVal;
            }
    }

    if (lowerPoint != null)
    {
        if (curYVal <= Math.Floor(lowerPoint.YValues[0]))
            for (int i = index - 1; i >= 0; i--)
            {
                DataPoint curLower = series.Points[i];
                if (curLower.YValues[0] < curYVal) break;
                curLower.YValues[0] = Math.Floor(curYVal);
            }
        if (curXVal < lowerPoint.XValue)
            for (int i = index - 1; i >= 0; i--)
            {
                DataPoint curLower = series.Points[i];
                if (curLower.XValue <= curXVal) break;
                curLower.XValue = curXVal;
            }
    }
}
```

Dragging while `Shift` is held also shifts **the whole curve**
(`AdjustAll(0, deltaY, series)`) — a much-loved shortcut.

### 4.8 Default curves — `AppConfig.GetDefaultCurve()` (verbatim + decoded)

```csharp
public static byte[] GetDefaultCurve(AsusFan device)
{
    int mode = Modes.GetCurrentBase();
    switch (mode)
    {
        case AsusACPI.PerformanceTurbo:
            switch (device)
            {
                case AsusFan.GPU: return StringToBytes("1E-3F-44-48-4C-50-54-62-16-1F-26-2D-39-47-55-5F");
                default:          return StringToBytes("1E-3F-44-48-4C-50-54-62-11-1A-22-29-34-43-51-5A");
            }
        case AsusACPI.PerformanceSilent:
            switch (device)
            {
                case AsusFan.GPU: return StringToBytes("1E-31-3B-42-47-50-5A-64-00-00-04-11-1B-23-28-2D");
                default:          return StringToBytes("1E-31-3B-42-47-50-5A-64-00-00-03-0C-14-1C-22-29");
            }
        default:
            switch (device)
            {
                case AsusFan.GPU: return StringToBytes("3A-3D-40-44-48-4D-51-62-0C-16-1D-1F-26-2D-34-4A");
                default:          return StringToBytes("3A-3D-40-44-48-4D-51-62-08-11-16-1A-22-29-30-45");
            }
    }
}
```

Decoded to decimal:

| profile / fan | °C points | duty % points |
|---|---|---|
| Turbo / CPU | 30 63 68 72 76 80 84 98 | 17 26 34 41 52 67 81 90 |
| Turbo / GPU | 30 63 68 72 76 80 84 98 | 22 31 38 45 57 71 85 95 |
| Silent / CPU | 30 49 59 66 71 80 90 100 | 0 0 3 12 20 28 34 41 |
| Silent / GPU | 30 49 59 66 71 80 90 100 | 0 0 4 17 27 35 40 45 |
| Balanced / CPU | 58 61 64 68 72 77 81 98 | 8 17 22 26 34 41 48 69 |
| Balanced / GPU | 58 61 64 68 72 77 81 98 | 12 22 29 31 38 45 52 74 |

> **These are only a fallback.** The order of precedence (`Fans.cs:LoadProfile`):
> 1. the user curve in `config.json`
> 2. otherwise → `acpi.GetFanCurve(device, base_mode)` (the firmware's own curve)
> 3. if that is invalid too → the hardcoded table above
> 4. in every case → `FixFanCurve()`
>
> This machine's **real** factory curve (§4.2) is **noticeably different** from
> this table — so do not take the hardcoded table as a reference for the GU606AX.

### 4.9 Fan RPM scaling and calibration

```csharp
public const int DEFAULT_FAN_MIN = 18;      // ×100 RPM
public const int DEFAULT_FAN_MAX = 58;
public const int XGM_FAN_MAX     = 72;
public const int INADEQUATE_MAX  = 104;     // anything above this is considered "nonsense"
```

The model table (verbatim, `FanSensorControl.GetDefaultMax()`):

```csharp
if (ContainsModel("GA401I")) return new int[3] { 78, 76, DEFAULT_FAN_MAX };
if (ContainsModel("GA401"))  return new int[3] { 71, 73, DEFAULT_FAN_MAX };
if (ContainsModel("GA402"))  return new int[3] { 55, 56, DEFAULT_FAN_MAX };
if (ContainsModel("G513R"))  return new int[3] { 58, 60, DEFAULT_FAN_MAX };
if (ContainsModel("G513Q"))  return new int[3] { 69, 69, DEFAULT_FAN_MAX };
if (ContainsModel("GA503"))  return new int[3] { 64, 64, DEFAULT_FAN_MAX };
if (ContainsModel("GU603"))  return new int[3] { 62, 64, DEFAULT_FAN_MAX };
if (ContainsModel("FA507R")) return new int[3] { 63, 57, DEFAULT_FAN_MAX };
if (ContainsModel("FA507X")) return new int[3] { 63, 68, DEFAULT_FAN_MAX };
if (ContainsModel("FX607J")) return new int[3] { 74, 72, DEFAULT_FAN_MAX };
if (ContainsModel("GX650"))  return new int[3] { 62, 62, DEFAULT_FAN_MAX };
if (ContainsModel("G732"))   return new int[3] { 61, 60, DEFAULT_FAN_MAX };
if (ContainsModel("G713"))   return new int[3] { 56, 60, DEFAULT_FAN_MAX };
if (ContainsModel("Z301"))   return new int[3] { 72, 64, DEFAULT_FAN_MAX };
if (ContainsModel("GV601"))  return new int[3] { 78, 59, 85 };
if (ContainsModel("GA403"))  return new int[3] { 68, 68, 80 };
if (ContainsModel("GU605"))  return new int[3] { 62, 62, 92 };
return new int[3] { DEFAULT_FAN_MAX, DEFAULT_FAN_MAX, DEFAULT_FAN_MAX };

// GetDefaultMin(): GA403 / GU605 / HN7306 → {22,22,22}, everything else {18,18,18}
```

**The GU606 is NOT in the table** → the default of 58 (5800 RPM) is used.
Its GU605 sibling reports 62/62 (6200 RPM). **INFERENCE:** something around
~6200 RPM is expected for the GU606AX too, but it must be measured.

**The calibration routine** (worth copying):

```csharp
public void StartCalibration()
{
    measuredMax = new int[] { 0, 0, 0 };
    timer.Enabled = true;
    for (int i = 0; i < FAN_COUNT; i++) AppConfig.Remove("fan_max_" + i);

    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, AsusACPI.PerformanceTurbo, "ModeCalibration");
    for (int i = 0; i < FAN_COUNT; i++)
        Program.acpi.SetFanCurve((AsusFan)i,
            new byte[] { 20, 30, 40, 50, 60, 70, 80, 90, 100, 100, 100, 100, 100, 100, 100, 100 });
}
// A timer reads GetFan() once per second; it finishes when the value is unchanged for 15 seconds in a row.
// A value in the 30 < measured < 104 range is saved as "fan_max_N".
```

Display:

```csharp
public static string FormatFan(AsusFan device, int value)
{
    if (value < 0) return null;
    if (value > GetFanMax(device) && value <= INADEQUATE_MAX) SetFanMax(device, value);  // self-calibrating

    if (fanRpm) return (value * 100).ToString() + "RPM";
    else        return Math.Min(Math.Round((float)value / GetFanMax(device) * 100), 100).ToString() + "%";
}
```

**Reading the measurement:**

```csharp
public int GetFan(AsusFan device)
{
    int raw = Program.acpi.DeviceGet(endpoint);
    int fan = raw & 0xFFFF;
    if (fan > 120 || (fan == 0 && raw < 0)) fan = -1;
    return fan;              // unit: RPM/100
}
```

### 4.10 Fan hysteresis — `0x00110034`

```csharp
public (int up, int down) GetFanHysteresis()
{
    int value = DeviceGet(FanHysteresis);
    if (value < 0) return (-1, -1);
    int up   = value & 0xFF;
    int down = (value >> 8) & 0xFF;
    return (up, down);
}

public int SetFanHysteresis(int up, int down)
{
    int value = (down << 8) | up;
    if (IsSupported(FanHysteresis))
    {
        byte[] payload = new byte[16];
        int slots = AppConfig.Is("mid_fan") ? 3 : 2;      // one slot per fan
        for (int i = 0; i < slots; i++)
        {
            payload[i * 4]     = (byte)up;
            payload[i * 4 + 1] = (byte)down;
        }
        return DeviceSet(FanHysteresis, payload, "FanHysteresis");
    }
    return -1;
}
```

Stored per mode: `hysteresis_up_<mode>`, `hysteresis_down_<mode>`.
Inside `AutoFans()` it is applied when both are > 0.

> The existing documents say *"the trio that is real in firmware but not exposed by the kernel:
> FanHysteresis 0x00110034"*. **Reading** can be done through debugfs
> (a single u32). **Writing** wants a 16-byte payload → it **will not fit** through debugfs.
> But looking at `payload`, everything past the first 2 bytes is either a repeat or zero;
> a single dword `(down<<8)|up` is worth trying — UNTESTED, INFERENCE.

---

## 5. The power profile model

### 5.1 How many modes there are

**Three base modes + 17 user modes = 20 slots.**

```csharp
const int maxModes = 20;

public static List<int> GetList()
{
    List<int> modes = new() { 2, 0, 1 };          // Silent, Balanced, Turbo — in THIS ORDER
    for (int i = 3; i < maxModes; i++) if (Exists(i)) modes.Add(i);
    return modes;
}

public static int GetBase(int mode)
{
    if (mode >= 0 && mode <= 2) return mode;
    else return AppConfig.Get("mode_base_" + mode);   // custom mode → which base it leans on
}
```

**A critical design decision:** a custom mode is not independent — it always leans on a *base*
mode (0/1/2). What gets written to the firmware is always `GetBase(mode)`; what the custom mode
adds is a PPT/fan/GPU **layer on top**. This is the code embodiment of the philosophy
"we don't touch the mode baked into the BIOS, we add on top of it".

### 5.2 Settings stored per mode — `Modes.cs` (verbatim)

```csharp
static Dictionary<string, string> settings = new Dictionary<string, string>
{
    { "mode_base", "_" },
    { "mode_name", "_" },
    { "powermode", "string" },
    { "limit_total", "int" },
    { "limit_slow", "int" },
    { "limit_fast", "int" },
    { "limit_cpu", "int" },
    { "fan_profile_cpu", "string" },
    { "fan_profile_gpu", "string" },
    { "fan_profile_mid", "string" },
    { "gpu_power", "int" },
    { "gpu_boost", "int" },
    { "gpu_temp", "int" },
    { "gpu_core", "int" },
    { "gpu_memory", "int" },
    { "gpu_clock_limit", "int" },
    { "cpu_temp", "_" },
    { "cpu_uv", "_" },
    { "igpu_uv", "_" },
    { "auto_boost", "int" },
    { "auto_apply", "int" },
    { "auto_apply_power", "int" },
    { "auto_uv", "_" },
    { "hysteresis_up", "int" },
    { "hysteresis_down", "int" }
};
```

Keys marked `"_"` are **not copied when a new mode is added** (mode name, base,
undervolt and temperature limit). The rest are copied:

```csharp
public static int Add()
{
    int currentMode = GetCurrent();
    for (int i = 3; i < maxModes; i++)
    {
        if (Exists(i)) continue;
        AppConfig.Set("mode_base_" + i, GetCurrentBase());
        AppConfig.Set("mode_name_" + i, "Custom " + (i - 2));

        if (Exists(currentMode))
            foreach (var kvp in settings)
            {
                if (kvp.Value == "_") continue;
                string sourceKey = kvp.Key + "_" + currentMode;
                string targetKey = kvp.Key + "_" + i;
                if (!AppConfig.Exists(sourceKey)) continue;
                if (kvp.Value == "int") AppConfig.Set(targetKey, AppConfig.Get(sourceKey));
                else                    AppConfig.Set(targetKey, AppConfig.GetString(sourceKey));
            }
        return i;
    }
    return -1;
}
```

**"Clone from the current mode"** — a new mode does not start empty, it becomes a copy of
whichever mode the user is in. A small decision that improves the UX a great deal.

### 5.3 The value written to the firmware

```csharp
public const int PerformanceBalanced = 0;
public const int PerformanceTurbo    = 1;
public const int PerformanceSilent   = 2;
public const int PerformanceManual   = 4;      // ← the fourth mode the kernel knows nothing about
```

`PerformanceManual = 4` is written only under this condition:

```csharp
public static bool IsManualModeRequired()
{
    if (!IsApplyPower()) return false;
    return Is("manual_mode") || ContainsModel("G733");
}
...
int status = Program.acpi.DeviceSet(AsusACPI.PerformanceMode,
        AppConfig.IsManualModeRequired() ? AsusACPI.PerformanceManual : Modes.GetBase(mode), "Mode");
```

> **Unreachable on Linux.** `platform_profile` only maps `quiet/balanced/performance`
> (0/1/2). The only path to mode 4 is debugfs:
> `echo 0x00120075 > dev_id; echo 4 > ctrl_param; cat devs`.
> **UNTESTED** — its effect on this machine is unknown.

### 5.4 The order in which a mode is applied — `SetPerformanceMode()` (verbatim, the important part)

```csharp
public void SetPerformanceMode(int mode = -1, bool notify = false)
{
    int oldMode = Modes.GetCurrent();
    if (mode < 0) mode = oldMode;
    if (!Modes.Exists(mode)) mode = 0;

    settings.ShowMode(mode);          // the UI is updated FIRST (zero perceived latency)
    Modes.SetCurrent(mode);

    _modeCts.Cancel();                // cancel the previous application
    _modeCts = new CancellationTokenSource();
    var ct = _modeCts.Token;

    _modeTask = Task.Run(async () =>
    {
        bool reset = AppConfig.IsResetRequired() && (Modes.GetBase(oldMode) == Modes.GetBase(mode))
                     && customPower > 0 && !AppConfig.IsApplyPower();

        customFans = false;
        customPower = 0;
        SetModeLabel();

        // Workaround for not properly resetting limits on G14 2024
        if (reset)
        {
            Program.acpi.DeviceSet(AsusACPI.PerformanceMode,
                (Modes.GetBase(oldMode) != 1) ? AsusACPI.PerformanceTurbo : AsusACPI.PerformanceBalanced, "ModeReset");
            await Task.Delay(TimeSpan.FromMilliseconds(1500), ct);
        }
        ct.ThrowIfCancellationRequested();

        if (AppConfig.Is("status_mode"))
            Program.acpi.DeviceSet(AsusACPI.StatusMode,
                [0x00, Modes.GetBase(mode) == AsusACPI.PerformanceSilent ? (byte)0x02 : (byte)0x03], "StatusMode");

        int status = Program.acpi.DeviceSet(AsusACPI.PerformanceMode,
            AppConfig.IsManualModeRequired() ? AsusACPI.PerformanceManual : Modes.GetBase(mode), "Mode");
        if (status != 1) Program.acpi.SetVivoMode(Modes.GetBase(mode));    // Vivobook fallback

        SetGPUClocks();

        await Task.Delay(TimeSpan.FromMilliseconds(100), ct);   // ← 100 ms
        ct.ThrowIfCancellationRequested();
        AutoFans();

        await Task.Delay(TimeSpan.FromMilliseconds(1000), ct);  // ← 1000 ms
        ct.ThrowIfCancellationRequested();
        AutoPower();

        var command = AppConfig.GetModeString("mode_command");
        if (command is not null) RestrictedProcessHelper.RunAsRestrictedUser(command);
    }, ct);

    if (notify) Toast();

    if (!AppConfig.Is("skip_powermode"))
    {
        if (AppConfig.GetModeString("powermode") is not null)
            PowerNative.SetPowerMode(AppConfig.GetModeString("powermode"));
        else
            PowerNative.SetPowerMode(Modes.GetBase(mode));
        if (AppConfig.IsAutoASPM()) PowerNative.SetBalancedASPM();
    }

    if (AppConfig.GetMode("auto_boost") != -1)
        PowerNative.SetCPUBoost(AppConfig.GetMode("auto_boost"));

    settings.FansInit();
}
```

**Timeline:**

```
t=0      UI is updated, config is written
t=0      (if needed) mode reset + 1500 ms wait
t≈0      StatusMode, PerformanceMode DEVS
t≈0      GPU clock offsets (separate Task)
t=+100ms AutoFans()  → fan curve + XGM fan + hysteresis
t=+1.1s  AutoPower() → PPT/TGP/undervolt
parallel Windows power mode + CPU boost + toast
```

**Three things worth copying:**
1. **UI first, hardware after** — the user sees a reaction the moment they click.
2. **`CancellationTokenSource`** — on a rapid mode change the previous application is cancelled,
   so writes from two modes never interleave. The antidote to the
   "asusd wakes up via inotify and reverts EPP" race described in the existing documents.
3. **`mode_command`** — running a user command per mode (with restricted
   user rights). The Linux equivalent is `ExecStart=`/systemd-run.

### 5.5 Applying the fans — `AutoFans()`

```csharp
public void AutoFans(bool force = false)
{
    customFans = false;

    if (AppConfig.IsApplyFans() || force)
    {
        bool xgmFan = false;
        if (AppConfig.Is("xgm_fan")) { XGM.SetFan(...); xgmFan = Program.acpi.IsXGConnected(); }

        int cpuResult = Program.acpi.SetFanCurve(AsusFan.CPU, AppConfig.GetFanConfig(AsusFan.CPU));
        int gpuResult = Program.acpi.SetFanCurve(AsusFan.GPU, AppConfig.GetFanConfig(AsusFan.GPU));
        if (AppConfig.Is("mid_fan")) Program.acpi.SetFanCurve(AsusFan.Mid, ...);

        // Alternative way to set fan curve
        if (cpuResult != 1 || gpuResult != 1)
        {
            cpuResult = Program.acpi.SetFanRange(AsusFan.CPU, ...);
            gpuResult = Program.acpi.SetFanRange(AsusFan.GPU, ...);

            // Something went wrong, resetting to default profile
            if (cpuResult != 1 || gpuResult != 1)
            {
                Program.acpi.DeviceSet(AsusACPI.PerformanceMode, Modes.GetCurrentBase(), "Reset Mode");
                settings.LabelFansResult("Model doesn't support custom fan curves");
            }
        }
        else { settings.LabelFansResult(""); customFans = true; }

        int hystUp = AppConfig.GetMode("hysteresis_up");
        int hystDown = AppConfig.GetMode("hysteresis_down");
        if (hystUp > 0 && hystDown > 0) Program.acpi.SetFanHysteresis(hystUp, hystDown);

        // force set PPTs for missbehaving bios on FX507/517 series
        if ((AppConfig.IsPowerRequired() || xgmFan) && !AppConfig.IsApplyPower())
            Task.Run(async () => {
                await Task.Delay(TimeSpan.FromSeconds(1));
                Program.acpi.DeviceSet(AsusACPI.PPT_APUA0, 80, "PowerLimit Fix A0");
                Program.acpi.DeviceSet(AsusACPI.PPT_APUA3, 80, "PowerLimit Fix A3");
            });
    }
    else XGM.Reset();

    SetModeLabel();
}
```

**A three-step fallback:** curve → range → reset the profile and tell the user.
Exactly the right implementation of the *"don't abort the whole transition just because one
write failed"* rule from the existing documents.

### 5.6 Power limits — `SetPower()`

```csharp
public void SetPower(bool launchAsAdmin = false)
{
    bool allAMD = Program.acpi.IsAllAmdPPT();
    bool isAMD  = CpuInfo.IsAMD;

    int limit_total = AppConfig.GetMode("limit_total");
    int limit_cpu   = AppConfig.GetMode("limit_cpu");
    int limit_slow  = AppConfig.GetMode("limit_slow");
    int limit_fast  = AppConfig.GetMode("limit_fast");

    if (limit_slow < 0 || allAMD) limit_slow = limit_total;

    if (limit_total > AsusACPI.MaxTotal) return;      // 150 (GU606AX)
    if (limit_total < AsusACPI.MinTotal) return;      // 5
    if (limit_cpu   > AsusACPI.MaxCPU)   return;      // 100
    if (limit_cpu   < AsusACPI.MinCPU)   return;      // 5
    if (limit_fast  > AsusACPI.MaxTotal) return;
    if (limit_fast  < AsusACPI.MinTotal) return;
    if (limit_slow  > AsusACPI.MaxTotal) return;
    if (limit_slow  < AsusACPI.MinTotal) return;

    // SPL and SPPT
    if (Program.acpi.IsSupported(AsusACPI.PPT_APUA0))
    {
        Program.acpi.DeviceSet(AsusACPI.PPT_APUA3, limit_total, "PowerLimit A3");   // SPL / PL1
        Program.acpi.DeviceSet(AsusACPI.PPT_APUA0, limit_slow,  "PowerLimit A0");   // sPPT / PL2
        customPower = limit_total;
    }
    else if (isAMD) { /* through the Ryzen SMU, requires admin */ }

    if (allAMD)      // CPU limit all amd models
    {
        Program.acpi.DeviceSet(AsusACPI.PPT_CPUB0, limit_cpu, "PowerLimit B0");
        customPower = limit_cpu;
    }
    else if (isAMD && Program.acpi.IsSupported(AsusACPI.PPT_APUC1))
        Program.acpi.DeviceSet(AsusACPI.PPT_APUC1, limit_fast, "PowerLimit C1");    // fPPT

    SetModeLabel();
}
```

**On Intel machines** (the GU606AX) only `PPT_APUA3` (PL1) and `PPT_APUA0` (PL2)
are written; `PPT_CPUB0`/`PPT_APUC1` are AMD paths. On this machine both are
**ENODEV** in `asus-armoury` — so they can only be attempted through debugfs (§12.1).

### 5.7 GPU power limits — `SetGPUPower()`

```csharp
public void SetGPUPower()
{
    int gpu_boost = AppConfig.GetMode("gpu_boost");
    int gpu_temp  = AppConfig.GetMode("gpu_temp");
    int gpu_power = AppConfig.GetMode("gpu_power");
    int boostResult = -1;

    if (gpu_power >= AsusACPI.MinGPUPower && gpu_power <= AsusACPI.MaxGPUPower
        && Program.acpi.IsSupported(AsusACPI.GPU_POWER))
        Program.acpi.DeviceSet(AsusACPI.GPU_POWER, gpu_power, "PowerLimit TGP (GPU VAR)");

    if (gpu_boost >= AsusACPI.MinGPUBoost && gpu_boost <= AsusACPI.MaxGPUBoost
        && Program.acpi.IsSupported(AsusACPI.PPT_GPUC0))
        boostResult = Program.acpi.DeviceSet(AsusACPI.PPT_GPUC0, gpu_boost, "PowerLimit C0 (GPU BOOST)");

    if (gpu_temp >= AsusACPI.MinGPUTemp && gpu_temp <= AsusACPI.MaxGPUTemp
        && Program.acpi.IsSupported(AsusACPI.PPT_GPUC2))
        Program.acpi.DeviceSet(AsusACPI.PPT_GPUC2, gpu_temp, "PowerLimit C2 (GPU TEMP)");

    if (boostResult == 0)      // Fallback
        Program.acpi.DeviceSet(AsusACPI.PPT_GPUC0, gpu_boost, "PowerLimit C0");
}
```

Bounds: `MinGPUPower=0 MaxGPUPower=70`, `MinGPUBoost=5 MaxGPUBoost=25`
(stays 25 on the GU606AX), `MinGPUTemp=75 MaxGPUTemp=87`.
**Total TGP = `GPU_BASE` (95 W on this machine, read-only) + `GPU_POWER` (0–70).**

### 5.8 Windows power mode mapping — the ppd equivalent on Linux

```csharp
const string POWER_SILENT   = "961cc777-2547-4f9d-8174-7d86181b8a7a";   // Best Power Efficiency
const string POWER_BALANCED = "00000000-0000-0000-0000-000000000000";   // Balanced
const string POWER_TURBO    = "ded574b5-45a0-4f42-8737-46345c09c238";   // Best Performance

const string PLAN_BALANCED         = "381b4222-f694-41f0-9685-ff5bb260df2e";
const string PLAN_HIGH_PERFORMANCE = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

static Guid GUID_CPU   = new Guid("54533251-82be-4824-96c1-47b60b740d00");
static Guid GUID_BOOST = new Guid("be337238-0d82-4146-a960-4f3749d470c7");
static Guid GUID_SUB_PCIEXPRESS   = new Guid("501a4d13-42af-4429-9fd1-a8218c268e20");
static Guid GUID_PCI_EXPRESS_ASPM = new Guid("ee12f906-d277-404b-b6da-e5fa1a576df5");
```

| ASUS mode | Windows overlay | Linux equivalent |
|---|---|---|
| Silent (2) | Best Power Efficiency | ppd `power-saver` + `epp=power` |
| Balanced (0) | Balanced | ppd `balanced` + `epp=balance_performance` |
| Turbo (1) | Best Performance | ppd `performance` + `epp=performance` |

`SetCPUBoost()` → on Linux `/sys/devices/system/cpu/cpufreq/boost` or
`intel_pstate/no_turbo`. `SetBalancedASPM()` → the `pcie_aspm` sysfs / kernel
parameter (limited at runtime on Linux).

### 5.9 Reset behaviors

```csharp
public void ResetPerformanceMode()          // the "Reset" button
{
    ResetRyzen();
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, Modes.GetCurrentBase(), "Mode");
    AppConfig.RemoveMode("powermode");
    PowerNative.SetPowerMode(Modes.GetCurrentBase());
}

public void ShutdownReset()                 // before shutdown / sleep
{
    if (!AppConfig.IsShutdownReset()) return;         // FX507Z or shutdown_reset=1
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, AsusACPI.PerformanceBalanced, "Mode Reset");
}

public void SleepReset()
{
    if (!AppConfig.IsSleepReset()) return;            // GU605MI/MV/CR or sleep_reset=1
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, Modes.GetCurrentBase(), "Sleep Reset");
}
```

`SleepReset()` exists for three GU605 variants **as a workaround for a BIOS bug in that model**:
the profile is lost after resuming from sleep. **The GU606AX is not on the list**, but since a
sibling in the same family is, reading back and re-applying the profile after resume is
prudent — TO BE TESTED.

### 5.10 The mode cycle and its delay

```csharp
public void CyclePerformanceMode(bool back = false)
{
    int delay = AppConfig.Get("mode_delay", 1000);     // 1 s

    if (modeToggleTimer is null) { modeToggleTimer = new Timer(delay); modeToggleTimer.Elapsed += ModeToggleTimer_Elapsed; }
    modeToggleTimer.Stop();
    modeToggleTimer.Start();

    Modes.SetCurrent(Modes.GetNext(back));    // the state changes IMMEDIATELY
    Toast();                                   // the notification appears IMMEDIATELY
}
// it is really applied after 1 s of silence:
private void ModeToggleTimer_Elapsed(...) { modeToggleTimer.Stop(); SetPerformanceMode(); }
```

**Debounce.** Press `Fn+F5` three times quickly and you get one application, not three mode
changes. This also reduces races of the *"asusd wakes up via inotify and reverts it"* kind
described in the existing documents. **Definitely copy this.**

---

## 6. GPU modes

### 6.1 The four modes

| mode | `dgpu_disable` | MUX | meaning | reboot |
|---|---|---|---|---|
| **Eco** (0) | 1 | iGPU | iGPU only, dGPU fully off | no |
| **Standard** (1) | 0 | iGPU | hybrid, dGPU available for offload | no |
| **Ultimate** (2) | 0 | dGPU | the dGPU drives the internal panel | **YES** |
| **Optimized** | — | — | *not a mode, an automation:* Eco on battery, Standard on AC | no |

The descriptions in the `Strings` file (verbatim):
- Eco → *"Disables dGPU to save battery"*
- Standard → *"Enables dGPU for standard use"*
- Ultimate → *"Routes laptop screen to dGPU, maximizing FPS"*
- Optimized → *"Switch to Eco on battery and to Standard when plugged in"*

### 6.2 State detection — `InitGPUMode()`

```csharp
int eco = Program.acpi.DeviceGet(AsusACPI.GPUEco);    // 0x00090020
int mux = Program.acpi.DeviceGet(AsusACPI.GPUMux);    // 0x00090016

if (eco == 1 && HardwareControl.GpuControl?.IsValid == true)
{
    Logger.WriteLine("Eco half-state");               // ← "half state"
    if (AppConfig.IsEcoBootFix())
    {
        HardwareControl.DisposeGpuControl();
        Task.Run(() => Program.acpi.DeviceSet(AsusACPI.GPUEco, eco, "GPUEco Force Fix"));
    }
}

settings.VisualiseGPUButtons(eco >= 0, mux >= 0);

if (mux == 0) gpuMode = AsusACPI.GPUModeUltimate;
else
{
    gpuMode = (eco == 1) ? AsusACPI.GPUModeEco : AsusACPI.GPUModeStandard;
    if (eco < 0 && mux < 0)          // neither is supported
    {
        if (gpuExists is null) gpuExists = Program.acpi.GetFan(AsusFan.GPU) >= 0;   // is there a GPU fan?
        settings.HideGPUModes((bool)gpuExists);
    }
}
```

**"Eco half-state"** = the firmware says "dGPU off" but the driver is still up.
The same phenomenon as the *"zombie GPU"* observation in the existing documents.
G-Helper's fix: on `EcoBootFix` models (G635L, G615L, G835L, G815L,
FA506), release the driver and **write the same value again**.

### 6.3 Changing modes — `SetGPUMode()`

```csharp
if (CurrentGPU == AsusACPI.GPUModeUltimate)          // LEAVING Ultimate
{
    // "Switching off Ultimate Mode requires restart."
    if (MessageBox.Show(...) == DialogResult.Yes)
    {
        status = Program.acpi.DeviceSet(AsusACPI.GPUMux, 1, "GPUMux");    // 1 = iGPU
        restart = true; changed = true;
    }
}
else if (GPUMode == AsusACPI.GPUModeUltimate)        // ENTERING Ultimate
{
    if (Program.acpi.DeviceGet(AsusACPI.GPUMux) < 0) { /* Mux not supported */ return; }

    // "Ultimate Mode requires restart."
    if (MessageBox.Show(...) == DialogResult.Yes)
    {
        Program.acpi.SetGPUEco(0);                   // ← turn eco off FIRST
        Thread.Sleep(500);
        int eco = Program.acpi.DeviceGet(AsusACPI.GPUEco);
        if (eco == 1) { /* eco did not turn off, abort */ return; }

        status = Program.acpi.DeviceSet(AsusACPI.GPUMux, 0, "GPUMux");    // 0 = dGPU
        restart = true; changed = true;
    }
}
else if (GPUMode == AsusACPI.GPUModeEco)      { settings.VisualiseGPUMode(GPUMode); SetGPUEco(1); changed = true; }
else if (GPUMode == AsusACPI.GPUModeStandard) { settings.VisualiseGPUMode(GPUMode); SetGPUEco(0); changed = true; }

if (changed) AppConfig.Set("gpu_mode", GPUMode);
if (restart) { settings.VisualiseGPUMode(); Process.Start("shutdown", "/r /t 1"); }
```

**The ordering rule — critical:** eco must be turned off BEFORE switching to Ultimate, and
that it actually turned off must be **confirmed**. The same rule was independently verified by
vddCore in GitHub issue #160 (§6.7).

### 6.4 The eco transition — `SetGPUEco()`

```csharp
public void SetGPUEco(int eco)
{
    settings.LockGPUModes();
    Task.Run(async () =>
    {
        Program.modeControl.WaitForApply();          // wait for the mode application to finish (5 s timeout)

        if (eco == 1)
        {
            HardwareControl.KillGPUApps();           // kill applications using the dGPU
            HardwareControl.DisposeGpuControl();
            if (AppConfig.IsNVPlatform()) NvidiaGpuControl.StopNVService();
        }

        status = Program.acpi.SetGPUEco(eco);
        await Task.Delay(AppConfig.Get("refresh_delay", 500));

        settings.Invoke(() => { InitGPUMode(); ScreenControl.AutoScreen(); });

        if (eco == 0)
        {
            if (AppConfig.IsNVPlatform() || nvRestartPending)
            {
                settings.LockGPUModes(Properties.Strings.RestartingNVServices);
                await Task.Delay(AppConfig.Get("nv_delay", 5000));
                if (AppConfig.IsNVPlatform()) NvidiaGpuControl.RestartNVService();
                else NvidiaGpuControl.RestartNvContainer();
                nvRestartPending = false;
                settings.Invoke(() => InitGPUMode());
                await Task.Delay(1000);
            }

            for (int i = 0; i < 3; i++)              // try to take GPU control 3 times
            {
                HardwareControl.RecreateGpuControl();
                if (HardwareControl.GpuControl is not null) break;
                await Task.Delay(TimeSpan.FromSeconds(2));
            }
            Program.modeControl.SetGPUClocks(false);
        }

        if (AppConfig.IsModeReapplyRequired())       // FA401 / GA403 / mode_reapply=1
        {
            await Task.Delay(3000);
            Program.modeControl.AutoPerformance();
        }
    });
}
```

And at the lower level, an **idempotence guard**:

```csharp
public int SetGPUEco(int eco)
{
    int ecoFlag = DeviceGet(GPUEco);
    if (ecoFlag < 0) return -1;
    if (ecoFlag == 1 && eco == 0) return DeviceSet(GPUEco, eco, "GPUEco");
    if (ecoFlag == 0 && eco == 1) return DeviceSet(GPUEco, eco, "GPUEco");
    return -1;                     // already in the requested state → DO NOT WRITE
}
```

**"If it is already in that state, don't write."** On this machine, writes to
`dgpu_disable`/`gpu_mux_mode` were measured to be silently swallowed — apply the same defense.

### 6.5 The Optimized automation — `AutoGPUMode()`

```csharp
public static bool IsPlugged() =>
    Program.currentSource == Program.PowerSource.Barrel ||
    (Program.currentSource == Program.PowerSource.USBC && !AppConfig.Is("optimized_usbc"));

public bool AutoGPUMode(bool optimized = false, int delay = 0)
{
    bool GpuAuto = AppConfig.Is("gpu_auto");
    bool ForceGPU = AppConfig.IsForceSetGPUMode() && !GpuAuto;
    int GpuMode = AppConfig.Get("gpu_mode");
    if (!GpuAuto && !ForceGPU) return false;

    int eco = Program.acpi.DeviceGet(AsusACPI.GPUEco);
    int mux = Program.acpi.DeviceGet(AsusACPI.GPUMux);

    if (mux == 0)                                     // NO automation while in Ultimate
    {
        if (optimized) SetGPUMode(AsusACPI.GPUModeStandard, 1);
        return false;
    }

    if (eco == 1 && ((GpuAuto && IsPlugged()) || (ForceGPU && GpuMode == AsusACPI.GPUModeStandard)))
    { if (delay > 0) Thread.Sleep(delay); SetGPUEco(0); return true; }

    if (eco == 0 && ((GpuAuto && !IsPlugged()) || (ForceGPU && GpuMode == AsusACPI.GPUModeEco)))
    {
        if (Program.acpi.IsXGConnected()) return false;             // don't touch it if an XGM is attached
        if (HardwareControl.IsUsedGPU())                            // "Looks like GPU is in heavy use, disable it?"
            if (MessageBox.Show(...) == DialogResult.No) return false;
        if (delay > 0) Thread.Sleep(delay);
        SetGPUEco(1); return true;
    }
    return false;
}
```

**Asking "the GPU is under heavy use right now, disable it anyway?"** is a much-loved
behavior. It does not silently switch off and crash the game.

The `optimized_usbc` key: **keep the dGPU off** while charging over USB-C
(*"Keep GPU disabled on USB-C charger in Optimized mode"*).
USB-C PD sources were measured to report `online=1` on this machine — G-Helper
makes the same distinction with `ChargerMode 0x0012006C` (§7.3).

### 6.6 XGM (XG Mobile, external GPU)

`ToggleXGM()` (verbatim sequence):

```csharp
if (Program.acpi.DeviceGet(AsusACPI.GPUXG) == 1)      // IF ON → turn it off
{
    XGM.Reset();
    HardwareControl.KillGPUApps();
    // "Did you close all applications running on XG Mobile?"
    Program.acpi.DeviceSet(AsusACPI.GPUXG, 0, "GPU XGM");
    await Task.Delay(TimeSpan.FromSeconds(15));       // ← 15 SECONDS
}
else                                                   // IF OFF → turn it on
{
    if (AppConfig.Is("xgm_special")) Program.acpi.DeviceSet(AsusACPI.GPUXG, 0x101, "GPU XGM");
    else                             Program.acpi.DeviceSet(AsusACPI.GPUXG, 1,     "GPU XGM");

    XGM.Init();
    await Task.Delay(TimeSpan.FromSeconds(15));
    if (AppConfig.IsApplyFans()) XGM.SetFan(AppConfig.GetFanConfig(AsusFan.XGM));
    HardwareControl.RecreateGpuControl();
}
```

The XGM has **its own HID protocol** (`XGM.cs`, report ID `0x5E`,
PIDs `0x1970 0x1a9a 0x1C28 0x1C29 0x1BC1`, feature report ≥ 300 bytes):

```csharp
const byte XGM_REPORT_ID = 0x5e;

Init():            Write(ASCII "^ASUS Tech.Inc.");  Write([0x5E, 0xE6]);  Light(...)
Light(on):         Write([0x5E, 0xc5, on ? 0x50 : 0x00]);
                   Write([0x5E, 0xbd, 0x00, on ? 0x01 : 0x00]);
LightBrightness(b):Write([0x5E, 0xba, 0xc5, 0xc4, (byte)b]);
LightMode(...):    msg = Aura.AuraMessage(...); msg[0] = 0x5E; Write(msg);
                   Write([0x5E, 0xb4]); Write([0x5E, 0xb5]);
Reset():           Write([0x5E, 0xd1, 0x02]);
SetFan(curve16):   Write([0x5E, 0xd1, 0x01, ...curve]);      // 16-byte curve
```

Source note (the first line of the file):
`// Reference : thanks to https://github.com/RomanYazvinsky/ for initial discovery of XGM payloads`

**There is no XGM on this machine.** But it is notable that the `0x5E` report ID
is the same as the Slash device's (§8.6).

### 6.7 Shutdown/sleep behavior

```csharp
public void StandardModeFix()
{
    if (!AppConfig.IsStandardModeFix()) return;                  // shutdown_gpu=1 or FX506HC/FA808U
    if (Program.acpi.DeviceGet(AsusACPI.GPUMux) == 0) return;    // don't touch it in Ultimate
    Logger.WriteLine("Forcing Standard Mode on shutdown");
    Program.acpi.SetGPUEco(0);
}

public void CaptureNvBootState()
{
    nvRestartPending = Program.acpi.IsNVidiaGPU() && Program.acpi.DeviceGet(AsusACPI.GPUEco) == 1;
}
```

`CaptureNvBootState()` is called at startup: if "the dGPU was off during boot", it remembers
that the NVIDIA services will need restarting when it is later turned on.

### 6.8 MUX without a reboot — the sequence in issue #160

In GitHub issue [#160](https://github.com/seerge/g-helper/issues/160),
**vddCore** (the author of the Starlight/AniMe protocol) reported the following
(GA402RJ, FW .317):

> 1. Read the `DSTS_GET_ECO: 0x00090020` value. If it is on, make the corresponding `DEVS_`
>    call with the argument `0x00`.
> 2. Wait for the embedded controller to finish its loop — the ACPI system has a
>    **fixed 7000 ms delay** before it continues; if you proceed before that threshold is
>    reached while eco mode is on, the system becomes unresponsive.
> 3. Open the discrete GPU data bus by making the `DEVS_SET_MUX: 0x00090016` call with the
>    argument `0x00`.
>
> *The key point is to make sure eco mode is off before the discrete GPU data bus interacts
> with the WMI control register.*

seerge's reply: *"Turning Ultimate on without rebooting can drive Windows crazy;
that is why both Armoury and G-Helper demand an immediate reboot."*

**Important for Linux:** vddCore's sequence can be reproduced exactly with debugfs
(§12.1) — two single-dword DEVS calls with a 7 s wait in between.
**UNTESTED, risky** — if the MUX write is left half-done, a CMOS reset may be required.

---

## 7. Battery management

### 7.1 Charge limit

```csharp
public static void SetBatteryChargeLimit(int setLimit = -1)
{
    int limit = setLimit;
    if (limit < 0) limit = AppConfig.Get("charge_limit");
    if (limit < 40 || limit > 100) return;                 // overall range 40..100

    if (AppConfig.IsChargeLimit6080())                     // ← GU606 IS ON THIS LIST
    {
        if      (limit > 85) limit = 100;
        else if (limit >= 80) limit = 80;
        else if (limit <  60) limit = 60;
    }

    if (setLimit > 0) SetAsusChargeLimit(limit);           // registry (below)
    Program.acpi.DeviceSet(AsusACPI.BatteryLimit, limit, "BatteryLimit");   // 0x00120057
    AppConfig.Set("charge_limit", limit);
    chargeFull = false;
    Program.settingsForm.VisualiseBattery(limit);
}
```

**The effective value set for the GU606 is `{60, 80, 100}`, and everything in between is rounded.**
- 40–59 → **60**
- 60–79 → unchanged (values between 60 and 79 **pass through**! not `limit >= 80`, not `limit < 60`)
- 80–85 → **80**
- 86–100 → **100**

> Note: the code does not strictly reduce to `{60, 80, 100}` — values between 60 and 79
> pass through unchanged. But in ASUS's own UI only 60/80/100 are offered on these models.
> **On this machine `charge_control_end_threshold = 80` `[MEASURED]`.**
> **TO BE TESTED:** if you write 70 and read it back, does it stay 70 or is it rounded to
> 60/80? That reveals the firmware's real granularity.

There is one more Windows-side path — it also updates Armoury's registry key so that the
two tools do not clash:

```csharp
public static void SetAsusChargeLimit(int value)
{
    if (!ProcessHelper.IsUserAdministrator()) return;
    const string keyPath = @"SOFTWARE\ASUS\ASUS System Control Interface\AsusOptimization\ASUS Keyboard Hotkeys";
    using var key = Registry.LocalMachine.OpenSubKey(keyPath, writable: true);
    key.SetValue("ChargingRate", value, RegistryValueKind.DWord);
}
```

### 7.2 "One shot full charge"

```csharp
static bool _chargeFull = AppConfig.Is("charge_full");
public static bool chargeFull { get => _chargeFull;
    set { AppConfig.Set("charge_full", value ? 1 : 0); _chargeFull = value; } }

public static void ToggleBatteryLimitFull()
    => { if (chargeFull) SetBatteryChargeLimit(); else SetBatteryLimitFull(); }

public static void SetBatteryLimitFull()
{
    chargeFull = true;
    Program.acpi.DeviceSet(AsusACPI.BatteryLimit, 100, "BatteryLimit");
    Program.settingsForm.VisualiseBatteryFull();
}

public static void UnSetBatteryLimitFull()
{
    chargeFull = false;
    Logger.WriteLine("Battery fully charged");
    Program.settingsForm.Invoke(Program.settingsForm.VisualiseBatteryFull);
}

public static void AutoBattery(bool init = false)
{
    if (chargeFull && !init) SetBatteryLimitFull();
    else SetBatteryChargeLimit();
}
```

The revert trigger lives in the telemetry loop:

```csharp
// HardwareControl.FormatBatteryCharge()
batteryCapacity = Math.Min(100, (decimal)chargeCapacity / (decimal)fullCapacity * 100);
if (batteryCapacity > 99 && BatteryControl.chargeFull) BatteryControl.UnSetBatteryLimitFull();
```

**The logic:**
1. The user says "charge fully this once" → the limit **100** is written and the flag is set to `charge_full=1`.
2. Once the battery **passes 99%** the flag is cleared (the limit is not changed yet).
3. The next `AutoBattery()` (an AC event, a resume, a startup) writes the **saved limit**
   back.
4. `AutoBattery(init: true)` — **at application startup the flag is ignored**, and the saved
   limit is always written. That way you never "forget and stay at full".

**This can be done exactly the same way on Linux** — write `charge_control_end_threshold`
and watch `capacity`. asusd also has a `OneShotFullCharge()` D-Bus method
(dumped in the existing documents), but you have to manage the revert logic yourself.

### 7.3 The charge limit at boot — a separate process

When run as `GHelper.exe charge` (from the Windows Task Scheduler, before login):

```csharp
static void BatteryLimit()
{
    int limit = AppConfig.Get("charge_limit");
    if (limit > 0 && limit < 100)
    {
        Logger.WriteLine($"------- Startup Battery Limit {limit} -------");
        ProcessHelper.StartEnableService("ATKWMIACPIIO", false);   // wake the driver
        acpi = new AsusACPI();
        acpi.DeviceSet(AsusACPI.BatteryLimit, limit, "Limit");
    }
}
```

The Linux equivalent: a `systemd` oneshot unit + `charge_control_end_threshold`.
It is usually unnecessary because **the EC value persists**, and on this machine
`charge_control_end_threshold` is stored in the EC (existing documents) → same situation.

### 7.4 Distinguishing the adapter type

```csharp
public enum PowerSource { Battery, Barrel, USBC }

public const int ChargerMode   = 0x0012006C;
public const int ChargerUSB    = 2;
public const int ChargerBarrel = 1;

public static PowerSource ReadPowerSource()
{
    if (SystemInformation.PowerStatus.PowerLineStatus != PowerLineStatus.Online)
        return PowerSource.Battery;

    int chargerMode = acpi?.DeviceGet(AsusACPI.ChargerMode) ?? 0;
    if (chargerMode > 0 && (chargerMode & AsusACPI.ChargerBarrel) == 0)
        return PowerSource.USBC;

    return PowerSource.Barrel;
}

public static bool usbcProfile = AppConfig.Is("usbc_profile");
public static int PerformanceKey() =>
    usbcProfile ? (int)ReadPowerSource() : (int)SystemInformation.PowerStatus.PowerLineStatus;
```

**Profile memory with three sources:** if `usbc_profile=1`, **three separate** profiles are
remembered — `performance_0` (battery), `performance_1` (barrel), `performance_2` (USB-C).
Otherwise two (AC/DC).

> The same problem as pitfall #9 in the existing documents (*"USB-C power sources also report
> `online`"*). G-Helper asks `0x0012006C`. On Linux that ID is defined in the kernel as
> `ASUS_WMI_DEVID_CHARGE_MODE` but is **not exposed in sysfs** → it can be read through
> debugfs, or distinguished via `power_supply/*/type == Mains` (the path in the existing
> documents).

### 7.5 Smoothing out power events

```csharp
private static readonly System.Timers.Timer powerSettleTimer = new() { AutoReset = false };

public static void SchedulePowerCheck()
{
    if (AppConfig.Is("disable_power_event")) return;
    powerSettleTimer.Interval = Math.Max(AppConfig.Get("charger_delay"), 2000);   // at least 2 s
    powerSettleTimer.Stop();
    powerSettleTimer.Start();
}

private static void OnPowerSettled(...)
{
    PowerSource source = ReadPowerSource();
    if (source == currentSource) return;          // only if it really changed
    Logger.WriteLine($"Power source: {currentSource} -> {source}");
    currentSource = source;
    SetAutoModes(powerChanged: true);
}
```

And a second lock inside `SetAutoModes()`:

```csharp
int skipDelay = wakeup ? 10000 : 3000;
lock (autoLock)
{
    if (Math.Abs(DateTimeOffset.Now.ToUnixTimeMilliseconds() - lastAuto) < skipDelay) return false;
    lastAuto = DateTimeOffset.Now.ToUnixTimeMilliseconds();
}
```

**Two layers of debounce:** a 2 s "source settle" plus a 3 s (10 s on resume)
"re-run" lock. Plugging and unplugging quickly does not send the profile into a frenzy.
**Automations firing on top of each other during an AC transition were measured on this
machine — put the same protection in place.**

### 7.6 Battery telemetry

```csharp
public decimal? GetBatteryDischarge()
{
    var buffer = DeviceGetBuffer(BatteryDischarge);      // 0x0012005A
    if (buffer[2] > 0)
    {
        buffer[2] = 0;
        return (decimal)BitConverter.ToInt16(buffer, 0) / 100;    // W, two decimals
    }
    return null;
}
```

Used only on the Ally; on other models the Windows
`GetSystemPowerStatus` / battery IOCTL path is preferred.
On Linux it is `current_now × voltage_now` (in the existing documents).

---

## 8. Keyboard backlight (Aura), Slash, LampArray

### 8.1 The transport layer — `AsusHid.cs`

```csharp
public const int ASUS_ID = 0x0b05;

public const byte INPUT_ID = 0x5a;      // the "input" interface — brightness, init
public const byte AURA_ID  = 0x5d;      // the Aura interface — effect, color, power zones

public static int[] MAIN_AURA_PIDS = {
    0x1a30, 0x1854, 0x1869, 0x1866, 0x19b6, 0x1822, 0x1837, 0x1854,
    0x184a, 0x183d, 0x8502, 0x1807, 0x17e0, 0x1abe, 0x1b4c, 0x1b6e,
    0x1b2c, 0x8854, 0x1CE7, 0x1bf2, 0x1cd7, 0x1cd8 };
public static int[] REAR_LIGHT_PIDS = { 0x18c6 };
```

> **`0x19b6` is on the list — this machine's keyboard device.** So G-Helper recognizes this
> hardware and accepts it as the main Aura device.

Device selection: VID `0x0b05` + PID on the list + `CanOpen` + `GetMaxFeatureReportLength() > 0`
+ the requested report ID being declared as a **Feature** in the report descriptor.

**This machine's report descriptor `[MEASURED 2026-07-31]`**
(`/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`, 418 bytes):

```
06 89 FF 09 10 A1 01  85 A5  09 01 15 00 26 FF 00 75 08 95 3E B1 00 C0
   → Usage Page 0xFF89, Report ID 0xA5, Feature 62 bytes
06 89 FF 0A 0F FF A1 01  85 05  19 00 29 FF ... 95 08 75 01 81 06 C0
   → Report ID 0x05, Input 8 bytes
06 82 FF 09 CF A1 01  85 C1  09 62 ... 95 3C B1 02   (Feature 60)
                              09 66 ... 95 10 81 02   (Input 16)
                              09 61 ... 95 3C 91 02   (Output 60)
                      85 C2  09 8A ... 95 10 81 02 / 09 8E ... 95 10 91 02
05 01 09 06 A1 01  85 01  ...                → standard keyboard, Report ID 0x01
06 31 FF 09 76 A1 01  85 5A  ... 95 01 81 00
                             19 00 2A FF 00 15 00 26 FF 00 75 08 95 3E B1 00 C0
   → Usage Page 0xFF31, Usage 0x76, REPORT ID 0x5A, Feature 62 bytes   ✔ INPUT_ID
06 31 FF 09 79 A1 01  85 5D  ... 95 20 81 00        (Input 32 bytes)
                             ... 95 7F B1 00        (Feature 127 bytes)   ✔ AURA_ID
                             ... 95 7F 91 02        (Output 127 bytes)
05 0C 09 01 A1 01  85 02 ...                 → Consumer, Report ID 0x02
05 01 09 0C A1 01  85 03 ...                 → System Control, Report ID 0x03
05 01 09 02 A1 01  85 06 ...                 → Mouse, Report ID 0x06
```

**Conclusions:**
- `0x5A` → a 62-byte feature report ✔ (the brightness packets go here)
- `0x5D` → a **127-byte feature + a 127-byte output** ✔
  (`GetMaxFeatureReportLength()` = 128 → it **satisfies the
  `SlashDevice.HasSlashInterface(0x19B6, 0x5D)` condition** (≥128), §8.6)
- **No LampArray** — the descriptor has no Usage Page 0x59 (Lighting) and no
  report ID 0x04/0x44 feature of the kind `AsusLampArray.FindDevice()` looks for.
  So even on Windows `AsusLampArray.Available == false` would hold. On Linux it is
  **definitively absent.**
- A single USB interface: `3-4:1.0`, class 03 (HID), driver `usbhid` → `hid-asus` →
  `/dev/hidraw3` `[MEASURED]`

### 8.2 Write paths

```csharp
// A) INPUT interface — SetFeature, to every matching device
public static void WriteInput(byte[] data, string? log = "USB")
{
    lock (hidLock)
    foreach (var device in FindDevices(INPUT_ID))
        using (var stream = device.Open())
        {
            var payload = new byte[device.GetMaxFeatureReportLength()];   // zero-padded
            Array.Copy(data, payload, data.Length);
            stream.SetFeature(payload);
        }
}

public static void InitInput(string? log = "Input Init")
    => WriteInput([INPUT_ID, .. Encoding.ASCII.GetBytes("ASUS Tech.Inc.")], log);

// B) AURA interface — raw Write (interrupt OUT)
public static void Write(List<byte[]> dataList, string log = "USB", int[]? pids = null)
{
    var devices = FindDevices(AURA_ID, pids);
    lock (hidLock)
    foreach (var device in devices)
        using (var stream = device.Open())
            foreach (var data in dataList) stream.Write(data);
}

// C) AURA interface — a persistent stream + SetFeature (the fast path for direct addressing)
public static void SetFeatureAura(byte[] data, bool retry = true)
{
    EnsureAuraStream();                       // keeps the stream open
    byte[] payload = data;
    if (auraScratch != null && data.Length < auraFeatLen)
    {
        Array.Clear(auraScratch, 0, auraFeatLen);
        Array.Copy(data, auraScratch, data.Length);
        payload = auraScratch;                // no reallocation every time
    }
    lock (hidLock) auraStream.SetFeature(payload);
    // on error it closes the stream and retries ONCE
}
```

**There are three separate write modes and that is no accident:**
`Write` = interrupt OUT (effect commands), `SetFeature` = HID SET_REPORT
(live color streaming), `WriteInput` = brightness/init over 0x5A.
The Linux equivalents: `write(fd, ...)` vs `ioctl(HIDIOCSFEATURE, ...)`.

### 8.3 The effect packet — `AuraMessage()` (verbatim)

```csharp
public static byte[] AuraMessage(AuraMode mode, Color color, Color color2, int speed)
{
    byte[] msg = new byte[17];
    msg[0] = AsusHid.AURA_ID;      // 0x5D
    msg[1] = 0xB3;
    msg[2] = 0x00;                 // Zone
    msg[3] = (byte)mode;           // Aura Mode
    msg[4] = color.R;
    msg[5] = isWhite ? (byte)0 : color.G;
    msg[6] = isWhite ? (byte)0 : color.B;
    msg[7] = (byte)speed;          // aura.speed as u8
    msg[8] = 0x00;                 // aura.direction as u8
    msg[9] = (color.R == 0 && color.G == 0 && color.B == 0)
             ? (byte)0xFF
             : (mode == AuraMode.AuraBreathe ? (byte)0x01 : (byte)0x00);   // random color flag
    msg[10] = color2.R;
    msg[11] = isWhite ? (byte)0 : color2.G;
    msg[12] = isWhite ? (byte)0 : color2.B;
    return msg;
}

static byte[] MESSAGE_APPLY = { AsusHid.AURA_ID, 0xb4 };
static byte[] MESSAGE_SET   = { AsusHid.AURA_ID, 0xb5, 0, 0, 0 };
```

The send order (the end of `ApplyAura()`):

```csharp
int _speed = (effectiveSpeed == AuraSpeed.Normal) ? 0xeb
           : (effectiveSpeed == AuraSpeed.Fast)   ? 0xf5 : 0xe1;

AsusHid.Write(new List<byte[]> { AuraMessage(Mode, _Color1, _Color2, _speed),
                                 MESSAGE_SET, MESSAGE_APPLY },
              "Aura", AsusHid.MAIN_AURA_PIDS);
```

**That is: `0xB3` (effect) → `0xB5` (SET/save) → `0xB4` (APPLY).**

### 8.4 Cross-verification against asusctl — byte-for-byte identical

`gitlab.com/asus-linux/asusctl` → `rog-aura/src/usb.rs`:

```rust
// Only these two packets must be 17 bytes
pub const AURA_LAPTOP_LED_APPLY: [u8; 17] = [0x5d, 0xb4, 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
pub const AURA_LAPTOP_LED_SET:   [u8; 17] = [0x5d, 0xb5, 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0];
```

`rog-aura/src/builtin_modes.rs`:

```rust
impl From<&AuraEffect> for [u8; AURA_LAPTOP_LED_MSG_LEN] {
    fn from(aura: &AuraEffect) -> Self {
        let mut msg = [0u8; AURA_LAPTOP_LED_MSG_LEN];
        msg[0]  = 0x5d;
        msg[1]  = 0xb3;
        msg[2]  = aura.zone as u8;
        msg[3]  = aura.mode as u8;
        msg[4]  = aura.colour1.r;
        msg[5]  = aura.colour1.g;
        msg[6]  = aura.colour1.b;
        msg[7]  = aura.speed as u8;
        msg[8]  = aura.direction as u8;
        msg[10] = aura.colour2.r;
        msg[11] = aura.colour2.g;
        msg[12] = aura.colour2.b;
        msg
    }
}

pub enum Speed { Low = 0xe1, #[default] Med = 0xeb, High = 0xf5 }
pub enum Direction { #[default] Right = 0, Left = 1, Up = 2, Down = 3 }
pub enum AuraModeNum {
    #[default] Static = 0, Breathe = 1, RainbowCycle = 2, RainbowWave = 3,
    Star = 4, Rain = 5, Highlight = 6, Laser = 7, Ripple = 8,
    Pulse = 10, Comet = 11, Flash = 12,
}
```

**Two independent projects produce the same 13 bytes.** The only difference: G-Helper puts a
"random color" flag in `msg[9]`, asusctl leaves it 0.
The mode numbering is identical as well (**9 is skipped** — consistent with the finding in
the existing documents).

**The minimum sequence to write directly to `hidraw`** (conceptual, UNTESTED):

```
# 1) effect: 17 bytes
5D B3 00 <mode> <r1> <g1> <b1> <speed> <dir> <flag> <r2> <g2> <b2> 00 00 00 00
# 2) SET:    17 bytes
5D B5 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
# 3) APPLY:  17 bytes
5D B4 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

Because report 0x5D's **output** size is 127 bytes on this machine, in a hidraw
`write()` call the first byte is the report ID and the rest is padding.
Alternative: a 128-byte feature buffer via `HIDIOCSFEATURE`.

### 8.5 G-Helper's effect list — `AuraMode` (verbatim)

```csharp
public enum AuraMode : int
{
    AuraStatic     = 0,
    AuraBreathe    = 1,
    AuraColorCycle = 2,
    AuraRainbow    = 3,
    Star           = 4,
    Rain           = 5,
    Highlight      = 6,
    Laser          = 7,
    Ripple         = 8,
    AuraStrobe     = 10,
    Comet          = 11,
    Flash          = 12,
    HEATMAP        = 20,     // ↓ these are NOT IN THE FIRMWARE — G-Helper's software effects
    GPUMODE        = 21,
    AMBIENT        = 22,
    BATTERY        = 23,
    GRADIENT       = 24,
    ZONETEST       = 25,
    AUDIO          = 26,
    AUDIOPULSE     = 27,
}

public enum AuraSpeed : int { Slow = 0, Normal = 1, Fast = 2 }

public enum AuraBacklightType : byte
{
    Unknown   = 0x00,
    MultiZone = 0x02,
    PerKey    = 0x03,
    SingleZone= 0x04,
}
```

**The "effects" numbered 20–27 do not belong to the firmware** — G-Helper continuously computes
and sends colors on a timer:

| mode | what it does | timer interval |
|---|---|---|
| `HEATMAP` (20) | turns the CPU temperature into a color | 2000 ms |
| `GPUMODE` (21) | a color per GPU mode (Eco green / Std yellow / Ult red) | event-driven |
| `AMBIENT` (22) | a color taken from the screen contents (ambilight) | `aura_refresh` (Strix 100, others 300 ms) |
| `BATTERY` (23) | a color for the battery level | 30000 ms |
| `GRADIENT` (24) | a gradient across zones | one-shot |
| `ZONETEST` (25) | a zone-ordering test | one-shot |
| `AUDIO` (26) | audio spectrum | audio callback |
| `AUDIOPULSE` (27) | audio pulse | audio callback |

**This is a very important escape hatch for the GU606AX:** even if asusd says
`SupportedBasicModes=[0]`, a **software effect** (a new color pushed via `AuraStatic` every N ms)
always works. No hardware effect is needed at all. The HEATMAP/AMBIENT/BATTERY
logic can be copied directly.

Which effects get listed is decided by `GetModes()` — in brief:

```
isWhite               → Static, Breathe, Strobe
DynamicLightingOnly   → Static, Breathe(as ColorCycle), Rainbow, Strobe
always                → Static, Breathe, ColorCycle
isStrixKb (Multi/PerKey) → + Rainbow
perKey                → + Star, Rain, Highlight, Laser, Ripple, Comet, Flash
always                → + Strobe
Ally                  → + Battery (and stop)
others                → + Heatmap, GPU Mode, Ambient, Battery, Audio Spectrum, Audio Pulse
isStrixKb             → + Gradient, Zone Test
```

`HasSecondColor()` → a second color is enabled only for `AuraBreathe` and `GRADIENT`.
`HasRandomColor()` → a random-color option for `Star, Highlight, Laser, Ripple`.

### 8.6 Aura Probe — the device introducing itself

This is something asusd does not do and that will be **the most useful thing on the GU606AX**:

```csharp
public static byte[]? AuraProbe(bool query, string log = "Aura Probe")
{
    var device = FindDevices(AURA_ID)?.FirstOrDefault();
    int featLen = device.GetMaxFeatureReportLength();

    byte[][] primers = [
        [AURA_ID, 0xB9],
        [AURA_ID, .. Encoding.ASCII.GetBytes("ASUS Tech.Inc.")],
    ];
    byte[] queryBytes = [AURA_ID, 0x05, 0x20, 0x31, 0x00, 0x20];

    using var stream = device.Open();
    foreach (var primer in primers) stream.Write(primer);
    stream.Write(queryBytes);

    if (!query) return null;

    var response = new byte[featLen];
    response[0] = AURA_ID;
    stream.GetFeature(response);

    for (int i = 0; i < 4; i++)
        if (response[i] != queryBytes[i]) return null;      // echo verification

    return response;
}
```

Decoding the response (`DetectBacklightType()`, verbatim):

```csharp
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
const byte FEAT2_DEFAULT_COLOR       = 0x04;
const byte FEAT2_RGB_WHEEL           = 0x08;
const byte FEAT2_ONE_ZONE_RED_EFFECT = 0x10;
const byte FEAT2_BIT_FORMAT_KEY_POS  = 0x40;

string familyName = family switch
{
    0x01 => "Strix",   0x02 => "Flow",  0x04 => "Zephyrus",  0x08 => "TUF",
    0x10 => "NR2301",  0x20 => "Desktop", 0x00 => "(pre-2023)",
    _    => $"unknown(0x{family:X2})"
};

BacklightType = typeByte switch
{
    0x02 => MultiZone, 0x03 => PerKey, 0x04 => SingleZone, 0x00 => SingleZone,
    _    => Unknown
};

IsOldStrix  = feat1 == 0 && AppConfig.IsStrix();
if (IsOldStrix) feat1 = FEAT1_LOGO | FEAT1_LIGHTBAR;
HasLogo     = (feat1 & FEAT1_LOGO) != 0 || AppConfig.IsZ13();
HasLightbar = (feat1 & FEAT1_LIGHTBAR) != 0;
HasRearglow = (feat1 & (FEAT1_REARGLOW | FEAT1_VCUT)) != 0;
isStrix4Zone = BacklightType == MultiZone;
if (typeByte != 0x00 && (feat2 & FEAT2_ONE_ZONE_RED_EFFECT) != 0) isWhite = true;
```

> **This should be the very first thing done for the GU606AX.** The hardware tells you what it
> supports — no need for asusd's guesswork.
> Expected: `family = 0x04 (Zephyrus)`, `typeByte = 0x04 (SingleZone)`.
> **NOT YET RUN** — it needs root + hidraw3.
>
> Shell sketch (conceptual; writing to `hidraw` requires root):
> ```
> # 0x5D 0xB9 → primer 1
> # 0x5D "ASUS Tech.Inc." → primer 2
> # 0x5D 05 20 31 00 20 → query
> # then HIDIOCGFEATURE(0x5D) → a 128-byte response
> ```

### 8.7 Brightness and power zones

```csharp
public static void DirectBrightness(int brightness, string log)
{
    if (isACPI) Program.acpi.TUFKeyboardBrightness(brightness, log);       // TUF/Vivo: the WMI path
    if (AppConfig.IsAlly()) AsusHid.SetFeatureAura([0x5D, 0xBA, 0xC5, 0xC4, (byte)brightness]);
    else AsusHid.WriteInput([0x5A, 0xBA, 0xC5, 0xC4, (byte)brightness], log);   // ← the ROG path
}
```

**Packet: `5A BA C5 C4 <0..3>`.** None of this is needed on Linux —
`/sys/class/leds/asus::kbd_backlight/brightness` (0..3) already works
`[measured in the existing documents]`.

Power zones (boot / awake / sleep / shutdown × keyboard / logo / bar / lid / rear):

```csharp
static byte[] AuraPowerMessage(AuraPower flags)
{
    byte keyb = 0, bar = 0, lid = 0, rear = 0;

    if (flags.BootLogo)      keyb |= 1 << 0;
    if (flags.BootKeyb)      keyb |= 1 << 1;
    if (flags.AwakeLogo)     keyb |= 1 << 2;
    if (flags.AwakeKeyb)     keyb |= 1 << 3;
    if (flags.SleepLogo)     keyb |= 1 << 4;
    if (flags.SleepKeyb)     keyb |= 1 << 5;
    if (flags.ShutdownLogo)  keyb |= 1 << 6;
    if (flags.ShutdownKeyb)  keyb |= 1 << 7;

    if (flags.AwakeBar)      bar |= 1 << 0;
    if (flags.BootBar)       bar |= 1 << 1;
    if (flags.AwakeBar)      bar |= 1 << 2;      // (really twice in the source)
    if (flags.SleepBar)      bar |= 1 << 3;
    if (flags.ShutdownBar)   bar |= 1 << 4;

    if (flags.BootLid)       lid |= 1 << 0;
    if (flags.AwakeLid)      lid |= 1 << 1;
    if (flags.SleepLid)      lid |= 1 << 2;
    if (flags.ShutdownLid)   lid |= 1 << 3;
    if (flags.BootLid)       lid |= 1 << 4;
    if (flags.AwakeLid)      lid |= 1 << 5;
    if (flags.SleepLid)      lid |= 1 << 6;
    if (flags.ShutdownLid)   lid |= 1 << 7;

    if (flags.BootRear)      rear |= 1 << 0;
    if (flags.AwakeRear)     rear |= 1 << 1;
    if (flags.SleepRear)     rear |= 1 << 2;
    if (flags.ShutdownRear)  rear |= 1 << 3;
    if (flags.BootRear)      rear |= 1 << 4;
    if (flags.AwakeRear)     rear |= 1 << 5;
    if (flags.SleepRear)     rear |= 1 << 6;
    if (flags.ShutdownRear)  rear |= 1 << 7;

    return new byte[] { AsusHid.AURA_ID, 0xBD, 0x01, keyb, bar, lid, rear, 0xFF };
}
```

**Packet: `5D BD 01 <keyb> <bar> <lid> <rear> FF`.**
The `enabled: (states: [...])` structure inside asusd's `aura_19b6.ron` is the counterpart of
this. `ApplyPowerOff()` = all flags zero.

There are also **separate flags for battery mode**:

```csharp
bool backlightBattery = AppConfig.IsBacklightZones()
                        && (SystemInformation.PowerStatus.PowerLineStatus != PowerLineStatus.Online);
AwakeKeyb = backlightBattery ? AppConfig.IsOnBattery("keyboard_awake")
                             : AppConfig.IsNotFalse("keyboard_awake");
// AppConfig.IsOnBattery(zone) => Get(zone + "_bat", Get(zone)) != 0
```

### 8.8 Direct addressing (per-key / 4-zone) — `0xBC`

```csharp
const byte keySet       = 167;
const byte ledCount     = 178;
const ushort mapSize    = 3 * ledCount;
const byte ledsPerPacket= 16;

byte[] buffer = new byte[64];
buffer[0] = AsusHid.AURA_ID;   // 0x5D
buffer[1] = 0xBC;
buffer[2] = 0;
buffer[3] = 1;
buffer[4] = 1;
buffer[5] = 1;
buffer[6] = 0;                 // ← LED offset
buffer[7] = 0x10;              // ← how many LEDs in this packet (16)

if (init || initDirect)
{
    AsusHid.SetFeatureAura(new byte[] { 0x5D, 0xBC, (byte)(IsOldStrix ? 0 : 1) });
    Thread.Sleep(50);
}
// 167 LEDs, 16 at a time, with 1 ms between packets
// then the remaining 11 LEDs (lightbar etc.) with buffer[4]=0x04, buffer[5..7]=0
```

> **This path is NOT USED on the GU606AX.** Because `IsNoDirectRGB()` is true,
> G-Helper takes this branch inside `ApplyDirect(Color)`:
> ```csharp
> if (AppConfig.IsNoDirectRGB())
> {
>     AsusHid.SetFeatureAura(AuraMessage(AuraMode.AuraStatic, color, color, 0xeb));
>     AsusHid.SetFeatureAura(MESSAGE_SET);
>     return;
> }
> ```
> That is, **even live color streaming goes through the `0xB3` static packet**.
> This is **exactly consistent** with the measurement in the existing documents that
> *"`DirectAddressingRaw` is DEAD — the data is accepted but the LEDs do not change"*: this
> hardware simply does not support `0xBC` direct addressing.
>
> **The right path: `0xB3` static + `0xB5` + (`0xB4` if needed), every N ms.**

### 8.9 Slash Lighting — the GU606's lid strip

`SlashDevice.cs` — and **the critical subclass**:

```csharp
public SlashDevice(ushort productId = 0x193B) : base(0x0B05, productId, 128)
{
    Length = AppConfig.IsSlashLong() ? 35 : 7;        // ← GU606 → 35 segments
}

public static SlashDevice? Detect()
{
    if (HasSlashInterface(0x19B6, 0x5D)) return new SlashDeviceAura();   // ← THIS MACHINE
    if (HasSlashInterface(0x193B, 0x5E)) return new SlashDevice();
    return null;
}

private static bool HasSlashInterface(ushort productId, byte reportId)
    => DeviceList.Local.GetHidDevices(0x0B05, productId)
        .Any(d => d.GetMaxFeatureReportLength() >= 128
               && d.GetReportDescriptor().TryGetReport(ReportType.Feature, reportId, out _));

public class SlashDeviceAura : SlashDevice
{
    protected override byte reportID => 0x5D;
    public SlashDeviceAura() : base(0x19B6) { }
}
```

> **`0x19B6` + report `0x5D` + feature ≥ 128 → ALL THREE HOLD on this machine
> `[MEASURED]`.** So on this machine G-Helper would recognize `SlashDeviceAura`
> as the **35-segment** variant. The keyboard's Aura and Slash share **the same HID
> endpoint**; the distinction is in the command byte (`0xB3/B4/B5` = Aura,
> `0xD2/D3/D4/D7/D8` = Slash).

**The Slash command set (verbatim):**

```csharp
public void WakeUp()
{
    Set(CreatePacket(Encoding.ASCII.GetBytes("ASUS Tech.Inc.")), "SlashWakeUp");
    Set(CreatePacket([0xC2]), "SlashWakeUp");
    Set(CreatePacket([0xD1, 0x01, 0x00, 0x01 ]), "SlashWakeUp");
}

public void Init()
{
    Set(CreatePacket([0xD7, 0x00, 0x00, 0x01, 0xAC]), "SlashInit");
    Set(CreatePacket([0xD2, 0x02, 0x01, 0x08, 0xAB]), "SlashInit");
}

public void SetEnabled(bool status = true)
    => Set(CreatePacket([0xD8, 0x02, 0x00, 0x01, status ? (byte)0x00 : (byte)0x80]));

public void Save()
    => Set(CreatePacket([0xD4, 0x00, 0x00, 0x01, 0xAB]));

public void SetMode(SlashMode mode)
{
    Set(CreatePacket([0xD2, 0x03, 0x00, 0x0C]), "SlashMode");
    Set(CreatePacket([0xD3, 0x04, 0x00, 0x0C, 0x01, modeByte, 0x02, 0x42,
                      0x03, 0x13, 0x04, 0x11, 0x05, 0x12, 0x06, 0x13]), "SlashMode");
}

public void SetCustom(byte[] data, string? log = "Static Data")
{
    Set(CreatePacket([0xD2, 0x02, 0x01, 0x08, 0xAC]), null);
    Set(CreatePacket([0xD3, 0x03, 0x01, 0x08, 0xAC, 0xFF, 0xFF, 0x01, 0x05, 0xFF, 0xFF]), null);
    Set(CreatePacket([0xD4, 0x00, 0x00, 0x01, 0xAC]), null);
    ContinueCustom(data, log);
}

public void ContinueCustom(byte[] data, string? log)
{
    byte[] payload = new byte[] { 0xD3, 0x00, 0x00, (byte)Length };    // Length = 35
    Set(CreatePacket(payload.Concat(data.Take(Length)).ToArray()), log);
}

public void SetOptions(bool status, int brightness = 0, int interval = 0)
{
    byte brightnessByte = (byte)(brightness * 85.333);     // 0..3 → 0/85/170/255
    Set(CreatePacket([0xD3, 0x03, 0x01, 0x08, 0xAB, 0xFF, 0x01,
                      status ? (byte)0x01 : (byte)0x00, 0x06, brightnessByte, 0xFF, (byte)interval]));
}

public void SetBatterySaver(bool status)
    => Set(CreatePacket([0xD8, 0x01, 0x00, 0x01, status ? (byte)0x80 : (byte)0x00]));

public void SetLidCloseAnimation(bool status)
    => Set(CreatePacket([0xD8, 0x00, 0x00, 0x02, 0xA5, status ? (byte)0x00 : (byte)0x80]));

public void SetSleepActive(bool status)
{
    Set(CreatePacket([0xD2, 0x02, 0x01, 0x08, 0xA1]), "SlashSleepInit");
    Set(CreatePacket([0xD3, 0x03, 0x01, 0x08, 0xA1, 0x00, 0xFF,
                      status ? (byte)0x01 : (byte)0x00, 0x02, 0xFF, 0xFF]));
}
```

The packet shell: `SlashPacket(byte[] command, byte reportID = 0x5E) : base(reportID, 128, command)`
— that is, **[reportID] + the command + zero padding up to 128**. In `SlashDeviceAura` the
reportID is `0x5D`.

**Mode codes (verbatim):**

```csharp
{ SlashMode.Static,       0x06 },
{ SlashMode.Bounce,       0x10 },
{ SlashMode.Slash,        0x12 },
{ SlashMode.Loading,      0x13 },
{ SlashMode.BitStream,    0x1D },
{ SlashMode.Transmission, 0x1A },
{ SlashMode.Flow,         0x19 },
{ SlashMode.Flux,         0x25 },
{ SlashMode.Phantom,      0x24 },
{ SlashMode.Spectrum,     0x26 },
{ SlashMode.Hazard,       0x32 },
{ SlashMode.Interfacing,  0x33 },
{ SlashMode.Ramp,         0x34 },
{ SlashMode.GameOver,     0x42 },
{ SlashMode.Start,        0x43 },
{ SlashMode.Buzzer,       0x44 },
{ SlashMode.FX1,          0x60 },
{ SlashMode.FX2,          0x61 },
{ SlashMode.FX3,          0x62 },
// BatteryLevel, Audio, AudioSpectrum → software side, no mode code
```

The software-side patterns:

```csharp
private byte[] GetPercentagePattern(int brightness, double percentage)
{
    double step = 100.0 / Length;                     // 100/35 = 2.857
    int bracket = (int)Math.Floor(percentage / step);
    if (bracket >= Length) return Enumerable.Repeat((byte)(brightness * 85.333), Length).ToArray();

    byte[] batteryPattern = new byte[Length];
    for (int i = Length - 1; i > Length - 1 - bracket; i--)
        batteryPattern[i] = (byte)(brightness * 85.333);
    batteryPattern[Length - 1 - bracket] = (byte)(((percentage % step) * brightness * 85.333) / step);
    return batteryPattern;
}

public void SetAudioPattern(int brightness, double bass, double treble)
{
    byte[] payload = new byte[Length];
    double step = 100.0 / Length;
    for (int i = 0; i < Length; i++)
    {
        double s = step * i, e = step * (i + 1);
        if (bass   > s) payload[Length-1-i] |= (byte)(Math.Min((bass  -s)/(e-s),1) * brightness * 0x20);
        if (treble > s) payload[Length-1-i] |= (byte)(Math.Min((treble-s)/(e-s),1) * brightness * 0x50);
    }
    ContinueCustom(payload, null);
}
```

> **This is a piece of hardware that NEVER appears in the existing documents.**
> `01-donanim-gercekleri.md` marks AniMe as "dead", and rightly so — AniMe (`0x193B`) is a
> separate device. But **Slash is different**: it uses the same keyboard HID. Whether the
> GU606AX's lid actually carries a ROG Slash strip must be **verified physically**;
> G-Helper's table says "GU606 → SlashLong (35 segments)".
>
> **Test:** `asusctl slash` (asusctl 6.x has a `slash` subcommand), or writing
> `5D D7 00 00 01 AC` + `5D D2 02 01 08 AB` directly to `hidraw3`.
> **UNTESTED.**

### 8.10 LampArray (Windows Dynamic Lighting) — absent on this machine

```csharp
static HidDevice? FindDevice()
{
    foreach (byte b in new byte[] { 0x00, 0x40 })
        foreach (var device in AsusHid.FindDevices((byte)(b + 0x04), AsusHid.MAIN_AURA_PIDS))
            if (device.GetReportDescriptor().TryGetReport(ReportType.Feature, (byte)(b + 0x06), out _))
            { ridBase = b; return device; }
    return null;
}
static byte RidAttr     => (byte)(ridBase + 0x01);
static byte RidRequest  => (byte)(ridBase + 0x02);
static byte RidResponse => (byte)(ridBase + 0x03);
static byte RidMulti    => (byte)(ridBase + 0x04);
static byte RidControl  => (byte)(ridBase + 0x06);
```

This machine's descriptor has neither a `0x04` nor a `0x44` **feature** report
`[MEASURED]` → **the LampArray path is closed.** On Linux there is no driver for it anyway.
So on the GU606AX the only path is `0x5D`.

---

## 9. UX decisions — why G-Helper is loved

### 9.1 The README's own claim (verbatim)

> **Advantages**
> 1. Seamless and automatic GPU switching
> 2. All performance modes can be fully customized with power limits and fan curves
> 3. Lightweight. Just a single exe to run. Doesn't install anything in your system.
> 4. Simple and clean native UI with easy access to all settings
> 5. FN-Lock and custom hotkeys

And at the very bottom, the note that defines the project (verbatim):

> G-Helper is **NOT** an operating system, firmware, or driver. It **DOES NOT**
> "run" your hardware in real-time anyhow.
> It's an app that lets you select one of the predefined operating modes created
> by manufacturer (and stored in BIOS) and optionally(!) set some settings that
> already exist on your device same as Armoury Crate can.
> **The role of G-Helper for your laptop is similar to the role of a remote
> control for your TV.**

**This should be your own application's manifesto too.** "I am not driving the hardware, I am
a remote control for what the firmware already offers."

### 9.2 Window placement — bottom right corner, just above the system tray

```csharp
var screen = Screen.PrimaryScreen ?? Screen.FromControl(settingsForm);
settingsForm.WindowState = FormWindowState.Normal;
settingsForm.Location = screen.WorkingArea.Location;
settingsForm.Left = screen.WorkingArea.Width - 10 - settingsForm.Width;
settingsForm.Top  = screen.WorkingArea.Height - 10 - settingsForm.Height;
settingsForm.Show();
settingsForm.ShowAll();
settingsForm.Left = screen.WorkingArea.Width - 10 - settingsForm.Width;   // ← twice, for DPI
```

**The window does not open centered.** It appears right above the tray icon, in the bottom
right corner of the screen — like Windows' own quick settings panels. This gives the feeling
"this is not an application, it is a panel". The GNOME equivalent: a quick-settings style
popover, or a window pinned to the corner with `gtk_layer_shell`.

Behavior on a repeat click:

```csharp
public static void SettingsToggle(bool checkForFocus = true, bool trayClick = false)
{
    if (settingsForm.Visible)
    {
        // If helper window is not on top, this just focuses on the app again
        // Pressing the ghelper button again will hide the app
        if (checkForFocus && !settingsForm.HasAnyFocus(trayClick) && !AppConfig.Is("topmost"))
            settingsForm.ShowAll();     // if it is behind, bring it to the front
        else
            settingsForm.HideAll();     // if it is in front, hide it
    }
    else { /* open */ }
}
```

**A subtle detail:** when the shortcut is pressed, a window that is behind is **brought
forward**, and one that is in front is **hidden**. A naive "toggle" implementation would hide
the window even when it was behind, which would be infuriating.

### 9.3 The tray menu — `SetContextMenu()`

The structure (verbatim order):

```
[Performance Mode]        ← heading, Enabled=false
  Silent                  ← Checked = (mode == currentMode)
  Balanced
  Turbo
  Custom 1 …              ← if present
  ─────
[GPU Mode]                ← heading (only when isGpuSection)
  Eco Mode
  Standard
  Ultimate                ← Visible = isMuxGpu
  Optimized
  ─────
  B&W Tray Icon           ← Checked, changes instantly on click
  … (overlay, in-game, exit etc.)
```

Code details:

```csharp
contextMenuStrip.ShowCheckMargin = true;
contextMenuStrip.ImageScalingSize = new Size(16, 16);
contextMenuStrip.ShowImageMargin = false;
Padding padding = new Padding(5, 5, 5, 5);

var title = new ToolStripMenuItem(Properties.Strings.PerformanceMode);
title.Enabled = false;                        // a heading = a non-clickable item
```

**The menu is rebuilt every time it opens** (`Items.Clear()` + `Dispose()`), so the check marks
always reflect the real state. Custom modes are added dynamically.

`trayIcon.MouseMove += TrayIcon_MouseMove;` → **the sensors are refreshed when the mouse moves
over the tray icon** (`RefreshSensors()`), so the tooltip is current.
A small detail, but a noticeable one.

Tray icon resilience:

```csharp
var trayRetry = new System.Windows.Forms.Timer { Interval = 5000 };
trayRetry.Tick += (_, _) => { trayRetry.Dispose(); trayIcon.Visible = false; trayIcon.Visible = true; };
trayRetry.Start();
WM_TASKBARCREATED = RegisterWindowMessage("TaskbarCreated");
```

If Explorer crashes, the icon comes back. The GNOME equivalent: re-registering the
`StatusNotifierItem`.

### 9.4 Shortcuts (README, verbatim)

```
Fn + F5 / Fn + Shift + F5                     → performance mode forward / back
Ctrl + Shift + F5 / Ctrl + Shift + Alt + F5   → the same (for external keyboards)
Ctrl + Shift + F12                            → the G-Helper window
Ctrl + M1 / M2                                → display brightness − / +
Shift + M1 / M2                               → keyboard backlight − / +
Fn + V                                        → Visual mode cycle
Fn + C  /  Fn + Esc                           → Fn-Lock
Fn + Ctrl + F7/F8  /  Ctrl+Shift+Alt+F7/F8    → flicker-free dimming − / +
Fn + Shift + F7 / F8                          → Matrix / Slash brightness
Ctrl + Shift + F20                            → mute the microphone
Ctrl + Shift + Alt + F13                      → display refresh rate
Ctrl + Shift + Alt + F14                      → Eco GPU
Ctrl + Shift + Alt + F15                      → Standard GPU
Ctrl + Shift + Alt + F16 / F17 / F18          → Silent / Balanced / Turbo
Ctrl + Shift + Alt + F19 / F20                → Custom 1 / Custom 2
Ctrl + Shift + Alt + O                        → in-game overlay
Ctrl + Shift + Alt + Mouse Drag / Click / Wheel → move overlay / mode / size
```

**A design decision:** keys such as `F13`–`F20`, which *do not exist on a physical keyboard*,
are used. That way tools like Stream Deck, AutoHotkey and macro keyboards can drive G-Helper
**without a CLI**. seerge refused to add a CLI
(issues #652, #1637) but left this door open.

Configurable (config.json):

```
keybind_profile        = 116  (F5)
keybind_app            = 123  (F12)
keybind_overlay        = 79   (O)
modifier_keybind       = "control-shift"
modifier_keybind_alt   = "control-shift-alt"
skip_hotkeys           = 1 → turn off all the extra shortcuts
```

### 9.5 Customizable hardware keys

`KeyProcess(string name)` — the defaults:

```csharp
string action = AppConfig.GetString(name);
if (action is null || action.Length <= 1)
{
    if (name == "m4")   action = "ghelper";
    if (name == "m5")   action = "performance";
    if (name == "fnf4") action = "aura";
    if (name == "fnf5") action = "performance";
    if (name == "m3" && !AsusService.IsAsusOptimizationRunning()) action = "micmute";
    if (name == "fnc")  action = "fnlock";
    if (name == "fnv")  action = "visual";
    if (name == "fne")  action = "calculator";
}
```

The selectable actions (all of the `switch (action)` branches):

```
mute            volume_down     volume_up      backlight_down   backlight_up
play            screenshot      lock           screen           miniled
aura            visual          performance    ghelper          fnlock
overlay         micmute         brightness_up  brightness_down
screenpad_up    screenpad_down  custom         calculator       controller
touchscreen
```

`custom` → from the wiki (verbatim):
> **Run Application:** the full path in quotes
> (`"C:\Program Files\...\BF2042.exe"`)
> **Simulate Keys:** space-separated virtual key codes
> (`0x2C` = PrintScreen; `0x11 0xA0 0x31` = Ctrl+Shift+1)

**A hidden recovery shortcut** — a very clever idea:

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

**If the display is gone in Ultimate mode** (a black screen when the dGPU driver is missing),
holding the three modifiers plus M4 for 3 seconds switches the MUX back to hybrid and reboots.
**Make sure your own application has an equivalent** — on Linux, MUX/eco transitions are the
riskiest operation there is.

### 9.6 The notification (toast) and the OSD

```csharp
public void Toast()
{
    Program.toast.RunToast(Modes.GetCurrentName(),
        SystemInformation.PowerStatus.PowerLineStatus == PowerLineStatus.Online
            ? ToastIcon.Charger : ToastIcon.Battery);
}
```

The mode name is shown together with a **power source icon**. So while saying "Turbo" it also
tells you "I am plugged in". It can be turned off with `disable_osd = 1`.

Toast icons: `Charger, Battery, BrightnessUp, BrightnessDown, Microphone,
MicrophoneMute, Touchpad` (plus others).

### 9.7 Automation — what happens on an AC/DC transition

The order in `SetAutoModes()` (verbatim):

```csharp
public static bool SetAutoModes(bool powerChanged = false, bool init = false, bool wakeup = false)
{
    int skipDelay = wakeup ? 10000 : 3000;
    if (init) gpuControl.CaptureNvBootState();

    lock (autoLock)
    {
        if (Math.Abs(now - lastAuto) < skipDelay) return false;
        lastAuto = now;
    }

    currentSource = ReadPowerSource();
    Logger.WriteLine("AutoSetting for " + PowerLineStatus);

    BatteryControl.AutoBattery(init);            // 1. charge limit
    if (init) InputDispatcher.InitScreenpad();
    DynamicLightingHelper.Init();
    ScreenControl.InitOptimalBrightness();

    inputDispatcher.Init();                      // 2. hotkey/backlight timeout settings

    modeControl.AutoPerformance(powerChanged);   // 3. PERFORMANCE MODE

    settingsForm.matrixControl.SetDevice(true);  // 4. AniMe / Slash
    InputDispatcher.InitStatusLed();
    if (init) NumberPad.Init();
    XGM.InitLight();

    if (AppConfig.IsAlly()) allyControl.Init();
    else InputDispatcher.AutoKeyboard();         // 5. keyboard backlight

    bool switched = gpuControl.AutoGPUMode(delay: 1000);   // 6. GPU mode (Optimized)
    if (!switched) { gpuControl.InitGPUMode(); ScreenControl.AutoScreen(); }

    ScreenControl.InitMiniled();                 // 7. panel
    VisualControl.InitBrightness();

    return true;
}
```

**The automation list (README, verbatim):**
> - Performance Mode switching when on battery or plugged in
> - Optimized GPU mode - disables dGPU on battery and enables when plugged in
> - Auto Screen refresh rate (60Hz on battery and max Hz when plugged)
> - Keyboard backlight timeout on battery or when plugged in

Profile memory:

```csharp
public void AutoPerformance(bool powerChanged = false)
{
    int mode = AppConfig.Get("performance_" + Program.PerformanceKey());   // separate for AC/DC/USB-C
    Logger.WriteLine($"{Program.currentSource} Performance Mode: {Modes.GetName(...)}");
    if (mode != -1) SetPerformanceMode(mode, powerChanged);
    else            SetPerformanceMode(Modes.GetCurrent());
}

public static void SetCurrent(int mode)
{
    AppConfig.Set("performance_" + Program.PerformanceKey(), mode);   // ← every choice is saved
    AppConfig.Set("performance_mode", mode);
}
```

**The user never configures a separate "AC profile / DC profile" setting.** If you picked Turbo
while plugged in and Silent while unplugged, the application **learns that by itself**. This is
a very powerful design that cuts down the number of settings.

### 9.8 Keyboard backlight timeout

```csharp
System.Timers.Timer timer = new(AppConfig.Get("keyboard_timeout_refresh", 1000));
public static bool backlightActivity = true;

kb_timeout = AppConfig.Get("keyboard_timeout", 60);        // seconds
if (backlightActivity && iddle.TotalSeconds > kb_timeout) backlightActivity = false;   // turn off
if (!backlightActivity && iddle.TotalSeconds < kb_timeout) backlightActivity = true;   // turn on

timer.Enabled = AppConfig.Get("keyboard_timeout") > 0
                && PowerLineStatus != PowerLineStatus.Online
             || AppConfig.Get("keyboard_timeout_ac") > 0 && ...;   // ("Timeout when plugged / on battery")
```

`backlightActivity` also **stops the software effect timer**:

```csharp
private static void Timer_Elapsed(...)
{
    if (!InputDispatcher.backlightActivity) return;     // don't burn CPU while idle
    if (Mode == AuraMode.HEATMAP)      CustomRGB.ApplyHeatmap();
    else if (Mode == AuraMode.BATTERY) CustomRGB.ApplyBattery();
    else if (Mode == AuraMode.AMBIENT) CustomRGB.ApplyAmbient();
}
```

### 9.9 Session lock / sleep / shutdown

```csharp
SessionLogon / SessionUnlock / ConsoleConnect:
    ProcessHelper.KillSmartDisplayControl();
    Aura.sessionLock = false;
    ScreenControl.AutoScreen();
    Aura.ApplyAura();                     // bring the lights back
    (after 2 s) modeControl.AutoCPUTemp();

SessionLock:
    Aura.sessionLock = true;

SessionEnding (shutdown):
    gpuControl.StandardModeFix();
    modeControl.ShutdownReset();
    BatteryControl.AutoBattery();
    InputDispatcher.ShutdownStatusLed();

PowerModes.Suspend:
    gpuControl.StandardModeFix();
    modeControl.ShutdownReset();
    InputDispatcher.ShutdownStatusLed();
```

The Linux equivalents: the `logind` `PrepareForSleep` / `PrepareForShutdown` signals, and
`org.gnome.ScreenSaver` `ActiveChanged`.

### 9.10 Does the profile change when a game starts? — **NO**

The source was scanned from end to end: **G-Helper has NO profile switching tied to process/game
detection.** There is only:

- `EtwFpsMonitor` — measuring FPS via ETW to show it in the overlay
  (`overlay_game_only` shows the overlay only during a game)
- `mode_command` — running a user command **when the mode changes** (not the other way round)
- `HardwareControl.IsUsedGPU()` — a "is the GPU busy" check before switching to Eco
- `KillGPUApps()` — terminating processes using the dGPU while switching to Eco

seerge's rationale (issue #1637): the application is built to **run continuously in the
background and react to system events**; process monitoring was never added to that philosophy.

> **An opportunity for your own application.** On Linux this is very easy:
> `sd_notify`/cgroup monitoring, or simply scanning `/proc` for a
> "Turbo if Steam/Proton is running" rule. Something G-Helper **does not do** but that users
> keep asking for.

### 9.11 The configuration file — resilience

```csharp
private static void WriteAtomic(string path, string content)
{
    string tmp = path + ".tmp";
    File.WriteAllText(tmp, content);
    using (var fs = new FileStream(tmp, FileMode.Open, FileAccess.Write))
        fs.Flush(flushToDisk: true);            // fsync
    if (File.Exists(path)) File.Replace(tmp, path, path + ".bak");   // leaving a backup behind
    else File.Move(tmp, path);
}

// load order:
if (!TryLoadConfig(configFile)
 && !TryRecoverConfig(configFile)          // recovering broken JSON with a regex
 && !TryLoadConfig(configFile + ".bak")
 && !TryLoadConfig(fallbackConfigFile)) Init();
```

The recovery routine (verbatim):

```csharp
private static readonly Regex KeyValueRegex = new(
    @"""((?:\\.|[^""\\])*)""\s*:\s*(""(?:\\.|[^""\\])*""|-?\d+(?:\.\d+)?|true|false|null)");

private static bool TryRecoverConfig(string path)
{
    var pairs = new Dictionary<string, string>();
    foreach (Match m in KeyValueRegex.Matches(File.ReadAllText(path)))
        pairs["\"" + m.Groups[1].Value + "\""] = m.Groups[2].Value;
    if (pairs.Count == 0) return false;
    string rebuilt = "{" + string.Join(",", pairs.Select(p => p.Key + ":" + p.Value)) + "}";
    config = JsonSerializer.Deserialize<Dictionary<string, object>>(rebuilt, LenientOptions);
    return true;
}
```

Writes are **debounced by 2 seconds** (`Timer(2000) { AutoReset = false }`) — dragging a slider
does not write to disk a hundred times.

Config locations:
```
%APPDATA%\GHelper\config.json                             (normal)
%PROGRAMDATA%\GHelper\config.json                         (when running as SYSTEM; a synced copy)
<application folder>\config.json                          (portable mode — takes precedence if present)
```

**Portable mode** is a much-loved feature: if there is a `config.json` next to the exe, it uses
that and writes nothing to the system.

### 9.12 Other much-loved behaviors

| behavior | code |
|---|---|
| Stopping the ASUS services | `AsusService.StopOnStartup()`, the "Stop Services" button |
| Warning when Armoury is running | `settingsForm.VisualiseArmoury(AsusService.IsArmouryRunning())` |
| Driver/BIOS updates | `rog.asus.com/support/webapi/product/GetPDBIOS` + `GetPDDrivers` |
| Installing an ICC color profile | model table → download a zip from the ASUS CDN (§10.3) |
| Following the theme | `SystemEvents.UserPreferenceChanged` → dark/light theme instantly |
| Single-instance guard | `ProcessHelper.CheckAlreadyRunning()` |
| Lowering the priority | `ProcessHelper.SetPriority()` |
| Cleaning up old files | deleting `WinRing0x64.sys/.dll` (a driver abandoned for security reasons) |
| Unhandled error log | `AppDomain.UnhandledException` + `TaskScheduler.UnobservedTaskException` |
| Startup counter | `start_count` — "which launch is this" information when asking for support |

`SkipList` — the ASUS bloatware hidden from the update list (verbatim):

```csharp
static readonly string[] SkipList = {
    "Armoury Crate & Aura Creator Installer", "MyASUS", "ASUS Smart Display Control",
    "Aura Wallpaper", "Virtual Pet", "Virtual Pet- Ultimate Edition", "ROG Font V1.5",
    "Armoury Crate Control Interface", "Virtual Assistant" };
```

### 9.13 Config keys — the full list from the wiki

Source: [Power-user-settings wiki](https://github.com/seerge/g-helper/wiki/Power-user-settings)

| key | meaning | default |
|---|---|---|
| `language` | language | system language |
| `scheme_0/1/2` | the Balanced/Turbo/Silent power plan GUID | 381b4222… / 8c5e7fda… / 381b4222… |
| `scheme_usbc_0/1/2` | USB-C-specific power plans | none |
| `usbc_profile` | remember a separate mode for USB-C vs barrel | none |
| `xgm_special` | alternative activation for the XG Mobile 6850XT | none |
| `ui_mode` | UI theme override | "windows" |
| `theme` | flat button style without gradients | modern |
| `skip_aura` | skip RGB init at startup | none |
| `aura_refresh` | Ambient refresh (ms) | 300 |
| `max_brightness` | maximum keyboard brightness | none |
| `no_rgb` | hide unsupported RGB modes | none |
| `temp_freeze/cold/warm/hot` | heatmap temperature thresholds | 20/40/65/90 °C |
| `color_freeze/cold/warm/hot` | heatmap colors | #0000FF/#008000/#FFFF00/#FF0000 |
| `color_eco/standard/ultimate` | GPU mode colors | #008000/#FFFF00/#FF0000 |
| `audio_decay` | decay rate in Audio mode | 70 |
| `hide_visual` | hide the Visual mode selector | none |
| `disable_osd` | turn off the mode/backlight OSD | none |
| `mouse_battery` | show the exact percentage for the mouse | none |
| `overlay_color_cpu/gpu` | overlay colors | #3CDCFF / #00FF50 |
| `overlay_alpha` | overlay background opacity (0-255) | 128 |
| `overlay_names` | CPU/GPU model name | 0 |
| `overlay_show_fps/temp/fans/chart/power/usage/ram` | overlay components | 1 |
| `overlay_show_battery` | overlay battery | 0 |
| `disable_tablet` | disable the automatic touchpad shutoff on the X13/X16 | none |
| `skip_hotkeys` | turn off the extra shortcuts | none |
| `keybind_profile` | mode cycle key | F5 (116) |
| `keybind_app` | window key | F12 (123) |
| `keybind_overlay` | overlay key | O (79) |
| `modifier_keybind` | primary modifier | "control-shift" |
| `modifier_keybind_alt` | alternative modifier | "control-shift-alt" |
| `max_gpu_core` / `max_gpu_memory` | GPU offset upper bound | 250 MHz |
| `min_gpu_core` / `min_gpu_memory` | GPU offset lower bound | 0 MHz |
| `reapply_time` | re-apply the CPU temperature limit (s) | none |
| `min_temp` | lower bound of the AMD CPU temperature limit | default |
| `min_uv` / `max_uv` | CPU undervolt range | −40 / 0 mV |
| `min_igpu_uv` / `max_igpu_uv` | iGPU undervolt range | −40 / 0 mV |
| `clamshell_default_lid_action` | lid action while in clamshell (0-3) | 1 (Sleep) |
| `clamshell_battery` | automatic clamshell on battery | none |
| `save_dimming` | save the dimming levels | none |
| `min_rate` / `max_rate` | refresh rate buttons | 60 Hz / automatic |
| `stop_ac` | let "Stop Services" also stop the AC services | none |
| `nv_restart` | restart the NV Container when the dGPU comes up | none |
| `shutdown_gpu` | turn the GPU on at shutdown | none |
| `gpu_mode_force_set` | force the last GPU mode at application startup | none |
| `mode_reapply` | re-apply the mode on a dGPU change | none |
| `charger_delay` | plug/unplug delay (ms) | immediate (at least 2000) |
| `disable_power_event` | disable mode changes on power events | none |
| `skip_powermode` | do not change the Windows power mode | none |
| `slash_custom` | custom Slash pattern | "FF-FF-FF-FF-FF-FF-FF" |
| `slash_sleep` | sleep animation when the lid closes | none |
| `matrix_sleep` / `matrix_startup` / `matrix_shutdown` | AniMe animations | 1 |
| `matrix_time` / `matrix_date` | Matrix time/date format | "HH:mm" / "yy.MM.dd" |

**Present in the source but not in the wiki** (from scanning the code):

```
debug          fan_scale       fan_clamp      fan_rpm        fan_max_0/1/2
manual_mode    status_mode     mode_delay     mode_command   reapply_time
aspm           bw_icon         overlay        overlay_game_only
topmost        charge_full     charge_limit   charge_watt
optimized_usbc gpu_auto        gpu_mode       refresh_delay  nv_delay
keyboard_timeout  keyboard_timeout_ac  keyboard_timeout_refresh
keyboard_awake / _boot / _sleep / _shutdown  (+ _logo/_bar/_lid variants, + the "_bat" suffix)
aura_mode  aura_speed  aura_color  aura_color2  rear_mode  rear_color
mouse_aura_sync  backlight_type  lighting_init  force_miniled  no_overdrive
sleep_reset  shutdown_reset  mid_fan  xgm_fan  xmg_light  nv_platform
performance_0/1/2   mode_base_N  mode_name_N   start_count
hysteresis_up_N  hysteresis_down_N
```

---

## 10. G-Helper data specific to the GU606 / GU606AX

### 10.1 Slash Lighting — 35 segments

```csharp
public static bool IsSlashLong() =>
    ContainsModel("GA405") || ContainsModel("GU405")
 || ContainsModel("GU606") || ContainsModel("GX651");
// SlashDevice ctor: Length = AppConfig.IsSlashLong() ? 35 : 7;
```

`SlashDevice.Detect()` → `HasSlashInterface(0x19B6, 0x5D)` → **satisfied** on this machine
`[MEASURED: report 0x5D, feature 127+1 = 128 ≥ 128]`.

Conclusion: **a 35-segment Slash strip is expected on the GU606AX**, driven over the same
hidraw as the keyboard. Physical verification is required.

### 10.2 The 60/80/100 charge limit

```csharp
public static bool IsChargeLimit6080() =>
    ContainsModel("GU405") || ContainsModel("GU606") || ContainsModel("H760")
 || ContainsModel("GA403") || ContainsModel("GU605") || ContainsModel("GA605")
 || ContainsModel("GA503R") || (IsTUF() && !(...));
```

→ the rounding in §7.1. On this machine `charge_control_end_threshold = 80`
`[MEASURED]` — exactly one of the permitted values.

### 10.3 ICC color profile — an exact model match

`ColorProfileHelper.cs`, with the base URL obfuscated in base64
(*"Base URL is encoded in Base64 to avoid being easily scraped by bots"*):

```
aHR0cHM6Ly9kbGNkbi1yb2dib3hidTEuYXN1cy5jb20vcHViL0FTVVMvQVBTZXJ2aWNlL0dhbWluZy9TWVMvUk9HUy8=
  ↓ base64 decode
https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/
```

**Exactly this machine** appears in the table:

```csharp
{"GU606AX", "39549-QXCZ85-5b1955e3b53b97dc7edd9d9f337a7c95.zip"},
```

The full URL:

```
https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/39549-QXCZ85-5b1955e3b53b97dc7edd9d9f337a7c95.zip
```

Close relatives (for reference):

```csharp
{"GU605CH", "22118-KAKRIQ-b2b88103b3bd650bdfd526a4a64be94f.zip"},
{"GU605CM", "22119-AIQFFC-12e1e36bcc6b917210c454177c012146.zip"},
{"GU605CP", "22120-SJ4WQL-331fc48fa8fe4494f52492b143a4c5c0.zip"},
{"GU605CR", "22121-IEKEQ3-5265006f98166fe397a0a9ffac782e87.zip"},
{"GU605CW", "22123-63UFOU-d8c179200a0ddd661e8b8838ad023452.zip"},
{"GU605CX", "22122-M8J9C2-029d307fdbc49dd80dca79e1c8ed6e32.zip"},
{"GU605MI", "19271-93QRMU-eab4115ee09fb9bbd86facec08a822a1.zip"},
{"GU605MU", "19272-RDZDEJ-4380e52eab6a3742613c2f694a19da1e.zip"},
{"GU605MV", "19274-1T9PKS-d05273f430d255ad1779cf6a7eb57db3.zip"},
{"GU605MY", "19273-F4A493-2bc9083d99e7827b4580311d34f8998b.zip"},
{"GU605MZ", "19275-52DG5X-1072d6f4fdc5b9cbb304da7146f05a79.zip"},
{"GU405AA", "37465-Q52GES-ab22ef1d149434d0a78150c5a0eab637.zip"},
{"GU405AK", "37466-OJ99V8-69f0ccf46ab914922ceb9340358068d3.zip"},
{"GU405AL", "37467-Z83LNK-b5137a345238f10233457338de822e56.zip"},
{"GU405AM", "37468-LO6O2X-421d13ba9a4fcfde2fe4c49604b63299.zip"},
{"GU405AN", "37469-ZPRMP0-c6858152464d0d1679d8b914b4630c18.zip"},
```

Model detection splits `Win32_BIOS.SMBIOSBIOSVersion` on `.` and takes **the first part** as
the short model and **the second part** as the BIOS version:

```csharp
string raw = obj["SMBIOSBIOSVersion"]?.ToString() ?? string.Empty;
string[] parts = raw.Split('.');
return parts.Length > 1 ? (parts[1], parts[0]) : (string.Empty, raw);
//                          BIOS      ModelShort
```

The Linux equivalent: `/sys/class/dmi/id/bios_version` (e.g. `GU606AX.301`).

> **For your application:** you can download the ICC profile for the OLED panel, drop it
> under `~/.local/share/icc/`, and register it with `colord`/GNOME Color.
> The ZIP contains `.icm` files (`ZipFile.ExtractToDirectory`).
> **No download was performed** — only the URL was recorded.

### 10.4 The driver/BIOS update API

```csharp
string biosUrl    = $"https://rog.asus.com/support/webapi/product/GetPDBIOS?website=global&model={model}&cpu={model}{rogParam}";
string driversUrl = $"https://rog.asus.com/support/webapi/product/GetPDDrivers?website=global&model={model}&cpu={model}&osid=52{rogParam}";
```

If the result comes back empty it retries with a random `&tag=NN` appended
(*"fallback for bugged API"*). The response structure:
`Result.Obj[].Files[].{Title, Version, DownloadUrl.Global, ReleaseDate, HardwareInfoList}`.

It can be used directly for BIOS updates on Linux (download the `.CAP`
file → EZ Flash / USB).

### 10.5 Limits derived for the GU606AX

| constant | value | why |
|---|---|---|
| `MaxTotal` | **150 W** | `IsAdvantageEdition/IsG14AMD/IsX13/IsAlly/IsIntelHX/IsCPULight/IsZ1325/IsOnlyAIMAX` are all false |
| `DefaultTotal` | 80 W | same |
| `MinTotal` | 5 W | fixed |
| `MaxCPU` | 100 W | fixed |
| `MinCPU` | 5 W | fixed |
| `MinGPUBoost` / `MaxGPUBoost` | 5 / **25 W** | none of `DynamicBoost5/15/20` match |
| `MinGPUPower` / `MaxGPUPower` | 0 / 70 W | fixed |
| `MinGPUTemp` / `MaxGPUTemp` | 75 / 87 °C | fixed |
| `PCoreMin/Max`, `ECoreMin/Max` | 4/16, 0/16 | fixed; the real bound comes from `CORES_MAX/MIN` via DSTS |
| fan max (CPU/GPU/Mid) | **58/58/58** (×100 RPM) | the GU606 is not in the table → default |
| fan min | 18 | the GU606 is not in the table |
| Slash length | **35** | `IsSlashLong()` |

> `nv_base_tgp = 95` is read on this machine `[existing documents]`.
> Adding `GPU_POWER` (0–70) gives a theoretical ceiling of **165 W** — plausible for an
> RTX 5090 Max-Q. But `nv_tgp` is **ENODEV** on this machine; it can only be attempted
> through debugfs.

---

## 11. Portability to Linux — feature by feature

Column meanings:
**A** = asusd D-Bus · **S** = direct sysfs · **D** = debugfs WMI (root) ·
**H** = hidraw · **X** = solved in software · **✗** = no path

| G-Helper feature | how on Linux | path |
|---|---|---|
| Read/write the profile (quiet/balanced/perf) | `platform-profile-N/profile` (found via `name`) | **S** |
| The `Manual` profile (4) | `echo 0x00120075 > dev_id; echo 4 > ctrl_param; cat devs` | **D** |
| Confirming the profile took effect | read back `asus-nb-wmi/throttle_thermal_policy` | **S** |
| EPP | `cpu*/cpufreq/energy_performance_preference` | **S** |
| CPU boost | `cpufreq/boost` or `intel_pstate/no_turbo` | **S** |
| CPU power budget | `intel-rapl:0/constraint_*_power_limit_uw` | **S** |
| PPT PL1/PL2/PL3 (ASUS) | `asus-armoury/ppt_*` → **ENODEV** on this machine; `0x001200A3/A0/C1` | **D** |
| CPU EDC / TDC (`A1`/`A2`) | not in the kernel at all | **D** |
| Read fan RPM | hwmon `asus/fan1_input`, `fan2_input` | **S** |
| 8-point fan curve | hwmon `asus_custom_fan_curve` pwm{1,2}_auto_point{1..8}_{temp,pwm} | **S** |
| Apply the fan curve | `echo 1 > pwmN_enable` (**1, not 2!** §12.2) | **S** |
| Revert to the factory curve | `echo 3 > pwmN_enable` | **S** |
| Fan min/max range (`0x00110022/23`) | not in the kernel; 2 bytes → fits through debugfs | **D** |
| Fan hysteresis (`0x00110034`) | reading via debugfs; writing wants 16 bytes | **D** (partial) |
| Fan calibration (measuring max RPM) | set the curve to 100% + watch `fan*_input` | **S**+**X** |
| dGPU on/off (Eco) | `asus-armoury/dgpu_disable` or `0x00090020` | **S**/**D** |
| MUX (Ultimate) | `asus-armoury/gpu_mux_mode` or `0x00090016` | **S**/**D** |
| Optimized (automatic GPU) | AC event + the above | **S**+**X** |
| Is the dGPU awake | `pci/.../power/runtime_status` (does not wake it) | **S** |
| dGPU temperature | no sensor; `0x00120097` DSTS **can be tried** (§13.3) | **D** |
| GPU clock offset / clock limit | no `nvidia-settings` (Wayland); NVML `nvmlDeviceSetGpcClkVfOffset` | **X** |
| GPU TGP (`GPU_POWER 0x00120098`) | `nv_tgp` ENODEV → debugfs | **D** |
| GPU Dynamic Boost (`PPT_GPUC0`) | `nv_dynamic_boost` ENODEV → debugfs | **D** |
| GPU temp target (`PPT_GPUC2`) | `nv_temp_target` ENODEV → debugfs | **D** |
| XG Mobile | HID `0x5E`, PID 0x1970/0x1a9a/… — no such device | **H** |
| Charge limit | `BAT1/charge_control_end_threshold` | **S** |
| One-shot full charge | limit=100 + watch for 99% and revert | **S**+**X** |
| Battery power (W) | `current_now × voltage_now` | **S** |
| Battery health | `charge_full / charge_full_design` | **S** |
| Adapter type (barrel/USB-C) | `power_supply/*/type` or `0x0012006C` | **S**/**D** |
| Keyboard brightness | `leds/asus::kbd_backlight/brightness` (0-3) | **S** |
| Aura effect (hardware) | `5D B3 …` + `5D B5` + `5D B4` to hidraw | **H** |
| Aura power zones | `5D BD 01 …` | **H** |
| Aura device query (Probe) | `5D B9`, `5D "ASUS Tech.Inc."`, `5D 05 20 31 00 20` + GET_FEATURE | **H** |
| Aura software effects (Heatmap/Ambient/Battery/Audio) | timer + send a static color | **H**+**X** |
| Per-key direct (`0xBC`) | unsupported on this hardware (`IsNoDirectRGB`) | **✗** |
| Slash Lighting (35 seg) | `5D D2/D3/D4/D7/D8 …` | **H** |
| AniMe Matrix | no such device (`0x193B`) | **✗** |
| LampArray / Dynamic Lighting | not in the descriptor | **✗** |
| TUF RGB (`0x00100056`) | not a TUF | **✗** |
| Fn-Lock (`0x00100023`) | a **no-op** on this machine | **✗** |
| Panel Overdrive | OLED, meaningless | **✗** |
| MiniLED zones | OLED, absent | **✗** |
| ScreenPad | no such hardware | **✗** |
| HDR control (`0x00050071`) | measured as a **no-op**; `drm` HDR under Wayland | **✗**/**X** |
| Display refresh rate | Wayland: `wlr-output-management` / GNOME Display D-Bus | **X** |
| Display brightness | `backlight/intel_backlight` (requires `xe.enable_dpcd_backlight=3`) | **S** |
| Flicker-free dimming (OLED) | gamma/color matrix in software | **X** |
| Boot Sound | `asus-armoury/boot_sound` = 0 ✔ | **S** |
| E/P core counts (`CORES_CPU`) | not in the kernel; `0x0[E][P]` is a single dword → debugfs | **D** |
| Taking cores offline (alternative) | `cpu/cpuN/online` | **S** |
| APU Mem (`0x000600C1`) | iGPU shared memory, meaningless on Intel | **✗** |
| Microphone/audio mute LED | `0x00040017` exists in the kernel; `0x0004001C` does not | **S**/**D** |
| Status LEDs (`0x000600C2`) | not in the kernel | **D** |
| Hotkeys | `/dev/input/eventN` → `KEY_*` (sparse-keymap) | **S** |
| Windows power mode | ppd `ActiveProfile` / `HoldProfile` | **A** |
| Process/game-based automation | scanning `/proc`, cgroups, `sd-bus` | **X** |
| BIOS/driver updates | `rog.asus.com/support/webapi/…` JSON | **X** |
| ICC color profile | ASUS CDN zip → `colord` | **X** |
| In-game overlay (FPS) | MangoHud/`vkbasalt`; your own Vulkan layer | **X** |
| ASUS mouse control | hidraw (the same protocol) | **H** |
| Undervolt (AMD) | `ryzen_smu` — not applicable on Intel | **✗** |
| Undervolt (Intel) | MSR 0x150 — locked on modern CPUs | **✗** (likely) |

---

## 12. CONTRADICTIONS — comparison against the measurements on this machine

### 12.1 ⚠️ "There is no arbitrary WMI call on Linux" — INCOMPLETE

**The existing documents** (`01-donanim-gercekleri.md`, `02-yol-haritasi.md`, `OKU-BENI.md`,
repeated in all three):

> The ASUS WMI Management GUID `97845ED0-4E6D-11DE-8A39-0800200C9A66` shows up in sysfs,
> but the node has **no** method-invocation file, char device or bound driver. […]
> There is **no** userspace equivalent of the free-form DEVS/DSTS call G-Helper makes on
> Windows through the ASUS System Control Interface.

**Finding:** as far as `/sys/bus/wmi/devices/…` goes, this is **correct**. But the search should
not have stopped there. Mainline `asus-wmi.c` **offers exactly this through debugfs:**

```c
/*
 * <platform>/    - debugfs root directory
 *   dev_id      - current dev_id
 *   ctrl_param  - current ctrl_param
 *   method_id   - current method_id
 *   devs        - call DEVS(dev_id, ctrl_param) and print result
 *   dsts        - call DSTS(dev_id)  and print result
 *   call        - call method_id(dev_id, ctrl_param) and print result
 */

static void asus_wmi_debugfs_init(struct asus_wmi *asus)
{
    asus->debug.root = debugfs_create_dir(asus->driver->name, NULL);   // "asus-nb-wmi"
    debugfs_create_x32("method_id",  S_IRUGO | S_IWUSR, asus->debug.root, &asus->debug.method_id);
    debugfs_create_x32("dev_id",     S_IRUGO | S_IWUSR, asus->debug.root, &asus->debug.dev_id);
    debugfs_create_x32("ctrl_param", S_IRUGO | S_IWUSR, asus->debug.root, &asus->debug.ctrl_param);
    for (i = 0; i < ARRAY_SIZE(asus_wmi_debug_files); i++) { ... }      // devs, dsts, call
}

static int show_dsts(struct seq_file *m, void *data)
{
    err = asus_wmi_get_devstate(asus, asus->debug.dev_id, &retval);
    seq_printf(m, "DSTS(%#x) = %#x\n", asus->debug.dev_id, retval);
}

static int show_devs(struct seq_file *m, void *data)
{
    err = asus_wmi_set_devstate(asus->debug.dev_id, asus->debug.ctrl_param, &retval);
    seq_printf(m, "DEVS(%#x, %#x) = %#x\n", asus->debug.dev_id, asus->debug.ctrl_param, retval);
}

static int show_call(struct seq_file *m, void *data)
{
    struct bios_args args = { .arg0 = asus->debug.dev_id, .arg1 = asus->debug.ctrl_param };
    status = wmi_evaluate_method(ASUS_WMI_MGMT_GUID, 0, asus->debug.method_id, &input, &output);
    ...
}
```

`asus_wmi_debugfs_init(asus)` is called **unconditionally** inside `asus_wmi_add()`
(line 5242) — so if the module is loaded, the directory exists.

**On this machine:**
```
CONFIG_DEBUG_FS=y                                            [MEASURED]
CONFIG_ASUS_WMI=m  CONFIG_ASUS_NB_WMI=m  CONFIG_ASUS_ARMOURY=m
debugfs on /sys/kernel/debug type debugfs (rw,nosuid,nodev,noexec,relatime)
/sys/kernel/debug  drwx------  root root                     ← root required to read
```

Because `/sys/kernel/debug` is root-only, **the directory contents could not be verified in
this session**. But all three conditions (module loaded + DEBUG_FS + mount) hold.

**Verification commands (root required, NOT YET RUN):**

```bash
sudo ls -l /sys/kernel/debug/asus-nb-wmi/
# expected: call  ctrl_param  dev_id  devs  dsts  method_id

# example: read the dGPU state (the equivalent of G-Helper's DeviceGet(GPUEcoROG))
echo 0x00090020 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
sudo cat /sys/kernel/debug/asus-nb-wmi/dsts
# → "DSTS(0x90020) = 0x10000"  (0x10000 = present+off, 0x10001 = present+on)

# example: set PL1 to 80 W (the path that is ENODEV in asus-armoury)
echo 0x001200A3 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
echo 80         | sudo tee /sys/kernel/debug/asus-nb-wmi/ctrl_param
sudo cat /sys/kernel/debug/asus-nb-wmi/devs
```

**Independent third-party confirmation:** the `utajum/g-helper-linux` project **uses this in
production** under the name "Raw WMI Mode (Experimental)"
([docs/raw-wmi.md](https://raw.githubusercontent.com/utajum/g-helper-linux/master/docs/raw-wmi.md),
verbatim):

> **Raw WMI mode** bypasses this limitation by calling the ACPI method directly
> through the kernel's `asus-nb-wmi` debugfs interface […]
> - Reads GPU state via `DSTS(0x00090020)` — same ACPI device ID as Windows
> - Writes GPU state via `DEVS(0x00090020, value)` — firmware powers GPU on/off
> - Probes Vivobook endpoint `DSTS(0x00090120)` as fallback
>
> ```bash
> echo 0x00090020 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
> sudo cat /sys/kernel/debug/asus-nb-wmi/dsts
> # If output contains "0x10000" or "0x10001" → your firmware supports GPU Eco
> ```

**BUT — the limit is clear:** `show_devs` passes only `dev_id` + `ctrl_param` (2 × u32).
`struct bios_args` can carry six dwords, but the debugfs code
fills in only two of them. Therefore:

| G-Helper call | arg size | possible through debugfs |
|---|---|---|
| `DeviceSet(id, int)` | 2 dwords | ✔ YES |
| `DeviceGet(id)` | 1 dword | ✔ YES |
| `DeviceSet(id, byte[2])` — fan range | 4+2 bytes | ✔ YES (`ctrl_param = max<<8 \| min`, INFERENCE) |
| `DeviceSet(id, byte[16])` — fan curve | 4+16 bytes | ✘ NO (the kernel hwmon already does it) |
| `DeviceSet(id, byte[16])` — hysteresis | 4+16 bytes | ✘ NO (a single dword can be tried) |
| `DeviceGetBuffer(id, status)` | 2 dwords in, 16 bytes out | partially — `show_dsts` prints a single u32 |

**Which one is right?** Both. The existing documents are right that *"the WMI device node has no
method-invocation file"*; but the conclusion *"DEVS/DSTS cannot be done from userspace"* is
**wrong**. The cause is not a version/model difference — it is **where you look**.
The debugfs interface has been in asus-wmi since the 2010s.

**Recommendation:** update the "ceiling" section of `OKU-BENI.md` and `02-yol-haritasi.md`.
The new formulation:

> On Linux, arbitrary DEVS/DSTS **can** be done from userspace —
> through `/sys/kernel/debug/asus-nb-wmi/`, with **root** and with **at most two
> dword arguments**. That makes most of G-Helper's 63 device IDs reachable.
> The remaining unreachable group: calls that want a multi-byte payload
> (the fan curve — already available through hwmon; fan hysteresis; TUF RGB).

### 12.2 ⚠️ The meaning of `pwmN_enable` is written BACKWARDS — CONFIRMED

**The existing documents** (`01-donanim-gercekleri.md`, "Fan curves"):

> `pwmN_enable` = **2** → the custom curve is active. **1** → the firmware's own curve.

**The kernel source** (`asus-wmi.c`, verbatim):

```c
static ssize_t fan_curve_enable_show(...)
{
    int out = 2;
    data = fan_curve_attr_select(asus, attr);
    if (data->enabled) out = 1;              // ← 1 when enabled
    return sysfs_emit(buf, "%d\n", out);
}

static ssize_t fan_curve_enable_store(...)
{
    switch (value) {
    case 1: data->enabled = true;  break;    // ← 1 = ENABLE THE CUSTOM CURVE
    case 2: data->enabled = false; break;    // ← 2 = AUTOMATIC
    /*
     * Auto + reset the fan curve data to defaults. Make it an explicit
     * option so that users don't accidentally overwrite a set fan curve.
     */
    case 3: err = fan_curve_get_factory_default(asus, data->device_id);
            data->enabled = false; break;    // ← 3 = FACTORY + AUTOMATIC
    default: return -EINVAL;
    }

    if (data->enabled) { err = fan_curve_write(asus, data); }
    else {
        /*
         * For machines with throttle this is the only way to reset fans
         * to default mode of operation (does not erase curve data).
         */
        if (asus->throttle_thermal_policy_dev) err = throttle_thermal_policy_write(asus);
        else if (asus->fan_type == FAN_TYPE_SPEC83) err = asus_fan_set_auto(asus);
        else { ... }
    }
}
```

**Live measurement `[MEASURED 2026-07-31]`:**

```
/sys/class/hwmon/hwmon7/name        = asus_custom_fan_curve
/sys/class/hwmon/hwmon7/pwm1_enable = 2
/sys/class/hwmon/hwmon7/pwm2_enable = 2
```

**No custom fan curve is applied on this machine** (asusd cannot manage the Quiet curve — as
measured in the existing documents) and the node reads **2**.
So 2 = "custom curve OFF". Consistent with the kernel source, the opposite of the existing
document.

**And a second pitfall:**

```c
static ssize_t fan_curve_store(...)
{
    if (pwm) data->percents[index] = value;
    else     data->temps[index]    = value;
    /*
     * Mark as disabled so the user has to explicitly enable to apply a
     * changed fan curve. This prevents potential lockups from writing out
     * many changes as one-write-per-change.
     */
    data->enabled = false;                     // ← EVERY POINT WRITE DISABLES THE CURVE
    return count;
}
```

**The correct write order:**

```bash
H=$(for h in /sys/class/hwmon/hwmon*; do
      [ "$(cat $h/name)" = asus_custom_fan_curve ] && echo $h; done)

for i in 1 2 3 4 5 6 7 8; do
  echo $TEMP_i > $H/pwm1_auto_point${i}_temp
  echo $PWM_i  > $H/pwm1_auto_point${i}_pwm     # every write sets enabled=false
done
echo 1 > $H/pwm1_enable                          # ← LAST OF ALL, and 1 (NOT 2)
```

**Effect confirmation:** reading `pwm1_enable` back must give **1**.
If it is still 2, `fan_curve_write()` was never called.

**Why this mistake may have been made (INFERENCE):** in the standard hwmon convention,
`pwmN_enable` means 0=full speed, 1=manual, 2=automatic. The ASUS driver inverted that
(1=my own curve, 2=the firmware automatic). Anyone reasoning from the convention is easily
misled.

### 12.3 ✅ "The fan curve walks downward in the read-edit-write loop" — THE CAUSE HAS BEEN FOUND

The existing documents observed this correctly but explained the cause as "the firmware's unit
is percent". The full reason is in §4.2: **the kernel's integer division in both directions**.
That all 16 points of the factory curve land on the lattice `[MEASURED]` confirms this.

**Additional detail:** `fan_curve_store` does `data->percents[index] = value` — that is, the
**0-255 value you write to sysfs is stored directly**, not clamped. The clamping only happens
inside `fan_curve_write()` via `100*pwm/255`. So **if you read the value straight back you will
see exactly what you wrote, even off-lattice**; the loss only shows up after `pwm1_enable=1`,
when the driver reads it again.

**This is the fan version of the "the write stuck ≠ something happened" rule.**
Your application must re-read the points **after** writing `pwm1_enable=1`.

### 12.4 ✅ Aura being rejected by asusd — the cause is confirmed

The existing documents: nine effects `NotSupported`, `SupportedBasicModes=[0]`,
`DirectAddressingRaw` silently swallowed.

**The G-Helper side explains this on two counts:**

1. `IsNoDirectRGB()` is **true** for the GU606 (→ `IsSlash()`). So the `0xBC` protocol
   underneath `DirectAddressingRaw` **does not exist on this hardware at all**. asusd accepting
   the data and doing nothing is the expected behavior.
2. The hardware's real capability is learned via `AuraProbe` (§8.6) —
   asusd does not do that, it consults its own static table.

**Conclusion:** the claim *"this limit is ASUSD's, not the hardware's"* is **correct**, but the
hardware has a limit too: no `0xBC`, yes `0xB3`.

### 12.5 ✅ The profile enum — consistent with G-Helper

| | G-Helper | kernel `ttp` | this machine `[MEASURED]` |
|---|---|---|---|
| Balanced | 0 | 0 | `balanced` → ttp 0 |
| Turbo/Performance | 1 | 1 | `performance` → ttp 1 |
| Silent/Quiet | 2 | 2 | `quiet` → ttp 2 |
| Manual | **4** | — | unreachable |

The asusd D-Bus asymmetry in the existing documents (`reading 4 = quiet, writing 2 = Quiet`)
is **specific to asusd**, it does not exist in the firmware. At the firmware level 2 = Quiet,
consistently.

Live right now `[MEASURED]`: `throttle_thermal_policy = 2`,
`platform-profile-0 (asus-wmi) = quiet`, `platform-profile-1 (SoC Power Slider) = balanced`.
→ The index-shift warning in the existing documents holds; in this reading asus-wmi is at
number **0**.

### 12.6 ⚠️ AniMe is "dead" but Slash was overlooked

The existing documents: *"The dead ones: overdrive/MiniLED (the panel is OLED), ScreenPad,
AniMe, XG Mobile, TUF RGB, the mid fan, per-key RGB."*

That is correct for AniMe (there is no `0x193B` device). But **Slash** is a different thing and
according to G-Helper the GU606 **has** it. The `0x19B6` + `0x5D` + 128-byte feature
trio holds on this machine `[MEASURED]`.

**TO BE TESTED.** Is there physically a lit strip on the lid?
What does `asusctl slash --help` say?

### 12.7 ⚠️ "There is NO temperature sensor for the dGPU" — probably surmountable

The existing documents: *"There is NO temperature sensor for the dGPU. It can only be read with
`nvidia-smi`, and that wakes the card."*

G-Helper uses the `Temp_GPU = 0x00120097` device ID —
**a value read from the EC**, which does not wake the GPU.

```csharp
public const int Temp_GPU = 0x00120097;
// read via DeviceGet inside HardwareControl.GetGPUTemp()
```

The kernel never defines this ID → it is absent from sysfs. **But it can be read through
debugfs:**

```bash
echo 0x00120097 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
sudo cat /sys/kernel/debug/asus-nb-wmi/dsts
```

**UNTESTED.** Whether this machine's DSDT has a body for `0x00120097` is unknown —
the "25 real IDs" list in the existing documents does not go into that detail.
**If it works: reading the temperature without waking the dGPU — a big win.**
The same applies to `Temp_CPU = 0x00120094` (coretemp already exists, but the EC value may
measure a different point).

### 12.8 ✅ Fan curve "percent or 0-255" — both are right

The existing documents: *"The duty is stored as 0–255 but the firmware's unit is percent."*
**Exactly right**, and now it is clear which layer uses which:

```
user / hwmon sysfs             : 0-255
kernel internal representation : 0-255 (data->percents, a misleading name)
WMI DEVS 0x00110024/25         : PERCENT (0-100)
WMI DEVS 0x00110022/23 (range) : 0-255
G-Helper config.json           : PERCENT (0-100), hex string
```

The name `data->percents` is misleading — it holds **0-255**. The kernel developer's own
pitfall.

---

## 13. Strategic impact — implications for the gu-core/gud/GUI architecture

### 13.1 A new backend layer is needed: `wmi-debugfs`

The current plan foresaw two paths (asusd D-Bus + direct sysfs).
**A third one must be added:**

```
gu-core
├── backend/asusd        (D-Bus, polkit, no conflicts)
├── backend/sysfs        (root, profile/EPP/RAPL/fan/battery)
├── backend/wmi_debugfs  (root, DEVS/DSTS — everything that is ENODEV)   ← NEW
└── backend/hidraw       (root/udev, Aura + Slash)                       ← NEW
```

The `wmi_debugfs` interface:

```rust
// CONCEPTUAL — not written yet
pub struct WmiDebugfs { root: PathBuf }   // /sys/kernel/debug/asus-nb-wmi

impl WmiDebugfs {
    pub fn probe() -> Option<Self>;                       // does the directory exist
    pub fn dsts(&self, dev_id: u32) -> Result<i32>;       // write dev_id, read dsts, subtract 0x10000
    pub fn devs(&self, dev_id: u32, param: u32) -> Result<u32>;
    pub fn call(&self, method_id: u32, dev_id: u32, param: u32) -> Result<u32>;
    pub fn is_supported(&self, dev_id: u32) -> bool;      // dsts() >= 0
}
```

**Warnings (mandatory in the code):**
- This path requires **root**. If `gud` runs as root that is fine; it must never be called
  directly from the GUI.
- `dev_id`/`ctrl_param` are **global state** — two concurrent calls corrupt each other.
  **A mutex is mandatory.**
- The write happens **when the `devs` file is read** (a seq_file `show`).
  If you do not `cat` it, nothing happens. Misleading.
- Writing to an unknown ID **can damage the hardware**. Keep an allowlist.
- The interface can disappear when the kernel version changes (debugfs offers no API
  guarantee). Call `probe()` at every startup.

### 13.2 Impact on the phase plan

| phase | current plan | proposed change |
|---|---|---|
| Phase 1 (basics) | sysfs profile + fan + battery | **fix the `pwmN_enable` semantics** (§12.2) — otherwise the fan curve is never applied |
| Phase 1 | — | add a **debugfs probe**, detect the capability up front |
| Phase 2 (Aura) | the hidraw packet format is to be derived | **the format is ready** (§8.3); the first job is `AuraProbe` (§8.6) |
| Phase 2 | — | **Slash support** is a new item (§8.9) |
| Phase 3 (power) | RAPL | **+ debugfs PPT** (`0x001200A3/A0`) — gets past ENODEV |
| Phase 3 | — | **+ GPU TGP / Dynamic Boost / temp target** through debugfs |
| Phase 4 (telemetry) | hwmon | **+ try `0x00120097` for dGPU temperature** (§12.7) |
| Phase N | — | **game/process-based profiles** — absent from G-Helper, a point of differentiation |

### 13.3 G-Helper patterns worth copying

1. **A separate config key per mode** (`fan_profile_cpu_<mode>`) — §4.1
2. **A custom mode leans on a base mode** — §5.1
3. **UI first, hardware after + a CancellationToken** — §5.4
4. **Debounce: 1 s on the mode cycle, 2+3 s on power events** — §5.10, §7.5
5. **Graceful degradation** (curve → range → reset the profile and tell the user) — §5.5
6. **Idempotence**: do not write if already in the target state — §6.4
7. **Learn the AC/DC profile from the user's behavior** — §9.7
8. **Atomic config writes + regex recovery + a 2 s debounce** — §9.11
9. **A hidden recovery shortcut** (getting back out of MUX/eco) — §9.5
10. **Ask the hardware about its capabilities, not a table** (`AuraProbe`) — §8.6
11. **Software effects** — draw them on a timer when there is no hardware effect — §8.5
12. **A `ScanRange`-style discovery tool** (`gu debug scan`) — §1.3

### 13.4 What not to copy

1. **Putting the 70 °C rule in the UI** — put it on the write path (§4.6)
2. **Fixed `Thread.Sleep` calls inside `SetPerformanceMode`** — be event-driven on Linux
3. **The absence of a CLI** — seerge refused twice (#652, #1637); the `gu` CLI is
   the project's point of differentiation
4. **Doing model quirks with `ContainsModel("...")` string searches** — an 800-line
   `AppConfig.cs` is the price. Use a table/data file instead.

---

## 14. The Linux ecosystem — what exists around G-Helper

### 14.1 The official stance: NO Linux support

seerge's repeated answer (issue [#4716](https://github.com/seerge/g-helper/issues/4716),
2025-11-22, verbatim):

> G-Helper is a windows only application, it uses too many of the
> windows-specific features.
> There is a perfect asusctl project https://asus-linux.org/ that does same
> thing as G-Helper / Armoury for Linux, I suggest to use that instead

The same answer appears in [#546](https://github.com/seerge/g-helper/issues/546) (2023-06-05),
[#5283](https://github.com/seerge/g-helper/issues/5283) (2026-04-22,
which also recommends supergfxctl 5.2.7), [#4142](https://github.com/seerge/g-helper/issues/4142),
[#4740](https://github.com/seerge/g-helper/issues/4740), [#5301](https://github.com/seerge/g-helper/issues/5301).

`docs/README.md` credits asusctl:
> - [AsusCtl](https://gitlab.com/asus-linux/asusctl) for inspiration and some
>   reverse engineering

### 14.2 `utajum/g-helper-linux` — an unofficial port

- **367 stars**, last push **2026-07-31** (today), C#/.NET 10 Native AOT
- Site: `g-helper-linux.elevatech.xyz`
- Motivation (README, verbatim): *"Since `asusctl` doesn't really care about
  Ubuntu, I decided to port most functionality from the original G-Helper"*
- Features: perf modes, 8-point fan curves, charge limit, GPU mode,
  PL1/PL2/Dynamic Boost, refresh rate/Panel OD/MiniLED, keyboard backlight+RGB,
  brightness/gamma, AMD undervolt (`ryzen_smu`), CPU boost, tray icon,
  XDG autostart. Experimental Lenovo support (ideapad-laptop / lenovo-wmi).
- **"Raw WMI Mode"** → §12.1
- The GPU mode reboot table (README, verbatim):

  | Transition | Reboot? | Why |
  |---|---|---|
  | Eco ↔ Standard | Usually no | May need reboot if GPU driver is active |
  | Any → Ultimate | **Yes** | MUX switch is latched, takes effect on reboot |
  | Ultimate → Any | **Yes** | MUX switch back to iGPU requires reboot |

- The driver-blocking dialog (README, verbatim): *"Switch Now"* (unload the driver,
  asks for a password) / *"After Reboot"* (block it from loading with a modprobe rule) /
  *"Cancel"*. At boot, a **systemd oneshot** service applies the pending GPU mode before
  the display manager starts.
- Known limitations (verbatim): *"Ultimate → Eco may require 2 reboots"*,
  *"MUX switch support varies by model"*, *"Eco mode may require a reboot if
  the dGPU driver holds a DRM file descriptor"*
- The kernel feature matrix (verbatim):

  | Feature | Min Kernel |
  |---|---|
  | Performance modes, fan speed, battery limit | 5.17 |
  | Custom fan curves (8-point) | 5.17 |
  | PPT power limits (PL1, PL2, FPPT) | 6.2 |
  | GPU MUX switch | 6.1 |
  | NVIDIA Dynamic Boost / Temp Target | 6.2 |
  | MiniLED mode control | 6.9 |

- Install targets: `/opt/ghelper/ghelper`, `/usr/local/bin/ghelper`,
  `/etc/udev/rules.d/90-ghelper.rules`, `/usr/share/applications/ghelper.desktop`,
  `~/.config/autostart/ghelper.desktop`

> **This project is worth studying** — especially the `udev` rule (hidraw permissions) and the
> systemd oneshot GPU-mode service. But the .NET AOT + C# stack does not match your
> Rust+GTK4 decision; use it as a **source of ideas**.
> **Note:** the installer is a one-line `curl | sudo bash` — it was only recorded in this file,
> never executed.

### 14.3 `Traciges/Ayuz` — a GTK4 ASUS control center

- **209 stars**, last updated 2026-07-31
- Description (verbatim): *"The unofficial MyAsus alternative for Linux. A unified GTK4
  control center for ASUS laptops to manage battery health, fan curves, OLED
  dimming, audio, RGB, AniMatrix, Numberpad and more"*

> **The project closest to your stack** (GTK4). Its OLED dimming and fan curve
> implementations are worth a look. **Its contents were not examined in this research** —
> it deserves a research round of its own.

### 14.4 Others

- `UdayaSri0/g-helper-linux` (33 stars), `Sportinger/G-helper-linux` (Qt/QML, 0),
  `USkingStudios/g-helper-linux` (1) — small forks/experiments
- A port by someone called `th3cavalry` is mentioned in issue #5070 (the user opened the issue
  on the wrong repo) — **unverified**

### 14.5 The CLI/API debate — the project's deliberate gap

Issue [#652](https://github.com/seerge/g-helper/issues/652) (verbatim):
> **seerge:** it's not that easy to add, as it means app needs to relaunch on
> each CLI command, which is not how it currently works. It would require
> creating a service/daemon that actually does things + a separate client.
> As I have answered you in discord - for your specific needs (setting backlight
> settings) it's just easier to replicate quite basic USB commands :)

Issue [#1637](https://github.com/seerge/g-helper/issues/1637) (verbatim):
> **seerge:** I simply can't add any CLI as whole app is designed to run in
> background […] Same applies to external API. If you want to re-use certain
> G-Helper's actions you can simply re-use code for your own solution :)
> main (and unique to asus) things are in
> https://github.com/seerge/g-helper/blob/main/app/AsusACPI.cs

> **This is precisely the reason your architecture exists.** The thing seerge says "it would
> require" — *"a service/daemon that actually does things + a separate
> client"* — is your `gud` + `gu` plan. You are opening the door
> G-Helper closed.

There is also an open PR: [#5520 "Add MCP server support for AI assistant control"](https://github.com/seerge/g-helper/pull/5520)
— so the community still wants programmatic access.

---

## 15. Open questions — what needs to be measured

| # | question | how to measure it | why it matters |
|---|---|---|---|
| 1 | Does `/sys/kernel/debug/asus-nb-wmi/` really exist | `sudo ls -l` | All of §12.1 depends on it |
| 2 | What does `DSTS(0x00090020)` return | debugfs | The real state of dGPU eco |
| 3 | `DSTS(0x00120097)` — dGPU temperature | debugfs | Telemetry without waking the card |
| 4 | Does `DEVS(0x001200A3, 80)` make PL1 stick | debugfs + RAPL read-back | Getting past ENODEV |
| 5 | `DEVS(0x00120075, 4)` Manual mode | debugfs + `ttp` read-back | The fourth profile |
| 6 | `DSTS(0x001200D2)` E/P cores | debugfs | Is the `0x0[E][P]` format correct |
| 7 | Does writing `pwm1_enable=1` really apply the curve | write + watch the fan RPM | Effect confirmation for §12.2 |
| 8 | What happens when you write `charge_control_end_threshold = 70` | write + read back | Is the 60/80/100 rounding real |
| 9 | Is there physically a Slash strip on the lid | look + `asusctl slash` | §8.9 |
| 10 | What does the `AuraProbe` response say | hidraw3 + GET_FEATURE | The hardware's real capability table |
| 11 | Does `5D B3 01 …` (Breathe) work when written to hidraw | hidraw3 write | Does the effect asusd rejects exist in hardware |
| 12 | Fan max RPM (GU606AX) | the calibration routine (§4.9) | For the percentage display |
| 13 | `DEVS(0x00110034, 0x0303)` hysteresis with a single dword | debugfs | Are 16 bytes really required |
| 14 | Is the profile preserved after resuming from sleep | suspend + read back | Its GU605 sibling has `SleepReset` |

---

## 16. Sources

**Primary source code**
- https://github.com/seerge/g-helper — commit `24370109c8e8523dcc56c2152eb5d10df1bfb878` (2026-07-31)
  - `app/AsusACPI.cs` (890 lines) — device IDs, DEVS/DSTS, fan, TUF RGB
  - `app/AppConfig.cs` (800) — the model quirk table, config, default curves
  - `app/Mode/ModeControl.cs` (621) — the mode application flow
  - `app/Mode/Modes.cs` (181) — the mode model
  - `app/Mode/PowerNative.cs` (397) — Windows power plans
  - `app/Fans.cs` — the curve editor, the 70 °C rule, monotonicity
  - `app/Fan/FanSensorControl.cs` (208) — fan max/min, calibration
  - `app/Gpu/GPUModeControl.cs` (368) — Eco/Standard/Ultimate/Optimized, XGM
  - `app/Battery/BatteryControl.cs` (109) — charge limit, one-shot full
  - `app/USB/AsusHid.cs` (299) — HID transport, the PID list, AuraProbe
  - `app/USB/Aura.cs` (1372) — the effect packet, power zones, direct addressing
  - `app/USB/XGM.cs` (144) — the XG Mobile protocol
  - `app/USB/AsusLampArray.cs` (256) — Windows Dynamic Lighting
  - `app/AnimeMatrix/SlashDevice.cs` (312) — the Slash protocol
  - `app/Program.cs` (542) — lifecycle, power events
  - `app/Settings.cs` (2221) — the main window, the tray menu
  - `app/Input/InputDispatcher.cs` (1389) — shortcuts, backlight timeout
  - `app/HardwareControl.cs` (1088) — telemetry
  - `app/Extra.cs` — the ACPI DEVS test panel, core configuration
  - `app/Display/ColorProfileHelper.cs` — the ICC profile table (**GU606AX**)
  - `app/UpdatesController.cs`, `app/Updates.cs` — the ASUS update API
- https://github.com/seerge/g-helper/blob/main/docs/README.md — feature list, shortcuts, GPU modes
- https://github.com/seerge/g-helper/wiki/Power-user-settings — config.json keys

**Kernel**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.c
  — debugfs (lines 4953-5080), fan curve (3575-3830), `struct bios_args` (180)
- https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
  — the full `ASUS_WMI_DEVID_*` list

**asusctl**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/usb.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
- https://asus-linux.org/

**Linux ports**
- https://github.com/utajum/g-helper-linux (367★)
- https://raw.githubusercontent.com/utajum/g-helper-linux/master/README.md
- https://raw.githubusercontent.com/utajum/g-helper-linux/master/docs/raw-wmi.md
- https://github.com/Traciges/Ayuz (209★, GTK4)
- https://g-helper-linux.elevatech.xyz

**Issues / discussions**
- https://github.com/seerge/g-helper/issues/160 — MUX without a reboot, vddCore's DEVS sequence
- https://github.com/seerge/g-helper/issues/546 — "Version for linux"
- https://github.com/seerge/g-helper/issues/652 — CLI commands refused
- https://github.com/seerge/g-helper/issues/1637 — third-party API refused
- https://github.com/seerge/g-helper/issues/4142 — Linux support
- https://github.com/seerge/g-helper/issues/4716 — "GHelper on Linux??"
- https://github.com/seerge/g-helper/issues/4740 — Linux support request
- https://github.com/seerge/g-helper/issues/5070 — kernel 6.19+ / asusctl 6.x compatibility (opened on the wrong repo, but the content is relevant)
- https://github.com/seerge/g-helper/issues/5283 — turning the GPU on/off on Linux
- https://github.com/seerge/g-helper/issues/5301 — Fedora/Linux support
- https://github.com/seerge/g-helper/issues/5313 — G16 5080 GPU switching problem
- https://github.com/seerge/g-helper/pull/5520 — MCP server support (open)
- https://github.com/seerge/g-helper/discussions/900 — supported mice

**ASUS endpoints (found in the code)**
- `https://rog.asus.com/support/webapi/product/GetPDBIOS?website=global&model={M}&cpu={M}`
- `https://rog.asus.com/support/webapi/product/GetPDDrivers?website=global&model={M}&cpu={M}&osid=52`
- `https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/` (ICC profiles)

**Measurements taken on this machine (2026-07-31)**
- `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor` (418-byte hexdump)
- `/sys/bus/usb/devices/3-4` — a single HID interface
- `/sys/class/hwmon/hwmon7` (`asus_custom_fan_curve`) — 16 points + `pwmN_enable`
- `/sys/class/hwmon/hwmon6` (`asus`) — `fan1_input=2100`, `fan2_input=1900`
- `/sys/class/platform-profile/platform-profile-{0,1}` — asus-wmi=quiet, SoC=balanced
- `/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 2`
- `/proc/config.gz` — `CONFIG_DEBUG_FS=y`, `CONFIG_ASUS_{WMI,NB_WMI,ARMOURY}=m`
- `mount | grep debugfs` — mounted, rw
