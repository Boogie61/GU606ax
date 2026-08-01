# 04 — Aura RGB klavye HID protokolü (0b05:19b6, ITE 8910) — GU606AX

> Araştırma tarihi: **2026-07-31**
> Hedef cihaz: `/dev/hidraw3`, `0b05:19b6`, `ITE Tech. Inc. ITE Device(8910)`
> Makine: ASUS ROG Zephyrus G16 **GU606AX**, CachyOS, kernel 7.1.5-1-cachyos,
> asusctl paketi 6.3.10-1 (ikili `asusd` kendini **v6.3.9** olarak bildiriyor).
>
> Bu dosya **arşivdir.** Ham baytlar, kod parçaları ve tablolar kısaltılmadan
> konmuştur. Her bölümün sonunda kaynak URL'leri var.

---

## 0. ÖZET

**Kök neden bulundu ve ölçüldü.** `asusd`'nin "Aura tek modlu" davranışı
donanım sınırı değil, tek bir eksik veri satırı:

```
Tem 31 16:59:38 boogie asusd[1011]:
  [WARN  rog_aura::aura_detection] the aura_support.ron file has no entry
  for this model: GU606AX, 19b6. Using a default
```

`aura_support.ron` içinde `GU606` yok (GU603/GU604/GU605 var). Eşleşme
bulunamayınca `LedSupportFile::match_device()` bir varsayılan üretiyor:
`basic_modes: vec![AuraModeNum::Static]`. `SupportedBasicModes=[0]` işte bu.

**En önemli beş bulgu:**

1. **`/etc/asusd/asusd_user_ledmodes.ron` hâlâ canlı bir geçersiz kılma
   yoludur.** Kurulu `asusd` ikilisinin içinde bu yol string olarak duruyor
   (`strings /usr/bin/asusd | grep asusd_user_ledmodes` → var) ve kod bu
   dosyayı `aura_support.ron`'dan **ÖNCE** yükleyip **ÖNCE** eşleştiriyor.
   Mevcut belgelerde "ARTIK YOK" yazıyor — bu **yanlış**: dosya otomatik
   *üretilmiyor*, ama okunuyor. `aura_19b6.ron`'u elle düzenlemek işe
   yaramaz (asusd `builtins` haritasını her açılışta yeniden üretip
   üzerine yazıyor — kod aşağıda), **`asusd_user_ledmodes.ron` yazmak
   işe yarar.**

2. **hidraw'a `write()` ile FEATURE report gönderilmez.** Bu makinede
   USB cihazın **interrupt OUT endpoint'i YOK** (yalnız `ep_81` IN var,
   ölçüldü). Bu yüzden `write(/dev/hidraw3, ...)` çekirdek içinde
   `SET_REPORT(Output)` kontrol transferine düşüyor. Rapor tanımlayıcısında
   **0x5A raporunun OUTPUT karşılığı hiç yok** (yalnız FEATURE 62 bayt).
   Yani parlaklık paketi (`5a ba c5 c4 ..`) `write()` ile **gönderilemez**,
   `HIDIOCSFEATURE` ioctl'i şart. 0x5D raporunun hem OUTPUT (127 bayt) hem
   FEATURE (127 bayt) hali var, ikisi de kullanılabilir.

3. **`asusd`'nin `DirectAddressingRaw`'ı neden sessizce ölü olduğu
   anlaşıldı.** İki ayrı hata birikiyor: (a) asusd init paketini
   `5d bc 00 …` diye gönderiyor, G-Helper ise modern cihazlarda
   `5d bc 01` gönderiyor; (b) asusd `write_effect_block()` yolunda
   paketleri **doldurmuyor** (`write_effect_and_apply` yolunda 64 bayta
   dolduruyor ama direct yolunda dolgusuz yazıyor). Kullanıcının
   gönderdiği 3/36/90 baytlık paketler bu yüzden yutulmuş.

4. **Cihaz kendi yeteneklerini söylüyor.** G-Helper'ın `AuraProbe`
   dizisi (`5d b9` → `5d "ASUS Tech.Inc."` → `5d 05 20 31 00 20`, ardından
   `GET_FEATURE(0x5d)`) bir yetenek bloğu döndürüyor: bayt[9] = arka
   aydınlatma tipi (0x02 MultiZone / 0x03 PerKey / 0x04 SingleZone),
   bayt[13] = bölge bit maskesi (logo/lightbar/rearglow/vcut), bayt[14] =
   özellik bitleri, bayt[17] = aile (0x04 = Zephyrus). **Bu, statik
   veritabanına gerek bırakmayan çalışma zamanı sorgusudur ve uygulamanın
   temel taşı olmalıdır.**

5. **`asusd` cihazı özel (exclusive) açmıyor.** `HidRaw` yalnız
   `OpenOptions::new().write(true)` yapıyor; çekirdekte `hidraw_open()`
   çoklu açılışa izin veriyor (refcount). Yani aynı anda yazabilirsiniz —
   ama asusd **boot'ta, reload'da ve uykudan dönüşte** kendi modunu geri
   yazıyor. Kavga penceresi budur.

**Bölge sayısı:** ASUS'un GU606 ürün sayfası ve asusctl'in GU603/GU604/GU605
girdileri (`advanced_type: Zoned([SingleZone])`) **tek bölge (single-zone)
RGB** diyor. Kesin doğrulama runtime probe ile yapılmalı (bkz. §7).

---

## 1. BU MAKİNEDE ÖLÇÜLENLER (ham)

### 1.1 hidraw envanteri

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
      HID_NAME=ASUF1209:00 2808:0219   (i2c dokunmatik yüzey — LED yok)
```

İzinler:

```
crw------- 1 root root 243, 3 Tem 31 17:08 /dev/hidraw3
```

### 1.2 USB ağacı — TEK arayüz, TEK endpoint

```
DEV: /sys/bus/usb/devices/3-4/
idVendor         0b05
idProduct        19b6
manufacturer     ITE Tech. Inc.
product          ITE Device(8910)
bcdDevice        000e          ← firmware rev 0.14
serial           (boş)
version          2.00
speed            12            ← USB Full Speed
bNumInterfaces   1

--- interfaces:
/sys/bus/usb/devices/3-4/3-4:1.0   class=03 num=00 proto=01 driver=usbhid

--- endpoints:
/sys/bus/usb/devices/3-4/3-4:1.0/ep_81: addr=81 type=Interrupt maxpkt=0040 int=4ms
```

> **KRİTİK:** yalnızca `ep_81` (Interrupt **IN**) var. **Interrupt OUT
> endpoint YOK.** Bunun sonucu §4'te.

### 1.3 HID rapor tanımlayıcısı — ham baytlar (418 bayt)

Kaynak: `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`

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

Ayrıştırılmış hâli (bayt cinsinden, **rapor kimliği baytı hariç**):

| UsagePage | ReportID | Tip     | bit | adet | **bayt** | bayrak |
|-----------|----------|---------|-----|------|----------|--------|
| 0xff89    | **0xa5** | FEATURE | 8   | 62   | **62**   | 0x0    |
| 0xff89    | 0x05     | INPUT   | 1   | 8    | 1        | 0x6    |
| 0xff82    | 0xc1     | FEATURE | 8   | 60   | 60       | 0x2    |
| 0xff82    | 0xc1     | INPUT   | 8   | 16   | 16       | 0x2    |
| 0xff82    | 0xc1     | OUTPUT  | 8   | 60   | 60       | 0x2    |
| 0xff82    | 0xc2     | INPUT   | 8   | 16   | 16       | 0x2    |
| 0xff82    | 0xc2     | OUTPUT  | 8   | 16   | 16       | 0x2    |
| 0x07      | 0x01     | INPUT   | …   | …    | (klavye) | …      |
| **0xff31**| **0x5a** | INPUT   | 8   | 1    | **1**    | 0x0    |
| **0xff31**| **0x5a** | FEATURE | 8   | 62   | **62**   | 0x0    |
| **0xff31**| **0x5d** | INPUT   | 8   | 32   | **32**   | 0x0    |
| **0xff31**| **0x5d** | FEATURE | 8   | 127  | **127**  | 0x0    |
| **0xff31**| **0x5d** | OUTPUT  | 8   | 127  | **127**  | 0x2    |
| 0x0c      | 0x02     | INPUT   | 16  | 1    | 2        | 0x0    |
| 0x01      | 0x03     | INPUT   | …   | …    | …        | …      |
| 0x09/0x01 | 0x06     | INPUT   | …   | …    | (fare)   | …      |

**Sonuçlar (bu makine için kesin):**

* Rapor **0x5A**: yalnızca `INPUT 1` + `FEATURE 62`. **OUTPUT YOK.**
  → 0x5A paketleri **sadece** `HIDIOCSFEATURE` ile gönderilir.
  Toplam tampon = **1 + 62 = 63 bayt**.
* Rapor **0x5D**: `INPUT 32` + `FEATURE 127` + `OUTPUT 127`.
  → 0x5D paketleri hem `write()` (output) hem `HIDIOCSFEATURE` ile
  gönderilebilir. Toplam tampon = **1 + 127 = 128 bayt**.
* Rapor **0xA5** (FEATURE 62): kullanımı bilinmiyor. `asusd`,
  `hid-asus` ve G-Helper'ın hiçbiri dokunmuyor. Muhtemelen ITE'nin
  kendi firmware/DFU kanalı — **KURCALAMA.**
* Rapor **0xC1/0xC2** (0xff82 sayfası): bilinmiyor. `hid-asus`'ta da yok.

### 1.4 Kararlı cihaz yolları (hidrawN kayabilir!)

```
/dev/hidraw3
/dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-hidraw          ← BUNU KULLAN
/dev/input/by-path/pci-0000:00:14.0-usb-0:4:1.0-hidraw
/dev/input/by-path/pci-0000:00:14.0-usbv2-0:4:1.0-hidraw
sysfs: /sys/devices/pci0000:00/0000:00:14.0/usb3/3-4/3-4:1.0/0003:0B05:19B6.0001/hidraw/hidraw3
```

### 1.5 asusd'nin bu makinedeki canlı çıktısı (kök neden kanıtı)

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

D-Bus tarafı:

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
.SupportedBasicModes property au               1 0      ← TEK eleman
.SupportedBasicZones property au               0
.SupportedBrightness property au               4 0 1 2 3
.SupportedPowerZones property au               1 1      ← [Keyboard]
```

### Kaynaklar (§1)
* Ölçüm: bu makine, 2026-07-31 (sysfs / udevadm / journalctl / busctl)
* `/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor`

---

## 2. 0x19B6 NEDİR — kimlik zinciri

### 2.1 Linux çekirdeği: `hid-asus`

`drivers/hid/hid-ids.h`:

```c
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD1             0x1854
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD2             0x1837
#define USB_DEVICE_ID_ASUSTEK_ROG_KEYBOARD3             0x1822
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD         0x1866
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2        0x19b6   /* ← BİZ */
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_FOLIO             0x1a30
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_LIGHTBAR          0x18c6
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY             0x1abe
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY_X           0x1b4c
#define USB_DEVICE_ID_ASUSTEK_ROG_CLAYMORE_II_KEYBOARD  0x196b
#define USB_DEVICE_ID_ASUSTEK_FX503VD_KEYBOARD          0x1869
```

`drivers/hid/hid-asus.c` cihaz tablosu:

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
> `QUIRK_HID_FN_LOCK` **sürpriz**: mevcut belgelerde "FnLock yazma yolu
> no-op" yazıyor — o WMI yolu için doğru, ama **HID yolu var** (bkz. §5.9).

`modinfo hid_asus` (bu makinede, ölçüldü) — `19B6` alias listede:

```
alias: hid:b0003g*v00000B05p000019B6
```

### 2.2 asusctl / rog-aura sınıflandırması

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
            "19b6" | "1a30" => Self::LaptopKeyboard2021,      // ← BİZ
            _ => Self::Unknown,
        }
    }
}
```

Doğrulandı: D-Bus `DeviceType = 0` = `LaptopKeyboard2021`.

### 2.3 G-Helper (Windows referansı)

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

`0x19b6` ana Aura cihazı olarak listede.

### 2.4 OpenRGB — **19b6 DESTEKLENMİYOR**

`Controllers/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp`
içindeki tüm PID `#define`'ları tarandı. **`0x19B6` yok.** Listedeki
klavyeler harici (Strix Flare/Scope/Claymore/Azoth, TUF K1/K3/K5/K7) ve
farklı bir protokol kullanıyor (rapor kimliği 0x00, komut 0x51/0x12).

En yakın akraba OpenRGB'de var: **ROG Ally (`0x1ABE`)** —
`AsusROGAllyController` **aynı 0x5A/0x5D + 0xB3/0xB4/0xB5 protokolünü**
kullanıyor (§5'te tam kod). Bu, protokol ailesinin bağımsız doğrulaması.

OpenRGB PID listesi (tam, referans olsun diye):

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

### Kaynaklar (§2)
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-ids.h
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-asus.c
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/lib.rs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/AsusHid.cs
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusAuraUSBControllerDetect.cpp

---

## 3. HANGİ ARAÇ NASIL YAZIYOR — dört bağımsız uygulama

| Araç | Taşıma | 0x5A paketleri | 0x5D paketleri | Dolgu |
|---|---|---|---|---|
| **asusd** (rog-platform) | `write()` → hidraw | *kullanmıyor* (parlaklık sysfs LED sınıfından) | `write()` = SET_REPORT(**Output**) | efekt yolunda **64 bayt**, direct yolunda **dolgu yok** |
| **rogauracore** | libusb `control_transfer` | `bmRequestType=0x21, bRequest=9, wValue=0x035d` | aynı | sabit **17 bayt** |
| **G-Helper** | HidSharp | `stream.SetFeature()` = **FEATURE** | `stream.Write()` = **Output**, per-key için `SetFeature` | `GetMaxFeatureReportLength()` kadar |
| **OpenRGB (Ally)** | hidapi | `hid_send_feature_report` | `hid_send_feature_report` | sabit **64 bayt** |
| **hid-asus (kernel)** | `hid_hw_raw_request` | `HID_FEATURE_REPORT / SET_REPORT` | (0x5d/0x5e sadece el sıkışma) | paket uzunluğu kadar |

### 3.1 asusd — `rog-platform/src/hid_raw.rs` (tam)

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

Cihaz açılışı (**exclusive DEĞİL**):

```rust
    file: RefCell::new(OpenOptions::new().write(true).open(dev_node)?),
```

### 3.2 Çekirdek: `write()` ne yapıyor — `drivers/hid/hidraw.c`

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

Bu makinede interrupt OUT endpoint olmadığı için `__hid_hw_output_report`
→ `-ENOSYS` → **SET_REPORT(Output) kontrol transferi**. Yani asusd'nin
`write()`'ı fiilen `bmRequestType=0x21, bRequest=0x09, wValue=0x025D`
(rapor tipi 2 = Output) yapıyor.

**Sonuç:** 0x5A için rapor tanımlayıcısında Output yok →
`write([0x5a, ...])` **büyük olasılıkla firmware tarafından yok sayılır
veya STALL alır.** 0x5A daima `HIDIOCSFEATURE` ile gönderilmelidir.

### 3.3 rogauracore — kontrol transferi (tam)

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

`wValue = 0x035d` → **rapor tipi 3 = FEATURE**, rapor kimliği `0x5D`.
(rogauracore 0x5A paketlerinde de aynı `wValue`'yu kullanıyor; bu bir
tutarsızlık ama eski cihazlarda çalışıyor.)

### 3.4 hidraw çoklu açılış (kavga var mı?)

`hidraw_open()` refcount tabanlı, exclusive değil:

```c
	dev = hidraw_table[minor];
	if (!dev->open++) {
		err = hid_hw_power(dev->hid, PM_HINT_FULLON);
		...
		err = hid_hw_open(dev->hid);
```

→ `asusd` açıkken sizin de açmanız serbest.

### 3.5 ioctl referansı — `include/uapi/linux/hidraw.h`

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

### Kaynaklar (§3)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/hid_raw.rs
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/include/uapi/linux/hidraw.h
* https://raw.githubusercontent.com/wroberts/rogauracore/master/src/rogauracore.c

---

## 4. TAVSİYE EDİLEN TAŞIMA (bu makine için)

```
0x5A paketleri  →  ioctl(fd, HIDIOCSFEATURE(63),  buf)   buf[0]=0x5A, toplam 63 bayt
0x5D paketleri  →  ioctl(fd, HIDIOCSFEATURE(128), buf)   buf[0]=0x5D, toplam 128 bayt
                   (alternatif: write(fd, buf, 64)  — asusd'nin yaptığı, ÇALIŞTIĞI ölçüldü*)
0x5D okuma      →  ioctl(fd, HIDIOCGFEATURE(128), buf)   buf[0]=0x5D önceden yazılır
```

\* **CIKARIM (güçlü):** kullanıcı `asusctl aura effect static -c RENK`'in
çalıştığını ölçtü. asusd bu yolda **64 baytlık `write()`** yapıyor
(kod §5.2'de). Yani `SET_REPORT(Output, 0x5D, 64 bayt)` bu firmware'de
kabul ediliyor — rapor tanımlayıcısı 127 bayt dese de kısa yazım geçiyor.
Yine de kendi uygulamanda **128 bayta doldurmak** daha güvenli, çünkü
tanımlayıcı öyle diyor ve G-Helper `GetMaxFeatureReportLength()` kadar
dolduruyor.

**Neden dolgu önemli:** asusd kaynak kodundaki yorum (`asusd/src/aura_laptop/mod.rs`):

```rust
            // Some keyboard controllers (e.g. G533QS firmware) silently drop
            // short HID writes and only honour packets matching the OUTPUT
            // report size declared in the HID descriptor (64 bytes for the
            // 0x5d report). Pad effect/SET/APPLY here so we keep working on
            // newer Strix/Zephyrus models without regressing older laptops.
            const PADDED_LEN: usize = 64;
```

> **ÇELİŞKİ:** yorum "64 bytes for the 0x5d report" diyor. **Bu makinede
> 0x5D OUTPUT raporu 127 bayt** (ölçüldü, §1.3). Model farkı: G533QS
> (2020 Strix SCAR 15) ile GU606AX (2026 Zephyrus) farklı ITE MCU'lar.
> Yorum G533QS için doğru, bizim için değil.

---

## 5. HAM PAKET FORMATLARI

Tüm paketlerde `buf[0]` = rapor kimliği. Aşağıdaki indeksler **rapor
kimliği dahil** (yani `buf[0]` = 0x5D veya 0x5A).

### 5.1 Init / el sıkışma

**a) Çekirdeğin yaptığı (hid-asus, probe sırasında):**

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

`asus_kbd_set_report` daima FEATURE:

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

> **Yani boot'ta çekirdek 0x5A, 0x5D ve 0x5E için el sıkışmayı zaten
> yapıyor.** Uygulamanın tekrar yapmasına gerek yoktur; ama zararı da yok
> (idempotent).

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
// WriteInput => stream.SetFeature(payload)  (FEATURE, GetMaxFeatureReportLength() kadar dolgulu)
```

**d) OpenRGB (ROG Ally) — 0x5D üzerinden, önce 0xB9:**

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

**Bayt tablosu — init:**

| ofset | 0x5A yolu | 0x5D yolu (Ally/G-Helper probe) |
|---|---|---|
| 0 | `0x5A` | `0x5D` |
| 1..14 | `"ASUS Tech.Inc."` | `"ASUS Tech.Inc."` |
| 15 | `0x00` | `0x00` |
| — | ayrıca ön-hazırlık: — | `0x5D 0xB9` (önce gönderilir) |

### 5.2 Yerleşik efekt (builtin mode) paketi — `0xB3`

Kanonik, `rog-aura/src/builtin_modes.rs` yorumundan **aynen**:

```
/// Byte structure where colour is RGB, one byte per R, G, B:
/// | 0 | 1 | 2   | 3   | 4, 5, 6 | 7    | 8        | 9 | 10, 11, 12|
/// |---|---|-----|-----|---------|------|----------|---|-----------|
/// |5d |b3 |Zone |Mode |Colour 1 |Speed |Direction |00 |Colour 2   |
```

Rust üretici (aynen):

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

Doğrulama testleri (aynen, asusctl birim testinden):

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

G-Helper'ın aynı paketi (bayt 9'u **kullanıyor**):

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

rogauracore da bayt 9'u kullanıyor:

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
    m[9] = 1;                                     /* ← bayt 9 = 1 */
    m[10] = args->colors[1].nRed;
    m[11] = args->colors[1].nGreen;
    m[12] = args->colors[1].nBlue;
}

void
single_colorcycle(Arguments *args, Messages *outputs) {
    uint8_t *m = outputs->messages[0];
    initMessage(m);
    m[3] = 2;
    m[4] = 0xff;              /* renk döngüsünde R=0xff sabit */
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

**Bayt 9 özeti (üç kaynak, üç davranış):**

| kaynak | bayt 9 |
|---|---|
| asusctl / rog-aura | daima `0x00` |
| rogauracore | Breathe'de `0x01`, diğerlerinde `0x00` |
| G-Helper | renk siyahsa `0xFF` (rastgele renk bayrağı), Breathe ise `0x01`, aksi `0x00` |

**CIKARIM:** bayt 9 = "rastgele renk / ikinci renk etkin" bayrağı.
`0x01` = ikinci rengi kullan (Breathe), `0xFF` = rastgele renk üret.
asusctl bunu hiç kullanmadığı için asusctl'de Breathe iki renkli
çalışmayabilir. Uygulamanda G-Helper'ın kuralını kullan.

### 5.3 SET (`0xB5`) ve APPLY/SAVE (`0xB4`)

**asusctl — `rog-aura/src/usb.rs` (dosyanın TAMAMI, 261 bayt):**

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
    // UpdateDevice sonunda:
    usb_buf[0x00]   = 0x5A;   usb_buf[0x01]   = 0xB5;   hid_send_feature_report(dev, usb_buf, 64);

void ROGAllyController::SaveMode()
{
    usb_buf[0x00]   = 0x5A;   usb_buf[0x01]   = 0xB4;   hid_send_feature_report(dev, usb_buf, 64);
}
```

**Gönderim sırası — üç kaynak da aynı:**

```
1) efekt paketi   5d b3 ...
2) SET            5d b5 00 00 00 ...
3) APPLY/SAVE     5d b4 ...        ← asusd yorumu: "Changes won't persist unless apply is set"
```

asusd'nin tam yazma bloğu (`asusd/src/aura_laptop/mod.rs`, aynen):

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

> **UYARI:** `0xB4` "kalıcı kaydet" (flash yazımı). Her renk değişiminde
> göndermek MCU flash'ını yıpratır. Canlı animasyon/ambient yaparken
> **yalnız `0xB5`** gönder, `0xB4`'ü kullanıcı "kaydet" dediğinde gönder.
> (G-Helper'ın `ApplyGPUColor`/`ApplyBattery` yolları `MESSAGE_APPLY,
> MESSAGE_SET` sırasını ters kullanıyor — bu G-Helper'da bir tutarsızlık,
> kanonik sıra SET→APPLY'dır.)

### 5.4 Parlaklık — `0x5A 0xBA 0xC5 0xC4 <0..3>`

**rogauracore:**

```c
const int BRIGHTNESS_OFFSET = 4;
uint8_t MESSAGE_BRIGHTNESS[MESSAGE_LENGTH] = {0x5a, 0xba, 0xc5, 0xc4};
// outputs->messages[0][BRIGHTNESS_OFFSET] = args->scalars[0];
// outputs->setAndApply = 0;    ← SET/APPLY GÖNDERİLMEZ
```

**Çekirdek (`hid-asus.c`), LED sınıfı üzerinden:**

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

Uyanışta yeniden uygulanıyor:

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

**Bayt tablosu:**

| ofset | değer |
|---|---|
| 0 | `0x5A` (Ally'de `0x5D`) |
| 1 | `0xBA` |
| 2 | `0xC5` |
| 3 | `0xC4` |
| 4 | parlaklık `0x00`=Off, `0x01`=Low, `0x02`=Med, `0x03`=High |

> **Bu makinede daha basit yol var:** `/sys/class/leds/asus::kbd_backlight/brightness`
> (`max_brightness` = 3, şu an 1). Sağlayıcı `asus-nb-wmi` (symlink ile
> ölçüldü) — yani WMI yolu, HID değil. `hid-asus` bu LED'e "listener"
> olarak bağlanıyor. **Uygulaman için önerilen: parlaklığı sysfs'ten
> ayarla, HID paketini yalnız sysfs yoksa kullan.** Sysfs dosyası
> `root:root 0644` — udev ile grup vermen gerekir (§9).

### 5.5 Güç durumu (boot/awake/sleep/shutdown) — `0x5D 0xBD 0x01 …`

**asusd (`aura_laptop/mod.rs`, aynen):**

```rust
            let bytes = config.enabled.to_bytes(config.led_type);
            let msg = [
                0x5d, 0xbd, 0x01, bytes[0], bytes[1], bytes[2], bytes[3],
            ];
            hid_raw.write_bytes(&msg)?;
```

**0x19B6 için bit haritası — `rog-aura/src/keyboard/power.rs` (aynen):**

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

Üreteç (aynen):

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

**G-Helper karşılığı (8. bayt `0xFF` var, asusd'de yok):**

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

> **ÇELİŞKİ (küçük):** lightbar baytında asusd bit0'ı kullanmıyor,
> G-Helper `AwakeBar`'ı hem bit0 hem bit2'ye yazıyor (muhtemelen
> G-Helper'da kopyala-yapıştır hatası). GU606'da lightbar yok
> (**CIKARIM**, §7), o yüzden pratikte önemsiz. Lid/rear baytlarında
> G-Helper aynı bayrağı iki nibble'a da yazıyor — asusd tek nibble.

**Eski 0x1866 modeli (referans, bizde geçerli DEĞİL):**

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

**ROG Ally güç paketi (referans):**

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

### 5.6 Doğrudan adresleme (direct / addressable) — `0xBC`

Bu, "yerleşik efekt" yerine kareyi kendin sürdüğün moddur.

**a) Direct moda geçiş (init) — HER KEZ modu değiştirdiğinde**

asusctl (`rog-aura/src/keyboard/advanced.rs`, aynen):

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

G-Helper (aynen):

```csharp
    // per-key yol:
    AsusHid.SetFeatureAura(new byte[] { AsusHid.AURA_ID, 0xBC, (byte)(IsOldStrix ? 0 : 1) });
    Thread.Sleep(50);

    // tek renk / tek bölge yol:
    AsusHid.SetFeatureAura(new byte[] { AsusHid.AURA_ID, 0xBC, 1 });
    Thread.Sleep(50);
```

> **KRİTİK FARK:** asusctl init'i `5d bc 00 …`, G-Helper `5d bc 01`.
> `IsOldStrix` yalnız 2020 öncesi Strix'lerde doğru. **19b6 için doğru
> init `5d bc 01`.** Ayrıca G-Helper init'ten sonra **50 ms bekliyor.**
> asusd hiç beklemiyor. Bu iki fark, asusd'nin `DirectAddressingRaw`
> yolunun sessizce ölü olmasının en olası açıklamasıdır.

**b) Tek bölge (SingleZone) direct paketi — GU606 için en olası yol**

G-Helper (aynen):

```csharp
    byte[] buffer = new byte[12];
    buffer[0] = AsusHid.AURA_ID;   // 0x5d
    buffer[1] = 0xbc;
    buffer[2] = 1;
    buffer[3] = 1;
    buffer[9]  = color.R;
    buffer[10] = color.G;
    buffer[11] = color.B;

    AsusHid.SetFeatureAura(buffer);   // FEATURE, max feature len'e dolgulu
```

asusctl'in aynısı (`new_zoned`, aynen — Wireshark yakalaması yorumda):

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

**Bayt tablosu — tek bölge direct:**

| ofset | değer | anlam |
|---|---|---|
| 0 | `0x5D` | rapor kimliği |
| 1 | `0xBC` | direct/custom komut |
| 2 | `0x01` | ? (zoned bayrağı) |
| 3 | `0x01` | ? |
| 4 | `0x00` (tek bölge) / `0x04` (çok bölge / lightbar) | grup |
| 5–8 | `0x00` | — |
| 9,10,11 | R, G, B | **tek bölge rengi** |
| 12.. | ek bölgelerin RGB'si (3'er bayt) | |

**c) Bölge/LED indeks haritası (asusctl `rgb_for_led_code`, aynen):**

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

(`(satır, sütun)` = `usb_packets[satır][sütun..=sütun+2]`)

Lightbar 4 bölge paketi (G-Helper, aynen):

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

**d) Per-key direct (bizim makinede muhtemelen geçersiz, referans)**

asusctl (`new_per_key`, aynen):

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

G-Helper per-key (aynen):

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
    // kuyruk (lid/lightbar LED'leri)
    buffer[4] = 0x04; buffer[5] = 0x00; buffer[6] = 0x00; buffer[7] = 0x00;
    Buffer.BlockCopy(keyBuf, 3 * keySet, buffer, 9, 3 * (ledCount - keySet));
    AsusHid.SetFeatureAura(buffer);
```

> asusctl 11 paketi sabit `(count << 4)` offsetiyle, G-Helper ise
> `i` (16'şar LED) offsetiyle gönderiyor. **G-Helper'ınki daha doğru
> görünüyor** (bayt 6 = başlangıç LED indeksi, bayt 7 = bu pakette
> kaç LED var). Toplam 178 LED, ilk 167'si klavye, kalan 11'i
> lid/lightbar.

**e) asusd'nin direct yolu (`write_effect_block`, aynen) — buradaki eksikliğe dikkat**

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

Kusurlar (kullanıcının ölçtüğü "sessizce yutuluyor" davranışının açıklaması):
1. **Dolgu yok.** Efekt yolundaki `PADDED_LEN = 64` burada uygulanmıyor.
2. **Init baytı yanlış** — `5d bc 00`, olması gereken `5d bc 01`.
3. **Bekleme yok** — G-Helper init'ten sonra 50 ms bekliyor.
4. `per_key_mode_active` config'te tutuluyor; ilk çağrıdan sonra init
   **bir daha gönderilmiyor**, oysa aradan yerleşik mod geçtiyse
   yeniden gerekiyor.

### 5.7 Yetenek sorgusu (AuraProbe) — **en değerli paket**

G-Helper `AsusHid.AuraProbe` (aynen):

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

Yanıt çözümü (`Aura.DetectBacklightType`, aynen):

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

**Yanıt bayt haritası (0x5D FEATURE, ≥18 bayt):**

| bayt | anlam |
|---|---|
| 0 | `0x5D` (echo) |
| 1 | `0x05` (echo) |
| 2 | `0x20` (echo) |
| 3 | `0x31` (echo) |
| 4 | `0x00` |
| 5..8 | ? |
| **9** | **arka aydınlatma tipi**: `0x00`/`0x04` SingleZone, `0x02` MultiZone, `0x03` PerKey |
| **10** | **yıl** (BCD-ish; `0x23`=2023, `0x24`=2024, `0x26`=2026?) |
| 11 | ? |
| **12** | **layout** |
| **13** | **feat1** — bölge maskesi: 0x01 Logo, 0x02 Lightbar, 0x10 Vcut, 0x20 Aero, 0x40 Bump, 0x80 RearGlow |
| **14** | **feat2** — 0x04 DefaultColor, 0x08 RGBWheel, 0x10 OneZoneRedEffect(tek renk!), 0x40 PerKeyMap |
| 15,16 | ? |
| **17** | **aile** (yıl ≥ 0x23 ise): 0x01 Strix, 0x02 Flow, **0x04 Zephyrus**, 0x08 TUF, 0x10 NR2301, 0x20 Desktop |

**Çekirdeğin benzer sorgusu (`hid-asus.c`, farklı alt komut, 0x5A üzerinden):**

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

`#define SUPPORT_KBD_BACKLIGHT BIT(0)` → `readbuf[6] & 1` = arka
aydınlatma var mı.

> Son bayt farkı: **`0x08` → yetenek bayrakları** (çekirdek, 0x5A),
> **`0x20` → tam bilgi bloğu** (G-Helper, 0x5D). ROG Ally MCU sürüm
> sorgusu da aynı ailedendir: `{ 0x5a, 0x05, 0x03, 0x31, 0x00, 0x20 }`
> → `GET_FEATURE(0x0d)` → ASCII sürüm dizesi
> (`FGA80100.RC72LA.312_T01`).

### 5.8 Diğer bilinen 0x5A alt komutları (hid-asus'tan)

```c
/* OOBE (out-of-box experience) animasyonunu kapat — ProArt P16 için */
static int asus_kbd_disable_oobe(struct hid_device *hdev)
{
	const u8 init[][6] = {
		{ FEATURE_KBD_REPORT_ID, 0x05, 0x20, 0x31, 0x00, 0x08 },
		{ FEATURE_KBD_REPORT_ID, 0xBA, 0xC5, 0xC4 },
		{ FEATURE_KBD_REPORT_ID, 0xD0, 0x8F, 0x01 },
		{ FEATURE_KBD_REPORT_ID, 0xD0, 0x85, 0xFF }
	};
```

### 5.9 Fn-Lock — `0x5A 0xD0 0x4E <0|1>` (19b6'da GEÇERLİ)

```c
static int asus_kbd_set_fn_lock(struct hid_device *hdev, bool enabled)
{
	u8 buf[] = { FEATURE_KBD_REPORT_ID, 0xd0, 0x4e, !!enabled };

	return asus_kbd_set_report(hdev, buf, sizeof(buf));
}
```

Çekirdek `QUIRK_HID_FN_LOCK` olan cihazlarda (yani **19b6**) probe'da
`asus_kbd_set_fn_lock(hdev, true)` çağırıyor ve `KEY_FN_ESC` basıldığında
durumu tersleyip yeniden gönderiyor:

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

> **SÜRPRİZ / mevcut belgeleri düzeltir:** `01-donanim-gercekleri.md`
> "`ScreenHDRControl` ve `FnLock` yazma yolu no-op — tuzak" diyor.
> Bu **WMI yolu** için doğru; **HID yolu (`0x5a 0xd0 0x4e`) canlı ve
> çekirdek bunu 19b6 için zaten kullanıyor.** Uygulamanda Fn-Lock
> düğmesi yapabilirsin — ama çekirdekle çakışmamak için durumu
> çekirdekten okumanın bir yolu yok (sysfs attribute'u yok);
> Fn+Esc'e basıldığında çekirdek terslediği için senin bildiğin durum
> bayatlar. **CIKARIM:** en temizi kendi Fn-Lock kontrolünü hiç
> koymamak, çekirdeğe bırakmak.

### 5.10 Diğer/ilgisiz ama kayda değer

* Z13 "Dynamic Lighting Init": `AsusHid.Write([0x5d, 0xC0, 0x03, 0x01])`
* AniMe/Slash cihazları (bizde yok) `rog-platform/src/usb_raw.rs`
  ile `wValue = 0x35e` yani **FEATURE, rapor 0x5E** üzerinden:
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
* Harici ASUS klavyeler (Strix Flare/Scope, TUF K1..K7) **tamamen farklı**
  protokol: rapor kimliği `0x00`, komutlar `0x12`(bilgi), `0x51`(set),
  `0x50`(commit). Bizim cihazla ilgisi yok — karıştırma.

### Kaynaklar (§5)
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

## 6. EFEKT LİSTESİ VE PARAMETRELERİ

### 6.1 Mod numaraları (asusctl, aynen)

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

**9 numarası atlanıyor** (her iki projede de). G-Helper'ın karşılığı:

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
        HEATMAP = 20,           // ← donanım değil, yazılım (host tarafı)
        GPUMODE = 21,           // ← yazılım
        AMBIENT = 22,           // ← yazılım
        BATTERY = 23,           // ← yazılım
        GRADIENT = 24,          // ← yazılım
        ZONETEST = 25,          // ← yazılım
        AUDIO = 26,             // ← yazılım
        AUDIOPULSE = 27,        // ← yazılım
    }
```

> `20..27` **firmware modu değildir**; G-Helper bunları host'ta hesaplayıp
> her karede `0xBC` direct paketi (ya da statik `0xB3`) gönderiyor.
> Uygulamanda da aynısını yapmalısın: bunlar "yazılım efektleri".

### 6.2 Hız (Speed)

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

**Paket baytı 7'ye ham 0xE1/0xEB/0xF5 yazılır** (0/1/2 DEĞİL — bu asusctl
API'sinin dahili gösterimi).

### 6.3 Yön (Direction) — yalnız RainbowWave'de anlamlı

```rust
pub enum Direction {
    #[default]
    Right = 0,
    Left = 1,
    Up = 2,
    Down = 3,
}
```

OpenRGB Ally yalnız iki yön tanıyor:
```cpp
enum { ROG_ALLY_DIRECTION_RIGHT = 0x00, ROG_ALLY_DIRECTION_LEFT = 0x01 };
```

### 6.4 Bölge (Zone) — paket baytı 2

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

### 6.5 Parlaklık

```rust
pub enum LedBrightness { Off = 0, Low = 1, Med = 2, High = 3 }
```

### 6.6 Hangi efekt hangi donanımda — G-Helper'ın kuralı (aynen)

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

ve tek renkli (kırmızı/beyaz) klavyeler için:

```csharp
            if (isWhite)
            {
                modes[AuraMode.AuraStatic] = ...;
                modes[AuraMode.AuraBreathe] = ...;
                modes[AuraMode.AuraStrobe] = ...;
                return modes;
            }
```

**Özet tablo:**

| BacklightType | Firmware modları |
|---|---|
| SingleZone (0x00/0x04) | Static(0), Breathe(1), RainbowCycle(2), Pulse/Strobe(10) |
| MultiZone (0x02) | + RainbowWave(3) |
| PerKey (0x03) | + RainbowWave(3), Star(4), Rain(5), Highlight(6), Laser(7), Ripple(8), Comet(11), Flash(12) |
| isWhite (feat2 & 0x10) | yalnız Static(0), Breathe(1), Pulse(10) — ve **G/B baytları 0'a zorlanır** |

> **ÇELİŞKİ:** asusctl `aura_support.ron` GU603/GU604/GU605 için
> `[Static, Breathe, RainbowCycle, RainbowWave, Pulse]` diyor —
> **RainbowWave(3) dahil.** G-Helper SingleZone'da RainbowWave'i
> göstermiyor. Hangisinin doğru olduğu **denenerek** bulunmalı.
> Uygulamanda 3'ü de listele, çalışmıyorsa gizle.

### 6.7 Efekt-parametre matrisi

| # | Ad (asusctl) | Ad (G-Helper) | renk1 | renk2 | hız | yön |
|---|---|---|---|---|---|---|
| 0 | Static | AuraStatic | ✔ | — | — | — |
| 1 | Breathe | AuraBreathe | ✔ | ✔ (bayt 9 = 1) | ✔ | — |
| 2 | RainbowCycle | AuraColorCycle | (R=0xff sabit) | — | ✔ | — |
| 3 | RainbowWave | AuraRainbow | (R=0xff sabit) | — | ✔ | ✔ |
| 4 | Star | Star | ✔ | ✔ | ✔ | — |
| 5 | Rain | Rain | ✔ | — | ✔ | — |
| 6 | Highlight | Highlight | ✔ | — | ✔ | — |
| 7 | Laser | Laser | ✔ | — | ✔ | — |
| 8 | Ripple | Ripple | ✔ | — | ✔ | — |
| 10 | Pulse | AuraStrobe | ✔ | — | ✔ | — |
| 11 | Comet | Comet | ✔ | — | ✔ | — |
| 12 | Flash | Flash | ✔ | — | ✔ | — |

(renk2 sütunu asusctl'in `AuraEffect` alan kullanımına ve rogauracore'un
`single_breathing`'ine göre; per-key modlarının renk2 kullanımı
**doğrulanmadı**.)

### Kaynaklar (§6)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/builtin_modes.rs
* https://raw.githubusercontent.com/seerge/g-helper/main/app/USB/Aura.cs
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/Controllers/AsusAuraUSBController/AsusROGAllyController/AsusROGAllyController.h

---

## 7. KAÇ BÖLGE? — GU606AX

**Kesin cevap runtime probe'dan gelir (§5.7).** O yapılana kadar
elimizdeki kanıtlar:

| kanıt | söylediği |
|---|---|
| ASUS ROG GU606 ürün sayfası | **single-zone RGB** arka aydınlatmalı klavye |
| asusctl `aura_support.ron` → GU603H/V/Z, GU604V, GU605C, GU605M | hepsi `advanced_type: Zoned([SingleZone])`, `power_zones: [Keyboard]` |
| asusd D-Bus `SupportedPowerZones = [1]` | yalnız `Keyboard` (ama bu varsayılan, veri yok demek) |
| bu makinede lightbar/logo/AniMe/Slash USB cihazı **yok** | ek bölge donanımı görünmüyor |
| `aura_support.ron`'da `19b6` + PerKey olan tek model: **G614FM** | 19b6 hem SingleZone hem PerKey cihazlarda kullanılıyor — PID bölge sayısını belirlemiyor |

GU605 ailesinin girdileri (aynen):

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

19b6 + PerKey örneği (aynen) — bir PID'in tek başına bölge belirlemediğinin kanıtı:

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

**SONUÇ (CIKARIM, yüksek güven):** GU606AX **tek bölge (SingleZone)**,
`power_zones: [Keyboard]`. Doğrulama için §12'deki probe testini çalıştır.

### Kaynaklar (§7)
* https://rog.asus.com/laptops/rog-zephyrus/rog-zephyrus-g16-2026/
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/data/aura_support.ron
* https://gitlab.com/asus-linux/asusctl/-/work_items/671 (G614FR, 19b6 — "no entry for this model", logo+lightbar Linux'ta yok, Windows'ta var)

---

## 8. asusd ÇAKIŞMASI VE ÇÖZÜM YOLLARI

### 8.1 Kavga var mı?

* **Cihaz kilidi yok.** asusd `/dev/hidrawN`'i `write(true)` ile açıyor,
  `O_EXCL` yok; `hidraw_open()` çoklu açılışa izin veriyor. Aynı anda
  yazabilirsin.
* **Ama asusd modu geri yazıyor.** `asusd/src/aura_laptop/trait_impls.rs`,
  `create_tasks`:
  * **uykudan dönüşte** (`!sleeping`) → `set_brightness` + `write_current_config_mode`
  * **kapanışta** → `set_brightness`
  * **reload/başlangıçta** → `Reloadable::reload` → `write_current_config_mode`
* Çekirdek de karışıyor: `asus_resume()` uyanışta parlaklık paketini
  (`5a ba c5 c4 <br>`) yeniden gönderiyor.

**Kavga penceresi:** boot, `systemctl restart asusd`, ve **suspend/resume**.
Sürekli kavga yok — yani hidraw'a yazman anında ezilmez.

### 8.2 Seçenek A — asusd'yi eğit (ÖNERİLEN İLK ADIM, kod yazmadan)

`rog-aura/src/aura_detection.rs` (aynen):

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

ve eşleşme:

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
            basic_modes: vec![AuraModeNum::Static],       // ← "Static" buradan
            basic_zones: vec![],
            advanced_type: AdvancedAuraType::None,
            power_zones: vec![PowerZones::Keyboard],
        }
    }
```

Kurulu ikilide bu yol **var** (ölçüldü):

```
$ strings /usr/bin/asusd | grep -o '/etc/asusd/asusd_user_ledmodes.ron'
/etc/asusd/asusd_user_ledmodes.ron
```

**Yapılacak (root gerekir, kullanıcı onayıyla):**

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

Sonra:

```bash
sudo systemctl restart asusd
busctl --system get-property xyz.ljones.Asusd \
    /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura SupportedBasicModes
# beklenen:  au 5 0 1 2 3 10
journalctl -u asusd -b | grep -i "Matched to"
```

> **UYARI:** `aura_19b6.ron`'u düzenlemek işe YARAMAZ. `AuraConfig::load_and_update_config`
> diskteki `builtins`'i tamamen değiştiriyor:
> ```rust
>         // Then replace just incase the initialised data contains new modes added
>         config_loaded.builtins = config_init.builtins;
>         config_loaded.support_data = config_init.support_data;
> ```
> `config_init` ise `support_data.basic_modes`'tan üretiliyor. Yani
> kaynak `aura_support.ron` / `asusd_user_ledmodes.ron`, `aura_19b6.ron`
> sadece bir *durum* dosyasıdır.

**Bu neden Faz 4'ün ilk adımı olmalı:** tek bir dosyayla asusd üzerinden
tüm yerleşik efektler açılır, hidraw'a hiç dokunmadan. Etkisi ölçülünce
donanımın gerçekten neyi desteklediği de öğrenilmiş olur.

### 8.3 Seçenek B — asusd'nin Aura'sını devre dışı bırak, hidraw'ı devral

`asusd`'de "Aura'yı kapat" diye bir config anahtarı **YOK** (kaynak
tarandı; `asusd.ron`'da böyle bir alan yok). Seçenekler:

1. **`/usr/share/asusd/aura_support.ron`'u boşalt** →
   `LedSupportFile::load_from_support_db()` `loaded=false` döner, gömülü
   veriyi kullanır. **İşe yaramaz.**
2. **udev kuralıyla hidraw'ı asusd'den saklamak** — mümkün değil,
   asusd udev enumerate ediyor.
3. **`asusd` servisini durdurmak** → profil/fan kontrolünü de
   kaybedersin. **Tavsiye edilmez** (kullanıcının kademeli devralma
   stratejisine aykırı).
4. **Birlikte yaşamak:** asusd yalnız boot/resume/reload'da yazıyor.
   Uygulaman `logind`'in `PrepareForSleep` sinyalini dinleyip
   uyanıştan ~1 sn sonra kendi durumunu yeniden uygular. **Önerilen.**

### 8.4 Seçenek C — asusd'nin D-Bus'ını kullan (kısıtlı)

Ölçülmüş sınırlar (kullanıcının önceki testleri + kaynak kod):
* `SetLedModeData` → `basic_modes` içinde olmayan mod → `NotSupported`.
* `DirectAddressingRaw` → hata dönmüyor ama LED değişmiyor (nedeni §5.6e).
* `Brightness` özelliği çalışıyor.
* Seçenek A uygulanırsa `SetLedModeData` **çalışmalı**.

### Kaynaklar (§8)
* https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-aura/src/aura_detection.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/config.rs
* https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/aura_laptop/trait_impls.rs
* https://asus-linux.org/guides/missing-tpd-or-leds/
* https://deepwiki.com/flukejones/asusctl/5.1-configuration-files

---

## 9. UDEV KURALI — hidraw'ı root olmadan açmak

### 9.1 Üç yaklaşım

| yaklaşım | ne yapar | ne zaman kullanılır |
|---|---|---|
| `TAG+="uaccess"` | systemd-logind, **oturumu açık aktif kullanıcıya** ACL verir. Uzaktan/servis erişimi yok. | **Masaüstü uygulaması için DOĞRU seçenek** |
| `GROUP="x", MODE="0660"` | sabit gruba kalıcı erişim | daemon/servis (kullanıcı oturumu olmadan) gerekiyorsa |
| `MODE="0666"` | herkese açık | **kullanma** — herhangi bir süreç klavye tuş vuruşlarını da okuyabilir |

> **Güvenlik notu:** `/dev/hidraw3` bu cihazın **INPUT raporlarını da**
> okunabilir kılar (0x5D INPUT 32 bayt, klavye raporu 0x01). Yani hidraw
> erişimi = **keylogger yeteneği**. Bu yüzden `0666` kesinlikle hayır;
> `uaccess` (oturum sahibine ACL) veya dar bir grup kullan.

### 9.2 OpenRGB'nin ürettiği kalıp (referans)

`scripts/build-udev-rules.sh` (aynen):

```bash
                udev_line=$(printf 'SUBSYSTEMS=="%s|hidraw", ATTRS{idVendor}=="%s", ATTRS{idProduct}=="%s", TAG+="uaccess", TAG+="%s"\n' ${type,,} ${vid,,} ${pid,,} ${device_name// /_})
```

### 9.3 Önerilen kural dosyası

```
# /etc/udev/rules.d/60-gu606ax-aura.rules
#
# ASUS ROG Zephyrus G16 GU606AX — Aura klavye (ITE 8910)
# 0b05:19b6 hidraw düğümünü oturum sahibine aç.
#
# NOT: hidraw erişimi bu cihazın INPUT raporlarını da (tuş vuruşları)
# okunabilir kılar. MODE=0666 KULLANMA.

SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", TAG+="uaccess", TAG+="gu606ax_aura"

# Klavye arka aydınlatma parlaklığı (asus-nb-wmi LED sınıfı).
# leds sınıfı uaccess'i desteklemez; grup ver.
ACTION=="add", SUBSYSTEM=="leds", KERNEL=="asus::kbd_backlight", \
    RUN+="/usr/bin/chgrp gu606ax /sys%p/brightness", \
    RUN+="/usr/bin/chmod g+w /sys%p/brightness"
```

Kurulum:

```bash
sudo groupadd -f gu606ax          # sadece leds kısmı için
sudo usermod -aG gu606ax $USER    # yeniden oturum aç
sudo cp 60-gu606ax-aura.rules /etc/udev/rules.d/
sudo udevadm control --reload
sudo udevadm trigger --subsystem-match=hidraw --subsystem-match=leds
getfacl /dev/hidraw3              # kullanıcı için rw görmelisin
```

**Servis (daemon `gud`) kullanacaksan** `uaccess` yetmez (servis kullanıcı
oturumunda değilse). O zaman:

```
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="19b6", \
    GROUP="gu606ax", MODE="0660", TAG+="uaccess"
```

(iki yöntem birlikte kullanılabilir; `uaccess` ACL ekler, `GROUP/MODE`
taban izni belirler.)

### 9.4 asusctl'in kendi udev kuralı (hidraw'a hiç dokunmuyor)

`/usr/lib/udev/rules.d/99-asusd.rules` (bu makinede, tam):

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

asusd root olarak çalıştığı için hidraw izni gerekmemiş. Senin
uygulaman kullanıcı düzeyindeyse kural şart.

### Kaynaklar (§9)
* https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/scripts/build-udev-rules.sh
* https://gitlab.com/asus-linux/asusctl/-/raw/main/data/asusd.rules
* `/usr/lib/udev/rules.d/70-uaccess.rules` (systemd, bu makine)

---

## 10. CİHAZI UYANDIRMADAN KİMLİK DOĞRULAMA

`/dev/hidrawN`'i **açmak bile** cihazı uyandırır: `hidraw_open()` →
`hid_hw_power(dev->hid, PM_HINT_FULLON)`. Bu yüzden kimlik doğrulaması
**yalnız sysfs okumasıyla** yapılmalıdır. sysfs `uevent`/attribute
okumaları USB kontrol transferi üretmez — değerler cihaz enumerate
edilirken önbelleğe alınmıştır.

### 10.1 Ölçülmüş çıktı (bu makine)

```
$ cat /sys/class/hidraw/hidraw3/device/uevent
DRIVER=asus
HID_ID=0003:00000B05:000019B6
HID_NAME=ITE Tech. Inc. ITE Device(8910)
HID_PHYS=usb-0000:00:14.0-4/input0
HID_UNIQ=
MODALIAS=hid:b0003g0001v00000B05p000019B6
```

`HID_ID` biçimi: `<bus>:<vendor 8 hex>:<product 8 hex>`
(bus `0003` = USB, `0018` = I2C, `0005` = Bluetooth).

### 10.2 Kabuk (fish) — uyandırmayan tarama

```fish
# Aura klavyeyi bul, cihazı AÇMADAN
for h in /sys/class/hidraw/hidraw*
    set -l ue $h/device/uevent
    test -r $ue; or continue
    if grep -q '^HID_ID=0003:00000B05:000019B6$' $ue
        echo "bulundu: /dev/"(basename $h)
        echo "  sysfs : "(readlink -f $h)
        echo "  sürücü: "(grep '^DRIVER=' $ue | cut -d= -f2)
        break
    end
end
```

### 10.3 Rust — uyandırmayan tanımlama (uygulaman için iskelet)

```rust
use std::fs;
use std::path::{Path, PathBuf};

/// 0b05:19b6 Aura klavyesinin hidraw devnode'unu bul.
/// Cihazı AÇMAZ, yalnız sysfs okur -> USB trafiği üretmez, uyandırmaz.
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

        // Ekstra doğrulama: sürücü gerçekten hid-asus mu?
        let driver_ok = text.lines().any(|l| l == "DRIVER=asus");

        // USB ebeveyninden ürün/firmware bilgisi (yine sysfs, uyandırmaz)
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

/// syspath'ten yukarı yürüyerek idVendor içeren ilk dizini bul (usb_device).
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

### 10.4 Kararlı yol alternatifi (udev symlink, yine açmadan)

```
/dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-hidraw
```

Bu symlink `60-persistent-hidraw.rules` tarafından oluşturuluyor
(bu makinede doğrulandı) ve `hidrawN` numarası kaysa bile sabit kalır.
`readlink -f` ile hedefi çözmek yine cihazı açmaz.

> **Not:** `hidrawN` numarası ASLA önbelleğe alınmamalı. Bu makinede
> Logitech alıcısı 3 düğüm alıyor; USB cihazlar takılıp çıkarıldıkça
> numaralar kayar. Kullanıcının belgelerindeki "indeksi asla önbelleğe
> alma" kuralı burada da geçerli.

### Kaynaklar (§10)
* Ölçüm: bu makine, `/sys/class/hidraw/hidraw3/device/uevent`, `udevadm info -q all -n /dev/hidraw3`
* https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c (`hidraw_open` → `hid_hw_power(PM_HINT_FULLON)`)

---

## 11. BU MAKİNEDEKİ DİĞER ASUS HID/LED CİHAZLARI

Tam envanter (ölçüldü):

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
0003:046D:40A9.0005   Logitech PRO X 2         (kulaklık)
0003:046D:C54D.0002   Logitech USB Receiver
0003:046D:C54D.0003   Logitech USB Receiver
0003:046D:C54D.0004   Logitech USB Receiver
0003:0B05:19B6.0001   ITE Tech. Inc. ITE Device(8910)    ← TEK ASUS HID
0018:2808:0219.0006   ASUF1209:00 2808:0219              ← dokunmatik yüzey (i2c)

$ ls /sys/class/leds/
asus::kbd_backlight        ← sağlayıcı: asus-nb-wmi (symlink ile doğrulandı)
input13::capslock … input19::… input3::…   (klavye kilit LED'leri)
phy0-led                   (Wi-Fi)
```

**Sonuç:**

* **`0b05:19b6` bu makinedeki TEK ASUS LED/klavye HID cihazıdır.**
* `ASUF1209:00 2808:0219` = **dokunmatik yüzey**, sürücü `hid-multitouch`,
  `hid-asus` değil. Bazı ASUS modellerinde dokunmatik yüzeyde LED'li
  "NumberPad" olur; burada **LED kaydı yok** (leds sınıfında karşılığı
  yok). ASUS'un ürün adı yok, PID 0x2808 ASUS'a ait değil — bu ELAN/ASUF
  ACPI cihazı.
* **Yok olanlar:** AniMe Matrix (0x193b/0x19b3), Slash Lighting, ROG Z13
  lightbar (0x18c6), XG Mobile (0x1970/0x1a9a), harici ASUS klavye/fare.
  asusd günlüğü de doğruluyor: `Unknown or invalid slash: "19b6", skipping`.
* `asus::kbd_backlight` **HID değil WMI** üzerinden geliyor
  (`device -> ../../../asus-nb-wmi`). `hid-asus` buna yalnız "listener"
  olarak bağlanıyor.

---

## 12. UYGULAMA İÇİN YOL — sıralı, ölçülebilir

### Adım 0 — sıfır risk: kimlik + yetenek okuması (root gerekmez)

* §10.3'teki `find_aura_hidraw()` — cihazı bulmak.
* Rapor tanımlayıcısını `/sys/.../report_descriptor`'dan oku ve
  0x5A/0x5D için FEATURE/OUTPUT boylarını çıkar. **Sabit kodlama.**
  (Bu makinede 62 / 127; başka firmware'de değişebilir.)

### Adım 1 — asusd'yi eğit (§8.2), etkiyi ölç

`/etc/asusd/asusd_user_ledmodes.ron` yaz → `restart asusd` →
`SupportedBasicModes` kontrol → `asusctl aura effect breathe …` dene.
**Bu adım hidraw'a hiç dokunmadan Faz 4'ün %80'ini çözebilir.**

Eğer efektler burada çalışırsa: donanım sınırı yok, sadece veri eksikti.
Çalışmazsa → firmware gerçekten desteklemiyor → probe (Adım 2) kesin
cevabı verir.

### Adım 2 — AuraProbe (root veya udev kuralı gerekir)

```python
#!/usr/bin/env python3
# Aura yetenek sorgusu. root veya §9 udev kuralı gerekir.
# YALNIZCA OKUMA AMAÇLI: LED durumunu değiştirmez.
import fcntl, struct, sys, time

DEV = "/dev/hidraw3"     # §10 ile çöz, sabit yazma
AURA = 0x5D

def _ioc(d, t, nr, size): return (d << 30) | (size << 16) | (t << 8) | nr
def HIDIOCSFEATURE(n): return _ioc(3, ord('H'), 0x06, n)   # WRITE|READ
def HIDIOCGFEATURE(n): return _ioc(3, ord('H'), 0x07, n)

FEAT_LEN = 128           # 1 + 127 (bu makinede ölçülen 0x5D FEATURE boyu)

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
print(f"tip=0x{t:02x} yil=0x{year:02x} layout=0x{layout:02x} "
      f"feat1=0x{f1:02x} feat2=0x{f2:02x} aile=0x{fam:02x}")
print("tip:", {0x00:"SingleZone(?)",0x02:"MultiZone",0x03:"PerKey",0x04:"SingleZone"}.get(t,"bilinmiyor"))
print("bolgeler: logo=%s lightbar=%s vcut=%s aero=%s bump=%s rearglow=%s" % (
      bool(f1&0x01), bool(f1&0x02), bool(f1&0x10), bool(f1&0x20), bool(f1&0x40), bool(f1&0x80)))
print("ozellikler: defaultcolor=%s rgbwheel=%s onezone_red=%s perkeymap=%s" % (
      bool(f2&0x04), bool(f2&0x08), bool(f2&0x10), bool(f2&0x40)))
```

> Bu betik **LED durumunu değiştirmez** — yalnız üç "primer" output
> raporu ve bir GET_FEATURE gönderir. Yine de asusd çalışırken denemek
> için tercihen `systemctl stop asusd` yapılmalı (yarış olmasın).

### Adım 3 — kendi yazıcın (gu-core `aura` modülü)

Öncelik sırası:

1. `set_brightness(0..3)` → sysfs `asus::kbd_backlight/brightness`
   (HID'e gerek yok, en az riskli).
2. `set_builtin(mode, c1, c2, speed, dir)` →
   `0x5D 0xB3 …` (64 veya 128 bayt) + `0x5D 0xB5` + (isteğe bağlı) `0x5D 0xB4`.
3. `set_direct(colour)` → `0x5D 0xBC 0x01` init + 50 ms + `0x5D 0xBC 01 01 00…RGB@9`.
4. `set_power(boot, awake, sleep, shutdown)` → `0x5D 0xBD 0x01 b0 b1 b2 b3`.

**Kurallar (kullanıcının kendi belgelerindeki dört kuralın Aura karşılığı):**

* **Düğümü `name`/`HID_ID` ile bul, `hidrawN`'i asla önbelleğe alma.**
* **`0xB4` (APPLY/flash) seyrek gönder** — animasyonda yalnız `0xB5`.
* **Etkiyi doğrula, dönüş değerini değil.** `write()`/`ioctl` başarılı
  dönebilir ama LED değişmeyebilir (kullanıcının
  `DirectAddressingRaw` ölçümü tam olarak bu). Doğrulama yolu:
  `GET_FEATURE(0x5D)` ile mod okumayı dene, olmazsa gözle.
* **"Bir şey oldu ≠ öyle kaldı."** asusd uyanışta geri yazıyor.
  `logind` `PrepareForSleep(false)` sinyalinden ~1 sn sonra yeniden uygula.

### Adım 4 — üstakıma katkı (isteğe bağlı)

`aura_support.ron`'a GU606 girdisi eklemek için MR:
https://gitlab.com/asus-linux/asusctl — dosya
`rog-aura/data/aura_support.ron`. Dosya **`device_name` sonra
`product_id`'ye göre sıralı olmak zorunda** (birim testi
`check_data_file_parse` sıralamayı zorluyor, sıralı değilse dosyayı
yeniden yazıp test'i patlatıyor).

---

## 13. ÇELİŞKİLER VE AÇIK SORULAR

| # | Kaynak ne diyor | Bu makinede ne ölçüldü | Değerlendirme |
|---|---|---|---|
| 1 | asusd kaynak yorumu: "64 bytes for the 0x5d report" | 0x5D OUTPUT/FEATURE = **127 bayt** | Model farkı. Yorum G533QS (2020) için. GU606'da 127. asusd yine de 64 gönderiyor ve *çalışıyor* → firmware kısa yazımı kabul ediyor. |
| 2 | `OKU-BENI.md`: asusctl **6.3.10** | `pacman -Q asusctl` = **6.3.10-1**, ama `asusd` kendini **v6.3.9** diyor; üstakımın son etiketi **6.3.8** (2026-06-02) | CachyOS paketi git anlık görüntüsünden. Sürüm dizesi paket sürümünü izlemiyor. Kod tabanı ≥6.3.8 (64-bayt dolgu var). |
| 3 | `01-donanim-gercekleri.md`: "`asusd_user_ledmodes.ron` ARTIK YOK" | Kurulu `asusd` ikilisinde yol string olarak **var**, kod onu **ilk** okuyor | Belge yanlış. Dosya *otomatik üretilmiyor*, ama *okunuyor*. **Düzeltilmeli.** |
| 4 | `01-donanim-gercekleri.md`: "FnLock yazma yolu no-op" | 19b6'da `QUIRK_HID_FN_LOCK` var; çekirdek `0x5a d0 4e` gönderiyor | WMI yolu için doğru, **HID yolu canlı**. Belge nüanslandırılmalı. |
| 5 | asusctl `aura_support.ron`: GU605 için `RainbowWave` destekli | G-Helper SingleZone'da RainbowWave'i **göstermiyor** | Test edilmeli. İki proje aynı fikirde değil. |
| 6 | asusctl direct init: `5d bc 00` | G-Helper: `5d bc 01` + 50 ms bekleme | G-Helper Windows'ta doğrulanmış davranış; asusctl'in `DirectAddressingRaw`'ı bu makinede ölü. **G-Helper'ınki doğru kabul edilmeli.** |
| 7 | asusd `0x5d bd 01 b0 b1 b2 b3` (7 bayt) | G-Helper `0x5d BD 01 keyb bar lid rear 0xFF` (8 bayt) | Son `0xFF` baytının işlevi **bilinmiyor**. Lightbar bit0'ında da fark var. |
| 8 | OpenRGB'de 19b6 desteği | **Yok** (PID listesi tarandı) | OpenRGB laptop iç klavyelerini bu ailede desteklemiyor; ROG Ally (0x1ABE) tek istisna ve aynı protokolü kullanıyor. |

### Açık sorular (ölçülmedi)

1. GU606AX'in gerçek `BacklightType` baytı nedir? (§12 Adım 2)
2. Rapor `0xA5` (FEATURE 62) ve `0xC1/0xC2` (0xff82 sayfası) ne işe yarıyor?
   Hiçbir açık kaynak projede geçmiyor. **Kurcalanmamalı** (DFU riski).
3. 0x5D OUTPUT'a 128 bayt yazmak 64 bayta göre bir fark yaratıyor mu?
4. `0xBD` paketindeki 8. bayt (`0xFF`) ne?
5. Breathe'in ikinci rengi bu firmware'de çalışıyor mu (bayt 9 = 1 ile)?
6. `0xB4` (APPLY) gerçekten flash'a mı yazıyor, yoksa sadece "commit" mi?
   Yıpranma riski buna bağlı.
7. asusd'nin `write()` ile gönderdiği 0x5A paketi var mı? (kaynakta yok —
   parlaklığı LED sınıfından yapıyor; ama başka bir sürümde olabilir)

---

## 14. TÜM KAYNAKLAR

### Birincil kaynak kodu (indirildi ve doğrudan alıntılandı)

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
* Linux çekirdeği
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-asus.c
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hid-ids.h
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/drivers/hid/hidraw.c
  * https://git.kernel.org/pub/scm/linux/kernel/git/torvalds/linux.git/plain/include/uapi/linux/hidraw.h
* G-Helper (Windows referansı)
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

### İkincil / bağlam

* https://asus-linux.org/guides/missing-tpd-or-leds/ — "modeli aura_support.ron'a ekle" resmi rehberi
* https://asus-linux.org/manual/asusctl-manual/ — asusctl kılavuzu
* https://deepwiki.com/flukejones/asusctl/5.1-configuration-files — config dosyaları, `asusd_user_ledmodes.ron` önceliği
* https://deepwiki.com/seerge/g-helper/5.1-keyboard-backlight — G-Helper Aura mimarisi
* https://gitlab.com/asus-linux/asusctl/-/work_items/671 — "missing zones (Logo & Lightbar)", G614FR + 19b6
* https://github.com/flukejones/asusctl/issues/44 — GA605WI, "no entry for this model"
* https://gitlab.com/asus-linux/asusctl/-/issues/694 — TUF A16 FA608UP LED desteği isteği
* https://rog.asus.com/laptops/rog-zephyrus/rog-zephyrus-g16-2026/ — GU606 ürün sayfası (single-zone RGB)
* https://www.ultrabookreview.com/74177-asus-rog-zephyrus-g16-gu606/ — GU606 (Panther Lake, RTX 5090) incelemesi
* https://github.com/flukejones/rog-core — asusctl'in atası, protokolün ilk tersine mühendisliği
* https://www.spinics.net/lists/linux-input/msg68977.html — "[PATCH V6] HID: ASUS: Add support for ASUS N-Key keyboard"

### Bu makinedeki ölçümler (2026-07-31)

```
/sys/class/hidraw/hidraw*/device/uevent
/sys/bus/hid/devices/0003:0B05:19B6.0001/report_descriptor
/sys/bus/usb/devices/3-4/{idVendor,idProduct,bcdDevice,manufacturer,product,version,speed,bNumInterfaces}
/sys/bus/usb/devices/3-4/3-4:1.0/ep_81/{bEndpointAddress,type,wMaxPacketSize,interval}
/sys/class/leds/asus::kbd_backlight/{brightness,max_brightness,device}
/usr/lib/udev/rules.d/99-asusd.rules
/usr/share/asusd/aura_support.ron          (39021 bayt, 24 Tem 2026)
/etc/asusd/aura_19b6.ron
udevadm info -q all -n /dev/hidraw3
journalctl -u asusd -b
busctl --system introspect xyz.ljones.Asusd /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura
lsusb / /proc/bus/input/devices / modinfo hid_asus / pacman -Qi asusctl
```
