# 12 — Çapraz masaüstü EKRAN: 240 Hz ↔ 60 Hz (GNOME + KDE Plasma 6)

> Araştırma tarihi: **2026-07-31**
> Makine: ASUS ROG Zephyrus G16 **GU606AX** · CachyOS · kernel `7.1.5-1-cachyos`
> Panel: **Samsung ATNA60HU06-0**, 2560×1600, 240 Hz OLED, HDR (BT.2100), VRR (min 48 Hz)
> Oturum: **GNOME Shell 50.3 / mutter 50.3 / Wayland**
>
> ⚠️ **KDE Plasma bu makinede KURULU DEĞİL.** `plasmashell`, `kwin_wayland`,
> `kscreen-doctor`, `kwriteconfig6` yok; `/usr/share/wayland-sessions/` yalnızca
> `gnome.desktop` + `gnome-classic.desktop` içeriyor. Bu belgedeki **hiçbir KDE
> iddiası ölçüm değildir** — hepsi upstream kaynak kodu, protokol XML'i, ve hata
> kaydı okumasıdır.
>
> **Kanıt seviyeleri:** `[ÖLÇÜM]` = bu makinede bu oturumda doğrudan çalıştırıldı ·
> `[KAYNAK]` = upstream kod/protokol/issue, URL verildi · `[ÇIKARIM]` = kod
> okumasından türetilmiş yorum, denenmedi.

---

## ÖZET

Sekiz bulgu var; **beşi strateji r2'nin Faz 2 metnini doğrudan değiştiriyor.**

### 1. ⚠️ GNOME'da HDR, mod değiştirince **kendiliğinden KAPANIYOR** — `color-mode` her çağrıda tekrar gönderilmeli `[ÖLÇÜM]`

r2 §Faz 2 şöyle diyordu:

> ⚠️ `+vrr` varyantı **korunur**; **geçici** (persistent olmayan) yöntem seçilir
> ki `monitors.xml` ve HDR `colormode: bt2100` bozulmasın.

**Bu yarı yanlış.** `method=1` (temporary) gerçekten `monitors.xml`'i korur
`[ÖLÇÜM]` — ama **canlı HDR durumunu korumaz.** `ApplyMonitorsConfig`'in monitör
özellik sözlüğünde `color-mode` yoksa mutter onu `META_COLOR_MODE_DEFAULT` (=0)
kabul eder ve HDR'ı kapatır. Bu makinede birebir ölçüldü:

```
--> ApplyMonitorsConfig(method=1 TEMPORARY, mode=2560x1600@60.000, color-mode GONDERILMEDI)
MOD      : 2560x1600@240.000 -> 2560x1600@60.000
COLORMODE: 1 -> 0  *** BOZULDU ***
```

`color-mode` gönderilince korunuyor:

```
--> ApplyMonitorsConfig(method=1 TEMPORARY, mode=2560x1600@60.000, color-mode GONDERILDI)
MOD      : 2560x1600@240.000 -> 2560x1600@60.000
COLORMODE: 1 -> 1  KORUNDU
```

Kaynaktaki sebep (`meta-monitor-manager.c`):
```c
MetaColorMode color_mode = META_COLOR_MODE_DEFAULT;   /* ← varsayılan */
...
if (g_variant_lookup (properties_variant, "color-mode", "u", &color_mode_value))
  color_mode = color_mode_value;
```

Aynı şey `rgb-range` için de geçerli (`META_OUTPUT_RGB_RANGE_UNKNOWN`).
**Kural: GetCurrentState'ten okunan `color-mode` ve `rgb-range` her
ApplyMonitorsConfig çağrısında geri gönderilir.**

### 2. KDE'de bunun **tam tersi** — protokol delta tabanlı, HDR/VRR kendiliğinden korunuyor `[KAYNAK]`

`kde_output_configuration_v2` her özelliği ayrı bir istek olarak taşıyor ve
KWin sunucu tarafında `OutputChangeSet` **tamamen `std::optional`** alanlardan
oluşuyor. Gönderilmeyen alan değişmez. libkscreen istemci tarafı da yalnızca
**değişeni** gönderiyor (`waylandoutputdevice.cpp`, `setWlConfig`):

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

Yani `kscreen-doctor output.eDP-1.mode.N` **HDR'a ve VRR'a dokunmaz.**
İki masaüstü bu noktada **zıt** davranıyor — soyutlama katmanının ilk işi bu
farkı gizlemek.

### 3. KDE'de **"geçici mod" diye bir şey YOK** — her mod değişimi diske yazılıyor `[KAYNAK]`

`Workspace::applyOutputConfiguration()` başarılı her uygulamadan sonra
**koşulsuz** olarak `m_outputConfigStore->storeConfig(...)` çağırıyor, o da
`~/.config/kwinoutputconfig.json`'a `save()` yapıyor:

```cpp
auto error = kwinApp()->outputBackend()->applyOutputChanges(config);
if (error != OutputConfigurationError::None) {
    return error;
}
updateOutputs();
m_outputConfigStore->storeConfig(backendOutputs, m_lidSwitchTracker->isLidClosed());
```

Protokolde `persistent` bayrağı yok, `method` argümanı yok, KWin D-Bus'ında
karşılığı yok. **KDE tarafında "geri döndürülebilir geçici mod" uygulamanın
kendi sorumluluğudur:** özgün modu kendin hatırla, kendin geri yaz.

### 4. GNOME'da `method=2` (persistent) otomasyon için **kullanılamaz** — 20 saniyelik onay diyaloğu çıkıyor `[KAYNAK]`

`method=2` mutter'da `request_persistent_confirmation()` tetikliyor:
20 saniyelik geri sayım başlıyor ve gnome-shell **"Keep these display
settings?" modal diyaloğunu** açıyor. Kullanıcı "Keep Changes" demezse mutter
`restore_previous_config()` ile eski moda geri dönüyor. Bir arka plan servisi
için bu kabul edilemez. **Otomasyon `method=1` kullanmak zorunda.**

### 5. Masaüstü API'si **ŞART** — DRM/KMS'e doğrudan inmek mimari olarak imkânsız `[KAYNAK]`

Kernel `drivers/gpu/drm/drm_ioctl.c`:
```c
DRM_IOCTL_DEF(DRM_IOCTL_MODE_SETCRTC, drm_mode_setcrtc, DRM_MASTER),
DRM_IOCTL_DEF(DRM_IOCTL_MODE_ATOMIC, drm_mode_atomic_ioctl, DRM_MASTER),
```
`DRM_MASTER` bayrağı var ve `drm_auth.c`'de `drm_setmaster_ioctl()`:
```c
if (dev->master)
    return -EBUSY;
```
Bir cihaz düğümünde aynı anda **tek** master olabilir, o da compositor'dur.
`root` bile onu elinden alamaz (`-EBUSY`). `wlr-output-management-unstable-v1`
ise **ne mutter ne KWin** tarafından destekleniyor (KWin'in
`src/wayland/protocols/` dizininde yalnızca `wlr-layer-shell-unstable-v1` var).
xdg-desktop-portal'da ekran yapılandırma arayüzü yok
(`/usr/share/xdg-desktop-portal/portals/gnome.portal` `[ÖLÇÜM]`).
**Sonuç: iki ayrı arka uç yazmaktan kaçış yok.**

### 6. ⚠️ `kscreen-doctor output.X.mode.WxH@Hz` bu panelde **belirsiz** — sayısal mod kimliği kullanılmalı `[KAYNAK]`

`doctor.cpp` mod adını **listelerken** iki ondalıkla, **eşleştirirken**
yuvarlayarak üretiyor:

```cpp
/* showOutputs() — listeleme */
auto name = QStringLiteral("%1x%2@%3").arg(..., QString::number(mode->refreshRate(), 'f', 2));

/* findMode() — eşleştirme */
auto name = QStringLiteral("%1x%2@%3").arg(..., QString::number(qRound(mode->refreshRate())));
```

İki sonuç:
1. `kscreen-doctor -o` `2560x1600@240.00` yazıyor ama `mode.2560x1600@240.00`
   **eşleşmiyor**; `mode.2560x1600@240` eşleşiyor.
2. Bu panelde `60.000`, `59.987`, `59.972` üç mod da `qRound` sonrası
   **`2560x1600@60`** oluyor. `findMode` ilk eşleşeni döndürüyor →
   **hangi 60 Hz modunun uygulanacağı belirsiz.** Aynı şey `119.963` /
   `119.935` → `@120` için de geçerli.

**Kural: KDE arka ucunda mod her zaman sayısal `id` ile seçilir** (`-j`
JSON'undan okunur), asla `WxH@Hz` dizesiyle değil.

### 7. ⚠️ `kscreen-doctor` uygulama başarısız olsa bile **0 döndürüyor** `[KAYNAK]`

`doctor.cpp`, `configReceived()`:
```cpp
const auto ret = applyConfig();
if (!ret.has_value()) {
    cout << "applying config failed! " << ret.error() << "\n";
}
qApp->exit(0);      // ← her hâlükârda 0
```
Ayrıştırma hataları (`exit(2/3/5/9)`) sıfırdan farklı döner, ama **sürücü
reddi / KWin hatası 0 döner.** Etki teyidi stdout'ta `applying config failed!`
aranarak **ve** geri okumayla yapılmalı. (r2 §8'in "beş durumlu Sonuç" felsefesi
burada birebir işliyor: dönüş değeri yalancıdır, geri okuma esastır.)

### 8. Pil/AC'ye göre otomatik Hz **iki masaüstünde de YOK** — çakışma riski sıfır `[ÖLÇÜM + KAYNAK]`

| masaüstü | durum | kanıt |
|---|---|---|
| GNOME | özellik yok; istek 2022'den beri açık, `2. Needs Design` etiketli, son güncelleme 2022-04-15 | mutter#2122; `gsettings list-recursively org.gnome.settings-daemon.plugins.power` çıktısında Hz ile ilgili **hiçbir anahtar yok** `[ÖLÇÜM]` |
| KDE | özellik yok; istek `CONFIRMED`, 2026-01-04 açıldı | bugs.kde.org #514146 (systemsettings/kcm_powerdevilprofilesconfig); PowerDevil'in `daemon/actions/bundled/` dizininde yalnızca brightness / dim / dpms / buttons / powerprofile / runscript / suspend eylemleri var — **refresh yok** |

Yani bu özellik uygulamanın **gerçek katma değeri**, ve hiçbir masaüstü
bileşeniyle yarışmıyor.

---

## 0. Doğrulama ortamı `[ÖLÇÜM]`

```
GNOME Shell        50.3
mutter             50.3-1.2
XDG_SESSION_TYPE   wayland
WAYLAND_DISPLAY    wayland-0
DBUS_SESSION_BUS_ADDRESS  unix:path=/run/user/1000/bus

DRM aygıtları:
  crw-rw----+ 1 root video  226,0   /dev/dri/card0        ← Intel/xe, panel burada
  crw-rw----+ 1 root video  226,1   /dev/dri/card1        ← NVIDIA
  crw-rw-rw-  1 root render 226,128 /dev/dri/renderD128
  crw-rw-rw-  1 root render 226,129 /dev/dri/renderD129

KDE paketleri (kurulu DEĞİL, depoda mevcut sürüm):
  extra/plasma-workspace  6.7.3-1
  extra/libkscreen        6.7.3-1     (kscreen-doctor bu pakette)
  extra/kscreen           6.7.3-1
```

Test sırasında `~/.config/monitors.xml` yedeklendi; tüm testler `method=1`
(temporary) ile yapıldı ve **dosya değişmedi** (`diff` boş). Testler sonunda
sistem 240 Hz + `color-mode=1` (HDR) durumuna geri döndürüldü.

---

## 1. GNOME — `org.gnome.Mutter.DisplayConfig`

### 1.1 Canlı introspection XML `[ÖLÇÜM]`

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

> `GetResources` / `ApplyConfiguration` **eski (X11 çağı) API'dir.** Wayland'da
> `GetCurrentState` / `ApplyMonitorsConfig` kullanılır. r2 doğru API'yi seçmiş.

### 1.2 `GetCurrentState` şeması — upstream belgesi `[KAYNAK]`

`data/dbus-interfaces/org.gnome.Mutter.DisplayConfig.xml` yorumundan, tam:

```
@monitors  a((ssss)a(siiddada{sv})a{sv})   — bağlı fiziksel monitörler
  * s connector : bağlayıcı adı (HDMI-1, DP-1, eDP-1 …)
  * s vendor    : üretici
  * s product   : ürün adı
  * s serial    : ürün seri no
  * a(siiddada{sv}) modes:
      * s  id                : mod kimliği (DİZE — birebir geri gönderilecek)
      * i  width             : fiziksel piksel genişliği
      * i  height            : fiziksel piksel yüksekliği
      * d  refresh rate      : tazeleme hızı
      * d  preferred scale   : hesaplanan tercih edilen ölçek
      * ad supported scales  : bu modun desteklediği ölçekler
      * a{sv} properties:
          - "is-current"        (b)
          - "is-preferred"      (b)
          - "is-interlaced"     (b)
          - "refresh-rate-mode" (s) : "variable" | "fixed"  (yoksa "fixed")
  * a{sv} properties:
      - "width-mm"  (i)
      - "height-mm" (i)
      - "is-underscanning" (b)
      - "max-screen-size" (ii)
      - "is-builtin" (b)
      - "display-name" (s)
      - "privacy-screen-state" (bb)
      - "min-refresh-rate" (i)   : VRR etkinken en düşük tazeleme
      - "is-for-lease" (b)
      - "color-mode" (u)
      - "supported-color-modes" (au)
      - "rgb-range" (u)

Renk modları:      0 : default     1 : BT.2100
RGB nicemleme:     1 : auto        2 : full        3 : limited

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

⚠️ **Belge eksiği:** XML yorumunda renk modları `0` ve `1` olarak yazılı, ama
`src/backends/meta-output.h` üç değer tanımlıyor ve bu makine üçünü de
destekliyor:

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

`sdr-native` GNOME 50'de eklendi (geniş renk gamlı ekranlarda SDR içeriğin doğru
gösterimi).

### 1.3 Bu makinenin ham `GetCurrentState` çıktısı `[ÖLÇÜM]`

Toplam **48 805 bayt**, 2560×1600'de 18 mod (9 sabit + 9 `+vrr`), toplam çok
sayıda düşük çözünürlük. Panel özellik sözlüğü ve mantıksal monitör:

```
serial = uint32 2

monitor spec = ('eDP-1', 'SDC', 'ATNA60HU06-0 ', '0x00000000')
                                  ↑ SONDAKİ BOŞLUK GERÇEK — kırpma!

monitor properties = {
  'is-builtin':            <true>,
  'display-name':          <'Yerleşik monitör'>,
  'min-refresh-rate':      <48>,
  'is-for-lease':          <false>,
  'color-mode':            <uint32 1>,           ← BT.2100 = HDR AÇIK
  'supported-color-modes': <[uint32 0, 2, 1]>,   ← default, sdr-native, bt2100
  'rgb-range':             <uint32 1>            ← auto
}

logical_monitors = [ (0, 0, 1.25, uint32 0, true,
                      [('eDP-1','SDC','ATNA60HU06-0 ','0x00000000')], {}) ]

properties = { 'layout-mode': <uint32 1>, 'supports-changing-layout-mode': <true> }
```

2560×1600 mod kimliklerinin **tam listesi** (birebir bu dizeler kullanılacak):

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

240 Hz modunun destekli ölçekleri:
`[1.0, 1.25, 1.3333333730697632, 1.6666666269302368, 2.0, 2.5, 2.6666667461395264, 3.3333332538604736]`
Şu anki ölçek **1.25**.

`+vrr` varyantı **ayrı bir mod kimliği**; özellik sözlüğünde
`{'refresh-rate-mode': <'variable'>}` taşıyor. Sabit varyantın sözlüğü boş.
**Şu an aktif olan mod `2560x1600@240.000` — yani `+vrr` DEĞİL, VRR kapalı**
`[ÖLÇÜM]`.

### 1.4 `ApplyMonitorsConfig` şeması `[KAYNAK]`

```
@serial  : GetCurrentState'ten alınan seri no
@method  : 0 = verify      (doğrula, uygulama)
           1 = temporary   (uygula, diske YAZMA)
           2 = persistent  (uygula ve monitors.xml'e yaz — ONAY DİYALOĞU AÇAR)

@logical_monitors  a(iiduba(ssa{sv}))
  * i  layout x
  * i  layout y
  * d  scale
  * u  transform
  * b  primary
  * a(ssa{sv}) monitörler:
      * s connector
      * s monitor mode ID
      * a{sv} monitor properties:
          - "underscanning" (b)
          - "color-mode"    (u)   ← "Defaults to default." ⚠️
          - "rgb-range"     (u)   ← kodda okunuyor, XML belgesinde yazılı değil

@properties  a{sv}
  * "layout-mode"       (u)
  * "monitors-for-lease" (a(ssss))
```

### 1.5 ⚠️ `color-mode` tuzağı — kaynak + ölçüm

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

`ApplyMonitorsConfig` **tam durum** (full-state) API'sidir: gönderilmeyen her
şey varsayılana döner. Ölçüm §ÖZET-1'de.

### 1.6 `~/.config/monitors.xml` — bu makinedeki gerçek içerik `[ÖLÇÜM]`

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

`meta-monitor-config-store.c`'de yazıcı tarafındaki eleman adları `[KAYNAK]`:

| eleman | değerler |
|---|---|
| `<colormode>` | `bt2100` · `sdr-native` · (yoksa default) |
| `<rgbrange>` | `auto` · `full` · `limited` |
| `<ratemode>` | `variable` (yalnızca VRR modunda yazılıyor) |

```c
g_string_append_printf (buffer, "%s<rgbrange>%s</rgbrange>\n", ...);
...
color_mode_str = "bt2100";      /* META_COLOR_MODE_BT2100 */
color_mode_str = "sdr-native";  /* META_COLOR_MODE_SDR_NATIVE */
g_string_append_printf (buffer, "%s<colormode>%s</colormode>\n", ...);
...
g_string_append_printf (buffer, "          <ratemode>variable</ratemode>\n");
```

Şu anki dosyada `<ratemode>` **yok** → kayıtlı yapılandırmada VRR kapalı.

### 1.7 `method=2` neden otomasyon için kullanılamaz `[KAYNAK]`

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
  restore_previous_config (manager);   /* ← 20 s içinde onaylanmazsa GERİ AL */
  manager->persistent_timeout_id = 0;
}
```

`meta_monitor_manager_handle_apply_monitors_config()` içinde:
```c
if (method == META_MONITORS_CONFIG_METHOD_PERSISTENT)
  request_persistent_confirmation (manager);
```

gnome-shell tarafı (`js/ui/windowManager.js`):
```js
this._shellwm.connect('confirm-display-change', this._confirmDisplayChange.bind(this));
...
const title = _('Keep these display settings?');
this._cancelButton = this.addButton({ label: _('Revert Settings'), action: this._onFailure.bind(this), key: Clutter.KEY_Escape });
this._okButton     = this.addButton({ label: _('Keep Changes'),   action: this._onSuccess.bind(this), default: true });
```

Geri sayım gnome-shell'de saniyede bir güncelleniyor
(*"Settings changes will revert in %d seconds"*). Onaylama D-Bus'ta **teşhir
edilmemiş** — yalnızca gnome-shell'in `complete_display_change(true)`
çağrısıyla mümkün. Yani **dışarıdan bir istemci `method=2`'yi onaylayamaz.**

### 1.8 `serial` semantiği ve hata biçimleri `[ÖLÇÜM + KAYNAK]`

`serial` **her ApplyMonitorsConfig'te artmaz**; yalnızca donanım durumu yeniden
okunduğunda artar (`meta_monitor_manager_real_read_current_state()` içinde
`manager->serial++`). Bu makinede onlarca uygulamadan sonra hâlâ `2` `[ÖLÇÜM]`.

Hata mesajları `[ÖLÇÜM]`:

```
[bayat serial]
GDBus.Error:org.freedesktop.DBus.Error.AccessDenied:
    The requested configuration is based on stale information

[geçersiz mod kimliği '2560x1600@60']
GDBus.Error:org.freedesktop.DBus.Error.InvalidArgs:
    Invalid mode '2560x1600@60' specified
```

→ **Mod kimliği tam dize eşleşmesi ister**; `240` yerine `240.000` yazmak
zorunlu. Yuvarlama/normalizasyon yok (KDE'nin aksine).

`method=0` (verify) uygulamıyor, sadece doğruluyor `[ÖLÇÜM]` — "bu mod bu
makinede geçerli mi?" sorusunun ucuz cevabı.

### 1.9 Gecikme ölçümü `[ÖLÇÜM]`

`ApplyMonitorsConfig` D-Bus çağrısının dönüş süresi, 3 tur gidiş-dönüş:

```
tur1 -> 2560x1600@60.000              9.1 ms
tur1 -> 2560x1600@240.000             9.2 ms
tur2 -> 2560x1600@60.000             10.7 ms
tur2 -> 2560x1600@240.000            26.4 ms
tur3 -> 2560x1600@60.000             13.7 ms
tur3 -> 2560x1600@240.000             9.4 ms
```

`GetCurrentState`'in yeni modu göstermesi 240→60 geçişinde **28.4 ms**.
Ekran kararmadı, mod anahtarlaması gözle fark edilmiyor.

⚠️ Bir kez **1262 ms**'lik bir aykırı değer görüldü (60→240 yönünde, art arda
hata testlerinden hemen sonra). Yani **25 sn'lik D-Bus zaman aşımı yeterli ama
çağrı bloklayıcıdır** — GUI ana döngüsünden asenkron çağrılmalı.

### 1.10 Geçici (`method=1`) yapılandırma ne zaman kaybolur `[KAYNAK / ÇIKARIM]`

`meta_monitor_manager_ensure_configured()` yeniden yapılandırma gerektiren her
olayda (hotplug, lid, resume, GPU yeniden okuma) şu sırayla deniyor:

```c
use_stored_config = should_use_stored_config (manager);
if (use_stored_config)
  method = META_MONITORS_CONFIG_METHOD_PERSISTENT;
...
if (use_stored_config)
  {
    config = meta_monitor_config_manager_get_stored (manager->config_manager);
    ... /* monitors.xml — 240 Hz — ÖNCE BU DENENİYOR */
  }
/* ancak bu başarısız olursa current → previous → linear → fallback */
```

```c
static gboolean
should_use_stored_config (MetaMonitorManager *manager)
{
  return (manager->in_init ||
          !meta_monitor_manager_has_hotplug_mode_update (manager));
}
```

`[ÇIKARIM]` Dizüstü panelinde `has_hotplug_mode_update` normalde yanlış →
`use_stored_config` doğru → **her yeniden yapılandırma olayında
`monitors.xml`'deki 240 Hz geri gelir.** Geçici 60 Hz suspend/resume, kapak
kapama/açma, harici monitör takma sonrası kaybolur.

**Tasarım sonucu:** oturum ajanı `MonitorsChanged` sinyalini **dinlemek ve
gerekirse yeniden uygulamak zorundadır.** Bu, r2 §Faz 2'nin bitiş kriterine
eklenmeli.

### 1.11 Çalışan referans kod (bu makinede doğrulandı) `[ÖLÇÜM]`

```python
#!/usr/bin/env python3
"""GNOME arka ucu: mod değiştir, color-mode ve rgb-range'i koru."""
import gi
from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)

def _call(method, params=None, sig_out=None):
    return bus.call_sync(
        "org.gnome.Mutter.DisplayConfig", "/org/gnome/Mutter/DisplayConfig",
        "org.gnome.Mutter.DisplayConfig", method, params, sig_out,
        Gio.DBusCallFlags.NONE, 25000, None)

def durum():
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

def hz_uygula(st, mode_id, kalici=False):
    x, y, scale, transform, primary, _spec, _p = st["logical"]
    monprops = {"color-mode": GLib.Variant("u", st["color_mode"])}
    if st["rgb_range"]:                   # 0 = UNKNOWN, gönderme
        monprops["rgb-range"] = GLib.Variant("u", st["rgb_range"])
    params = GLib.Variant(
        "(uua(iiduba(ssa{sv}))a{sv})",
        (st["serial"],
         2 if kalici else 1,              # 2 → 20 sn'lik ONAY DİYALOĞU açar!
         [(x, y, scale, transform, primary, [(st["conn"], mode_id, monprops)])],
         {}))
    _call("ApplyMonitorsConfig", params, GLib.VariantType("()"))

# Kullanım
st = durum()
hz_uygula(st, "2560x1600@60.000")         # HDR korunur
```

**Kritik ayrıntı:** GLib.Variant'ı iç içe kurarken önceden oluşturulmuş bir
`GLib.Variant` nesnesini tuple'a gömmek `TypeError: Expected GLib.Variant, but
got int` verir. Tüm yapı **tek** `GLib.Variant(format, value)` çağrısında
kurulmalı; yalnızca `a{sv}` sözlüğünün *değerleri* `GLib.Variant` olur `[ÖLÇÜM]`.

---

## 2. KDE Plasma 6

### 2.1 Mimari: ekran yapılandırması **D-Bus'ta değil, Wayland protokolünde** `[KAYNAK]`

Bu, GNOME'a göre en büyük yapısal fark. `org.kde.KWin` D-Bus arayüzünün **tam**
metot listesi (`src/dbusinterface.h`):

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
    QString activeOutputName();          // ← ekranla ilgili TEK metot
    Q_NOREPLY void showDebugConsole();
    Q_NOREPLY void replace();
    QVariantMap queryWindowInfo();
    QVariantMap getWindowInfo(const QString &uuid);
    Q_NOREPLY void showDesktop(bool show);
};
```

Diğer KWin D-Bus arayüzleri: `org.kde.kwin.Compositing`,
`org.kde.KWin.VirtualDesktopManager`, `org.kde.KWin.Plugins`.
**Hiçbirinde mod / tazeleme hızı / HDR / VRR yok.**

Ekran yapılandırmasının tek yolu **`kde_output_management_v2` Wayland
protokolüdür.** Bunun anlamı:

| istemci | yol |
|---|---|
| C++ | `libkscreen` (`KF6::Screen`) |
| CLI | `kscreen-doctor` (libkscreen'in `src/doctor/` alt dizini) |
| Python | **doğrudan bağlama YOK** → `kscreen-doctor` alt süreci |
| Rust | `wayland-client` + protokol XML'inden üretim (yüksek maliyet) |

`[ÇIKARIM]` **Uygulamanın KDE arka ucu pratikte `kscreen-doctor` alt süreci
olmak zorunda.** Kendi Wayland istemcisini yazmak, `libkscreen`'in
`waylandconfig.cpp` + `waylandoutputdevice.cpp` + `waylandoutputmanagement.cpp`
dosyalarının (~1500 satır) işlevini yeniden üretmek demektir.

### 2.2 `kde-output-management-v2` protokolü — ham XML `[KAYNAK]`

Sürüm **22** (master, 2026-07-31). Toplam 539 satır. Çekirdek istekler:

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

VRR ve HDR istekleri:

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

Sürüm geçmişi (hangi özellik hangi protokol sürümünde geldi):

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

**Tazeleme hızı birimi mHz** (`kde-output-device-v2.xml`):
```xml
<event name="refresh">
  <description summary="mode refresh rate">
    This event describes the mode's fixed vertical refresh rate. It is only
    sent if the mode has a fixed refresh rate.
  </description>
  <arg name="refresh" type="int" summary="vertical refresh rate in mHz"/>
</event>
```

### 2.3 `kscreen-doctor` — tam sözdizimi (kaynaktaki yardım metni) `[KAYNAK]`

`src/doctor/main.cpp`, birebir:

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

Bayraklar: `-o|--outputs`, `-j|--json`, `-d|--dpms <off|on|show>`, `-h|--help`.

Hata kodları (main.cpp yorumu):
```
2 : general parse error
3 : output id parse error
4 : mode id parse error
5 : position parse error
8 : invalid output id
9 : invalid mode id
```

`parseOutputArgs()`'ın desteklediği **tam** alt komut listesi (doctor.cpp):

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
output.X.maxbpc.N|automatic        (6-16, çift)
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

`X` yerine: bağlayıcı adı (`eDP-1`), UUID, sayısal id, veya özel değer
**`activeOutput`** (KWin'in `org.kde.KWin.activeOutputName()` D-Bus metodunu
çağırıp o anki aktif ekranı bulur):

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

### 2.4 ⚠️ Mod adı belirsizliği — kaynak kanıtı `[KAYNAK]`

**Listeleme** (`showOutputs()`, iki ondalık):
```cpp
auto name = QStringLiteral("%1x%2@%3")
                .arg(QString::number(mode->size().width()),
                     QString::number(mode->size().height()),
                     QString::number(mode->refreshRate(), 'f', 2));
if (mode == output->currentMode())    name = green + name + QLatin1Char('*') + cr;
if (mode == output->preferredMode())  name = name + QLatin1Char('!');
cout << " " << mode->id() << ":" << name << " ";
```

**Eşleştirme** (`findMode()`, tam sayıya yuvarlama):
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

Bu panelde KWin'in bildireceği tazeleme hızları (mHz→Hz, `CvtModeline::refreshRate()`
= `(clock * 1000000LL / htotal + vtotal / 2) / vtotal`, tam sayı mHz):

| gerçek Hz (mutter) | KDE'nin göstereceği | `qRound` adı |
|---|---|---|
| 240.00021 | `2560x1600@240.00` | `2560x1600@240` |
| 164.96503 | `@164.97` | `@165` |
| 143.95622 | `@143.96` | `@144` |
| 119.96276 | `@119.96` | **`@120`** |
| 119.935 | `@119.94` | **`@120`** ← çakışma |
| 89.950 | `@89.95` | `@90` |
| 60.000 | `@60.00` | **`@60`** |
| 59.987 | `@59.99` | **`@60`** ← çakışma |
| 59.972 | `@59.97` | **`@60`** ← çakışma |

`findMode` ilk eşleşeni döndürür; `output->modes()` bir `QMap<QString, ModePtr>`
olduğu için **dize sıralı** gezilir (`"1", "10", "11", …, "2", …`) — yani
hangi 60 Hz modunun seçileceği mod kimliği atama sırasına bağlıdır.

**`kscreenctl` bu hatayı düzeltmiş** (`util.cpp`, 0.01 Hz toleransı):
```cpp
KScreen::ModePtr mode;
for (const auto &candidate : availableModes) {
    if (candidate->size() != QSize(*width, *height)) continue;
    if (std::abs(candidate->refreshRate() - *refreshRate) < 0.01) mode = candidate;
}
return mode;
```
Bu toleransla `2560x1600@60` yalnızca `60.000`'i yakalar (`59.987` 0.013 uzakta).

### 2.5 ⚠️ Mod kimlikleri **istemci tarafında üretiliyor** `[KAYNAK]`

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

Yani `1`, `2`, `3` … numaraları **compositor'dan gelmiyor**; her `kscreen-doctor`
süreci modları aldığı sırayla kendisi numaralandırıyor. Uygulamada:

- Aynı KWin oturumunda arka arkaya iki çağrı **aynı** kimlikleri üretir
  (KWin modları hep aynı sırada gönderir) → `-j` ile oku, hemen kullan: güvenli.
- KWin yeniden başlarsa, sürücü değişirse, ya da özel bir mod eklenirse
  kimlikler **kayabilir** → kalıcı yapılandırmada mod kimliği saklamak
  **yanlış**; `WxH@Hz` saklanır, kullanım anında kimliğe çevrilir.

### 2.6 `kscreen-doctor -j` JSON anahtarları `[KAYNAK]`

`src/configserializer.cpp`'nin ürettiği anahtar kümesi (tam):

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

Bu, KDE arka ucunun **okuma** yolu: `kscreen-doctor -j` → JSON → `modes[]`
içinden hedef `refreshRate`'e en yakın modun `id`'sini al →
`kscreen-doctor output.<name>.mode.<id>`.

### 2.7 `kscreenctl` — YENİ, ama **henüz yayınlanmadı** `[KAYNAK]`

`plasma/kscreen` deposunda 2026-07-24'te tek commit'te eklendi
("kscreenctl: New utility", Vlad Zahorodnii). Son etiket **v6.7.3
(2026-07-14)** — yani `kscreenctl` **6.7.3'te YOK**, en erken 6.8'de gelir.
Arch/CachyOS depolarında bugün `kscreen 6.7.3-1` `[ÖLÇÜM]`.

Alt komutlar (`kscreenctl/command/output/`):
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
Üst düzey: `identify`, `list-outputs`, `off`, `on`.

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

`applyConfig` burada **doğru** çıkış kodu döndürüyor:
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

`[ÇIKARIM]` **Bugün `kscreen-doctor`'a yaz, `kscreenctl`'i arka uçta ikinci
öncelik olarak yokla** (`which kscreenctl` → varsa onu tercih et). İkisinin
sözdizimi tamamen farklı, ama ikisi de aynı libkscreen API'sini kullanıyor.

### 2.8 KDE'de HDR — mod değişimi bozmuyor, ama **hdr + wcg birlikte** açılmalı `[KAYNAK]`

Delta modeli §ÖZET-2'de kanıtlandı. Buna ek bir tuzak: bugs.kde.org **#494157**
("Switching to HDR with kscreen-doctor does not work (regression)", KScreen
6.1.5) `RESOLVED NOT A BUG` kapandı. Geliştirici Amine Hassane'ın 2. yorumu:

> Yalnızca `hdr.enable` yetmiyor; `wcg.enable` de gerekiyor — *"But this was
> always the case."*

Bunun için `hdrAndWcg.enable|disable|toggle` birleşik komutu var.
`kscreen-doctor -j`'de `hdr` ve `wcg` **ayrı** alanlar; ikisi de `true` olmalı.

KWin'in yeni bir ekran için varsayılanları (`outputconfigurationstore.cpp`):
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

→ **KDE'de HDR ve VRR ilk açılışta KAPALI**; GNOME'un aksine kullanıcı elle
açmak zorunda. Uygulama "HDR şu an açık mı" diye sormalı, varsaymamalı.

### 2.9 KDE'de VRR — moddan **bağımsız bir politika** `[KAYNAK]`

GNOME: VRR mod kimliğinin parçası (`…+vrr`) → mod seçince VRR de seçilir.
KDE: VRR ayrı bir `vrrPolicy` alanı (`Never` / `Always` / `Automatic`) →
mod değişimi VRR'a **dokunmaz**.

Bu, soyutlamada gizlenmesi gereken ikinci büyük fark:

```
GNOME:  set_refresh(60, vrr=True)  → mode_id = "2560x1600@60.000+vrr"
KDE:    set_refresh(60, vrr=True)  → output.eDP-1.mode.<id>  +  output.eDP-1.vrrpolicy.automatic
                                     (ikinci komut yalnızca politika değişiyorsa)
```

### 2.10 Kalıcılık: `~/.config/kwinoutputconfig.json` — tam biçim `[KAYNAK]`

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
→ `$XDG_CONFIG_HOME/kwinoutputconfig.json`, pratikte `~/.config/kwinoutputconfig.json`.

Dosya **iki bölümlü bir JSON dizisi**: `{"name":"outputs","data":[…]}` ve
`{"name":"setups","data":[…]}`.

`outputs[]` girdisinde yazılan **tüm** anahtarlar (kaynaktan, yazılış sırasıyla):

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

Dize değerleri:
```
transform  : "Normal" | "Rotated90" | "Rotated180" | "Rotated270"
             | "Flipped" | "Flipped90" | "Flipped180" | "Flipped270"
rgbRange   : "Automatic" | "Limited" | "Full"
vrrPolicy  : "Never" | "Automatic" | "Always"
autoRotation: "Never" | "InTabletMode" | "Always"
colorPowerTradeoff : "PreferEfficiency" | "PreferAccuracy"
edrPolicy  : "never" | "always"          ← küçük harf! diğerleri büyük harf
```

⚠️ **`refreshRate` mHz cinsindendir** (240 Hz → `240000`). KWin'in
`BackendOutput::refreshRate()` belgesi: *"Returns the approximate vertical
refresh rate of this output, **in mHz**."*

`setups[]` girdisi:
```json
{ "lidClosed": false,
  "outputs": [ { "enabled": true, "outputIndex": 0, "priority": 0,
                 "position": {"x":0,"y":0}, "replicationSource": "" } ] }
```

**Plasma 5 mirası:** `kwinoutputconfig.json`'da girdi yoksa KWin
`~/.local/share/kscreen/<md5>` dosyalarını okuyup taşıyor
(`src/kscreenintegration.cpp`):
```cpp
const QString kscreenJsonPath = QStandardPaths::locate(QStandardPaths::GenericDataLocation,
                                                       QStringLiteral("kscreen/") % hash);
```

### 2.11 ⚠️ Görev metnindeki `kscreenlockerrc` düzeltmesi

`~/.config/kscreenlockerrc` **ekran kilidi** (screen *locker*) ayar dosyasıdır —
zaman aşımı, duvar kâğıdı, "wake and lock". Tazeleme hızı / mod / HDR ile
**hiçbir ilgisi yoktur.** Ekran yapılandırmasının kalıcılık dosyaları:

| dosya | ne | kim yazar |
|---|---|---|
| `~/.config/kwinoutputconfig.json` | **Plasma 6'da tek gerçek kaynak**: mod, ölçek, HDR, VRR, parlaklık | KWin, her başarılı uygulamadan sonra |
| `~/.local/share/kscreen/<md5>` | Plasma 5 mirası, yalnızca **okunur** (göç için) | eski kded modülü |
| `~/.config/kscreenlockerrc` | ekran kilidi — **ilgisiz** | kscreenlocker |
| `~/.config/kwinrc` | KWin genel ayarları (efektler, tiling…) — ekran modu **burada değil** | KWin/systemsettings |

### 2.12 KDE'nin öntanımlı mod seçimi `[KAYNAK]`

`OutputConfigurationStore::chooseMode()` yeni bir ekranda ne seçer:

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

→ KDE bu panelde varsayılan olarak **2560×1600 @ 240 Hz** seçer (50000 mHz = 50 Hz
alt sınırı geçiyor). Ayrıca "Generated" bayraklı (CVT üretimi) modları
varsayılan olarak seçmez.

---

## 3. Masaüstünden bağımsız alternatifler — hepsi kapalı

### 3.1 DRM/KMS'e doğrudan — **imkânsız** `[KAYNAK]`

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

**Okuma serbest, yazma `DRM_MASTER` istiyor.** `drm_auth.c`:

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
		return -EBUSY;            /* ← compositor master ise BURADA BİTER */
	...
}
```

`root` bile `-EBUSY` alır. Compositor `DROP_MASTER` yapmadıkça (yalnızca VT
değişiminde yapar) `drmModeSetCrtc` çağrılamaz.

**Yan yol var mı?**
- **DRM lease** (`DRM_IOCTL_MODE_CREATE_LEASE`): compositor bir konnektörü
  istemciye kiralayabilir (VR başlıkları için). mutter bunu `is-for-lease`
  özelliğiyle destekliyor `[ÖLÇÜM: bu monitörde false]` — ama kiralanan ekran
  **compositor'un elinden tamamen çıkar**, masaüstü orada görüntülenemez.
  Dizüstü paneli için anlamsız.
- **VT değiştirip TTY'de mod ayarlamak**: masaüstü oturumu bırakılmadan olmaz.

### 3.2 `wlr-output-management-unstable-v1` — **ikisi de desteklemiyor** `[KAYNAK]`

KWin'in `src/wayland/protocols/` dizininin **tam** içeriği:
```
README.md
wlr-layer-shell-unstable-v1.xml      ← wlr'den YALNIZCA bu
xx-fractional-scale-v2.xml
xx-pip-v1.xml
```
KWin'in kendi çıkış protokolleri: `src/wayland/outputmanagement_v2.cpp`,
`outputdevice_v2.cpp`, `output_order_v1.cpp` — hepsi KDE'ye özel.

mutter'ın `src/wayland/` dizininde çıkışla ilgili tek dosya
`meta-wayland-outputs.c` (`wl_output` + `xdg-output`, **salt okunur**);
`wlr-*` hiç yok.

KDE'nin gerekçesi (bugs.kde.org #479701): wlr protokolü KDE protokolünün
özelliklerinin yarısını taşımıyor ve yeni özellik eklenince hızla
uyarlanamıyor.

### 3.3 xdg-desktop-portal — ekran yapılandırma portalı **yok** `[ÖLÇÜM]`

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
`DisplayConfig` / `Output` / `Monitor` diye bir portal arayüzü yok, taslak
hâlinde de yok.

> Yan not: `org.freedesktop.impl.portal.GlobalShortcuts` **hem GNOME hem KDE'de
> var** — r2 §Faz 1'in `gsettings custom-keybindings` sorunu için gerçek çapraz
> masaüstü çözümü budur. Ayrı araştırma konusu, burada yalnızca işaret ediyorum.

### 3.4 Sonuç

**Masaüstü API'si şart.** Üç yol da kapalı: DRM master tek, wlr protokolü
desteklenmiyor, portal yok. Uygulama iki arka uç yazacak.

---

## 4. Ortak soyutlama önerisi

### 4.1 Yetenek farkları — soyutlamanın gizlemesi gerekenler

| konu | GNOME | KDE Plasma 6 | soyutlamada |
|---|---|---|---|
| taşıma | oturum D-Bus | Wayland protokolü (pratikte CLI alt süreci) | arka uç detayı |
| mod kimliği | dize, compositor üretir (`2560x1600@240.000`) | sayı, **istemci** üretir (`1`, `2`, …) | dışarı **asla** sızmaz; `(w, h, hz)` üçlüsü |
| eşleştirme | **birebir dize**, yuvarlama yok | `qRound` (doctor) / ±0.01 Hz (kscreenctl) | üçlüden kimliğe çeviri arka uçta |
| VRR | mod kimliğine gömülü (`+vrr`) | ayrı `vrrPolicy` alanı | `set_refresh(hz, vrr: Option<bool>)` |
| HDR mod değişiminde | **KENDİLİĞİNDEN KAPANIR** | korunur | arka uç `color-mode`'u geri gönderir |
| geçici uygulama | `method=1` (diske yazmaz) | **YOK**, her şey diske yazılır | `Kalicilik::{Gecici, Kalici}` — KDE'de `Gecici` = "eskisini hatırla + geri yaz" |
| kalıcı uygulama | `method=2` → **20 sn onay diyaloğu** | normal davranış | GNOME'da `Kalici` = `method=1` + `monitors.xml`'i **kendin yaz**? **HAYIR** — bkz. §4.4 |
| doğrulama (dry-run) | `method=0` (verify) | yok | `dogrula()` GNOME'da gerçek, KDE'de mod listesi kontrolü |
| hata bildirimi | D-Bus hatası, açıklayıcı | `kscreen-doctor` **exit 0** + stdout | arka uç geri okumayla teyit eder |
| değişim sinyali | `MonitorsChanged` (D-Bus) | `kde_output_device_v2.done` (Wayland) / yoklama | `degisim_izle()` — KDE'de yoklama `[ÇIKARIM]` |
| dış müdahale sonrası geri gelme | hotplug/resume'da `monitors.xml` geri gelir | kalıcı olduğu için geri gelmez | ikisinde de yeniden uygulama gerekir |

### 4.2 Önerilen `Ekran` trait'i (Rust)

```rust
/// Tazeleme hızı milihertz (mHz) cinsinden tutulur — KDE'nin doğal birimi,
/// GNOME'un f64'ünü kayıpsız yuvarlar. 240.00021 Hz → 240_000 mHz.
pub type MilliHz = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vrr { Kapali, Acik, Otomatik }        // KDE: never/always/automatic
                                               // GNOME: yalnız Kapali/Acik anlamlı

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenkModu { Varsayilan, Bt2100, SdrNative }   // GNOME 0/1/2
                                                      // KDE: (hdr, wcg) çiftine eşlenir

#[derive(Clone, Debug)]
pub struct Mod {
    pub genislik: u32,
    pub yukseklik: u32,
    pub hz: MilliHz,
    pub vrr_yetenegi: bool,     // GNOME: "+vrr" ikizi var mı
    pub tercih_edilen: bool,
    pub simdiki: bool,
}

#[derive(Clone, Debug)]
pub struct EkranDurumu {
    pub baglayici: String,          // "eDP-1"
    pub dahili: bool,
    pub simdiki: Mod,
    pub modlar: Vec<Mod>,
    pub renk_modu: RenkModu,
    pub vrr: Vrr,
    pub min_hz: Option<MilliHz>,    // GNOME "min-refresh-rate"
}

#[derive(Clone, Copy, Debug)]
pub enum Kalicilik {
    /// Oturum boyunca; yeniden başlatınca eski hâl.
    /// GNOME: method=1. KDE: eski modu kaydet + çıkışta geri yaz.
    Gecici,
    /// Kalıcı. KDE: doğal. GNOME: bkz. §4.4 — DESTEKLENMİYOR.
    Kalici,
}

/// r2 §8'in beş durumlu Sonuç'u burada da geçerli.
#[derive(Debug)]
pub enum Sonuc {
    Uygulandi,
    YazildiEtkiYok,            // komut kabul edildi, geri okuma değişmemiş
    YazildiEtkiOlculemedi,
    Desteklenmiyor,            // ör. GNOME'da Kalicilik::Kalici
    Hata(String),
}

pub trait Ekran {
    fn durum(&self) -> Result<Vec<EkranDurumu>, Hata>;

    /// Hedef hıza EN YAKIN modu seçer (tam eşleşme aramaz —
    /// 59.972/59.987/60.000 üçlüsü yüzünden şart).
    fn hz_uygula(&self, baglayici: &str, hedef: MilliHz,
                 vrr: Option<Vrr>, k: Kalicilik) -> Sonuc;

    /// Mod uygulamadan geçerliliğini sınar. GNOME: method=0.
    /// KDE: yalnızca mod listesinde arar. [ÇIKARIM]
    fn dogrula(&self, baglayici: &str, hedef: MilliHz) -> bool;

    /// Dış değişimi bildirir (GNOME: MonitorsChanged; KDE: yoklama).
    fn degisim_izle(&self, geri_cagri: Box<dyn Fn() + Send>);

    fn arka_uc_adi(&self) -> &'static str;   // "gnome-mutter" | "kde-kscreen-doctor"
}
```

Arka uç seçimi (çalışma anı, sabit kodlanmış masaüstü adı **değil**):

```rust
pub fn ekran_arka_ucu() -> Result<Box<dyn Ekran>, Hata> {
    // 1. Mutter D-Bus adı oturum veri yolunda var mı? (XDG_CURRENT_DESKTOP'a GÜVENME)
    if dbus_adi_var("org.gnome.Mutter.DisplayConfig") {
        return Ok(Box::new(MutterEkran::yeni()?));
    }
    // 2. KWin var mı + kscreen-doctor kurulu mu?
    if dbus_adi_var("org.kde.KWin") {
        if let Some(yol) = which("kscreenctl").or_else(|| which("kscreen-doctor")) {
            return Ok(Box::new(KScreenEkran::yeni(yol)?));
        }
        return Err(Hata::AracYok("kscreen-doctor kurulu değil (paket: libkscreen)"));
    }
    Err(Hata::DesteklenmeyenMasaustu)
}
```

> `XDG_CURRENT_DESKTOP` yerine **D-Bus adı yoklaması** kullanılmalı: kullanıcı
> GNOME oturumunda KDE uygulaması çalıştırabilir, ya da `XDG_CURRENT_DESKTOP`
> `GNOME-Classic:GNOME` gibi bileşik olabilir. D-Bus adı yalancı olmaz.

### 4.3 Hangi katmanda yaşamalı — **Rust `gu` CLI'sı, oturum tarafında**

Üç aday ve elemeler:

| aday | karar | gerekçe |
|---|---|---|
| **`gud` (root, system bus)** | ❌ **İMKÂNSIZ** | `gud` root çalışıyor ve **oturum veri yoluna erişimi yok**. `DBUS_SESSION_BUS_ADDRESS` yok; `/run/user/1000/bus` soketine root olarak bağlanmak teknik olarak mümkün ama **yanlış**: hangi kullanıcının hangi oturumu, çoklu oturum, ve `WAYLAND_DISPLAY`/`XDG_RUNTIME_DIR` gerektiren `kscreen-doctor` root için tanımsız. r2 zaten §"ekran Hz → hiç kimse / `gu`/GUI (oturum)" tablosunda bunu doğru koymuş. |
| **Python GUI** | ❌ | Ekran mantığı GUI'ye gömülürse `gu ekran 60` CLI'sı ve `systemd --user` otomasyonu GUI'yi başlatmak zorunda kalır. Ayrıca GNOME tarafını PyGObject'le, KDE tarafını `subprocess`'le yazmak iki dilde iki soyutlama demek. |
| **`gu` (Rust CLI) + `gu-core`** | ✅ | Trait `gu-core`'da yaşar; `gu` ikilisi hem CLI hem `systemd --user` servisi olarak çalışır; GUI ona D-Bus/altsüreçle konuşur. Tek soyutlama, tek test yüzeyi. |

**Somut yerleşim:**

```
gu-core/src/ekran/mod.rs         trait Ekran, Mod, EkranDurumu, Sonuc, arka uç seçimi
gu-core/src/ekran/mutter.rs      zbus proxy → org.gnome.Mutter.DisplayConfig
gu-core/src/ekran/kscreen.rs     std::process::Command → kscreen-doctor -j / output.X.mode.N
gu/src/main.rs                   `gu ekran 60|max|oto|durum`
gu/src/otomasyon.rs              UPower + ucsi-source-psy izleyici (systemd --user)
gud/                             EKRANA HİÇ DOKUNMAZ
gu-gui/ (Python)                 gu'yu çağırır ya da gu'nun oturum D-Bus'ını dinler
```

r2 §9'daki `org.gu606ax.Ekran / HzUygula(u)` arayüzü korunur — ama
`org.gu606ax.Gud` (system bus) altında **değil**, ayrı bir **oturum** veri yolu
adı altında: `org.gu606ax.Oturum`, `/org/gu606ax/Oturum`. İki farklı veri yolu,
iki farklı süreç, iki farklı ayrıcalık seviyesi. Bu ayrım belgede net olmalı.

Önerilen oturum arayüzü:

```
org.gu606ax.Ekran   (session bus, /org/gu606ax/Oturum)
  property  Baglayici        s
  property  SimdikiHz        u          (mHz)
  property  ModlarHz         au         (mHz listesi, azalan)
  property  RenkModu         s          "varsayilan"|"bt2100"|"sdr-native"
  property  Vrr              s          "kapali"|"acik"|"otomatik"
  property  ArkaUc           s          "gnome-mutter"|"kde-kscreen-doctor"
  method    HzUygula(u hedef_mhz, s kalicilik) → (s sonuc, s ayrinti)
  method    HzDogrula(u hedef_mhz)             → b
  signal    EkranDegisti(a{sv})
```

### 4.4 ⚠️ `Kalicilik::Kalici` GNOME'da **desteklenmiyor** olarak işaretlenmeli

GNOME'da kalıcı yapmanın iki yolu var, ikisi de kabul edilemez:
1. `method=2` → 20 saniyelik modal onay diyaloğu (§1.7). Bir güç profili
   otomasyonu için felaket.
2. `~/.config/monitors.xml`'i elle yazmak → mutter dosyayı yeniden
   yükleyeceğini garanti etmiyor, biçim sürümlü (`version="2"`), ve r2 zaten
   "monitors.xml'e dokunma" diyor.

**Karar: `Kalicilik::Kalici` GNOME arka ucunda `Sonuc::Desteklenmiyor` döner.**
Uygulamanın kendi kalıcılığı zaten var (kendi ayar dosyası + açılışta yeniden
uygulama) — masaüstünün kalıcılığına ihtiyaç yok. Bu, KDE tarafında da
tutarlılık sağlıyor: KDE'de `Gecici` istendiğinde arka uç eski modu kendi
durumunda saklar ve çıkışta/AC gelince geri yazar.

### 4.5 KDE arka ucunun somut komut akışı `[ÇIKARIM — denenmedi]`

```bash
# 1. OKU
kscreen-doctor -j
#   → {"outputs":[{"name":"eDP-1","currentModeId":"1","vrrPolicy":...,
#      "hdr":true,"wcg":true,"modes":[{"id":"1","refreshRate":240.0,
#      "size":{"width":2560,"height":1600}}, ...]}]}

# 2. Hedef hıza en yakın modun id'sini seç (Python/Rust tarafında)
#    |refreshRate*1000 - hedef_mhz| en küçük olan, aynı w/h içinde

# 3. UYGULA — SAYISAL kimlikle, ASLA "2560x1600@60" ile
kscreen-doctor output.eDP-1.mode.7
#    (VRR de değişecekse aynı çağrıda:)
kscreen-doctor output.eDP-1.mode.7 output.eDP-1.vrrpolicy.automatic

# 4. TEYİT ET — çıkış kodu YALANCI
#    a) stdout'ta "applying config failed!" ara
#    b) kscreen-doctor -j ile currentModeId'yi geri oku
#    c) hdr/wcg alanlarının değişmediğini doğrula
```

`kscreenctl` varsa (Plasma ≥ 6.8):
```bash
kscreenctl eDP-1 list-modes         # "1:2560x1600@240.00*!" biçimi
kscreenctl eDP-1 set-mode 1         # ya da set-mode 2560x1600@60 (±0.01 Hz tolerans)
kscreenctl eDP-1 set-vrr-policy automatic
# → çıkış kodu GERÇEKTİR (0 = başarı, 1 = başarısız)
```

---

## 5. Pil/AC'ye göre otomatik Hz — kim ne yapıyor

### 5.1 GNOME: özellik yok `[ÖLÇÜM + KAYNAK]`

`gsettings list-recursively org.gnome.settings-daemon.plugins.power` — **tam
çıktı** `[ÖLÇÜM]`:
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
Tazeleme hızıyla ilgili tek anahtar yok. `org.gnome.mutter`'da da yok
(`output-luminance @a(ssssud) []` GNOME 50'nin HDR parlaklık anahtarı, ilgisiz).

**mutter#2122** "Laptop battery saving refresh rate 40Hz/60Hz":
```
state:    opened
created:  2022-01-27
updated:  2022-04-15      ← 4 yıldır dokunulmamış
labels:   ['2. Needs Design', '5. Monitor configuration']
comments: 15
```

### 5.2 KDE: özellik yok `[KAYNAK]`

PowerDevil'in `daemon/actions/bundled/` dizininin **tam** eylem listesi:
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
Tazeleme hızı eylemi **yok**.

**bugs.kde.org #514146** "Option to automatically switch to lower screen refresh
rate while on battery power":
```
status:    CONFIRMED
product:   systemsettings
component: kcm_powerdevilprofilesconfig
reported:  2026-01-04
modified:  2026-01-06
```

### 5.3 Çakışma değerlendirmesi

**Çakışma riski yok** — ne GNOME ne KDE tazeleme hızını güç durumuna göre
değiştiriyor. Ama iki yerde **dolaylı** çakışma var:

1. **PowerDevil'in `runscript` eylemi** varsa kullanıcı kendi betiğini
   bağlamış olabilir. Uygulama kurulumda uyarmalı.
2. **KDE'nin kalıcı yazması** (§ÖZET-3): uygulama 60 Hz'e düşürdükten sonra
   kullanıcı Sistem Ayarları → Ekranlar'ı açarsa **60 Hz'i "kullanıcının
   seçimi" olarak görür.** Kullanıcı orada 240 Hz'e alırsa uygulamanın
   "hatırlanan AC modu" ile Sistem Ayarları'nın kaydı yarışır. Çözüm: uygulama
   AC'de her zaman **kullanıcının en son elle seçtiği** modu değil, kendi
   yapılandırmasındaki `ac_hz` değerini uygular; `oto` kipinde bu kural
   belgelenir.
3. **GNOME'da `monitors.xml` geri gelmesi** (§1.10): suspend/resume sonrası
   240 Hz döner. Uygulama `MonitorsChanged` dinleyip pilde ise yeniden 60 Hz
   uygular. **Bu, çakışma değil ama zorunlu bir tetikleyicidir.**

---

## 6. Strateji r2'ye somut etki

### 6.1 Faz 2 metni — değişmesi gerekenler

r2 §Faz 2 şu an:

> - `gu ekran 60|max|oto`: `org.gnome.Mutter.DisplayConfig` — `GetCurrentState`'ten
>   serial + mod kimliği, `ApplyMonitorsConfig`. **Oturum veri yolu, root yok**
>   (`ApplyMonitorsConfigAllowed = true` [ÖLÇÜLDÜ]).
>   ⚠️ `+vrr` varyantı **korunur**; **geçici** (persistent olmayan) yöntem seçilir
>   ki `monitors.xml` ve HDR `colormode: bt2100` bozulmasın.

Olması gereken:

> - `gu ekran 60|max|oto`: `gu-core::ekran::Ekran` trait'i üzerinden, iki arka uç
>   (`mutter` D-Bus / `kscreen-doctor` alt süreci). Arka uç **D-Bus adı
>   yoklamasıyla** seçilir, `XDG_CURRENT_DESKTOP` ile değil.
> - **GNOME:** `GetCurrentState` → serial + mod kimliği + `color-mode` + `rgb-range`;
>   `ApplyMonitorsConfig(serial, method=1, …, {"color-mode": <u>, "rgb-range": <u>})`.
>   ⚠️ `color-mode` **her çağrıda tekrar gönderilmezse HDR KAPANIR** [ÖLÇÜLDÜ].
>   `method=2` kullanılmaz (20 sn'lik onay diyaloğu açar).
>   ⚠️ `MonitorsChanged` dinlenir; suspend/resume sonrası `monitors.xml`'deki
>   240 Hz geri geldiği için yeniden uygulama gerekir.
> - **KDE:** `kscreen-doctor -j` ile oku → hedefe en yakın modun **sayısal id**'sini
>   seç → `kscreen-doctor output.eDP-1.mode.<id>`. Mod adı (`WxH@Hz`) **kullanılmaz**
>   (bu panelde üç 60 Hz modu aynı ada yuvarlanıyor). Çıkış kodu **yalancıdır**;
>   stdout'ta `applying config failed!` aranır ve `-j` ile geri okunur.
>   HDR/VRR mod değişiminden **etkilenmez** (delta protokolü) — ama her uygulama
>   `kwinoutputconfig.json`'a **yazılır**; geri alma uygulamanın sorumluluğudur.
> - Kurallar: PIL → 60 Hz + hatırlanan (varsayılan quiet); AC_ZAYIF → 60/120 Hz +
>   balanced (**asla performance**); AC_GUCLU → 240 Hz + hatırlanan.

### 6.2 Faz 2 bitiş kriteri — eklenmesi gerekenler

Mevcut kriterlere ek:

- [ ] GNOME'da 240→60→240 sonrası `GetCurrentState`'te `color-mode == 1`
      (10/10) — **yeni, en kritik regresyon testi**
- [ ] GNOME'da `~/.config/monitors.xml` **bayt bayt değişmemiş** (`method=1`
      doğrulaması) — bugün ölçüldü, otomatik teste dönmeli
- [ ] suspend/resume sonrası pilde hâlâ 60 Hz (yani `MonitorsChanged`
      yeniden uygulaması çalışıyor) — **yeni**
- [ ] `gu ekran durum` hangi arka ucu kullandığını yazıyor
- [ ] KDE arka ucu birim testinde `kscreen-doctor -j` çıktısı **sabit veriyle**
      (fixture) besleniyor ve mod seçimi 59.972/59.987/60.000 üçlüsünü doğru
      ayırıyor — **KDE kurulu olmadan test edilebilir tek şey bu**

### 6.3 §9 D-Bus arayüzü — düzeltme

r2 §9'da `org.gu606ax.Ekran method HzUygula(u) (oturum tarafında)` satırı
`org.gu606ax.Gud` (system bus) bloğunun içinde duruyor. **Ayrılmalı:**
`org.gu606ax.Gud` sistem veri yolunda, `org.gu606ax.Ekran` **oturum** veri
yolunda ve `org.gu606ax.Oturum` adı altında. İkisi farklı süreç.

Ayrıca `HzUygula(u)` imzası `(u hedef_mhz, s kalicilik) → (s sonuc, s ayrinti)`
olmalı — r2 §9'un "yetki gerektiren her şey metot olur ve `(s sonuc, s ayrinti)`
döner" kuralına uymak için (ve `kscreen-doctor`'ın yalancı çıkış kodu tam olarak
`YazildiEtkiOlculemedi`'nin varlık sebebi).

### 6.4 §6.1 "Kesinlikle çalışmayacak" listesine eklenecek

- **DRM/KMS'e doğrudan mod ayarı** — `DRM_MASTER` compositor'da, `-EBUSY`.
- **`wlr-output-management`** — ne mutter ne KWin destekliyor, planda da yok.
- **Tek bir çapraz masaüstü ekran API'si** — portal yok, olması da planlanmıyor.
- **GNOME'da sessiz kalıcı ekran yapılandırması** — `method=2` her zaman
  modal diyalog açar.

---

## 7. Ham veri ekleri

### 7.1 GNOME test betiği (bu makinede çalıştırıldı) `[ÖLÇÜM]`

`/tmp/…/scratchpad/hz_test.py` — 60 Hz'e geçer, geri alır, `color-mode`'u
raporlar. Üç senaryo çalıştırıldı:

```
$ python3 hz_test.py 2560x1600@60.000
COLORMODE: 1 -> 1  KORUNDU

$ python3 hz_test.py 2560x1600@60.000 nocolor
COLORMODE: 1 -> 0  *** BOZULDU ***

$ python3 hz_test.py 2560x1600@60.000+vrr
MOD: 2560x1600@240.000 -> 2560x1600@60.000+vrr
COLORMODE: 1 -> 1  KORUNDU
```

Üçünde de `diff ~/.config/monitors.xml yedek` boş → `method=1` diske yazmıyor.

### 7.2 Hata davranışı testleri `[ÖLÇÜM]`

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

### 7.3 KWin'in mod tazeleme hızı hesabı `[KAYNAK]`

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
Tam sayı mHz. mutter aynı modelini `double` olarak sunuyor (240.00021…),
KWin `240000` mHz olarak. **Aynı donanım, iki farklı sayı** — soyutlamada
mHz + tolerans kullanmanın sebebi bu.

### 7.4 Wayland ortam değişkenlerinin `systemd --user`'a taşınması `[KAYNAK + ÖLÇÜM]`

GNOME'da bu makinede `[ÖLÇÜM]`:
```
$ systemctl --user show-environment | grep -E "WAYLAND|XDG_RUNTIME|DBUS"
DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus
WAYLAND_DISPLAY=wayland-0
```

Plasma tarafında `startkde/startplasma.cpp` aynı değişkenleri "oturum
değişkeni" sayıp dışa aktarıyor `[KAYNAK]`:
```cpp
inline bool isSessionVariable(QStringView name)
{
    // Check is variable is specific to session.
    return name == "DISPLAY"_L1 || name == "XAUTHORITY"_L1 || //
        name == "WAYLAND_DISPLAY"_L1 || name == "WAYLAND_SOCKET"_L1 || //
        name.startsWith("XDG_"_L1);
}
```

→ `systemd --user` servisi olarak çalışan `gu` her iki masaüstünde de
`kscreen-doctor`/D-Bus için gerekli ortamı bulur. **`gud` (system, root)
bulamaz** — §4.3'ün gerekçesi.

---

## 8. Kaynaklar

**mutter / GNOME (hepsi 2026-07-31'de çekildi)**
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
- İlk commit: `kscreenctl: New utility`, **2026-07-24** (son etiket v6.7.3, 2026-07-14 → **6.7.3'te yok**)

**KWin (Plasma 6)**
- https://invent.kde.org/plasma/kwin/-/raw/master/src/outputconfigurationstore.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/wayland/outputmanagement_v2.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/outputconfiguration.h
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/backendoutput.h
- https://invent.kde.org/plasma/kwin/-/raw/master/src/core/output.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/workspace.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/kscreenintegration.cpp
- https://invent.kde.org/plasma/kwin/-/raw/master/src/dbusinterface.h
- `src/wayland/protocols/` dizin listesi (yalnızca `wlr-layer-shell-unstable-v1.xml`,
  `xx-fractional-scale-v2.xml`, `xx-pip-v1.xml`)

**Plasma Wayland protokolleri**
- https://invent.kde.org/libraries/plasma-wayland-protocols/-/raw/master/src/protocols/kde-output-management-v2.xml (v22)
- https://invent.kde.org/libraries/plasma-wayland-protocols/-/raw/master/src/protocols/kde-output-device-v2.xml
- https://wayland.app/protocols/kde-output-management-v2

**PowerDevil / plasma-workspace**
- https://invent.kde.org/plasma/powerdevil/-/tree/master/daemon/actions/bundled (tam eylem listesi)
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/startkde/startplasma.cpp

**Hata kayıtları**
- https://bugs.kde.org/show_bug.cgi?id=514146 — "Option to automatically switch to lower screen refresh rate while on battery power", **CONFIRMED**, 2026-01-04
- https://bugs.kde.org/show_bug.cgi?id=494157 — "Switching to HDR with kscreen-doctor does not work", **RESOLVED NOT A BUG** (`wcg.enable` de gerekiyor)
- https://bugs.kde.org/show_bug.cgi?id=479701 — "Please implement wlr-gamma-control and wlr-output-* protocols"

**Kernel**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/drm_ioctl.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/gpu/drm/drm_auth.c

**Önceki araştırma**
- `/home/boogie/Projeler/gu606ax/arastirma/07-gu606ax-panther-lake.md` §4 (ekran, HDR, backlight)
- `/home/boogie/Projeler/gu606ax/00-STRATEJI.md` (r2) §Faz 2, §9
