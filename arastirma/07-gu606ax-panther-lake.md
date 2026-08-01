# 07 — GU606AX / Panther Lake / RTX 5090 Max-Q: 2026 Linux durumu

> Araştırma tarihi: **2026-07-31**
> Makine: ASUS ROG Zephyrus G16 **GU606AX**, BIOS `GU606AX.304` (05/29/2026),
> CachyOS, kernel `7.1.5-1-cachyos`, GNOME 50.3 / mutter 50.3 / Wayland.
> Kurulu sürümler: `nvidia-open 610.43.03` · `asusctl 6.3.10` (rog-aura 6.3.9) ·
> `supergfxctl 5.2.7-2` · `power-profiles-daemon 0.30-3`.
>
> Bu dosya **arşivdir**. Ham çıktı, tablo, kaynak kodu parçaları kısaltılmadan
> konuldu. Her bölümün sonunda kaynaklar var.
>
> **Kanıt seviyeleri:** `[ÖLÇÜM]` = bu makinede bu oturumda doğrudan ölçüldü ·
> `[KAYNAK]` = upstream kod/issue/haber, URL verildi · `[ÇIKARIM]` = benim
> yorumum, doğrulanmadı.

---

## ÖZET

Bu araştırmanın **beş büyük bulgusu** var ve dördü mevcut belgelerdeki bir
varsayımı değiştiriyor.

### 1. PPT/ENODEV'in sebebi kesin olarak bulundu — ve tek satırlık bir yamayla çözülüyor

`asus-armoury` sürücüsünün `power_limits[]` DMI tablosunda **GU606 girdisi yok**.
Kernel bunu kendi günlüğüne yazıyor:

```
Tem 31 16:59:36 boogie kernel: asus_armoury: No matching power limits found for this system
```

Mainline `drivers/platform/x86/asus-armoury.h` içinde `GU605CP`, `GU605CR`,
`GU605CW`, `GU605CX`, `GU605MU`, `GU605M` **var**; `GU606*` **yok**.
`ppt_pl1_spl / ppt_pl2_sppt / ppt_pl3_fppt / nv_dynamic_boost / nv_temp_target /
nv_tgp` özniteliklerinin hepsi `ASUS_ATTR_GROUP_ROG_TUNABLE` makrosuyla
üretiliyor ve `rog_tunables == NULL` iken **ENODEV** dönüyor. `nv_base_tgp`
`ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO` olduğu için tabloya bakmıyor ve okunuyor
(=95). Belgelerdeki "ölü olan güç/termal grubu, durum okumaları çalışıyor"
gözlemi tam olarak bu ayrımdır.

**Sonuç: bu bir donanım veya firmware sınırı DEĞİL, tek bir veri tablosu
eksikliği.** 20 satırlık bir kernel yaması (aşağıda hazır şablon var) altı
ayarlanabilir kolu birden açar.

### 2. Aura'nın "tek mod" sınırı da veri dosyası eksikliği — ve **kernel yaması bile gerekmiyor**

`asusd` kendi günlüğünde bunu düpedüz söylüyor:

```
[WARN  rog_aura::aura_detection] the aura_support.ron file has no entry for
this model: GU606AX, 19b6. Using a default
```

Eşleşme bulunamayınca kod `basic_modes: vec![AuraModeNum::Static]` fallback'ine
düşüyor — `SupportedBasicModes = [0]` işte budur.
**Belgelerdeki "`/etc/asusd/asusd_user_ledmodes.ron` ARTIK YOK" tespiti
yanlıştır.** O dosya `rog-aura` içinde `ASUS_LED_MODE_USER_CONF` sabiti olarak
hâlâ var, hâlâ okunuyor, ve **sistem dosyasından ÖNCE** yükleniyor.
`/etc/asusd/aura_19b6.ron` bambaşka bir şey: çalışma-anı *durum* dosyası
(parlaklık, o anki mod). Yanlış dosya düzenlendiği için asusd üstüne yazdı.

Efektleri açmak için `hidraw`'a inmeye gerek yok — 9 satırlık bir RON dosyası
yeter.

### 3. RAPL "yazdığını zorlamıyor" gözleminin cevabı: **iki RAPL var, yanlış olanına yazılıyor**

Bu makinede iki bağımsız powercap ağacı kayıtlı: `intel-rapl:0` (MSR yolu,
`intel_rapl_msr`) ve `intel-rapl-mmio:0` (MMIO yolu, `processor_thermal_rapl`,
PCI `0000:00:04.0`). Aynı sayıları gösteriyorlar ama **zorlayan genelde MMIO
olanı.** asusctl issue #145 bunu bir ROG makinesinde birebir kanıtlamış:
`ppt_*` ve MSR RAPL hiçbir şey yapmazken MMIO RAPL'e yazınca sürdürülen güç
45 W'tan 95 W'a fırlamış.

Ayrıca Panther Lake kernel RAPL tablosunda **kendine özel bir profille** var:
`X86_MATCH_VFM(INTEL_PANTHERLAKE_L, &rapl_defaults_core_pl4_pmu)` — `msr_pl4_support = 1`
**ve** yeni `msr_pmu_support = 1`.

### 4. D3cold ölçümü mevcut belgelerle **çelişiyor** — kural şu an gereksiz görünüyor

`99-nvidia-no-d3cold.rules` **kurulu değil**, `d3cold_allowed = 1`, ve buna
rağmen:

```
0000:02:00.0 (kart)      power_state=D3cold  runtime=suspended
0000:00:06.2 (üst köprü) power_state=D3cold  runtime=suspended
runtime: aktif 465 s / askıda 3537 s   (%88 askıda)
journalctl -k | grep -c 'not ready.*after resume'  →  0
```

Üstelik bu oturumda **3 uyandırma/uyutma döngüsü elle test edildi**, üçünde de
kart D3cold'a geri döndü ve tek bir hata satırı çıkmadı. Belgelerdeki
"Hybrid'de kart uyumuyor, aktif 1341 s / askıda 10 s" ve "kural taşıyıcı,
kaldırma" tespitlerinin ikisi de bu boot'ta geçerli değil.

### 5. Dynamic Boost SBIOS tarafından kapatılıyor — ve bu bilinen, adı konmuş bir hata

```
Tem 31 16:59:37 boogie nvidia-powerd[873]:
    ERROR! Client (presumably SBIOS) has requested to disable Dynamic Boost DC controller
```

NVIDIA open-gpu-kernel-modules issue #966: `nvidia-powerd` ilgili ACPI
özelliğini **yalnız açılışta** okuyor; ASUS dizüstülerinde o özellik çalışma
anında değişiyor. Bilinen geçici çözüm: **ACPI durumu doğruyken
`nvidia-powerd`'i yeniden başlatmak.**

Ve bunun bir yan kazancı var: `nvidia-smi`/NVML bu makinede **tam GPU
telemetrisi ve ayarlanabilir bir güç limiti** veriyor — sıcaklık 49 °C,
anlık güç 22.18 W, `enforced.power.limit` 55 W, `default` 95 W, **`max` 160 W**.
Yani "dGPU için hiç sensör yok" doğru değil; **hwmon** yok, NVML var.

### Bonus: `/sys/firmware/acpi/platform_profile` artık `custom` okuyor

```
platform-profile-0 (asus-wmi)          = quiet
platform-profile-1 (SoC Power Slider)  = balanced
/sys/firmware/acpi/platform_profile    = custom      ← seçenek listesinde YOK
```

Kernel kodu (`drivers/acpi/platform_profile.c`): sağlayıcılar ayrışınca toplu
düğüm `PLATFORM_PROFILE_CUSTOM` döner ve `custom` **yazılamaz** (`-EINVAL`).
Toplu düğümden oku-değiştir-yaz yapan her kod bu değerde patlar.

---

## 0. Doğrulama ortamı — bu oturumda ölçülen ham durum

```
DMI board_name      : GU606AX
DMI product_name    : ROG Zephyrus G16 GU606AX
DMI product_family  : ROG Zephyrus G16
DMI bios_version    : GU606AX.304
DMI bios_date       : 05/29/2026
kernel              : 7.1.5-1-cachyos
```

Kernel DMI satırı:
```
DMI: ASUS ROG Zephyrus G16 GU606AX/GU606AX, BIOS GU606AX.304 05/29/2026
```

ACPI tabloları (SSDT adları platformu ele veriyor):
```
SSDT  _ASUS_ Ther_Rvp   00001000 INTL 20210930
SSDT  _ASUS_ PtlUHRvp   00001000 INTL 20210930    ← "Ptl" = Panther Lake, "UH" = UH segmenti
SSDT  _ASUS_ PtidDevc   00001000 INTL 20210930
DSDT  _ASUS_ Notebook   0x63DB8 bayt
```

Paket sürümleri:
```
linux-cachyos            7.1.5-1
nvidia-utils             610.43.03-1
asusctl                  6.3.10-1     (rog-aura 6.3.9)
supergfxctl              5.2.7-2
power-profiles-daemon    0.30-3
mutter                   50.3-1.2
gnome-shell              1:50.3-1.1
```

Ölçüm anındaki güç durumu:
```
AC online           : 1
BAT1                : Not charging, %82, charge_control_end_threshold=80
asus-wmi profil     : quiet
SoC Power Slider    : balanced
toplu platform_profile : custom          ← YENİ, aşağıya bak
throttle_thermal_policy: 2
ppd ActiveProfile   : power-saver
EPP (cpu0/4/12)     : power / power / power
```

---

## 1. GU606 ailesinin upstream'deki yeri

### 1.1 `asus-armoury` DMI tablosu — GU606 YOK

Kaynak: `drivers/platform/x86/asus-armoury.h`, `static const struct dmi_system_id power_limits[]`
(satır 348'de başlıyor), torvalds/linux master, 2026-07-31'de çekildi.

Tablodaki **tüm** kart adları (`DMI_MATCH(DMI_BOARD_NAME, ...)`), dosyadaki sırayla:

```
FA401EA   FA401UM   FA401UV   FA401W    FA507N    FA507UV   FA507R    FA507X
FA507Z    FA607NU   FA607P    FA608UM   FA608WI   FA617NS   FA617NT   FA617XS
FA617XT   FX507VI   FX507VV   FX507Z    FX607VU   FX608JPR  GA401Q    GA402NJ
GA402R    GA402X    GA403UI   GA403UM   GA403UV   GA403WM   GA403WR   GA403WW
GA503QM   GA503QR   GA503R    GA605W    GU603Z    GU604V    GU605CP   GU605CR
GU605CW   GU605CX   GU605MU   GU605M    GV301Q    GV301R    GV302XU   GV302XV
GV601R    GV601V    GX650P    GX650RX   GZ302EA   G513I     G513QM    G513QY
G513R     G614FP    G614FR    G614J     G614PR    G615LR    G634J     G713PV
G733C     G733P     G733QS    G814J     G834J     G835LR    G835LW    H7606W
RC71      RC72      RC73XA
```

**`GU606` hiçbir varyantta geçmiyor.** En yakın komşular GU605 serisi.

`DMI_MATCH` (aksine `DMI_EXACT_MATCH`) alt-dize eşleşmesi yapar, bu yüzden
`GU605M` girdisi `GU605MU`'yu da yakalar — tablodaki sıralama bu yüzden
`GU605MU`'yu `GU605M`'den önce koyuyor. `"GU606AX".contains("GU605...")`
hiçbiri için doğru değil, dolayısıyla eşleşme sıfır.

#### Kodun ENODEV yolu

```c
/* asus-armoury.c, init_rog_tunables() */
dmi_id = dmi_first_match(power_limits);
if (!dmi_id) {
        pr_warn("No matching power limits found for this system\n");
        return;                    /* rog_tunables[] NULL kalır */
}
```

```c
/* asus-armoury.c: hangi öznitelik hangi makroyla üretiliyor */
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl1_spl,       ATTR_PPT_PL1_SPL,       ASUS_WMI_DEVID_PPT_PL1_SPL,       "Set the CPU slow package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl2_sppt,      ATTR_PPT_PL2_SPPT,      ASUS_WMI_DEVID_PPT_PL2_SPPT,      "Set the CPU fast package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl3_fppt,      ATTR_PPT_PL3_FPPT,      ASUS_WMI_DEVID_PPT_PL3_FPPT,      "Set the CPU fastest package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_apu_sppt,      ATTR_PPT_APU_SPPT,      ASUS_WMI_DEVID_PPT_APU_SPPT,      "Set the APU package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_platform_sppt, ATTR_PPT_PLATFORM_SPPT, ASUS_WMI_DEVID_PPT_PLAT_SPPT,     "Set the platform package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_dynamic_boost,  ATTR_NV_DYNAMIC_BOOST,  ASUS_WMI_DEVID_NV_DYN_BOOST,      "Set the Nvidia dynamic boost limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_temp_target,    ATTR_NV_TEMP_TARGET,    ASUS_WMI_DEVID_NV_THERM_TARGET,   "Set the Nvidia max thermal limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_tgp,            "nv_tgp",               ASUS_WMI_DEVID_DGPU_SET_TGP,      "Set the additional TGP on top of the base TGP");
ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO(nv_base_tgp, ATTR_NV_BASE_TGP,       ASUS_WMI_DEVID_DGPU_BASE_TGP,     "Read the base TGP value");
```

Son satır (`nv_base_tgp`) `rog_tunables`'a hiç bakmıyor — bu yüzden **95**
okunuyor. Diğer sekizi `ROG_TUNABLE` olduğu için ENODEV. `[ÖLÇÜM]` ile birebir
uyuşuyor:

```
ppt_pl1_spl/current_value      → ENODEV
ppt_pl2_sppt/current_value     → ENODEV
ppt_pl3_fppt/current_value     → ENODEV
nv_dynamic_boost/current_value → ENODEV
nv_temp_target/current_value   → ENODEV
nv_tgp/current_value           → ENODEV
nv_base_tgp/current_value      → 95      ✔
```

Sysfs'te bulunan öznitelik dizinleri (grup KAYITLI, sadece okuma başarısız):
```
boot_sound  charge_mode  dgpu_disable  gpu_mux_mode  nv_base_tgp
nv_dynamic_boost  nv_temp_target  nv_tgp  pending_reboot
ppt_pl1_spl  ppt_pl2_sppt  ppt_pl3_fppt
```

Grubun kayıtlı olması `armoury_has_devstate(wmi_devid)` çağrısının **başarılı**
olduğunu gösterir — yani firmware DEVID'leri gerçekten bildiriyor. Belgelerdeki
"DSDT'de `0x001200A0` gövdesi gerçek ve DSTS presence biti set" tespitiyle
tutarlı. Eksik olan **yalnız** DMI tablosu.

#### ⚠️ Belge düzeltmesi: `GPU_POWER 0x00120098` kernel tarafından AÇILIYOR

`01-donanim-gercekleri.md` şöyle diyor:

> Firmware'de gerçek ama çekirdeğin açmadığı üçlü:
> `FanHysteresis 0x00110034`, `CORES_* 0x001200D2/D3/D4`, `GPU_POWER 0x00120098`.

`0x00120098` mainline'da tanımlı ve bağlı:

```c
/* include/linux/platform_data/x86/asus-wmi.h */
#define ASUS_WMI_DEVID_DGPU_BASE_TGP    0x00120099
#define ASUS_WMI_DEVID_DGPU_SET_TGP     0x00120098
```

ve `asus-armoury.c` bunu `nv_tgp` özniteliğine bağlıyor. Yani üçlünün
**GPU_POWER ayağı yanlış** — kernel onu açıyor, sadece DMI tablosu yüzünden
ENODEV veriyor. Diğer ikisi doğru: `0x00110034` ve `0x001200D2/D3/D4` mainline
`asus-wmi.h`'de **gerçekten yok** (grep sıfır sonuç).

Mainline'da bulunan ilgili DEVID'lerin **tam listesi** (arşiv için):

```c
/* Fan / termal */
#define ASUS_WMI_DEVID_FAN_BOOST_MODE               0x00110018
#define ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY      0x00120075
#define ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY_VIVO 0x00110019
#define ASUS_WMI_DEVID_THERMAL_CTRL                 0x00110011
#define ASUS_WMI_DEVID_FAN_CTRL                     0x00110012 /* deprecated */
#define ASUS_WMI_DEVID_CPU_FAN_CTRL                 0x00110013
#define ASUS_WMI_DEVID_GPU_FAN_CTRL                 0x00110014
#define ASUS_WMI_DEVID_MID_FAN_CTRL                 0x00110031
#define ASUS_WMI_DEVID_CPU_FAN_CURVE                0x00110024
#define ASUS_WMI_DEVID_GPU_FAN_CURVE                0x00110025
#define ASUS_WMI_DEVID_MID_FAN_CURVE                0x00110032

/* ROG tunables */
#define ASUS_WMI_DEVID_PPT_PL2_SPPT     0x001200A0
#define ASUS_WMI_DEVID_PPT_PL1_SPL      0x001200A3
#define ASUS_WMI_DEVID_PPT_APU_SPPT     0x001200B0
#define ASUS_WMI_DEVID_PPT_PLAT_SPPT    0x001200B1
#define ASUS_WMI_DEVID_PPT_PL3_FPPT     0x001200C1
#define ASUS_WMI_DEVID_NV_DYN_BOOST     0x001200C0
#define ASUS_WMI_DEVID_NV_THERM_TARGET  0x001200C2

/* Güç / durum */
#define ASUS_WMI_DEVID_PROCESSOR_STATE  0x00120012
#define ASUS_WMI_DEVID_LID_RESUME       0x00120031
#define ASUS_WMI_DEVID_RSOC             0x00120057
#define ASUS_WMI_DEVID_KBD_DOCK         0x00120063
#define ASUS_WMI_DEVID_CHARGE_MODE      0x0012006C   /* 1=Barrel, 2=USB */
#define ASUS_WMI_DEVID_MCU_POWERSAVE    0x001200E2
#define ASUS_WMI_DEVID_KEYSTONE         0x00120091

/* GPU */
#define ASUS_WMI_DEVID_EGPU_CONNECTED   0x00090018
#define ASUS_WMI_DEVID_EGPU             0x00090019
#define ASUS_WMI_DEVID_DGPU             0x00090020
#define ASUS_WMI_DEVID_APU_MEM          0x000600C1
#define ASUS_WMI_DEVID_DGPU_BASE_TGP    0x00120099
#define ASUS_WMI_DEVID_DGPU_SET_TGP     0x00120098
#define ASUS_WMI_DEVID_GPU_MUX          0x00090016   /* 0 = dGPU, 1 = Optimus */
#define ASUS_WMI_DEVID_GPU_MUX_VIVO     0x00090026

/* Panel */
#define ASUS_WMI_DEVID_PANEL_HD               0x0005001C
#define ASUS_WMI_DEVID_PANEL_OD               0x00050019
#define ASUS_WMI_DEVID_MINI_LED_MODE          0x0005001E
#define ASUS_WMI_DEVID_MINI_LED_MODE2         0x0005002E
#define ASUS_WMI_DEVID_SCREEN_AUTO_BRIGHTNESS 0x0005002A
#define ASUS_WMI_DEVID_BACKLIGHT              0x00050011
#define ASUS_WMI_DEVID_BRIGHTNESS             0x00050012
#define ASUS_WMI_DEVID_KBD_BACKLIGHT          0x00050021
#define ASUS_WMI_DEVID_LIGHTBAR               0x00050025

/* Diğer */
#define ASUS_WMI_DEVID_TUF_RGB_MODE     0x00100056
#define ASUS_WMI_DEVID_TUF_RGB_MODE2    0x0010005A
#define ASUS_WMI_DEVID_TUF_RGB_STATE    0x00100057
#define ASUS_WMI_DEVID_BOOT_SOUND       0x00130022
#define ASUS_WMI_DEVID_FNLOCK           0x00100023
#define ASUS_WMI_DEVID_TOUCHPAD         0x00100011

/* DSTS maskeleri */
#define ASUS_WMI_DSTS_STATUS_BIT        0x00000001
#define ASUS_WMI_DSTS_UNKNOWN_BIT       0x00000002
#define ASUS_WMI_DSTS_PRESENCE_BIT      0x00010000
#define ASUS_WMI_DSTS_USER_BIT          0x00020000
#define ASUS_WMI_DSTS_BIOS_BIT          0x00040000
#define ASUS_WMI_DSTS_BRIGHTNESS_MASK   0x000000FF
#define ASUS_WMI_DSTS_MAX_BRIGTH_MASK   0x0000FF00
#define ASUS_WMI_DSTS_LIGHTBAR_MASK     0x0000000F
```

#### GU605 komşularının güç limitleri — yama şablonu için ham veri

`struct power_limits` alanları (`asus-armoury.h`):
```c
struct power_limits {
        u8 ppt_pl1_spl_min;  u8 ppt_pl1_spl_def;  u8 ppt_pl1_spl_max;
        u8 ppt_pl2_sppt_min; u8 ppt_pl2_sppt_def; u8 ppt_pl2_sppt_max;
        u8 ppt_pl3_fppt_min; u8 ppt_pl3_fppt_def; u8 ppt_pl3_fppt_max;
        u8 ppt_apu_sppt_min; u8 ppt_apu_sppt_def; u8 ppt_apu_sppt_max;
        u8 ppt_platform_sppt_min; u8 ppt_platform_sppt_def; u8 ppt_platform_sppt_max;
        /* Nvidia GPU specific, default is always max */
        u8 nv_dynamic_boost_def; // unused. exists for macro
        u8 nv_dynamic_boost_min; u8 nv_dynamic_boost_max;
        u8 nv_temp_target_def;   // unused. exists for macro
        u8 nv_temp_target_min;   u8 nv_temp_target_max;
        u8 nv_tgp_def;           // unused. exists for macro
        u8 nv_tgp_min;           u8 nv_tgp_max;
};

struct power_data {
        const struct power_limits *ac_data;
        const struct power_limits *dc_data;
        bool requires_fan_curve;
};
```

**GU605CP** (Core Ultra 7 255H):
```c
{
        .matches = { DMI_MATCH(DMI_BOARD_NAME, "GU605CP"), },
        .driver_data = &(struct power_data) {
                .ac_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 45,  .ppt_pl1_spl_max = 75,
                        .ppt_pl2_sppt_min = 56, .ppt_pl2_sppt_max = 95,
                        .nv_dynamic_boost_min = 5,  .nv_dynamic_boost_max = 15,
                        .nv_temp_target_min = 75,   .nv_temp_target_max = 87,
                        .nv_tgp_min = 55, .nv_tgp_def = 75, .nv_tgp_max = 95,
                },
                .dc_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 25,  .ppt_pl1_spl_max = 75,
                        .ppt_pl2_sppt_min = 32, .ppt_pl2_sppt_max = 95,
                        .nv_temp_target_min = 75, .nv_temp_target_max = 87,
                },
                .requires_fan_curve = true,
        },
},
```

**GU605CR**:
```c
{
        .matches = { DMI_MATCH(DMI_BOARD_NAME, "GU605CR"), },
        .driver_data = &(struct power_data) {
                .ac_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 30,  .ppt_pl1_spl_max = 85,
                        .ppt_pl2_sppt_min = 38, .ppt_pl2_sppt_max = 110,
                        .nv_dynamic_boost_min = 5, .nv_dynamic_boost_max = 20,
                        .nv_temp_target_min = 75,  .nv_temp_target_max = 87,
                        .nv_tgp_min = 80, .nv_tgp_def = 90, .nv_tgp_max = 105,
                },
                .dc_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 30,  .ppt_pl1_spl_max = 85,
                        .ppt_pl2_sppt_min = 38, .ppt_pl2_sppt_max = 110,
                        .nv_temp_target_min = 75, .nv_temp_target_max = 87,
                },
                .requires_fan_curve = true,
        },
},
```

**GU605CW**:
```c
.ac_data: ppt_pl1_spl 45..85 · ppt_pl2_sppt 56..110 · nv_dynamic_boost 5..20
          nv_temp_target 75..87 · nv_tgp 80/def 90/110
.dc_data: ppt_pl1_spl 25..85 · ppt_pl2_sppt 32..110 · nv_temp_target 75..87
```

**GU605CX** (RTX 5090'lı 2025 modeli — bizim makineye yetenek olarak en yakın):
```c
{
        .matches = { DMI_MATCH(DMI_BOARD_NAME, "GU605CX"), },
        .driver_data = &(struct power_data) {
                .ac_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 45,  .ppt_pl1_spl_max = 85,
                        .ppt_pl2_sppt_min = 56, .ppt_pl2_sppt_max = 110,
                        .nv_dynamic_boost_min = 5, .nv_dynamic_boost_max = 20,
                        .nv_temp_target_min = 7,   .nv_temp_target_max = 87,   /* min=7 upstream yazım hatası gibi duruyor */
                        .nv_tgp_min = 95, .nv_tgp_def = 100, .nv_tgp_max = 110,
                },
                .dc_data = &(struct power_limits) {
                        .ppt_pl1_spl_min = 25,  .ppt_pl1_spl_max = 85,
                        .ppt_pl2_sppt_min = 32, .ppt_pl2_sppt_max = 110,
                        .nv_temp_target_min = 75, .nv_temp_target_max = 87,
                },
                .requires_fan_curve = true,
        },
},
```

> `[ÇIKARIM]` `GU605CX`'in `nv_temp_target_min = 7` değeri neredeyse kesin bir
> yazım hatası (diğer tüm girdiler 75). Kendi yamanı yazarken 75 kullan.

**GU605MU** ve **GU605M** (2024, Meteor Lake):
```c
GU605MU  ac: pl1 28..90 · pl2 28..135 · nv_boost 5..20 · nv_temp 75..87 · nv_tgp 55..85
         dc: pl1 25..35 · pl2 38..53  · nv_temp 75..87
GU605M   ac: pl1 28..90 · pl2 28..135 · nv_boost 5..20 · nv_temp 75..87 (nv_tgp yok)
         dc: pl1 25..35 · pl2 38..…
```

#### Hazır yama şablonu (denenmedi — `[ÇIKARIM]`)

`asus-armoury.h`, `power_limits[]` içine, **`GU605...` girdilerinden sonra ama
alfabetik sıraya sadık kalarak** (`GU606` > `GU605M`):

```c
        {
                .matches = {
                        DMI_MATCH(DMI_BOARD_NAME, "GU606"),
                },
                .driver_data = &(struct power_data) {
                        .ac_data = &(struct power_limits) {
                                .ppt_pl1_spl_min = 25,  .ppt_pl1_spl_max = 110,
                                .ppt_pl2_sppt_min = 32, .ppt_pl2_sppt_max = 110,
                                .ppt_pl3_fppt_min = 32, .ppt_pl3_fppt_max = 135,
                                .nv_dynamic_boost_min = 5,  .nv_dynamic_boost_max = 25,
                                .nv_temp_target_min = 75,   .nv_temp_target_max = 87,
                                .nv_tgp_min = 95, .nv_tgp_def = 95, .nv_tgp_max = 160,
                        },
                        .dc_data = &(struct power_limits) {
                                .ppt_pl1_spl_min = 25,  .ppt_pl1_spl_max = 110,
                                .ppt_pl2_sppt_min = 32, .ppt_pl2_sppt_max = 110,
                                .nv_temp_target_min = 75, .nv_temp_target_max = 87,
                        },
                        .requires_fan_curve = true,
                },
        },
```

Sayıların gerekçesi ve **uyarılar**:
- `ppt_pl1_spl` üst sınırı **110** — firmware'in programladığı RAPL long-term
  limiti bu makinede tam olarak 110 W `[ÖLÇÜM]`.
- `nv_tgp_min/def = 95` — `nv_base_tgp` bu makinede **95** `[ÖLÇÜM]`.
- `nv_tgp_max = 160` — `nvidia-smi` `power.max_limit = 160.00 W` diyor `[ÖLÇÜM]`,
  ROG'un ilan ettiği TGP de 160 W.
- **Alanlar `u8`.** 160 sığar (max 255), sorun yok; ama 255 üstü bir değer
  düşünürsen sığmaz.
- `nv_dynamic_boost_max = 25` — `[ÇIKARIM]`, GU605 ailesi 20 kullanıyor; 160−95 = 65
  farkın tamamı dynamic boost değil. **Önce 20 ile dene**, asusctl issue #132
  firmware'in çok yüksek `nv_dynamic_boost` değerini `EINVAL` ile reddettiğini ve
  bunun asusd'de zincirleme hataya yol açtığını gösteriyor.
- Bu değerler **tahmindir**. Doğrusu Windows'ta Armoury Crate'in sunduğu
  kaydırıcı aralıklarıdır; asusctl issue #564 ("Data collection: PPT values from
  Armoury Crate") tam olarak bunu topluyor.

#### `asus-armoury`'ye model ekleme upstream'de nasıl yürüyor

Bu tablo **elle, model model, kullanıcı raporuyla** büyüyor:
- 2026-03-25, Linux 7.0-rc6: `G614FP` (Strix G16 2025), `GA503QM`, `GZ302EAC`
  eklendi.
- 2026-04-09, Linux 7.0: `FA607NU`, `GU605MU`, `GV302XU` eklendi.

Yani GU606 için de aynı yol açık ve normal: veriyi topla, `linux-pdx86`
listesine yama gönder.

**Kaynaklar (1.1):**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.c
- https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
- https://www.phoronix.com/news/Linux-7.0-rc6-More-Platform-Drv (2026-03-25)
- https://www.phoronix.com/news/ASUS-Armoury-More-Linux-7.0-HW (2026-04-09)
- https://gitlab.com/asus-linux/asusctl/-/issues/564 — "Data collection: PPT values from Armoury Crate"

---

### 1.2 Aura: `aura_support.ron` — kernel değil, **veri dosyası** meselesi

#### Makinenin kendi kanıtı `[ÖLÇÜM]`

```
Tem 31 16:59:38 boogie asusd[1011]: [DEBUG asusd::aura_manager] Testing device "19b6"
Tem 31 16:59:38 boogie asusd[1011]: [DEBUG asusd::aura_types] Testing for HIDRAW Slash
Tem 31 16:59:38 boogie asusd[1011]: [INFO  asusd::aura_types] Unknown or invalid slash: "19b6", skipping
Tem 31 16:59:38 boogie asusd[1011]: [DEBUG asusd::aura_types] Testing for laptop aura
Tem 31 16:59:38 boogie asusd[1011]: [INFO  asusd::aura_types] Found laptop aura type "19b6"
Tem 31 16:59:38 boogie asusd[1011]: [INFO  rog_platform::keyboard_led] Found keyboard LED controls at "asus::kbd_backlight"
Tem 31 16:59:38 boogie asusd[1011]: [INFO  asusd::aura_types] Found sysfs backlight control
Tem 31 16:59:38 boogie asusd[1011]: [INFO  asusd::aura_laptop::config] Setting up AuraConfig for "19b6"
Tem 31 16:59:38 boogie asusd[1011]: [INFO  rog_aura::aura_detection] Loaded default LED support data from /usr/share/asusd/aura_support.ron
Tem 31 16:59:38 boogie asusd[1011]: [WARN  rog_aura::aura_detection] the aura_support.ron file has no entry for this model: GU606AX, 19b6. Using a default
```

Son satır her şeyi söylüyor.

#### Eşleştirme kodu (`rog-aura/src/aura_detection.rs`, tam)

```rust
pub const ASUS_LED_MODE_CONF: &str      = "/usr/share/asusd/aura_support.ron";
pub const ASUS_LED_MODE_USER_CONF: &str = "/etc/asusd/asusd_user_ledmodes.ron";

pub fn get_data(product_id: &str) -> Self {
    let mut dmi = DMIID::new().unwrap_or_default();
    if let Ok(board_name) = env::var("BOARD_NAME") {   // ← ORTAM DEĞİŞKENİ İLE EZİLEBİLİR
        dmi.board_name = board_name;
    }
    if let Some(data) = LedSupportFile::load_from_support_db() {
        return data.match_device(&dmi.board_name, product_id);
    }
    ...
}

fn match_device(&self, device_name: &str, product_id: &str) -> LedSupportData {
    for config in self.0.iter().rev() {
        if device_name.contains(&config.device_name) {     // ALT-DİZE eşleşmesi
            info!("Matched to {}", config.device_name);
            if !config.product_id.is_empty() {
                if config.product_id == product_id { return config.clone(); }
                else { continue; }
            }
            return config.clone();
        }
    }
    warn!("the aura_support.ron file has no entry for this model: {device_name}, \
           {product_id}. Using a default");
    LedSupportData {
        device_name: device_name.to_owned(),
        product_id: product_id.to_owned(),
        layout_name: "Default".to_owned(),
        basic_modes: vec![AuraModeNum::Static],       // ← SupportedBasicModes=[0] BURADAN
        basic_zones: vec![],
        advanced_type: AdvancedAuraType::None,
        power_zones: vec![PowerZones::Keyboard],
    }
}
```

Yükleme sırası (`load_from_support_db`):
1. `/etc/asusd/asusd_user_ledmodes.ron` — **varsa önce** okunur, listeye eklenir
2. `/usr/share/asusd/aura_support.ron` — sonra eklenir
3. liste `device_name`'e göre **artan** sıralanır, `match_device` **tersten** gezer
4. ikisi de yoksa crate'e `include_str!` ile gömülü kopya kullanılır

#### Belge düzeltmesi

`01-donanim-gercekleri.md` şöyle diyor:

> `/etc/asusd/aura_19b6.ron` ← eski adı `asusd_user_ledmodes.ron` idi, **ARTIK YOK**

Bu **yanlış.** İki ayrı dosya, ikisi de yaşıyor, işlevleri farklı:

| dosya | ne | asusd üstüne yazar mı |
|---|---|---|
| `/etc/asusd/aura_19b6.ron` | çalışma-anı **durumu** (parlaklık, current_mode, builtins) | **Evet** — açılışta yetenek tablosuna göre yeniden üretir |
| `/etc/asusd/asusd_user_ledmodes.ron` | kullanıcı **yetenek tanımı** (`LedSupportFile`) | **Hayır** — sadece okur |
| `/usr/share/asusd/aura_support.ron` | dağıtımın yetenek veritabanı | paket güncellemesi ezer |

Belgelerdeki "config'e elle yazmak da işe yaramıyor, asusd restart sonrası mod
sayısı 0" ölçümü **doğru ama yanlış dosyada yapılmış.** `builtins` haritası
zaten türetilmiş veridir; kaynağı `basic_modes` listesidir.

#### `/usr/share/asusd/aura_support.ron` — ilgili girdiler `[ÖLÇÜM]`

Bu makinedeki dosya 1225 satır. GU60x girdileri (satır 975–1027):

```ron
    ( device_name: "GU603H", ... ),
    ( device_name: "GU603V", ... ),
    ( device_name: "GU603Z", ... ),
    ( device_name: "GU604V", ... ),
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

Dosyada `product_id: "19b6"` **tek bir yerde** geçiyor (satır 364) ve o bizim
model değil:

```ron
    (
        device_name: "G614FM",
        product_id: "19b6",
        layout_name: "g634j-per-key",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Star, Rain,
                      Highlight, Laser, Ripple, Pulse, Comet, Flash],
        basic_zones: [],
        advanced_type: PerKey,
        power_zones: [Keyboard, Lightbar, Logo],
    ),
```

Yani `19b6` denetleyicisi hem PerKey hem Zoned makinelerde kullanılıyor;
efektler denetleyicinin değil, modelin firmware'inin meselesi.

**OGC GitHub `main`'de de (2026-07-31 itibarıyla, o gün push edilmiş) GU606 yok.**

#### Üç çözüm yolu `[ÇIKARIM — kod okumasından türetildi, denenmedi]`

**Yol A — kullanıcı override dosyası (önerilen, paket güncellemesine dayanıklı):**

`/etc/asusd/asusd_user_ledmodes.ron`:
```ron
([
    (
        device_name: "GU606",
        product_id: "",
        layout_name: "ga401q",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Pulse],
        basic_zones: [],
        advanced_type: Zoned([SingleZone]),
        power_zones: [Keyboard],
    ),
])
```
sonra `sudo systemctl restart asusd`. Doğrulama:
```bash
busctl --system get-property xyz.ljones.Asusd /xyz/ljones/aura/19b6 \
       xyz.ljones.Aura SupportedBasicModes
journalctl -u asusd -b | grep 'Matched to'      # "Matched to GU606" görmeli
```

**Yol B — `BOARD_NAME` ortam değişkeni ile taklit (dosya yazmadan test):**
```bash
sudo systemctl edit asusd
# [Service]
# Environment=BOARD_NAME=GU605M
```
`get_data()` içindeki `env::var("BOARD_NAME")` bunu doğrudan alır. Hızlı
deneme için ideal; kalıcı çözüm olarak Yol A daha temiz.

**Yol C — `/usr/share/asusd/aura_support.ron`'u doğrudan düzenle.** Çalışır ama
her `asusctl` güncellemesinde silinir. Ayrıca **çift girdi asusd/rog-control-center'ı
çökertebiliyor** (OGC issue #159: "rog-control-center panics on GZ302: duplicate
entry in aura_support.ron").

#### Eğer üç yol da tutmazsa: sınır gerçekten firmware'dedir

O zaman kayıt için: `[Static, Breathe, RainbowCycle, RainbowWave, Pulse]`
listesinin GU605 için doğru olduğunu ama GU606 firmware'inin farklı
davrandığını göstermiş olursun — bu da upstream'e gönderilecek değerli bir veri.
`hidraw` yolu (belgelerde anlatılan) o zaman devreye girer.

**Kaynaklar (1.2):**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/aura_detection.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/data/aura_support.ron
- https://raw.githubusercontent.com/opengamingcollective/asusctl/main/rog-aura/data/aura_support.ron
- https://gitlab.com/asus-linux/asusctl/-/raw/main/README.md
- https://github.com/OpenGamingCollective/asusctl/issues/159

---

### 1.3 asusctl **GitHub'a taşındı** — GitLab artık ana depo değil

`README.md`, commit `321b1114` "Chore: note about project migration", 2026-06-02:

> # OGC Migration
> This project has been migrated to the [OGC](https://github.com/opengamingcollective)
> on [GitHub](https://github.com/opengamingcollective/asusctl) and future
> development will happen there.

Aynı README'den iki kritik cümle daha:

> Due to on-going driver work the minimum suggested kernel version is always
> **the latest**, as improvements and fixes are continuous.

> Support for TDP is tied to the new asus-armoury driver: available mainline
> since **linux 6.19**: everything older is not supported.

> The level of support for laptops is dependent on folks submitting data to
> include in `./rog-aura/data/layouts/aura_support.ron`, typically installed in
> `/usr/share/asusd/aura_support.ron`. … Why not just enable all by default?
> Because it confuses people.

Sürüm zaman çizelgesi:

| depo | son sürüm | tarih |
|---|---|---|
| GitLab `asus-linux/asusctl` | **6.3.8** | 2026-06-02 (son etkinlik) |
| GitHub `OpenGamingCollective/asusctl` | **6.3.11** | 2026-07-29 |
| bu makinede kurulu | 6.3.10 | 2026-07-23 sürümü |

Yani **hata takibi ve yeni veri artık GitHub'da.** GitLab issue'ları hâlâ
okunabiliyor (arşiv değeri var) ama yeni model desteği GitHub'a gidiyor.

`supergfxctl` **taşınmadı** ve durgun:

| | |
|---|---|
| son yayın | **5.2.7**, 2025-02-16 (17 ay önce) |
| son commit | 2025-11-08 "Merge branch 'asusmuxdgpu-fix'" |
| açık issue | 22 |

`[ÇIKARIM]` supergfxctl fiilen bakım modunda. Uygulamanın GPU mod geçişi için
ona bel bağlaması riskli; ama alternatifi de yok (mod geçişi oturum kapatma
gerektiriyor).

**Kaynaklar (1.3):**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/README.md
- https://api.github.com/repos/opengamingcollective/asusctl (pushed_at 2026-07-31)
- https://gitlab.com/asus-linux/supergfxctl

---

### 1.4 ArchWiki: GU605 veya GU606 sayfası **yok**

ArchWiki arama API'si (2026-07-31):
```
"Zephyrus" → ASUS ROG Zephyrus G14 (2022) GA402
             ASUS ROG Zephyrus G16 (2023) GU603
             ASUS ROG Zephyrus Duo 15 GX550
"GU605 OR GU606" → 0 sonuç
"Panther Lake"   → 0 sonuç
```

Var olan tek yakın sayfa GU603 (2023, Alder Lake + RTX 3070Ti) ve içeriği
tamamen farklı bir nesle ait; PCI ID'leri bile uyuşmuyor
(`8086:a720` iGPU, `10de:28e0` dGPU vs. bizim `10DE:2C58`).

Genel ASUS sayfası (`ASUS Linux`) ve `asusctl` sayfası var ama model-özel bilgi
içermiyor.

**Kaynaklar (1.4):**
- https://wiki.archlinux.org/title/ASUS_ROG_Zephyrus_G16_(2023)_GU603
- https://wiki.archlinux.org/title/ASUS_Linux
- https://wiki.archlinux.org/title/Asusctl

---

## 2. Panther Lake güç yönetimi

### 2.1 CPU kimliği ve topoloji `[ÖLÇÜM]`

```
model name : Intel(R) Core(TM) Ultra 9 386H
cpu family : 6
model      : 204        (= 0xCC)
stepping   : 2
microcode  : 0x11a
```

Kernel karşılığı (`arch/x86/include/asm/intel-family.h`):
```c
#define INTEL_PANTHERLAKE_L  IFM(6, 0xCC) /* Cougar Cove / Darkmont */
#define INTEL_PANTHERLAKE_R  IFM(6, 0xE5) /* Cougar Cove / Darkmont */
#define INTEL_WILDCATLAKE_L  IFM(6, 0xD5)
#define INTEL_LUNARLAKE_M    IFM(6, 0xBD)
#define INTEL_ARROWLAKE_H    IFM(6, 0xC5)
```
→ Bu makine **`INTEL_PANTHERLAKE_L`**. Kernel bunu tanıyor.

İlgili CPU bayrakları `[ÖLÇÜM]`:
```
aperfmperf dtherm hwp hwp_notify hwp_act_window hwp_epp hwp_pkg_req hfi
```
`hwp_epp` **ve** `hfi` ikisi de var.

Çekirdek dağılımı (frekans ve `cpu_capacity` ile çıkarıldı) `[ÖLÇÜM]`:
```
cpu0        cap=1024  max=5.000 GHz   ← P (Cougar Cove), en iyi çekirdek
cpu1-3      cap=1005  max=4.900 GHz   ← P
cpu4-11     ~         max=3.900 GHz   ← E  (Darkmont)
cpu12-15    cap=651   max=3.500 GHz   ← LP-E (Darkmont, low-power ada)
```
Toplam 4P + 8E + 4LPE = 16 mantıksal işlemci, SMT yok.

> ⚠️ `/sys/devices/system/cpu/cpuN/topology/core_type` **bu kernelde yok**
> `[ÖLÇÜM]`. Çekirdek tipini ayırmak için `cpu_capacity` veya
> `cpufreq/cpuinfo_max_freq` kullan. `cpu_capacity` HFI/ITMT'den geliyor ve
> **çalışma anında değişebilir** — sabit sanma.

### 2.2 `intel_pstate` — HWP active, EPP çalışıyor `[ÖLÇÜM]`

```
scaling_driver   : intel_pstate
scaling_governor : powersave
status           : active
no_turbo         : 0
min_perf_pct     : 9
max_perf_pct     : 100
hwp_dynamic_boost: 0
energy_performance_available_preferences:
    default performance balance_performance balance_power power
energy_performance_preference (cpu0/4/12): power / power / power
```

`intel_pstate` PTL için **özel bir model tablosu içermiyor** — HWP jenerik
yoldan çalışıyor (`intel_pstate.c` içinde `PANTHERLAKE` grep sonucu sıfır).
Bu iyi haber: davranış tahmin edilebilir ve yıllardır aynı.

EPP dize→sayı eşlemesi (`arch/x86/include/asm/msr-index.h`):
```c
#define MSR_PM_ENABLE                  0x00000770
#define MSR_HWP_CAPABILITIES           0x00000771
#define MSR_HWP_REQUEST_PKG            0x00000772
#define MSR_HWP_REQUEST                0x00000774
#define HWP_ENERGY_PERF_PREFERENCE(x)  (((u64)x & 0xff) << 24)
#define HWP_EPP_PERFORMANCE            0x00
#define HWP_EPP_BALANCE_PERFORMANCE    0x80    /* 128 */
#define HWP_EPP_BALANCE_POWERSAVE      0xC0    /* 192 */
#define HWP_EPP_POWERSAVE              0xFF    /* 255 */
```

`hwp_dynamic_boost = 0`. Bu, `intel_pstate`'in kısa süreli yükleri hızlandırmak
için min_perf'i geçici yükseltme özelliği. `[ÇIKARIM]` Bir "responsiveness"
kolu olarak uygulamada sunulabilir; yazılabilir (0600) ve etkisi ölçülebilir.

### 2.3 RAPL — **iki ağaç var, önemli olan hangisine yazdığın**

Tam ham döküm `[ÖLÇÜM]`:

```
--- /sys/class/powercap/intel-rapl:0/          name=package-0
  constraint_0_name = long_term
  constraint_1_name = short_term
  constraint_2_name = peak_power
  constraint_0_power_limit_uw = 110000000     (110 W)
  constraint_1_power_limit_uw = 110000000     (110 W)
  constraint_2_power_limit_uw = 239000000     (239 W = PL4)
  constraint_0_max_power_uw   =  25000000     (25 W — işlemcinin ANMA gücü)
  constraint_1_max_power_uw   =         0
  constraint_2_max_power_uw   =         0
  constraint_0_time_window_us = 27983872      (~28 s)
  constraint_1_time_window_us =      976      (~1 ms)
  enabled = 1
--- /sys/class/powercap/intel-rapl:0:0/        name=core     enabled=0  limit=0
--- /sys/class/powercap/intel-rapl:0:1/        name=uncore   enabled=0  limit=0
--- /sys/class/powercap/intel-rapl:0:2/        name=dram     enabled=0  limit=0

--- /sys/class/powercap/intel-rapl-mmio:0/     name=package-0
  constraint_0_name = long_term
  constraint_1_name = short_term
  constraint_2_name = peak_power
  constraint_0_power_limit_uw = 110000000
  constraint_1_power_limit_uw = 110000000
  constraint_2_power_limit_uw = 239000000
  constraint_0_max_power_uw   =  25000000
  constraint_0_time_window_us = 27983872
  constraint_1_time_window_us =      976
  enabled = 1
--- /sys/class/powercap/intel-rapl-mmio:0:0/   name=dram     enabled=0
```

İki ağacı kaydeden modüller:
```
intel_rapl_msr           →  intel-rapl:*        (MSR yolu)
processor_thermal_rapl   →  intel-rapl-mmio:*   (MMIO yolu, PCI 0000:00:04.0)
intel_rapl_common        →  ortak çekirdek
```

#### Panther Lake'in kendine özel RAPL profili var

`drivers/powercap/intel_rapl_msr.c`:
```c
static const struct rapl_defaults rapl_defaults_core_pl4_pmu = {
        .floor_freq_reg_addr  = 0,
        .check_unit           = rapl_default_check_unit,
        .set_floor_freq       = rapl_default_set_floor_freq,
        .compute_time_window  = rapl_default_compute_time_window,
        .msr_pl4_support      = 1,
        .msr_pmu_support      = 1,       /* ← YENİ, LNL'de yok */
};
...
X86_MATCH_VFM(INTEL_LUNARLAKE_M,   &rapl_defaults_core),
X86_MATCH_VFM(INTEL_PANTHERLAKE_L, &rapl_defaults_core_pl4_pmu),
X86_MATCH_VFM(INTEL_WILDCATLAKE_L, &rapl_defaults_core_pl4_pmu),
X86_MATCH_VFM(INTEL_NOVALAKE,      &rapl_defaults_core_pl4),
X86_MATCH_VFM(INTEL_ARROWLAKE_H,   &rapl_defaults_core_pl4),
```

Panther Lake, `msr_pl4_support` **ve** `msr_pmu_support` ile işaretlenen ilk
mobil nesil. Yani kernel PTL'i tanıyor ve PL4 ile PMU tabanlı enerji ölçümünü
biliyor.

#### "Yazdığını zorlamayabilir" gözleminin cevabı `[KAYNAK]`

asusctl issue #145 (2026-06-30, ROG Strix G814JZ, i9-13980HX, kernel 7.0.12):

> Setting the CPU power limits through asusctl seems to work. The command
> succeeds and the value reads back fine but it has **no actual effect** on how
> much power the CPU draws.
>
> After digging around, the limit that's actually being enforced is the
> **MMIO RAPL** one:
> - `/sys/class/powercap/intel-rapl-mmio:0/constraint_0/1_power_limit_uw` stays
>   at 45 W / 90 W no matter what `ppt_*` is set to.
> - The MSR RAPL limit (`intel-rapl:0`) reads 175 W, so that's not it either.
> - **When I write 110 / 135 straight to those MMIO RAPL files myself, it works
>   immediately** — sustained power jumped to ~95 W and held there.

Bu makinede iki ağaç **aynı** değerleri gösteriyor (110/110/239), o makinede
ayrışıyordu. `[ÇIKARIM]` Bu, GU606'da MSR yazımının etkisiz kalma ihtimalinin
daha düşük olduğunu ama **ikisine birden yazmanın hâlâ doğru yöntem olduğunu**
gösteriyor.

PR #146 bunu asusctl'e eklemeye çalıştı ve **birleştirilmedi**; bakımcı
2026-07-19'da kapattı:

> Gonna close this one as it needs to be done kernel/bios side.

Ama PR'ın açıkladığı teknik doğru ve uygulanabilir. Gözden geçirmeden çıkan
**altın kural** (Ghoul4500, 2026-07-13):

> the indexes 0,1,2 for spl 1 2 3 is not guaranteed. Use
> `/sys/class/powercap/<zone>/constraint_<N>_name` instead. It's a more reliable
> way to see `long_term` for pl1, `short_term` for pl2 and `peak_power` for pl3
> instead of relying on an index that may change per machine.

**Uygulamaya doğrudan kural:** RAPL kısıt indeksini **asla sabit yazma**;
`constraint_N_name` dosyasını okuyup eşleştir. Bu, belgelerdeki
"platform-profile-N indeksi oynuyor, `name` ile bul" kuralının powercap
karşılığıdır — **aynı hata sınıfı, ikinci alt sistemde.**

#### Sayıların anlamı (belgelerdeki uyarıyı tekrar ediyorum, doğru)

| dosya | değer | ne demek |
|---|---|---|
| `constraint_0_max_power_uw` | 25 W | işlemcinin **anma (nominal)** gücü — tavan DEĞİL |
| `constraint_0_power_limit_uw` | 110 W | firmware'in programladığı **PL1 / long_term** |
| `constraint_1_power_limit_uw` | 110 W | **PL2 / short_term** (burada PL1'e eşit) |
| `constraint_2_power_limit_uw` | 239 W | **PL4 / peak_power**, ani akım koruması |
| `constraint_0_time_window_us` | ~28 s | PL1 penceresi |
| `constraint_1_time_window_us` | ~1 ms | PL2 penceresi |

`core`, `uncore`, `dram` alt bölgelerinin **hepsi `enabled=0`** ve limit 0 —
yani bu makinede yalnız paket seviyesi kolu var. `[ÖLÇÜM]`

### 2.4 HFI (Hardware Feedback Interface) — var, açık, ama **sysfs'i yok**

```
CONFIG_INTEL_HFI_THERMAL=y          (kernel config)
cpuinfo flags: ... hfi ...          (CPU destekliyor)
MSR_IA32_HW_FEEDBACK_PTR    0x17d0
MSR_IA32_HW_FEEDBACK_CONFIG 0x17d1
```

HFI, donanımın her mantıksal işlemci için **performans** ve **enerji verimliliği**
yeteneğini işletim sistemine bildirmesidir; değerler `[0, 1023]` aralığına
ölçeklenip **thermal netlink** (generic netlink `thermal` ailesi) üzerinden
kullanıcı alanına gönderilir. Sıcaklık/güç kısıtı değiştikçe değerler değişir;
bir çekirdeğin değeri 0 olursa donanım "oraya iş verme" demektedir.

**Uygulama için üç sonuç `[ÇIKARIM]`:**
1. HFI'nin **sysfs dosyası yok.** Okumak istiyorsan generic netlink soketi
   açman gerekir (Rust'ta `neli` veya `netlink-packet-*` crate'leri).
2. `cpu_capacity` değerlerinin değişmesi HFI/ITMT etkisidir — telemetri
   panelinde "P/E çekirdek yetenek" göstergesi bunun üzerinden yapılabilir.
3. HFI olaylarını tüketen standart daemon **`thermald`**'dir ve bu makinede
   **kurulu değil** `[ÖLÇÜM]`. Kurmak bir seçenek ama sonra o da profil/EPP
   düğümleri için üçüncü bir rakip olur (asusd + ppd + thermald).

### 2.5 Diğer Intel kolları — hangileri **gerçekten** var `[ÖLÇÜM]`

**Uncore frekansı (mevcut, belgelerde yoktu):**
```
/sys/devices/system/cpu/intel_uncore_frequency/package_00_die_00/
  initial_max_freq_khz = 4300000   (4.3 GHz)
  initial_min_freq_khz =  400000   (0.4 GHz)
  max_freq_khz         = 4300000
  min_freq_khz         =  400000
  current_freq_khz     = (okunamadı — izin)
```
Modüller: `intel_uncore_frequency`, `intel_uncore_frequency_common` **yüklü.**
Bu **yazılabilir** bir güç kolu (ring/fabric frekans tavanı). Kayda değer,
çünkü asus-armoury olmadan da CPU tarafında elle oynanabilecek ikinci gerçek
mekanizma.

**SST (Speed Select) — derlenmiş ama cihaz yok:**
```
CONFIG_INTEL_SPEED_SELECT_TPMI=m
CONFIG_INTEL_SPEED_SELECT_INTERFACE=m
CONFIG_INTEL_UNCORE_FREQ_CONTROL_TPMI=m
/dev/isst_interface  → YOK
```
`[ÇIKARIM]` SST-PP/SST-BF/SST-TF sunucu özellikleri; mobil PTL'de
kullanılmıyor. **Bu yola girme.**

**Intel DPTF / int340x yığını (yüklü ve tam):**
```
processor_thermal_device_pci   processor_thermal_device
processor_thermal_rapl         processor_thermal_mbox
processor_thermal_rfim         processor_thermal_wt_req
processor_thermal_wt_hint      processor_thermal_power_floor
processor_thermal_soc_slider   platform_temperature_control
int340x_thermal_zone           int3400_thermal   int3403_thermal
intel_tcc_cooling              intel_powerclamp
```
Belgelerdeki "SoC slider'ı blacklist edersen RAPL'i kaybedersin" tespiti
doğru — `processor_thermal_device` gerçekten bu ağacın göbeği.

**Soğutma cihazları (uygulamanın kullanabileceği ek kollar) `[ÖLÇÜM]`:**
```
cooling_device0   Fan               1/1
cooling_device1-4 Fan               0/1
cooling_device5-20 Processor        0/3    (16 adet — çekirdek başına ACPI throttle)
cooling_device21  intel_powerclamp  0/100  ← boşta zorlama (idle injection)
cooling_device22  TCC Offset        3/127  ← TERMAL HEDEF KAYDIRMA, gerçek kol
cooling_device23  iwlwifi           0/19
```

> **`TCC Offset` (cooling_device22) belgelerde hiç geçmiyor.** Intel'in
> Thermal Control Circuit hedefini `Tj,max`'tan kaç derece aşağı kaydıracağını
> belirler. `cur_state=3` → şu an 3 °C aşağı. `max_state=127`.
> `[ÇIKARIM]` Bu, "sessiz çalıştır" için gerçek bir kol: TCC offset'i
> yükseltmek CPU'yu daha düşük sıcaklıkta throttle'a sokar, fanlar erken
> ötmez. `nv_temp_target`'ın CPU karşılığı gibi düşün. Etkisi ölçülmeli.

**Termal bölgeler `[ÖLÇÜM]`:**
```
thermal_zone0  acpitz         54.0 °C
thermal_zone1  INT3400        20.0 °C   (sahte, sürücü kancası)
thermal_zone2  SEN1           48.05 °C
thermal_zone3  SEN2           48.05 °C
thermal_zone4  SEN3            0.05 °C  ← ölü/anlamsız
thermal_zone5  TCPU           53.05 °C
thermal_zone6  TCPU_PCI       53.0 °C
thermal_zone7  x86_pkg_temp   54.0 °C
thermal_zone8  iwlwifi_1      64.0 °C
```

**hwmon tam listesi `[ÖLÇÜM]`** (numaralar oynar, `name` ile bul):
```
hwmon0   ACAD                          platform/ACPI0003:00/power_supply/ACAD
hwmon1   acpi_fan                      platform/PNP0C0B:00
hwmon2   acpitz_0                      virtual/thermal/thermal_zone0
hwmon3   BAT1                          .../power_supply/BAT1
hwmon4   nvme                          pci0000:00/0000:00:06.0/0000:01:00.0
hwmon5   nvme                          pci0000:00/0000:00:1c.4/0000:2e:00.0
hwmon6   asus                          platform/asus-nb-wmi        ← fan1/fan2
hwmon7   asus_custom_fan_curve         platform/asus-nb-wmi        ← eğriler
hwmon8   coretemp                      platform/coretemp.0
hwmon9   ucsi_source_psy_USBC000:001
hwmon10  iwlwifi_1_8                   virtual/thermal/thermal_zone8
hwmon11  ucsi_source_psy_USBC000:002
```
**`nvidia` adında hwmon YOK** — `grep -ril nvidia /sys/class/hwmon/*/name` boş.
Belgelerdeki tespit **doğrulandı.** (Ama bölüm 3.1'e bak: NVML var.)

### 2.6 `platform_profile` toplu düğümü artık **`custom`** okuyor `[ÖLÇÜM + KAYNAK]`

```
platform-profile-0   name=asus-wmi           profile=quiet     choices=quiet balanced performance
platform-profile-1   name=SoC Power Slider   profile=balanced  choices=low-power balanced performance
/sys/firmware/acpi/platform_profile          = custom
/sys/firmware/acpi/platform_profile_choices  = balanced performance
```

`drivers/acpi/platform_profile.c`:
```c
/* _aggregate_profile: sağlayıcılar ayrışırsa CUSTOM */
if (*profile != PLATFORM_PROFILE_LAST && *profile != val)
        *profile = PLATFORM_PROFILE_CUSTOM;
else
        *profile = val;
```
```c
/* profile_store: custom YAZILAMAZ */
i = sysfs_match_string(profile_names, buf);
if (i < 0 || i == PLATFORM_PROFILE_CUSTOM)
        return -EINVAL;
```
```c
/* legacy interface: aggregate'ten custom ve max-power ayıklanır */
clear_bit(PLATFORM_PROFILE_MAX_POWER, data.aggregate);
clear_bit(PLATFORM_PROFILE_CUSTOM,    data.aggregate);
```

**Sonuçlar:**
1. Toplu düğüm, seçenek listesinde **olmayan** bir değer dönebilir (`custom`).
2. O değeri geri yazmak `-EINVAL` verir.
3. Yani `read → modify → write` yapan her kod, kullanıcı sürücü düğümünden
   `quiet` seçtiği anda kırılır. **Toplu düğümü sadece izleme amaçlı oku,
   asla geri yazma kaynağı olarak kullanma.**
4. Belgelerdeki "toplu düğüm iki sağlayıcının kesişimi" doğru ama eksikti;
   **okuma tarafında üçüncü bir durum daha var.**

### 2.7 `xe` sürücüsünün Panther Lake güç yönetimi `[KAYNAK]`

- **GuC Power DCC (Duty Cycle Control) Panther Lake'te KAPATILDI.** Intel'in
  gerekçesi: *"On PTL, the recommendation is to disable DCC as it may cause some
  regressions due to added latencies."* Yani PTL'de bu güç tasarrufu özelliği
  gecikme nedeniyle kullanılmıyor.
- **"Peak Bandwidth Threshold"** — SoC'nin iç fabric hızını, ekranın bant
  genişliği talebi düşükken düşürmesini sağlayan yeni özellik. **Xe3 / Panther
  Lake'e özel**, Linux **7.3** ile geliyor (2026-07-29 Phoronix). Bu makinedeki
  7.1.5'te **yok**.
- Linux 6.14 PTL için termal sürücü desteğini ve Thunderbolt Alt-Mode üzerinden
  DisplayPort UHBR modlarını getirmişti.

`[ÇIKARIM]` Yani PTL'de pil ömrü tarafı hâlâ olgunlaşıyor; 7.3'e geçmek ölçülebilir
bir kazanç getirebilir. Ama bu **uygulamanın işi değil** — kernel yükseltmesi.

Bu makinedeki `xe` modül parametreleri `[ÖLÇÜM]` (hepsi `0400`, root okur):
```
disable_display  disable_power_well  dmc_firmware_path  edp_vswing  enable_dc
enable_dmc_wl    enable_dpcd_backlight  enable_dp_mst   enable_dpt  enable_dsb
enable_fbc       enable_flipq        enable_ips        enable_panel_replay
enable_psr       enable_psr2_sel_fetch  enable_sagv     force_execlist=N
force_probe      force_reset_modeset_test  gsc_firmware_path  guc_firmware_path
guc_log_level    huc_firmware_path   invert_brightness  load_detect_test
lvds_channel_mode  max_vfs  nuclear_pageflip  panel_use_ssc  probe_display=Y
psr_safest_params  svm_notifier_size  vbt_firmware  vbt_sdvo_panel_type
verbose_state_checks  vram_bar_size  wedged_mode
```

**Kaynaklar (2):**
- https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/include/asm/intel-family.h
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/powercap/intel_rapl_msr.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/cpufreq/intel_pstate.c
- https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/include/asm/msr-index.h
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c
- https://github.com/OpenGamingCollective/asusctl/issues/145 — MMIO RAPL bulgusu
- https://github.com/OpenGamingCollective/asusctl/pull/146 — kapatılan sync PR'ı
- https://lwn.net/Articles/880587/ — HFI tanıtımı
- https://www.phoronix.com/news/Intel-HFI-Thermal-Linux-5.18
- https://github.com/torvalds/linux/blob/master/drivers/thermal/intel/Kconfig
- https://www.phoronix.com/news/Intel-Disabling-DCC-PTL — PTL'de DCC kapatıldı
- https://windowsnews.ai/article/intels-panther-lake-xe3-graphics-will-dynamically-throttle-display-bandwidth-in-linux-73.440844 (2026-07-29)
- https://www.linuxjournal.com/content/linux-kernel-614-leap-forward-intel-and-amd-cpu-support
- https://www.notebookcheck.net/Intel-Core-Ultra-9-386H-Processor-Benchmarks-and-Specs.1196560.0.html

---

## 3. RTX 5090 Max-Q (GB203M) + nvidia-open 610.43.03

### 3.1 "GPU sıcaklık sensörü yok" — **hwmon için doğru, telemetri için yanlış**

**hwmon `[ÖLÇÜM]`:**
```
grep -ril nvidia /sys/class/hwmon/*/name        → boş
ls /sys/bus/pci/devices/0000:02:00.0/hwmon      → dizin yok
```
Doğrulandı. Bu **NVIDIA sürücüsünün genel bir eksiği**, GU606'ya özel değil —
NVIDIA sürücüsü (hem tescilli hem `-open`) Linux'ta hwmon kaydı yapmıyor ve
bu yıllardır açık bir istek. AMD `/sys/class/drm/card*/device/hwmon/` altında
verir, NVIDIA vermez.

**Ama NVML tam telemetri veriyor `[ÖLÇÜM]`:**
```
$ nvidia-smi --query-gpu=name,temperature.gpu,power.draw,power.limit,\
             power.max_limit,pstate,clocks.gr,driver_version --format=csv
NVIDIA GeForce RTX 5090 Laptop GPU, 49, 22.18 W, [N/A], 160.00 W, P4, 982 MHz, 610.43.03

$ nvidia-smi --query-gpu=power.default_limit,power.min_limit,power.max_limit,\
             enforced.power.limit,temperature.gpu,fan.speed,utilization.gpu,\
             clocks.max.graphics,pcie.link.gen.current,pcie.link.width.current --format=csv
95.00 W, 5.00 W, 160.00 W, 55.00 W, 49, [N/A], 0 %, 3090 MHz, 2, 8
```

`nvidia-smi -q -d TEMPERATURE,POWER` tam çıktısı:
```
    Temperature
        GPU Current Temp                               : 49 C
        GPU Current T.Limit Temp                       : 38 C
        GPU Shutdown T.Limit Temp Specification        : N/A
        GPU Slowdown T.Limit Temp Specification        : N/A
        GPU Max Operating T.Limit Temp Specification   : 0 C
        GPU Target Temperature Specification           : 87 C
        Memory Current Temp                            : N/A
    GPU Power Readings
        Average Power Draw                             : 0.00 W
        Instantaneous Power Draw                       : 22.18 W
        GPU Ceiling Power Limit
            Current Power Limit                        : 55.00 W
            Requested Power Limit                      : N/A
            Default Power Limit                        : 95.00 W
        Min Power Limit                                : 5.00 W
        Max Power Limit                                : 160.00 W
```

`nvidia-smi -q -d PERFORMANCE`:
```
    Performance State                                  : P4
    Clocks Event Reasons
        Idle                    : Not Active      Applications Clocks Setting : Not Active
        SW Power Cap            : Not Active      HW Slowdown                 : Not Active
        HW Thermal Slowdown     : Not Active      HW Power Brake Slowdown     : Not Active
        Sync Boost              : Not Active      SW Thermal Slowdown         : Not Active
        Display Clock Setting   : Not Active
    Clocks Event Reasons Counters
        SW Power Capping        : 10569172 us
        Sync Boost              :        0 us
        SW Thermal Slowdown     : 10569172 us
        HW Thermal Slowdown     :        0 us
        HW Power Braking        :        0 us
```

`/proc/driver/nvidia/gpus/0000:02:00.0/information`:
```
Model:          NVIDIA GeForce RTX 5090 Laptop GPU
IRQ:            16
GPU UUID:       GPU-db9eb4fa-872b-ff7c-8d4a-17b11a02d4a2
Video BIOS:     98.03.b7.00.0a
Bus Type:       PCI
DMA Size:       52 bits
DMA Mask:       0xfffffffffffff
Bus Location:   0000:02:00.0
Device Minor:   0
GPU Firmware:   610.43.03
GPU Excluded:   No
```

`/proc/driver/nvidia/gpus/0000:02:00.0/power` (kart uyanıkken):
```
Runtime D3 status:          Enabled (fine-grained)
Tegra iGPU Rail-Gating:     Disabled
Video Memory:               Active

GPU Hardware Support:
 Video Memory Self Refresh: Supported
 Video Memory Off:          Supported

S0ix Power Management:
 Platform Support:          Supported
 Status:                    Disabled

Notebook Dynamic Boost:     Supported
```

`/proc/driver/nvidia/params` (ilgili satırlar):
```
PreserveVideoMemoryAllocations: 2
EnableS0ixPowerManagement: 0
S0ixPowerManagementVideoMemoryThreshold: 256
DynamicPowerManagement: 2
DynamicPowerManagementVideoMemoryThreshold: 200
EnableGpuFirmware: 18
EnableGpuFirmwareLogs: 2
RegistryDwords: ""
RegistryDwordsPerDevice: ""
```

Sürüm bilgisi:
```
NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  610.43.03
              Release Build  (notroot@)  Mon Jul 27 14:34:21 UTC 2026
```
(Yani sürücü 27 Temmuz 2026'da derlenmiş — belgelerdeki "25 Temmuz'dan beri
sürüm değişmedi" ifadesi hâlâ 610.43.03 için geçerli.)

**Uygulama için sonuç `[ÇIKARIM]`:** dGPU telemetrisi için `libnvidia-ml.so.1`
(`/usr/lib/libnvidia-ml.so.610.43.03`, mevcut) kullan. Rust'ta `nvml-wrapper`
crate'i var, `dlopen` ile isteğe bağlı yükleme yapabilirsin — böylece Integrated
modda NVML yoksa uygulama çökmez. **Ama okuma kartı uyandırır**; telemetri
döngüsünü GPU uyanıkken yap, `power/runtime_status` `suspended` iken NVML'e
hiç dokunma. `power/runtime_status` okuması kartı uyandırmaz (belgelerde
ölçülmüş, doğru).

### 3.2 ⚠️ **ÇELİŞKİ: D3cold bu boot'ta sorunsuz çalışıyor**

Belgeler (`05-gpu-modlari.md`) diyor ki:
> RTX 50 mobil (Blackwell) + nvidia-open'da D3cold'dan çıkış bozuk. …
> **Bu kural taşıyıcı — kaldırma.**
> `02:00.0 power_state=D3hot runtime=suspended` / `00:06.2 power_state=D0
> runtime=ACTIVE %88.5 aktif`
> Hybrid'de kart zaten uyumuyor: `aktif 1341 s / askıda 10 s`

**Bugünkü ölçüm bunun tam tersi `[ÖLÇÜM]`:**

```
/etc/udev/rules.d/ içeriği : 99-asus-profil-oto.rules   (D3cold kuralı KURULU DEĞİL)
02:00.0 d3cold_allowed     : 1
02:00.1 d3cold_allowed     : 1

02:00.0 (kart)       power_state=D3cold  runtime=suspended
                     runtime_active_time=465520 ms  runtime_suspended_time=3537098 ms   (%88 askıda)
00:06.2 (üst köprü)  power_state=D3cold  runtime=suspended
                     runtime_active_time=473718 ms  runtime_suspended_time=3528910 ms

journalctl -k | grep -c 'not ready.*after resume'   →  0        (TÜM journal, 3 boot)
```

Üstelik bu oturumda **elle üç uyandırma döngüsü** yapıldı (`nvidia-smi` ile
uyandır, 12 s bekle, durumu oku):

```
wake 1: D0/active   → 12 s sonra D0/active
wake 2: D0/active   → 12 s sonra D3cold/suspended  ✔ (köprü de D3cold)
wake 3: D0/active   → 12 s sonra D0/active
kernel günlüğü: yalnız "nvidia 0000:02:00.0: Enabling HDA controller" — hata yok
```

Yani kart D3cold'a **iniyor ve geri çıkıyor**, üst köprü de **serbest kalıyor**.
Bu, belgelerdeki iki ayrı tespiti aynı anda çürütüyor:
1. "Kural olmadan kart D3cold'dan uyanamıyor" — bu boot'ta uyanıyor.
2. "Kural yüzünden üst köprü D3'e inemiyor, bu kaçınılmaz bedel" — kural yokken
   köprü de iniyor. Yani bedel **kuralın bedeliydi**, kaçınılmaz değil.

#### Bunu nasıl okumalı `[ÇIKARIM]`

Belgelerin kendi dersi burada da geçerli: *"olumsuz bir iddiayı birkaç başarılı
denemeyle çürütemezsin — özellikle arıza aralıklıysa."* Aynı şey tersine de
geçerli: **3.5 saatlik bir boot ve üç döngü, arızanın kalktığını kanıtlamaz.**

Ama şu iki şey kesin:
- Kural şu an **kurulu değil** ve sistem sağlam çalışıyor. Belgeler "kural
  taşıyıcı, kaldırma" diyor — **ama kural zaten yok.** Belge ile gerçek
  ayrışmış; hangisinin doğru olduğu değil, **belgenin güncel olmadığı** kesin.
- Ne değişti sorusu açık. Adaylar: (a) kernel 7.1.5'e geçiş, (b) supergfxd'nin
  düzgün yapılandırılması, (c) o gün kartı tutan uygulamaların (claude-desktop,
  gjs, nautilus) şimdi tutmaması. Belgelerdeki `aktif 1341 s / askıda 10 s`
  ölçümü zaten "kartı tutan süreçler var" durumunda alınmıştı — yani o ölçüm
  **D3cold arızasını değil, meşguliyeti** gösteriyor olabilir.

**Öneri:** `05-gpu-modlari.md`'deki kural bölümünü "durum değişti, yeniden ölç"
notuyla işaretle. İzleme komutu aynı kalsın:
```bash
journalctl -k | grep 'not ready.*giving up'
```

#### Upstream'de RTX 50 / Blackwell dizüstü RTD3 durumu `[KAYNAK]`

NVIDIA `open-gpu-kernel-modules` deposunda açık, ilgili sorunlar:

| issue | başlık | not |
|---|---|---|
| #905 | GPU resumes to D0 immediately after ending transition to D3Cold (RTD3) | kart D3cold'a inip hemen uyanıyor, döngü |
| #1064 | GSP heartbeat stuck at 0 since boot with S0ix power management on RTX PRO 1000 Blackwell laptop | `NVreg_EnableS0ixPowerManagement=1` ile; sürücü 595.45.04 |
| #935 | 580.82.09 — NVIDIA GeForce RTX 5090 Laptop GPU not detected | RTX 5090 Max-Q'ya özel |
| #1071 | Yet another rtd3/d3cold bug variant with Turing/580 | aynı hata sınıfı, farklı nesil |
| #818 | GPU cant go to D3cold even when no process is running | |

#1064'ten ham hata metinleri:
```
Heartbeat timed out, currentTimeMs 4239432340 heartbeat 0 heartbeatWithOffsetMs 4227261603
Attempted to process RPC event from GPU0: 0x101a during bootup without API lock
```
Kullanılan parametreler:
```
NVreg_EnableS0ixPowerManagement=1
NVreg_PreserveVideoMemoryAllocations=1
nvidia-drm modeset=1
```

**Bu, belgelerdeki "`NVreg_EnableS0ixPowerManagement=1` AÇILMAMALI" kararını
DESTEKLİYOR** — bağımsız bir Blackwell dizüstüde tam da o parametre GSP
heartbeat arızasına yol açmış. Belgenin kaynak-okuma temelli gerekçesi ayrıca
bir saha raporuyla doğrulanmış oluyor. `[ÖLÇÜM]` ile de tutarlı: bu makinede
`EnableS0ixPowerManagement: 0`, `Status: Disabled`.

### 3.3 **Dynamic Boost SBIOS tarafından kapatılıyor** — yeni bulgu

```
Tem 31 16:59:37 boogie systemd[1]: Started nvidia-powerd service.
Tem 31 16:59:37 boogie nvidia-powerd[873]: nvidia-powerd version:2.0 (build 1)
Tem 31 16:59:37 boogie nvidia-powerd[873]: DBus Connection is established
Tem 31 16:59:37 boogie nvidia-powerd[873]: ERROR! Client (presumably SBIOS) has
                                           requested to disable Dynamic Boost DC controller
```

`nvidia-powerd.service` **enabled ve çalışıyor** (3s 27dk uptime) `[ÖLÇÜM]`.
Diğer nvidia servisleri kapalı:
```
nvidia-hibernate.service               disabled
nvidia-persistenced.service            disabled
nvidia-powerd.service                  ENABLED   ← çalışıyor
nvidia-resume.service                  disabled
nvidia-suspend-then-hibernate.service  disabled
nvidia-suspend.service                 disabled
```

#### Bu bilinen ve adı konmuş bir hata `[KAYNAK]`

**NVIDIA open-gpu-kernel-modules #966**, "The Dynamic Boost feature is
unreliable" (2025-11-15, RTX 5080 Laptop, nvidia-open-dkms 580.105.08):

> When the feature is disabled at ACPI level starting the application gives an
> error *"Client (presumably SBIOS) has requested to disable Dynamic Boost DC
> controller"* and the feature is unavailable **until the daemon is restarted**.

> The correct solution would be to perform that check **when the specific ACPI
> property changes, not just at startup**, and avoid erroring at startup when it
> is not available right away.

Bildirenin notu: *"Basically all recent ASUS laptops have the ability to change
that at runtime, which is why the error occurs."*

**asusctl issue #754** (G533ZX), aynı hata, denenen ve **başarısız olan**
geçici çözümler:
```
nvidia-smi -pl 150                → "not supported in current scope"
BIOS termal politika değişiklikleri → etkisiz
AsusMuxDgpu (dGPU-only) modu        → etkisiz
sysfs: nv_dynamic_boost=25, nv_temp_target=87 → değer kabul edildi, Dynamic Boost yine kapalı
```
Sonuç: GPU 125 W'ta takılı kaldı, ilan edilen 150 W + 25 W'a çıkamadı.

**NVIDIA geliştirici forumu** (2026): RTX 5090 dizüstü, Arch Linux, kernel 7.0'a
geçince güç limiti **175 W'tan varsayılan 95 W'a** düşmüş; aynı hata satırı;
`linux-lts`'e dönünce düzelmiş; kullanıcı 2026-06-18'de *"The issue seems to
have been fixed in one of the kernel updates"* demiş.

> ⚠️ **Ama bu makinede 7.1.5'te hata HÂLÂ VAR.** Yani ya o düzeltme farklı bir
> yolu kapsıyordu, ya da GU606'nın SBIOS'u ayrı davranıyor. `[ÇIKARIM]`

#### asus-linux'un resmî Dynamic Boost kılavuzu ne diyor `[KAYNAK]`

Gereksinimler:
1. `nvidia-powerd.service` çalışıyor olmalı
2. **Güç profili "Performance" olmalı** (`asusctl profile -P Performance`)
3. `power-profiles-daemon` kurulu olmalı

> ⚠️ Bu makine ölçüm anında **`quiet` / `power-saver`** profilindeydi. Yani
> `enforced.power.limit = 55 W` (95 W varsayılana karşı) **beklenen davranış
> olabilir**, arıza olmayabilir. Ayrım yapılmadı.

#### Denenmesi gereken testler (yapılmadı — sudo gerekiyordu)

```bash
# 1) Performance profiline geç, sonra nvidia-powerd'i yeniden başlat
asusctl profile -P Performance
sudo systemctl restart nvidia-powerd
journalctl -u nvidia-powerd -b | tail -5        # ERROR satırı gitti mi?
nvidia-smi --query-gpu=enforced.power.limit --format=csv   # 55 → 95+ oldu mu?

# 2) AC/pil geçişinde tekrarla — hata "DC controller" diyor, DC = pil
```

Ayrıca `asusd.ron` içinde ilgili bir anahtar var `[ÖLÇÜM]`:
```ron
disable_nvidia_powerd_on_battery: true,
```
`[ÇIKARIM]` asusd pilde `nvidia-powerd`'i **kendisi durduruyor.** Bu, hatanın
görülme koşuluyla ilgili olabilir; uygulaman `nvidia-powerd`'i yönetecekse
asusd ile bu düğüm için de kavga eder.

#### NVML üzerinden GPU güç limiti — **gerçek ve kullanılabilir bir kol**

`asus-armoury` `nv_tgp` ENODEV verse bile, NVML'de:
```
power.min_limit     :   5.00 W
power.default_limit :  95.00 W
power.max_limit     : 160.00 W
enforced.power.limit:  55.00 W
```
`nvmlDeviceSetPowerManagementLimit()` (CLI karşılığı `nvidia-smi -pl <W>`) bu
aralıkta yazma yapar. #754'te "not supported in current scope" hatası alınmış
ama **o makinede**; burada denenmedi. `[ÇIKARIM]` Denenmeye değer, çünkü
başarılı olursa `nv_tgp`'nin ENODEV'ini tamamen dolanır.

**Kaynaklar (3):**
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/966 — Dynamic Boost SBIOS hatası
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/1064 — Blackwell S0ix GSP heartbeat
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/905 — RTD3 D3cold hemen uyanma
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/935 — RTX 5090 Laptop algılanmıyor
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/1071 — rtd3/d3cold varyantı
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/818
- https://gitlab.com/asus-linux/asusctl/-/issues/754 — G533ZX SBIOS Dynamic Boost
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/
- https://forums.developer.nvidia.com/t/dynamic-power-boost-using-nvidia-powerd-on-rtx-5090-laptop-disabled-after-updating-to-linux-kernel-7-0/368706
- https://download.nvidia.com/XFree86/Linux-x86_64/580.126.18/README/dynamicboost.html
- https://forums.developer.nvidia.com/t/support-hwmon-for-gpu-monitoring/305234 — hwmon talebi
- https://bugs.kde.org/show_bug.cgi?id=462512 — NVIDIA sensör bilgisi kaybı

---

## 4. Ekran, arka aydınlatma, HDR

### 4.1 `xe.enable_dpcd_backlight=3` — kernel kaynağındaki resmî anlamı

`drivers/gpu/drm/i915/display/intel_display_params.c` (xe aynı kodu paylaşıyor):
```c
intel_display_param_named(enable_dpcd_backlight, int, 0400,
        "Enable support for DPCD backlight control"
        "(-1=use per-VBT LFP backlight type setting [default], 0=disabled,"
        " 1=enable, 2=force VESA interface, 3=force Intel interface)");
```
`intel_display_params.h`:
```c
param(int, enable_dpcd_backlight, -1, 0600) \
```

Yani:
| değer | anlam |
|---|---|
| -1 | VBT'deki LFP backlight tipi (varsayılan) |
| 0 | kapalı |
| 1 | aç (otomatik seç) |
| 2 | **VESA** DPCD arayüzünü zorla |
| 3 | **Intel** (HDR backlight) arayüzünü zorla ← bu makinede kullanılıyor |

Belgelerdeki "3 = Intel'in DPCD backlight arayüzünü zorla" ve "isim tuzağı:
HDR backlight interface bir TCON protokolü adıdır, masaüstünün HDR'ıyla ilgisi
yok" tespitleri **kernel kaynağıyla doğrulandı**.

> Not: `.h` dosyası izni `0600` diyor, `.c` `0400`. Bu makinede gerçek izin
> `-r-------- root root` `[ÖLÇÜM]` — yani **0400, çalışma anında değiştirilemez.**
> Belgelerdeki tespit doğru.

### 4.2 Bu makinedeki ekran durumu `[ÖLÇÜM]`

```
Kernel komut satırı:
  drm.edid_firmware=eDP-1:edid/asus-atna60hu06-hdr.bin quiet nowatchdog splash
  rw rootflags=subvol=/@ root=UUID=... xe.enable_dpcd_backlight=3

backlight aygıtları:
  /sys/class/backlight/intel_backlight  type=raw  max=496  cur=246  actual=246   ← DPCD aralığı
  /sys/class/backlight/nvidia_0         type=raw  max=100  cur=100  actual=100

DRM konnektörler:
  card0-eDP-1     connected     enabled     ← Intel/xe, panel burada
  card0-DP-1      disconnected  disabled
  card0-DP-2      disconnected  disabled
  card0-HDMI-A-1  disconnected  disabled
  card1-eDP-2     disconnected  disabled    ← NVIDIA
  card1-DP-3      disconnected  disabled
  card1-HDMI-A-2  disconnected  disabled

EDID doğrulaması:
  2e4da8be54c01819c5cdb69548b8104d  /sys/class/drm/card0-eDP-1/edid
  2e4da8be54c01819c5cdb69548b8104d  /usr/lib/firmware/edid/asus-atna60hu06-hdr.bin
  → md5 aynı, zorlanan EDID yüklü ✔

monitors.xml:
  <width>2560  <height>1600  <colormode>bt2100    ← HDR modu aktif ✔

gsettings get org.gnome.mutter experimental-features → @as []
```

`max_brightness = 496` — belgelerdeki "492000 → 496 dönüşümü iş bitti demektir"
kanıtı **hâlâ geçerli, DPCD arayüzü aktif.**

`experimental-features` boş olması **sorun değil**: GNOME 48'den itibaren HDR
deneysel bayraktan çıkıp Ayarlar → Ekranlar'a taşındı. GNOME 50'de VRR ve
kesirli ölçekleme de deneysellikten çıkarıldı.

### 4.3 GNOME 50 HDR durumu `[KAYNAK]`

GNOME 50 "Tokyo", **2026-03-18** yayınlandı. Bu makinede kurulu (`50.3`).
İlgili yenilikler:
- **HDR ekran paylaşımı**: PipeWire akışları FP16/RGB10 + BT2020/PQ biçimlerini
  duyuruyor (yalnız monitör HDR modundayken).
- **`sdr-native` renk modu**: geniş renk gamlı ekranlarda SDR içeriğin doğru
  gösterimi.
- **`wp-color-management` v2** protokol desteği.
- **VRR ve kesirli ölçekleme artık deneysel değil**, uyumlu monitörlerde
  varsayılan açık.
- **X11 tamamen kaldırıldı** — GNOME 50 yalnız Wayland.

Yani HDR tarafında masaüstü olgun; bu makinedeki tek özel iş, `libdisplay-info`
panelin DisplayID bloğunu okumadığı için gereken **elle EDID zorlaması** —
bu hâlâ gerekli ve çalışıyor.

### 4.4 GU605'te aynı sorunlar — komşu modelin issue kaydı `[KAYNAK]`

| issue | model | sorun | durum |
|---|---|---|---|
| asusctl #626 | GU605MV | Hybrid modda dahili OLED parlaklığı ayarlanamıyor | kapandı; kullanıcının "çözümü" **BIOS'tan dGPU-only'ye geçmek** — yani gerçek çözüm değil |
| asusctl #683 | GU605CR | Hybrid modda parlaklık kontrolü çalışmıyor | kapandı |
| asusctl #684 | GU605CR | Hybrid modda yüksek güç tüketimi | kapandı |
| asusctl #680 | GU605 | F7 (parlaklık azalt) tuşu algılanmıyor | kapandı |
| asusctl #763 | genel | 6.3.7 regresyonu: `XF86KbdBrightnessUp/Down` artık Wayland compositor'a iletilmiyor | açık |

`[ÇIKARIM]` **GU605 ailesinde Hybrid modda parlaklık, tekrar eden bir tema.**
Bu makinede `xe.enable_dpcd_backlight=3` ile çözülmüş olması gerçek bir kazanım
— GU605 kullanıcıları çoğunlukla ya dGPU-only'ye kaçıyor ya da yaşıyor.
`i915.enable_dpcd_backlight=1` (GU605MI için önerilen değer) ile
`xe.enable_dpcd_backlight=3` farklı; sürücü ve nesil farkı var.

Bir GU605MI kullanıcısının blog kaydındaki tam parametre seti (referans için,
**bu makineye uygulanmamalı**):
```
nvidia-drm.modeset=1 i915.enable_dpcd_backlight=1
nvidia.NVreg_EnableBacklightHandler=0
nvidia.NVreg_RegistryDwords=EnableBrightnessControl=0
```
Not: `NVreg_EnableBacklightHandler` bu makinede 610.43.03 tarafından
**reddediliyor** ("unknown parameter ... ignored") — belgelerdeki tespit doğru,
o parametre artık yok.

### 4.5 Panel: ATNA60HU06 hakkında Linux-özel bilgi **yok**

Aramalarda `ATNA60HU06` için Linux/DPCD/EDID bağlamında hiçbir kayıt
bulunamadı — yalnız yedek parça satıcıları ve kardeş modeller
(`ATNA60DL01/03/04`, `ATNA60HU01`). Panel Samsung'un 16" 2560×1600 240 Hz OLED
ailesinden.

`[ÇIKARIM]` Bu, panelin Linux'ta "bilinen sorunlu" olmadığını değil, **hiç
belgelenmediğini** gösterir. Bu makinede yapılan EDID + DPCD çalışması muhtemelen
bu panel için internetteki en ayrıntılı Linux kaydıdır.

**Kaynaklar (4):**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/i915/display/intel_display_params.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/i915/display/intel_display_params.h
- https://www.phoronix.com/news/GNOME-50-Released
- https://9to5linux.com/gnome-50-release-candidate-arrives-with-hdr-screen-sharing-support
- https://ubuntuhandbook.org/index.php/2026/03/gnome-50-released/
- https://gitlab.com/asus-linux/asusctl/-/issues/626 — GU605MV OLED parlaklık
- https://gitlab.com/asus-linux/asusctl/-/issues/683 — GU605CR parlaklık
- https://gitlab.com/asus-linux/asusctl/-/issues/684 — GU605CR güç tüketimi
- https://www.ehmiiz.se/blog/linux_asus_g16_2024/ — GU605MI saha raporu

---

## 5. Ses: GU606 ailesinde açık bir upstream sorunu var

**thesofproject/linux issue #5759**: "Missing `sof-ptl-cs42l43-l3.tplg` topology
for ASUS ROG Zephyrus G16 **GU606AP** (Panther Lake + CS42L43 on link 3 +
2x CS35L56 on link 2)" `[KAYNAK]`

Aynı ailenin AP varyantı, **bu makineyle birebir aynı ses donanımı**.

Sorun:
- Kernel `intel/sof-ipc4-tplg/sof-ptl-cs42l43-l3.tplg` arıyor, hiçbir yayınlanmış
  SOF firmware sürümünde bu dosya **yok**.
- Fallback SDCA function topology'lerine düşüyor; ACPI **üç** SmartAmp fonksiyonu
  bildiriyor (iki fiziksel amfi + bir sanal), kernel yanlışlıkla
  `sof-sdca-1amp-id2.tplg` seçiyor → **mono benzeri, bozuk ses**.
- Denenen ve başarısız olan alternatifler:
  - `sof-ptl-cs42l43-agg-l3-cs35l56-l2.tplg` → ABI uyuşmazlığı (3:29:1 vs 3:23:1),
    desteklenmeyen widget tipi 27
  - `sof-ptl-cs42l43-l2-cs35l56x6-l13.tplg` → donanım düzeni uyumsuz
  - function topology'yi kapatmak → monolitik dosyalar da yükleniyor değil
- Ortam: kernel 6.17.0-22 (Ubuntu 24.04), SOF firmware 2023.12.1
- **Durum: açık, çözülmedi.**

Bu makinedeki durum `[ÖLÇÜM]`: SOF yığını yüklü ve amfiler tanınıyor —
```
snd_sof_pci_intel_ptl   (Panther Lake SOF sürücüsü)
snd_soc_cs42l43 · snd_soc_cs35l56 · snd_soc_sdca · soundwire_intel
cs35l56 sdw:0:2:01fa:3556:01:0: DSP1: Misc:
    C:\Users\czhuang\...\ASUS\GU606A\BSP2.48.2.0_FW3.13.4\Bin\260114\L\b0_df
cs35l56 sdw:0:2:01fa:3556:01:1: DSP1: Misc: ...\260114\R\b0_df
```
Yani **L ve R amfilerin ikisi de ayrı ayrı yüklendi** — GU606AP'deki mono
sorunu burada görünmüyor. `[ÇIKARIM]` Ya AX varyantının ACPI'si farklı, ya
CachyOS'un SOF firmware'i daha yeni, ya da sorun bu kernelde düzelmiş. Ses
kalitesi öznel olarak kontrol edilmedi.

**Uygulamaya etkisi: yok** (ses kapsam dışı) ama teşhis sırasında bu satırları
görürsen paniklememek için kayda geçti.

**Kaynak:** https://github.com/thesofproject/linux/issues/5759

---

## 6. ÇALIŞMAYAN ve upstream'de BİLİNEN şeyler — boşuna kod yazma listesi

### 6.1 Kesinlikle çalışmayacak (mimari sınır)

| şey | neden | kaynak |
|---|---|---|
| Linux'ta keyfi WMI DEVS/DSTS çağrısı | ASUS WMI Management GUID sysfs'te görünüyor ama metot çağırma dosyası/char device yok; `asus-wmi` `wmi_evaluate_method()`'u kernel içinden çağırıyor | belgeler, doğrulandı |
| `gpu_mux_mode` yazma | firmware'de yazma işleyicisi yok | belgeler |
| `ScreenHDRControl`, `FnLock` yazma | firmware'de no-op | belgeler |
| `FanHysteresis 0x00110034` | mainline `asus-wmi.h`'de **yok** | grep, doğrulandı |
| `CORES_* 0x001200D2/D3/D4` | mainline `asus-wmi.h`'de **yok** | grep, doğrulandı |
| Overdrive / MiniLED | panel OLED | belgeler |
| ScreenPad, AniMe, XG Mobile, TUF RGB, orta fan, per-key RGB | donanım yok | belgeler |
| `nvidia` hwmon sensörleri | NVIDIA sürücüsü hwmon kaydetmiyor (tüm platformlarda) | NVIDIA forumu #305234 |
| SST (`/dev/isst_interface`) | mobil PTL'de yok | ölçüm |
| Lid-close'da otomatik Eco | `WaitLogout` ile başlıyor, `InhibitDelayMaxSec` patlıyor | belgeler |
| `NVreg_EnableBacklightHandler` | 610.43.03'te böyle bir parametre yok | ölçüm + dmesg |
| X11 desteği (GNOME'da) | GNOME 50 X11'i tamamen kaldırdı | Phoronix |

### 6.2 Şu an çalışmıyor ama **çözülebilir** (upstream'de eksik veri)

| şey | eksik olan | çözüm |
|---|---|---|
| `ppt_pl1_spl`, `ppt_pl2_sppt`, `ppt_pl3_fppt` | `asus-armoury.h` DMI girdisi | kernel yaması (§1.1) |
| `nv_dynamic_boost`, `nv_temp_target`, `nv_tgp` | aynı | aynı yama |
| Aura efektleri (`Breathe`, `RainbowCycle`, …) | `aura_support.ron` girdisi | `/etc/asusd/asusd_user_ledmodes.ron` (§1.2) |
| `asusd`'nin `Quiet` fan eğrisi | asusd toplu düğümü kullanıyor + `Quiet` orada yok | sürücü düğümüne doğrudan (belgelerde çözüldü) |
| Dynamic Boost | `nvidia-powerd` ACPI'yi yalnız açılışta okuyor | Performance profili + servisi restart (§3.3) |

### 6.3 asusctl'in kendi **açık hataları** — uygulamanı etkileyecekler

Bu liste, "asusd üzerinden mi yoksa doğrudan sysfs mi" kararını doğrudan
etkiliyor. Hepsi OGC GitHub'da **açık**:

| # | başlık | bu makineye etkisi |
|---|---|---|
| **#149** | PPT limits silently discarded on kernels without `ppt_enabled` | **DOĞRUDAN.** Mainline `asus-armoury`'de `ppt_enabled` özniteliği **yok** (grep sıfır). asusd'nin `Tuning.enabled` bayrağını `true` yapan tek şey o öznitelik. Bu makinede `asusd.ron`'da tüm profillerin `enabled: false` olması ve günlükte `Tuning group is not enabled, skipping` çıkması **bu hatadır.** Yani PPT'yi asusd üzerinden ayarlamak **hiçbir zaman çalışmayacak.** |
| **#132** | one firmware-rejected attribute aborts ALL asus-armoury D-Bus registration (`break` should be `continue`) | `start_attributes_zbus()` içinde tek bir öznitelik hata verince **döngü kırılıyor**, tüm `xyz.ljones.AsusArmoury` arayüzü kaybolabiliyor. Tetikleyici: pilde `nv_dynamic_boost=20` firmware tarafından `EINVAL` ile reddediliyor. Ayrıca `read_dir()` sırası belirsiz olduğu için **boot'tan boot'a değişiyor** — "aralıklı" görünmesinin sebebi bu. |
| **#145** | CPU power limit settings do not take effect (MMIO RAPL) | §2.3 |
| **#196** | Fan curves for Quiet profile silently reverted to `enabled:false` on profile switch/suspend | **DOĞRUDAN.** Bu makinenin asusd günlüğü tam olarak `enabled: false` yazıyor. Kök neden dört noktada: `fan_curve_set.rs:113` (`CurveData::from_str` `enabled: false` hardcode), `lib.rs:185` (`save_fan_curve` enabled alanını da eziyor), `ctrl_platform.rs:280` (profil izleyici bayat bellek durumu uyguluyor), `fan_curve_set.rs:92` (`read_from_device` `pwmX_enable`'ı **okumuyor**). İki geçişli yazma yarışı: önce devre dışı eğriler yazılıyor (`pwmX_enable=2` → kernel **iki fanı birden** sıfırlıyor), sonra etkin olan yazılıyor → ilk fan EC'de kalıcı devre dışı kalıyor. |
| **#205** | asusd: no warning when power-profiles-daemon is running — PPD contention silently resets EPP | **DOĞRUDAN.** Belgelerdeki "ppd ÖNCE, sen SONRA yaz" kuralının upstream'deki karşılığı. asusd bunu hiç uyarmıyor. |
| **#136** | Fan curves desync from platform profile after boot | |
| **#162** | Custom fan curves not reapplied after AC power events despite remaining enabled | |
| **#153 / #767** | Battery charge limit accepted but EC does not enforce | "yazma tuttu ≠ bir şey oldu" sınıfının başka bir örneği |
| **#152** | Boot freeze on AC→battery, correlated with `nvidia_wmi_ec_backlight` crash-loop | bu makinede `nvidia_wmi_ec_backlight` yüklü ama refcount 0 |
| **#159** | rog-control-center panics on duplicate entry in `aura_support.ron` | §1.2 Yol C'nin riski |
| **#229** | rog-control-center leaks a D-Bus connection per poll and panics after ~12 minutes | **kendi GUI'n için ders**: D-Bus bağlantısını yeniden kullan, poll başına açma |
| **#235 / #242** | asusd seems to be overloading logind / replace logind polling loops with signal subscriptions | **kendi daemon'ın için ders**: logind'i poll etme, sinyale abone ol |

### 6.4 supergfxctl'in açık hataları

| # | başlık |
|---|---|
| #181 | supergfxctl 5.2.7: `nvidia_drm` hangs during shutdown/reboot |
| #174 | dGPU re-enumerates after suspend/resume in integrated mode (**zombi durum**) |
| #178 | `AsusMuxDgpu` option not detected on kernel 6.19 |
| #175 | supergfxctl blacklists proprietary Nvidia drivers when switching to Integrated, causes Nouveau issues |
| #162 | `supergfxctl -m Integrated` does not update `supergfxd.conf` |
| #158 | Backlight control breaks after mode-switch (Integrated ⇄ Hybrid) |
| #171 | Supergfxctl states that Hybrid and Integrated modes are not available |
| #176 | Fedora 43 not booting with supergfxctl set to Integrated |

**#174 ve #181, belgelerdeki "zombi GPU" ve "reboot asılıyor" gözlemlerinin
upstream'deki adlarıdır.** Yani o gözlemler tekil değil, bilinen hatalar.

**Kaynaklar (6):**
- https://github.com/OpenGamingCollective/asusctl/issues (açık issue listesi, 2026-07-31)
- https://github.com/OpenGamingCollective/asusctl/issues/149
- https://github.com/OpenGamingCollective/asusctl/issues/132
- https://github.com/OpenGamingCollective/asusctl/issues/196
- https://github.com/OpenGamingCollective/asusctl/issues/205
- https://github.com/OpenGamingCollective/asusctl/issues/229
- https://github.com/OpenGamingCollective/asusctl/issues/235
- https://gitlab.com/asus-linux/supergfxctl/-/issues

---

## 7. Benzer donanımda (GU605 / 2025 ROG) insanlar ne yapıyor, neyi başaramıyor

### 7.1 Kullanılan araç yığını

Neredeyse herkes aynı üçlüyü kuruyor:
```
asusctl + asusd            (profil, fan, Aura, batarya)
supergfxctl + supergfxd    (GPU modu)
rog-control-center          (GUI)
+ power-profiles-daemon veya TLP
+ nvidia-powerd (Dynamic Boost için)
```
Fedora/Arch tarafında `asus-linux` deposu, Ubuntu/Mint tarafında elle derleme
ya da PPA. GNOME/KDE fark etmiyor; asusd D-Bus üzerinden konuşuyor.

### 7.2 Başaramadıkları — tekrar eden temalar

1. **PPT/TDP ayarı.** En büyük şikâyet. Sebep üç katmanlı:
   (a) model `asus-armoury` DMI tablosunda yoksa hiç açılmaz;
   (b) açılsa bile asusd `ppt_enabled` olmadığı için yazmayı atlar (#149);
   (c) yazsa bile MMIO RAPL zorlamıyorsa etkisi olmaz (#145).
   → GU605CP kullanıcısı (#758) bunun **davranışsal sonucunu** da bildirmiş:
   profil değiştirip Balanced'a dönünce CPU **~20 W'ta kilitleniyor**.

   > ⚠️ **Bu makinede aynı riski taşıyor olabilirsin.** GU605CP ile aynı
   > `No matching power limits found` mesajını alıyorsun. `[ÇIKARIM]` Profil
   > geçişlerinden sonra `stress-ng` altında paket gücünü ölç; 20 W'ta
   > takılıyorsa aynı hatadasın demektir.

2. **Hybrid modda parlaklık.** (#626, #683) Çoğu kişi çözemiyor, dGPU-only'ye
   geçiyor. Bu makinede `xe.enable_dpcd_backlight=3` ile çözülmüş.

3. **Hybrid modda güç tüketimi.** (#684) dGPU'nun uyanık kalması.

4. **Aura efektleri.** Çok sayıda "keyboard backlight not working / only static"
   issue'su var (#772, #244, #225, #169, #148, #151, #765, #766, #770, #752,
   #119, #130, #778). Neredeyse hepsinin kökü aynı: `aura_support.ron`
   girdisi yok. Bakımcıların cevabı hep "veri gönderin".
   → **#772 birebir bizim durumumuz:** G614FP (Strix G16 2025), aynı
   `0b05:19b6`, CachyOS, kernel 7.0.8, "asusd starts but only lists `Static`
   effect". Yani aynı denetleyici, aynı semptom, aynı sebep.

5. **Dynamic Boost.** (#754) SBIOS kapatıyor, çözülemiyor.

6. **Fan eğrisi kalıcılığı.** (#196, #136, #162) Eğri yazılıyor, profil
   değişince ya da suspend'den dönünce sessizce kapanıyor.

7. **rog-control-center kararlılığı.** (#229, #210, #198, #751, #159) GUI
   çöküyor, D-Bus sızdırıyor, ~12 dakikada panikliyor.

### 7.3 Bu makinenin **avantajlı** olduğu noktalar

Belgelerin gösterdiği kadarıyla bu kurulum, tipik GU605 kullanıcısından
**daha ileride**:
- Parlaklık çözülmüş (`xe.enable_dpcd_backlight=3`)
- HDR çalışıyor (elle EDID + GNOME 50)
- Quiet profili sürücü düğümünden erişilebilir hâle getirilmiş
- EPP yarışı `platform_profile_linked_epp: false` ile çözülmüş
- supergfxd `hotplug_type: "Asus"` ile zombi GPU engellenmiş
- D3cold şu an sorunsuz çalışıyor

Yani **kaybedecek bir şeyin var.** Yeni uygulama bu kazanımları bozmamalı.

---

## 8. Uygulamanın mimarisine etkisi

### 8.1 Faz planını değiştiren dört madde

1. **"PPT ölü" varsayımını kaldır.** İki yol var, ikisi de bugün mümkün:
   - **Kısa yol (kernel yaması gerektirmez):** `intel-rapl:0` *ve*
     `intel-rapl-mmio:0` paket bölgelerine, `constraint_N_name` ile indeks
     çözerek yaz. Bu, `ppt_pl1_spl`/`ppt_pl2_sppt`/`ppt_pl3_fppt`'nin CPU
     tarafındaki karşılığıdır ve **bugün çalışıyor**.
   - **Uzun yol:** `asus-armoury.h`'ye GU606 girdisi ekleyip yerel kernel
     derle / upstream'e gönder. O zaman `nv_tgp` ve `nv_dynamic_boost` da açılır.

2. **Aura'yı `hidraw` fazından çıkar, veri-dosyası fazına al.** HID paket
   formatı tersine mühendisliği (belgelerdeki plan) **muhtemelen gereksiz**.
   Önce `/etc/asusd/asusd_user_ledmodes.ron` denenmeli. Bu, aylarca sürecek
   bir işi 9 satıra indirir. Tutmazsa `hidraw` planı yedekte kalsın.

3. **dGPU telemetrisi için NVML fazı ekle.** hwmon yok ama NVML var ve zengin.
   `nvml-wrapper` + `dlopen`. Aynı kütüphane **güç limiti yazma** kolunu da
   verir (`nvidia-smi -pl` karşılığı) — `nv_tgp` ENODEV'ini dolanır.

4. **`nvidia-powerd` arbitrajını mimariye kat.** Dynamic Boost açıkken GPU güç
   limiti **sürekli değişiyor** (55 W ↔ 95 W ↔ 160 W). Uygulaman sabit bir
   değer yazarsa nvidia-powerd ile kavga eder. İki seçenek: ya nvidia-powerd'i
   sen yönet (durdur/başlat), ya da GPU güç limitini hiç yazma, sadece göster.

### 8.2 Kod kurallarına eklenecekler

Belgelerdeki dört kurala **üç yeni kural**:

**5. RAPL kısıt indeksini de `name` ile çöz.**
```
YANLIŞ:  /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw
DOĞRU:   constraint_*_name dosyalarını tara, "long_term" olanı bul
```
Bu, "platform-profile-N indeksi oynuyor" kuralının powercap karşılığı. Upstream
gözden geçirmesinde açıkça söylendi (asusctl #146, Ghoul4500).

**6. Her powercap yazımını İKİ ağaca da yap** (`intel-rapl:*` ve
`intel-rapl-mmio:*`), sonra ikisini de geri oku. Hangisinin zorladığı
makineden makineye değişiyor.

**7. Toplu `platform_profile` düğümünden asla geri yazma.** `custom` dönebilir,
ve `custom` yazılamaz (`-EINVAL`).

Ve belgelerdeki iki kural şununla güçlendirilmeli:

> **"yazma tuttu ≠ bir şey oldu"** ve **"bir şey oldu ≠ öyle kaldı"**'ya
> ekle: **"kaynak öyle diyor ≠ senin makinende öyle"**. Bu araştırmada
> D3cold örneği tam bunu gösterdi — belgeler bir ölçüme dayanıyordu, ölçüm
> doğruydu, ama koşullar değişti ve sonuç tersine döndü.

### 8.3 Kendi daemon'ın için upstream'den çıkarılacak dersler

asusd'nin **açık hatalarından** doğrudan tasarım kuralları:

| asusd hatası | senin kuralın |
|---|---|
| #132: tek öznitelik hatası tüm kaydı iptal ediyor (`break`) | **Öznitelik döngüsünde asla `break` yapma.** Hatayı logla, `continue`. |
| #132: `read_dir()` sırası belirsiz → aralıklı arıza | **Dizin listelemesini her zaman sırala.** Belirsiz sıra = tekrarlanamaz hata. |
| #149: değer yazılmadan "başarılı" raporlanıyor, getter cache'ten okuyor | **Getter her zaman sysfs'ten okusun.** Cache dönmek, ölçülmemiş başarı iddiasıdır. |
| #196: `read_from_device` `pwmX_enable`'ı okumuyor | **Geri okumada her alanı oku**, sadece ilgilendiğini değil. |
| #196: iki geçişli yazma yarışı iki fanı birden sıfırlıyor | **Fan eğrisi yazımını atomik yap**: tüm fanların hem eğrisi hem `enable`'ı tek geçişte. |
| #205: ppd çalışırken uyarı yok | **Rakip daemon algıla ve uyar** (`asusd`, `ppd`, `thermald`, `tlp`, `nvidia-powerd`). |
| #229: poll başına D-Bus bağlantısı sızdırıyor | **Tek uzun ömürlü D-Bus bağlantısı.** |
| #235/#242: logind poll döngüsü | **Sinyale abone ol, poll etme.** |
| #159: veri dosyasında çift girdi panik | **Kullanıcı config'ini parse ederken panik etme**, hatayı raporla ve varsayılana düş. |

### 8.4 Ölçülecekler listesi (bu araştırmanın açtığı sorular)

Öncelik sırasıyla:

1. **`/etc/asusd/asusd_user_ledmodes.ron` ile Aura efektleri açılıyor mu?**
   (§1.2 Yol A) — en yüksek getiri/maliyet oranı.
2. **`intel-rapl-mmio:0`'a yazmak gerçekten CPU gücünü değiştiriyor mu?**
   `stress-ng` + `turbostat` ile ölç. `turbostat` kurulu değil, `linux-tools`
   gerekiyor.
3. **GU605CP'nin "20 W'ta kilitlenme" arızası bu makinede de var mı?**
   Profil geçişlerinden sonra yük altında paket gücü.
4. **Performance profili + `systemctl restart nvidia-powerd` Dynamic Boost'u
   açıyor mu?** `enforced.power.limit` 55 → 95+ oluyor mu?
5. **`nvidia-smi -pl 160` kabul ediliyor mu?** (`nv_tgp` alternatifi)
6. **`TCC Offset` (cooling_device22) yazınca ne oluyor?** Sessizlik kolu olabilir.
7. **`intel_uncore_frequency` max'ı düşürmek pil ömrüne ne katıyor?**
8. **`asus-armoury.h` yamasıyla ppt_* açılıyor mu ve yazma etkili mi?**
9. **D3cold arızası gerçekten kalktı mı?** Uzun süre `journalctl -k | grep
   'not ready.*giving up'` izle; kapak kapa-aç, suspend/resume döngüleri.
10. **`hwp_dynamic_boost=1` yapmanın etkisi.**

---

## 9. Ham veri ekleri

### 9.1 Fan eğrileri, bu boot `[ÖLÇÜM]`

`hwmon7` = `asus_custom_fan_curve`:
```
pwm1_enable = 2        (özel eğri devrede)
pwm2_enable = 2

pwm1 (CPU fanı):
  p1: temp=0   pwm=2
  p2: temp=55  pwm=12
  p3: temp=59  pwm=28
  p4: temp=63  pwm=45
  p5: temp=67  pwm=56
  p6: temp=71  pwm=86
  p7: temp=75  pwm=112
  p8: temp=79  pwm=130
```

`hwmon6` = `asus`:
```
fan1_input = 2600 rpm  (CPU)
fan2_input = 2700 rpm  (GPU)
```

asusd'nin yazdığı eğriler (günlükten, **`enabled: false` dikkat**):
```
write_profile_curve_to_platform: writing profile:(balanced),
  CurveData { fan: CPU, pwm: [2, 12, 28, 45, 56, 86, 112, 130],
              temp: [0, 55, 59, 63, 67, 71, 75, 79], enabled: false }
write_profile_curve_to_platform: writing profile:(balanced),
  CurveData { fan: GPU, pwm: [2, 12, 28, 43, 56, 81, 102, 117],
              temp: [0, 49, 53, 57, 61, 65, 68, 71], enabled: false }
```

Kernel açılışta şunu basıyor `[ÖLÇÜM]`:
```
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
```
`0x00110032` = `ASUS_WMI_DEVID_MID_FAN_CURVE` (orta fan). Bu makinede orta fan
**yok**, bu yüzden `-ENODEV`. **Gürültü, arıza değil** — CPU ve GPU eğrileri
sorunsuz kayıtlı (`asusd`: "FanCurves: found supported fancurves").

### 9.2 `/sys/devices/platform/asus-nb-wmi/` — eski (deprecated) yol `[ÖLÇÜM]`

```
boot_sound            = 0
cpufv                 = (izin engellendi)
dgpu_disable          = 0
gpu_mux_mode          = 1
nv_dynamic_boost      = 5
nv_temp_target        = 75
ppt_fppt              = 5
ppt_pl1_spl           = 5
ppt_pl2_sppt          = 5
throttle_thermal_policy = 2
platform-profile      (dizin)
hwmon  input  leds  power  driver  driver_override  modalias  subsystem  uevent
```

Kernel uyarısı:
```
asus_wmi: Accessing attributes through /sys/bus/platform/asus_wmi is deprecated
and will be removed in a future release.
Please switch over to /sys/class/firmware_attributes.
```

> Bu eski düğümlerin `ppt_*` = 5 okuması **anlamlı bir watt değeri değil**;
> DSTS'ten dönen ham durum. Yeni yol ENODEV verirken eskisinin sayı vermesi
> yanıltıcı — **uygulamanda bu yolu kullanma.**

### 9.3 `/etc/asusd/asusd.ron` tam içerik `[ÖLÇÜM]`

```ron
(
    charge_control_end_threshold: 80,
    base_charge_control_end_threshold: 80,
    disable_nvidia_powerd_on_battery: true,
    ac_command: "",
    bat_command: "",
    platform_profile_linked_epp: false,
    platform_profile_on_battery: Quiet,
    change_platform_profile_on_battery: false,
    platform_profile_on_ac: Performance,
    change_platform_profile_on_ac: false,
    profile_quiet_epp: Power,
    profile_balanced_epp: BalancePower,
    profile_custom_epp: Performance,
    profile_performance_epp: Performance,
    ac_profile_tunings: {
        Balanced:    ( enabled: false, group: {}, ),
        Custom:      ( enabled: false, group: {}, ),
        Performance: ( enabled: false, group: {}, ),
    },
    dc_profile_tunings: {
        Performance: ( enabled: false, group: {}, ),
        Custom:      ( enabled: false, group: {}, ),
        Balanced:    ( enabled: false, group: {}, ),
    },
    armoury_settings: {},
)
```

`enabled: false` × 6 → asusd günlüğündeki
`[DEBUG asusd::asus_armoury] Tuning group is not enabled, skipping`
satırlarının kaynağı. asusctl #149'un tarif ettiği durum birebir bu.

### 9.4 asusd'nin sürekli bastığı hata (normal gürültü) `[ÖLÇÜM]`

Her profil değişiminde altı satır:
```
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'nv_dynamic_boost':
        Zbus(FDO(Failed("Could not read current value")))
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'ppt_pl3_fppt': ...
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'nv_temp_target': ...
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'nv_tgp': ...
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'ppt_pl1_spl': ...
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'ppt_pl2_sppt': ...
[ERROR asusd::ctrl_platform] Failed to emit armoury updates after profile change: ...
```
Kök neden §1.1. **DMI yaması bu gürültüyü de susturur.**

### 9.5 Yüklü Intel/güç ile ilgili çekirdek modülleri `[ÖLÇÜM]`

```
intel_rapl_msr             intel_rapl_common          processor_thermal_rapl
processor_thermal_device   processor_thermal_device_pci
processor_thermal_mbox     processor_thermal_rfim
processor_thermal_wt_req   processor_thermal_wt_hint
processor_thermal_power_floor  processor_thermal_soc_slider
platform_temperature_control   int340x_thermal_zone
int3400_thermal            int3403_thermal            acpi_thermal_rel
intel_tcc_cooling          intel_powerclamp
intel_uncore_frequency     intel_uncore_frequency_common
intel_uncore               intel_cstate               intel_pmc_core
intel_pmc_ssram_telemetry  pmt_telemetry              intel_vsec
intel_hid                  intel_ish_ipc              intel_ishtp
intel_lpss  intel_lpss_pci  spi_intel  spi_intel_pci
intel_vpu                  pinctrl_intel_platform
asus_wmi (sparse_keymap ile)
```

Ses (Panther Lake SOF):
```
snd_sof_pci_intel_ptl  ← Panther Lake
snd_sof_pci_intel_lnl · snd_sof_pci_intel_mtl (bağımlılık zinciri)
snd_soc_cs42l43 · snd_soc_cs42l43_sdw · snd_soc_cs35l56
snd_soc_sdca · snd_soc_acpi_intel_sdca_quirks · soundwire_intel · soundwire_bus
```

### 9.6 Kernel config ilgili satırlar `[ÖLÇÜM]`

```
CONFIG_X86_INTEL_PSTATE=y
CONFIG_INTEL_HFI_THERMAL=y
CONFIG_INTEL_RAPL=m
CONFIG_INTEL_RAPL_CORE=m
CONFIG_INTEL_RAPL_TPMI=m
CONFIG_INTEL_SPEED_SELECT_TPMI=m
CONFIG_INTEL_SPEED_SELECT_INTERFACE=m
CONFIG_INTEL_UNCORE_FREQ_CONTROL=m
CONFIG_INTEL_UNCORE_FREQ_CONTROL_TPMI=m
CONFIG_DRM_XE=m
CONFIG_DRM_XE_DISPLAY=y
CONFIG_DRM_XE_DP_TUNNEL=y
CONFIG_DRM_XE_GPUSVM=y
CONFIG_DRM_XE_PAGEMAP=y
CONFIG_DRM_XE_FORCE_PROBE=""
```

### 9.7 Kurulu olmayan ama işe yarayabilecek araçlar `[ÖLÇÜM]`

```
thermald    → kurulu değil    (HFI olaylarını tüketen tek standart daemon)
turbostat   → kurulu değil    (linux-tools; RAPL etkisini ölçmenin doğru yolu)
powertop    → kurulu değil
tlp         → kurulu değil    (ppd ile çakışır, kurma)
x86_energy_perf_policy → yok
intel_gpu_top → yok
```

`turbostat` olmadan "RAPL yazması etki etti mi" sorusunu doğru cevaplayamazsın.
**`linux-tools` kurulumu 2. sıradaki ölçüm için ön koşul.**

---

## 10. Tüm kaynaklar (toplu)

**Kernel kaynak kodu (torvalds/linux master, 2026-07-31'de çekildi):**
- `drivers/platform/x86/asus-armoury.c` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.c
- `drivers/platform/x86/asus-armoury.h` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h
- `include/linux/platform_data/x86/asus-wmi.h` — https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
- `arch/x86/include/asm/intel-family.h` — https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/include/asm/intel-family.h
- `arch/x86/include/asm/msr-index.h` — https://raw.githubusercontent.com/torvalds/linux/master/arch/x86/include/asm/msr-index.h
- `drivers/powercap/intel_rapl_msr.c` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/powercap/intel_rapl_msr.c
- `drivers/powercap/intel_rapl_common.c` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/powercap/intel_rapl_common.c
- `drivers/cpufreq/intel_pstate.c` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/cpufreq/intel_pstate.c
- `drivers/acpi/platform_profile.c` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c
- `drivers/gpu/drm/i915/display/intel_display_params.c` / `.h` — https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/i915/display/intel_display_params.c
- `drivers/thermal/intel/Kconfig` — https://github.com/torvalds/linux/blob/master/drivers/thermal/intel/Kconfig

**asusctl / supergfxctl:**
- https://gitlab.com/asus-linux/asusctl — eski ana depo (son etkinlik 2026-06-02)
- https://github.com/OpenGamingCollective/asusctl — **yeni ana depo** (6.3.11, 2026-07-29)
- https://gitlab.com/asus-linux/asusctl/-/raw/main/README.md — OGC taşınma notu
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/aura_detection.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/data/aura_support.ron
- https://raw.githubusercontent.com/opengamingcollective/asusctl/main/rog-aura/data/aura_support.ron
- https://gitlab.com/asus-linux/supergfxctl
- https://gitlab.com/asus-linux/supergfxctl/-/issues

**asusctl issue'ları (GitHub/OGC):**
- #132 https://github.com/OpenGamingCollective/asusctl/issues/132
- #145 https://github.com/OpenGamingCollective/asusctl/issues/145
- #146 https://github.com/OpenGamingCollective/asusctl/pull/146
- #149 https://github.com/OpenGamingCollective/asusctl/issues/149
- #159 https://github.com/OpenGamingCollective/asusctl/issues/159
- #196 https://github.com/OpenGamingCollective/asusctl/issues/196
- #205 https://github.com/OpenGamingCollective/asusctl/issues/205
- #229 https://github.com/OpenGamingCollective/asusctl/issues/229
- #235 https://github.com/OpenGamingCollective/asusctl/issues/235
- #236 https://github.com/OpenGamingCollective/asusctl/issues/236 (GU605CX 175W VBIOS)
- #242 https://github.com/OpenGamingCollective/asusctl/issues/242

**asusctl issue'ları (GitLab, arşiv):**
- #564 https://gitlab.com/asus-linux/asusctl/-/issues/564 (PPT veri toplama)
- #626 https://gitlab.com/asus-linux/asusctl/-/issues/626 (GU605MV parlaklık)
- #661 https://gitlab.com/asus-linux/asusctl/-/issues/661 (GU605CW slash)
- #683 https://gitlab.com/asus-linux/asusctl/-/issues/683 (GU605CR parlaklık)
- #684 https://gitlab.com/asus-linux/asusctl/-/issues/684 (GU605CR güç)
- #754 https://gitlab.com/asus-linux/asusctl/-/issues/754 (Dynamic Boost SBIOS)
- #758 https://gitlab.com/asus-linux/asusctl/-/issues/758 (**GU605CP 20W kilit**)
- #772 https://gitlab.com/asus-linux/asusctl/-/issues/772 (**0b05:19b6 sadece Static**)

**NVIDIA:**
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/966 (Dynamic Boost SBIOS)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/1064 (Blackwell S0ix GSP)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/905 (RTD3 D3cold)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/935 (RTX 5090 Laptop)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/1071
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/818
- https://forums.developer.nvidia.com/t/dynamic-power-boost-using-nvidia-powerd-on-rtx-5090-laptop-disabled-after-updating-to-linux-kernel-7-0/368706
- https://forums.developer.nvidia.com/t/support-hwmon-for-gpu-monitoring/305234
- https://download.nvidia.com/XFree86/Linux-x86_64/580.126.18/README/dynamicboost.html
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/

**Ses:**
- https://github.com/thesofproject/linux/issues/5759 (GU606AP topology)

**Panther Lake / Intel:**
- https://www.phoronix.com/news/Intel-Disabling-DCC-PTL
- https://windowsnews.ai/article/intels-panther-lake-xe3-graphics-will-dynamically-throttle-display-bandwidth-in-linux-73.440844
- https://www.linuxjournal.com/content/linux-kernel-614-leap-forward-intel-and-amd-cpu-support
- https://lwn.net/Articles/880587/ (HFI)
- https://www.phoronix.com/news/Intel-HFI-Thermal-Linux-5.18
- https://www.notebookcheck.net/Intel-Core-Ultra-9-386H-Processor-Benchmarks-and-Specs.1196560.0.html
- https://www.ultrabookreview.com/74624-intel-panther-lake-laptops/
- https://en.wikipedia.org/wiki/Panther_Lake_(microprocessor)

**Model / donanım:**
- https://www.ultrabookreview.com/74177-asus-rog-zephyrus-g16-gu606/
- https://www.ultrabookreview.com/75392-asus-rog-zephyrus-g16-gu606-review/
- https://rog.asus.com/us/laptops/rog-zephyrus/rog-zephyrus-g16-2026/spec/
- https://www.notebookcheck.net/Asus-ROG-Zephyrus-G16-GU606.1240833.0.html

**Phoronix — asus-armoury model eklemeleri:**
- https://www.phoronix.com/news/Linux-7.0-rc6-More-Platform-Drv (2026-03-25)
- https://www.phoronix.com/news/ASUS-Armoury-More-Linux-7.0-HW (2026-04-09)

**GNOME:**
- https://www.phoronix.com/news/GNOME-50-Released
- https://9to5linux.com/gnome-50-release-candidate-arrives-with-hdr-screen-sharing-support
- https://ubuntuhandbook.org/index.php/2026/03/gnome-50-rc-sdr-native-color-mode/

**ArchWiki:**
- https://wiki.archlinux.org/title/ASUS_ROG_Zephyrus_G16_(2023)_GU603 (GU605/GU606 sayfası **yok**)
- https://wiki.archlinux.org/title/ASUS_Linux
- https://wiki.archlinux.org/title/Asusctl

**Saha raporları:**
- https://www.ehmiiz.se/blog/linux_asus_g16_2024/ (GU605MI)

---

*Bu dosya 2026-07-31'de üretildi. Sürümler değiştiyse önce yeniden ölç.*
