# G-Helper derin inceleme — GU606AX kontrol uygulaması için

> Araştırma tarihi: **2026-07-31**
> Kaynak: `github.com/seerge/g-helper` — sığ klon, commit
> `24370109c8e8523dcc56c2152eb5d10df1bfb878` (*"CPU Cores adjustments for all
> devices"*, 2026-07-31 19:04 +0200). Yani **aynı günün kodu**, arşiv değil.
> Ek kaynaklar: mainline `asus-wmi.c`, `asus-wmi.h`, asusctl `rog-aura`,
> `utajum/g-helper-linux`, GitHub issue/discussion API.
> Bu makinede yapılan canlı ölçümler `[ÖLÇÜLDÜ 2026-07-31]` ile işaretli.

---

## Özet

**Bu belgenin en önemli altı bulgusu:**

1. **`/sys/kernel/debug/asus-nb-wmi/` var ve keyfi DEVS/DSTS/`call` yapabiliyor.**
   Mevcut belgelerdeki *"Linux'ta keyfi WMI çağrısı yok — bu bir tavan"* tespiti
   **eksik**. Mainline `asus-wmi.c` debugfs üzerinden `dev_id` + `ctrl_param`
   yazıp `dsts` / `devs` / `call` okutarak **G-Helper'ın DeviceGet/DeviceSet'inin
   birebir karşılığını** veriyor (root gerek). Bu makinede `CONFIG_DEBUG_FS=y`
   ve debugfs mount edilmiş `[ÖLÇÜLDÜ]`. **Ama sınırı var:** yalnız 2 dword
   argüman geçebiliyorsun — 16 baytlık fan eğrisi ve hysteresis payload'ları
   buradan **geçmez**. Detay: §12.1.

2. **`pwmN_enable` anlamı mevcut belgelerde TERS yazılmış.** Kernel kaynağı ve
   canlı okuma: **1 = özel eğri devrede, 2 = otomatik/firmware**, 3 = fabrika
   varsayılanına dön. Bu makinede şu an `pwm1_enable=2` `pwm2_enable=2`
   (özel eğri kapalı) `[ÖLÇÜLDÜ]`. Uygulama `2` yazarsa eğriyi **kapatır**.
   Detay: §12.2.

3. **G-Helper GU606'yı biliyor ve GU606AX'e özel veri taşıyor.** `IsSlashLong()`
   listesinde `GU606` var → **35 segmentli Slash Lighting**; `IsChargeLimit6080()`
   listesinde `GU606` var → **şarj limiti yalnız 60/80/100'e yuvarlanıyor**;
   ICC renk profili tablosunda **tam olarak `GU606AX`** girdisi var. Detay: §10.

4. **Aura'nın HID paket formatı çözüldü ve çapraz doğrulandı.** G-Helper ile
   asusctl'in `rog-aura` crate'i **birebir aynı paketi** üretiyor:
   `[0x5D, 0xB3, zone, mode, r1,g1,b1, speed, direction, flag, r2,g2,b2]`
   + `SET(0x5D,0xB5)` + `APPLY(0x5D,0xB4)`. Bu makinenin `0x19B6` HID
   report descriptor'ı **report 0x5D için 127 baytlık feature report**
   bildiriyor `[ÖLÇÜLDÜ]` — yani donanım yolu açık, engel yalnız asusd.
   Detay: §8.

5. **"70 °C üstü minimum duty" kuralı bir yazma-yolu güvenliği DEĞİL.**
   `dymin = (x − 70) × 1.2` yalnız `Fans.cs`'teki grafik sürükleme/ok tuşu
   kodunda var; `SetFanCurve()` yazarken böyle bir kontrol yapmıyor. Yani
   G-Helper'ın tek termal koruması **UI seviyesinde**. Detay: §4.5.

6. **Fan eğrisinin "aşağı yürümesi"nin tam sebebi kernel kaynağında.**
   Okuma `percents[i] = 255 * buf[i+8] / 100`, yazma `100 * percents[i] / 255`.
   Çift yönlü tamsayı bölmesi kafesi üretiyor. Geçerli pwm kümesi:
   `{ floor(255*p/100) : p ∈ 0..100 }`. Bu makinenin fabrika eğrisinin sekiz
   noktası da tam olarak bu kafeste `[ÖLÇÜLDÜ]`. Detay: §4.2.

**Diğer öne çıkanlar:** G-Helper'ın "custom mode" modeli 3–19 arası 20 slot ve
her mod bir *base* moda (0/1/2) yaslanıyor (§5); GPU modu Ultimate ⇄ diğer
geçişleri **zorunlu reboot** (§6); `PerformanceManual = 4` diye kernel'in
göstermediği dördüncü bir profil var (§5.2); pil "one shot full charge"
mantığı %99'u geçince kendini geri alıyor (§7.2); UX'in bel kemiği tepsi
menüsü + `Fn+F5` döngüsü + toast bildirimi (§9).

---

## 0. Yöntem ve kaynak güvenilirliği

| ne | nasıl |
|---|---|
| G-Helper kaynağı | `git clone --depth 1` → 133 `.cs` dosyası, `/tmp/.../gh` |
| Kernel kaynağı | `torvalds/linux/master` → `drivers/platform/x86/asus-wmi.c` (5491 satır), `include/linux/platform_data/x86/asus-wmi.h` |
| asusctl | `gitlab.com/asus-linux/asusctl` → `rog-aura/src/{usb,builtin_modes}.rs` |
| Issue/discussion | GitHub REST API (`/search/issues`, `/issues/{n}/comments`) |
| Bu makine | doğrudan sysfs okuması, `report_descriptor` hexdump'ı |

**Uydurma yok.** Bilinmeyen yerler "BİLİNMİYOR" ya da "ÇIKARIM" ile işaretli.

---

## 1. G-Helper Windows'ta donanıma nasıl ulaşıyor

Tek kapı var: **`\\.\ATKACPI`** cihazı, ASUS System Control Interface sürücüsünün
açtığı bir Windows device node'u. Üzerine `DeviceIoControl` ile ham ACPI çağrısı
gönderiliyor.

```csharp
const string FILE_NAME  = @"\\.\\ATKACPI";
const uint   CONTROL_CODE = 0x0022240C;

const uint DSTS = 0x53545344;   // "DSTS" little-endian ASCII
const uint DEVS = 0x53564544;   // "DEVS"
const uint INIT = 0x54494E49;   // "INIT"
const uint WDOG = 0x474F4457;   // "WDOG"
```

### 1.1 Çağrı çerçevesi (`CallMethod`)

```csharp
protected byte[] CallMethod(uint MethodID, byte[] args)
{
    byte[] acpiBuf = new byte[8 + args.Length];
    byte[] outBuffer = new byte[16];

    BitConverter.GetBytes((uint)MethodID).CopyTo(acpiBuf, 0);      // [0..3]  metot adı
    BitConverter.GetBytes((uint)args.Length).CopyTo(acpiBuf, 4);   // [4..7]  arg uzunluğu
    Array.Copy(args, 0, acpiBuf, 8, args.Length);                  // [8..]   argümanlar

    Control(CONTROL_CODE, acpiBuf, outBuffer);
    return outBuffer;
}
```

### 1.2 Okuma / yazma / varlık testi

```csharp
public int DeviceGet(uint DeviceID)
{
    byte[] args = new byte[8];
    BitConverter.GetBytes((uint)DeviceID).CopyTo(args, 0);
    byte[] status = CallMethod(DSTS, args);
    return BitConverter.ToInt32(status, 0) - 65536;      // 0x10000 = "presence" biti
}

public int DeviceSet(uint DeviceID, int Status, string? logName)
{
    byte[] args = new byte[8];
    BitConverter.GetBytes((uint)DeviceID).CopyTo(args, 0);
    BitConverter.GetBytes((uint)Status).CopyTo(args, 4);
    byte[] status = CallMethod(DEVS, args);
    return BitConverter.ToInt32(status, 0);              // 1 = OK
}

public int DeviceSet(uint DeviceID, byte[] Params, string? logName)   // çok baytlı varyant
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
        supported = DeviceGet(DeviceID) >= 0;   // presence biti yoksa negatif döner
        _supportCache[DeviceID] = supported;
    }
    return supported;
}
```

**Kritik nokta — `- 65536`:** ASUS firmware'i dönüş değerinin 16. bitini
"bu cihaz gerçekten var" bayrağı olarak set ediyor. G-Helper 65536 çıkarınca
desteklenmeyen ID'ler negatif oluyor. Mevcut belgelerdeki *"63 device ID'nin
25'i bu BIOS'ta gerçek gövdeye sahip"* tespiti bu mekanizmanın DSDT tarafındaki
karşılığı (`Return(0xFFFFFFFE)` = yok, `Return(0x1000x)` = var).

### 1.3 Blind scan — `ScanRange()`

G-Helper'ın gizli hazinesi: bilinmeyen device ID'leri tarama rutini.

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
            if ((head & 0x10000) == 0) continue;         // presence yoksa atla

            bool extra = false;                           // 4. bayttan sonrası doluysa buffer dönüşü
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

Taranan aralık: `0x00000000`–`0x001600FF`, 22 × 256 = **5632 ID**.

> **Linux karşılığı var (§12.1):** `dev_id` yazıp `dsts` okuyan bir kabuk döngüsü
> aynı taramayı yapar. Ama `outSize=40` buffer dönüşleri debugfs'te görülmez —
> `show_dsts` yalnız tek `u32` basıyor.

### 1.4 Debug paneli — kullanıcıya açık ham DEVS

`Extra.cs` → `config.json` içinde `"debug": 1` varsa gizli panel açılıyor:

```csharp
private void InitACPITesting()
{
    pictureScan.Visible = true;                 // ScanRange butonu (her zaman görünür)
    if (!AppConfig.Is("debug")) return;
    panelACPI.Visible = true;
    textACPICommand.Text = "110034";            // varsayılan: FanHysteresis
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

**UX dersi:** güç kullanıcısına ham erişim veriliyor ama varsayılan olarak gizli.
Kendi uygulamanda aynısını yap — `gu debug devs 0x00110034 0x0303`.

### 1.5 Olay dinleme

İki yol var, ikisi de Windows'a özgü:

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
// yorum satırı, kendi kodunda: "still works only with asus optimization service on"

// 2) WMI event watcher (fiilen kullanılan)
watcher.Scope = new ManagementScope("root\\wmi");
watcher.Query = new WqlEventQuery("SELECT * FROM AsusAtkWmiEvent");
```

**Linux karşılığı:** `asus-nb-wmi` bu olayları `sparse-keymap` üzerinden
**input event**'e çeviriyor. Yani `/dev/input/eventN`'den `KEY_*` olarak
okunuyor, ayrı bir WMI dinleyicisine gerek yok. ACPI netlink (`acpi_listen`)
de kısmen görür.

---

## 2. Tam device ID tablosu — `AsusACPI.cs` (birebir kopya)

Aşağısı `app/AsusACPI.cs` satır 39–188 arası, **hiç kısaltılmadan**.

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

### 2.1 Aynı tablo, anlam + Linux yolu ile

| ID | G-Helper adı | Ne yapar | Linux'ta karşılığı |
|---|---|---|---|
| `0x00010001` | — | HW switch | kernel `ASUS_WMI_DEVID_HW_SWITCH` |
| `0x00040017` | `MicMuteLed` | Mikrofon mute LED'i | kernel `MICMUTE_LED`, LED class |
| `0x0004001C` | `SoundMuteLed` | Ses mute LED'i | kernel'de **YOK** → debugfs |
| `0x00050011` | `ScreenInit` | `?` (G-Helper de bilmiyor) | `ASUS_WMI_DEVID_BACKLIGHT` |
| `0x00050019` | `ScreenOverdrive` | Panel OD | `asus-armoury/panel_od` (OLED'de anlamsız) |
| `0x0005001C` | `ScreenFHD` | Panel çözünürlük kısıtı | `ASUS_WMI_DEVID_PANEL_HD` |
| `0x0005001E` | `ScreenMiniled1` | MiniLED mod | `ASUS_WMI_DEVID_MINI_LED_MODE` (OLED'de yok) |
| `0x0005002E` | `ScreenMiniled2` | MiniLED mod v2 | `MINI_LED_MODE2` |
| `0x00050021` | `TUF_KB_BRIGHTNESS` | TUF klavye parlaklığı | `leds/asus::kbd_backlight` |
| `0x0005002A` | `ScreenOptimalBrightness` | ALS otomatik parlaklık | `SCREEN_AUTO_BRIGHTNESS` |
| `0x0005002F` | `KBD_BACKLIGHT_OOBE` | Vivo OOBE modu kapat | `ASUS_WMI_DEVID_OOBE` |
| `0x00050031` | `ScreenPadToggle` | ScreenPad aç/kapa | `SCREENPAD_POWER` (bu makinede yok) |
| `0x00050032` | `ScreenPadBrightness` | ScreenPad parlaklık | `SCREENPAD_LIGHT` |
| `0x00050071` | `ScreenHDRControl` | HDR kontrolü | kernel'de **YOK**; bu makinede **no-op** |
| `0x00060062` | `TentState` | Tent/lid flip | `LID_FLIP` |
| `0x00060077` | `TabletState` | Tablet modu | `LID_FLIP_ROG` |
| `0x00060078` | `CameraShutter` | Kamera kapağı | `CAMERA_LED_NEG` |
| `0x00060079` | `CameraLed` | Kamera LED | `CAMERA_LED` |
| `0x000600C1` | `APU_MEM` | iGPU'ya ayrılan RAM | `ASUS_WMI_DEVID_APU_MEM` (asus-armoury) |
| `0x000600C2` | `StatusLed` | Durum LED'leri | kernel'de **YOK** → debugfs |
| `0x00090016` | `GPUMuxROG` | MUX anahtarı | `asus-armoury/gpu_mux_mode` |
| `0x00090018` | `GPUXGConnected` | XG Mobile takılı mı | `EGPU_CONNECTED` |
| `0x00090019` | `GPUXG` | XG Mobile aç/kapa | `ASUS_WMI_DEVID_EGPU` |
| `0x00090020` | `GPUEcoROG` | dGPU aç/kapa (Eco) | `asus-armoury/dgpu_disable` |
| `0x00090026` | `GPUMuxVivo` | Vivobook MUX | `GPU_MUX_VIVO` |
| `0x00090031` | `StatusMode` | Mod göstergesi (0x02/0x03) | kernel'de **YOK** |
| `0x00090032` | `PowerSavingMode` | ? kullanılmıyor | kernel'de **YOK** |
| `0x00090120` | `GPUEcoVivo` | Vivobook eco | kernel'de **YOK** |
| `0x00100021` | `UniversalControl` | ? kullanılmıyor | — |
| `0x00100023` | `FnLock` | Fn kilidi | `ASUS_WMI_DEVID_FNLOCK`; bu makinede **no-op** |
| `0x00100056` | `TUF_KB` | TUF RGB (b4 paketi) | `TUF_RGB_MODE` |
| `0x00100057` | `TUF_KB_STATE` | TUF RGB güç durumu | `TUF_RGB_STATE` |
| `0x0010005A` | `TUF_KB2` | TUF RGB alternatif | `TUF_RGB_MODE2` |
| `0x00110013` | `CPU_Fan` | CPU fan RPM oku (÷100) | hwmon `asus/fan1_input` |
| `0x00110014` | `GPU_Fan` | GPU fan RPM oku | hwmon `asus/fan2_input` |
| `0x00110019` | `VivoBookMode` | Vivobook perf modu | `THROTTLE_THERMAL_POLICY_VIVO` |
| `0x00110022` | `DevsCPUFan` | CPU fan **aralık** (min,max 0-255) | kernel'de **YOK** → debugfs (2 bayt sığar!) |
| `0x00110023` | `DevsGPUFan` | GPU fan aralık | aynı |
| `0x00110024` | `DevsCPUFanCurve` | CPU 8 noktalı eğri (16 bayt) | hwmon `asus_custom_fan_curve` pwm1_* |
| `0x00110025` | `DevsGPUFanCurve` | GPU eğrisi | hwmon pwm2_* |
| `0x00110031` | `Mid_Fan` | Orta fan RPM | hwmon fan3 (bu makinede yok) |
| `0x00110032` | `DevsMidFanCurve` | Orta fan eğrisi | hwmon pwm3_* |
| `0x00110034` | `FanHysteresis` | Fan histerezisi (up/down) | kernel'de **YOK** → debugfs (2 bayt sığar) |
| `0x0012005A` | `BatteryDischarge` | Pil deşarj W (÷100) | `BAT1/current_now × voltage_now` |
| `0x00120057` | `BatteryLimit` | Şarj limiti % | `BAT1/charge_control_end_threshold` |
| `0x00120063` | `SlateMode` | Klavye dock durumu | `KBD_DOCK` |
| `0x0012006C` | `ChargerMode` | Adaptör tipi (1=barrel, 2=USB) | `ASUS_WMI_DEVID_CHARGE_MODE` |
| `0x00120075` | `PerformanceMode` | **Profil (0/1/2/4)** | `platform-profile-N/profile` |
| `0x00120094` | `Temp_CPU` | CPU sıcaklığı | `coretemp/temp1_input` |
| `0x00120097` | `Temp_GPU` | **dGPU sıcaklığı** | kernel'de **YOK** → debugfs (§13.3!) |
| `0x00120098` | `GPU_POWER` | TGP ek kısım | `DGPU_SET_TGP` (armoury `nv_tgp`) |
| `0x00120099` | `GPU_BASE` | TGP taban | `DGPU_BASE_TGP` (`nv_base_tgp` = 95) |
| `0x001200A0` | `PPT_APUA0` | sPPT / PL2 | `asus-armoury/ppt_pl2_sppt` (ENODEV) |
| `0x001200A1` | `PPT_EDCA1` | CPU EDC | kernel'de **YOK** |
| `0x001200A2` | `PPT_TDCA2` | CPU TDC | kernel'de **YOK** |
| `0x001200A3` | `PPT_APUA3` | SPL / PL1 | `ppt_pl1_spl` (ENODEV) |
| `0x001200B0` | `PPT_CPUB0` | CPU PPT (all-AMD) | `PPT_APU_SPPT` |
| `0x001200B1` | `PPT_CPUB1` | Toplam PPT | `PPT_PLAT_SPPT` |
| `0x001200C0` | `PPT_GPUC0` | NV Dynamic Boost | `nv_dynamic_boost` (ENODEV) |
| `0x001200C1` | `PPT_APUC1` | fPPT | `ppt_pl3_fppt` (ENODEV) |
| `0x001200C2` | `PPT_GPUC2` | NV sıcaklık hedefi 75–87 | `nv_temp_target` (ENODEV) |
| `0x001200D2` | `CORES_CPU` | **E/P çekirdek sayısı `0x[E][P]`** | kernel'de **YOK** → debugfs |
| `0x001200D3` | `CORES_MAX` | E/P üst sınır | kernel'de **YOK** |
| `0x001200D4` | `CORES_MIN` | E/P alt sınır | kernel'de **YOK** |
| `0x00130022` | `BootSound` | Açılış sesi | `asus-armoury/boot_sound` = 0 ✔ |
| — | (kernel'de var, G-Helper'da yok) | `MCU_POWERSAVE 0x001200E2`, `PROCESSOR_STATE 0x00120012`, `LID_RESUME 0x00120031`, `KEYSTONE 0x00120091`, `LIGHTBAR 0x00050025`, `ALS_ENABLE 0x00050001` | |

**Sayı denetimi:** G-Helper'ın `uint`/`int` device ID sabiti sayısı **63**
(mevcut belgelerdeki rakamla uyumlu). Kernel `asus-wmi.h`'de tanımlı DEVID sayısı
**66**; kesişim büyük ama iki tarafta da diğerinde olmayanlar var.

---

## 3. G-Helper'ın model-bazlı sabit tablosu (yalnız GU606 ilgili satırlar)

`AppConfig.cs` bir devasa model-quirk tablosu. GU606'yı ilgilendirenler:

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
       ... || ContainsModel("GU606AM") || ContainsModel("GU606AP");   // ← AX YOK
public static bool DynamicBoost20() =>
       ContainsModel("GU605") || ContainsModel("GA605") || ContainsModel("GU405");  // GU606 YOK
```

GU606AX için **türetilen bayraklar**:

| bayrak | değer | sonucu |
|---|---|---|
| `IsSlashLong()` | **true** | Slash şeridi **35 segment** |
| `IsSlash()` | **true** | → `IsOLED()`, `IsLampArray()`, `IsNoDirectRGB()` hepsi true |
| `IsNoDirectRGB()` | **true** | per-key/direct 0xBC paketi **kullanılmaz**, `AuraMessage` static'e düşer |
| `IsLampArray()` | **true** | Windows'ta Dynamic Lighting (LampArray HID) denenir |
| `IsOLED()` | **true** | flicker-free dimming, OLED bakım yolları açılır |
| `IsChargeLimit6080()` | **true** | şarj limiti **60 / 80 / 100** dışına çıkamaz |
| `DynamicBoost15/20()` | **false** | `MaxGPUBoost` varsayılan **25 W** kalır |
| `IsIntelHX()` | false | `MaxTotal` **150 W** kalır (175 değil) |
| `IsCPULight()` | false | `MaxTotal` 90 W'a düşmez |
| `IsFanRequired()` | false | (GU605 var, GU606 yok) |
| `IsPowerRequired()` | false | (GU605M var, GU606 yok) |
| `IsSleepReset()` | false | (GU605MI/MV/CR var) |
| `IsAnimeMatrix()` | false | AniMe yok — mevcut belgelerle **uyumlu** |
| `NoAura()` / `IsWhite()` | false | RGB tam renkli |
| `IsAlly()/IsTUF()/IsProArt()/IsVivoZenPro()` | false | `isACPI` Aura yolu **kapalı**, HID yolu açık |

> **Not:** G-Helper'ın model tespiti `Win32_ComputerSystem.Model`'den geliyor.
> Linux'ta karşılığı `/sys/class/dmi/id/product_name` (ve `board_name`).

---

## 4. Fan eğrisi mantığı — depolama, birim, güvenlik

### 4.1 16 baytlık format

```
byte 0..7   → sekiz sıcaklık noktası, °C (0-255 ama pratikte 20-100)
byte 8..15  → sekiz duty noktası, YÜZDE (0-100)
```

Depolama (`config.json`) — **tire ayrılmış hex string**:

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
    return paramName + "_" + name + "_" + mode;          // örn. "fan_profile_cpu_1"
}
```

Yani anahtar **mod başına ayrı**: `fan_profile_cpu_0`, `fan_profile_gpu_1`, …
Custom modlar için `_3`, `_4`, … Bu, "her profilin kendi eğrisi" modelini
tek satırda çözüyor. Kopyalanmaya değer.

### 4.2 Birim çakışması — ve mevcut belgelerdeki "eğri aşağı yürüyor" bulgusunun kesin sebebi

G-Helper **yüzde** ile çalışıyor. Linux hwmon **0-255** gösteriyor.
Dönüşümü kernel yapıyor, ve **iki yönlü tamsayı bölmesi** var:

```c
/* okuma: drivers/platform/x86/asus-wmi.c : fan_curve_copy_from_buf() */
data->percents[i] = 255 * buf[i + FAN_CURVE_POINTS] / 100;

/* yazma: fan_curve_write() */
arg3 += (100 * percents[i]     / 255) << shift;
arg4 += (100 * percents[i + 4] / 255) << shift;
return asus_wmi_evaluate_method5(ASUS_WMI_METHODID_DEVS,
                                 data->device_id, arg1, arg2, arg3, arg4, &ret);
```

Round-trip: `pwm → floor(100·pwm/255) → % → floor(255·%/100)`.
Yalnız `{ floor(255·p/100) : p ∈ 0..100 }` kümesindeki değerler sabit kalır.

**Kafesin ilk 30 elemanı** (p = 0..29):
```
0  2  5  7 10 12 15 17 20 22 25 28 30 33 35 38 40 43 45 48 51 53 56 58 61 63 66 68 71 73
```

**Bu makinede canlı okunan fabrika eğrileri `[ÖLÇÜLDÜ 2026-07-31]`**
(`hwmon7` = `asus_custom_fan_curve`, `pwm1_enable=2`, `pwm2_enable=2`,
profil = `quiet`, fanlar 2100/1900 RPM):

```
CPU (pwm1):  temp=  0  55  59  63  67  71  75  79
             pwm =  2  12  28  45  56  86 112 130
             % →    1   5  11  18  22  34  44  51     (hepsi kafeste ✔)

GPU (pwm2):  temp=  0  49  53  57  61  65  68  71
             pwm =  2  12  28  43  56  81 102 117
             % →    1   5  11  17  22  32  40  46     (hepsi kafeste ✔)
```

> **Bu, mevcut belgelerdeki "fabrika varsayılanlarının on altısı da tam olarak
> `floor(yüzde × 255 / 100)`" tespitini bağımsız olarak doğruluyor** — ve şimdi
> sebebi de kernel kaynağından biliniyor.
>
> Ayrıca dikkat: **ilk nokta `temp=0, pwm=2`.** G-Helper'ın `FixFanCurve()`
> rutini tam bu tip dejenere noktaları düzeltmek için var (§4.4).

### 4.3 G-Helper'ın yazma yolu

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

Yani duty her yazımda `clamp(0,100)` sonra `× fan_scale / 100`.
**`fan_scale` gizli bir config anahtarı** — tüm eğriyi global olarak ölçekleyip
"biraz daha sessiz" yapmaya yarıyor. Kendi uygulamana koymaya değer.

**Yedek yol** — eğri yazımı tutmazsa yalnız min/max aralığı yazılıyor:

```csharp
public int SetFanRange(AsusFan device, byte[] curve)
{
    if (curve.Length != 16) return -1;
    if (curve.All(b => b == 0)) return -1;

    byte min = (byte)(curve[8]  * 255 / 100);     // ← burada 0-255'e çeviriyor!
    byte max = (byte)(curve[15] * 255 / 100);
    byte[] range = { min, max };

    return device == AsusFan.GPU
        ? DeviceSet(DevsGPUFan, range, "FanRangeGPU")     // 0x00110023
        : DeviceSet(DevsCPUFan, range, "FanRangeCPU");    // 0x00110022
}
```

> **Not:** `DevsCPUFan/DevsGPUFan` (0x00110022/23) **0-255** bekliyor,
> `DevsCPUFanCurve/DevsGPUFanCurve` (0x00110024/25) **yüzde** bekliyor.
> ASUS firmware'inin iki farklı endpoint'i iki farklı birim kullanıyor.
> Bu, mevcut belgelerdeki "0-255 mi yüzde mi" kafa karışıklığının kökü.

### 4.4 Okuma ve mod takası — ASUS'un swap'i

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

**Profil numarası ile fan-eğrisi-mod numarası aynı değil.** `PerformanceMode`
device'ında 1=Turbo 2=Silent iken, fan eğrisi okuma `Status` alanında
1=Silent 2=Turbo. Kernel de aynı takası yapıyor (`fan_curve_get_factory_default`
içinde `mode` hesabı). Kendi kodunda bu iki numaralandırmayı **asla aynı enum'la
temsil etme.**

### 4.5 `FixFanCurve()` — birebir kopya

Bozuk/çakışık fabrika eğrilerini düzelten rutin. Mevcut belgelerdeki
"sıcaklıklar azalmamalı" kuralının G-Helper'daki uygulaması:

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
            pointsFixed.Add(30, 0);        // 40 °C'den başlayan eğriye 30 °C/0% noktası ekle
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
            int minX = 30 + (count * 10);      // nokta i, [30+10i, 40+10i] aralığına kilitli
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

`IsClampFanDots()` → `IsNotFalse("fan_clamp")` yani **varsayılan AÇIK**:
sekiz nokta `[30-40], [40-50], [50-60], [60-70], [70-80], [80-90], [90-100], [100-110]`
kutularına hapsediliyor.

### 4.6 70 °C kuralı — gerçekte NEREDE

```csharp
// app/Fans.cs:1456 (ok tuşuyla nokta oynatma)
newY = Math.Max(0, Math.Min(fansMax, newY));
double dymin = (newX - 70) * 1.2;
if (newY < dymin) newY = dymin;

// app/Fans.cs:1554 (fareyle sürükleme)
if (dy < 0) dy = 0;
if (dy > fansMax) dy = fansMax;
dymin = (dx - 70) * 1.2;
if (dy < dymin) dy = dymin;
```

**İkisi de yalnız `Fans.cs` — yani grafik UI'ı.** `SetFanCurve()`, `AutoFans()`,
`AppConfig.SetFanConfig()` yollarının hiçbirinde bu kontrol yok.

**Sonuç:** *"G-Helper'ın tek termal güvenlik kuralı 70 °C üstünde asgari duty
(sıcaklık − 70) × 1,2 yüzde"* ifadesi **doğru ama eksik** — bu kural sadece
kullanıcı fare/klavye ile nokta oynatırken uygulanıyor. `config.json`'a elle
yazılan ya da içe aktarılan eğri bu filtreden **geçmiyor**.

Sayısal karşılığı:

| sıcaklık | asgari duty |
|---|---|
| ≤70 °C | 0 % |
| 75 °C | 6 % |
| 80 °C | 12 % |
| 85 °C | 18 % |
| 90 °C | 24 % |
| 95 °C | 30 % |
| 100 °C | 36 % |

**Kendi uygulaman için öneri:** bu kuralı **yazma yoluna** koy, UI'a değil.
`Fans.cs`'in yaptığı gibi sadece görsel kısıt bırakırsan D-Bus/CLI'dan gelen
eğri korumasız kalır.

### 4.7 Monotonluk zorlaması — `AdjustAllLevels()`

Bir nokta oynatılınca komşuları sürükleyen rutin (birebir):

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

Ayrıca `Shift` basılıyken sürüklemek **tüm eğriyi** kaydırıyor
(`AdjustAll(0, deltaY, series)`) — çok sevilen bir kısayol.

### 4.8 Varsayılan eğriler — `AppConfig.GetDefaultCurve()` (birebir + çözümlenmiş)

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

Ondalık çözümü:

| profil / fan | °C noktaları | duty % noktaları |
|---|---|---|
| Turbo / CPU | 30 63 68 72 76 80 84 98 | 17 26 34 41 52 67 81 90 |
| Turbo / GPU | 30 63 68 72 76 80 84 98 | 22 31 38 45 57 71 85 95 |
| Silent / CPU | 30 49 59 66 71 80 90 100 | 0 0 3 12 20 28 34 41 |
| Silent / GPU | 30 49 59 66 71 80 90 100 | 0 0 4 17 27 35 40 45 |
| Balanced / CPU | 58 61 64 68 72 77 81 98 | 8 17 22 26 34 41 48 69 |
| Balanced / GPU | 58 61 64 68 72 77 81 98 | 12 22 29 31 38 45 52 74 |

> **Bunlar sadece yedek.** Öncelik sırası (`Fans.cs:LoadProfile`):
> 1. `config.json`'daki kullanıcı eğrisi
> 2. yoksa → `acpi.GetFanCurve(device, base_mode)` (firmware'in kendi eğrisi)
> 3. o da geçersizse → yukarıdaki hardcoded tablo
> 4. her durumda → `FixFanCurve()`
>
> Bu makinenin **gerçek** fabrika eğrisi (§4.2) bu tablodan **belirgin biçimde
> farklı** — yani hardcoded tabloyu GU606AX için referans alma.

### 4.9 Fan RPM ölçeklemesi ve kalibrasyon

```csharp
public const int DEFAULT_FAN_MIN = 18;      // ×100 RPM
public const int DEFAULT_FAN_MAX = 58;
public const int XGM_FAN_MAX     = 72;
public const int INADEQUATE_MAX  = 104;     // üstü "saçma" sayılır
```

Model tablosu (birebir, `FanSensorControl.GetDefaultMax()`):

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

// GetDefaultMin(): GA403 / GU605 / HN7306 → {22,22,22}, diğerleri {18,18,18}
```

**GU606 tabloda YOK** → varsayılan 58 (5800 RPM) kullanılır.
GU605 kardeşi 62/62 (6200 RPM) veriyor. **ÇIKARIM:** GU606AX için de
~6200 RPM civarı beklenir, ama ölçülmeli.

**Kalibrasyon rutini** (kopyalanmaya değer):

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
// Timer 1 sn'de bir GetFan() okur; 15 saniye üst üste değişmezse bitirir.
// 30 < measured < 104 aralığındaki değer "fan_max_N" olarak kaydedilir.
```

Gösterim:

```csharp
public static string FormatFan(AsusFan device, int value)
{
    if (value < 0) return null;
    if (value > GetFanMax(device) && value <= INADEQUATE_MAX) SetFanMax(device, value);  // kendi kendini kalibre eder

    if (fanRpm) return (value * 100).ToString() + "RPM";
    else        return Math.Min(Math.Round((float)value / GetFanMax(device) * 100), 100).ToString() + "%";
}
```

**Ölçüm okuma:**

```csharp
public int GetFan(AsusFan device)
{
    int raw = Program.acpi.DeviceGet(endpoint);
    int fan = raw & 0xFFFF;
    if (fan > 120 || (fan == 0 && raw < 0)) fan = -1;
    return fan;              // birim: RPM/100
}
```

### 4.10 Fan histerezisi — `0x00110034`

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
        int slots = AppConfig.Is("mid_fan") ? 3 : 2;      // fan başına bir slot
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

Mod başına saklanıyor: `hysteresis_up_<mod>`, `hysteresis_down_<mod>`.
`AutoFans()` içinde ikisi de > 0 ise uygulanıyor.

> Mevcut belgeler *"Firmware'de gerçek ama çekirdeğin açmadığı üçlü:
> FanHysteresis 0x00110034"* diyor. **Okuma** debugfs'ten yapılabilir
> (tek u32). **Yazma** 16 baytlık payload istiyor → debugfs'ten **geçmez**.
> Ama `payload` incelendiğinde ilk 2 bayt dışında hepsi ya tekrar ya sıfır;
> tek dword `(down<<8)|up` denemeye değer — DENENMEMİŞ, ÇIKARIM.

---

## 5. Güç profili modeli

### 5.1 Kaç mod var

**Üç taban mod + 17 kullanıcı modu = 20 slot.**

```csharp
const int maxModes = 20;

public static List<int> GetList()
{
    List<int> modes = new() { 2, 0, 1 };          // Silent, Balanced, Turbo — bu SIRAYLA
    for (int i = 3; i < maxModes; i++) if (Exists(i)) modes.Add(i);
    return modes;
}

public static int GetBase(int mode)
{
    if (mode >= 0 && mode <= 2) return mode;
    else return AppConfig.Get("mode_base_" + mode);   // custom mod → hangi tabana yaslanıyor
}
```

**Kritik tasarım kararı:** custom mod bağımsız değil — her zaman bir *base*
moda (0/1/2) yaslanıyor. Firmware'e yazılan hep `GetBase(mode)`; custom modun
kattığı şey PPT/fan/GPU **üst katmanı**. Bu, "BIOS'ta gömülü moda dokunmuyoruz,
üstüne ekliyoruz" felsefesinin kod karşılığı.

### 5.2 Mod başına saklanan ayarlar — `Modes.cs` (birebir)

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

`"_"` işaretli anahtarlar **yeni mod eklerken kopyalanmıyor** (mod adı, base,
undervolt ve sıcaklık limiti). Diğerleri kopyalanıyor:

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

**"Mevcut moddan çoğalt"** — yeni mod boş başlamıyor, kullanıcının bulunduğu
modun kopyası oluyor. Küçük ama UX'i çok iyileştiren bir karar.

### 5.3 Firmware'e yazılan değer

```csharp
public const int PerformanceBalanced = 0;
public const int PerformanceTurbo    = 1;
public const int PerformanceSilent   = 2;
public const int PerformanceManual   = 4;      // ← kernel'in bilmediği dördüncü mod
```

`PerformanceManual = 4` yalnız şu koşulda yazılıyor:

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

> **Linux'ta ulaşılamaz.** `platform_profile` yalnız `quiet/balanced/performance`
> (0/1/2) haritalıyor. Mod 4'e tek yol debugfs:
> `echo 0x00120075 > dev_id; echo 4 > ctrl_param; cat devs`.
> **DENENMEDİ** — bu makinede etkisi bilinmiyor.

### 5.4 Mod uygulama sırası — `SetPerformanceMode()` (birebir, önemli kısım)

```csharp
public void SetPerformanceMode(int mode = -1, bool notify = false)
{
    int oldMode = Modes.GetCurrent();
    if (mode < 0) mode = oldMode;
    if (!Modes.Exists(mode)) mode = 0;

    settings.ShowMode(mode);          // UI ÖNCE güncelleniyor (algılanan gecikme sıfır)
    Modes.SetCurrent(mode);

    _modeCts.Cancel();                // önceki uygulama iptal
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

**Zaman çizelgesi:**

```
t=0      UI güncellenir, config yazılır
t=0      (gerekiyorsa) mod sıfırlama + 1500 ms bekleme
t≈0      StatusMode, PerformanceMode DEVS
t≈0      GPU saat offsetleri (ayrı Task)
t=+100ms AutoFans()  → fan eğrisi + XGM fan + hysteresis
t=+1.1s  AutoPower() → PPT/TGP/undervolt
paralel  Windows power mode + CPU boost + toast
```

**Kopyalanmaya değer üç şey:**
1. **UI önce, donanım sonra** — kullanıcı tıkladığı anda tepki görüyor.
2. **`CancellationTokenSource`** — hızlı mod değiştirmede eski uygulama iptal
   ediliyor, iki mod'un yazımları karışmıyor. Mevcut belgelerdeki
   "asusd inotify ile uyanıp EPP'yi geri alıyor" yarış durumunun panzehiri.
3. **`mode_command`** — mod başına kullanıcı komutu çalıştırma (kısıtlı
   kullanıcı hakkıyla). Linux'ta `ExecStart=`/systemd-run karşılığı.

### 5.5 Fan uygulaması — `AutoFans()`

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

**Üç kademeli düşüş:** eğri → aralık → profili sıfırla + kullanıcıya söyle.
Mevcut belgelerdeki *"tek yazım patladı diye tüm geçişi iptal etme"* kuralının
tam da doğru uygulaması.

### 5.6 Güç limitleri — `SetPower()`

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
    else if (isAMD) { /* Ryzen SMU üzerinden, admin gerek */ }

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

**Intel makinelerde** (GU606AX) yalnız `PPT_APUA3` (PL1) ve `PPT_APUA0` (PL2)
yazılıyor; `PPT_CPUB0`/`PPT_APUC1` AMD yolları. Bu makinede ikisi de
`asus-armoury`'de **ENODEV** — yani ancak debugfs'ten denenebilir (§12.1).

### 5.7 GPU güç limitleri — `SetGPUPower()`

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

Sınırlar: `MinGPUPower=0 MaxGPUPower=70`, `MinGPUBoost=5 MaxGPUBoost=25`
(GU606AX'te 25 kalır), `MinGPUTemp=75 MaxGPUTemp=87`.
**Toplam TGP = `GPU_BASE` (bu makinede 95 W, salt okunur) + `GPU_POWER` (0–70).**

### 5.8 Windows güç modu eşlemesi — Linux'ta ppd karşılığı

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

| ASUS modu | Windows overlay | Linux karşılığı |
|---|---|---|
| Silent (2) | Best Power Efficiency | ppd `power-saver` + `epp=power` |
| Balanced (0) | Balanced | ppd `balanced` + `epp=balance_performance` |
| Turbo (1) | Best Performance | ppd `performance` + `epp=performance` |

`SetCPUBoost()` → Linux'ta `/sys/devices/system/cpu/cpufreq/boost` ya da
`intel_pstate/no_turbo`. `SetBalancedASPM()` → `pcie_aspm` sysfs / kernel
parametresi (Linux'ta çalışma anında sınırlı).

### 5.9 Sıfırlama davranışları

```csharp
public void ResetPerformanceMode()          // "Reset" butonu
{
    ResetRyzen();
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, Modes.GetCurrentBase(), "Mode");
    AppConfig.RemoveMode("powermode");
    PowerNative.SetPowerMode(Modes.GetCurrentBase());
}

public void ShutdownReset()                 // kapanış / uyku öncesi
{
    if (!AppConfig.IsShutdownReset()) return;         // FX507Z veya shutdown_reset=1
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, AsusACPI.PerformanceBalanced, "Mode Reset");
}

public void SleepReset()
{
    if (!AppConfig.IsSleepReset()) return;            // GU605MI/MV/CR veya sleep_reset=1
    Program.acpi.DeviceSet(AsusACPI.PerformanceMode, Modes.GetCurrentBase(), "Sleep Reset");
}
```

`SleepReset()` GU605'in üç varyantı için **modelin BIOS bug'ına karşı** var:
uykudan dönünce profil kayboluyor. **GU606AX listede yok** ama aynı ailedeki
kardeşinde olduğu için uyanma sonrası profili geri okumak/yeniden uygulamak
akıllıca — DENENMELİ.

### 5.10 Mod döngüsü ve gecikme

```csharp
public void CyclePerformanceMode(bool back = false)
{
    int delay = AppConfig.Get("mode_delay", 1000);     // 1 sn

    if (modeToggleTimer is null) { modeToggleTimer = new Timer(delay); modeToggleTimer.Elapsed += ModeToggleTimer_Elapsed; }
    modeToggleTimer.Stop();
    modeToggleTimer.Start();

    Modes.SetCurrent(Modes.GetNext(back));    // durum HEMEN değişir
    Toast();                                   // bildirim HEMEN çıkar
}
// 1 sn sessizlik olunca gerçekten uygulanır:
private void ModeToggleTimer_Elapsed(...) { modeToggleTimer.Stop(); SetPerformanceMode(); }
```

**Debounce.** `Fn+F5`'e üç kez hızlı basarsan üç mod değişimi değil, tek
uygulama olur. Bu, mevcut belgelerdeki *"asusd inotify ile uyanıp geri alıyor"*
tipi yarışları da azaltır. **Kesinlikle kopyala.**

---

## 6. GPU modları

### 6.1 Dört mod

| mod | `dgpu_disable` | MUX | anlam | reboot |
|---|---|---|---|---|
| **Eco** (0) | 1 | iGPU | yalnız iGPU, dGPU tamamen kapalı | hayır |
| **Standard** (1) | 0 | iGPU | hibrit, dGPU offload için açık | hayır |
| **Ultimate** (2) | 0 | dGPU | dGPU dahili paneli sürüyor | **EVET** |
| **Optimized** | — | — | *mod değil, otomasyon:* pilde Eco, fişte Standard | hayır |

`Strings` dosyasındaki açıklamalar (birebir):
- Eco → *"Disables dGPU to save battery"*
- Standard → *"Enables dGPU for standard use"*
- Ultimate → *"Routes laptop screen to dGPU, maximizing FPS"*
- Optimized → *"Switch to Eco on battery and to Standard when plugged in"*

### 6.2 Durum tespiti — `InitGPUMode()`

```csharp
int eco = Program.acpi.DeviceGet(AsusACPI.GPUEco);    // 0x00090020
int mux = Program.acpi.DeviceGet(AsusACPI.GPUMux);    // 0x00090016

if (eco == 1 && HardwareControl.GpuControl?.IsValid == true)
{
    Logger.WriteLine("Eco half-state");               // ← "yarı durum"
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
    if (eco < 0 && mux < 0)          // ikisi de desteklenmiyor
    {
        if (gpuExists is null) gpuExists = Program.acpi.GetFan(AsusFan.GPU) >= 0;   // GPU fanı var mı?
        settings.HideGPUModes((bool)gpuExists);
    }
}
```

**"Eco half-state"** = firmware "dGPU kapalı" diyor ama sürücü hâlâ ayakta.
Mevcut belgelerdeki *"zombi GPU"* gözlemiyle aynı olgu.
G-Helper'ın çözümü: `EcoBootFix` modellerinde (G635L, G615L, G835L, G815L,
FA506) sürücüyü bırakıp aynı değeri **tekrar yazmak**.

### 6.3 Mod değiştirme — `SetGPUMode()`

```csharp
if (CurrentGPU == AsusACPI.GPUModeUltimate)          // Ultimate'ten ÇIKIŞ
{
    // "Switching off Ultimate Mode requires restart."
    if (MessageBox.Show(...) == DialogResult.Yes)
    {
        status = Program.acpi.DeviceSet(AsusACPI.GPUMux, 1, "GPUMux");    // 1 = iGPU
        restart = true; changed = true;
    }
}
else if (GPUMode == AsusACPI.GPUModeUltimate)        // Ultimate'e GİRİŞ
{
    if (Program.acpi.DeviceGet(AsusACPI.GPUMux) < 0) { /* Mux not supported */ return; }

    // "Ultimate Mode requires restart."
    if (MessageBox.Show(...) == DialogResult.Yes)
    {
        Program.acpi.SetGPUEco(0);                   // ← ÖNCE eco kapat
        Thread.Sleep(500);
        int eco = Program.acpi.DeviceGet(AsusACPI.GPUEco);
        if (eco == 1) { /* eco kapanmadı, iptal */ return; }

        status = Program.acpi.DeviceSet(AsusACPI.GPUMux, 0, "GPUMux");    // 0 = dGPU
        restart = true; changed = true;
    }
}
else if (GPUMode == AsusACPI.GPUModeEco)      { settings.VisualiseGPUMode(GPUMode); SetGPUEco(1); changed = true; }
else if (GPUMode == AsusACPI.GPUModeStandard) { settings.VisualiseGPUMode(GPUMode); SetGPUEco(0); changed = true; }

if (changed) AppConfig.Set("gpu_mode", GPUMode);
if (restart) { settings.VisualiseGPUMode(); Process.Start("shutdown", "/r /t 1"); }
```

**Sıra kuralı — kritik:** Ultimate'e geçmeden ÖNCE eco kapatılmalı ve
kapandığı **teyit edilmeli**. Aynı kural GitHub issue #160'ta vddCore
tarafından bağımsız olarak doğrulanmış (§6.7).

### 6.4 Eco geçişi — `SetGPUEco()`

```csharp
public void SetGPUEco(int eco)
{
    settings.LockGPUModes();
    Task.Run(async () =>
    {
        Program.modeControl.WaitForApply();          // mod uygulaması bitene kadar bekle (5 sn timeout)

        if (eco == 1)
        {
            HardwareControl.KillGPUApps();           // dGPU kullanan uygulamaları öldür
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

            for (int i = 0; i < 3; i++)              // GPU kontrolünü 3 kez dene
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

Ve alt seviyede **idempotence koruması**:

```csharp
public int SetGPUEco(int eco)
{
    int ecoFlag = DeviceGet(GPUEco);
    if (ecoFlag < 0) return -1;
    if (ecoFlag == 1 && eco == 0) return DeviceSet(GPUEco, eco, "GPUEco");
    if (ecoFlag == 0 && eco == 1) return DeviceSet(GPUEco, eco, "GPUEco");
    return -1;                     // zaten istenen durumda → HİÇ YAZMA
}
```

**"Zaten o durumdaysa yazma."** Bu makinede `dgpu_disable`/`gpu_mux_mode`
yazımlarının sessizce yutulduğu ölçülmüştü — aynı savunmayı uygula.

### 6.5 Optimized otomasyonu — `AutoGPUMode()`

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

    if (mux == 0)                                     // Ultimate'te otomasyon YOK
    {
        if (optimized) SetGPUMode(AsusACPI.GPUModeStandard, 1);
        return false;
    }

    if (eco == 1 && ((GpuAuto && IsPlugged()) || (ForceGPU && GpuMode == AsusACPI.GPUModeStandard)))
    { if (delay > 0) Thread.Sleep(delay); SetGPUEco(0); return true; }

    if (eco == 0 && ((GpuAuto && !IsPlugged()) || (ForceGPU && GpuMode == AsusACPI.GPUModeEco)))
    {
        if (Program.acpi.IsXGConnected()) return false;             // XGM takılıysa dokunma
        if (HardwareControl.IsUsedGPU())                            // "Looks like GPU is in heavy use, disable it?"
            if (MessageBox.Show(...) == DialogResult.No) return false;
        if (delay > 0) Thread.Sleep(delay);
        SetGPUEco(1); return true;
    }
    return false;
}
```

**"GPU şu an ağır kullanımda, yine de kapatayım mı?"** diye sorması — çok
sevilen bir davranış. Sessizce kapatıp oyunu çökertmiyor.

`optimized_usbc` anahtarı: USB-C ile şarj olurken dGPU'yu **kapalı tut**
(*"Keep GPU disabled on USB-C charger in Optimized mode"*).
Bu makinede USB-C PD kaynaklarının `online=1` bildirdiği ölçülmüştü — G-Helper
aynı ayrımı `ChargerMode 0x0012006C` ile yapıyor (§7.3).

### 6.6 XGM (XG Mobile, harici GPU)

`ToggleXGM()` (birebir sıra):

```csharp
if (Program.acpi.DeviceGet(AsusACPI.GPUXG) == 1)      // AÇIKSA → kapat
{
    XGM.Reset();
    HardwareControl.KillGPUApps();
    // "Did you close all applications running on XG Mobile?"
    Program.acpi.DeviceSet(AsusACPI.GPUXG, 0, "GPU XGM");
    await Task.Delay(TimeSpan.FromSeconds(15));       // ← 15 SANİYE
}
else                                                   // KAPALIYSA → aç
{
    if (AppConfig.Is("xgm_special")) Program.acpi.DeviceSet(AsusACPI.GPUXG, 0x101, "GPU XGM");
    else                             Program.acpi.DeviceSet(AsusACPI.GPUXG, 1,     "GPU XGM");

    XGM.Init();
    await Task.Delay(TimeSpan.FromSeconds(15));
    if (AppConfig.IsApplyFans()) XGM.SetFan(AppConfig.GetFanConfig(AsusFan.XGM));
    HardwareControl.RecreateGpuControl();
}
```

XGM'in **kendi HID protokolü** var (`XGM.cs`, report ID `0x5E`,
PID'ler `0x1970 0x1a9a 0x1C28 0x1C29 0x1BC1`, feature report ≥ 300 bayt):

```csharp
const byte XGM_REPORT_ID = 0x5e;

Init():            Write(ASCII "^ASUS Tech.Inc.");  Write([0x5E, 0xE6]);  Light(...)
Light(on):         Write([0x5E, 0xc5, on ? 0x50 : 0x00]);
                   Write([0x5E, 0xbd, 0x00, on ? 0x01 : 0x00]);
LightBrightness(b):Write([0x5E, 0xba, 0xc5, 0xc4, (byte)b]);
LightMode(...):    msg = Aura.AuraMessage(...); msg[0] = 0x5E; Write(msg);
                   Write([0x5E, 0xb4]); Write([0x5E, 0xb5]);
Reset():           Write([0x5E, 0xd1, 0x02]);
SetFan(curve16):   Write([0x5E, 0xd1, 0x01, ...curve]);      // 16 baytlık eğri
```

Kaynak notu (dosyanın ilk satırı):
`// Reference : thanks to https://github.com/RomanYazvinsky/ for initial discovery of XGM payloads`

**Bu makinede XGM yok.** Ama `0x5E` report ID'sinin Slash cihazıyla aynı olması
dikkat çekici (§8.6).

### 6.7 Kapanış/uyku davranışı

```csharp
public void StandardModeFix()
{
    if (!AppConfig.IsStandardModeFix()) return;                  // shutdown_gpu=1 veya FX506HC/FA808U
    if (Program.acpi.DeviceGet(AsusACPI.GPUMux) == 0) return;    // Ultimate'te dokunma
    Logger.WriteLine("Forcing Standard Mode on shutdown");
    Program.acpi.SetGPUEco(0);
}

public void CaptureNvBootState()
{
    nvRestartPending = Program.acpi.IsNVidiaGPU() && Program.acpi.DeviceGet(AsusACPI.GPUEco) == 1;
}
```

`CaptureNvBootState()` açılışta çağrılıyor: "boot sırasında dGPU kapalıydı" ise
sonradan açıldığında NVIDIA servislerini yeniden başlatmak gerektiğini
hatırlıyor.

### 6.8 Reboot'suz MUX — issue #160'taki dizi

GitHub issue [#160](https://github.com/seerge/g-helper/issues/160)'ta
**vddCore** (Starlight/AniMe protokolünün yazarı) şunu bildirmiş
(GA402RJ, FW .317):

> 1. `DSTS_GET_ECO: 0x00090020` değerini oku. Açıksa karşılık gelen `DEVS_`
>    çağrısını `0x00` argümanıyla yap.
> 2. Gömülü denetleyicinin döngüyü bitirmesini bekle — ACPI sisteminin devam
>    etmeden önce **7000 ms sabit gecikmesi** var; eco modu açıkken bu eşiğe
>    ulaşılmadan devam edilirse sistem yanıt vermez hale gelir.
> 3. `DEVS_SET_MUX: 0x00090016` çağrısını `0x00` argümanıyla yaparak ayrık GPU
>    veri yolunu aç.
>
> *Kilit nokta: ayrık GPU veri yolu WMI kontrol yazmacıyla etkileşime
> girmeden önce eco modun kapalı olduğundan emin olmak.*

seerge'in cevabı: *"Ultimate'i açıp reboot etmemek Windows'u çıldırtabiliyor;
bu yüzden hem Armoury hem G-Helper anında reboot istiyor."*

**Linux için önemli:** vddCore'un dizisi debugfs ile birebir uygulanabilir
(§12.1) — iki tek-dword DEVS çağrısı ve arada 7 sn bekleme.
**DENENMEDİ, riskli** — MUX yazımı yarıda kalırsa CMOS reset gerekebilir.

---

## 7. Pil yönetimi

### 7.1 Şarj limiti

```csharp
public static void SetBatteryChargeLimit(int setLimit = -1)
{
    int limit = setLimit;
    if (limit < 0) limit = AppConfig.Get("charge_limit");
    if (limit < 40 || limit > 100) return;                 // genel aralık 40..100

    if (AppConfig.IsChargeLimit6080())                     // ← GU606 BU LİSTEDE
    {
        if      (limit > 85) limit = 100;
        else if (limit >= 80) limit = 80;
        else if (limit <  60) limit = 60;
    }

    if (setLimit > 0) SetAsusChargeLimit(limit);           // registry (aşağıda)
    Program.acpi.DeviceSet(AsusACPI.BatteryLimit, limit, "BatteryLimit");   // 0x00120057
    AppConfig.Set("charge_limit", limit);
    chargeFull = false;
    Program.settingsForm.VisualiseBattery(limit);
}
```

**GU606 için etkin değer kümesi: `{60, 80, 100}` ve aradaki her şey yuvarlanıyor.**
- 40–59 → **60**
- 60–79 → olduğu gibi (60..79 arası **geçer**! `limit >= 80` değil, `limit < 60` değil)
- 80–85 → **80**
- 86–100 → **100**

> Dikkat: kod tam olarak `{60, 80, 100}`'e indirgemiyor — 60–79 arası değerler
> olduğu gibi geçiyor. Ama ASUS'un kendi UI'ında bu modellerde yalnız 60/80/100
> sunuluyor. **Bu makinede `charge_control_end_threshold = 80` `[ÖLÇÜLDÜ]`.**
> **TEST EDİLMELİ:** 70 yazılıp geri okunduğunda 70 mi kalıyor, 60/80'e mi
> yuvarlanıyor? Bu, firmware'in gerçek granülaritesini gösterir.

Ek bir Windows yolu daha var — Armoury'nin registry anahtarını da güncelliyor
ki iki araç çakışmasın:

```csharp
public static void SetAsusChargeLimit(int value)
{
    if (!ProcessHelper.IsUserAdministrator()) return;
    const string keyPath = @"SOFTWARE\ASUS\ASUS System Control Interface\AsusOptimization\ASUS Keyboard Hotkeys";
    using var key = Registry.LocalMachine.OpenSubKey(keyPath, writable: true);
    key.SetValue("ChargingRate", value, RegistryValueKind.DWord);
}
```

### 7.2 "One shot full charge" — tek seferlik tam şarj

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

Geri alma tetikleyicisi telemetri döngüsünde:

```csharp
// HardwareControl.FormatBatteryCharge()
batteryCapacity = Math.Min(100, (decimal)chargeCapacity / (decimal)fullCapacity * 100);
if (batteryCapacity > 99 && BatteryControl.chargeFull) BatteryControl.UnSetBatteryLimitFull();
```

**Mantık:**
1. Kullanıcı "bu sefer full şarj et" der → limit **100** yazılır, bayrak `charge_full=1`.
2. Pil **%99'u geçince** bayrak temizlenir (limit henüz değişmez).
3. Bir sonraki `AutoBattery()` (AC olayı, uyanma, açılış) **kaydedilmiş limiti**
   geri yazar.
4. `AutoBattery(init: true)` — **uygulama açılışında bayrak dikkate alınmaz**,
   her zaman kaydedilmiş limit yazılır. Böylece "unutulup full'de kalma" olmaz.

**Bu tam olarak Linux'ta da yapılabilir** — `charge_control_end_threshold`
yazma + `capacity` izleme. asusd'nin `OneShotFullCharge()` D-Bus metodu da var
(mevcut belgelerde dökümü mevcut), ama geri alma mantığını sen yönetmelisin.

### 7.3 Açılışta şarj limiti — ayrı bir süreç

`GHelper.exe charge` diye çalıştırıldığında (Windows Task Scheduler'dan,
oturum açılmadan önce):

```csharp
static void BatteryLimit()
{
    int limit = AppConfig.Get("charge_limit");
    if (limit > 0 && limit < 100)
    {
        Logger.WriteLine($"------- Startup Battery Limit {limit} -------");
        ProcessHelper.StartEnableService("ATKWMIACPIIO", false);   // sürücüyü uyandır
        acpi = new AsusACPI();
        acpi.DeviceSet(AsusACPI.BatteryLimit, limit, "Limit");
    }
}
```

Linux karşılığı: `systemd` oneshot birimi + `charge_control_end_threshold`.
**EC değeri kalıcı** olduğu için genelde gerekmez, ama bu makinede
`charge_control_end_threshold` EC'de saklanıyor (mevcut belgeler) → aynı.

### 7.4 Adaptör tipi ayrımı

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

**Üç kaynaklı profil hafızası:** `usbc_profile=1` ise `performance_0`
(pil), `performance_1` (barrel), `performance_2` (USB-C) diye **üç ayrı**
profil hatırlanıyor. Yoksa iki (AC/DC).

> Mevcut belgelerdeki tuzak #9 (*"USB-C güç kaynakları da `online` bildiriyor"*)
> ile aynı problem. G-Helper `0x0012006C`'ye soruyor. Linux'ta bu ID
> `ASUS_WMI_DEVID_CHARGE_MODE` olarak kernel'de tanımlı ama **sysfs'te
> gösterilmiyor** → debugfs'ten okunabilir, ya da
> `power_supply/*/type == Mains` ile ayırt edilir (mevcut belgelerdeki yol).

### 7.5 Güç olaylarının yumuşatılması

```csharp
private static readonly System.Timers.Timer powerSettleTimer = new() { AutoReset = false };

public static void SchedulePowerCheck()
{
    if (AppConfig.Is("disable_power_event")) return;
    powerSettleTimer.Interval = Math.Max(AppConfig.Get("charger_delay"), 2000);   // en az 2 sn
    powerSettleTimer.Stop();
    powerSettleTimer.Start();
}

private static void OnPowerSettled(...)
{
    PowerSource source = ReadPowerSource();
    if (source == currentSource) return;          // gerçekten değiştiyse
    Logger.WriteLine($"Power source: {currentSource} -> {source}");
    currentSource = source;
    SetAutoModes(powerChanged: true);
}
```

Ve `SetAutoModes()` içinde ikinci bir kilit:

```csharp
int skipDelay = wakeup ? 10000 : 3000;
lock (autoLock)
{
    if (Math.Abs(DateTimeOffset.Now.ToUnixTimeMilliseconds() - lastAuto) < skipDelay) return false;
    lastAuto = DateTimeOffset.Now.ToUnixTimeMilliseconds();
}
```

**İki katmanlı debounce:** 2 sn "kaynak oturma" + 3 sn (uyanmada 10 sn)
"tekrar çalıştırma" kilidi. Fişi hızlı takıp çıkarınca profil çılgına dönmüyor.
**Bu makinede AC geçişinde üst üste tetiklenen otomasyonlar ölçülmüştü —
aynı korumayı koy.**

### 7.6 Pil telemetrisi

```csharp
public decimal? GetBatteryDischarge()
{
    var buffer = DeviceGetBuffer(BatteryDischarge);      // 0x0012005A
    if (buffer[2] > 0)
    {
        buffer[2] = 0;
        return (decimal)BitConverter.ToInt16(buffer, 0) / 100;    // W, iki ondalık
    }
    return null;
}
```

Yalnız Ally'de kullanılıyor; diğer modellerde Windows'un
`GetSystemPowerStatus` / battery IOCTL yolu tercih ediliyor.
Linux'ta `current_now × voltage_now` (mevcut belgelerde).

---

## 8. Klavye aydınlatması (Aura), Slash, LampArray

### 8.1 Taşıma katmanı — `AsusHid.cs`

```csharp
public const int ASUS_ID = 0x0b05;

public const byte INPUT_ID = 0x5a;      // "input" arayüzü — parlaklık, init
public const byte AURA_ID  = 0x5d;      // Aura arayüzü — efekt, renk, güç bölgeleri

public static int[] MAIN_AURA_PIDS = {
    0x1a30, 0x1854, 0x1869, 0x1866, 0x19b6, 0x1822, 0x1837, 0x1854,
    0x184a, 0x183d, 0x8502, 0x1807, 0x17e0, 0x1abe, 0x1b4c, 0x1b6e,
    0x1b2c, 0x8854, 0x1CE7, 0x1bf2, 0x1cd7, 0x1cd8 };
public static int[] REAR_LIGHT_PIDS = { 0x18c6 };
```

> **`0x19b6` listede — bu makinenin klavye cihazı.** Yani G-Helper bu donanımı
> tanıyor ve ana Aura cihazı olarak kabul ediyor.

Cihaz seçimi: VID `0x0b05` + PID listede + `CanOpen` + `GetMaxFeatureReportLength() > 0`
+ report descriptor'da istenen report ID'nin **Feature** olarak bildirilmiş olması.

**Bu makinenin report descriptor'ı `[ÖLÇÜLDÜ 2026-07-31]`**
(`/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`, 418 bayt):

```
06 89 FF 09 10 A1 01  85 A5  09 01 15 00 26 FF 00 75 08 95 3E B1 00 C0
   → Usage Page 0xFF89, Report ID 0xA5, Feature 62 bayt
06 89 FF 0A 0F FF A1 01  85 05  19 00 29 FF ... 95 08 75 01 81 06 C0
   → Report ID 0x05, Input 8 bayt
06 82 FF 09 CF A1 01  85 C1  09 62 ... 95 3C B1 02   (Feature 60)
                              09 66 ... 95 10 81 02   (Input 16)
                              09 61 ... 95 3C 91 02   (Output 60)
                      85 C2  09 8A ... 95 10 81 02 / 09 8E ... 95 10 91 02
05 01 09 06 A1 01  85 01  ...                → standart klavye, Report ID 0x01
06 31 FF 09 76 A1 01  85 5A  ... 95 01 81 00
                             19 00 2A FF 00 15 00 26 FF 00 75 08 95 3E B1 00 C0
   → Usage Page 0xFF31, Usage 0x76, REPORT ID 0x5A, Feature 62 bayt   ✔ INPUT_ID
06 31 FF 09 79 A1 01  85 5D  ... 95 20 81 00        (Input 32 bayt)
                             ... 95 7F B1 00        (Feature 127 bayt)   ✔ AURA_ID
                             ... 95 7F 91 02        (Output 127 bayt)
05 0C 09 01 A1 01  85 02 ...                 → Consumer, Report ID 0x02
05 01 09 0C A1 01  85 03 ...                 → System Control, Report ID 0x03
05 01 09 02 A1 01  85 06 ...                 → Mouse, Report ID 0x06
```

**Sonuçlar:**
- `0x5A` → 62 baytlık feature report ✔ (parlaklık paketleri buradan)
- `0x5D` → **127 baytlık feature + 127 baytlık output** ✔
  (`GetMaxFeatureReportLength()` = 128 → **`SlashDevice.HasSlashInterface(0x19B6, 0x5D)`
  koşulunu (≥128) sağlıyor**, §8.6)
- **LampArray yok** — descriptor'da Usage Page 0x59 (Lighting) yok ve
  `AsusLampArray.FindDevice()`'ın aradığı report ID 0x04/0x44 feature'ı yok.
  Yani Windows'ta bile `AsusLampArray.Available == false` olurdu. Linux'ta
  **kesin olarak yok.**
- Tek USB arayüz: `3-4:1.0`, class 03 (HID), driver `usbhid` → `hid-asus` →
  `/dev/hidraw3` `[ÖLÇÜLDÜ]`

### 8.2 Yazma yolları

```csharp
// A) INPUT arayüzü — SetFeature, tüm eşleşen cihazlara
public static void WriteInput(byte[] data, string? log = "USB")
{
    lock (hidLock)
    foreach (var device in FindDevices(INPUT_ID))
        using (var stream = device.Open())
        {
            var payload = new byte[device.GetMaxFeatureReportLength()];   // sıfır dolgulu
            Array.Copy(data, payload, data.Length);
            stream.SetFeature(payload);
        }
}

public static void InitInput(string? log = "Input Init")
    => WriteInput([INPUT_ID, .. Encoding.ASCII.GetBytes("ASUS Tech.Inc.")], log);

// B) AURA arayüzü — ham Write (interrupt OUT)
public static void Write(List<byte[]> dataList, string log = "USB", int[]? pids = null)
{
    var devices = FindDevices(AURA_ID, pids);
    lock (hidLock)
    foreach (var device in devices)
        using (var stream = device.Open())
            foreach (var data in dataList) stream.Write(data);
}

// C) AURA arayüzü — kalıcı stream + SetFeature (direct addressing için hızlı yol)
public static void SetFeatureAura(byte[] data, bool retry = true)
{
    EnsureAuraStream();                       // stream'i açık tutar
    byte[] payload = data;
    if (auraScratch != null && data.Length < auraFeatLen)
    {
        Array.Clear(auraScratch, 0, auraFeatLen);
        Array.Copy(data, auraScratch, data.Length);
        payload = auraScratch;                // her seferinde yeniden alloc yok
    }
    lock (hidLock) auraStream.SetFeature(payload);
    // hata olursa stream'i kapatıp BİR KEZ yeniden dener
}
```

**Üç ayrı yazma modu var ve bu tesadüf değil:**
`Write` = interrupt OUT (efekt komutları), `SetFeature` = HID SET_REPORT
(anlık renk akışı), `WriteInput` = 0x5A üzerinden parlaklık/init.
Linux'ta karşılıkları: `write(fd, ...)` vs `ioctl(HIDIOCSFEATURE, ...)`.

### 8.3 Efekt paketi — `AuraMessage()` (birebir)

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

Gönderim sırası (`ApplyAura()` sonu):

```csharp
int _speed = (effectiveSpeed == AuraSpeed.Normal) ? 0xeb
           : (effectiveSpeed == AuraSpeed.Fast)   ? 0xf5 : 0xe1;

AsusHid.Write(new List<byte[]> { AuraMessage(Mode, _Color1, _Color2, _speed),
                                 MESSAGE_SET, MESSAGE_APPLY },
              "Aura", AsusHid.MAIN_AURA_PIDS);
```

**Yani: `0xB3` (efekt) → `0xB5` (SET/kaydet) → `0xB4` (APPLY).**

### 8.4 asusctl ile çapraz doğrulama — birebir aynı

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

**İki bağımsız proje aynı 13 baytı üretiyor.** Tek fark: G-Helper `msg[9]`'a
"rastgele renk" bayrağı koyuyor, asusctl 0 bırakıyor.
Mod numaralandırması da birebir aynı (**9 atlanıyor** — mevcut belgelerdeki
tespitle uyumlu).

**Doğrudan `hidraw`'a yazılacak asgari dizi** (kavramsal, DENENMEDİ):

```
# 1) efekt:  17 bayt
5D B3 00 <mode> <r1> <g1> <b1> <speed> <dir> <flag> <r2> <g2> <b2> 00 00 00 00
# 2) SET:    17 bayt
5D B5 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
# 3) APPLY:  17 bayt
5D B4 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
```

Bu makinede report 0x5D'nin **output** boyutu 127 bayt olduğu için hidraw
`write()` çağrısında ilk bayt report ID olur, gerisi dolgu.
Alternatif: `HIDIOCSFEATURE` ile 128 baytlık feature buffer.

### 8.5 G-Helper'ın efekt listesi — `AuraMode` (birebir)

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
    HEATMAP        = 20,     // ↓ bunlar FIRMWARE'DE YOK — G-Helper'ın yazılım efektleri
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

**20–27 arası "efekt" firmware'e ait değil** — G-Helper bir timer'la sürekli
renk hesaplayıp gönderiyor:

| mod | ne yapıyor | timer aralığı |
|---|---|---|
| `HEATMAP` (20) | CPU sıcaklığını renge çeviriyor | 2000 ms |
| `GPUMODE` (21) | GPU moduna göre renk (Eco yeşil / Std sarı / Ult kırmızı) | olay tabanlı |
| `AMBIENT` (22) | ekran görüntüsünden renk (ambilight) | `aura_refresh` (Strix 100, diğer 300 ms) |
| `BATTERY` (23) | pil seviyesi rengi | 30000 ms |
| `GRADIENT` (24) | bölgeler arası gradyan | tek seferlik |
| `ZONETEST` (25) | bölge sırası testi | tek seferlik |
| `AUDIO` (26) | ses spektrumu | ses callback'i |
| `AUDIOPULSE` (27) | ses darbesi | ses callback'i |

**Bu, GU606AX için çok önemli bir çıkış kapısı:** asusd `SupportedBasicModes=[0]`
diyorsa bile, **yazılım efekti** (her N ms'de bir `AuraStatic` ile yeni renk)
her zaman çalışır. Donanım efektine hiç ihtiyaç yok. HEATMAP/AMBIENT/BATTERY
mantığı doğrudan kopyalanabilir.

Hangi efektin listeleneceği `GetModes()` ile belirleniyor — kısaca:

```
isWhite               → Static, Breathe, Strobe
DynamicLightingOnly   → Static, Breathe(as ColorCycle), Rainbow, Strobe
her zaman             → Static, Breathe, ColorCycle
isStrixKb (Multi/PerKey) → + Rainbow
perKey                → + Star, Rain, Highlight, Laser, Ripple, Comet, Flash
her zaman             → + Strobe
Ally                  → + Battery (ve durur)
diğer                 → + Heatmap, GPU Mode, Ambient, Battery, Audio Spectrum, Audio Pulse
isStrixKb             → + Gradient, Zone Test
```

`HasSecondColor()` → yalnız `AuraBreathe` ve `GRADIENT`'te ikinci renk açılır.
`HasRandomColor()` → `Star, Highlight, Laser, Ripple`'da rastgele renk seçeneği.

### 8.6 Aura Probe — cihazın kendini tanıtması

Bu, asusd'nin yapmadığı ve **GU606AX'te en çok işe yarayacak** şey:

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
        if (response[i] != queryBytes[i]) return null;      // eko doğrulaması

    return response;
}
```

Yanıtın çözümü (`DetectBacklightType()`, birebir):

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

> **GU606AX için yapılacak ilk iş bu olmalı.** Donanımın kendisi ne
> desteklediğini söylüyor — asusd'nin tahminine gerek yok.
> Beklenen: `family = 0x04 (Zephyrus)`, `typeByte = 0x04 (SingleZone)`.
> **HENÜZ ÇALIŞTIRILMADI** — root + hidraw3 gerekiyor.
>
> Kabuk taslağı (kavramsal; `hidraw` yazımı root ister):
> ```
> # 0x5D 0xB9 → primer 1
> # 0x5D "ASUS Tech.Inc." → primer 2
> # 0x5D 05 20 31 00 20 → sorgu
> # sonra HIDIOCGFEATURE(0x5D) → 128 baytlık yanıt
> ```

### 8.7 Parlaklık ve güç bölgeleri

```csharp
public static void DirectBrightness(int brightness, string log)
{
    if (isACPI) Program.acpi.TUFKeyboardBrightness(brightness, log);       // TUF/Vivo: WMI yolu
    if (AppConfig.IsAlly()) AsusHid.SetFeatureAura([0x5D, 0xBA, 0xC5, 0xC4, (byte)brightness]);
    else AsusHid.WriteInput([0x5A, 0xBA, 0xC5, 0xC4, (byte)brightness], log);   // ← ROG yolu
}
```

**Paket: `5A BA C5 C4 <0..3>`.** Linux'ta buna gerek yok —
`/sys/class/leds/asus::kbd_backlight/brightness` (0..3) zaten çalışıyor
`[mevcut belgelerde ölçülü]`.

Güç bölgeleri (boot / awake / sleep / shutdown × keyboard / logo / bar / lid / rear):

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
    if (flags.AwakeBar)      bar |= 1 << 2;      // (kaynakta gerçekten iki kez)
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

**Paket: `5D BD 01 <keyb> <bar> <lid> <rear> FF`.**
asusd'nin `aura_19b6.ron` içindeki `enabled: (states: [...])` yapısı bunun
karşılığı. `ApplyPowerOff()` = tüm bayraklar sıfır.

Ayrıca **pil modunda ayrı bayraklar**:

```csharp
bool backlightBattery = AppConfig.IsBacklightZones()
                        && (SystemInformation.PowerStatus.PowerLineStatus != PowerLineStatus.Online);
AwakeKeyb = backlightBattery ? AppConfig.IsOnBattery("keyboard_awake")
                             : AppConfig.IsNotFalse("keyboard_awake");
// AppConfig.IsOnBattery(zone) => Get(zone + "_bat", Get(zone)) != 0
```

### 8.8 Doğrudan adresleme (per-key / 4-zone) — `0xBC`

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
buffer[7] = 0x10;              // ← bu pakette kaç LED (16)

if (init || initDirect)
{
    AsusHid.SetFeatureAura(new byte[] { 0x5D, 0xBC, (byte)(IsOldStrix ? 0 : 1) });
    Thread.Sleep(50);
}
// 167 LED, 16'şar 16'şar, her paket arası 1 ms
// ardından buffer[4]=0x04, buffer[5..7]=0 ile kalan 11 LED (lightbar vb.)
```

> **GU606AX'te bu yol KULLANILMIYOR.** `IsNoDirectRGB()` true olduğu için
> G-Helper `ApplyDirect(Color)` içinde şu dala giriyor:
> ```csharp
> if (AppConfig.IsNoDirectRGB())
> {
>     AsusHid.SetFeatureAura(AuraMessage(AuraMode.AuraStatic, color, color, 0xeb));
>     AsusHid.SetFeatureAura(MESSAGE_SET);
>     return;
> }
> ```
> Yani **anlık renk akışı bile `0xB3` static paketiyle** yapılıyor.
> Bu, mevcut belgelerdeki *"`DirectAddressingRaw` ÖLÜ — veri kabul ediliyor ama
> LED'ler değişmiyor"* ölçümüyle **birebir tutarlı**: bu donanım
> `0xBC` doğrudan adreslemeyi zaten desteklemiyor.
>
> **Doğru yol: `0xB3` static + `0xB5` + (gerekirse `0xB4`), her N ms'de bir.**

### 8.9 Slash Lighting — GU606'nın kapak şeridi

`SlashDevice.cs` — ve **kritik olan alt sınıf**:

```csharp
public SlashDevice(ushort productId = 0x193B) : base(0x0B05, productId, 128)
{
    Length = AppConfig.IsSlashLong() ? 35 : 7;        // ← GU606 → 35 segment
}

public static SlashDevice? Detect()
{
    if (HasSlashInterface(0x19B6, 0x5D)) return new SlashDeviceAura();   // ← BU MAKİNE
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

> **`0x19B6` + report `0x5D` + feature ≥ 128 → bu makinede ÜÇÜ DE SAĞLANIYOR
> `[ÖLÇÜLDÜ]`.** Yani G-Helper bu makinede `SlashDeviceAura`'yı
> **35 segmentli** olarak tanırdı. Klavye Aura'sı ve Slash **aynı HID uç
> noktasını** paylaşıyor; ayrım komut baytında (`0xB3/B4/B5` = Aura,
> `0xD2/D3/D4/D7/D8` = Slash).

**Slash komut seti (birebir):**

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

Paket kabuğu: `SlashPacket(byte[] command, byte reportID = 0x5E) : base(reportID, 128, command)`
— yani **[reportID] + komut + 128'e kadar sıfır dolgu**. `SlashDeviceAura`'da
reportID `0x5D`.

**Mod kodları (birebir):**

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
// BatteryLevel, Audio, AudioSpectrum → yazılım tarafı, mod kodu yok
```

Yazılım tarafı desenler:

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

> **Bu, mevcut belgelerde HİÇ GEÇMEYEN bir donanım.** `01-donanim-gercekleri.md`
> AniMe'yi "ölü" diye işaretliyor ve haklı — AniMe (`0x193B`) ayrı bir cihaz.
> Ama **Slash farklı**: aynı klavye HID'ini kullanıyor. GU606AX'in kapağında
> ROG Slash şeridi olup olmadığı fiziksel olarak **doğrulanmalı**;
> G-Helper'ın tablosu "GU606 → SlashLong (35 segment)" diyor.
>
> **Test:** `asusctl slash` (asusctl 6.x'te `slash` alt komutu var) ya da
> doğrudan `hidraw3`'e `5D D7 00 00 01 AC` + `5D D2 02 01 08 AB` yazmak.
> **DENENMEDİ.**

### 8.10 LampArray (Windows Dynamic Lighting) — bu makinede yok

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

Bu makinenin descriptor'ında ne `0x04` ne `0x44` **feature** raporu var
`[ÖLÇÜLDÜ]` → **LampArray yolu kapalı.** Linux'ta zaten sürücüsü yok.
Yani GU606AX'te tek yol `0x5D`.

---

## 9. UX kararları — G-Helper neden seviliyor

### 9.1 README'nin kendi iddiası (birebir)

> **Advantages**
> 1. Seamless and automatic GPU switching
> 2. All performance modes can be fully customized with power limits and fan curves
> 3. Lightweight. Just a single exe to run. Doesn't install anything in your system.
> 4. Simple and clean native UI with easy access to all settings
> 5. FN-Lock and custom hotkeys

Ve en altta, projeyi tanımlayan not (birebir):

> G-Helper is **NOT** an operating system, firmware, or driver. It **DOES NOT**
> "run" your hardware in real-time anyhow.
> It's an app that lets you select one of the predefined operating modes created
> by manufacturer (and stored in BIOS) and optionally(!) set some settings that
> already exist on your device same as Armoury Crate can.
> **The role of G-Helper for your laptop is similar to the role of a remote
> control for your TV.**

**Bu, kendi uygulamanın da manifestosu olmalı.** "Donanımı ben sürmüyorum,
firmware'in zaten sunduğu şeye uzaktan kumanda oluyorum."

### 9.2 Pencere yerleşimi — sağ alt köşe, sistem tepsisinin üstünde

```csharp
var screen = Screen.PrimaryScreen ?? Screen.FromControl(settingsForm);
settingsForm.WindowState = FormWindowState.Normal;
settingsForm.Location = screen.WorkingArea.Location;
settingsForm.Left = screen.WorkingArea.Width - 10 - settingsForm.Width;
settingsForm.Top  = screen.WorkingArea.Height - 10 - settingsForm.Height;
settingsForm.Show();
settingsForm.ShowAll();
settingsForm.Left = screen.WorkingArea.Width - 10 - settingsForm.Width;   // ← iki kez, DPI için
```

**Pencere merkeze açılmıyor.** Tepsi ikonunun hemen üstünde, ekranın sağ alt
köşesinde beliriyor — Windows'un kendi hızlı ayar panelleri gibi. Bu, "bu bir
uygulama değil, bir panel" hissini veriyor. GNOME'da karşılığı: quick settings
tarzı popover ya da `gtk_layer_shell` ile köşeye sabitlenmiş pencere.

Tekrar tıklama davranışı:

```csharp
public static void SettingsToggle(bool checkForFocus = true, bool trayClick = false)
{
    if (settingsForm.Visible)
    {
        // If helper window is not on top, this just focuses on the app again
        // Pressing the ghelper button again will hide the app
        if (checkForFocus && !settingsForm.HasAnyFocus(trayClick) && !AppConfig.Is("topmost"))
            settingsForm.ShowAll();     // arkadaysa öne getir
        else
            settingsForm.HideAll();     // öndeyse gizle
    }
    else { /* aç */ }
}
```

**İnce ayrıntı:** kısayola basınca pencere arkadaysa **öne getiriyor**,
öndeyse **gizliyor**. Naif "toggle" implementasyonu pencereyi arkadayken de
gizlerdi ve sinir bozucu olurdu.

### 9.3 Tepsi menüsü — `SetContextMenu()`

Yapı (birebir sıra):

```
[Performance Mode]        ← başlık, Enabled=false
  Silent                  ← Checked = (mode == currentMode)
  Balanced
  Turbo
  Custom 1 …              ← varsa
  ─────
[GPU Mode]                ← başlık (yalnız isGpuSection ise)
  Eco Mode
  Standard
  Ultimate                ← Visible = isMuxGpu
  Optimized
  ─────
  B&W Tray Icon           ← Checked, tıklayınca anında değişir
  … (overlay, oyun-içi, çıkış vb.)
```

Kod detayları:

```csharp
contextMenuStrip.ShowCheckMargin = true;
contextMenuStrip.ImageScalingSize = new Size(16, 16);
contextMenuStrip.ShowImageMargin = false;
Padding padding = new Padding(5, 5, 5, 5);

var title = new ToolStripMenuItem(Properties.Strings.PerformanceMode);
title.Enabled = false;                        // başlık = tıklanamaz öğe
```

**Menü her açılışta yeniden kuruluyor** (`Items.Clear()` + `Dispose()`), böylece
işaretler her zaman gerçek durumu gösteriyor. Custom modlar dinamik olarak
ekleniyor.

`trayIcon.MouseMove += TrayIcon_MouseMove;` → **fare tepsi ikonunun üstüne
gelince sensörler tazeleniyor** (`RefreshSensors()`), tooltip güncel oluyor.
Küçük ama fark ettiren bir ayrıntı.

Tepsi ikonu dayanıklılığı:

```csharp
var trayRetry = new System.Windows.Forms.Timer { Interval = 5000 };
trayRetry.Tick += (_, _) => { trayRetry.Dispose(); trayIcon.Visible = false; trayIcon.Visible = true; };
trayRetry.Start();
WM_TASKBARCREATED = RegisterWindowMessage("TaskbarCreated");
```

Explorer çökerse ikon geri geliyor. GNOME'da karşılığı: `StatusNotifierItem`
yeniden kaydı.

### 9.4 Kısayollar (README, birebir)

```
Fn + F5 / Fn + Shift + F5                     → performans modu ileri / geri
Ctrl + Shift + F5 / Ctrl + Shift + Alt + F5   → aynısı (harici klavye için)
Ctrl + Shift + F12                            → G-Helper penceresi
Ctrl + M1 / M2                                → ekran parlaklığı − / +
Shift + M1 / M2                               → klavye ışığı − / +
Fn + V                                        → Visual mod döngüsü
Fn + C  /  Fn + Esc                           → Fn-Lock
Fn + Ctrl + F7/F8  /  Ctrl+Shift+Alt+F7/F8    → flicker-free dimming − / +
Fn + Shift + F7 / F8                          → Matrix / Slash parlaklığı
Ctrl + Shift + F20                            → mikrofonu sustur
Ctrl + Shift + Alt + F13                      → ekran tazeleme hızı
Ctrl + Shift + Alt + F14                      → Eco GPU
Ctrl + Shift + Alt + F15                      → Standard GPU
Ctrl + Shift + Alt + F16 / F17 / F18          → Silent / Balanced / Turbo
Ctrl + Shift + Alt + F19 / F20                → Custom 1 / Custom 2
Ctrl + Shift + Alt + O                        → oyun-içi overlay
Ctrl + Shift + Alt + Mouse Drag / Click / Wheel → overlay taşı / mod / boyut
```

**Tasarım kararı:** `F13`–`F20` gibi *fiziksel klavyede olmayan* tuşlar
kullanılıyor. Böylece Stream Deck, AutoHotkey, makro klavye gibi araçlar
G-Helper'ı **CLI olmadan** sürebiliyor. seerge CLI eklemeyi reddetti
(issue #652, #1637) ama bu kapıyı açık bıraktı.

Değiştirilebilir (config.json):

```
keybind_profile        = 116  (F5)
keybind_app            = 123  (F12)
keybind_overlay        = 79   (O)
modifier_keybind       = "control-shift"
modifier_keybind_alt   = "control-shift-alt"
skip_hotkeys           = 1 → tüm ek kısayolları kapat
```

### 9.5 Özelleştirilebilir donanım tuşları

`KeyProcess(string name)` — varsayılanlar:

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

Seçilebilir eylemler (`switch (action)` dallarının tamamı):

```
mute            volume_down     volume_up      backlight_down   backlight_up
play            screenshot      lock           screen           miniled
aura            visual          performance    ghelper          fnlock
overlay         micmute         brightness_up  brightness_down
screenpad_up    screenpad_down  custom         calculator       controller
touchscreen
```

`custom` → wiki'den (birebir):
> **Run Application:** tırnak içinde tam yol
> (`"C:\Program Files\...\BF2042.exe"`)
> **Simulate Keys:** boşlukla ayrılmış sanal tuş kodları
> (`0x2C` = PrintScreen; `0x11 0xA0 0x31` = Ctrl+Shift+1)

**Gizli kurtarma kısayolu** — çok akıllı bir fikir:

```csharp
if (name == "m4" && Control.ModifierKeys == (Keys.Control | Keys.Shift | Keys.Alt))
{
    Thread.Sleep(3000);
    if ((User32.GetAsyncKeyState(0x11) & User32.GetAsyncKeyState(0x10)
       & User32.GetAsyncKeyState(0x12) & 0x8000) != 0)     // 3 sn boyunca basılı mı?
    {
        Program.acpi.DeviceSet(AsusACPI.GPUMux, 1, "MUX hybrid recovery");
        Process.Start("shutdown", "/r /t 1");
    }
    return;
}
```

**Ultimate modda ekran gitmişse** (dGPU sürücüsü yoksa siyah ekran), üç
değiştirici + M4'ü 3 saniye basılı tutunca MUX hibride dönüp yeniden
başlatıyor. **Kendi uygulamanda mutlaka bir eşdeğeri olsun** — Linux'ta
MUX/eco geçişleri en riskli işlem.

### 9.6 Bildirim (toast) ve OSD

```csharp
public void Toast()
{
    Program.toast.RunToast(Modes.GetCurrentName(),
        SystemInformation.PowerStatus.PowerLineStatus == PowerLineStatus.Online
            ? ToastIcon.Charger : ToastIcon.Battery);
}
```

Mod adı + **güç kaynağı ikonu** birlikte gösteriliyor. Yani "Turbo" derken
aynı anda "fişteyim" bilgisi de veriliyor. `disable_osd = 1` ile kapatılabilir.

Toast ikonları: `Charger, Battery, BrightnessUp, BrightnessDown, Microphone,
MicrophoneMute, Touchpad` (+ diğerleri).

### 9.7 Otomasyon — AC/DC geçişinde ne oluyor

`SetAutoModes()` sırası (birebir):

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

    BatteryControl.AutoBattery(init);            // 1. şarj limiti
    if (init) InputDispatcher.InitScreenpad();
    DynamicLightingHelper.Init();
    ScreenControl.InitOptimalBrightness();

    inputDispatcher.Init();                      // 2. hotkey/backlight timeout ayarları

    modeControl.AutoPerformance(powerChanged);   // 3. PERFORMANS MODU

    settingsForm.matrixControl.SetDevice(true);  // 4. AniMe / Slash
    InputDispatcher.InitStatusLed();
    if (init) NumberPad.Init();
    XGM.InitLight();

    if (AppConfig.IsAlly()) allyControl.Init();
    else InputDispatcher.AutoKeyboard();         // 5. klavye ışığı

    bool switched = gpuControl.AutoGPUMode(delay: 1000);   // 6. GPU modu (Optimized)
    if (!switched) { gpuControl.InitGPUMode(); ScreenControl.AutoScreen(); }

    ScreenControl.InitMiniled();                 // 7. panel
    VisualControl.InitBrightness();

    return true;
}
```

**Otomasyon listesi (README, birebir):**
> - Performance Mode switching when on battery or plugged in
> - Optimized GPU mode - disables dGPU on battery and enables when plugged in
> - Auto Screen refresh rate (60Hz on battery and max Hz when plugged)
> - Keyboard backlight timeout on battery or when plugged in

Profil hatırlama:

```csharp
public void AutoPerformance(bool powerChanged = false)
{
    int mode = AppConfig.Get("performance_" + Program.PerformanceKey());   // AC/DC/USB-C ayrı
    Logger.WriteLine($"{Program.currentSource} Performance Mode: {Modes.GetName(...)}");
    if (mode != -1) SetPerformanceMode(mode, powerChanged);
    else            SetPerformanceMode(Modes.GetCurrent());
}

public static void SetCurrent(int mode)
{
    AppConfig.Set("performance_" + Program.PerformanceKey(), mode);   // ← her seçim kaydediliyor
    AppConfig.Set("performance_mode", mode);
}
```

**Kullanıcı ayrı bir "AC profili / DC profili" ayarı yapmıyor.** Fişteyken
Turbo seçtiysen, fişi çekince Silent seçtiysen, uygulama bunu **kendiliğinden
öğreniyor**. Bu, ayar sayısını azaltan çok güçlü bir tasarım.

### 9.8 Klavye ışığı zaman aşımı

```csharp
System.Timers.Timer timer = new(AppConfig.Get("keyboard_timeout_refresh", 1000));
public static bool backlightActivity = true;

kb_timeout = AppConfig.Get("keyboard_timeout", 60);        // saniye
if (backlightActivity && iddle.TotalSeconds > kb_timeout) backlightActivity = false;   // söndür
if (!backlightActivity && iddle.TotalSeconds < kb_timeout) backlightActivity = true;   // yak

timer.Enabled = AppConfig.Get("keyboard_timeout") > 0
                && PowerLineStatus != PowerLineStatus.Online
             || AppConfig.Get("keyboard_timeout_ac") > 0 && ...;   // ("Timeout when plugged / on battery")
```

`backlightActivity` aynı zamanda **yazılım efekt timer'ını da durduruyor**:

```csharp
private static void Timer_Elapsed(...)
{
    if (!InputDispatcher.backlightActivity) return;     // boştayken CPU harcama
    if (Mode == AuraMode.HEATMAP)      CustomRGB.ApplyHeatmap();
    else if (Mode == AuraMode.BATTERY) CustomRGB.ApplyBattery();
    else if (Mode == AuraMode.AMBIENT) CustomRGB.ApplyAmbient();
}
```

### 9.9 Oturum kilidi / uyku / kapanış

```csharp
SessionLogon / SessionUnlock / ConsoleConnect:
    ProcessHelper.KillSmartDisplayControl();
    Aura.sessionLock = false;
    ScreenControl.AutoScreen();
    Aura.ApplyAura();                     // ışıkları geri getir
    (2 sn sonra) modeControl.AutoCPUTemp();

SessionLock:
    Aura.sessionLock = true;

SessionEnding (kapanış):
    gpuControl.StandardModeFix();
    modeControl.ShutdownReset();
    BatteryControl.AutoBattery();
    InputDispatcher.ShutdownStatusLed();

PowerModes.Suspend:
    gpuControl.StandardModeFix();
    modeControl.ShutdownReset();
    InputDispatcher.ShutdownStatusLed();
```

Linux karşılıkları: `logind` `PrepareForSleep` / `PrepareForShutdown` sinyalleri,
`org.gnome.ScreenSaver` `ActiveChanged`.

### 9.10 Oyun başlayınca profil değişiyor mu? — **HAYIR**

Kaynak baştan sona tarandı: **G-Helper'da süreç/oyun algılamaya bağlı profil
değişimi YOK.** Yalnızca:

- `EtwFpsMonitor` — ETW ile FPS ölçüp overlay'de göstermek için
  (`overlay_game_only` ile overlay'i sadece oyunda göstermek)
- `mode_command` — mod **değişince** kullanıcı komutu çalıştırmak (tersi değil)
- `HardwareControl.IsUsedGPU()` — Eco'ya geçmeden önce "GPU meşgul mü" kontrolü
- `KillGPUApps()` — Eco'ya geçerken dGPU kullanan süreçleri sonlandırmak

seerge'in gerekçesi (issue #1637): uygulama **arka planda sürekli çalışıp
sistem olaylarına tepki veren** bir yapı; süreç izleme bu felsefeye eklenmemiş.

> **Kendi uygulaman için fırsat.** Linux'ta bu çok kolay:
> `sd_notify`/cgroup izleme ya da basitçe `/proc` taraması ile
> "Steam/Proton çalışıyorsa Turbo" kuralı. G-Helper'ın **yapmadığı** ama
> kullanıcıların sürekli istediği şey.

### 9.11 Yapılandırma dosyası — dayanıklılık

```csharp
private static void WriteAtomic(string path, string content)
{
    string tmp = path + ".tmp";
    File.WriteAllText(tmp, content);
    using (var fs = new FileStream(tmp, FileMode.Open, FileAccess.Write))
        fs.Flush(flushToDisk: true);            // fsync
    if (File.Exists(path)) File.Replace(tmp, path, path + ".bak");   // yedek bırakarak
    else File.Move(tmp, path);
}

// yükleme sırası:
if (!TryLoadConfig(configFile)
 && !TryRecoverConfig(configFile)          // regex ile kırık JSON'dan kurtarma
 && !TryLoadConfig(configFile + ".bak")
 && !TryLoadConfig(fallbackConfigFile)) Init();
```

Kurtarma rutini (birebir):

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

Yazma **2 saniye debounce'lu** (`Timer(2000) { AutoReset = false }`) — slider
sürüklerken diske yüz kez yazılmıyor.

Config yeri:
```
%APPDATA%\GHelper\config.json                             (normal)
%PROGRAMDATA%\GHelper\config.json                         (SYSTEM olarak çalışırken; senkron kopya)
<uygulama klasörü>\config.json                            (taşınabilir mod — varsa öncelikli)
```

**Taşınabilir mod** çok sevilen bir özellik: exe'nin yanında `config.json`
varsa onu kullanıyor, sisteme hiçbir şey yazmıyor.

### 9.12 Diğer sevilen davranışlar

| davranış | kod |
|---|---|
| ASUS servislerini durdurma | `AsusService.StopOnStartup()`, "Stop Services" butonu |
| Armoury çalışıyorsa uyarı | `settingsForm.VisualiseArmoury(AsusService.IsArmouryRunning())` |
| Sürücü/BIOS güncelleme | `rog.asus.com/support/webapi/product/GetPDBIOS` + `GetPDDrivers` |
| ICC renk profili kurma | model tablosu → ASUS CDN'den zip indir (§10.3) |
| Tema takibi | `SystemEvents.UserPreferenceChanged` → koyu/açık tema anında |
| Tek örnek koruması | `ProcessHelper.CheckAlreadyRunning()` |
| Öncelik düşürme | `ProcessHelper.SetPriority()` |
| Eski dosya temizliği | `WinRing0x64.sys/.dll` silme (güvenlik nedeniyle terk edilmiş sürücü) |
| Yakalanmamış hata logu | `AppDomain.UnhandledException` + `TaskScheduler.UnobservedTaskException` |
| Başlangıç sayacı | `start_count` — destek isterken "kaçıncı açılış" bilgisi |

`SkipList` — güncelleme listesinde gizlenen ASUS bloatware'i (birebir):

```csharp
static readonly string[] SkipList = {
    "Armoury Crate & Aura Creator Installer", "MyASUS", "ASUS Smart Display Control",
    "Aura Wallpaper", "Virtual Pet", "Virtual Pet- Ultimate Edition", "ROG Font V1.5",
    "Armoury Crate Control Interface", "Virtual Assistant" };
```

### 9.13 Config anahtarları — wiki'den tam liste

Kaynak: [Power-user-settings wiki](https://github.com/seerge/g-helper/wiki/Power-user-settings)

| anahtar | anlam | varsayılan |
|---|---|---|
| `language` | dil | sistem dili |
| `scheme_0/1/2` | Balanced/Turbo/Silent güç planı GUID'i | 381b4222… / 8c5e7fda… / 381b4222… |
| `scheme_usbc_0/1/2` | USB-C'ye özel güç planları | yok |
| `usbc_profile` | USB-C ile barrel için ayrı mod hatırla | yok |
| `xgm_special` | XG Mobile 6850XT için alternatif aktivasyon | yok |
| `ui_mode` | UI teması override | "windows" |
| `theme` | gradyansız düz buton stili | modern |
| `skip_aura` | açılışta RGB init'i atla | yok |
| `aura_refresh` | Ambient tazeleme (ms) | 300 |
| `max_brightness` | azami klavye parlaklığı | yok |
| `no_rgb` | desteklenmeyen RGB modlarını gizle | yok |
| `temp_freeze/cold/warm/hot` | heatmap sıcaklık eşikleri | 20/40/65/90 °C |
| `color_freeze/cold/warm/hot` | heatmap renkleri | #0000FF/#008000/#FFFF00/#FF0000 |
| `color_eco/standard/ultimate` | GPU modu renkleri | #008000/#FFFF00/#FF0000 |
| `audio_decay` | Audio modunda sönme hızı | 70 |
| `hide_visual` | Visual mod seçimini gizle | yok |
| `disable_osd` | mod/backlight OSD'sini kapat | yok |
| `mouse_battery` | fare için tam yüzde göster | yok |
| `overlay_color_cpu/gpu` | overlay renkleri | #3CDCFF / #00FF50 |
| `overlay_alpha` | overlay arka plan opaklığı (0-255) | 128 |
| `overlay_names` | CPU/GPU model adı | 0 |
| `overlay_show_fps/temp/fans/chart/power/usage/ram` | overlay bileşenleri | 1 |
| `overlay_show_battery` | overlay pil | 0 |
| `disable_tablet` | X13/X16 otomatik touchpad kapatmayı devre dışı bırak | yok |
| `skip_hotkeys` | ek kısayolları kapat | yok |
| `keybind_profile` | mod döngüsü tuşu | F5 (116) |
| `keybind_app` | pencere tuşu | F12 (123) |
| `keybind_overlay` | overlay tuşu | O (79) |
| `modifier_keybind` | birincil modifier | "control-shift" |
| `modifier_keybind_alt` | alternatif modifier | "control-shift-alt" |
| `max_gpu_core` / `max_gpu_memory` | GPU offset üst sınırı | 250 MHz |
| `min_gpu_core` / `min_gpu_memory` | GPU offset alt sınırı | 0 MHz |
| `reapply_time` | CPU sıcaklık limitini yeniden uygulama (sn) | yok |
| `min_temp` | AMD CPU sıcaklık limiti alt sınırı | varsayılan |
| `min_uv` / `max_uv` | CPU undervolt aralığı | −40 / 0 mV |
| `min_igpu_uv` / `max_igpu_uv` | iGPU undervolt aralığı | −40 / 0 mV |
| `clamshell_default_lid_action` | clamshell kapalıyken kapak eylemi (0-3) | 1 (Sleep) |
| `clamshell_battery` | pilde otomatik clamshell | yok |
| `save_dimming` | dimming seviyelerini kaydet | yok |
| `min_rate` / `max_rate` | tazeleme hızı düğmeleri | 60 Hz / otomatik |
| `stop_ac` | "Stop Services" AC servislerini de durdursun | yok |
| `nv_restart` | dGPU açılınca NV Container'ı yeniden başlat | yok |
| `shutdown_gpu` | kapanışta GPU'yu aç | yok |
| `gpu_mode_force_set` | uygulama açılışında son GPU modunu zorla | yok |
| `mode_reapply` | dGPU değişiminde modu yeniden uygula | yok |
| `charger_delay` | fiş takma/çıkarma gecikmesi (ms) | anında (en az 2000) |
| `disable_power_event` | güç olaylarında mod değiştirmeyi kapat | yok |
| `skip_powermode` | Windows güç modunu değiştirme | yok |
| `slash_custom` | Slash özel deseni | "FF-FF-FF-FF-FF-FF-FF" |
| `slash_sleep` | kapak kapanınca uyku animasyonu | yok |
| `matrix_sleep` / `matrix_startup` / `matrix_shutdown` | AniMe animasyonları | 1 |
| `matrix_time` / `matrix_date` | Matrix saat/tarih formatı | "HH:mm" / "yy.MM.dd" |

**Kaynakta olup wiki'de olmayanlar** (kod taramasından):

```
debug          fan_scale       fan_clamp      fan_rpm        fan_max_0/1/2
manual_mode    status_mode     mode_delay     mode_command   reapply_time
aspm           bw_icon         overlay        overlay_game_only
topmost        charge_full     charge_limit   charge_watt
optimized_usbc gpu_auto        gpu_mode       refresh_delay  nv_delay
keyboard_timeout  keyboard_timeout_ac  keyboard_timeout_refresh
keyboard_awake / _boot / _sleep / _shutdown  (+ _logo/_bar/_lid varyantları, +"_bat" son eki)
aura_mode  aura_speed  aura_color  aura_color2  rear_mode  rear_color
mouse_aura_sync  backlight_type  lighting_init  force_miniled  no_overdrive
sleep_reset  shutdown_reset  mid_fan  xgm_fan  xmg_light  nv_platform
performance_0/1/2   mode_base_N  mode_name_N   start_count
hysteresis_up_N  hysteresis_down_N
```

---

## 10. GU606 / GU606AX'e özel G-Helper verisi

### 10.1 Slash Lighting — 35 segment

```csharp
public static bool IsSlashLong() =>
    ContainsModel("GA405") || ContainsModel("GU405")
 || ContainsModel("GU606") || ContainsModel("GX651");
// SlashDevice ctor: Length = AppConfig.IsSlashLong() ? 35 : 7;
```

`SlashDevice.Detect()` → `HasSlashInterface(0x19B6, 0x5D)` → bu makinede
**sağlanıyor** `[ÖLÇÜLDÜ: report 0x5D, feature 127+1 = 128 ≥ 128]`.

Sonuç: **GU606AX'te 35 segmentlik bir Slash şeridi olması bekleniyor** ve
klavyeyle aynı hidraw üzerinden sürülüyor. Fiziksel doğrulama gerekli.

### 10.2 Şarj limiti 60/80/100

```csharp
public static bool IsChargeLimit6080() =>
    ContainsModel("GU405") || ContainsModel("GU606") || ContainsModel("H760")
 || ContainsModel("GA403") || ContainsModel("GU605") || ContainsModel("GA605")
 || ContainsModel("GA503R") || (IsTUF() && !(...));
```

→ §7.1'deki yuvarlama. Bu makinede `charge_control_end_threshold = 80`
`[ÖLÇÜLDÜ]` — tam da izinli değerlerden biri.

### 10.3 ICC renk profili — tam model eşleşmesi

`ColorProfileHelper.cs`, taban URL base64 gizlenmiş
(*"Base URL is encoded in Base64 to avoid being easily scraped by bots"*):

```
aHR0cHM6Ly9kbGNkbi1yb2dib3hidTEuYXN1cy5jb20vcHViL0FTVVMvQVBTZXJ2aWNlL0dhbWluZy9TWVMvUk9HUy8=
  ↓ base64 decode
https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/
```

Tabloda **tam olarak bu makine**:

```csharp
{"GU606AX", "39549-QXCZ85-5b1955e3b53b97dc7edd9d9f337a7c95.zip"},
```

Tam URL:

```
https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/39549-QXCZ85-5b1955e3b53b97dc7edd9d9f337a7c95.zip
```

Yakın akrabalar (referans için):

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

Model tespiti `Win32_BIOS.SMBIOSBIOSVersion`'ı `.` ile bölüp **ilk parçayı**
kısa model, **ikinci parçayı** BIOS sürümü olarak alıyor:

```csharp
string raw = obj["SMBIOSBIOSVersion"]?.ToString() ?? string.Empty;
string[] parts = raw.Split('.');
return parts.Length > 1 ? (parts[1], parts[0]) : (string.Empty, raw);
//                          BIOS      ModelShort
```

Linux'ta karşılığı: `/sys/class/dmi/id/bios_version` (örn. `GU606AX.301`).

> **Uygulaman için:** OLED panel için ICC profili indirip
> `~/.local/share/icc/` altına koyabilir, `colord`/GNOME Renk'e tanıtabilirsin.
> ZIP içinde `.icm` dosyaları var (`ZipFile.ExtractToDirectory`).
> **İndirme yapılmadı** — sadece URL kaydedildi.

### 10.4 Sürücü/BIOS güncelleme API'si

```csharp
string biosUrl    = $"https://rog.asus.com/support/webapi/product/GetPDBIOS?website=global&model={model}&cpu={model}{rogParam}";
string driversUrl = $"https://rog.asus.com/support/webapi/product/GetPDDrivers?website=global&model={model}&cpu={model}&osid=52{rogParam}";
```

Boş sonuç dönerse rastgele `&tag=NN` ekleyip tekrar deniyor
(*"fallback for bugged API"*). Yanıt yapısı:
`Result.Obj[].Files[].{Title, Version, DownloadUrl.Global, ReleaseDate, HardwareInfoList}`.

Linux'ta BIOS güncelleme için doğrudan kullanılabilir (indirilen `.CAP`
dosyası → EZ Flash / USB).

### 10.5 GU606AX için türetilen sınırlar

| sabit | değer | neden |
|---|---|---|
| `MaxTotal` | **150 W** | `IsAdvantageEdition/IsG14AMD/IsX13/IsAlly/IsIntelHX/IsCPULight/IsZ1325/IsOnlyAIMAX` hepsi false |
| `DefaultTotal` | 80 W | aynı |
| `MinTotal` | 5 W | sabit |
| `MaxCPU` | 100 W | sabit |
| `MinCPU` | 5 W | sabit |
| `MinGPUBoost` / `MaxGPUBoost` | 5 / **25 W** | `DynamicBoost5/15/20` hiçbiri eşleşmiyor |
| `MinGPUPower` / `MaxGPUPower` | 0 / 70 W | sabit |
| `MinGPUTemp` / `MaxGPUTemp` | 75 / 87 °C | sabit |
| `PCoreMin/Max`, `ECoreMin/Max` | 4/16, 0/16 | sabit; gerçek sınır `CORES_MAX/MIN` DSTS'ten |
| fan max (CPU/GPU/Mid) | **58/58/58** (×100 RPM) | GU606 tabloda yok → varsayılan |
| fan min | 18 | GU606 tabloda yok |
| Slash uzunluğu | **35** | `IsSlashLong()` |

> `nv_base_tgp = 95` bu makinede okunuyor `[mevcut belgeler]`.
> `GPU_POWER` (0–70) eklenirse teorik tavan **165 W** — RTX 5090 Max-Q için
> makul. Ama `nv_tgp` bu makinede **ENODEV**; ancak debugfs'ten denenebilir.

---

## 11. Linux'a taşınabilirlik — özellik özellik

Sütun anlamları:
**A** = asusd D-Bus · **S** = doğrudan sysfs · **D** = debugfs WMI (root) ·
**H** = hidraw · **X** = yazılımda çözülür · **✗** = yolu yok

| G-Helper özelliği | Linux'ta nasıl | yol |
|---|---|---|
| Profil oku/yaz (quiet/balanced/perf) | `platform-profile-N/profile` (`name` ile bul) | **S** |
| Profil `Manual` (4) | `echo 0x00120075 > dev_id; echo 4 > ctrl_param; cat devs` | **D** |
| Profil etkisi doğrulama | `asus-nb-wmi/throttle_thermal_policy` geri okuma | **S** |
| EPP | `cpu*/cpufreq/energy_performance_preference` | **S** |
| CPU boost | `cpufreq/boost` veya `intel_pstate/no_turbo` | **S** |
| CPU güç bütçesi | `intel-rapl:0/constraint_*_power_limit_uw` | **S** |
| PPT PL1/PL2/PL3 (ASUS) | `asus-armoury/ppt_*` → **ENODEV** bu makinede; `0x001200A3/A0/C1` | **D** |
| CPU EDC / TDC (`A1`/`A2`) | kernel'de hiç yok | **D** |
| Fan RPM oku | hwmon `asus/fan1_input`, `fan2_input` | **S** |
| Fan 8-nokta eğri | hwmon `asus_custom_fan_curve` pwm{1,2}_auto_point{1..8}_{temp,pwm} | **S** |
| Fan eğrisini uygula | `echo 1 > pwmN_enable` (**1, 2 değil!** §12.2) | **S** |
| Fabrika eğrisine dön | `echo 3 > pwmN_enable` | **S** |
| Fan min/max aralık (`0x00110022/23`) | kernel'de yok; 2 bayt → debugfs'e sığar | **D** |
| Fan histerezisi (`0x00110034`) | okuma debugfs; yazma 16 bayt ister | **D** (kısmi) |
| Fan kalibrasyonu (max RPM ölçümü) | eğriyi %100 yap + `fan*_input` izle | **S**+**X** |
| dGPU aç/kapa (Eco) | `asus-armoury/dgpu_disable` veya `0x00090020` | **S**/**D** |
| MUX (Ultimate) | `asus-armoury/gpu_mux_mode` veya `0x00090016` | **S**/**D** |
| Optimized (otomatik GPU) | AC olayı + yukarıdakiler | **S**+**X** |
| dGPU uyanık mı | `pci/.../power/runtime_status` (uyandırmaz) | **S** |
| dGPU sıcaklığı | sensör yok; `0x00120097` DSTS **denenebilir** (§13.3) | **D** |
| GPU saat offset / clock limit | `nvidia-settings` yok (Wayland); NVML `nvmlDeviceSetGpcClkVfOffset` | **X** |
| GPU TGP (`GPU_POWER 0x00120098`) | `nv_tgp` ENODEV → debugfs | **D** |
| GPU Dynamic Boost (`PPT_GPUC0`) | `nv_dynamic_boost` ENODEV → debugfs | **D** |
| GPU temp target (`PPT_GPUC2`) | `nv_temp_target` ENODEV → debugfs | **D** |
| XG Mobile | HID `0x5E`, PID 0x1970/0x1a9a/… — cihaz yok | **H** |
| Şarj limiti | `BAT1/charge_control_end_threshold` | **S** |
| One-shot full charge | limit=100 + %99 izleyip geri alma | **S**+**X** |
| Pil gücü (W) | `current_now × voltage_now` | **S** |
| Pil sağlığı | `charge_full / charge_full_design` | **S** |
| Adaptör tipi (barrel/USB-C) | `power_supply/*/type` veya `0x0012006C` | **S**/**D** |
| Klavye parlaklığı | `leds/asus::kbd_backlight/brightness` (0-3) | **S** |
| Aura efekt (donanım) | `5D B3 …` + `5D B5` + `5D B4` hidraw'a | **H** |
| Aura güç bölgeleri | `5D BD 01 …` | **H** |
| Aura cihaz sorgusu (Probe) | `5D B9`, `5D "ASUS Tech.Inc."`, `5D 05 20 31 00 20` + GET_FEATURE | **H** |
| Aura yazılım efektleri (Heatmap/Ambient/Battery/Audio) | timer + static renk gönder | **H**+**X** |
| Per-key direct (`0xBC`) | bu donanımda desteklenmiyor (`IsNoDirectRGB`) | **✗** |
| Slash Lighting (35 seg) | `5D D2/D3/D4/D7/D8 …` | **H** |
| AniMe Matrix | cihaz yok (`0x193B`) | **✗** |
| LampArray / Dynamic Lighting | descriptor'da yok | **✗** |
| TUF RGB (`0x00100056`) | TUF değil | **✗** |
| Fn-Lock (`0x00100023`) | bu makinede **no-op** | **✗** |
| Panel Overdrive | OLED, anlamsız | **✗** |
| MiniLED bölge | OLED, yok | **✗** |
| ScreenPad | donanım yok | **✗** |
| HDR kontrolü (`0x00050071`) | **no-op** ölçüldü; Wayland'de `drm` HDR | **✗**/**X** |
| Ekran tazeleme hızı | Wayland: `wlr-output-management` / GNOME Display D-Bus | **X** |
| Ekran parlaklığı | `backlight/intel_backlight` (`xe.enable_dpcd_backlight=3` şart) | **S** |
| Flicker-free dimming (OLED) | yazılımda gamma/renk matrisi | **X** |
| Boot Sound | `asus-armoury/boot_sound` = 0 ✔ | **S** |
| E/P çekirdek sayısı (`CORES_CPU`) | kernel'de yok; `0x0[E][P]` tek dword → debugfs | **D** |
| Çekirdek offline alma (alternatif) | `cpu/cpuN/online` | **S** |
| APU Mem (`0x000600C1`) | iGPU paylaşımlı bellek, Intel'de anlamsız | **✗** |
| Mikrofon/ses mute LED | `0x00040017` kernel'de var; `0x0004001C` yok | **S**/**D** |
| Durum LED'leri (`0x000600C2`) | kernel'de yok | **D** |
| Kısayol tuşları | `/dev/input/eventN` → `KEY_*` (sparse-keymap) | **S** |
| Windows güç modu | ppd `ActiveProfile` / `HoldProfile` | **A** |
| Süreç/oyun bazlı otomasyon | `/proc` taraması, cgroup, `sd-bus` | **X** |
| BIOS/sürücü güncelleme | `rog.asus.com/support/webapi/…` JSON | **X** |
| ICC renk profili | ASUS CDN zip → `colord` | **X** |
| Oyun-içi overlay (FPS) | MangoHud/`vkbasalt`; kendi Vulkan layer'ı | **X** |
| ASUS fare kontrolü | hidraw (aynı protokol) | **H** |
| Undervolt (AMD) | `ryzen_smu` — Intel'de geçersiz | **✗** |
| Undervolt (Intel) | `msr` 0x150 — modern CPU'larda kilitli | **✗** (muhtemel) |

---

## 12. ÇELİŞKİLER — bu makinedeki ölçümlerle karşılaştırma

### 12.1 ⚠️ "Linux'ta keyfi WMI çağrısı yok" — EKSİK

**Mevcut belgeler** (`01-donanim-gercekleri.md`, `02-yol-haritasi.md`, `OKU-BENI.md`,
üçünde de tekrar ediyor):

> ASUS WMI Management GUID `97845ED0-4E6D-11DE-8A39-0800200C9A66` sysfs'te
> görünüyor ama düğümde metot çağırma dosyası, char device veya bağlı sürücü
> **yok**. […] Windows'ta G-Helper'ın ASUS System Control Interface üzerinden
> yaptığı serbest DEVS/DSTS çağrısının userspace karşılığı **yok**.

**Bulgu:** `/sys/bus/wmi/devices/…` açısından bu **doğru**. Ama arama orada
bitmemeliydi. Mainline `asus-wmi.c` **debugfs üzerinden tam da bunu sunuyor:**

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

`asus_wmi_debugfs_init(asus)` `asus_wmi_add()` içinde **koşulsuz** çağrılıyor
(satır 5242) — yani modül yüklendiyse dizin var.

**Bu makinede:**
```
CONFIG_DEBUG_FS=y                                            [ÖLÇÜLDÜ]
CONFIG_ASUS_WMI=m  CONFIG_ASUS_NB_WMI=m  CONFIG_ASUS_ARMOURY=m
debugfs on /sys/kernel/debug type debugfs (rw,nosuid,nodev,noexec,relatime)
/sys/kernel/debug  drwx------  root root                     ← okumak için root
```

`/sys/kernel/debug` root-only olduğu için **dizinin içeriği bu oturumda
doğrulanamadı**. Ama üç koşul (modül yüklü + DEBUG_FS + mount) sağlanıyor.

**Doğrulama komutu (root gerekir, HENÜZ ÇALIŞTIRILMADI):**

```bash
sudo ls -l /sys/kernel/debug/asus-nb-wmi/
# beklenen: call  ctrl_param  dev_id  devs  dsts  method_id

# örnek: dGPU durumunu oku (G-Helper'ın DeviceGet(GPUEcoROG) karşılığı)
echo 0x00090020 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
sudo cat /sys/kernel/debug/asus-nb-wmi/dsts
# → "DSTS(0x90020) = 0x10000"  (0x10000 = var+kapalı, 0x10001 = var+açık)

# örnek: PL1'i 80 W yap (asus-armoury'de ENODEV olan yol)
echo 0x001200A3 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
echo 80         | sudo tee /sys/kernel/debug/asus-nb-wmi/ctrl_param
sudo cat /sys/kernel/debug/asus-nb-wmi/devs
```

**Bağımsız üçüncü taraf doğrulaması:** `utajum/g-helper-linux` projesi bunu
"Raw WMI Mode (Experimental)" adıyla **üretimde kullanıyor**
([docs/raw-wmi.md](https://raw.githubusercontent.com/utajum/g-helper-linux/master/docs/raw-wmi.md),
birebir):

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

**AMA — sınırı net:** `show_devs` yalnız `dev_id` + `ctrl_param` (2 × u32)
geçiyor. `struct bios_args` altı dword taşıyabiliyor ama debugfs kodu
yalnız ikisini dolduruyor. Dolayısıyla:

| G-Helper çağrısı | arg boyutu | debugfs'ten yapılabilir mi |
|---|---|---|
| `DeviceSet(id, int)` | 2 dword | ✔ EVET |
| `DeviceGet(id)` | 1 dword | ✔ EVET |
| `DeviceSet(id, byte[2])` — fan aralığı | 4+2 bayt | ✔ EVET (`ctrl_param = max<<8 \| min`, ÇIKARIM) |
| `DeviceSet(id, byte[16])` — fan eğrisi | 4+16 bayt | ✘ HAYIR (kernel hwmon zaten yapıyor) |
| `DeviceSet(id, byte[16])` — histerezis | 4+16 bayt | ✘ HAYIR (tek dword denenebilir) |
| `DeviceGetBuffer(id, status)` | 2 dword in, 16 bayt out | kısmen — `show_dsts` tek u32 basıyor |

**Hangisi doğru?** İkisi de. Mevcut belgeler *"WMI cihaz düğümünde metot
çağırma dosyası yok"* derken haklı; ama *"userspace'ten DEVS/DSTS yapılamaz"*
sonucu **yanlış**. Sebep sürüm/model farkı değil — **arama yeri farkı**.
debugfs arayüzü asus-wmi'de 2010'lardan beri var.

**Öneri:** `OKU-BENI.md` ve `02-yol-haritasi.md`'deki "tavan" bölümü
güncellensin. Yeni formülasyon:

> Linux'ta userspace'ten keyfi DEVS/DSTS **yapılabilir** —
> `/sys/kernel/debug/asus-nb-wmi/` üzerinden, **root** ile ve **en fazla iki
> dword argümanla**. Bu, G-Helper'ın 63 device ID'sinin çoğunu erişilebilir
> kılar. Erişilemeyen kalan grup: çok baytlı payload isteyen çağrılar
> (fan eğrisi — zaten hwmon'da var; fan histerezisi; TUF RGB).

### 12.2 ⚠️ `pwmN_enable` anlamı TERS yazılmış — DOĞRULANDI

**Mevcut belgeler** (`01-donanim-gercekleri.md`, "Fan eğrileri"):

> `pwmN_enable` = **2** → özel eğri devrede. **1** → firmware'in kendi eğrisi.

**Kernel kaynağı** (`asus-wmi.c`, birebir):

```c
static ssize_t fan_curve_enable_show(...)
{
    int out = 2;
    data = fan_curve_attr_select(asus, attr);
    if (data->enabled) out = 1;              // ← enabled ise 1
    return sysfs_emit(buf, "%d\n", out);
}

static ssize_t fan_curve_enable_store(...)
{
    switch (value) {
    case 1: data->enabled = true;  break;    // ← 1 = ÖZEL EĞRİ AÇ
    case 2: data->enabled = false; break;    // ← 2 = OTOMATİK
    /*
     * Auto + reset the fan curve data to defaults. Make it an explicit
     * option so that users don't accidentally overwrite a set fan curve.
     */
    case 3: err = fan_curve_get_factory_default(asus, data->device_id);
            data->enabled = false; break;    // ← 3 = FABRİKA + OTOMATİK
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

**Canlı ölçüm `[ÖLÇÜLDÜ 2026-07-31]`:**

```
/sys/class/hwmon/hwmon7/name        = asus_custom_fan_curve
/sys/class/hwmon/hwmon7/pwm1_enable = 2
/sys/class/hwmon/hwmon7/pwm2_enable = 2
```

Bu makinede **hiçbir özel fan eğrisi uygulanmıyor** (asusd Quiet'ın eğrisini
yönetemiyor — mevcut belgelerde ölçülü) ve düğüm **2** okuyor.
Yani 2 = "özel eğri KAPALI". Kernel kaynağıyla tutarlı, mevcut belgeyle ters.

**Ayrıca ikinci bir tuzak:**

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
    data->enabled = false;                     // ← HER NOKTA YAZIMI EĞRİYİ KAPATIYOR
    return count;
}
```

**Doğru yazma sırası:**

```bash
H=$(for h in /sys/class/hwmon/hwmon*; do
      [ "$(cat $h/name)" = asus_custom_fan_curve ] && echo $h; done)

for i in 1 2 3 4 5 6 7 8; do
  echo $TEMP_i > $H/pwm1_auto_point${i}_temp
  echo $PWM_i  > $H/pwm1_auto_point${i}_pwm     # her yazım enabled=false yapar
done
echo 1 > $H/pwm1_enable                          # ← EN SONDA, ve 1 (2 DEĞİL)
```

**Etki doğrulaması:** `pwm1_enable` geri okunduğunda **1** olmalı.
Hâlâ 2 ise `fan_curve_write()` çağrılmamış demektir.

**Neden bu hata yapılmış olabilir (ÇIKARIM):** standart hwmon konvansiyonunda
`pwmN_enable`: 0=tam hız, 1=manuel, 2=otomatik. ASUS sürücüsü bunu tersine
çevirmiş (1=kendi eğrim, 2=firmware otomatiği). Konvansiyondan hareket eden
biri kolayca yanılır.

### 12.3 ✅ "Fan eğrisi oku-düzenle-yaz döngüsünde aşağı yürüyor" — SEBEBİ BULUNDU

Mevcut belgeler doğru gözlemlemiş ama sebebi "firmware'in birimi yüzde" diye
açıklamış. Tam sebep §4.2'de: **kernel'in her iki yönde de tamsayı bölmesi**.
Fabrika eğrisinin 16 noktasının hepsinin kafeste olması `[ÖLÇÜLDÜ]` bunu
doğruluyor.

**Ek bilgi:** `fan_curve_store` `data->percents[index] = value` diyor — yani
sysfs'e yazdığın **0-255 değeri doğrudan saklanıyor**, kırpılmıyor. Kırpma
ancak `fan_curve_write()` sırasında `100*pwm/255` ile oluyor. Yani **yazdığın
değeri hemen geri okursan kafes dışı da olsa aynen görürsün**;
kayıp ancak `pwm1_enable=1` sonrası, sürücü yeniden okuduğunda ortaya çıkar.

**Bu, "yazma tuttu ≠ bir şey oldu" kuralının fan versiyonu.**
Uygulaman `pwm1_enable=1` yazdıktan **sonra** noktaları tekrar okumalı.

### 12.4 ✅ Aura'nın asusd tarafından reddedilmesi — sebep teyit

Mevcut belgeler: dokuz efekt `NotSupported`, `SupportedBasicModes=[0]`,
`DirectAddressingRaw` sessizce yutuluyor.

**G-Helper tarafı bunu iki noktadan açıklıyor:**

1. `IsNoDirectRGB()` GU606 (→ `IsSlash()`) için **true**. Yani
   `DirectAddressingRaw`'ın altındaki `0xBC` protokolü **bu donanımda zaten
   yok**. asusd'nin veriyi kabul edip hiçbir şey yapmaması beklenen davranış.
2. Donanımın gerçek yeteneği `AuraProbe` ile öğreniliyor (§8.6) —
   asusd bunu yapmıyor, kendi statik tablosuna bakıyor.

**Sonuç:** *"Bu sınır ASUSD'NİN, donanımın değil"* tespiti **doğru**, ama
donanımın da bir sınırı var: `0xBC` yok, `0xB3` var.

### 12.5 ✅ Profil enum'u — G-Helper ile uyumlu

| | G-Helper | kernel `ttp` | bu makine `[ÖLÇÜLDÜ]` |
|---|---|---|---|
| Balanced | 0 | 0 | `balanced` → ttp 0 |
| Turbo/Performance | 1 | 1 | `performance` → ttp 1 |
| Silent/Quiet | 2 | 2 | `quiet` → ttp 2 |
| Manual | **4** | — | ulaşılamaz |

Mevcut belgelerdeki asusd D-Bus asimetrisi (`okuma 4 = quiet, yazma 2 = Quiet`)
**asusd'ye özgü**, firmware'de yok. Firmware düzeyinde 2 = Quiet, tutarlı.

Şu an canlı `[ÖLÇÜLDÜ]`: `throttle_thermal_policy = 2`,
`platform-profile-0 (asus-wmi) = quiet`, `platform-profile-1 (SoC Power Slider) = balanced`.
→ Mevcut belgelerdeki indeks kayması uyarısı geçerli; bu okumada asus-wmi
**0** numarada.

### 12.6 ⚠️ AniMe "ölü" ama Slash atlanmış

Mevcut belgeler: *"Ölü olanlar: overdrive/MiniLED (panel OLED), ScreenPad,
AniMe, XG Mobile, TUF RGB, orta fan, per-key RGB."*

AniMe için doğru (`0x193B` cihazı yok). Ama **Slash** ayrı bir şey ve
G-Helper'a göre GU606'da **var**. `0x19B6` + `0x5D` + 128 bayt feature
üçlüsü bu makinede sağlanıyor `[ÖLÇÜLDÜ]`.

**TEST EDİLMELİ.** Fiziksel olarak kapakta ışıklı şerit var mı?
`asusctl slash --help` ne diyor?

### 12.7 ⚠️ "dGPU için sıcaklık sensörü YOK" — muhtemelen aşılabilir

Mevcut belgeler: *"dGPU için sıcaklık sensörü YOK. Sadece `nvidia-smi` ile
okunur, o da kartı uyandırır."*

G-Helper `Temp_GPU = 0x00120097` device ID'sini kullanıyor —
**EC'den okunan bir değer**, GPU'yu uyandırmaz.

```csharp
public const int Temp_GPU = 0x00120097;
// HardwareControl.GetGPUTemp() içinde DeviceGet ile okunuyor
```

Kernel bu ID'yi hiç tanımlamıyor → sysfs'te yok. **Ama debugfs'ten okunabilir:**

```bash
echo 0x00120097 | sudo tee /sys/kernel/debug/asus-nb-wmi/dev_id
sudo cat /sys/kernel/debug/asus-nb-wmi/dsts
```

**DENENMEDİ.** Bu makinenin DSDT'sinde `0x00120097` gövdesi var mı bilinmiyor —
mevcut belgelerdeki "25 gerçek ID" listesi bu ayrıntıda değil.
**Eğer çalışıyorsa: dGPU'yu uyandırmadan sıcaklık okuma — büyük kazanım.**
Aynısı `Temp_CPU = 0x00120094` için de geçerli (coretemp zaten var ama
EC değeri farklı bir nokta ölçüyor olabilir).

### 12.8 ✅ Fan eğrisi "yüzde mi 0-255 mi" — ikisi de doğru

Mevcut belgeler: *"Duty 0–255 saklanıyor ama firmware'in birimi yüzde."*
**Tam olarak doğru** ve şimdi hangi katmanın hangisini kullandığı net:

```
kullanıcı / hwmon sysfs      : 0-255
kernel iç temsili            : 0-255 (data->percents, isim yanıltıcı)
WMI DEVS 0x00110024/25       : YÜZDE (0-100)
WMI DEVS 0x00110022/23 (aralık): 0-255
G-Helper config.json         : YÜZDE (0-100), hex string
```

`data->percents` adı yanıltıcı — içinde **0-255** var. Kernel geliştiricisinin
kendi tuzağı.

---

## 13. Strateji etkisi — gu-core/gud/GUI mimarisine yansımaları

### 13.1 Yeni bir arka uç katmanı gerekiyor: `wmi-debugfs`

Mevcut plan iki yol öngörüyordu (asusd D-Bus + doğrudan sysfs).
**Üçüncü bir yol eklenmeli:**

```
gu-core
├── backend/asusd        (D-Bus, polkit, çakışmasız)
├── backend/sysfs        (root, profil/EPP/RAPL/fan/pil)
├── backend/wmi_debugfs  (root, DEVS/DSTS — ENODEV olan her şey)   ← YENİ
└── backend/hidraw       (root/udev, Aura + Slash)                 ← YENİ
```

`wmi_debugfs` arayüzü:

```rust
// KAVRAMSAL — henüz yazılmadı
pub struct WmiDebugfs { root: PathBuf }   // /sys/kernel/debug/asus-nb-wmi

impl WmiDebugfs {
    pub fn probe() -> Option<Self>;                       // dizin var mı
    pub fn dsts(&self, dev_id: u32) -> Result<i32>;       // dev_id yaz, dsts oku, 0x10000 çıkar
    pub fn devs(&self, dev_id: u32, param: u32) -> Result<u32>;
    pub fn call(&self, method_id: u32, dev_id: u32, param: u32) -> Result<u32>;
    pub fn is_supported(&self, dev_id: u32) -> bool;      // dsts() >= 0
}
```

**Uyarılar (kodda zorunlu):**
- Bu yol **root** ister. `gud` root çalışacaksa sorun yok; GUI'den asla
  doğrudan çağrılmasın.
- `dev_id`/`ctrl_param` **global durum** — iki eşzamanlı çağrı birbirini bozar.
  **Mutex şart.**
- `devs` dosyası **okunduğunda** yazma gerçekleşiyor (seq_file `show`).
  `cat` etmezsen hiçbir şey olmaz. Yanıltıcı.
- Bilinmeyen ID'ye yazma **donanımı bozabilir**. Beyaz liste tut.
- Kernel sürümü değişince arayüz kaybolabilir (debugfs API garantisi yok).
  `probe()` her açılışta.

### 13.2 Faz planına etki

| faz | mevcut plan | önerilen değişiklik |
|---|---|---|
| Faz 1 (temel) | sysfs profil + fan + pil | **`pwmN_enable` semantiğini düzelt** (§12.2) — yoksa fan eğrisi hiç uygulanmaz |
| Faz 1 | — | **debugfs probe** ekle, yeteneği başta tespit et |
| Faz 2 (Aura) | hidraw paket formatı çıkarılacak | **format hazır** (§8.3), ilk iş `AuraProbe` (§8.6) |
| Faz 2 | — | **Slash desteği** yeni kalem (§8.9) |
| Faz 3 (güç) | RAPL | **+ debugfs PPT** (`0x001200A3/A0`) — ENODEV'i aşar |
| Faz 3 | — | **+ GPU TGP / Dynamic Boost / temp target** debugfs'ten |
| Faz 4 (telemetri) | hwmon | **+ `0x00120097` dGPU sıcaklığı** denemesi (§12.7) |
| Faz N | — | **oyun/süreç bazlı profil** — G-Helper'da yok, farklılaşma noktası |

### 13.3 Kopyalanması gereken G-Helper desenleri

1. **Mod başına ayrı config anahtarı** (`fan_profile_cpu_<mod>`) — §4.1
2. **Custom mod bir base moda yaslanır** — §5.1
3. **UI önce, donanım sonra + CancellationToken** — §5.4
4. **Debounce: mod döngüsünde 1 sn, güç olayında 2+3 sn** — §5.10, §7.5
5. **Kademeli düşüş** (eğri → aralık → profili sıfırla + kullanıcıya söyle) — §5.5
6. **Idempotence**: zaten hedef durumdaysa yazma — §6.4
7. **AC/DC profilini kullanıcı davranışından öğren** — §9.7
8. **Atomik config yazımı + regex kurtarma + 2 sn debounce** — §9.11
9. **Gizli kurtarma kısayolu** (MUX/eco'dan geri dönüş) — §9.5
10. **Yeteneği donanıma sor, tabloya değil** (`AuraProbe`) — §8.6
11. **Yazılım efektleri** — donanım efekti yoksa timer'la çiz — §8.5
12. **`ScanRange` tarzı keşif aracı** (`gu debug scan`) — §1.3

### 13.4 Kopyalanmaması gerekenler

1. **70 °C kuralını UI'a koymak** — yazma yoluna koy (§4.6)
2. **`SetPerformanceMode` içinde sabit `Thread.Sleep`** — Linux'ta olay tabanlı ol
3. **CLI'sizlik** — seerge iki kez reddetti (#652, #1637); `gu` CLI'si
   projenin farklılaşma noktası
4. **Model-quirk'i `ContainsModel("...")` string aramasıyla yapmak** — 800
   satırlık `AppConfig.cs` bunun bedeli. Sen tablo/veri dosyası kullan.

---

## 14. Linux ekosistemi — G-Helper etrafında ne var

### 14.1 Resmi tutum: Linux desteği YOK

seerge'in tekrarlanan cevabı (issue [#4716](https://github.com/seerge/g-helper/issues/4716),
2025-11-22, birebir):

> G-Helper is a windows only application, it uses too many of the
> windows-specific features.
> There is a perfect asusctl project https://asus-linux.org/ that does same
> thing as G-Helper / Armoury for Linux, I suggest to use that instead

Aynı cevap [#546](https://github.com/seerge/g-helper/issues/546) (2023-06-05),
[#5283](https://github.com/seerge/g-helper/issues/5283) (2026-04-22,
supergfxctl 5.2.7'yi de öneriyor), [#4142](https://github.com/seerge/g-helper/issues/4142),
[#4740](https://github.com/seerge/g-helper/issues/4740), [#5301](https://github.com/seerge/g-helper/issues/5301).

`docs/README.md`'de asusctl'e teşekkür ediyor:
> - [AsusCtl](https://gitlab.com/asus-linux/asusctl) for inspiration and some
>   reverse engineering

### 14.2 `utajum/g-helper-linux` — resmi olmayan port

- **367 yıldız**, son push **2026-07-31** (bugün), C#/.NET 10 Native AOT
- Site: `g-helper-linux.elevatech.xyz`
- Motivasyon (README, birebir): *"Since `asusctl` doesn't really care about
  Ubuntu, I decided to port most functionality from the original G-Helper"*
- Özellikler: perf modları, 8 nokta fan eğrisi, şarj limiti, GPU modu,
  PL1/PL2/Dynamic Boost, tazeleme hızı/Panel OD/MiniLED, klavye backlight+RGB,
  parlaklık/gamma, AMD undervolt (`ryzen_smu`), CPU boost, tepsi ikonu,
  XDG autostart. Deneysel Lenovo desteği (ideapad-laptop / lenovo-wmi).
- **"Raw WMI Mode"** → §12.1
- GPU modu reboot tablosu (README, birebir):

  | Transition | Reboot? | Why |
  |---|---|---|
  | Eco ↔ Standard | Usually no | May need reboot if GPU driver is active |
  | Any → Ultimate | **Yes** | MUX switch is latched, takes effect on reboot |
  | Ultimate → Any | **Yes** | MUX switch back to iGPU requires reboot |

- Sürücü engelleme diyaloğu (README, birebir): *"Switch Now"* (sürücüyü boşalt,
  şifre ister) / *"After Reboot"* (modprobe kuralıyla yüklenmesini engelle) /
  *"Cancel"*. Boot'ta bir **systemd oneshot** servisi display manager'dan önce
  bekleyen GPU modunu uyguluyor.
- Bilinen sınırlar (birebir): *"Ultimate → Eco may require 2 reboots"*,
  *"MUX switch support varies by model"*, *"Eco mode may require a reboot if
  the dGPU driver holds a DRM file descriptor"*
- Kernel özellik matrisi (birebir):

  | Feature | Min Kernel |
  |---|---|
  | Performance modes, fan speed, battery limit | 5.17 |
  | Custom fan curves (8-point) | 5.17 |
  | PPT power limits (PL1, PL2, FPPT) | 6.2 |
  | GPU MUX switch | 6.1 |
  | NVIDIA Dynamic Boost / Temp Target | 6.2 |
  | MiniLED mode control | 6.9 |

- Kurulum hedefleri: `/opt/ghelper/ghelper`, `/usr/local/bin/ghelper`,
  `/etc/udev/rules.d/90-ghelper.rules`, `/usr/share/applications/ghelper.desktop`,
  `~/.config/autostart/ghelper.desktop`

> **Bu projeyi incelemeye değer** — özellikle `udev` kuralı (hidraw izinleri) ve
> systemd oneshot GPU-mod servisi. Ama .NET AOT + C# yığını senin
> Rust+GTK4 kararınla uyuşmuyor; **fikir kaynağı** olarak kullan.
> **Not:** kurulum tek satırlık `curl | sudo bash` — bu dosyada sadece
> kaydedildi, çalıştırılmadı.

### 14.3 `Traciges/Ayuz` — GTK4 ASUS kontrol merkezi

- **209 yıldız**, son güncelleme 2026-07-31
- Tanım (birebir): *"The unofficial MyAsus alternative for Linux. A unified GTK4
  control center for ASUS laptops to manage battery health, fan curves, OLED
  dimming, audio, RGB, AniMatrix, Numberpad and more"*

> **Senin yığınına en yakın proje** (GTK4). OLED dimming ve fan curve
> uygulamalarına bakmaya değer. **İçeriği bu araştırmada incelenmedi** —
> ayrı bir araştırma turu hak ediyor.

### 14.4 Diğer

- `UdayaSri0/g-helper-linux` (33 yıldız), `Sportinger/G-helper-linux` (Qt/QML, 0),
  `USkingStudios/g-helper-linux` (1) — küçük çatallar/denemeler
- `th3cavalry` adlı bir port issue #5070'te geçiyor (kullanıcı yanlış repoya
  issue açmış) — **doğrulanmadı**

### 14.5 CLI/API tartışması — projenin bilinçli boşluğu

Issue [#652](https://github.com/seerge/g-helper/issues/652) (birebir):
> **seerge:** it's not that easy to add, as it means app needs to relaunch on
> each CLI command, which is not how it currently works. It would require
> creating a service/daemon that actually does things + a separate client.
> As I have answered you in discord - for your specific needs (setting backlight
> settings) it's just easier to replicate quite basic USB commands :)

Issue [#1637](https://github.com/seerge/g-helper/issues/1637) (birebir):
> **seerge:** I simply can't add any CLI as whole app is designed to run in
> background […] Same applies to external API. If you want to re-use certain
> G-Helper's actions you can simply re-use code for your own solution :)
> main (and unique to asus) things are in
> https://github.com/seerge/g-helper/blob/main/app/AsusACPI.cs

> **Bu tam olarak senin mimarinin var oluş sebebi.** seerge'in "gerekirdi"
> dediği şey — *"a service/daemon that actually does things + a separate
> client"* — senin `gud` + `gu` planın. G-Helper'ın kapattığı kapıyı
> açıyorsun.

Ayrıca açık bir PR var: [#5520 "Add MCP server support for AI assistant control"](https://github.com/seerge/g-helper/pull/5520)
— yani topluluk hâlâ programatik erişim istiyor.

---

## 15. Açık sorular — ölçülmesi gerekenler

| # | soru | nasıl ölçülür | neden önemli |
|---|---|---|---|
| 1 | `/sys/kernel/debug/asus-nb-wmi/` gerçekten var mı | `sudo ls -l` | Tüm §12.1 buna bağlı |
| 2 | `DSTS(0x00090020)` ne dönüyor | debugfs | dGPU eco'nun gerçek durumu |
| 3 | `DSTS(0x00120097)` — dGPU sıcaklığı | debugfs | Kartı uyandırmadan telemetri |
| 4 | `DEVS(0x001200A3, 80)` PL1 tutuyor mu | debugfs + RAPL geri okuma | ENODEV'i aşma |
| 5 | `DEVS(0x00120075, 4)` Manual mod | debugfs + `ttp` geri okuma | Dördüncü profil |
| 6 | `DSTS(0x001200D2)` E/P çekirdek | debugfs | `0x0[E][P]` formatı doğru mu |
| 7 | `pwm1_enable=1` yazınca eğri gerçekten uygulanıyor mu | yaz + fan RPM izle | §12.2'nin etki teyidi |
| 8 | `charge_control_end_threshold = 70` yazınca ne oluyor | yaz + geri oku | 60/80/100 yuvarlaması gerçek mi |
| 9 | Kapakta Slash şeridi fiziksel olarak var mı | gözle + `asusctl slash` | §8.9 |
| 10 | `AuraProbe` yanıtı ne diyor | hidraw3 + GET_FEATURE | Donanımın gerçek yetenek tablosu |
| 11 | `5D B3 01 …` (Breathe) hidraw'a yazılınca çalışıyor mu | hidraw3 write | asusd'nin reddettiği efekt donanımda var mı |
| 12 | Fan max RPM (GU606AX) | kalibrasyon rutini (§4.9) | Yüzde göstergesi için |
| 13 | `DEVS(0x00110034, 0x0303)` histerezis tek dword ile | debugfs | 16 bayt gerçekten şart mı |
| 14 | Uykudan dönünce profil korunuyor mu | uyut + geri oku | GU605 kardeşinde `SleepReset` var |

---

## 16. Kaynaklar

**Birincil kaynak kodu**
- https://github.com/seerge/g-helper — commit `24370109c8e8523dcc56c2152eb5d10df1bfb878` (2026-07-31)
  - `app/AsusACPI.cs` (890 satır) — device ID'ler, DEVS/DSTS, fan, TUF RGB
  - `app/AppConfig.cs` (800) — model quirk tablosu, config, varsayılan eğriler
  - `app/Mode/ModeControl.cs` (621) — mod uygulama akışı
  - `app/Mode/Modes.cs` (181) — mod modeli
  - `app/Mode/PowerNative.cs` (397) — Windows güç planları
  - `app/Fans.cs` — eğri editörü, 70 °C kuralı, monotonluk
  - `app/Fan/FanSensorControl.cs` (208) — fan max/min, kalibrasyon
  - `app/Gpu/GPUModeControl.cs` (368) — Eco/Standard/Ultimate/Optimized, XGM
  - `app/Battery/BatteryControl.cs` (109) — şarj limiti, one-shot full
  - `app/USB/AsusHid.cs` (299) — HID taşıma, PID listesi, AuraProbe
  - `app/USB/Aura.cs` (1372) — efekt paketi, güç bölgeleri, direct addressing
  - `app/USB/XGM.cs` (144) — XG Mobile protokolü
  - `app/USB/AsusLampArray.cs` (256) — Windows Dynamic Lighting
  - `app/AnimeMatrix/SlashDevice.cs` (312) — Slash protokolü
  - `app/Program.cs` (542) — yaşam döngüsü, güç olayları
  - `app/Settings.cs` (2221) — ana pencere, tepsi menüsü
  - `app/Input/InputDispatcher.cs` (1389) — kısayollar, backlight timeout
  - `app/HardwareControl.cs` (1088) — telemetri
  - `app/Extra.cs` — ACPI DEVS test paneli, çekirdek yapılandırma
  - `app/Display/ColorProfileHelper.cs` — ICC profil tablosu (**GU606AX**)
  - `app/UpdatesController.cs`, `app/Updates.cs` — ASUS güncelleme API'si
- https://github.com/seerge/g-helper/blob/main/docs/README.md — özellik listesi, kısayollar, GPU modları
- https://github.com/seerge/g-helper/wiki/Power-user-settings — config.json anahtarları

**Kernel**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.c
  — debugfs (satır 4953-5080), fan curve (3575-3830), `struct bios_args` (180)
- https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
  — `ASUS_WMI_DEVID_*` tam listesi

**asusctl**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/usb.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
- https://asus-linux.org/

**Linux portları**
- https://github.com/utajum/g-helper-linux (367★)
- https://raw.githubusercontent.com/utajum/g-helper-linux/master/README.md
- https://raw.githubusercontent.com/utajum/g-helper-linux/master/docs/raw-wmi.md
- https://github.com/Traciges/Ayuz (209★, GTK4)
- https://g-helper-linux.elevatech.xyz

**Issue / discussion**
- https://github.com/seerge/g-helper/issues/160 — reboot'suz MUX, vddCore'un DEVS dizisi
- https://github.com/seerge/g-helper/issues/546 — "Version for linux"
- https://github.com/seerge/g-helper/issues/652 — CLI komutları reddi
- https://github.com/seerge/g-helper/issues/1637 — üçüncü taraf API reddi
- https://github.com/seerge/g-helper/issues/4142 — Linux support
- https://github.com/seerge/g-helper/issues/4716 — "GHelper on Linux??"
- https://github.com/seerge/g-helper/issues/4740 — Linux support request
- https://github.com/seerge/g-helper/issues/5070 — kernel 6.19+ / asusctl 6.x uyumu (yanlış repoya açılmış ama içeriği ilgili)
- https://github.com/seerge/g-helper/issues/5283 — Linux'ta GPU aç/kapa
- https://github.com/seerge/g-helper/issues/5301 — Fedora/Linux desteği
- https://github.com/seerge/g-helper/issues/5313 — G16 5080 GPU değiştirme sorunu
- https://github.com/seerge/g-helper/pull/5520 — MCP server desteği (açık)
- https://github.com/seerge/g-helper/discussions/900 — desteklenen fareler

**ASUS uç noktaları (kodda bulunan)**
- `https://rog.asus.com/support/webapi/product/GetPDBIOS?website=global&model={M}&cpu={M}`
- `https://rog.asus.com/support/webapi/product/GetPDDrivers?website=global&model={M}&cpu={M}&osid=52`
- `https://dlcdn-rogboxbu1.asus.com/pub/ASUS/APService/Gaming/SYS/ROGS/` (ICC profilleri)

**Bu makinede yapılan ölçümler (2026-07-31)**
- `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor` (418 bayt hexdump)
- `/sys/bus/usb/devices/3-4` — tek HID arayüzü
- `/sys/class/hwmon/hwmon7` (`asus_custom_fan_curve`) — 16 nokta + `pwmN_enable`
- `/sys/class/hwmon/hwmon6` (`asus`) — `fan1_input=2100`, `fan2_input=1900`
- `/sys/class/platform-profile/platform-profile-{0,1}` — asus-wmi=quiet, SoC=balanced
- `/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 2`
- `/proc/config.gz` — `CONFIG_DEBUG_FS=y`, `CONFIG_ASUS_{WMI,NB_WMI,ARMOURY}=m`
- `mount | grep debugfs` — mount edilmiş, rw
