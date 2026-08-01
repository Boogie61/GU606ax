# Ek 2 — Donanım tuşları ve Wayland kısayol yolu

**GU606AX / CachyOS / GNOME 50.3 Wayland — fiziksel tuştan `gud`'un eylemine kadar tam zincir**

Ölçüm tarihi: **2026-07-31, 21:30–21:55.** Kaynak kodu okumaları mainline `torvalds/linux` `master` ve
GNOME `main` dallarından, o an indirilen ham dosyalardan.
Bu belge **arşivdir** — tablolar, keymap'ler, D-Bus XML'i ve kod parçaları ham haliyle içinde.

---

## 0. Otuz saniyelik özet

| Soru | Cevap | Kanıt |
|---|---|---|
| ROG tuşu `gud`'a nasıl ulaşır? | **XDG GlobalShortcuts portalı** (GUI istemci) → mutter accelerator grab. Tetikleyici dizesi `XF86Launch1` (KEY_PROG1) veya `XF86Launch3` (KEY_PROG3). | §C.3, §E |
| Portal bu makinede gerçekten var mı? | **Evet, ölçüldü.** `org.freedesktop.portal.GlobalShortcuts` version **1**, `impl.portal.desktop.gnome` version 1, `org.gnome.Settings.GlobalShortcutsProvider` canlı. | §C.1 |
| Fn+F5 bugün ne yapıyor? | **evdev'e HİÇ olay çıkmıyor.** Kernel içinde `platform_profile_cycle()`'a gidiyor. Bugün iki sağlayıcı da `performance` olduğu için `-EINVAL` **dönmez**; `performance ↔ balanced` arasında döner, `quiet`'e asla uğramaz. | §B.3, §E.2 |
| `03-kernel-suruculer.md` §15 "custom olduğu için hiç çalışmıyor" iddiası? | **Bugün için ÇÜRÜK.** `platform_profile = performance` ölçüldü, `custom` değil. Koşul doğru ama önkoşul her zaman sağlanmıyor. | §E.2 |
| `gud`'un root iken evdev okuması compositor'ı bozar mı? | **Hayır** — `EVIOCGRAB` yapılmadıkça çoklu okuyucu normaldir. Ama `asusd.service`'teki sertleştirme kuralları `/dev/input` erişimini **engeller**, unit değişikliği şart. | §C.5, §E |
| Tuşa görsel geri bildirim (toast/OSD) nasıl? | **`org.gnome.Shell.ShowOSD` sana KAPALI** (üç isimlik allow-list). Tek yol `org.freedesktop.Notifications`. Layer-shell de yok. | §E.4 |
| `asusd` tuşları okuyor mu? | **Hayır.** İkilide `/dev/input`, `evdev`, `libinput`, `GlobalShortcuts`, `uinput` dizeleri **sıfır**. Kaynaktan da doğrulandı. Portalı yalnız **GUI** (`rog-control-center`) kullanıyor. | §D.1 |

**Öneri (§E.5):** Faz 1'de **GNOME custom-keybinding + `gu` CLI** (sıfır kod, hemen çalışır),
Faz 3'te **GUI içinde portal istemcisi** (asusctl'in `shortcuts.rs`'i birebir referans),
evdev okuyucu **yalnız oturum-dışı gereksinim çıkarsa** (§E.5'teki üç somut senaryo).

---

## A. Bu makinenin tuş envanteri (ayrıcalıksız ölçüm)

### A.1 `/proc/bus/input/devices` — tuşla ilgili cihazlar (ham)

Tam dökümde 24 cihaz var; tuş üretebilecek olanlar:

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

> **Her ikisinde de `B: MSC=10`.** `MSC=0x10` = bit 4 = **`MSC_SCAN` destekleniyor.**
> Bu kritik: `MSC_SCAN` değeri **Windows WMI olay kodunun ta kendisi**dir ve model/kernel
> değişse de sabit kalır (§D.2). `gud` tuşu `KEY_*` yerine `MSC_SCAN` ile tanımalı.

### A.2 `Asus WMI hotkeys` — ilan edilen 38 KEY_* kodunun tamamı (bitmap'ten çözüldü)

```
113 (0x71)  = KEY_MUTE                 183 (0xb7)  = KEY_F13
114 (0x72)  = KEY_VOLUMEDOWN           184 (0xb8)  = KEY_F14
115 (0x73)  = KEY_VOLUMEUP             185 (0xb9)  = KEY_F15
140 (0x8c)  = KEY_CALC                 202 (0xca)  = KEY_PROG3     <-- ROG/Armoury (WMI yolu)
148 (0x94)  = KEY_PROG1                203 (0xcb)  = KEY_PROG4     <-- AURA (WMI yolu)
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

> Bu 38 kod, mainline `asus_nb_wmi_keymap[]`'in **distinct KEY_ kümesiyle birebir aynı**
> (+ `KEY_UNKNOWN`). Yani bu makinede **hiçbir DMI quirk keymap'i devrede değil** —
> aşağıda doğrulandı (§A.5).

### A.3 `ITE Tech. Inc. ITE Device(8910)` — ASUS satıcı sayfasından gelen "özel" kodlar

279 kodun tamamı çok uzun; ≥128 olanlardan **ASUS'a özgü** olanlar (hepsi `hid-asus`'un
`asus_input_mapping()` tablosuyla eşleşiyor, §B.4):

```
140 KEY_CALC        148 KEY_PROG1   <-- ROG tuşu (HID yolu, usage 0x38)
142 KEY_SLEEP       149 KEY_PROG2   <-- Fn+C Splendid / Fn+Left prev-aura (0xba/0xb2)
183 KEY_F13         202 KEY_PROG3   <-- Fn+Space Power4Gear / Fn+Right next-aura (0x5c/0xb3)
184 KEY_F14         203 KEY_PROG4   <-- Fn+F5 "fan" (0x99/0xae)  [ÇALIŞMA ANINDA BLOKLANIR]
185–194 KEY_F15..F24 (F21 = touchpad toggle, usage 0x6b)
212 KEY_CAMERA      228 KEY_KBDILLUMTOGGLE   229 KEY_KBDILLUMDOWN   230 KEY_KBDILLUMUP
245 KEY_DISPLAY_OFF 247 KEY_RFKILL           248 KEY_MICMUTE
465 KEY_FN_ESC   <-- Fn+Esc FnLock (usage 0x4e)
585 KEY_EMOJI_PICKER  <-- usage 0x7e
```

### A.4 `udevadm info` — kararlı yol ve öznitelikler (ham)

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
E: TAGS=:power-switch:            <-- "uaccess" YOK
  ATTRS{name}=="Asus WMI hotkeys"
  ATTRS{phys}=="asus-nb-wmi/input0"
  parent: DRIVERS=="asus-nb-wmi"

### ITE Tech. Inc. ITE Device(8910)
P: /devices/pci0000:00/0000:00:14.0/usb3/3-4/3-4:1.0/0003:0B05:19B6.0001/input/input13/event4
N: input/event4
S: input/by-path/pci-0000:00:14.0-usb-0:4:1.0-event-mouse     <-- DİKKAT: "-event-mouse"
S: input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-event-mouse
E: ID_INPUT_MOUSE=1
E: ID_INPUT_KEYBOARD=1
E: ID_VENDOR_ID=0b05
E: ID_MODEL_ID=19b6
E: TAGS=:power-switch:            <-- "uaccess" YOK
  ATTRS{name}=="ITE Tech. Inc. ITE Device(8910)"
  parent 0003:0B05:19B6.0001: SUBSYSTEMS=="hid"  DRIVERS=="asus"   <-- hid-asus BAĞLI
  parent 3-4: idVendor=0b05 idProduct=19b6 manufacturer="ITE Tech. Inc."
```

> **Tuzak:** ITE klavyesinin by-id/by-path bağlantısı `-event-kbd` **değil**, `-event-mouse`.
> Sebep `ID_INPUT_MOUSE=1` (cihaz `REL=1943` ile fare eksenleri de ilan ediyor).
> `-event-kbd` arayan bir keşif kodu bu klavyeyi **bulamaz**.
> Aynı fiziksel cihazın hidraw'ı: `/dev/input/by-path/pci-0000:00:14.0-usb-0:4:1.0-hidraw -> hidraw3`
> (yani Aura hidraw3 ile klavye event4 aynı USB arayüzü).

**İzinler [ÖLÇÜLDÜ]:**
```
crw-rw---- 1 root input 13, 68 /dev/input/event4     (ITE klavye)
crw-rw---- 1 root input 13, 75 /dev/input/event11    (Asus WMI hotkeys)
getfacl: ek ACL YOK  (user::rw-  group::rw-  other::---)
id: uid=1000(boogie) ... 983(video),995(audio),998(wheel)   <-- "input" grubunda DEĞİL
```
`TAGS` içinde `uaccess` yok → logind oturum ACL'i **koymuyor**. Kullanıcı seviyesinde
GUI `/dev/input/event*` **okuyamaz**. Root olan `gud` okuyabilir (ama §C.5'teki unit engeli var).

### A.5 `journalctl -k` — tuşla ilgili tüm satırlar (ham)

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

**"Identified laptop model" satırı YOK** → `asus_quirks[]` DMI tablosunda GU606AX girdisi yok
→ `quirks = &quirk_asus_unknown`, `key_wlan_event = 0` → WMI kodları ham haliyle keymap'e gidiyor.

Modül parametreleri [ÖLÇÜLDÜ]:
```
/sys/module/asus_wmi/parameters/fnlock_default = Y
/sys/module/asus_nb_wmi/parameters/wapf        = 0
/sys/module/asus_nb_wmi/parameters/tablet_mode_sw = 4294967295 (-1, kapalı)
```

#### `0xb0` — bu makinenin tek ölçülmüş "eşlenmemiş kod"u

`0xB0` mainline `asus_nb_wmi_keymap[]`'te **yok** (dosyada hiç geçmiyor, §B.1),
`asus_wmi_handle_event_code()`'un hiçbir özel dalına da düşmüyor → `sparse_keymap_report_event()`
başarısız → `pr_info("Unknown key code 0x%x")`.

**Zamanlama önemli.** Aynı boot'un journal'ında 0xb0'dan hemen önce:

```
19:42:48 kernel: Freezing user space processes
19:42:48 kernel: printk: Suspending console(s)
19:42:51 kernel: PM: suspend exit
19:42:51 systemd-sleep: System returned from sleep operation 'suspend'.
19:42:51 asusd: [DEBUG asusd] Doing on_prepare_for_sleep(false)
19:42:55 kernel: asus_wmi: Unknown key code 0xb0     <-- uyanmadan 4 sn sonra
19:42:56 kernel: asus_wmi: Unknown key code 0xb0     <-- 1 sn sonra tekrar
```

**Bu bir tuş basımı mı, yoksa firmware'in uyanma sonrası bildirimi mi — BİLİNMİYOR.**
İki hipotez:
- **(a) CIKARIM:** 2026 modellerinde yeni bir fiziksel tuş (Copilot tuşu adayı) 0xB0 gönderiyor
  ve kullanıcı uyandırmak için ona bastı. Mainline'da Copilot tuşu için **hiçbir** asus-nb-wmi
  girdisi yok (dosyada "Copilot" geçmiyor) — bu hipotezle tutarlı.
- **(b) CIKARIM:** 0xB0 uyanma sonrası bir EC durum bildirimi (şarj/panel/EC-hazır). İki olayın
  1 sn arayla gelmesi ve tam da resume'a bitişik olması bunu destekliyor.
  Kıyas: `0xC0` (harici ekran bağlan/kes) ve `0x79`/`0x7B` (şarj) mainline'da `KE_IGNORE`.

**Ayırt eden test §F.3'te.** Bu belge 0xB0'ı ROG tuşu **saymıyor** — ROG tuşunun kodu 0x38'dir
(§B.1, §B.4) ve o zaten eşlenmiş.

### A.6 `hwdb` — sistemdeki ASUS bölümlerinin tamamı (ham)

`/usr/lib/udev/hwdb.d/60-keyboard.hwdb`, satır 289–306, **birebir**:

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

**GU606AX için hwdb'de hiçbir girdi yok.** `/etc/udev/hwdb.d/` boş, `/etc/udev/hwdb.bin` yok.
`systemd 261 (261.2-1-arch)`, `/usr/lib/udev/hwdb.bin` 14.3 MB.

> `evdev:name:Asus WMI hotkeys:...M1607KA...` satırı, ASUS WMI hotkeys düğümünün
> **hwdb ile yeniden eşlenebildiğinin kanıtı** — aynı desen GU606AX için de yazılabilir (§B.5).

### A.7 GNOME / portal envanteri [ÖLÇÜLDÜ]

```
GNOME Shell 50.3          mutter 50.3-1.2          gnome-settings-daemon 50.1-1.3
xdg-desktop-portal 1.22.1-2.1
xdg-desktop-portal-gnome 50.0-1.1
xdg-desktop-portal-gtk 1.15.3-1.1
libinput 1.31.3-1.1       systemd 261.2-1
XDG_SESSION_TYPE=wayland  XDG_CURRENT_DESKTOP=GNOME  WAYLAND_DISPLAY=wayland-0
```

`/usr/share/xdg-desktop-portal/portals/gnome.portal` — **birebir**:

```ini
[portal]
DBusName=org.freedesktop.impl.portal.desktop.gnome
Interfaces=org.freedesktop.impl.portal.Access;org.freedesktop.impl.portal.Account;org.freedesktop.impl.portal.AppChooser;org.freedesktop.impl.portal.Background;org.freedesktop.impl.portal.Clipboard;org.freedesktop.impl.portal.DynamicLauncher;org.freedesktop.impl.portal.FileChooser;org.freedesktop.impl.portal.GlobalShortcuts;org.freedesktop.impl.portal.InputCapture;org.freedesktop.impl.portal.Lockdown;org.freedesktop.impl.portal.Notification;org.freedesktop.impl.portal.Print;org.freedesktop.impl.portal.RemoteDesktop;org.freedesktop.impl.portal.ScreenCast;org.freedesktop.impl.portal.Screenshot;org.freedesktop.impl.portal.Settings;org.freedesktop.impl.portal.Usb;org.freedesktop.impl.portal.Wallpaper;
UseIn=gnome
```

`/usr/share/xdg-desktop-portal/portals/gtk.portal` — `GlobalShortcuts` **yok**
(`FileChooser;AppChooser;Print;Notification;Inhibit;Access;Account;Email;DynamicLauncher;Lockdown;Settings`).
`/usr/share/xdg-desktop-portal/portals/gnome-keyring.portal` — yalnız `Secret`.

`gnome-portals.conf`: `default=gnome;gtk;` → GlobalShortcuts **gnome backend'ine** gider.

### A.8 GNOME kısayol ayarları [ÖLÇÜLDÜ]

```
org.gnome.settings-daemon.plugins.media-keys custom-keybindings = @as []      <-- BOŞ
org.gnome.settings-daemon.global-shortcuts   applications       = @as []      <-- BOŞ
org.gnome.desktop.input-sources sources = [('xkb', 'tr')]   xkb-options = @as []
```

Yani **hiçbir kullanıcı kısayolu tanımlı değil ve portal üzerinden hiçbir uygulama kayıtlı değil.**
Alan tamamen boş — çakışma riski sıfır.

`org.gnome.settings-daemon.plugins.media-keys` içinde ASUS tuşlarıyla kesişen `*-static` bağlamalar:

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

> **`XF86Launch1` / `XF86Launch3` / `XF86Launch4` hiçbir yerde kullanılmıyor** → ROG tuşu ve
> Aura tuşu için serbest.

Oturum journal'ında ölçülen canlı hata (bu ipucu §C.4'te çözülüyor):
```
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:hibernate
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:playback-repeat
```

### A.9 **ANA TABLO** — fiziksel tuş → eylem zinciri

Sütunlar: **fiziksel tuş → hangi evdev cihazı → scancode (`MSC_SCAN`) → `KEY_*` → kernel'de eşlenmiş mi → compositor'a ulaşıyor mu → şu an kim tüketiyor**

Kaynak: `asus_nb_wmi_keymap[]` (§B.1) + `asus_input_mapping()` (§B.4) + `asus_wmi_handle_event_code()` (§B.2)
+ `asus_raw_event()` (§B.3) + A.2/A.3 yetenek bitleri.
🔴 = fiziksel tuşa basılarak doğrulanmadı (§F.3).

| # | Fiziksel tuş | evdev cihazı | scancode | `KEY_*` | Kernel'de eşli? | Compositor'a? | Tüketen |
|---|---|---|---|---|---|---|---|
| 1 | **ROG / Armoury** | ITE `event4` (HID) | `0x38` | `KEY_PROG1` (148) | ✅ `asus_input_mapping` | ✅ **evet** → `XF86Launch1` | **hiç kimse** (boşta) 🔴 |
| 1b | " (WMI yolu varsa) | WMI `event11` | `0x38` | `KEY_PROG3` (202) | ✅ keymap | ✅ **evet** → `XF86Launch3` | **hiç kimse** 🔴 |
| 2 | **Fn+F5 (fan/profil)** | — | `0xAE` | *(hiç üretilmez)* | ⛔ **kesiliyor** | ❌ **HAYIR** | `hid-asus` → `asus-wmi` → `platform_profile_cycle()` |
| 2b | " (eski firmware) | — | `0x99` | *(hiç üretilmez)* | ⛔ kesiliyor | ❌ hayır | aynı |
| 3 | **Fn+F4 (Aura)** | WMI `event11` | `0xB3` | `KEY_PROG4` (203) | ✅ keymap | ✅ evet → `XF86Launch4` | hiç kimse 🔴 |
| 3b | **Fn+→ (next aura)** | ITE `event4` | `0xB3` | `KEY_PROG3` (202) | ✅ `asus_input_mapping` | ✅ evet → `XF86Launch3` | hiç kimse 🔴 |
| 3c | **Fn+← (prev aura)** | ITE `event4` | `0xB2` | `KEY_PROG2` (149) | ✅ | ✅ → `XF86Launch2` | hiç kimse 🔴 |
| 4 | **Fn+F3 (kbd ışık +)** | — | `0xC4` | *(üretilmez)* | ⛔ kesiliyor | ❌ **HAYIR** | `asus-wmi` `NOTIFY_KBD_BRTUP` → `asus::kbd_backlight` |
| 4b | " (HID yolu) | ITE `event4` | usage `0xC4` | `KEY_KBDILLUMUP` | ✅ eşli **ama** | ❌ **HAYIR** | `asus_event()` `return 1` (LED kayıtlı) |
| 5 | **Fn+F2 (kbd ışık −)** | — | `0xC5` | *(üretilmez)* | ⛔ kesiliyor | ❌ hayır | `NOTIFY_KBD_BRTDWN` |
| 6 | **Fn+F7/F8 (ekran −/+)** | WMI `event11` | `0x2E`/`0x2F` | `KEY_BRIGHTNESSDOWN/UP` | ✅ | ✅ evet | `gnome-shell` (`XF86MonBrightnessDown/Up`) |
| 7 | **Fn+F10 (touchpad)** | WMI `event11` | `0x6B` | `KEY_TOUCHPAD_TOGGLE` (530) | ✅ | ✅ evet | `gsd-media-keys` (`XF86TouchpadToggle`) |
| 7b | " (HID yolu) | ITE `event4` | usage `0x6B` | `KEY_F21` (191) | ✅ | ✅ evet | hiç kimse |
| 8 | **Fn+F11 (uyku)** | ITE `event4` | usage `0x6C` | `KEY_SLEEP` (142) | ✅ | ✅ evet | `gsd-media-keys` (`XF86Sleep` → suspend) |
| 9 | **Fn+F12 (uçak)** | WMI `event11` | `0x88` | `KEY_RFKILL` (247) | ✅ | ✅ evet | `gsd-media-keys` (`XF86RFKill`) |
| 10 | **Mikrofon sustur (M3)** | WMI `event11` | `0x7C` | `KEY_MICMUTE` (248) | ✅ | ✅ evet | `gsd-media-keys` (`XF86AudioMicMute`) |
| 11 | **Ses −/+ (M1/M2)** | WMI `event11` | `0x31`/`0x30` | `KEY_VOLUMEDOWN/UP` | ✅ | ✅ evet | `gsd-media-keys` |
| 12 | **Fn+Esc (FnLock)** | ITE `event4` | usage `0x4E` | `KEY_FN_ESC` (465) | ✅ | ✅ evet → `XF86Fn_Esc` | `hid-asus` **de** işliyor (`QUIRK_HID_FN_LOCK`, sürücü içi durum) |
| 12b | " (WMI yolu) | — | `0x4E` | *(üretilmez)* | ⛔ kesiliyor | ❌ hayır | `NOTIFY_FNLOCK_TOGGLE` |
| 13 | **PrtSc / CapsLock** | AT `event3` + WMI | `0x2B`/`0x2C` | — (`KE_IGNORE`) | ✅ yok sayılıyor | AT klavyeden ✅ | `gnome-shell` |
| 14 | **Kamera kapak** | WMI `event11` | `0x82`/`0x85` | `KEY_CAMERA` (212) | ✅ | ✅ evet | hiç kimse 🔴 |
| 15 | **Ekran kesme (Fn+Sağ?)** | WMI `event11` | `0x2A` | `KEY_SELECTIVE_SCREENSHOT` (634) | ✅ | ✅ ama **bağlanamaz** | hiç kimse (§C.4 GDK sınırı) |
| 16 | **`0xB0`** ❓ | **hiçbiri** | `0xB0` | — | ❌ **EŞLİ DEĞİL** | ❌ hayır | kimse; `pr_info` log'u 🔴 |
| 17 | Güç düğmesi | `event2` (PNP0C0C) | — | `KEY_POWER` | ✅ | ✅ | `systemd-logind` |
| 18 | Kapak | `event1` (PNP0C0D) | — | `SW_LID` | ✅ | ✅ | `systemd-logind` |

**Tablodan çıkan üç eyleme dönüşebilir gerçek:**
1. **ROG tuşu, Fn+F4 Aura tuşu ve Fn+←/→ hiçbir şey yapmıyor** — `gud`'un yeri tam olarak burası.
2. **Fn+F5 ve Fn+F2/F3 evdev'e hiç çıkmıyor** — kernel içinde tüketiliyorlar. Bunları
   "yakalamanın" yolu **yok**; ancak *sonucunu* (`throttle_thermal_policy` / `asus::kbd_backlight/brightness`)
   `poll(POLLPRI)` ile izleyip tepki verebilirsin.
3. Kalan tuşlar zaten GNOME tarafından tüketiliyor; onlara dokunma.

---

## B. Kernel tarafı — kaynak kodu

### B.1 `asus_nb_wmi_keymap[]` — TAMAMI (birebir kopya)

Kaynak: <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-nb-wmi.c>
(indirildi 2026-07-31, 20461 bayt)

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

**Doğrudan cevaplar:**
- **ROG tuşu = `0x38` → `KEY_PROG3`** (yorum: `/* Armoury Crate */`).
- **Fan tuşu = `0xAE` → `KEY_FN_F5`** — **ama bu satıra hiç ulaşılmıyor** (§B.2).
- **Aura tuşu = `0xB3` → `KEY_PROG4`**.
- **M3/M4 diye bir şey kernel'de yok.** "M4" bir **G-Helper Windows adlandırması**; Linux'ta
  karşılığı ROG tuşu = `0x38`.
- **Copilot tuşu için kod YOK.** `asus-nb-wmi.c` dosyasında "Copilot" dizesi hiç geçmiyor.
  2026 modelleri için eklenmiş yeni kod da yok. Bu makinede ölçülen `0xB0` eşlenmemiş (§A.5).

Sabitler (`drivers/platform/x86/asus-wmi.h` + `asus-wmi.c`), birebir:

```c
#define ASUS_WMI_KEY_IGNORE (-1)
#define ASUS_WMI_KEY_ARMOURY	0xffff01     /* sahte kod; yalnız ROG Z13 quirk'inde uretilir */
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

`ASUS_WMI_KEY_ARMOURY` yalnızca şu quirk'te üretiliyor — ve **GU606AX bu quirk'i almıyor**:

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

> `journalctl -k`'da **"Identified laptop model" satırı yok** → `quirks = &quirk_asus_unknown`
> → `key_wlan_event = 0` → `0x5D/0x5E/0x5F` `KEY_WLAN` olarak kalıyor,
> `ASUS_WMI_KEY_ARMOURY` **bu makinede hiç üretilmiyor**.

### B.2 `asus_wmi_handle_event_code()` — kodun evdev'e ulaşmadan kesildiği yer

`drivers/platform/x86/asus-wmi.c`, birebir:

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
		return;                          /* <-- evdev'e HIC BIR SEY GITMEZ */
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
		return;                          /* <-- Fn+F5 EVDEV'E CIKMAZ */
	}

	if (is_display_toggle(code) && asus->driver->quirks->no_display_toggle)
		return;

	if (!sparse_keymap_report_event(asus->inputdev, code,
					key_value, autorelease))
		pr_info("Unknown key code 0x%x\n", code);
}
```

**Bu fonksiyonun sonucu (kesin, koddan):**
- `0xC4`, `0xC5`, `0xC7`, `0x4E`, `0x99`, `0xAE`, `0xB4` kodları **hiçbir zaman evdev olayına
  dönüşmez**; `KEY_FN_F5`, `KEY_PHONE`, `KEY_KBDILLUMUP/DOWN` keymap'te olsa bile üretilmezler.
- `0xB0` hiçbir dala düşmez ve keymap'te yok → `pr_info("Unknown key code 0xb0")` (§A.5'te ölçüldü).

### B.3 Fn+F5'in gerçek yolu: HID → WMI → `platform_profile_cycle()`

`drivers/hid/hid-asus.c`, `asus_raw_event()` — birebir ilgili kısım:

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

**Zincir (kesin):** ITE klavye HID raporu `0x5A`, `data[1]=0xAE` → `hid-asus` yakalar
→ `asus_wmi_send_event(0xAE)` → `asus_wmi_handle_event_code(0xAE)` → `NOTIFY_KBD_TTP` dalı
→ `platform_profile_cycle()` → dönüş `0` → `hid-asus` `return -1` ile **olayı yutar.**

**Kaçış kapısı var:** `asus-wmi` yüklü değilse (`-ENODEV`) olay userspace'e **geçer**
(`KEY_PROG4`, çünkü `asus_input_mapping` usage `0xae` → `KEY_PROG4`). Yani teorik olarak
`asus_wmi` modülünü kaldırırsan Fn+F5 evdev'e düşer — ama o zaman tüm profil altyapısını da
kaybedersin. Pratik değil.

`platform_profile_cycle()` — `drivers/acpi/platform_profile.c`, birebir:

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
		*profile = PLATFORM_PROFILE_CUSTOM;    /* <-- iki saglayici uyusmazsa */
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

Enum sırası (`include/linux/platform_profile.h`), birebir:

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

### B.4 `hid-asus`: 0b05:19b6 quirk'leri ve satıcı-sayfası eşlemesi

`drivers/hid/hid-ids.h` — bu makinenin klavyesi:

```c
#define USB_VENDOR_ID_ASUSTEK                       0x0b05
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD	    0x1866
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_KEYBOARD2    0x19b6   /* <-- GU606AX */
#define USB_DEVICE_ID_ASUSTEK_ROG_Z13_LIGHTBAR      0x18c6
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY         0x1abe
#define USB_DEVICE_ID_ASUSTEK_ROG_NKEY_ALLY_X       0x1b4c
```

`drivers/hid/hid-asus.c` id tablosu — **bu makineye uygulanan quirk seti**, birebir:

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

> `0x1866` (eski N-Key) `QUIRK_HID_FN_LOCK` **almıyor**; `0x19b6` alıyor. Yani
> **Fn+Esc bu makinede sürücü içinde de bir durum değiştiriyor** (aşağıda).

`asus_input_mapping()` — ASUS satıcı sayfası (`HID_UP_ASUSVENDOR`) dalı, birebir:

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

> **🔴 AYNI FIRMWARE KODU İKİ FARKLI `KEY_*`'E GİDİYOR.** Bu, külliyatta hiç yazılmamış bir tuzak:
>
> | Firmware kodu | `asus-nb-wmi` (WMI yolu, `event11`) | `hid-asus` (HID yolu, `event4`) |
> |---|---|---|
> | `0x38` | `KEY_PROG3` (202) | `KEY_PROG1` (148) |
> | `0x5C` | `KEY_F15` (185) | `KEY_PROG3` (202) |
> | `0xB3` | `KEY_PROG4` (203) | `KEY_PROG3` (202) |
> | `0x99` / `0xAE` | `KEY_PHONE` / `KEY_FN_F5` | ikisi de `KEY_PROG4` (203) |
> | `0x6B` | `KEY_TOUCHPAD_TOGGLE` (530) | `KEY_F21` (191) |
> | `0x7E` | `KEY_BLUETOOTH` (237) | `KEY_EMOJI_PICKER` (585) |
>
> **`gud` asla tek bir `KEY_*` koduna güvenmemeli.** Ya iki kodu birden dinle, ya da
> `MSC_SCAN`'e (= firmware kodu) bak. Bu tam olarak g-helper-linux'un yaptığı şey (§D.2).

`asus_event()` — klavye ışığı tuşlarının **kernel içinde yutulduğu** yer, birebir:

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
			return !asus_hid_event(ASUS_EV_BRTUP);      /* 0 donerse -> 1 = OLAYI YUT */
		case KEY_KBDILLUMDOWN:
			return !asus_hid_event(ASUS_EV_BRTDOWN);
		case KEY_KBDILLUMTOGGLE:
			return !asus_hid_event(ASUS_EV_BRTTOGGLE);
		case KEY_FN_ESC:
			if (drvdata->quirks & QUIRK_HID_FN_LOCK) {
				drvdata->fn_lock = !drvdata->fn_lock;
				schedule_work(&drvdata->fn_lock_sync_work);
			}
			break;                                       /* Fn+Esc YUTULMAZ, gecer */
		}
	}
	return 0;
}
```

Ve `asus-wmi.c`:

```c
int asus_hid_event(enum asus_hid_event event)
{
	struct asus_wmi *asus;
	int brightness;

	guard(spinlock_irqsave)(&asus_ref.lock);
	asus = asus_ref.asus;
	if (!asus || !asus->kbd_led_registered)
		return -EBUSY;                       /* <-- LED KAYITLI DEGILSE tus GECER */
	...
	queue_work(asus->led_workqueue, &asus->kbd_led_work);
	return 0;                                    /* <-- LED KAYITLIYSA tus YUTULUR */
}
EXPORT_SYMBOL_GPL(asus_hid_event);
```

**Bu makinede `/sys/class/leds/asus::kbd_backlight` VAR [ÖLÇÜLDÜ]** →
`kbd_led_registered = true` → `asus_hid_event()` `0` döner →
`asus_event()` `1` döner → **`KEY_KBDILLUMUP/DOWN/TOGGLE` evdev'e hiç çıkmaz.**
Bu, asusctl issue #763'ün (§D.3) gerçek kernel-tarafı açıklaması.

### B.5 Eşlenmemiş bir scancode'u `hwdb` ile eşlemenin tam yordamı

**Geçerlilik sınırı:** `hwdb` yalnızca **evdev'e ulaşan** olayları yeniden eşler.
`0xAE` (Fn+F5) ve `0xC4/0xC5` **evdev'e hiç çıkmadıkları için hwdb ile kurtarılamazlar.**
`hwdb` yalnızca `pr_info("Unknown key code ...")` üreten kodlar için işe yarar — yani
bu makinede **yalnız `0xB0`** için (ve o da fiziksel bir tuşsa, §A.5).

**Dosya biçimi.** `/etc/udev/hwdb.d/61-keyboard-gu606ax.hwdb` (60'tan büyük numara = üstüne yazar):

```
# GU606AX - eslenmemis WMI kodlari
# Eslesme deseni: evdev:name:<INPUT DEVICE NAME>:dmi:bvn*:bvr*:bd*:svn<VENDOR>*:pn<PRODUCT>*:*
# - <INPUT DEVICE NAME> = /proc/bus/input/devices icindeki N: Name= degeri (tirnaksiz)
# - svn = /sys/class/dmi/id/sys_vendor      -> bu makinede "ASUS"
# - pn  = /sys/class/dmi/id/product_name    -> bu makinede "GU606AX"
# - bosluklar KALDIRILIR (svnASUSTeKCOMPUTERINC.)
# - KEYBOARD_KEY_<scancode hex, kucuk harf, 0x YOK>=<keyname kucuk harf>

evdev:name:Asus WMI hotkeys:dmi:bvn*:bvr*:bd*:svnASUS*:pnGU606AX*:*
 KEYBOARD_KEY_b0=prog2
```

`<keyname>` değerleri `linux/input-event-codes.h`'deki `KEY_` önekinin atılmış, küçük harfe
çevrilmiş halidir (`KEY_PROG2` → `prog2`, `KEY_F13` → `f13`). Tuşu susturmak için `reserved`.

**Uygulama (kullanıcının çalıştıracağı — bu araştırmada ÇALIŞTIRILMADI):**

```bash
# 1) DMI degerlerini dogrula
cat /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_name

# 2) Kurali yaz
sudo install -Dm644 61-keyboard-gu606ax.hwdb /etc/udev/hwdb.d/61-keyboard-gu606ax.hwdb

# 3) hwdb ikilisini yeniden uret
sudo systemd-hwdb update          # (eski adi: udevadm hwdb --update)

# 4) Yalnizca ilgili cihazi yeniden isle
sudo udevadm trigger --verbose --sysname-match="event11"
#   veya tum input alt sistemi:
sudo udevadm trigger --subsystem-match=input --action=change

# 5) Uygulandigini dogrula (KEYBOARD_KEY_* ozellikleri gorunmeli)
udevadm info /dev/input/event11 | grep KEYBOARD_KEY

# 6) Desenin eslestigini kuru kuruya test et
systemd-hwdb query "evdev:name:Asus WMI hotkeys:dmi:$(cat /sys/class/dmi/id/modalias | sed 's/^dmi://')"
```

> **Not:** `udevadm hwdb --update` systemd 250'den beri kullanımdan kaldırıldı;
> systemd 261'de `systemd-hwdb update` kullan.
> `/etc/udev/hwdb.d/` dosyaları `/usr/lib/udev/hwdb.d/` dosyalarını **aynı ada sahipse** gölgeler,
> farklı adda ise **sayısal sıraya göre** birleşir — bu yüzden `61-` seçildi.

---

## Kaynaklar — §A ve §B

- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-nb-wmi.c> (2026-07-31 indirildi, 20461 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.c> (145108 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-wmi.h> (2436 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/hid/hid-asus.c> (44910 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/hid/hid-ids.h> (63771 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/platform_profile.c> (18325 B)
- <https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_profile.h>
- Yerel: `/usr/lib/udev/hwdb.d/60-keyboard.hwdb` (systemd 261.2-1-arch)
- Yerel: `/usr/include/linux/input-event-codes.h`

---

## C. Wayland / GNOME tarafı — en kritik kısım

### C.1 Portal bu makinede canlı [ÖLÇÜLDÜ]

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

> **🔴 ÖNEMLİ ASİMETRİ.** Ön yüz (`org.freedesktop.portal.GlobalShortcuts`) `ConfigureShortcuts`
> **sunuyor**, ama `version = 1`. Backend (`impl.portal.desktop.gnome`) `ConfigureShortcuts`'ı
> **hiç sunmuyor** ve o da `version = 1`.
> Spesifikasyona göre `ConfigureShortcuts` **version 2**'de eklendi.
> asusctl'in kodu tam da bunu kontrol ediyor: `if gs.version() >= 2` → **bu makinede FALSE**.
> Sonuç: **kullanıcı bir kez reddederse / boş tetikleyici kalırsa, uygulama içinden yeniden
> yapılandırma UI'sı açılamaz.** Kullanıcının GNOME Ayarlar'a gidip elle düzeltmesi gerekir.

Ayrıca `xdg-desktop-portal 1.22.1` **host uygulama kaydı** arayüzünü de sunuyor —
ama **beklenen yerde değil** [ÖLÇÜLDÜ]:

```
$ busctl --user call org.freedesktop.DBus /org/freedesktop/DBus \
      org.freedesktop.DBus GetNameOwner s "org.freedesktop.host.portal.Registry"
Call failed: The name does not have an owner        <-- AYRI BIR BUS ADI YOK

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

**Doğru çağrı:** hedef = bus adı `org.freedesktop.portal.Desktop`,
nesne = `/org/freedesktop/portal/desktop`, arayüz = `org.freedesktop.host.portal.Registry`,
metot = `Register(s app_id, a{sv} options)`.

> `RegisterGame*` metotları upstream `xdg-desktop-portal`'da **yok** — bunlar CachyOS'un
> uyguladığı bir yama gibi görünüyor. **BİLİNMİYOR:** hangi yama, ne yapıyor. `gud` için
> gereksiz ama not edilmeli: portal API yüzeyi bu dağıtımda upstream'den **geniş**.

**Kısıtlar (upstream dokümantasyonu):**
- Kayıt **en fazla bir kez** yapılabilir; sonraki çağrılar hata döner.
- Kayıt, **herhangi bir portal metodundan önce** yapılmalıdır.
- `app_id`, kurulu bir `.desktop` dosyasının **basename**'iyle eşleşmelidir.
- Sandbox'lı (Flatpak/Snap) uygulamalarda bu arayüz **çalışmaz** (zaten gerekmez).

Kaynak: <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html>

### C.2 XDG spesifikasyonu — `org.freedesktop.portal.GlobalShortcuts` D-Bus XML (ham)

Kaynak: <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> (11150 B, 2026-07-31)

Belge başlığı: *"This documentation describes version 2 of this interface."*

```xml
  <interface name="org.freedesktop.portal.GlobalShortcuts">

    <method name="CreateSession">
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="handle" direction="out"/>
    </method>
    <!-- options: handle_token (s), session_handle_token (s)
         Response: session_handle (s)  [tip HATASI olarak 's', geriye uyumluluk icin oyle kaliyor] -->

    <method name="BindShortcuts">
      <arg type="o" name="session_handle" direction="in"/>
      <arg type="a(sa{sv})" name="shortcuts" direction="in"/>
      <arg type="s" name="parent_window" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="request_handle" direction="out"/>
    </method>
    <!-- shortcuts girdisi: (shortcut_id, { "description": s, "preferred_trigger": s })
         "preferred_trigger" -> shortcuts XDG spec bicimi. OPSIYONEL.
         "An application can only attempt bind shortcuts of a session once."
         Response: shortcuts (a(sa{sv})) -> { "description": s, "trigger_description": s }
         trigger_description = KULLANICIYA GOSTERILECEK metin, makine okunur DEGIL. -->

    <method name="ListShortcuts">
      <arg type="o" name="session_handle" direction="in"/>
      <arg type="a{sv}" name="options" direction="in"/>
      <arg type="o" name="request_handle" direction="out"/>
    </method>
    <!-- "If BindShortcuts was called for session all active shortcuts for session are
         returned. Otherwise returns the shortcuts that were sucessfully bound in a
         previous session by this application."
         -> KALICILIK BURADA: onceki oturumdaki baglamalar app_id ile hatirlaniyor. -->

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
         with an undefined base."  -> MUTLAK ZAMAN DEGIL. Fark almak icin kullan.
         options: activation_token (s) -> pencere ONE GETIRMEK icin gerekli. -->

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

> **`Activated` + `Deactivated` çifti = basılı tutma süresi ölçülebilir.**
> Bu, G-Helper'ın "M4'e 3 sn bas" kurtarma kısayolunun Linux karşılığının temeli (§E.3).

### C.3 `trigger_description` / `preferred_trigger` biçimi

**XDG shortcuts spesifikasyonu** (<https://specifications.freedesktop.org/shortcuts/latest/>):

```
Dilbilgisi:   [MODIFIER+]...[MODIFIER+]KEY
Modifikatorler: CTRL, ALT, SHIFT, NUM, LOGO          (tam liste, bes tane)
Tus adi:      xkbcommon keysym adi, XKB_KEY_ oneki ATILMIS
              "Identifiers only contain alphanumerical values and underscore (_)"
Ornekler:     a          CTRL+a          CTRL+SHIFT+a         CTRL+ALT+Return
Ayrisma:      "Shortcuts will be parsed until an undocumented character is found."
```

Spesifikasyonun açık sınırı — birebir: *"This document contemplates simple keyboard shortcuts
right now."* Fonksiyon tuşları, medya tuşları ve keysym'i olmayan tuşlar **kapsam dışı**,
"future versions of the spec" konusu.

**Ama pratikte GNOME bunu düz bir dize dönüşümüyle geçiriyor** —
`xdg-desktop-portal-gnome/src/globalshortcuts.c`, birebir:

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
        g_string_append (result, pieces[i]);      /* <-- BILINMEYEN PARCA AYNEN GECER */
    }

  return g_string_free_and_steal (result);
}
```

Yorum bloğu, birebir:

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

**Sonuç:** `"XF86Launch3"` dizesi hiçbir dönüşüme uğramadan `"XF86Launch3"` olarak geçiyor,
oradan mutter'ın ayrıştırıcısına gidiyor. asusctl'in seçtiği tetikleyici tam da bu (§D.1).

### C.4 GNOME zincirinin tamamı ve **keysym duvarı**

```
   uygulama
     |  org.freedesktop.host.portal.Registry.Register("dev.ornek.Gu")     [ilk cagri]
     |  org.freedesktop.portal.GlobalShortcuts.CreateSession()
     |  .BindShortcuts(session, [("rog_key", {description, preferred_trigger})], "", {})
     v
   xdg-desktop-portal 1.22.1  (org.freedesktop.portal.Desktop)
     |  izin depolamasi: org.freedesktop.impl.portal.PermissionStore  [CANLI, pid 49082]
     v
   xdg-desktop-portal-gnome 50.0  (org.freedesktop.impl.portal.desktop.gnome)
     |  portal_trigger_to_settings():  "CTRL+a" -> "<ctrl>a";  "XF86Launch3" -> aynen
     v
   GNOME Ayarlar  (org.gnome.Settings.GlobalShortcutsProvider)          [KULLANICI ONAYI]
     |  arayuz: .BindShortcuts  ssa(sa{sv}) -> a(sa{sv})               [CANLI, olculdu]
     |  kalicilik: gsettings org.gnome.settings-daemon.global-shortcuts
     v
   GNOME Shell / mutter  (org.gnome.Shell.GrabAccelerators  a(suu) -> au)
     |  her hizlandirici: (accelerator, SHELL_ACTION_MODE_NORMAL, META_KEY_BINDING_TRIGGER_RELEASE)
     |  meta_parse_accelerator() -> xkb_keysym_from_name()
     v
   sinyal: org.gnome.Shell.AcceleratorActivated (ua{sv})
     v
   xdp-gnome -> Activated (o s t a{sv})  ->  uygulamaya geri
```

`xdg-desktop-portal-gnome/src/globalshortcuts.c` — grab çağrısının bayrakları, birebir:

```c
          g_variant_builder_add (&builder, "(suu)",
                                 accel->accelerator,
                                 SHELL_ACTION_MODE_NORMAL,
                                 META_KEY_BINDING_TRIGGER_RELEASE);
```

`gnome-shell/src/shell-action-modes.h`, birebir:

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

**Portal kısayolunun ÇALIŞMADIĞI durumlar (koddan kesin):**
- 🔒 **Kilit ekranı** (`LOCK_SCREEN` biti yok)
- 🔓 **Kilit açma diyaloğu** (`UNLOCK_SCREEN` yok)
- 👤 **GDM giriş ekranı** (`LOGIN_SCREEN` yok)
- 🪟 **Genel bakış (Overview) açıkken** (`OVERVIEW` yok)
- 🛡️ **Sistem modal diyalog açıkken** (polkit parola kutusu vb. — `SYSTEM_MODAL` yok)
- 📋 **Shell menüsü açıkken** (`POPUP` yok)

**ÇALIŞTIĞI durumlar:** normal pencere odaklıyken — **tam ekran oyun dahil.** Mutter
hızlandırıcıyı istemciye iletmeden önce kendi işler; tam ekran "normal" moddur.
(CIKARIM, koddan güçlü ama fiziksel test §F.3'te.)

**`META_KEY_BINDING_TRIGGER_RELEASE`** → mutter hem basma hem bırakma olayını üretir,
bu yüzden `Activated`/`Deactivated` çifti gelir.

#### 🔴 Keysym duvarı — bu belgenin en pratik bulgusu

`mutter/src/core/meta-accel-parse.c`, birebir:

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
              keycode = strtoul (accelerator, NULL, 16);   /* HAM X KEYCODE */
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

**mutter `xkb_keysym_from_name()` kullanıyor. GTK/GDK ise kendi tablosunu.** İkisi ayrışıyor —
bu makinede ölçüldü:

| Keysym adı | `xkb_keysym_from_name` (mutter) | `Gtk.accelerator_parse` (GDK) | Canlı keymap'te var mı |
|---|---|---|---|
| `XF86Launch1` | ✅ `0x1008ff41` | ✅ `0x1008ff41` | ✅ `<I156>` |
| `XF86Launch2` | ✅ `0x1008ff42` | ✅ | ✅ `<I157>` |
| `XF86Launch3` | ✅ `0x1008ff43` | ✅ `0x1008ff43` | ✅ `<I210>` |
| `XF86Launch4` | ✅ `0x1008ff44` | ✅ | ✅ `<I211>` |
| `XF86TouchpadToggle` | ✅ `0x1008ffa9` | ✅ | ✅ (4 yerde) |
| `XF86KbdBrightnessUp/Down` | ✅ `0x1008ff05/06` | ✅ | ✅ |
| **`XF86Fn_F5`** | ✅ **`0x100811d6`** | ❌ **`parse=False`** | ✅ `<I478>` |
| **`XF86Fn_F`** | ✅ `0x100811e2` | ❌ | ✅ `<I490>` |
| **`XF86Fn_Esc`** | ✅ `0x100811d1` | ❌ | ✅ `<I473>` |
| **`XF86EmojiPicker`** | ✅ `0x10081249` | ❌ | ✅ `<I593>` |
| **`XF86ALSToggle`** | ✅ `0x10081230` | ❌ | ✅ |
| **`XF86SelectiveScreenshot`** | ✅ `0x1008127a` | ❌ | ✅ |
| **`XF86DisplayToggle`** | ✅ `0x100811af` | ❌ | ✅ |
| `XF86Hibernate` | ✅ `0x1008ffa8` | ✅ | ❌ **keymap'te YOK** |
| `XF86AudioRepeat` | ✅ `0x1008ff98` | ✅ | ❌ **keymap'te YOK** |
| `Launch3` (XF86'sız) | ❌ NoSymbol | — | — (mutter XF86 önekini kendi ekler) |

**Sebep.** `/usr/include/X11/XF86keysym.h`'de iki farklı tanım biçimi var:
```c
#define XF86XK_Launch3               0x1008ff43  /* Launch Application */   <-- duz sabit
#define XF86XK_Fn_F5                    _EVDEVK(0x1d6)  /*  KEY_FN_F5 */    <-- MAKRO
#define XF86XK_EmojiPicker              _EVDEVK(0x249)  /* v5.13 KEY_EMOJI_PICKER */
#define XF86XK_ALSToggle                _EVDEVK(0x230)  /* v3.13 KEY_ALS_TOGGLE */
#define XF86XK_SelectiveScreenshot      _EVDEVK(0x27a)  /* v5.6  KEY_SELECTIVE_SCREENSHOT */
#define XF86XK_DisplayToggle            _EVDEVK(0x1af)  /* v2.6.20 KEY_DISPLAYTOGGLE */
```
GDK'nın keysym ad tablosu **`_EVDEVK(...)` makro ailesini içermiyor**;
`libxkbcommon` içeriyor (`0x10081000 + evdev_kod` şeması).

Ölçülen doğrulama:
```
Gdk.keyval_from_name("XF86Fn_F5")       -> 0xffffff  (GDK_KEY_VoidSymbol)
Gdk.keyval_from_name("XF86Launch3")     -> 0x1008ff43
Gdk.keyval_name(0x100811d6)             -> "0x100811d6"   (isim yok, hex'e dusuyor)
Gdk.keyval_name(0x1008ff43)             -> "Launch3"      (dikkat: "XF86" ONEKSIZ!)
Gtk.accelerator_name(0x1008ff43, 0)     -> "Launch3"
Gtk.accelerator_get_label(0x1008ff41,0) -> "Başlat 1"     (yerellestirilmis etiket)
Gtk.accelerator_parse("0x100811d6")     -> parse=False    (GDK hex keyval kabul ETMIYOR)
Gtk.accelerator_parse("<Ctrl><Shift><Alt>XF86Launch1") -> ok=True mods=13
```

**Bunun üç somut sonucu:**

1. **`gud`/`gu` için bağlanabilir tuşlar:** `XF86Launch1` (ROG, HID yolu),
   `XF86Launch2`, `XF86Launch3` (ROG WMI yolu / Fn+→), `XF86Launch4` (Fn+F4 Aura).
   Bunlar hem GDK hem mutter tarafından tanınıyor ve **hiçbir GNOME işlevi tarafından
   kullanılmıyor** (§A.8). asusctl'in `XF86Launch3` seçmesi tesadüf değil.

2. **`XF86Fn_F5` teoride mutter tarafından bağlanabilir** (gsd ham dizeyi Shell'e geçiriyor,
   §C.6) **ama:** (a) Fn+F5 zaten evdev'e çıkmıyor (§B.3), (b) GNOME Ayarlar'ın kısayol
   yakalama UI'sı bu tuşu ekrana `0x100811d6` diye yazar. Pratikte kullanılamaz.

3. **Keysym'i olmayan / GDK'nın bilmediği tuşlar için kaçış kapısı: ham X keycode.**
   mutter `0xNN` biçimini **X keycode** olarak kabul ediyor (`is_keycode`).
   `X keycode = evdev kod + 8`:

   | `KEY_*` | evdev | X keycode | mutter hızlandırıcı dizesi |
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

   `<Ctrl><Shift><Alt>0x9c` gibi değiştirici + ham keycode kombinasyonu da geçerli
   (ayrıştırıcı `<...>` bloklarını ayrı işliyor). **CIKARIM:** portal yolunda da işe yaramalı,
   çünkü `portal_trigger_to_settings()` bilinmeyen parçayı aynen geçiriyor (§C.3) —
   ama GNOME Ayarlar onay diyaloğunun bunu nasıl göstereceği **BİLİNMİYOR** (§F.3).

#### mutter yalnız **aktif keymap'te var olan** keysym'i grab edebilir

`gsd-media-keys`'in canlı hataları bunun kanıtı [ÖLÇÜLDÜ]:
```
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:hibernate
gsd-media-keys[3589]: Failed to grab accelerator for keybinding settings:playback-repeat
```
`hibernate-static = ['XF86Suspend','XF86Hibernate']`, `playback-repeat-static = ['XF86AudioRepeat']`.
Derlenmiş keymap taraması: **`XF86Hibernate` 0 kez, `XF86AudioRepeat` 0 kez** —
keysym adı geçerli olsa bile klavye eşleminde karşılığı olan bir keycode yok, grab başarısız.

Buna karşılık `XF86Launch1/3/4` ve `XF86Fn_F5` derlenmiş keymap'te **var**:
```
$ xkbcli compile-keymap --layout tr | grep -E "XF86Launch[134]|XF86Fn_F5|XF86EmojiPicker"
1731:	key <I156>               {	[     XF86Launch1 ] };
1787:	key <I210>               {	[     XF86Launch3 ] };
1788:	key <I211>               {	[     XF86Launch4 ] };
1916:	key <I478>               {	[       XF86Fn_F5 ] };
1985:	key <I593>               {	[ XF86EmojiPicker ] };
```
Derlenmiş keymap başlığı: `minimum = 8; maximum = 709;`
(kaynak `keycodes/evdev` dosyası `maximum = 255` diyor ama libxkbcommon bunu genişletiyor —
X11'de 255 üstü keycode kullanılamaz, **Wayland'de kullanılabilir**. GU606AX Wayland'de.)

### C.5 GNOME hangi sürümden beri, hangi onayla

- **GNOME 48** ilk sürüm: *"GNOME 48 comes with support for global shortcuts, making it possible
  for apps to register system-wide global shortcuts."*
  <https://release.gnome.org/48/developers/>
  Uygulama: `xdg-desktop-portal-gnome` merge request 208 —
  <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/work_items/47>
  Bu makine **GNOME 50.3** → fazlasıyla karşılıyor.
- **Kullanıcı onayı:** `org.gnome.Settings.GlobalShortcutsProvider` (GNOME Ayarlar süreci)
  gösteriyor. Bu makinede oturum açılışında **etkinleştirildiği journal'da ölçüldü**:
  ```
  Tem 31 17:00:04 systemd[2899]: Created slice Slice /app/dbus-:1.2-org.gnome.Settings.GlobalShortcutsProvider.
  Tem 31 17:00:04 systemd[2899]: Started dbus-:1.2-org.gnome.Settings.GlobalShortcutsProvider@0.service.
  ```
  Canlı arayüz: `.BindShortcuts  method  ssa(sa{sv}) -> a(sa{sv})`
- **Kalıcılık:** `gsettings` — sema ölçüldü:
  ```xml
  <schema id="org.gnome.settings-daemon.global-shortcuts"
          path="/org/gnome/settings-daemon/global-shortcuts/">
    <key name="applications" type="as"><default>[]</default></key>
  </schema>
  <schema id="org.gnome.settings-daemon.global-shortcuts.application">
    <key name="shortcuts" type="a(sa{sv})"><default>[]</default></key>
  </schema>
  ```
  Şu an `applications = @as []` → **hiç uygulama kayıtlı değil.**
- **`KEY_PROG*` gibi keysym'i olan tuşlar bağlanabilir mi?** **EVET** — §C.4'te ölçüldü;
  `KEY_PROG1..4` → `XF86Launch1..4`, hem GDK hem mutter tanıyor, keymap'te var, kimse kullanmıyor.
- **Sistem servisi / daemon portalı kullanabilir mi?** **HAYIR — `gud` kullanamaz.**
  Portal **oturum veri yolunda** (`DBUS_SESSION_BUS_ADDRESS`) yaşıyor; root altında systemd
  *system* servisinin oturum veri yolu yok. Ek olarak `Register()` kurulu bir `.desktop`
  dosyası ister. Portal istemcisi **kullanıcı oturumundaki GUI (ya da kullanıcı systemd
  servisi)** olmak zorunda; oradan `gud`'a D-Bus ile bağırır.
- **Pencere gerekiyor mu?** **Hayır.** `BindShortcuts`'ın `parent_window` argümanı boş dize
  olabilir; asusctl `None` geçiyor ve çalışıyor (§D.1). Yani penceresiz bir kullanıcı ajanı da
  portal istemcisi olabilir — **`.desktop` dosyası şart, pencere şart değil.** (CIKARIM,
  asusctl kodundan güçlü; fiziksel doğrulama §F.3.)

### C.6 Alternatif: GNOME custom-keybinding + `gu` CLI

`gsd-media-keys` ikilisinde ölçülen dizeler:
```
org.gnome.settings-daemon.plugins.media-keys.custom-keybinding
changed::custom-keybindings
GrabAccelerator / GrabAccelerators / UngrabAccelerator / UngrabAccelerators
AcceleratorActivated
/org/gnome/Shell    org.gnome.Shell
```
→ **custom-keybinding'ler de aynı mutter grab yolunu kullanıyor**, yani aynı
`xkb_keysym_from_name` ayrıştırıcısı geçerli. `custom-keybinding` şeması dört anahtar:
`binding`, `command`, `name`, `enable-in-lockscreen`.

> **`enable-in-lockscreen`** — portal yolunda **olmayan** bir yetenek. custom-keybinding
> kilit ekranında da çalışabiliyor. Portal `SHELL_ACTION_MODE_NORMAL` ile sınırlı.
> Bu, custom-keybinding'in portala göre **tek üstünlüğü**.

**asusctl issue #763 incelemesi** — `XF86KbdBrightnessUp/Down` regresyonu.
<https://gitlab.com/asus-linux/asusctl/-/issues/763>
Başlık: *"Regression in 6.3.7: XF86KbdBrightnessUp/Down no longer forwarded to Wayland
compositor (#763)"*. Raporcu (ROG Strix G16), 6.3.6 → 6.3.7 sonrası tuşların
*"silently consumed by asusd and never forwarded"* olduğunu söylüyor ve sebebi commit
`9cbf643b` ("deduplicate hidraw interfaces per USB parent to avoid duplicate initialization
and USB reset loop") olarak gösteriyor; teorisi: *"asusd correctly and exclusively owns the
hidraw device, which stops the reset loop (good) but also stops the key events from reaching
the compositor (regression)."* İstenen çözüm: olayları içeride işledikten sonra compositor'a
da ilet, ya da bu tuşları işlemeyi kapatan bir yapılandırma seçeneği. Proje arşivlendi
(GitLab read-only, §D.1).

> **🔴 KAYNAK ↔ ÖLÇÜM ÇELİŞKİSİ.** Raporcunun teorisi teknik olarak **şüpheli**:
> `/dev/hidrawN` açmak hidinput/evdev yolunu **kapatmaz**; ikisi paralel çalışır,
> `hidraw` `open()` özel (exclusive) değildir. Bu makinede ölçülen kernel yolu
> (§B.4) çok daha basit ve yeterli bir açıklama sunuyor:
> `asus_event()` → `asus_hid_event()` → `asus::kbd_backlight` kayıtlıysa `return 1`
> → **kernel olayı yutuyor, asusd'nin hiç ilgisi yok.**
> Hangisi doğru? **Muhtemelen ikisi de kısmen:** (a) asusd hidraw'a init paketi yazarak
> klavyeyi farklı bir rapor kipine sokmuş olabilir (bunu ölçmedim), (b) ama 6.3.7 tarihli
> raporun kernel'i, `asus_hid_event()`'in şimdiki halini içermeyebilir — bu mekanizma
> "multiple kbd led handlers" yamalarıyla (LKML, 2025-10) geldi.
> **`gud` için pratik sonuç aynı:** `KEY_KBDILLUM*` tuşlarını **hiçbir yoldan yakalayamazsın**;
> `asus::kbd_backlight/brightness` dosyasını `poll(POLLPRI)` ile izle, sonucu gör.

### C.7 Üçüncü yol: `gud` root iken `/dev/input/eventN` okuma

**Rust crate'leri:**

| Crate | Sürüm | Kullanan | Not |
|---|---|---|---|
| `evdev` | `0.13.2` | **Ayuz** (`evdev = { version = "0.13.2", features = ["tokio"] }`) | Saf Rust, `into_event_stream()` ile tokio; `evdev::enumerate()` ile keşif |
| `input-linux` | — | — | Daha alt seviye, `uinput` yazımı için de var |
| `input` (libinput binding) | — | — | **Uygunsuz:** libinput oturum/seat ister, root daemon için ağır |

**Öneri: `evdev` crate.** Ayuz'un bu makineyle aynı sınıfta bir cihazda kullandığı,
tokio ile bütünleşen ve `gu-core`'un async modeline oturan seçenek.

**Çoklu okuyucu güvenli mi? EVET.** `EVIOCGRAB` yapılmadıkça `/dev/input/eventN`'i açan her
istemci **olayların bir kopyasını** alır; kernel her açık dosya tanıtıcısı için ayrı bir
`evdev_client` halka tamponu tutar. compositor (mutter/libinput) etkilenmez.
**Doğrulayan bağımsız kanıt:** g-helper-linux tam olarak bunu yapıyor —
`new FileStream(dev, FileMode.Open, FileAccess.Read, FileShare.Read)` ile **grab etmeden**
okuyor ve aynı anda compositor da tuşları alıyor (§D.2). Ayuz da grab etmiyor.
**Tersi de doğru:** g-helper-linux'un FnLock remapper'ı `EVIOCGRAB` **yapıyor** ve o zaman
compositor tuşları **görmüyor** — bu yüzden olayları `/dev/uinput` üzerinden yeniden yayınlıyor.
Kod yorumu, birebir:
```
/// In-process userland fn-lock remapper. While running, it grabs every
/// internal-keyboard /dev/input/event* device exclusively (EVIOCGRAB) and
/// re-emits each key event through a single /dev/uinput virtual keyboard,
```
> **Kural: `gud` ASLA `EVIOCGRAB` yapmasın.** Grab, klavyeyi ele geçirir; `gud` çökerse
> kullanıcı klavyesiz kalır. Bu görevin güvenlik sınırı da bunu yasaklıyor.

**Cihazı isimle bulma (indeksle DEĞİL).** `event4`/`event11` indeksleri boot'lar arası ve hatta
hotplug'da kayar. İki sağlam yöntem:
```rust
// 1) evdev crate ile isimden
for (_path, dev) in evdev::enumerate() {
    let name = dev.name().unwrap_or_default();
    if name == "Asus WMI hotkeys" { /* ... */ }
    if name == "ITE Tech. Inc. ITE Device(8910)" { /* ... */ }
}
// 2) kararli sembolik baglantidan (bu makinede olculdu)
//    /dev/input/by-path/platform-asus-nb-wmi-event                  -> event11
//    /dev/input/by-id/usb-ITE_Tech._Inc._ITE_Device_8910_-event-mouse -> event4
//    DIKKAT: ITE icin "-event-kbd" YOK, "-event-mouse" var (§A.4)
```
Daha da sağlamı — **yetenek bitine bak** (Ayuz'un yaklaşımı): `KEY_PROG1..4` ilan eden
cihazları ara. Ad değişse bile tutar.

**Hotplug.** ITE klavye USB (`3-4`), teoride yeniden numaralandırılabilir; uyandıktan sonra
`/dev/input/eventN` yeniden yaratılabilir. `gud`, `udev` monitörü (`udev` crate, `AF_NETLINK`)
ile `add`/`remove` olaylarını izleyip cihazı yeniden açmalı. asusd'nin Aura yöneticisi
zaten bu deseni kullanıyor (`asusd/src/aura_manager.rs`, `event.device()` + `ID_SERIAL_SHORT`).

**`systemd` sertleştirmesiyle ÇELİŞKİ.** `asusd.service` (bu makinede kurulu, birebir ilgili satırlar):
```ini
PrivateDevices=false          # <-- ZATEN false; true olsaydi /dev/input GORUNMEZDI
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

> **🔴 `06-rust-yigin.md`'deki sertleştirme kurallarıyla çelişen üç nokta:**
>
> 1. **`PrivateDevices=true` `/dev/input`'u YOK EDER.** `PrivateDevices=true` `/dev`'i
>    yalnız `null, zero, full, random, urandom, tty` içeren bir tmpfs ile değiştirir.
>    `gud` evdev okuyacaksa `PrivateDevices=false` **zorunlu** — ve o zaman `/dev`'in
>    tamamı görünür hale gelir. Denge: `PrivateDevices=false` + `DeviceAllow=`.
> 2. **`DeviceAllow=` beyaz listesi gerekir.** `DevicePolicy=closed` + yalnız gereken düğümler:
>    ```ini
>    DevicePolicy=closed
>    DeviceAllow=char-input r          # tum /dev/input/* SALT OKUNUR (major 13)
>    DeviceAllow=/dev/hidraw3 rw       # Aura icin (ayri gereksinim)
>    ```
>    `char-input r` yazma iznini vermez → `EVIOCGRAB` (bir `ioctl`, fd yazılabilir olmasa da
>    çalışabilir) için ek kilit değil; grab yasağını **kodda** uygula.
> 3. **`ReadOnlyPaths=/` + `ProtectSystem=strict` `/dev`'i kapsamaz** ama
>    `PrivateMounts=true` ile birlikte namespace kurulumunda `/dev`'in görünürlüğü
>    `PrivateDevices`/`DeviceAllow` tarafından belirlenir. `asusd`'nin `/dev/hidraw3`'e
>    erişebilmesinin sebebi `PrivateDevices=false` olması.
>
> **`gud.service` için önerilen ek blok:**
> ```ini
> PrivateDevices=false
> DevicePolicy=closed
> DeviceAllow=char-input r
> DeviceAllow=/dev/hidraw3 rw
> SupplementaryGroups=input        # root ise gereksiz, ama User= kullanirsan sart
> ```
> **Ve `06-rust-yigin.md`'ye eklenecek uyarı:** "en sıkı unit" şablonundaki
> `PrivateDevices=true` satırı, evdev okuyucu eklendiği anda `gud`'u sessizce sağır eder —
> hata vermez, sadece hiçbir cihaz bulunamaz.

**Kullanıcı seviyesinde (root olmadan) okumak.** İki yol var, **ikisi de sakıncalı**:
- `usermod -aG input $USER` → kullanıcı **tüm klavyeleri** okuyabilir (keylogger yüzeyi).
  g-helper-linux'un kurulum betiği tam bunu yapıyor.
- udev ile `MODE="0666"` → **daha da kötü**: makinedeki *her* süreç tüm tuş vuruşlarını okur.
  g-helper-linux'un `90-ghelper.rules` dosyasında birebir bu var (§D.2).
  **`gud` bunu ASLA yapmamalı.**

---

## D. Rakipler ne yapıyor

### D.1 asusctl 6.3.10 "XDG kısayollar" — kaynak bulundu

**Önce depo taşınmış.** `gitlab.com/asus-linux/asusctl` HEAD'i **6.3.8**'de donmuş,
son commit `321b111` "Chore: note about project migration" (Denis Benato, 2026-06-02).
README'ye eklenen satır, birebir:

```markdown
# OGC Migration

This project has been migrated to the [OGC](https://github.com/opengamingcollective) on
[GitHub](https://github.com/opengamingcollective/asusctl) and future development will happen there.
```

> **02-asusctl-rog.md güncellenmeli:** GitLab deposu **arşiv**. Yeni adres
> <https://github.com/opengamingcollective/asusctl> (etiketler: `6.3.10`, `6.3.11`).
> asusctl issue #763'ün "arşivlendi, salt okunur" durumu da bundan.

`CHANGELOG.md`, 6.3.10 bölümü — birebir:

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
- Add support for XDG shortcuts: Thanks @voidvore        <-- BU
- Update depdendencies and cleanup: Thanks @scardracs
```

**Kod: `rog-control-center/src/shortcuts.rs` (576 satır).** Tam olarak `gud` için referans.
Kritik parçalar birebir:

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

Olay döngüsü — **sinyal aboneliği Bind'dan ÖNCE**:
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

Durum makinesi (dört durum, `gud` için doğrudan kopyalanabilir):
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

Bağımlılık (workspace `Cargo.toml`, birebir):
```toml
ashpd = { version = "^0.13.13", default-features = false, features = ["async-io", "global_shortcuts"] }
```
`rog-control-center/Cargo.toml`: `ashpd.workspace = true`.
Yapılandırma: `enable_global_shortcut: bool`, **varsayılan `false`** (üç yerde: satır 38, 96, ve
`main.rs:161`). Test bile var: `test_config_without_global_shortcut_field_defaults_to_false`.

**Alınacak dersler:**
1. `XF86Launch3` (KEY_PROG3) resmî tercih. `gud` `XF86Launch1`'i de denemeli — çünkü bu
   makinede ROG tuşu HID yolundan gelirse `KEY_PROG1` olur (§B.4 çift eşleme tuzağı).
2. **Host kaydı her şeyden önce, bağlantı başına bir kez.**
3. **Bir oturumda yalnız bir `BindShortcuts` denemesi** — spesifikasyonun kuralı.
   İptal edilirse boş tetikleyici kalıcı olabilir; `ListShortcuts` ile yeniden oku.
4. `version >= 2` kontrolü — **bu makinede `version = 1`**, `ConfigureShortcuts` yolu ölü (§C.1).
5. **Varsayılan kapalı.** Portal onay diyaloğunu ilk açılışta kullanıcının yüzüne fırlatma.

### D.2 asusd tuşlarla ne yapıyor: **hiçbir şey**

**İkili taraması [ÖLÇÜLDÜ]:**
```
$ strings /usr/bin/asusd    | grep -icE "/dev/input|evdev|libinput|GlobalShortcuts|uinput"  -> 0
$ strings /usr/bin/asusctl  | grep -icE "..."                                               -> 0
$ strings /usr/bin/asusd-user | grep -icE "..."                                             -> 0
$ strings /usr/bin/supergfxd | grep -icE "..."                                              -> 0
```

**Kaynak taraması (OGC deposu, `git clone --depth 80`) [DOĞRULANDI]:**
```
$ grep -rn -i "ashpd|global_shortcut|GlobalShortcut" --include="*.rs" --include="*.toml" .
Cargo.toml:39:ashpd = { ... features = ["async-io", "global_shortcuts"] }
rog-control-center/Cargo.toml:24:ashpd.workspace = true
rog-control-center/src/shortcuts.rs        (576 satir)
rog-control-center/src/ui/mod.rs           (UI baglantisi)
rog-control-center/src/config.rs           (enable_global_shortcut)
rog-control-center/src/main.rs             (yasam dongusu)
--> asusd/ ve asusctl/ altinda SIFIR eslesme

$ grep -rn -i "evdev|/dev/input|libinput|uinput" --include="*.rs" .
asusd/src/aura_manager.rs:504:  let evdev = event.device();       <-- udev::Device, INPUT DEGIL
asusd/src/aura_manager.rs:505:  if let Some(serial) = evdev.property_value("ID_SERIAL_SHORT")
asusd/src/aura_manager.rs:596:  let evdev = event.device();
--> baska hicbir yerde yok
```

`asusd/src/aura_manager.rs`'deki `evdev` yalnızca bir **değişken adı** — `udev::Device`
nesnesi, hidraw hotplug'ı için. Tuşla ilgisi yok.

**Kesin sonuç:** `asusd` sistem daemon'ı tuş **okumuyor**; portal kullanan **yalnızca
kullanıcı oturumundaki GUI**. Bu, §C.5'teki "sistem servisi portal kullanamaz" tespitiyle
tam uyumlu ve `gud`+GUI ayrımının doğru mimari olduğunu bağımsız olarak doğruluyor.

`asusd.service`'in tuşla ilgisi olan tek dolaylı satırı:
```ini
# required to prevent init issues with hid_asus and MCU
ExecStartPre=/bin/sleep 1
```

### D.3 `utajum/g-helper-linux` — evdev + `MSC_SCAN` tekniği

Depo: <https://github.com/utajum/g-helper-linux> (C#/.NET, Avalonia; `git clone --depth 1`, 15 MB)

**Portal KULLANMIYOR.** Doğrudan evdev okuyor. `src/Platform/Linux/Asus/LinuxAsusWmi.cs`,
birebir (kısaltılmadı):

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

Eşleme tabloları, birebir:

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

> **`MSC_SCAN` = Windows WMI olay kodu.** Bu belgenin §B.4'te bulduğu "aynı kod iki farklı
> `KEY_*`" tuzağını **tamamen ortadan kaldıran** çözüm. Ve bu makinede iki cihaz da
> `B: MSC=10` ile `MSC_SCAN` ilan ediyor (§A.1) → **teknik burada uygulanabilir.**
> `gud` bunu birebir kopyalamalı: önce `MSC_SCAN`, sonra `KEY_*` yedeği.

Cihaz keşfi: `/proc/bus/input/devices` metnini `\n\n` ile bölüp `H: Handlers=` satırından
`eventN` çıkarıyor; USB klavyeyi listenin **başına** koyuyor (`result.Insert(0, eventDev)`),
WMI düğümünü sonuna.

**M-tuşu firmware yeniden eşleme (`src/Input/MKeyControl.cs`)** — Linux'ta EC üzerinden
yapılabilen, hiçbir belgemizde olmayan bir yetenek. Birebir:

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

Opcode tablosu, birebir:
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
Slot düzeni, birebir:
```csharp
    // Slot index layout by reported count. On Strix the physical M4 sits at
    // count-2 (exposed as "m5"). The last slot (count-1) is the ROG key, which
    // Linux binds through the software key-binding system ("m4" config), so we
    // deliberately do NOT firmware-map it here to avoid clashing with that.
```

> **🟢 FIRSAT — külliyatta hiç yok.** Bu makinenin Aura cihazı `/dev/hidraw3`, `0b05:19b6`
> (`04-aura-hid-protokol.md`'nin konusu). Aynı hidraw üzerinden `0x9F` alt-komutuyla
> **fiziksel tuşları firmware seviyesinde yeniden eşlemek** mümkün olabilir. Avantajı devasa:
> compositor'dan, portaldan, izinlerden **tamamen bağımsız**, `gud` kapalıyken bile çalışır.
> **BİLİNMİYOR:** GU606AX'in Aura firmware'i `0x9F 0x02` probe'una cevap veriyor mu.
> Test §F.2'de (salt okunur probe).

**İzin modeli — 🔴 GÜVENLİK UYARISI.** `install/90-ghelper.rules`, birebir:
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
İkinci satır **bu makinenin ana klavyesini** (`0b05:19b6`, event4) **dünyaya okunur** yapar.
Makinedeki herhangi bir yerel süreç — tarayıcı eklentisi, oyun, betik — **tüm tuş
vuruşlarını, parolalar dahil, okuyabilir.** `gud` bunu asla önermemeli.
Kurulum betiği ayrıca `usermod -aG input "$SUDO_USER"` yapıyor
(`install/install.sh:564`), ki o da aynı sınıfta ama biraz daha dar.

`uinput` için daha doğru kuralı ise aynı dosyada kendisi yazmış:
```
KERNEL=="uinput", OPTIONS+="static_node=uinput", TAG+="uaccess", GROUP="input", MODE="0660"
```
→ `TAG+="uaccess"` + `GROUP="input"` + `0660` doğru desen; `gud` evdev için de bunu
kullanmalı (ama `gud` root ise hiçbirine gerek yok).

### D.4 `Traciges/Ayuz` — Rust + `evdev` crate, sade örnek

Depo: <https://github.com/Traciges/Ayuz> (Rust, GTK4/relm4, 19 MB)
Bağımlılık: `evdev = { version = "0.13.2", features = ["tokio"] }`

`src/services/fan_hotkey.rs` — birebir (tamamı, 100 satır civarı):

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

Yardımcı (`src/services/evdev_runner.rs`), birebir:
```rust
pub fn open_event_stream(device: Device) -> Option<EventStream> {
    match device.into_event_stream() {
        Ok(s) => Some(s),
        Err(e) => { tracing::warn!(...); None }
    }
}
```
**`EVIOCGRAB` yok** — sadece okuyor. Aradığımız doğrulama.

> **🔴 KAYNAK ↔ ÖLÇÜM ÇELİŞKİSİ — Ayuz'un `FAN_KEYCODES` tablosunda İKİ HATA var.**
> `/usr/include/linux/input-event-codes.h` (bu makinede) birebir:
> ```c
> #define KEY_PROG3		202
> #define KEY_PROG4		203        <-- 203, 204 DEGIL
> #define KEY_ALL_APPLICATIONS	204    /* AC Desktop Show All Applications */
> #define KEY_FN_ESC		0x1d1      /* 465 */
> #define KEY_FN_F1		0x1d2      /* 466 */
> #define KEY_FN_F2		0x1d3      /* 467 */   <-- Ayuz "467 = KEY_FN_F5" diyor: YANLIS
> #define KEY_FN_F3		0x1d4      /* 468 */
> #define KEY_FN_F4		0x1d5      /* 469 */
> #define KEY_FN_F5		0x1d6      /* 470 */   <-- DOGRUSU 470
> #define KEY_FN_F		0x1e2      /* 482 */   <-- bunu dogru yazmislar
> ```
> - `204` → `KEY_ALL_APPLICATIONS`, `KEY_PROG4` **değil** (bir fazla).
> - `467` → `KEY_FN_F2`, `KEY_FN_F5` **değil** (üç eksik).
> - `425` → `KEY_ATTENDANT_TOGGLE` civarı; "historic asus-wmi mapping" iddiasının
>   mainline'da karşılığı **bulunamadı** — `asus_nb_wmi_keymap[]`'te 425 üreten bir giriş yok.
> - Tabloda **`203` (gerçek `KEY_PROG4`) ve `470` (gerçek `KEY_FN_F5`) YOK.**
>
> Yani Ayuz'un fan tuşu dinleyicisi, **doğru kodları hiç dinlemiyor**; yalnız `482`
> (`KEY_FN_F`, asus-nb-wmi `0x9D`) tesadüfen doğru. Ve bu makinede zaten Fn+F5 hiç
> evdev'e çıkmıyor (§B.3), dolayısıyla Ayuz'un bu özelliği GU606AX'te **hiçbir koşulda
> çalışmaz**. `gud` bu tabloyu kopyalamamalı.
> **`gud` için doğru küme:** `MSC_SCAN ∈ {0x38, 0xB2, 0xB3}` (ROG, prev-aura, next-aura)
> — `0xAE`/`0x99` zaten gelmez.

`supportMyAsusKey` — README'de bir NixOS seçeneği olarak geçiyor
(*"Rebind MyAsus/ROG key to launch Ayuz"*) ama kaynak kodda o ada karşılık gelen bir
uygulama **bulunamadı**; muhtemelen paketleme tarafında bir GNOME/KDE kısayolu yazıyor.
**BİLİNMİYOR.**

### D.5 GNOME uzantısıyla çözen örnekler / diğer projeler

- **`asus-linux-drivers/asus-wmi-hotkeys-driver`** —
  <https://github.com/asus-linux-drivers/asus-wmi-hotkeys-driver>
  Kendi tanımı: *"Linux configurable driver for Asus WMI hotkeys. The driver works as
  middle-man, is listening for key events from specific devices and when is appropriate key
  event caught then may be handle by own way configured in config file."*
  Yani tam olarak §C.7'deki "evdev okuyucu daemon" modeli, yapılandırma dosyasıyla.
  **README `main` dalında 404 döndü** — dal adı farklı olabilir; ayrıntılı inceleme yapılamadı.
  **BİLİNMİYOR:** `EVIOCGRAB` yapıyor mu, root mu çalışıyor.
- **`mechakotik/rog-daemon`** — <https://github.com/mechakotik/rog-daemon> ROG/TUF için
  Linux daemon + CLI. İncelenmedi.
- **`th3cavalry/g-helper-linux`**, **`UdayaSri0/g-helper-linux`** — `utajum`'un çatalları.
- **GNOME uzantısı ile çözen örnek: BULUNAMADI.** Aramalarda ASUS tuşlarını GNOME Shell
  uzantısıyla yakalayan bir proje çıkmadı.
  **CIKARIM:** teknik olarak mümkün ve hatta en güçlü yol — bir uzantı
  `global.display.grab_accelerator()` çağırabilir, `Main.osdWindowManager.showAll()` ile
  gerçek GNOME OSD'sini gösterebilir (§E.4'teki `ShowOSD` yasağını **atlar**, çünkü uzantı
  gnome-shell sürecinin içinde çalışır). Bedeli: her GNOME sürümünde bakım,
  ve `gud`'la D-Bus köprüsü.

### D.6 Rakip karşılaştırma tablosu

| Proje | Dil | Tuş yolu | Grab? | İzin modeli | Portal? |
|---|---|---|---|---|---|
| **asusctl / rog-control-center** 6.3.10+ | Rust | **XDG GlobalShortcuts portalı** (yalnız GUI) | — | portal onayı | ✅ `ashpd 0.13.13` |
| **asusd** (daemon) | Rust | **hiçbiri** | — | — | ❌ |
| **g-helper-linux** (utajum) | C# | evdev, `MSC_SCAN` öncelikli, çoklu cihaz | ❌ (dinleyici) / ✅ (FnLock remapper) | `MODE="0666"` + `input` grubu 🔴 | ❌ |
| **Ayuz** (Traciges) | Rust | `evdev` crate, yetenek bitinden keşif | ❌ | belirtilmemiş (muhtemelen `input` grubu) | ❌ |
| **asus-wmi-hotkeys-driver** | ? | evdev "middle-man" daemon | BİLİNMİYOR | BİLİNMİYOR | ❌ |
| **`gud` (önerilen)** | Rust | **portal (GUI) → D-Bus → `gud`** + isteğe bağlı evdev yedeği | ❌ asla | root daemon, `DeviceAllow=char-input r` | ✅ |

---

## E. Üç mimari adayı ve öneri

### E.1 Karşılaştırma

| | **A) XDG GlobalShortcuts portalı** | **B) GNOME custom-keybinding + `gu` CLI** | **C) `gud` içinde evdev okuyucu** |
|---|---|---|---|
| **Nerede çalışır** | GUI (kullanıcı oturumu) | gsd (kullanıcı oturumu) | `gud` (root, system) |
| **Kod maliyeti** | ~570 satır (asusctl referansı) + `ashpd` | **0 satır** — `gsettings` + `gu` alt komutu | ~150 satır + `evdev`/`udev` crate |
| **Kullanıcı onayı gerekiyor mu** | ✅ **Evet** — GNOME Ayarlar diyaloğu, ilk bind'da | ❌ Hayır (ama kullanıcı elle kurar) | ❌ Hayır |
| **`.desktop` dosyası şart mı** | ✅ **Evet** (`Registry.Register` için) | ❌ Hayır | ❌ Hayır |
| **Oturum kapalıyken (GDM / kilit / logout)** | ❌ **Hayır** (`SHELL_ACTION_MODE_NORMAL`) | ⚠️ Kilit ekranı: `enable-in-lockscreen=true` ile **evet**; logout: hayır | ✅ **Evet** (TTY'de bile) |
| **Overview / sistem modal açıkken** | ❌ Hayır | ❌ Hayır (aynı grab yolu) | ✅ Evet |
| **Tam ekran oyunda** | ✅ Evet (normal mod) | ✅ Evet | ✅ Evet |
| **X11'e taşınırsa** | ✅ Çalışır | ✅ Çalışır | ✅ Çalışır |
| **KDE/Hyprland'e taşınırsa** | ⚠️ KDE'de var, wlroots'ta yok | ❌ GNOME'a özel | ✅ **Her yerde** |
| **`asusd` ile çakışır mı** | ❌ Hayır — asusd tuş okumuyor (§D.2) | ❌ Hayır | ❌ Hayır |
| **`rog-control-center` ile çakışır mı** | ⚠️ **Evet, potansiyel:** ikisi de `XF86Launch3` isterse mutter ikinciyi reddeder | ⚠️ Aynı | ❌ Hayır (evdev çoklu okuyucu) |
| **Tuş bağlanabilirliği** | `XF86Launch1..4` ✅; `XF86Fn_F5` ❌ pratik değil (§C.4) | aynı + **ham keycode `0x9c`/`0xd2`** kaçış kapısı | **her `KEY_*`**, hatta `MSC_SCAN` |
| **`0xAE` (Fn+F5) yakalanır mı** | ❌ hayır (evdev'e hiç çıkmıyor) | ❌ hayır | ❌ **hayır** — kernel yutuyor (§B.3) |
| **`0xC4/0xC5` (kbd ışık) yakalanır mı** | ❌ | ❌ | ❌ (kernel yutuyor, §B.4) |
| **Uzun basma (3 sn) ölçülebilir mi** | ✅ `Activated`+`Deactivated` | ❌ **Hayır** — sadece komut çalışır | ✅ `value=1`/`value=0` + zaman damgası |
| **Güvenlik yüzeyi** | En küçük (compositor aracılık ediyor) | En küçük | ⚠️ root süreç ham girdi okuyor; `EVIOCGRAB` yasak |
| **Sertleştirme çelişkisi** | yok | yok | 🔴 `PrivateDevices=true` kırar (§C.7) |
| **Kullanıcı kurulumu** | GUI'de tek anahtar + onay | terminal komutu / kurulum betiği | otomatik |

### E.2 Fn+F5 bu makinede bugün ne yapıyor — kesin cevap

**Ölçüm (2026-07-31 21:32):**
```
/sys/class/platform-profile/platform-profile-0/name    = asus-wmi
/sys/class/platform-profile/platform-profile-0/profile = performance
/sys/class/platform-profile/platform-profile-0/choices = quiet balanced performance

/sys/class/platform-profile/platform-profile-1/name    = SoC Power Slider
/sys/class/platform-profile/platform-profile-1/profile = performance
/sys/class/platform-profile/platform-profile-1/choices = low-power balanced performance

/sys/firmware/acpi/platform_profile         = performance     <-- "custom" DEGIL
/sys/firmware/acpi/platform_profile_choices = balanced performance
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 1
powerprofilesctl get                        = performance
```

**Adım adım simülasyon** (kod §B.3):

1. Fn+F5 → ITE klavye HID raporu `0x5A`, `data[1]=0xAE`.
2. `hid-asus`: `data[1] == ASUS_FAN_CTRL_KEY_CODE` → `asus_wmi_send_event(0xAE)`.
3. `asus_wmi_handle_event_code(0xAE)` → `code == NOTIFY_KBD_TTP` dalı.
   `fan_boost_mode_available` — bu makinede **yok** (`fan_boost_mode` sysfs düğümü yok).
   `throttle_thermal_policy_dev` — **var** (dmesg: *"Using throttle_thermal_policy for
   platform_profile support"*). → `platform_profile_cycle()` çağrılır.
4. `_aggregate_profiles`: iki sağlayıcı da `PERFORMANCE` → uyuşuyorlar →
   `profile = PLATFORM_PROFILE_PERFORMANCE (5)`.
5. **`profile == CUSTOM` kontrolü GEÇİLİR** → `-EINVAL` **dönmez.**
6. `_aggregate_choices`: `{QUIET,BALANCED,PERFORMANCE} ∩ {LOW_POWER,BALANCED,PERFORMANCE}`
   = `{BALANCED(3), PERFORMANCE(5)}`.
7. `clear_bit(MAX_POWER)`, `clear_bit(CUSTOM)` → değişiklik yok.
8. `find_next_bit_wrap(aggregate, LAST=8, profile+1=6)` → 6,7 boş → **başa sarar** →
   ilk set bit = **`BALANCED (3)`**.
9. `_store_and_notify` → her iki sağlayıcıya `balanced` yazılır, `sysfs_notify` atılır.
10. `hid-asus` `return -1` → **evdev'e hiçbir olay çıkmaz.**

**SONUÇ — `03-kernel-suruculer.md` §15 ÇIKARIM'ının hükmü:**

| İddia (03-kernel-suruculer.md) | Hüküm |
|---|---|
| *"Fn+F5 yalnız balanced ↔ performance arasında dönebilir; `quiet`'e asla uğramaz"* | ✅ **DOĞRULANDI** — adım 6/8 |
| *"`profile == CUSTOM` ise `return -EINVAL`, yani tuş hiç çalışmaz"* | ✅ Kod doğru |
| *"Şu an makine tam bu durumda (`platform_profile = custom`)"* | ❌ **ÇÜRÜTÜLDÜ** — 2026-07-31 21:32'de `performance` ölçüldü |
| §15 tablo satırı: *"`custom` olduğu sürece hiç çalışmıyor"* | ⚠️ **Koşullu.** Bugün çalışıyor. Ama iki sağlayıcı ayrıştığı **an** ölür. |
| *"`asus-nb-wmi` bu kodu input olayı olarak raporlamıyor, evdev'den yakalayamazsın"* | ✅ **DOĞRULANDI** — ve nedeni iki katmanlı: `hid-asus` `return -1` **+** `asus-wmi` `return` |

> **Yeni bulgu (03'te yok):** engelin **iki** katmanı var. `03-kernel-suruculer.md` yalnız
> `asus-wmi` tarafını görmüş. `hid-asus`'un `asus_raw_event()` içindeki
> `ASUS_FAN_CTRL_KEY_CODE` bloğu daha önce, HID katmanında kesiyor. Bu ayrım önemli:
> `asus_wmi` modülü olmasaydı (`-ENODEV`) olay **`KEY_PROG4` olarak evdev'e düşerdi.**

> **`gud` için kural:** Fn+F5'i yakalamaya çalışma. Bunun yerine
> `/sys/firmware/acpi/platform_profile` üzerinde `poll(POLLPRI)` tut
> (`03-kernel-suruculer.md` §9 kural 5 ile aynı) ve **"biri profili dışarıdan değiştirdi"**
> olayı olarak işle: kendi durumunu tazele, toast göster (§E.4), fan eğrisini yeniden
> etkinleştir (`03` §9 kural 3). **Kullanıcı açısından Fn+F5 böylece "çalışıyor" görünür.**
> Ek olarak: `throttle_thermal_policy` **ve** `platform-profile-N/profile` de izlenmeli;
> hangisinin `POLLPRI` verdiği modele göre değişir.

### E.3 G-Helper'ın "M4'e 3 sn bas → MUX kurtarma" kısayolunun Linux karşılığı

Windows orijinali (`01-g-helper.md` §9.5'ten, birebir):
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
Senaryo: **Ultimate/MUX modda dGPU sürücüsü yoksa ekran siyah.** Kör bir tuş kombinasyonu
MUX'u hibride döndürüp yeniden başlatıyor.

**Linux'ta bu senaryonun kritik özelliği: EKRAN YOK.** Yani:
- Portal (A) → ❌ **kullanılamaz.** Ekran yoksa GNOME oturumu ya hiç açılmamıştır ya da
  GDM'dedir; `SHELL_ACTION_MODE_NORMAL` sağlanmaz.
- GNOME custom-keybinding (B) → ❌ aynı sebeple kullanılamaz.
- **evdev okuyucu (C) → ✅ tek çalışan yol.** `gud` root'ta, systemd system servisi olarak,
  grafiksel oturumdan bağımsız çalışır. `multi-user.target`'ta bile.

**Uygulama taslağı (`gud`, `evdev` crate):**

```rust
// Kurtarma tetikleyicisi: Ctrl+Shift+Alt basiliyken ROG tusuna 3 sn basili tut.
// - ROG tusu: MSC_SCAN == 0x38  (KEY_* koduna GUVENME, §B.4)
// - Degistiriciler: ANA klavyeden (event4) KEY_LEFTCTRL/LEFTSHIFT/LEFTALT durumu
//   EVIOCGKEY ile ya da kendi durum makinenle izlenir.
//
// value semantigi:  1 = bas,  0 = birak,  2 = tekrar (autorepeat)
// DIKKAT: asus-nb-wmi sparse-keymap OTOMATIK BIRAKMA (autorelease=1) yapiyor,
//   yani WMI dugumunde bas/birak 1 ms icinde ard arda gelir -> SURE OLCULEMEZ.
//   Uzun basma icin ITE klavye dugumunu (event4) kullan; HID yolu gercek
//   bas/birak uretir.  [CIKARIM - fiziksel test §F.3]

const RECOVERY_HOLD: Duration = Duration::from_secs(3);

// 1) tetiklendiginde:
//    - gpu_mux_mode = 1 (hibrit) yaz
//      /sys/devices/platform/asus-nb-wmi/gpu_mux_mode
//      *** 05-gpu-modlari.md UYARISI: bu makinede gpu_mux_mode yazmasinin
//          firmware'de isleyicisi YOK ("yazma tuttu ama hicbir sey olmadi").
//          Once /sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode
//          uzerinden dene; asus-armoury'de "pending_reboot" mekanizmasi var. ***
//    - systemctl reboot
```

**🔴 Bu makineye özgü uyarı.** `OKU-BENI.md` ve `05-gpu-modlari.md`, `gpu_mux_mode`'un
**yazma işleyicisi olmadığını** ("firmware'de yazma işleyicisi yok") söylüyor. Yani
G-Helper'ın kurtarma eyleminin **tam karşılığı bu makinede çalışmayabilir.**
`/sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode` var [ÖLÇÜLDÜ] ve
`pending_reboot` de var — asus-armoury yolu denenmeli.
**BİLİNMİYOR:** asus-armoury `gpu_mux_mode` yazımı bu firmware'de tutuyor mu.

**Daha güvenli, aynı amaca hizmet eden alternatifler (öneri):**
1. **Boot-time kurtarma** — `gud`, açılışta `gpu_mux_mode == 0` (ayrık) **ve** nvidia sürücüsü
   yüklenmemiş/`/dev/nvidia*` yok ise, 30 sn sonra otomatik olarak hibride dönüp yeniden başlat.
   Kör tuş kombinasyonundan çok daha güvenilir, ekran gerektirmez.
2. **GRUB girdisi** — kalıcı bir "GU606AX kurtarma" menü girdisi:
   `systemd.unit=rescue.target` + `gu gpu hybrid` çalıştıran bir oneshot.
3. Tuş yolu yine de istenirse: **(C) evdev**, `multi-user.target` bağımlılığıyla.

### E.4 Görsel geri bildirim (toast/OSD) — kesin cevap

**`org.gnome.Shell.ShowOSD` SANA KAPALI.** `gnome-shell/js/ui/shellDBus.js`, birebir:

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
`DBusSenderChecker` (`js/misc/util.js`), birebir:
```js
    async _isSenderAllowed(sender) {
        await this._initializedPromise;
        return [...this._allowlistMap.values()].includes(sender);
    }
```
→ **yalnızca bu üç iyi-bilinen adın o anki sahibi** çağırabilir. `gud`, `gu`, GTK4 GUI: hayır.

Canlı doğrulama (arayüz var ama korumalı):
```
$ busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
.ShowOSD                method   a{sv}     -            -
.GrabAccelerator        method   suu       u            -
.GrabAccelerators       method   a(suu)    au           -
.UngrabAccelerator      method   u         b            -
.AcceleratorActivated   signal   ua{sv}    -            -
.ShellVersion           property s         "50.3"       emits-change
```

**Layer-shell de yok.** Ölçüm:
```
$ strings /usr/lib/libmutter-18.so* | grep -iE "zwlr_layer_shell|layer_shell|wlr_"
(cikti bos)
$ pacman -Q gtk4-layer-shell gtk-layer-shell
hata: 'gtk4-layer-shell' paketi bulunamadı
hata: 'gtk-layer-shell' paketi bulunamadı
```
→ mutter `wlr-layer-shell` uygulamıyor; **kendi OSD penceresini çizemezsin.**

**Geriye tek yol kalıyor: `org.freedesktop.Notifications` (libnotify).** Canlı [ÖLÇÜLDÜ]:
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

**`gud`/GUI için pratik reçete:**
```
Notify(app_name, replaces_id, app_icon, summary, body, actions, hints, expire_timeout)
  app_name       = "GU606AX"
  replaces_id    = onceki bildirimin id'si  <-- KRITIK: ust uste yigilmayi onler
  app_icon       = tema ikonu adi (ornek "power-profile-performance-symbolic")
  summary        = "Performans"
  body           = "Fise takili · 45 W"        (G-Helper'in "mod + guc kaynagi" deseni)
  hints          = { "urgency": <byte 0>,      // 0 = low, tray'i rahatsiz etmez
                     "transient": <bool true>, // bildirim listesine YIGILMAZ
                     "category": <"device"> }
  expire_timeout = 1500   // GNOME bunu tam onurlandirmaz; kisa/uzun ayrimi yapar
```
> `replaces_id` kullanmazsan Fn+F5'e üç kez basınca üç bildirim birikir.
> `transient` yeteneği `GetCapabilities`'te **listelenmiyor** ama GNOME Shell bu ipucunu
> destekliyor (bildirim listesine eklemez). **CIKARIM** — davranış testi gerekiyor.
> `notify-rust` crate (asusctl workspace'inde zaten var: `notify-rust = "^4.18.0"`)
> bu alanların hepsini sunuyor.

**Gerçek GNOME OSD'sini (ekran ortasındaki büyük gösterge) istiyorsan tek yol
GNOME Shell uzantısıdır** — uzantı gnome-shell sürecinin içinde çalıştığı için
`Main.osdWindowManager.showAll(icon, label, level, maxLevel)` doğrudan çağrılabilir,
`_senderChecker` devreye girmez. Bedeli §D.5'te.

**Öneri:** Faz 1–3'te `libnotify` + `replaces_id` + `transient`. OSD'yi "olursa güzel"
kategorisine koy; Faz 5'te isteğe bağlı bir GNOME uzantısı olarak değerlendir.

### E.5 ÖNERİ

**Faz 1 (bugün, sıfır kod): GNOME custom-keybinding + `gu` CLI.**
`gu` zaten CLI olacak. Kurulum betiği iki custom-keybinding yazsın:
`XF86Launch1` → `gu ui toggle`, `XF86Launch4` → `gu aura next`.
Anında çalışır, onay diyaloğu yok, bağımlılık yok. §F.1'de komutlar hazır.
**Kabul kriteri:** ROG tuşuna basınca `gu` çalışıyor.

**Faz 3 (GUI ile birlikte): portal istemcisi GUI'de.**
`ashpd 0.13` + `global_shortcuts`, asusctl'in `shortcuts.rs`'i referans.
GUI'ye `.desktop` dosyası ve `Registry.Register` çağrısı gerekir — zaten olacaklar.
**Varsayılan kapalı**, ayarlarda bir anahtar (asusctl aynen böyle yapıyor).
Bu, custom-keybinding'in yerini **almaz**, yanına gelir: kullanıcı hangisini isterse.
**Kabul kriteri:** GUI kapalıyken (tepsi/arka plan) ROG tuşu pencereyi açıyor.

**Faz 4+ (yalnız gerekirse): `gud` içinde evdev okuyucu.**
Üç somut tetikleyiciden **biri** gerçekleşirse ekle:
1. **Uzun basma gerekiyorsa** (MUX kurtarma, §E.3) — portal `Activated`/`Deactivated`
   ile de olur ama oturum kapalıyken çalışmaz.
2. **Oturum dışında tuş gerekiyorsa** (kurtarma, TTY, GDM).
3. **GNOME dışına taşınacaksa** (KDE/Hyprland kullanıcıları).
Aksi halde **ekleme** — root sürecin ham girdi okuması, §C.7'deki systemd sertleştirme
çelişkisi ve bakım maliyeti bedava değil.

**Mimari not — `00-STRATEJI.md` §6 faz planına eklenecek satırlar:**

| Faz | Eklenecek iş | Bağımlılık |
|---|---|---|
| **1** | `gu ui toggle`, `gu profile cycle`, `gu aura next` alt komutları + kurulum betiğinde 2 custom-keybinding | yok |
| **1** | `gud`: `/sys/firmware/acpi/platform_profile` **ve** `throttle_thermal_policy` üzerinde `poll(POLLPRI)` → "dışarıdan değişti" olayı → D-Bus sinyali | yok |
| **2** | `gu-core`: `notify-rust` ile toast (`replaces_id` + `transient`) | `notify-rust` |
| **3** | GUI: `ashpd` portal istemcisi, `XF86Launch1` + `XF86Launch3` yedekli, varsayılan **kapalı** | `ashpd 0.13`, `.desktop` |
| **3** | GUI `.desktop` dosyası (`Registry.Register` için **zorunlu**) | — |
| **4?** | `gud`: `evdev` crate okuyucu, `MSC_SCAN` öncelikli, **asla `EVIOCGRAB` yok** | `evdev 0.13`, `udev` |
| **4?** | `gud.service`: `PrivateDevices=false` + `DevicePolicy=closed` + `DeviceAllow=char-input r` | 🔴 `06-rust-yigin.md` düzeltmesi |
| **5?** | GNOME Shell uzantısı (gerçek OSD + oturum içi grab) | — |

**`gu-core` sözleşmesine eklenecek dört kural:**

1. **Tuşu asla tek bir `KEY_*` koduyla tanıma.** Aynı firmware kodu WMI ve HID yollarında
   farklı `KEY_*`'e gidiyor (§B.4 tablosu). Ya `MSC_SCAN` kullan, ya iki kodu da dinle.
2. **Portal tetikleyicisi olarak `XF86Launch1` VE `XF86Launch3`'ü birden bağla.**
   ROG tuşunun hangi yoldan geldiği bu makinede fiziksel testle belirlenmedi (§F.3);
   ikisini de bağlamak riski sıfırlar. Ek maliyet: bir `NewShortcut` daha.
3. **Fn+F5 ve Fn+F2/F3 yakalanamaz — sonucu izle, tuşu değil.**
   `platform_profile` / `asus::kbd_backlight/brightness` üzerinde `poll(POLLPRI)`.
4. **`EVIOCGRAB` yasak.** Grab yapan bir süreç çökerse kullanıcı klavyesiz kalır.
   Kod incelemesinde bu bir "hayır" kriteri olsun.

---

## F. Kullanıcının çalıştıracağı komutlar

### F.1 Beş dakikalık tablo tamamlama

`evtest` ve `wev` **kurulu DEĞİL** [ÖLÇÜLDÜ]. `xkbcli` ve `showkey` **kurulu**.

```bash
# --- 0) Arac kurulumu (secmeli) -------------------------------------------
sudo pacman -S evtest              # klasik, /dev/input/eventN'i cozumler (root gerekir)
sudo pacman -S wev                 # Wayland tarafi: compositor'a ULASAN keysym'i gosterir
sudo pacman -S libinput            # "libinput debug-events" (root gerekir)
# Alternatif, HICBIR SEY KURMADAN:
#   python3 ile ham okuma (asagida F.1.3) - yalniz root
#   xkbcli interactive-wayland      - ZATEN KURULU, compositor tarafi icin en iyisi

# --- 1) Cihaz envanteri (root gerekmez) -----------------------------------
cat /proc/bus/input/devices
ls -l /dev/input/by-path/ /dev/input/by-id/
udevadm info -q all -n /dev/input/event11    # Asus WMI hotkeys
udevadm info -q all -n /dev/input/event4     # ITE klavye

# --- 2) Compositor'a NE ULASIYOR (root GEREKMEZ, en degerli test) ---------
xkbcli interactive-wayland
#   Ekrana su bicimde basar:  keysym [ XF86Launch1 ], keycode 156
#   Simdi sirayla bas:  ROG tusu | Fn+F4 | Fn+F5 | Fn+F2 | Fn+F3 | Fn+Esc | Fn+F10
#   HICBIR SEY yazmayan tus = compositor'a ULASMIYOR (kernel yutmus demektir)
#   Cikis: Esc  (ya da Ctrl+C)

# --- 3) Kernel'e NE GELIYOR + MSC_SCAN (root GEREKIR) ---------------------
sudo evtest /dev/input/event11        # WMI dugumu
sudo evtest /dev/input/event4         # ITE klavye
#   Ilgilendigin satirlar:
#     Event: ... type 4 (EV_MSC), code 4 (MSC_SCAN), value 38      <-- FIRMWARE KODU
#     Event: ... type 1 (EV_KEY), code 148 (KEY_PROG1), value 1
#   evtest yoksa, hicbir sey kurmadan (yalniz KEY olaylari, MSC_SCAN dahil):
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

# --- 4) Kernel eslenmemis kod uyarilari -----------------------------------
sudo dmesg -w | grep -i "unknown key\|unmapped\|asus"
#   Ayri bir terminalde acik birak, sonra tuslara bas.
#   "asus_wmi: Unknown key code 0xNN"  -> eslenmemis WMI kodu
#   "asus 0003:0B05:19B6.0001: Unmapped Asus vendor usagepage code 0xNN" -> eslenmemis HID usage

# --- 5) Portal ve GNOME durumu (root gerekmez) ----------------------------
busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop \
       org.freedesktop.portal.GlobalShortcuts
gsettings get org.gnome.settings-daemon.plugins.media-keys custom-keybindings
gsettings get org.gnome.settings-daemon.global-shortcuts applications
xkbcli compile-keymap --layout tr | grep -E "XF86Launch|XF86Fn_"

# --- 6) Fn+F5 gercekten profil dondurüyor mu (fiziksel test) --------------
#   Terminal 1:
watch -n0.3 'echo -n "toplu: "; cat /sys/firmware/acpi/platform_profile; \
             echo -n "asus : "; cat /sys/class/platform-profile/platform-profile-0/profile; \
             echo -n "soc  : "; cat /sys/class/platform-profile/platform-profile-1/profile; \
             echo -n "ttp  : "; cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy'
#   Terminal 2 / klavye: Fn+F5'e bas.
#   BEKLENEN: performance -> balanced -> performance -> ...  (quiet HIC GELMEZ)
#   HICBIR SEY DEGISMEZSE: ya kod 0xAE degil (0xB0 olabilir!), ya da HID yolu kesilmiyor.
```

### F.2 Kurcalamadan yapılabilecek iki ek deney

```bash
# --- A) GNOME custom-keybinding ile ROG tusunu baglama (GERI ALINABILIR) --
#   Once mevcut durumu yedekle:
gsettings get org.gnome.settings-daemon.plugins.media-keys custom-keybindings

K=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/gu-rog/
gsettings set org.gnome.settings-daemon.plugins.media-keys custom-keybindings "['$K']"
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K name    'GU: ROG tusu'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K command \
    'notify-send -u low -h string:x-canonical-private-synchronous:gu "GU606AX" "ROG tusu calisti"'
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Launch1'
#   ROG tusuna bas. Bildirim gelmezse ikinci adayi dene:
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Launch3'
#   O da olmazsa HAM KEYCODE kacis kapisini dene (mutter destekliyor, §C.4):
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding '0x9c'   # KEY_PROG1
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding '0xd2'   # KEY_PROG3
#   Ve XF86Fn_F5 GERCEKTEN baglanabiliyor mu (mutter xkb_keysym_from_name kullaniyor):
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:$K binding 'XF86Fn_F5'
#   Her denemede gsd log'unu izle:
journalctl --user -f -t gsd-media-keys
#     "Failed to grab accelerator for keybinding custom0" -> mutter reddetti

#   GERI ALMA:
gsettings reset org.gnome.settings-daemon.plugins.media-keys custom-keybindings
dconf reset -f /org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/gu-rog/

# --- B) Aura firmware M-key remap destegi var mi (SALT OKUNUR PROBE) ------
#   g-helper-linux'un MKeyControl'u (§D.3):
#     probe = SetFeature [0x5D, 0x9F, 0x02, 0x00] -> GetFeature
#   YAZMA ICERIR (SetFeature). Bu arastirmada CALISTIRILMADI.
#   Kullanici denemek isterse, ONCE 04-aura-hid-protokol.md'yi oku; yanlis paket
#   klavyeyi gecici olarak sagir birakabilir. /dev/hidraw3, root gerekir.
```

### F.3 **Ancak fiziksel tuşa basılarak cevaplanabilecek sorular**

Bu belge kaynak kodundan çok şey çıkardı ama aşağıdakiler **kesinlikle** tuş basımı gerektirir.
Sırayla en değerliden:

| # | Soru | Nasıl ölçülür | Neden kritik |
|---|---|---|---|
| **1** | **ROG tuşu hangi cihazdan, hangi kodla geliyor?** WMI (`event11`, `KEY_PROG3`) mi, HID (`event4`, `KEY_PROG1`) mi, **ikisi birden** mi? | F.1 adım 3 + adım 2 | Portal tetikleyicisini (`XF86Launch1` vs `XF86Launch3`) belirler. Şu an **ikisini birden bağlamak** öneriliyor çünkü bilinmiyor. |
| **2** | **`0xB0` fiziksel bir tuş mu, yoksa uyanma bildirimi mi?** | `sudo dmesg -w \| grep -i unknown` açık bırak; **hiçbir tuşa basmadan** 5 dk bekle → tekrar geliyorsa bildirim. Sonra tüm tuşlara tek tek bas → biri 0xB0 üretiyorsa tuş. Ayrıca suspend/resume yap. | Eşlenmemiş bir tuş varsa `hwdb` ile kurtarılabilir (§B.5) ve `gud` için ikinci bir kısayol olur. |
| **3** | **Fn+F5 gerçekten `performance ↔ balanced` döndürüyor mu?** | F.1 adım 6 | §E.2 simülasyonunu doğrular/çürütür. Değişmiyorsa Fn+F5'in kodu 0xAE değil. |
| **4** | **Fn+F2/F3 compositor'a hiç ulaşmıyor mu?** | `xkbcli interactive-wayland` açıkken bas — hiçbir şey yazmamalı; ama `/sys/class/leds/asus::kbd_backlight/brightness` değişmeli | §B.4'teki "kernel yutuyor" iddiasını doğrular. asusctl #763'ün gerçek sebebini kesinleştirir. |
| **5** | **Fn+F4 (Aura) tuşu var mı ve hangi kodu üretiyor?** (`0xB3` → WMI `KEY_PROG4` / HID `KEY_PROG3`) | F.1 adım 3 | İkinci kısayol adayı. GU606AX'in fiziksel tuş dizilimi belgelerde **hiç yok**. |
| **6** | **Portal kısayolu tam ekran oyunda çalışıyor mu?** | F.2-A ile bağla, bir oyunu tam ekran aç, bas | §C.4 `SHELL_ACTION_MODE_NORMAL` yorumunu doğrular. G-Helper paritesi için şart. |
| **7** | **Portal onay diyaloğu neye benziyor, ham keycode (`0x9c`) tetikleyicisini nasıl gösteriyor?** | Faz 3'te portal istemcisi yazılınca | Kullanıcı deneyimi kararı: ham keycode kullanılabilir mi. |
| **8** | **ROG tuşunda uzun basma ölçülebiliyor mu?** (WMI düğümü `autorelease=1` yapıyor, HID düğümü gerçek bas/bırak vermeli) | `sudo evtest /dev/input/event4` ile ROG tuşunu 3 sn basılı tut → `value=1` ... `value=0` arası süreye bak | MUX kurtarma kısayolunun (§E.3) uygulanabilirliği. |
| **9** | **`XF86Fn_F5` custom-keybinding olarak gerçekten grab ediliyor mu?** | F.2-A son satır + `journalctl --user -f -t gsd-media-keys` | mutter/GDK ayrışmasının (§C.4) pratik sonucunu kesinleştirir. Tuş zaten gelmese de mekanizma bilgisi kıymetli. |
| **10** | **`gpu_mux_mode` asus-armoury üzerinden yazılıyor mu?** | (tuş gerektirmez ama root gerektirir) `echo 1 \| sudo tee /sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode/current_value` sonra `pending_reboot` oku | §E.3 kurtarma kısayolunun gerçekten bir şey yapıp yapmayacağı. |

**Bu araştırmada yapılmayanlar (güvenlik sınırı gereği):** hiçbir cihaz `EVIOCGRAB` ile
yakalanmadı, `hwdb`/`udev` dosyaları değiştirilmedi, paket kurulmadı, `sudo` ile hiçbir yere
yazılmadı, `gsettings` ile hiçbir ayar değiştirilmedi, `ShowOSD`/`Notify` çağrılmadı.
Tüm ölçümler salt okunur.

---

## Kaynaklar — §C, §D, §E

**Portal / spesifikasyon**
- <https://raw.githubusercontent.com/flatpak/xdg-desktop-portal/main/data/org.freedesktop.portal.GlobalShortcuts.xml> (11150 B, 2026-07-31)
- <https://specifications.freedesktop.org/shortcuts/latest/> — XDG shortcuts spec (tetikleyici dilbilgisi)
- <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.host.portal.Registry.html> — `Register()` kuralları
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/raw/main/src/globalshortcuts.c> (38644 B)
- <https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/work_items/47> — "Implement global shortcuts (#47)"
- <https://release.gnome.org/48/developers/> — GNOME 48 global shortcuts duyurusu
- <https://github.com/aaddrick/claude-desktop-debian/blob/main/docs/learnings/wayland-global-shortcuts-portal.md> — `Registry.Register` + `.desktop` gereksinimi, GNOME/KDE farkları
- <https://github.com/electron/electron/issues/51875> — "globalShortcut on Wayland never calls the host `Registry.Register` portal handshake, so `register()` fails on xdg-desktop-portal ≥ 1.20 (GNOME 50)"

**GNOME / mutter**
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/src/shell-action-modes.h>
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/shellDBus.js> — `ShowOSD` + `DBusSenderChecker` allow-list
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/misc/util.js> — `DBusSenderChecker._isSenderAllowed`
- <https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/osdWindow.js> — `HIDE_TIMEOUT = 1500`
- <https://gitlab.gnome.org/GNOME/mutter/-/raw/main/src/core/meta-accel-parse.c> (12102 B) — `is_keycode`, `xkb_keysym_from_name`, XF86 öneki geri dönüşü

**asusctl**
- <https://github.com/opengamingcollective/asusctl> — **yeni ana depo** (etiketler 6.3.10, 6.3.11)
- `rog-control-center/src/shortcuts.rs` (576 satır) — portal referans uygulaması
- `CHANGELOG.md` 6.3.10: *"Add support for XDG shortcuts: Thanks @voidvore"*
- <https://gitlab.com/asus-linux/asusctl> — **arşiv**, HEAD 6.3.8, commit `321b111` migrasyon notu
- <https://gitlab.com/asus-linux/asusctl/-/issues/763> — XF86KbdBrightnessUp/Down regresyonu (6.3.7), commit `9cbf643b`

**Rakipler**
- <https://github.com/utajum/g-helper-linux> — `src/Platform/Linux/Asus/LinuxAsusWmi.cs`, `src/Input/MKeyControl.cs`, `src/Input/FnLockRemapper.cs`, `install/90-ghelper.rules`
- <https://github.com/Traciges/Ayuz> — `src/services/fan_hotkey.rs`, `src/services/evdev_runner.rs`, `Cargo.toml`
- <https://github.com/asus-linux-drivers/asus-wmi-hotkeys-driver> — evdev "middle-man" daemon (README 404, incelenemedi)
- <https://github.com/mechakotik/rog-daemon> — incelenmedi
- <https://issues.chromium.org/issues/404298968> — "GlobalShortcutsPortal feature is misbehaving on Gnome 48" (**içerik alınamadı**, giriş duvarı)

**Yerel ölçüm araçları/dosyaları**
- `/proc/bus/input/devices`, `udevadm info`, `getfacl`, `busctl --user`, `gsettings`
- `xkbcli compile-keymap --layout tr` (libxkbcommon), `/usr/share/X11/xkb/{keycodes/evdev,symbols/inet}`
- `/usr/include/X11/XF86keysym.h`, `/usr/include/linux/input-event-codes.h`
- `strings` üzerinde: `/usr/bin/asusd`, `/usr/bin/asusctl`, `/usr/bin/asusd-user`, `/usr/bin/supergfxd`, `/usr/lib/gsd-media-keys`, `/usr/lib/xdg-desktop-portal`, `/usr/lib/libmutter-18.so`
- `/usr/lib/systemd/system/asusd.service`, `/usr/lib/udev/rules.d/99-asusd.rules`

---

## Ek: bu belgenin külliyattaki diğer belgelere getirdiği düzeltmeler

| Belge | Satır/bölüm | Düzeltme |
|---|---|---|
| `03-kernel-suruculer.md` | §15 tablo satırı | "Fn+F5 `custom` olduğu sürece hiç çalışmıyor" → **koşullu**; 2026-07-31'de `platform_profile = performance`, tuş `performance↔balanced` döndürüyor olmalı |
| `03-kernel-suruculer.md` | §1 sonuç, §10 açık soru 1 | Engel **iki katmanlı**: `hid-asus` `asus_raw_event()` **+** `asus-wmi` `handle_event_code()`. 03 yalnız ikincisini görmüş |
| `02-asusctl-rog.md` | genel | asusctl **GitHub/OpenGamingCollective'e taşındı**; GitLab deposu arşiv (HEAD 6.3.8) |
| `02-asusctl-rog.md` | §3.10 changelog | 6.3.10 "XDG kısayollar" = `rog-control-center/src/shortcuts.rs`, **yalnız GUI**, `PREFERRED_TRIGGER = "XF86Launch3"`, varsayılan **kapalı** |
| `06-rust-yigin.md` | systemd sertleştirme bölümü | 🔴 `PrivateDevices=true` evdev okuyucuyu **sessizce** öldürür. `DevicePolicy=closed` + `DeviceAllow=char-input r` deseni eklenmeli |
| `00-STRATEJI.md` | §6 faz planı | Tuş işleri hiçbir fazda yok → §E.5 tablosu eklenmeli |
| `01-g-helper.md` | §9.5 M4 kurtarma | Linux karşılığı **portal ile yapılamaz** (ekran yokken oturum yok); evdev ya da boot-time otomatik kurtarma |
| `04-aura-hid-protokol.md` | genel | 🟢 `0x9F` alt-komutu = **M-tuşu firmware yeniden eşleme**. Külliyatta yok, araştırılmalı (§D.3) |
| `05-gpu-modlari.md` | MUX yazma | `gpu_mux_mode` platform düğümü yazma işleyicisi yok → kurtarma için `asus-armoury` + `pending_reboot` yolu denenmeli |
| `01-donanim-gercekleri.md` | genel | ITE klavye `by-id` bağlantısı `-event-kbd` **değil** `-event-mouse`; indeks yerine ad/yetenek ile keşif |
