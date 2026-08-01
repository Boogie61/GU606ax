# 13 — Çapraz masaüstü: tepsi ikonu, bildirim, OSD (GNOME + KDE Plasma 6)

**Tarih:** 2026-07-31
**Makine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME Shell 50.3 / Wayland
**Uyarı:** Bu makinede **KDE Plasma kurulu değil.** `[ÖLÇÜM]` etiketi yalnızca
GNOME tarafı için kullanılabilir. KDE ile ilgili her iddia **kaynak kodu, D-Bus
XML'i veya yapılandırma dosyası okumasına** dayanıyor ve `[KAYNAK]` ile
işaretli. Ölçülmemiş çıkarımlar `CIKARIM` ile işaretli.

---

## Özet

**Bir cümlede:** OSD tarafında iki masaüstü **taban tabana zıt** — GNOME'un
`ShowOSD`'si sana kapalı (ölçüldü: `Access denied`), KDE'nin `org.kde.osdService`'i
**hiçbir yetkilendirme kontrolü olmadan herkese açık** ve hatta hazır bir
`powerProfileChanged` metodu var; tepsi tarafında ise KDE'de SNI **çekirdek
altyapının parçası** (kded6 modülü, her zaman açık), GNOME'da ise **yalnız
üçüncü parti bir uzantıyla** çalışıyor — ama o uzantı Arch'ın **resmî `extra`
deposunda** ve aktif bakımda.

| Konu | GNOME 50 | KDE Plasma 6 | Kazanan |
|---|---|---|---|
| **OSD** (ekran ortası gösterge) | `org.gnome.Shell.ShowOSD` → **`Access denied`** (üç isimlik allow-list) `[ÖLÇÜM]` | `org.kde.osdService.showText(ss)` → **korumasız**, `ExportAllSlots` `[KAYNAK]` | **KDE, ezici farkla** |
| **Güç profili OSD'si** | yok (yalnız gsd-media-keys kendi için) | `powerProfileChanged(s)` — hazır ikon+metin `[KAYNAK]` | **KDE** |
| **Tepsi (SNI)** | Shell'de yok; `appindicatorsupport` uzantısı gerekli `[ÖLÇÜM]` | `kded6` modülü, `X-KDE-Kded-autoload: true` `[KAYNAK]` | **KDE** |
| **Bildirim** | `org.freedesktop.Notifications` var, `expire_timeout` **yok sayılıyor** (sabit 4000 ms) `[ÖLÇÜM+KAYNAK]` | var, `expire_timeout` **onurlandırılıyor**; 1 sn'de aynı bildirim → **hata** `[KAYNAK]` | berabere, tuzaklar farklı |
| **Rahatsız Etme (DND) atlatma** | yalnız `urgency=critical` | `x-kde-user-action-feedback=true` → filtreyi **atlar** `[KAYNAK]` | **KDE** |

**Karar önerisi (§6'da gerekçesiyle):**

1. **Tepsi ikonu GERİ GELSİN** — ama **isteğe bağlı**, varsayılan **kapalı**,
   `gud` içinden **`ksni` 0.3.6** ile. GNOME'da uzantı yoksa `ksni` zaten
   `Error::Watcher`/`WontShow` döndürüyor; sessizce vazgeç, GUI çalışmaya devam
   etsin. r2 §4 Ç6 kararı **"tepsi ikonu YOK" → "tepsi ikonu OPSIYONEL"** olarak
   değişmeli, "birincil arayüz değil" kısıtı korunmalı.
2. **GNOME'da uzantı kurdurmak KABUL EDİLEBİLİR** — ama yalnız `pacman -S
   gnome-shell-extension-appindicator` (resmî `extra` deposu, sürüm `1:64-1`)
   olarak, extensions.gnome.org'a yönlendirme olarak değil. Yine de **zorunlu
   olmamalı**.
3. **Geri bildirim stratejisi tek koddan iki yol:**
   `Feedback` soyutlaması → KDE'de `osdService.showText` (+ profil değişiminde
   `powerProfileChanged`), GNOME'da `Notifications.Notify` (`replaces_id` +
   `transient`). Ortak kod tek, arka uç iki.
4. **`x-kde-user-action-feedback` hint'ini her zaman gönder.** GNOME yok sayıyor,
   KDE'de bildirim geçmişe girmiyor ve DND'yi atlıyor. Bedava kazanç.

---

## 1. StatusNotifierItem (SNI)

### 1.1 Spesifikasyon — ham arayüz XML'i

**Kaynak:** `KDE/kstatusnotifieritem` (KF6), `src/org.kde.StatusNotifierItem.xml`
— tüm SNI uygulamalarının (KDE, appindicator uzantısı, `ksni`) referans aldığı
dosya. `[KAYNAK 2026-07-31]`

```xml
<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.StatusNotifierItem">

    <property name="Category" type="s" access="read"/>
    <property name="Id" type="s" access="read"/>
    <property name="Title" type="s" access="read"/>
    <property name="Status" type="s" access="read"/>
    <property name="WindowId" type="i" access="read"/>

    <!-- An additional path to add to the theme search path to find the icons specified above. -->
    <property name="IconThemePath" type="s" access="read"/>
    <property name="Menu" type="o" access="read"/>
    <property name="ItemIsMenu" type="b" access="read"/>

    <!-- main icon -->
    <!-- names are preferred over pixmaps -->
    <property name="IconName" type="s" access="read"/>

    <!--struct containing width, height and image data-->
    <property name="IconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <property name="OverlayIconName" type="s" access="read"/>

    <property name="OverlayIconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <!-- Requesting attention icon -->
    <property name="AttentionIconName" type="s" access="read"/>

    <!--same definition as image-->
    <property name="AttentionIconPixmap" type="a(iiay)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusImageVector"/>
    </property>

    <property name="AttentionMovieName" type="s" access="read"/>

    <!-- tooltip data -->
    <!--(iiay) is an image-->
    <property name="ToolTip" type="(sa(iiay)ss)" access="read">
      <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusToolTipStruct"/>
    </property>

    <method name="ProvideXdgActivationToken">
        <arg name="token" type="s" direction="in"/>
    </method>

    <!-- interaction: the systemtray wants the application to do something -->
    <method name="ContextMenu">
        <!-- we're passing the coordinates of the icon, so the app knows where to put the popup window -->
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="Activate">
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="SecondaryActivate">
        <arg name="x" type="i" direction="in"/>
        <arg name="y" type="i" direction="in"/>
    </method>

    <method name="Scroll">
      <arg name="delta" type="i" direction="in"/>
      <arg name="orientation" type="s" direction="in"/>
    </method>

    <!-- Signals: the client wants to change something in the status-->
    <signal name="NewTitle"></signal>
    <signal name="NewIcon"></signal>
    <signal name="NewAttentionIcon"></signal>
    <signal name="NewOverlayIcon"></signal>
    <signal name="NewMenu"></signal>
    <signal name="NewToolTip"></signal>
    <signal name="NewStatus">
      <arg name="status" type="s"/>
    </signal>

  </interface>
</node>
```

`org.kde.StatusNotifierWatcher` (aynı depo, `src/org.kde.StatusNotifierWatcher.xml`):

```xml
<node>
  <interface name="org.kde.StatusNotifierWatcher">
    <method name="RegisterStatusNotifierItem">
       <arg name="service" type="s" direction="in"/>
    </method>
    <method name="RegisterStatusNotifierHost">
       <arg name="service" type="s" direction="in"/>
    </method>
    <property name="RegisteredStatusNotifierItems" type="as" access="read">
       <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QStringList"/>
    </property>
    <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
    <property name="ProtocolVersion" type="i" access="read"/>
    <signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
    <signal name="StatusNotifierItemUnregistered"><arg type="s"/></signal>
    <signal name="StatusNotifierHostRegistered"></signal>
    <signal name="StatusNotifierHostUnregistered"></signal>
  </interface>
</node>
```

**`Status` değerleri:** `Passive` · `Active` · `NeedsAttention`.
**`Category` değerleri:** `ApplicationStatus` · `Communications` ·
`SystemServices` · `Hardware`.
GU606AX kontrol uygulaması için doğru kategori **`Hardware`** (donanım durumu ve
kontrolü — `ksni` doc'undaki tanım birebir uyuyor).

### 1.2 KDE tarafı — SNI çekirdek altyapının parçası

`[KAYNAK]` `plasma-workspace/statusnotifierwatcher/statusnotifierwatcher.json`:

```json
{
    "KPlugin": { "Name": "Status Notifier Manager", ... },
    "X-KDE-DBus-ServiceName": "org.kde.StatusNotifierWatcher",
    "X-KDE-Kded-autoload": true,
    "X-KDE-Kded-load-on-demand": false,
    "X-KDE-Kded-phase": 1
}
```

Bu **kritik**: watcher `plasmashell` değil **`kded6`** tarafından, oturumun
**1. fazında**, **on-demand olmadan (yani her zaman)** yükleniyor. Sonuç:

- KDE'de SNI'yi kapatmak diye bir şey **yok**. Kullanıcı System Tray
  plasmoidini panelden silse bile watcher ayakta kalır.
- `gud` plasmashell'den **önce** başlasa bile watcher hazırdır.

`statusnotifierwatcher.cpp` (birebir, ilgili kısımlar):

```cpp
StatusNotifierWatcher::StatusNotifierWatcher(QObject *parent, const QList<QVariant> &)
    : KDEDModule(parent)
{
    setModuleName(QStringLiteral("StatusNotifierWatcher"));
    new StatusNotifierWatcherAdaptor(this);
    QDBusConnection dbus = QDBusConnection::sessionBus();
    dbus.registerObject(QStringLiteral("/StatusNotifierWatcher"), this);
    ...
}

void StatusNotifierWatcher::RegisterStatusNotifierItem(const QString &serviceOrPath)
{
    QString service;
    QString path;
    if (serviceOrPath.startsWith(QLatin1Char('/'))) {
        service = message().service();
        path = serviceOrPath;
    } else {
        service = serviceOrPath;
        path = QStringLiteral("/StatusNotifierItem");
    }
    QString notifierItemId = service + path;
    ...
}

bool StatusNotifierWatcher::IsStatusNotifierHostRegistered() const
{
    return true;      // <-- her zaman true, sabit
}

int StatusNotifierWatcher::ProtocolVersion() const
{
    return 0;
}
```

İki tescil sözleşmesinin **ikisi de** destekleniyor: KDE geleneği (servis adı
gönder, yol `/StatusNotifierItem` varsayılır) ve freedesktop/libappindicator
geleneği (yol gönder, servis mesajın göndericisinden alınır). `ksni` servis adı
gönderiyor — sorun yok.

**Görünürlük varsayılanı** `[KAYNAK]` `applets/systemtray/main.xml` +
`systemtraymodel.cpp`:

```xml
<entry name="showAllItems" type="bool"><default>false</default></entry>
<entry name="shownItems"  type="StringList"><default></default></entry>
<entry name="hiddenItems" type="StringList"><default></default></entry>
```

```cpp
Plasma::Types::ItemStatus BaseModel::calculateEffectiveStatus(bool canRender, Plasma::Types::ItemStatus status, QString itemId) const
{
    if (!canRender) return Plasma::Types::ItemStatus::HiddenStatus;

    bool forcedShown  = m_showAllItems || m_shownItems.contains(itemId);
    bool forcedHidden = m_hiddenItems.contains(itemId);
    bool isDisabledSni = m_settings->isDisabledStatusNotifier(itemId);

    if (!forcedShown && (status == Plasma::Types::ItemStatus::HiddenStatus || isDisabledSni)) {
        return Plasma::Types::ItemStatus::HiddenStatus;
    } else if (forcedShown || (!forcedHidden && status != Plasma::Types::ItemStatus::PassiveStatus)) {
        return Plasma::Types::ItemStatus::ActiveStatus;
    } else {
        return Plasma::Types::ItemStatus::PassiveStatus;
    }
}
```

→ **`Status = Active` verirsen ikon panelde doğrudan görünür.**
`Passive` verirsen "^" açılır kutusuna düşer. Bizim için `Active` doğru.

**Tıklama davranışı** `[KAYNAK]` `applets/systemtray/qml/StatusNotifierItem.qml`:

```qml
onActivated: pos => {
    if (model.ItemIsMenu) {
        Plasmoid.openContextMenu(model.DataEngineSource, pos, taskIcon);
        return;
    }
    Plasmoid.activate(model.DataEngineSource, pos, taskIcon)
}

onContextMenu: mouse => { ... Plasmoid.openContextMenu(...) }

onClicked: mouse => {
    const pos = Plasmoid.popupPosition(taskIcon, mouse.x, mouse.y);
    switch (mouse.button) {
    ...
        Plasmoid.secondaryActivate(model.DataEngineSource, pos)
        break;
    }
}

onWheel: wheel => {
    //don't send activateVertScroll with a delta of 0, some clients seem to break (kmix)
    if (wheel.angleDelta.y !== 0) {
        Plasmoid.scroll(model.DataEngineSource, wheel.angleDelta.y, "vertical")
    }
    if (wheel.angleDelta.x !== 0) {
        Plasmoid.scroll(model.DataEngineSource, wheel.angleDelta.x, "horizontal")
    }
}
```

KDE `ItemIsMenu`'yu **onurlandırıyor**, tekerlek yönü **`"vertical"`/`"horizontal"`
küçük harf** gönderiyor.

### 1.3 GNOME tarafı — Shell'de yok, uzantıyla var

**GNOME Shell'in kendisinde SNI/AppIndicator desteği YOK.** Resmî
`status-icons@gnome-shell-extensions.gcampax.github.com` uzantısı **XEmbed**
(eski X11 tepsisi) köprüsüdür, SNI değil. `[KAYNAK]`
`gnome-shell-extensions/extensions/status-icons/extension.js`:

```js
const STANDARD_TRAY_ICON_IMPLEMENTATIONS = [
    'bluetooth-applet', 'gnome-sound-applet', 'nm-applet',
    'gnome-power-manager', 'keyboard', 'a11y-keyboard',
    'kbd-scrolllock', 'kbd-numlock', 'kbd-capslock', 'ibus-ui-gtk',
];

export default class SysTray {
    _onTrayIconAdded(o, icon) {
        const wmClass = icon.wm_class ? icon.wm_class.toLowerCase() : '';
        ...
```

`icon.wm_class` ve `Shell.TrayManager`'ın `tray-icon-added` sinyali → **XEmbed**.
Wayland'de XEmbed teknik olarak yok. Bu uzantı bizim işimize **yaramaz**.

**Çalışan tek yol:** `appindicatorsupport@rgcjonas.gmail.com`
(`ubuntu/gnome-shell-extension-appindicator`).

`[ÖLÇÜM 2026-07-31]` bu makinede:

```
$ gnome-shell --version
GNOME Shell 50.3

$ gsettings get org.gnome.shell enabled-extensions
['dash-to-dock@micxgx.gmail.com', 'blur-my-shell@aunetx',
 'batt-watt-power-monitor@DarkPhilosophy', 'ding@rastersoft.com',
 'appindicatorsupport@rgcjonas.gmail.com']

$ cat ~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/metadata.json
{
  "_generated": "Generated by SweetTooth, do not edit",
  "description": "Adds AppIndicator, KStatusNotifierItem and legacy Tray icons support to the Shell",
  "gettext-domain": "AppIndicatorExtension",
  "name": "AppIndicator and KStatusNotifierItem Support",
  "settings-schema": "org.gnome.shell.extensions.appindicator",
  "shell-version": ["45","46","47","48","49","50"],
  "uuid": "appindicatorsupport@rgcjonas.gmail.com",
  "version": 64
}

$ busctl --user introspect org.kde.StatusNotifierWatcher /StatusNotifierWatcher
NAME                                TYPE      SIGNATURE RESULT/VALUE                                                FLAGS
org.kde.StatusNotifierWatcher       interface -         -                                                           -
.RegisterStatusNotifierHost         method    s         -                                                           -
.RegisterStatusNotifierItem         method    s         -                                                           -
.IsStatusNotifierHostRegistered     property  b         true                                                        emits-change
.ProtocolVersion                    property  i         0                                                           emits-change
.RegisteredStatusNotifierItems      property  as        2 ":1.166@/StatusNotifierItem" ":1.193@/StatusNotifierItem" emits-change
.StatusNotifierHostRegistered       signal    -         -                                                           -
.StatusNotifierHostUnregistered     signal    -         -                                                           -
.StatusNotifierItemRegistered       signal    s         -                                                           -
.StatusNotifierItemUnregistered     signal    s         -                                                           -

$ busctl --user list | grep StatusNotifier
org.kde.StatusNotifierWatcher   51278  gnome-shell  boogie  :1.117  user@1000.service
```

→ **SNI bu oturumda çalışıyor**, watcher'ı `gnome-shell` (uzantı) sahipleniyor,
şu an iki SNI öğesi kayıtlı. Not: GNOME uzantısı `RegisteredStatusNotifierItems`
listesini **`servis@yol`** biçiminde döndürüyor, KDE ise **`servis+yol`** (arada
`@` yok). Bu yalnız *host* yazacaklar için önemli; biz *item* tarafındayız,
etkilemiyor.

**Bakım durumu** `[KAYNAK 2026-07-31]` GitHub API:

```
v65  2026-07-25   (metadata: shell-version 45..51)
v64  2026-03-21
v63  2026-02-12
v61  2025-09-18
v60  2025-05-06

son commit'ler:
2026-07-25  ci: Run upload on 26.04
2026-07-18  fix(metadata): add GNOME Shell version 51 support
2026-07-02  dbusMenu: Fix argument order of the child-moved signal
2026-04-16  appIndicator: Use the indicator label if no accessible description is set
```

→ Uzantı **canlı ve Canonical/Ubuntu tarafından bakılıyor** (Marco Trevisan
ekibi). GNOME 51 desteği zaten girmiş. "Bir sonraki GNOME sürümünde kırılır"
korkusu r2'de fazla ağır tartılmış.

**Arch paketleme** `[ÖLÇÜM 2026-07-31]`:

```
$ pacman -Ss appindicator
extra/gnome-shell-extension-appindicator 1:64-1
    AppIndicator/KStatusNotifierItem support for GNOME Shell
extra/libappindicator 12.10.1-1
extra/libayatana-appindicator 0.6.0-1
cachyos-extra-v3/libayatana-appindicator 0.6.0-1.1
multilib/lib32-libappindicator 12.10.1-1
```

archlinux.org paket API'si: `gnome-shell-extension-appindicator`, epoch 1,
sürüm 64-1, güncelleme 2026-03-24, bağımlılığı yalnız `gnome-shell`.
**Resmî `extra` deposunda.** Yani GNOME kullanıcısına söyleyeceğimiz şey
"web sitesinden uzantı kur" değil, **tek satır `pacman`**:

```fish
sudo pacman -S gnome-shell-extension-appindicator
gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
# Wayland: oturumu kapatıp açmak GEREKİYOR (Shell restart yok)
```

### 1.4 GNOME uzantısının SNI'yi eksik uyguladığı yerler — tuzaklar

`[ÖLÇÜM]` kurulu uzantı kaynağı okundu
(`~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/`):

**(a) `ToolTip` desteklenmiyor — XML'den bilerek çıkarılmış.**
`interfaces-xml/StatusNotifierItem.xml`, birebir:

```xml
    <!-- tooltip data -->
    <!--(iiay) is an image-->
    <!-- We disable this as we don't support tooltip, so no need to go through it
    <property name="ToolTip" type="(sa(iiay)ss)" access="read">
        <annotation name="org.qtproject.QtDBus.QtTypeName" value="KDbusToolTipStruct"/>
    </property>
    -->
```

→ **KDE'de tooltip'te "Turbo · 45 W · 78 °C" gösterebilirsin, GNOME'da
gösteremezsin.** Tooltip'i bilgi taşıyan tek yer yapma.

**(b) `ItemIsMenu` hiç okunmuyor.** `grep -rn "ItemIsMenu" *.js interfaces-xml/*.xml`
yalnızca XML'de eşleşiyor, JS'de hiç kullanılmıyor. Sonuç, `indicatorStatusIcon.js`
(birebir):

```js
    vfunc_button_press_event(event) {
        if (this._waitDoubleClickPromise)
            this._waitDoubleClickPromise.cancel();

        // if middle mouse button clicked send SecondaryActivate dbus event and do not show appindicator menu
        if (event.get_button() === Clutter.BUTTON_MIDDLE) {
            if (Main.panel.menuManager.activeMenu)
                Main.panel.menuManager._closeMenu(true, Main.panel.menuManager.activeMenu);
            this._indicator.secondaryActivate(event.get_time(), ...event.get_coords());
            return Clutter.EVENT_STOP;
        }

        if (event.get_button() === Clutter.BUTTON_SECONDARY) {
            this.menu.toggle();
            return Clutter.EVENT_PROPAGATE;
        }

        const doubleClickHandled = this._maybeHandleDoubleClick(event);
        if (doubleClickHandled === Clutter.EVENT_PROPAGATE &&
            event.get_button() === Clutter.BUTTON_PRIMARY &&
            this.menu.numMenuItems) {
            if (this._indicator.supportsActivation !== false)
                this._waitForDoubleClick().catch(logError);
            else
                this.menu.toggle();
        }
        return Clutter.EVENT_PROPAGATE;
    }
```

**Tıklama haritası — iki masaüstünde farklı:**

| Eylem | GNOME (uzantı) | KDE (`ItemIsMenu=false`) | KDE (`ItemIsMenu=true`) |
|---|---|---|---|
| Sol tık | menüyü aç (çift tık beklenir) | `Activate(x,y)` | menüyü aç |
| Çift tık | `Activate` | — | — |
| Sağ tık | menüyü aç | menüyü aç | menüyü aç |
| Orta tık | `SecondaryActivate` (önce `XAyatanaSecondaryActivate` denenir) | `SecondaryActivate` | `SecondaryActivate` |
| Tekerlek | `Scroll(dx/dy, ...)` (smooth scroll) | `Scroll(angleDelta, "vertical"/"horizontal")` | aynı |

**Tasarım kuralı:** `Activate` ve menü **aynı bilgiye erişebilsin**. GNOME'da
sol tık menüyü açıyor, KDE'de pencereyi açıyor — bu farkı kapatamazsın, o yüzden
**menüde de "Pencereyi aç" girdisi bulunsun.**

**(c) `Orientation` büyük/küçük harf tuzağı.** `ksni/src/tray.rs` yorumu birebir:

```rust
// In org.freedesktop.StatusNotifierItem it's "horizontal" and "vertical"
// In org.kde.StatusNotifierItem it's "Horizontal" and "Vertical"
#[derive(Copy, Clone, Debug, Eq, PartialEq, Type, Deserialize)]
#[zvariant(signature = "s")]
pub enum Orientation {
    #[serde(alias = "horizontal")]
    Horizontal,
    #[serde(alias = "vertical")]
    Vertical,
}
```

`ksni` iki yazımı da kabul ediyor. Elle SNI yazarsan **bunu unutma**.

---

## 2. Uygulama seçenekleri

### 2.1 Rust: `ksni` — **önerilen**

`[KAYNAK 2026-07-31]` crates.io API:

```
name: ksni
newest_version: 0.3.6
updated_at: 2026-07-15T14:46:41Z
downloads: 1 120 896
repository: https://github.com/iovxw/ksni
description: A Rust implementation of the KDE/freedesktop StatusNotifierItem specification

sürüm geçmişi:
0.3.6  2026-07-15
0.3.5  2026-06-10
0.3.4  2026-04-10
0.3.3  2025-12-19
0.3.2  2025-12-07
0.3.1  2024-12-07
0.3.0  2024-12-05
0.2.2  2024-04-27
```

Son sekiz ayda beş sürüm → **aktif bakımda**, r2'nin yazıldığı andan bu yana da
sürüm çıkmış. `asusctl`'in `rog-control-center`'ı da `ksni ^0.3.6` kullanıyor
(arşiv 02, satır 265) — yani ROG ekosisteminde **kanıtlanmış** seçim.

**`Cargo.toml` (birebir, ilgili kısımlar):**

```toml
[package]
name = "ksni"
version = "0.3.6"
edition = "2021"
rust-version = "1.80"
license = "Unlicense"

[features]
default = ["tokio"]
blocking = []
node = []
tokio = ["dep:tokio", "zbus/tokio"]
async-io = ["dep:async-io", "dep:async-lock", "dep:async-executor",
            "dep:futures-lite", "dep:futures-channel", "dep:task-local",
            "zbus/async-io"]

[dependencies]
pastey = "0.2"
futures-util = "0.3"
zbus = { version = "5", default-features = false }
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["rt", "macros"], optional = true }
```

**Önemli:** `zbus 5` — `gud` zaten `zbus` kullanıyorsa **yeni ağır bağımlılık
gelmiyor**, GTK/GLib/libappindicator **hiç yok**. `compat.rs` başında:

```rust
#[cfg(all(not(feature = "async-io"), not(feature = "tokio")))]
compile_error!(r#"Either "tokio" (default) or "async-io" must be enabled."#);

#[cfg(all(feature = "async-io", feature = "tokio"))]
compile_error!(r#"Features "tokio" and "async-io" cannot be enabled at the same time."#);
```

→ İki runtime aynı anda **açılamaz**. `gud` tokio ise `default`, smol/async-std
ise `default-features = false, features = ["async-io"]`.

**`Tray` trait'i (birebir imzalar, `src/lib.rs`):**

```rust
pub trait Tray: Sized + Send + 'static {
    fn id(&self) -> String;                                   // zorunlu
    fn activate(&mut self, _x: i32, _y: i32) {}
    fn secondary_activate(&mut self, _x: i32, _y: i32) {}
    fn scroll(&mut self, _delta: i32, _orientation: Orientation) {}
    fn category(&self) -> Category { /* ApplicationStatus */ }
    fn title(&self) -> String { ... }
    fn status(&self) -> Status { ... }
    fn window_id(&self) -> i32 { ... }
    fn icon_theme_path(&self) -> String { ... }
    fn icon_name(&self) -> String { ... }
    fn icon_pixmap(&self) -> Vec<Icon> { ... }
    fn overlay_icon_name(&self) -> String { ... }
    fn overlay_icon_pixmap(&self) -> Vec<Icon> { ... }
    fn attention_icon_name(&self) -> String { ... }
    fn attention_icon_pixmap(&self) -> Vec<Icon> { ... }
    fn attention_movie_name(&self) -> String { ... }
    fn tool_tip(&self) -> ToolTip { ... }
    fn text_direction(&self) -> TextDirection { ... }
    fn menu(&self) -> Vec<MenuItem<Self>> { ... }
    fn menu_about_to_show(&mut self) { ... }
    fn watcher_online(&self) {}
    fn watcher_offline(&self, reason: OfflineReason) -> bool { true }
}
```

**Bizim için altın değerinde iki callback** — `watcher_online` / `watcher_offline`.
Doc yorumu birebir:

```rust
/// Why is the tray offline
#[derive(Debug)]
#[non_exhaustive]
pub enum OfflineReason {
    /// The [StatusNotifierWatcher] just go offline with no reason nor any error
    ///
    /// # What could cause this?
    /// - User restarted the shell in GNOME on Xorg
    ///   - In this case, the watcher will back online quickly
    /// - User disabled the tray plugin in their desktop environment
    ///   - The watcher will back, or never
    ///   - Consider setting a fallback tray
    No,
    ...
}
```

→ GNOME kullanıcısı uzantıyı kaldırırsa `watcher_offline` çağrılır; `false`
döndürüp servisi kapatabilir, `true` döndürüp uzantı geri gelirse ikonun
yeniden belirmesini bekleyebilirsin. **`gud` çökmez.**

**Hata tipleri (birebir):**

```rust
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// D-Bus connection error
    Dbus(zbus::Error),
    /// Failed to register to the StatusNotifierWatcher
    /// Current desktop environment does not support the StatusNotifierItem specification or the
    /// plugin that adds support is not running.
    Watcher(zbus::fdo::Error),
    /// The tray was successfully created but can not be displayed due to no StatusNotifierHost exists
    WontShow,
}
```

**Kurma API'si (birebir):**

```rust
pub trait TrayMethods: Tray + private::Sealed {
    async fn spawn(self) -> Result<Handle<Self>, Error>;
    fn disable_dbus_name(self, disable: bool) -> TrayServiceBuilder<Self>;
    fn assume_sni_available(self, assume_available: bool) -> TrayServiceBuilder<Self>;
}
```

`assume_sni_available(true)` doc'u birebir:

> When `true`, `Error::Watcher(ServiceUnknown("The name org.kde.StatusNotifierWatcher was
> not provided by any .service files"))` (message may vary by D-Bus implementation) and
> `Error::WontShow` are treated as "soft errors": they are routed to `Tray::watcher_offline`
> instead of causing `spawn()` to return immediately.
> Useful when your application may start before the desktop environment is fully initialized,
> but it also means the tray may never appear if SNI support is truly absent.
> **Use with caution.**

**GU606AX için doğru kullanım:** `assume_sni_available(false)` (varsayılan).
`spawn()` hata dönerse GNOME'da uzantı yok demektir → `gud` **log'a bir satır
yazar ve tepsisiz devam eder**. `true` yaparsak GNOME'da sonsuza kadar boşuna
bekleriz.

**İskelet kod (GU606AX'e uyarlanmış, `ksni` 0.3.6 API'si):**

```rust
use ksni::{menu::*, Category, Icon, Status, ToolTip, Tray, TrayMethods, OfflineReason};

struct GuTray {
    profile: String,      // "quiet" | "balanced" | "performance"
    watt: Option<u32>,
    temp_c: Option<u32>,
}

impl Tray for GuTray {
    fn id(&self) -> String { "gu606ax".into() }

    fn title(&self) -> String { "GU606AX Kontrol".into() }

    // Panelde DOGRUDAN gorunmesi icin Active sart (bkz. calculateEffectiveStatus)
    fn status(&self) -> Status { Status::Active }

    // "The item describes the state and control of a particular hardware"
    fn category(&self) -> Category { Category::Hardware }

    fn icon_name(&self) -> String {
        match self.profile.as_str() {
            "quiet"       => "battery-profile-powersave-symbolic",
            "balanced"    => "speedometer-symbolic",
            "performance" => "battery-profile-performance-symbolic",
            _             => "computer-symbolic",
        }.into()
    }

    // KDE'de gorunur, GNOME'da uzanti ToolTip property'sini XML'den cikardigi
    // icin HIC istenmez -> bedava, ama tek bilgi kaynagi yapma.
    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: self.icon_name(),
            icon_pixmap: Vec::new(),
            title: format!("GU606AX — {}", self.profile),
            description: match (self.watt, self.temp_c) {
                (Some(w), Some(t)) => format!("{w} W · {t} °C"),
                _ => String::new(),
            },
        }
    }

    // KDE'de sol tik buraya duser (ItemIsMenu yok = false).
    // GNOME'da CIFT tik buraya duser.
    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = std::process::Command::new("gu").arg("gui").spawn();
    }

    // Iki masaustunde de orta tik.
    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        // profil dongusu: quiet -> balanced -> performance -> quiet
    }

    fn scroll(&mut self, delta: i32, orientation: ksni::Orientation) {
        if orientation == ksni::Orientation::Vertical {
            // delta > 0 => bir ust profil
            let _ = delta;
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem { label: "Pencereyi aç".into(),
                activate: Box::new(|t: &mut Self| t.activate(0, 0)), ..Default::default() }.into(),
            MenuItem::Separator,
            RadioGroup {
                selected: match self.profile.as_str() { "quiet" => 0, "balanced" => 1, _ => 2 },
                select: Box::new(|_t: &mut Self, _i| { /* gud'a D-Bus cagrisi */ }),
                options: vec![
                    RadioItem { label: "Sessiz".into(),  ..Default::default() },
                    RadioItem { label: "Dengeli".into(), ..Default::default() },
                    RadioItem { label: "Turbo".into(),   ..Default::default() },
                ],
            }.into(),
        ]
    }

    fn watcher_offline(&self, reason: OfflineReason) -> bool {
        log::info!("SNI watcher offline ({reason:?}) — tepsi ikonu gizlendi, gud calismaya devam ediyor");
        true   // watcher geri gelirse ikon geri gelsin
    }
}

// gud icinden:
match GuTray { profile: "balanced".into(), watt: None, temp_c: None }.spawn().await {
    Ok(handle) => { /* handle.update(|t| t.profile = yeni).await; */ }
    Err(e)     => log::info!("tepsi ikonu kurulamadi ({e}); bu masaustunde SNI yok — normal"),
}
```

**Flatpak/sandbox notu (bugün gerekmiyor ama yazılsın):** `spawn()` varsayılan
olarak `StatusNotifierItem-PID-ID` biçiminde bir well-known D-Bus adı alır.
Sandbox'ta bu başarısız olur; `disable_dbus_name(true)` gerekir
(`spawn_without_dbus_name()` 0.3.4'ten beri **deprecated**).

### 2.2 Python/GTK4: `AyatanaAppIndicator3` — **önerilmiyor**

`[ÖLÇÜM 2026-07-31]`:

```
$ python3 -c "import gi; gi.require_version('AyatanaAppIndicator3','0.1')"
Namespace AyatanaAppIndicator3 not available
$ python3 -c "import gi; gi.require_version('AppIndicator3','0.1')"
Namespace AppIndicator3 not available
$ python3 -c "import gi; gi.require_version('DbusmenuGtk3','0.4')"   # OK
$ pacman -Q libayatana-appindicator
hata: 'libayatana-appindicator' paketi bulunamadı
$ ls /usr/lib/girepository-1.0/ | grep -iE "ayatana|appind|dbusmenu"
Dbusmenu-0.4.typelib
DbusmenuGtk3-0.4.typelib
```

Yani **kurulu değil**. Arch paket adı `libayatana-appindicator` (`extra`,
0.6.0-1, güncelleme 2026-06-20). Sağladığı dosyalar (archlinux.org files API):

```
usr/lib/girepository-1.0/AyatanaAppIndicator3-0.1.typelib
usr/lib/libayatana-appindicator3.so
```

**Bağımlılıkları (archlinux.org paket API'si, birebir):**

```
['glib2', 'glibc', 'gtk3', 'libayatana-indicator', 'libdbusmenu-glib', 'libdbusmenu-gtk3', 'libgcc']
```

→ **`gtk3` var.** GTK4/libadwaita GUI'ye `AyatanaAppIndicator3` eklemek
**süreçte ikinci bir toolkit yükler** (GTK3 + GTK4 aynı adres uzayında). Bu
sadece "ağır" değil, aynı zamanda:

- GTK3 ve GTK4 farklı ikon/tema/ölçek ardışık düzenleri kullanır → HiDPI'de ve
  koyu temada tutarsızlık;
- `AppIndicator` menüsü **`Gtk.Menu`** (GTK3 nesnesi) istiyor, GTK4'te `Gtk.Menu`
  **yok** (`GMenuModel`/`Gtk.PopoverMenu` ile değiştirildi) → menüyü GTK4
  tarafındaki modelden **elle GTK3 nesnesine çevirmek** zorunda kalırsın;
- GTK3+GTK4 aynı süreçte, ikisinin de `gtk_init` çağırması resmen desteklenmiyor.

**Üçüncü seçenek — elle SNI (bağımlılıksız):** `Gio.DBusConnection.register_object`
ile `org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` yayınlamak. GTK4 saf
kalır ama `dbusmenu` protokolünü elle yazmak yaklaşık 300 satır (arşiv 06 §7.6
değerlendirmesi hâlâ geçerli).

**Karar:** Python tarafına tepsi **hiç eklenmesin.**

### 2.3 Ayrı bir "tepsi yardımcısı" süreç mantıklı mı?

**Hayır, gereksiz.** Gerekçe:

- `ksni`'nin tüm ağırlığı `zbus` + `serde` + `futures-util`; `gud` bunları zaten
  taşıyor. Ayrı süreç = ayrı D-Bus bağlantısı, ayrı systemd unit'i, ayrı
  yaşam döngüsü, `gud`↔yardımcı arasında ikinci bir IPC katmanı.
- `Tray::menu()` içindeki radyo düğmesinin **anlık doğru** olması gerekiyor;
  `gud` içinde olduğunda bu bedava, ayrı süreçte D-Bus abone yönetimi demek.
- `ksni` `Handle<T>` ile `gud`'un olay döngüsünden `handle.update(|t| ...)`
  çağrısıyla güncelleniyor — sürecin içindeyken tek satır.

**Tek istisna (CIKARIM):** GUI'yi Flatpak'a paketleme kararı verilirse tepsi
sandbox içinde `disable_dbus_name(true)` gerektirir; `gud` sandbox dışında
olduğu için bu sorun **zaten oluşmaz** — yani `gud` içinde tutmak Flatpak
senaryosunda da doğru.

---

## 3. Bildirimler — `org.freedesktop.Notifications`

### 3.1 İki sunucu, yan yana

**GNOME** `[ÖLÇÜM 2026-07-31]`:

```
$ busctl --user list | grep -i notif
org.freedesktop.Notifications                 51368 gjs             boogie :1.126  user@1000.service
org.gnome.Shell.Notifications                 51368 gjs             boogie :1.126  user@1000.service
org.gtk.Notifications                         51278 gnome-shell     boogie :1.117  user@1000.service

$ busctl --user introspect org.freedesktop.Notifications /org/freedesktop/Notifications
NAME                                TYPE      SIGNATURE     RESULT/VALUE FLAGS
org.freedesktop.Notifications       interface -             -            -
.CloseNotification                  method    u             -            -
.GetCapabilities                    method    -             as           -
.GetServerInformation               method    -             ssss         -
.Notify                             method    susssasa{sv}i u            -
.ActionInvoked                      signal    us            -            -
.ActivationToken                    signal    us            -            -
.NotificationClosed                 signal    uu            -            -

$ busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
      org.freedesktop.Notifications GetCapabilities
as 6 "actions" "body" "body-markup" "icon-static" "persistence" "sound"

$ busctl --user call ... GetServerInformation
ssss "gnome-shell" "GNOME" "50.3" "1.2"
```

**KDE** `[KAYNAK]` `plasma-workspace/libnotificationmanager/server_p.cpp`, birebir:

```cpp
QStringList ServerPrivate::GetCapabilities() const
{
    // should this be configurable somehow so the UI can tell what it implements?
    return QStringList{QStringLiteral("body"),
                       QStringLiteral("body-hyperlinks"),
                       QStringLiteral("body-markup"),
                       QStringLiteral("body-images"),
                       QStringLiteral("icon-static"),
                       QStringLiteral("actions"),
                       QStringLiteral("persistence"),
                       QStringLiteral("inline-reply"),
                       QStringLiteral("sound"),
                       QStringLiteral("x-kde-urls"),
                       QStringLiteral("x-kde-origin-name"),
                       QStringLiteral("x-kde-display-appname"),

                       QStringLiteral("inhibitions")};
}

QString ServerPrivate::GetServerInformation(QString &vendor, QString &version, QString &specVersion) const
{
    vendor = QStringLiteral("KDE");
    version = QLatin1String(PROJECT_VERSION);
    specVersion = QStringLiteral("1.2");
    return QStringLiteral("Plasma");
}
```

GNOME tarafında **kapatılmış** yetenekler `[ÖLÇÜM]`
(`gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/notificationDaemon.js`),
birebir — yorum satırları **kaynakta böyle**:

```js
    GetCapabilities() {
        return [
            'actions',
            // 'action-icons',
            'body',
            // 'body-hyperlinks',
            // 'body-images',
            'body-markup',
            // 'icon-multi',
            'icon-static',
            'persistence',
            'sound',
        ];
    }
```

**Ortak payda:** `actions`, `body`, `body-markup`, `icon-static`, `persistence`,
`sound`. Bunlara güven. `body-hyperlinks`/`body-images`/`action-icons` **yalnız
KDE'de**.

### 3.2 `Notify` — imza ve iki uçtaki davranış

```
Notify(
  s   app_name,
  u   replaces_id,
  s   app_icon,
  s   summary,
  s   body,
  as  actions,        // ["id1","Etiket 1","id2","Etiket 2", ...]
  a{sv} hints,
  i   expire_timeout  // ms; -1 = sunucu karar versin, 0 = hiç sönmesin
) -> u  id
```

**Tam komut örneği (iki masaüstünde de aynı):**

```fish
busctl --user call org.freedesktop.Notifications /org/freedesktop/Notifications \
  org.freedesktop.Notifications Notify \
  susssasa{sv}i \
  "gu" 0 "speedometer-symbolic" "Dengeli mod" "45 W · fan otomatik" \
  0 \
  4 \
    "transient"                     b true \
    "urgency"                       y 1 \
    "desktop-entry"                 s "gu606ax" \
    "x-kde-user-action-feedback"    b true \
  2000
```

`gdbus` biçimi (hint'lerde tip yazmak daha kolay):

```fish
gdbus call --session \
  --dest org.freedesktop.Notifications \
  --object-path /org/freedesktop/Notifications \
  --method org.freedesktop.Notifications.Notify \
  "gu" 0 "speedometer-symbolic" "Dengeli mod" "45 W · fan otomatik" \
  "[]" \
  "{'transient': <true>, 'urgency': <byte 1>, 'desktop-entry': <'gu606ax'>, 'x-kde-user-action-feedback': <true>}" \
  2000
```

### 3.3 `replaces_id` — davranış farkı

**GNOME** `[ÖLÇÜM/KAYNAK]` `notificationDaemon.js`, birebir:

```js
    NotifyAsync(params, invocation) {
        let [appName, replacesId, appIcon, summary, body, actions, hints, timeout_] = params;
        ...
        let source, notification;
        if (replacesId !== 0 && this._notifications.has(replacesId)) {
            notification = this._notifications.get(replacesId);
            source = notification.source;
            id = replacesId;
        } else {
            ...
            id = this._nextNotificationId++;
            ...
        }
```

→ `replaces_id` **yalnız bildirim hâlâ hayattaysa** çalışır. `transient: true`
verip banner sönünce nesne yok edilir (`NotificationClosed` sinyali gelir) ve
bir sonraki `Notify(replaces_id=eski)` **yeni bir id** alır. Bu bizim için
sorun değil — yeni bir banner istiyoruz zaten; ama **`replaces_id`'yi
`NotificationClosed` geldiğinde sıfırlamayı unutma**, yoksa "aynı id, farklı
bildirim" mantığın kayar.

**KDE** `[KAYNAK]` `server_p.cpp`:

```cpp
    const bool wasReplaced = replaces_id > 0;
    uint notificationId = 0;
    if (wasReplaced) {
        notificationId = replaces_id;
    } else { ... }
```

KDE'de `replaces_id` **koşulsuz kabul ediliyor** — kayıtta olmasa bile o id
kullanılıyor.

### 3.4 **TUZAK — KDE'nin 1 saniyelik yinelenen bildirim reddi**

`[KAYNAK]` `server_p.cpp`, birebir:

```cpp
    // If multiple identical notifications are sent in quick succession, refuse the request
    if (m_lastNotification.applicationName() == notification.applicationName() && m_lastNotification.summary() == notification.summary()
        && m_lastNotification.body() == notification.body() && m_lastNotification.desktopEntry() == notification.desktopEntry()
        && m_lastNotification.eventId() == notification.eventId() && m_lastNotification.actionNames() == notification.actionNames()
        && m_lastNotification.icon() == notification.icon() && m_lastNotification.urls() == notification.urls()
        && m_lastNotification.created().msecsTo(notification.created()) < 1000) {
        qCDebug(NOTIFICATIONMANAGER) << "Discarding excess notification creation request";

        sendErrorReply(QStringLiteral("org.freedesktop.Notifications.Error.ExcessNotificationGeneration"),
                       QStringLiteral("Created too many similar notifications in quick succession"));
        return 0;
    }
```

**Bu bizi doğrudan vuruyor.** Senaryo: kullanıcı ROG tuşuna hızlıca basıp
profili `balanced → performance → balanced` yapıyor. Üçüncü bildirim ilk
bildirimle **birebir aynı** (aynı özet, gövde, ikon) ve arada 1 sn'den az var →
**D-Bus hata cevabı** döner, id 0 gelir.

Dikkat: bu kontrol `replaces_id` verilmiş olsa **bile** çalışıyor — karşılaştırma
içeriğe bakıyor, id'ye değil.

**Sonuçlar:**

1. `Notify` çağrısının hatası **yutulmalı** — `ExcessNotificationGeneration`
   bir hata değil, normal bir durum. `notify-rust`'ta `Err(...)`, `Gio`'da
   `GDBusError` olarak gelir. `gud` bunu **log'a bile yazmasın** (ya da `debug`
   seviyesinde yazsın).
2. Gövdeye **değişen bir alan** koymak (ör. anlık watt değeri veya saniye)
   kontrolü baypas eder — ama bu kirli bir hile; **doğrusu hatayı yutmak.**
3. GNOME'da böyle bir kontrol **yok** — her `Notify` geçer.

### 3.5 `expire_timeout` — GNOME yok sayıyor, KDE onurlandırıyor

**GNOME:** `NotifyAsync` imzasında değişken adı **`timeout_`** — alt çizgi,
JS'de "kullanılmıyor" işareti. Kaynakta hiçbir yerde okunmuyor. Banner süresi
sabit `[ÖLÇÜM]` `messageTray.js`:

```js
const NOTIFICATION_TIMEOUT = 4000;
const HIDE_TIMEOUT = 200;
const LONGER_HIDE_TIMEOUT = 600;
const MAX_NOTIFICATIONS_IN_QUEUE = 3;
const MAX_NOTIFICATIONS_PER_SOURCE = 10;
```

**KDE** `[KAYNAK]` `applets/notifications/NotificationPopup.qml`:

```qml
    property int modelTimeout
    property int dismissTimeout
    property int defaultTimeout: 5000
    readonly property int effectiveTimeout: {
        if (modelTimeout === -1) {
            return defaultTimeout;
        }
        if (dismissTimeout) {
            return dismissTimeout;
        }
        return modelTimeout;
    }
```

ve `applets/notifications/global/Globals.qml`:

```qml
            modelTimeout: timeout
            // Increase default timeout for notifications with a URL so you have enough time
            defaultTimeout: globals.notificationSettings.popupTimeout + (urls && urls.length > 0 ? 5000 : 0)
```

→ KDE'de `expire_timeout` **doğrudan popup süresidir**; `-1` verirsen
kullanıcının ayarladığı `popupTimeout`'a düşer.

Ayrıca KDE'de `urgency = 2 (Critical)` **süreyi sıfırlıyor**
(`notification.cpp`, birebir):

```cpp
void Notification::Private::setUrgency(Notifications::Urgency urgency)
{
    this->urgency = urgency;

    // Critical notifications must not time out
    // TODO should we really imply this here and not on the view side?
    // are there usecases for critical but can expire?
    // "critical updates available"?
    if (urgency == Notifications::CriticalUrgency) {
        timeout = 0;
    }
}
```

→ **`urgency = critical` KDE'de asla sönmeyen bir bildirim yapar.** Profil
değişimi için **asla** `critical` kullanma. Yalnız gerçek uyarılarda
(ör. "fan eğrisi uygulanamadı, güvenlik moduna dönüldü") kullan.

### 3.6 Hint'ler — hangi hint hangi masaüstünde ne yapıyor

**KDE'nin okuduğu hint'ler** `[KAYNAK]` `notification.cpp::processFdoHints`,
birebir:

```cpp
void Notification::Private::processFdoHints(const QVariantMap &hints)
{
    auto end = hints.end();

    notifyRcName = hints.value(QStringLiteral("x-kde-appname")).toString();
    setDesktopEntry(hints.value(QStringLiteral("desktop-entry")).toString());

    const QString applicationDisplayName = hints.value(QStringLiteral("x-kde-display-appname")).toString();
    if (!applicationDisplayName.isEmpty()) {
        applicationName = applicationDisplayName;
    }

    originName = hints.value(QStringLiteral("x-kde-origin-name")).toString();
    eventId = hints.value(QStringLiteral("x-kde-eventId")).toString();

    bool ok;
    const int urgency = hints.value(QStringLiteral("urgency")).toInt(&ok); // DBus type is actually "byte"
    if (ok) {
        switch (urgency) {
        case 0: setUrgency(Notifications::LowUrgency); break;
        case 1: setUrgency(Notifications::NormalUrgency); break;
        case 2: setUrgency(Notifications::CriticalUrgency); break;
        }
    }

    resident = hints.value(QStringLiteral("resident")).toBool();
    transient = hints.value(QStringLiteral("transient")).toBool();

    userActionFeedback = hints.value(QStringLiteral("x-kde-user-action-feedback")).toBool();
    if (userActionFeedback) {
        // A confirmation of an explicit user interaction is assumed to have been seen by the user.
        read = true;
    }

    urls = QUrl::fromStringList(hints.value(QStringLiteral("x-kde-urls")).toStringList());
    replyPlaceholderText     = hints.value(QStringLiteral("x-kde-reply-placeholder-text")).toString();
    replySubmitButtonText    = hints.value(QStringLiteral("x-kde-reply-submit-button-text")).toString();
    replySubmitButtonIconName= hints.value(QStringLiteral("x-kde-reply-submit-button-icon-name")).toString();
    category = hints.value(QStringLiteral("category")).toString();
    ...
}
```

**GNOME'un okuduğu hint'ler** `[ÖLÇÜM]` `notificationDaemon.js`:

```js
        hints = {urgency: Urgency.NORMAL, ...hints};
        ...
        notification.resident = !!hints.resident;
        // 'transient' is a reserved keyword in JS, so we have to retrieve the value
        // of the 'transient' hint with hints['transient'] rather than hints.transient
        notification.isTransient = !!hints['transient'];

        const privacyScope = hints['x-gnome-privacy-scope'] || 'user';
        notification.privacyScope = privacyScope === 'system'
            ? MessageTray.PrivacyScope.SYSTEM
            : MessageTray.PrivacyScope.USER;
```

artı `desktop-entry`, `image-data`/`image-path`/`image_data`/`icon_data`,
`sound-file`, `sound-name`, `x-shell-sender`, `x-shell-sender-pid`.

| hint | GNOME 50 | KDE Plasma 6 |
|---|---|---|
| `urgency` (y) | 0/1/2 → LOW/NORMAL/CRITICAL | aynı; **CRITICAL → timeout=0 (hiç sönmez)** |
| `transient` (b) | geçmişe girmez | geçmişe girmez |
| `resident` (b) | destekli | destekli |
| `desktop-entry` (s) | uygulama eşleme + ikon | uygulama eşleme + `plasmanotifyrc` grubu |
| `category` (s) | okunmuyor | okunuyor |
| `sound-file` / `sound-name` | destekli | destekli (spec) |
| `x-kde-user-action-feedback` (b) | **yok sayılır** | **DND filtresini atlar, okundu işaretlenir** |
| `x-kde-origin-name` (s) | yok sayılır | ikinci satır başlığı |
| `x-kde-display-appname` (s) | yok sayılır | görünen uygulama adını değiştirir |
| `x-gnome-privacy-scope` (s) | `user`/`system` | yok sayılır |
| `x-kde-urls` (as) | yok sayılır | tıklanabilir dosya/URL listesi |

**Bilinmeyen hint'ler iki tarafta da sessizce yok sayılıyor** → **her zaman
hepsini gönder**, masaüstü tespiti gerekmiyor.

### 3.7 **KDE'nin Rahatsız Etme modu ve `x-kde-user-action-feedback`**

`[KAYNAK]` `libnotificationmanager/notificationfilterproxymodel.cpp`, birebir:

```cpp
bool NotificationFilterProxyModel::filterAcceptsRow(int source_row, const QModelIndex &source_parent) const
{
    ...
    bool ignoreBlacklist = m_ignoreBlacklistDuringInhibition && sourceIdx.data(Notifications::WasAddedDuringInhibitionRole).toBool();

    // Blacklist takes precedence over whitelist, i.e. when in doubt don't show
    if (!m_blacklistedDesktopEntries.isEmpty() && !ignoreBlacklist) { ... return false; }
    if (!m_blacklistedNotifyRcNames.isEmpty() && !ignoreBlacklist) { ... return false; }
    if (!m_whitelistedDesktopEntries.isEmpty()) { ... return true; }
    if (!m_whitelistedNotifyRcNames.isEmpty()) { ... return true; }

    const bool userActionFeedback = sourceIdx.data(Notifications::UserActionFeedbackRole).toBool();
    if (userActionFeedback) {
        return true;                      // <-- DND'yi ve urgency filtresini ATLAR
    }

    bool ok;
    const auto urgency = static_cast<Notifications::Urgency>(sourceIdx.data(Notifications::UrgencyRole).toInt(&ok));
    if (ok) {
        if (!m_urgencies.testFlag(urgency) && !ignoreBlacklist) {
            return false;
        }
    }

    // Normal Do Not Disturb filtering
    if (!m_showAddedDuringInhibition) {
        // Show critical notifications even in Do Not Disturb
        if (!m_urgencies.testFlag(urgency) && sourceIdx.data(Notifications::WasAddedDuringInhibitionRole).toBool()) {
            return false;
        }
    }
    return true;
}
```

**Bu, KDE'nin tam olarak bizim durumumuz için yaptığı özel yol.** "Kullanıcı bir
tuşa bastı, ne olduğunu ona söyle" bildirimi Rahatsız Etme modunda bile
gösterilir ve geçmişte okunmamış sayılmaz.

KDE'nin varsayılan yapılandırmasında da aynı fikir var `[KAYNAK]`
`libnotificationmanager/plasmanotifyrc`, birebir:

```ini
# Screenshot notifications are explicit user interactions, always show them
[Applications][org.kde.spectacle]
ShowPopupsInDndMode=true

# Power notifications are urgent enough to avoid e.g. the device turning off mid-presentation.
[Applications][org.kde.powerdevil]
ShowPopupsInDndMode=true

# Defaults for media players so their track change notifications don't accumulate in the history
[Applications][vlc]
ShowInHistory=false

# Klipper notifications might contain sensitive information
[Applications][org.kde.klipper]
ShowInHistory=false

# DrKonqi creates a tray icon, no point in being in history
[Applications][org.kde.drkonqi]
ShowInHistory=false

# Non-configurable applications don't deserve to be in history by default
[Applications][@other]
ShowInHistory=false
# Badges wouldn't work anyway
ShowBadges=false

# Keep inhibition summary out of history.
[Services][libnotificationmanager]
ShowInHistory=false
```

**Not:** `[Applications][@other] ShowInHistory=false` → tanınmayan (`.notifyrc`
kaydı olmayan) uygulamaların bildirimleri **varsayılan olarak geçmişe girmiyor**.
Yani KDE'de bizim bildirimlerimiz kendiliğinden geçmişi kirletmiyor.
İstersek `gu606ax` için `ShowPopupsInDndMode=true` öneren bir
`~/.config/plasmanotifyrc` parçası da sunabiliriz — ama
`x-kde-user-action-feedback` zaten aynı işi kod tarafından yapıyor, **yapılandırma
dosyasına dokunmaya gerek yok.**

**KDE'nin DND ayarları** `[KAYNAK]` `libnotificationmanager/kcfg/donotdisturbsettings.kcfg`:

```xml
<kcfg ...>
    <kcfgfile name="plasmanotifyrc" />
    <group name="DoNotDisturb">
        <entry name="Until" type="DateTime"><default></default></entry>
        <entry name="WhenScreensMirrored" type="Bool"><default>true</default></entry>
        <entry name="WhenScreenSharing"  type="Bool"><default>true</default></entry>
        <entry name="WhenFullscreen"     type="Bool"><default>true</default></entry>
        <entry name="NotificationSoundsMuted" type="Bool"><default>false</default></entry>
    </group>
</kcfg>
```

→ **KDE'de tam ekran uygulama (oyun!) varsayılan olarak DND'yi açıyor.**
Oyun oynarken ROG tuşuna basınca bildirim görmek istiyorsak
`x-kde-user-action-feedback` **zorunlu.**

**GNOME'un DND'si** `[ÖLÇÜM]`:

```
$ gsettings get org.gnome.desktop.notifications show-banners
true
$ gsettings list-keys org.gnome.desktop.notifications
application-children
show-banners
show-in-lock-screen
$ gsettings list-keys org.gnome.desktop.notifications.application
application-id
details-in-lock-screen
enable
enable-sound-alerts
force-expanded
show-banners
show-in-lock-screen
```

GNOME'da `show-banners=false` (Rahatsız Etme) iken **hiçbir hint kurtarmıyor** —
`messageTray.js` `_updateState()` doğrudan `show-banners`'a bakıyor.
GNOME'da DND açıkken kullanıcı hiçbir görsel geri bildirim almaz. **Bu, KDE'de
OSD kullanmanın bir başka gerekçesi.**

### 3.8 Eylem düğmeleri (`actions`)

İkisi de destekliyor (`GetCapabilities` → `actions`). Sözleşme aynı:
`actions` dizisi `[id, etiket, id, etiket, ...]`; `"default"` id'si özel
("bildirimin kendisine tıklanınca"). Kullanıcı tıklayınca `ActionInvoked(u id, s action_key)`
sinyali gelir.

**GNOME** `[ÖLÇÜM]` `notificationDaemon.js`:

```js
        if (actions.length) {
            for (let i = 0; i < actions.length - 1; i += 2) {
                const [actionId, label] = [actions[i], actions[i + 1]];
                if (actionId === 'default') {
                    hasDefaultAction = true;
                } else {
                    notification.addAction(label, () => {
                        this._emitActivationToken(source, id);
                        this._emitActionInvoked(id, actionId);
                    });
                }
            }
        }
```

**Fark:** `action-icons` yeteneği GNOME'da **kapalı** (yorum satırı), KDE'de de
listede **yok** → eylem id'sini ikon adı olarak yorumlayan davranışa **iki
tarafta da güvenme**, düz metin etiket kullan.

**Tavsiye:** Profil değişimi bildiriminde eylem düğmesi **kullanma**. Banner
4-5 saniye duruyor; kullanıcı zaten tuşa basmış. Eylem düğmesi yalnız hata
bildiriminde anlamlı ("Ayrıntılar" → GUI'yi aç).

### 3.9 Rust istemcisi: `notify-rust`

`[KAYNAK 2026-07-31]` crates.io:

```
newest_version: 4.18.0   (2026-06-16)
4.17.0  2026-05-04
4.16.1  2026-04-29
4.16.0  2026-04-19
4.15.0  2026-04-14
4.14.0  2026-04-06
repository: https://github.com/hoodie/notify-rust
```

`Hint` enum'u (birebir, `src/hints.rs`):

```rust
pub enum Hint {
    ActionIcons(bool),
    Category(String),
    DesktopEntry(String),
    #[cfg(all(feature = "images_no_default_features", unix, not(target_os = "macos")))]
    ImageData(Image),
    ImagePath(String),
    Resident(bool),
    SoundFile(String),
    SoundName(String),
    SuppressSound(bool),
    Transient(bool),
    X(i32),
    Y(i32),
    Urgency(Urgency),
    /// If you want to pass something entirely different.
    Custom(String, String),
    /// A custom numerical (integer) hint
    CustomInt(String, i32),
    Invalid
}
```

**`x-kde-user-action-feedback` nasıl gönderilir:** `Hint::Custom` **string**
gönderiyor, `CustomInt` **i32**. KDE tarafında okuma `QVariant::toBool()` ile
yapılıyor. Qt'nin `QString → bool` dönüşümü boş dizgeyi, `"0"`'ı ve
büyük/küçük harf duyarsız `"false"`'u `false`, kalan her şeyi `true` sayar; `int
→ bool` sıfır olmayanı `true` sayar. → **`Hint::CustomInt("x-kde-user-action-feedback".into(), 1)`**
en güvenlisi (`CIKARIM` — KDE'de doğrulanmadı; kesin doğru yol `zbus` ile
gerçek `b` tipli varyant göndermek).

```rust
use notify_rust::{Hint, Notification, Timeout, Urgency};

let handle = Notification::new()
    .appname("gu")
    .summary("Dengeli mod")
    .body("45 W · fan otomatik")
    .icon("speedometer-symbolic")
    .hint(Hint::DesktopEntry("gu606ax".into()))
    .hint(Hint::Transient(true))
    .hint(Hint::Urgency(Urgency::Normal))
    .hint(Hint::CustomInt("x-kde-user-action-feedback".into(), 1))
    .timeout(Timeout::Milliseconds(2000))   // KDE onurlandirir, GNOME yok sayar
    .show();                                 // -> Result<NotificationHandle, Error>

// KDE'de ExcessNotificationGeneration hatasi NORMALDIR, yutulmali:
match handle {
    Ok(h)  => { /* h.id() sakla, h.update() ile degistir */ }
    Err(e) => log::debug!("bildirim gonderilemedi (yok sayildi): {e}"),
}
```

`NotificationHandle::update()` `replaces_id`'yi otomatik yönetir.

---

## 4. OSD — burada iki masaüstü taban tabana zıt

### 4.1 GNOME: `org.gnome.Shell.ShowOSD` **sana kapalı** — doğrulandı

`[ÖLÇÜM 2026-07-31]` — **canlı test yapıldı**:

```
$ busctl --user call org.gnome.Shell /org/gnome/Shell org.gnome.Shell ShowOSD 'a{sv}' 2 \
      label s "gu test" level d 0.5
Call failed: Access denied
```

Arayüz duruyor ama korumalı `[ÖLÇÜM]`:

```
$ busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
NAME                    TYPE     SIGNATURE RESULT/VALUE FLAGS
.Eval                   method   s         bs           -
.FocusApp               method   s         -            -
.FocusSearch            method   -         -            -
.GrabAccelerator        method   suu       u            -
.GrabAccelerators       method   a(suu)    au           -
.HideMonitorLabels      method   -         -            -
.ScreenTransition       method   -         -            -
.ShowApplications       method   -         -            -
.ShowMonitorLabels      method   a{sv}     -            -
.ShowOSD                method   a{sv}     -            -
.UngrabAccelerator      method   u         b            -
.UngrabAccelerators     method   au        b            -
.Mode                   property s         "user"       emits-change
.OverviewActive         property b         false        emits-change writable
.ShellVersion           property s         "50.3"       emits-change
.AcceleratorActivated   signal   ua{sv}    -            -
.AcceleratorDeactivated signal   ua{sv}    -            -
```

Sebebi `gnome-shell/js/ui/shellDBus.js` (arşiv 09 §E.4'te çıkarılmıştı, burada
teyit ediliyor):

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
        const { connector, label, level, max_level: maxLevel, icon: serializedIcon } = params;
        ...
    }
```

**Ek kapı:** `libmutter-18`'de `wlr-layer-shell` yok, `gtk4-layer-shell` kurulu
değil (arşiv 09 ölçümü) → **kendi OSD penceresini de çizemezsin.**

**GNOME'da OSD için tek gerçek yol:** kendi GNOME Shell uzantını yazmak. Uzantı
Shell süreci içinde koştuğu için `Main.osdWindowManager.show(...)` doğrudan
çağrılabilir, `DBusSenderChecker` devreye girmez. Bu **Faz 5+** işi (r2 §10
"(d) Gerçek GNOME OSD'si — isteğe bağlı Shell uzantısı" kararı doğru, aynen
kalsın).

### 4.2 KDE: `org.kde.osdService` — **korumasız, herkese açık**

**Servis:** `org.kde.plasmashell`
**Yol:** `/org/kde/osdService`
**Arayüz:** `org.kde.osdService`

`[KAYNAK]` `plasma-workspace/shell/osd.h`, **birebir, kısaltılmadan**:

```cpp
/*
    SPDX-FileCopyrightText: 2014 Martin Klapetek <mklapetek@kde.org>
    SPDX-License-Identifier: GPL-2.0-or-later
*/

#pragma once

#include <QObject>
#include <QQmlEngine>
#include <QString>
#include <QUrl>

#include <KConfigGroup>
#include <KConfigWatcher>
#include <KSharedConfig>

class QTimer;
class ShellCorona;

class Osd : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.osdService")
public:
    Osd(const KSharedConfig::Ptr &config, ShellCorona *corona);
    ~Osd() override;

public Q_SLOTS:
    void brightnessChanged(int percent);
    void screenBrightnessChanged(int percent, const QString &displayId, const QString &displayLabel, int priority, const QRect &screenRect);
    void keyboardBrightnessChanged(int percent);
    void volumeChanged(int percent);
    void volumeChanged(int percent, int maximumPercent);
    void microphoneVolumeChanged(int percent);
    void mediaPlayerVolumeChanged(int percent, const QString &playerName, const QString &playerIconName);
    void kbdLayoutChanged(const QString &layoutName);
    void virtualDesktopChanged(const QString &currentVirtualDesktopName);
    void touchpadEnabledChanged(bool touchpadEnabled);
    void wifiEnabledChanged(bool wifiEnabled);
    void bluetoothEnabledChanged(bool bluetoothEnabled);
    void wwanEnabledChanged(bool wwanEnabled);
    void virtualKeyboardEnabledChanged(bool virtualKeyboardEnabled);
    void powerManagementInhibitedChanged(bool inhibited);
    void powerProfileChanged(const QString &profile);
    void showText(const QString &icon, const QString &text);
    void hide();

Q_SIGNALS:
    void osdProgress(const QString &icon, const int percent, const int maximumPercent, const QString &additionalText);
    void osdText(const QString &icon, const QString &text);

private:
    bool init();

    void showProgress(const QString &icon, const int percent, const int maximumPercent, const QString &additionalText = QString(), bool showOnMobile = true);
    void showOsd();

    ShellCorona *const m_corona;
    std::shared_ptr<QQmlEngine> m_engine;
    std::unique_ptr<QObject> m_osdObject = nullptr;
    QTimer *m_osdTimer = nullptr;
    int m_timeout = 0;

    KConfigGroup m_osdConfigGroup;
    KConfigWatcher::Ptr m_configWatcher;

    struct ScreenBrightnessInfo {
        QString id;
        QString label;
        QRect screenRect;
        int priority;
        int percent;
    };
    QMap<QString, ScreenBrightnessInfo> m_screenBrightnessInfo;
};
```

**KRİTİK — yetkilendirme yok** `[KAYNAK]` `shell/osd.cpp`:

```cpp
Osd::Osd(const KSharedConfig::Ptr &config, ShellCorona *corona)
    : QObject(corona)
    , m_corona(corona)
    , m_engine(PlasmaQuick::globalEngine())
    , m_osdConfigGroup(config, u"OSD"_s)
    , m_configWatcher(KConfigWatcher::create(config))
{
    QDBusConnection::sessionBus().registerObject(u"/org/kde/osdService"_s, this, QDBusConnection::ExportAllSlots | QDBusConnection::ExportAllSignals);
}
```

`ExportAllSlots | ExportAllSignals` ve **hiçbir gönderici kontrolü yok** —
`QDBusContext` bile kullanılmıyor, polkit yok, allow-list yok.
**Oturum veriyoluna erişen her istemci `showText` çağırabilir.**

`showText` gövdesi (birebir):

```cpp
void Osd::showText(const QString &icon, const QString &text)
{
    if (!init()) {
        return;
    }

    m_osdObject->setProperty("showingProgress", false);
    m_osdObject->setProperty("osdValue", text);
    m_osdObject->setProperty("icon", icon);

    Q_EMIT osdText(icon, text);
    showOsd();
}
```

**Tek kapı `init()`** (birebir):

```cpp
bool Osd::init()
{
    if (!m_osdConfigGroup.readEntry("Enabled", true)) {
        return false;
    }
    ...
}
```

→ Kullanıcı `~/.config/plasmashellrc` içinde `[OSD] Enabled=false` yazmışsa OSD
hiç gösterilmez ve **çağrı sessizce yutulur** (hata dönmez). Yani `showText`'in
başarılı dönmesi "kullanıcı gördü" demek **değildir**. Bunu bir sağlık kontrolü
olarak kullanma.

```ini
# ~/.config/plasmashellrc
[OSD]
Enabled=true
kbdLayoutChangedEnabled=true
```

```fish
# kullanicinin OSD'yi kapatip kapatmadigini okumak (KDE'de):
kreadconfig6 --file plasmashellrc --group OSD --key Enabled --default true
```

### 4.3 **`showPicture` diye bir metot YOK**

Görev metninde geçen `showPicture`, `org.kde.osdService`'te **hiç var olmadı**.
Doğrulandı:

- Plasma 6 `master` `shell/osd.h` — yok (yukarıda tam liste).
- Plasma 5 `v5.27.11` `shell/osd.h` `[KAYNAK]` — yok:

```cpp
public Q_SLOTS:
    void brightnessChanged(int percent);
    void keyboardBrightnessChanged(int percent);
    void volumeChanged(int percent);
    void volumeChanged(int percent, int maximumPercent);
    void microphoneVolumeChanged(int percent);
    void mediaPlayerVolumeChanged(int percent, const QString &playerName, const QString &playerIconName);
    void kbdLayoutChanged(const QString &layoutName);
    void virtualDesktopChanged(const QString &currentVirtualDesktopName);
    void touchpadEnabledChanged(bool touchpadEnabled);
    void wifiEnabledChanged(bool wifiEnabled);
    void bluetoothEnabledChanged(bool bluetoothEnabled);
    void wwanEnabledChanged(bool wwanEnabled);
    void virtualKeyboardEnabledChanged(bool virtualKeyboardEnabled);
    void showText(const QString &icon, const QString &text);
```

Plasma 5 → Plasma 6 farkı: 6'da `powerManagementInhibitedChanged`,
`powerProfileChanged`, `screenBrightnessChanged`, `hide()` **eklendi**;
`osdProgress` sinyaline `maximumPercent` argümanı eklendi.

**Resim göstermenin yolu:** yok. `showText`'in ilk argümanı bir **ikon adı**
(freedesktop ikon teması) ya da mutlak dosya yolu; QML `icon` özelliğine
geçiliyor. `showProgress` **private**, D-Bus'a açılmıyor — dolayısıyla
yüzdeli/çubuklu OSD'yi doğrudan çağıramazsın; yalnız hazır sarmalayıcılar
(`brightnessChanged(i)`, `keyboardBrightnessChanged(i)`, `volumeChanged(i)`)
üzerinden, ki onların ikonları **sabit**.

### 4.4 Hazır hediye: `powerProfileChanged`

`[KAYNAK]` `shell/osd.cpp`, birebir:

```cpp
void Osd::powerProfileChanged(const QString &profile)
{
    QString icon;
    QString name;
    if (profile == u"power-saver") {
        icon = QStringLiteral("battery-profile-powersave");
        name = i18nc("Power profile was changed to power save mode, keep short", "Power Save Mode");
    } else if (profile == u"balanced") {
        icon = QStringLiteral("speedometer");
        name = i18nc("Power profile was changed to balanced mode, keep short", "Balanced Power Mode");
    } else if (profile == u"performance") {
        icon = QStringLiteral("battery-profile-performance");
        name = i18nc("Power profile was changed to performance mode, keep short", "Performance Mode");
    }
    showText(icon, name);
}
```

→ Bu, **ppd profil adlarını birebir kabul ediyor** (`power-saver` / `balanced` /
`performance`) ve **kullanıcının kendi dilinde**, KDE'nin kendi ikonlarıyla,
powerdevil'in gösterdiğiyle **birebir aynı** OSD'yi çıkarıyor.

`gud` KDE'de profil değiştirdiğinde bunu çağırırsa deneyim **yerli**
görünür — kullanıcı bizim uygulamamızın bir şey çizdiğini fark etmez bile.

**Uyarı:** Bilinmeyen bir profil adı verirsen (`quiet` gibi bizim iç adlarımız)
`icon` ve `name` **boş kalır** ve boş bir OSD çizilir. Ham `ppt` profil adlarını
**mutlaka** ppd adlarına eşle, ya da `showText`'i kendi metninle çağır.

### 4.5 KDE OSD — tam komutlar

```fish
# Kendi metnin (ikon adi + metin):
gdbus call --session \
  --dest org.kde.plasmashell \
  --object-path /org/kde/osdService \
  --method org.kde.osdService.showText \
  "battery-profile-performance" "Turbo · 80 W"

# busctl ile aynisi:
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService showText ss "speedometer" "Dengeli"

# KDE'nin YERLI guc profili OSD'si (ikon+metin+ceviri KDE'den gelir):
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService powerProfileChanged s "performance"

# Klavye aydinlatmasi yuzdesi (ilerleme cubuklu OSD, ikon sabit):
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService keyboardBrightnessChanged i 66

# OSD'yi erken kapat:
busctl --user call org.kde.plasmashell /org/kde/osdService \
  org.kde.osdService hide

# OSD olaylarini DINLEMEK (baskasi OSD gosterdiginde haberdar ol):
gdbus monitor --session --dest org.kde.plasmashell \
  --object-path /org/kde/osdService
# sinyaller: osdText(s icon, s text)  ve  osdProgress(s icon, i percent, i maxPercent, s additionalText)
```

Referans kullanım — powerdevil'in kendi çağrısı `[KAYNAK]`
`powerdevil/daemon/brightnessosdwidget.cpp`, birebir:

```cpp
namespace BrightnessOSDWidget
{
void show(int percentage, PowerDevil::BrightnessControlType type)
{
    QString method;
    if (type == PowerDevil::BrightnessControlType::Keyboard) {
        method = QLatin1String("keyboardBrightnessChanged");
    } else {
        method = QLatin1String("brightnessChanged");
    }

    QDBusMessage msg = QDBusMessage::createMethodCall(QStringLiteral("org.kde.plasmashell"),
                                                      QStringLiteral("/org/kde/osdService"),
                                                      QStringLiteral("org.kde.osdService"),
                                                      method);

    msg << percentage;

    QDBusConnection::sessionBus().asyncCall(msg);
}
}
```

→ **`asyncCall`** — yanıt beklenmiyor. Biz de öyle yapalım (`zbus`'ta
`no_reply` bayrağı ya da yanıtı beklemeden fire-and-forget).

### 4.6 **Net yargı: KDE'de OSD, GNOME'da elde edilenden çok daha iyi**

Görev bunu net söylememi istedi, söylüyorum:

> **KDE Plasma 6'da `org.kde.osdService.showText` ile elde ettiğin deneyim,
> GNOME'da `org.freedesktop.Notifications` ile elde edebileceğinin ÇOK
> ÜSTÜNDE.** Fark estetik değil, yapısal:
>
> 1. **Konum ve dikkat.** OSD ekranın **ortasında** belirir; bildirim GNOME'da
>    üstte, panelin altında, küçük. Tuşa basıp geri bildirim bekleyen kullanıcı
>    için ekran ortası doğru yerdir — G-Helper'ın Windows'ta yaptığı şey de tam
>    olarak budur.
> 2. **Birikme yok.** OSD **tekil bir nesnedir** (`m_osdObject`); ardışık
>    çağrılar aynı pencereyi günceller, `m_osdTimer->stop(); ...
>    m_osdTimer->start(m_timeout)` ile süre sıfırlanır. `replaces_id`
>    hokkabazlığı, kuyruk yönetimi, "aynı bildirim üç kez birikti" sorunu
>    **kavramsal olarak yok.**
> 3. **Geçmişi kirletmez.** OSD bildirim değildir; geçmiş, rozet, okunmadı
>    sayacı hiç devreye girmez.
> 4. **Rahatsız Etme'yi umursamaz.** OSD, bildirim filtresinden geçmez.
>    Oyun tam ekranken (KDE'de varsayılan DND tetikleyicisi!) bile görünür.
> 5. **Yerli görünür.** `powerProfileChanged` ile çıkan OSD, powerdevil'in
>    kendi OSD'siyle **aynı** — piksel piksel.
> 6. **Bedava.** Ne uzantı, ne paket, ne kullanıcı eylemi. `plasmashell` varsa
>    çalışır.
>
> GNOME'da bunların **hiçbiri** yok. GNOME'da elde edebileceğimiz en iyi şey
> `transient` bir bildirim: 4 saniye, panel altında, DND'de görünmez.
> **Bu bir eşitsizliktir ve belgelemeliyiz** — GNOME kullanıcısına "bu deneyimi
> tam istiyorsan bir Shell uzantısı gerekiyor" demek dürüst olan.

---

## 5. Ortak soyutlama önerisi

### 5.1 Arayüz

```rust
/// gu-core icinde; hicbir masaustune bagimli degil.
pub enum FeedbackKind {
    /// Profil degisti (ppd adi: "power-saver" | "balanced" | "performance")
    ProfileChanged { ppd_name: &'static str, label: String, detail: Option<String> },
    /// Genel bilgi: ikon adi + kisa metin
    Info { icon: String, text: String },
    /// Hata / uyari — KDE'de de bildirim olarak gider (OSD degil), urgency=critical
    Error { icon: String, summary: String, body: String },
}

pub trait Feedback: Send + Sync {
    fn show(&self, kind: FeedbackKind);
    /// tanilama icin
    fn backend_name(&self) -> &'static str;
}
```

### 5.2 Arka uç seçimi — masaüstü tespiti

Tespit **ortam değişkeninden değil, veriyolundan** yapılmalı (ortam değişkeni
yalan söyler: XDG_CURRENT_DESKTOP kullanıcı tarafından değiştirilebilir,
systemd user servisi ortamı devralmayabilir).

```
Sirali kontrol (gud baslangicinda + oturum degistiginde yeniden):

1. org.kde.plasmashell veriyolunda mi?                    -> KdeOsdFeedback
   busctl --user list | grep -q '^org.kde.plasmashell '
   (daha iyisi: org.freedesktop.DBus.NameHasOwner("org.kde.plasmashell"))

2. degilse -> FdoNotifyFeedback  (GNOME dahil herkes)

3. org.freedesktop.Notifications de yoksa -> NullFeedback (yalniz log)
```

`org.kde.plasmashell` isim sahipliği değiştiğinde
(`NameOwnerChanged` sinyali) arka ucu **yeniden seç** — plasmashell çökebilir,
kullanıcı oturum değiştirebilir.

### 5.3 Eşleme tablosu

| `FeedbackKind` | KDE arka ucu | GNOME/FDO arka ucu |
|---|---|---|
| `ProfileChanged` (ppd adı bilinen) | `osdService.powerProfileChanged(ppd_name)` | `Notify(transient, urgency=1, replaces_id, timeout=2000)` |
| `ProfileChanged` (özel etiket, ör. "Turbo 80 W") | `osdService.showText(icon, "Turbo · 80 W")` | aynı `Notify` |
| `Info` | `osdService.showText(icon, text)` | `Notify(transient)` |
| `Error` | **`Notify`** (OSD değil) + `urgency=2` + eylem düğmesi | `Notify` + `urgency=2` |

**Neden hata KDE'de de bildirim?** OSD 3-5 saniyede kaybolur ve kalıcı iz
bırakmaz. Hata görülmeli ve geçmişte kalmalı. **Hata için OSD kullanma.**

### 5.4 Her iki uçta gönderilen ortak hint kümesi

```
desktop-entry               = "gu606ax"           (iki tarafta da uygulama eslemesi)
transient                   = true                (profil/bilgi icin; hata icin FALSE)
urgency                     = 1                   (hata icin 2)
x-kde-user-action-feedback  = true                (KDE: DND atla, okundu isaretle)
x-kde-display-appname       = "GU606AX"           (KDE'de gorunen ad)
```

GNOME bilinmeyen `x-kde-*` hint'lerini sessizce yok sayıyor `[ÖLÇÜM: kaynak
okundu, `processFdoHints` karsiligi GNOME'da yok, tanınmayan hint'ler
`notification.set()`'e hiç ulaşmıyor]`.

### 5.5 Uygulama sırası

- **Faz 1'de sadece `FdoNotifyFeedback`** yaz (GNOME'da bugün test edilebilir).
  `Feedback` trait'ini baştan koy ki KDE arka ucu sonradan tek dosya olarak
  eklensin.
- **KDE arka ucu Faz 2 veya 3'te**, gerçek bir Plasma oturumunda (VM ya da ikinci
  oturum) test edilerek. **Test edilmeden gönderme** — `showText` çağrısı sessizce
  yutulabiliyor (`[OSD] Enabled=false`), yani "hata dönmedi" doğrulama sayılmaz.

---

## 6. Karar: tepsi ikonu geri gelsin mi?

### 6.1 r2 §4 Ç6 kararının dayanakları — bugün hangileri ayakta?

| r2'nin gerekçesi | Bugünkü durum | Ayakta mı? |
|---|---|---|
| "GNOME'un resmî `status-icons` uzantısı yalnız XEmbed (X11)" | Doğrulandı: `extension.js` `Shell.TrayManager` + `icon.wm_class` | **Evet** |
| "Çalışan şey üçüncü parti `appindicatorsupport`" | Doğru, ama **Arch `extra` deposunda** (`1:64-1`) ve v65 (2026-07-25), GNOME 51 desteği var | **Zayıfladı** |
| "libayatana GTK3 → GTK4 uygulamasına ikinci toolkit" | Doğrulandı (`depends: [... gtk3 ...]`) | **Evet — ama yalnız Python yolu için** |
| — | `ksni` 0.3.6, GTK yok, `zbus 5`, `gud` içinde | **r2'de tartılmamış** |
| "KDE SNI destekliyor" | Doğrulandı ve **daha güçlü**: `kded6` modülü, hep açık | **Evet, güçlendi** |

**Ayrılan nokta:** r2 tepsiyi **Python/GTK4 GUI'ye** eklemek üzerinden
tartışmış; oysa doğru yer `gud`'un içi ve doğru araç `ksni`. `ksni` yolunda
GTK3 sorunu **hiç yok**.

### 6.2 Karar

> **Tepsi ikonu geri gelsin — `gud` içinde, `ksni` 0.3.6 ile, yapılandırmadan
> açılıp kapanabilir, VARSAYILAN KAPALI, ve asla birincil arayüz değil.**

**Gerekçe:**

1. **KDE'de bu bir eksiklik olur.** Plasma kullanıcısı sistem tepsisinden kontrol
   bekler; SNI orada çekirdek altyapıdır, kurulum gerektirmez. Tepsisiz bir
   Plasma uygulaması "yarım" hissettirir.
2. **Maliyet düşük.** `ksni` `zbus 5` üzerinde; `gud` zaten `zbus` taşıyorsa
   yeni ağır bağımlılık yok. Kod yaklaşık 120 satır.
3. **Başarısızlık zararsız.** GNOME'da uzantı yoksa `spawn()` `Err(Watcher(...))`
   veya `Err(WontShow)` döner; `gud` bunu log'lar ve devam eder. Kullanıcı
   hiçbir şey kaybetmez.
4. **Varsayılan kapalı**, çünkü GNOME masaüstü tasarım felsefesiyle çelişiyor ve
   çoğu GNOME kullanıcısında hiç görünmeyecek. `gu yapilandirma tepsi=acik`
   ya da GUI'de bir anahtar ile açılsın. `CIKARIM:` KDE algılanırsa
   varsayılanı **açık** yapmak da savunulabilir — ama ilk sürümde iki masaüstünde
   de kapalı başlamak daha az sürpriz üretir.
5. **`ItemIsMenu` verme (yani `false` bırak).** KDE'de sol tık pencereyi açar
   (doğru davranış); GNOME'da zaten menü açılır. Menüde her koşulda
   **"Pencereyi aç"** girdisi bulunsun.

### 6.3 GNOME'da kullanıcıdan uzantı kurmasını istemek kabul edilebilir mi?

**Evet — ama bu şartlarla:**

- **Zorunlu değil.** Uygulama uzantısız tam işlevli çalışır. Tepsi ikonu
  "isterseniz" özelliğidir.
- **Kurulum tek `pacman` satırı olarak sunulur**, extensions.gnome.org
  yönlendirmesi olarak **değil**:
  ```fish
  sudo pacman -S gnome-shell-extension-appindicator
  gnome-extensions enable appindicatorsupport@rgcjonas.gmail.com
  # Wayland: cikis yapip tekrar giris gerekiyor
  ```
- **Kendiliğinden kurmaya çalışma, gsettings'e dokunma.** `gud`
  `enabled-extensions` listesini **yazmaz** (r2'nin "sessiz otomasyon yapma"
  ilkesi burada da geçerli).
- **Mesaj yalnız kullanıcı tepsiyi açmaya çalışırsa** gösterilir; açılışta
  uyarı çıkmaz. GUI'de: *"Tepsi ikonu bu masaüstünde bir uzantı gerektiriyor.
  Kurmak için: `sudo pacman -S gnome-shell-extension-appindicator`"* + kopyala
  düğmesi.
- **Tepsinin GNOME'daki gerçek alternatifi tepsi değil**, GNOME'un kendi
  Quick Settings güç kipi düğmesidir (r2 §4.3-B ile `gud` zaten ppd üzerinden
  ona bağlı). GNOME kullanıcısına **önce onu göster**, tepsiyi ikinci sırada
  öner. Bu, r2'nin özündeki doğru içgörüydü ve **korunmalı**.

### 6.4 Ne YAPMAYACAĞIZ

- Python/GTK4 GUI'ye `AyatanaAppIndicator3` **eklemeyeceğiz** (GTK3 = ikinci
  toolkit).
- `tray-icon` crate'i **kullanmayacağız** (Linux'ta `gtk` + `libxdo` +
  `libappindicator` istiyor — `ksni`'den çok daha ağır).
- Ayrı bir "tepsi yardımcısı" süreç **yazmayacağız** (§2.3).
- Tepsiyi **birincil** arayüz yapmayacağız; tepsi olmadan da her şey erişilebilir
  olacak.
- Tooltip'i **tek bilgi kaynağı** yapmayacağız (GNOME uzantısı ToolTip'i XML'den
  çıkarmış).

---

## 7. r2 (00-STRATEJI.md) üzerindeki etkiler

| # | r2'de ne yazıyor | Ne olmalı |
|---|---|---|
| 1 | §4 Ç6: **"Tepsi ikonu — Kaldırıldı"** (satır 189) | **"Tepsi ikonu — OPSİYONEL, `gud` içinde `ksni` 0.3.6, varsayılan kapalı, birincil arayüz değil"**. Gerekçe tablosundaki "libayatana GTK3" sütunu yalnız *Python yolu için* geçerli olarak daraltılmalı; `ksni` yolu ayrı satır. |
| 2 | §Reddedilen: **"`notify-rust` 4.18 — AL"** ve gerekçe *"`org.gnome.Shell.ShowOSD` üç isimlik allow-list ile kapalı"* (satır 213) | Karar aynı kalır ama gerekçe **masaüstüne koşullanmalı**: "GNOME'da tek yol; **KDE'de `org.kde.osdService.showText` tercih edilir** (korumasız, ekran ortası, birikmez)". |
| 3 | §"Bildirim: `notify-send`/`notify-rust`, `replaces_id` + `transient`" (satır 527-529) | Aynen kalır, **üç ekleme**: (a) `x-kde-user-action-feedback` hint'i her zaman gönderilecek; (b) `expire_timeout` **KDE'de anlamlı** (GNOME yok sayıyor) → 2000 ms verilecek; (c) **KDE `ExcessNotificationGeneration` hatası yutulacak** (1 sn içinde birebir aynı bildirim reddediliyor). |
| 4 | §"Tepsi ikonu YOK (§4 Ç6). Portal istemcisi GUI'de, `gud`'da değil" (satır 659) | İlk cümle §7.1'e göre değişir. İkinci cümle **aynen kalır** — tepsi `gud`'da, portal GUI'de; çelişki yok. |
| 5 | §10 Faz 5+: **"(d) Gerçek GNOME OSD'si — isteğe bağlı Shell uzantısı"** (satır 749) | **Aynen kalır ve önemi artar** — çünkü artık KDE'de OSD'nin ne kadar iyi olduğunu biliyoruz; GNOME'daki boşluk ölçülebilir hâle geldi. Ayrıca yeni bir madde: **"(e) KDE OSD arka ucu"** — Faz 2/3'e, gerçek Plasma oturumunda test şartıyla. |
| 6 | §Reddedilenler tablosu: "Tepsi (SNI) ikonu" ve "Kendi OSD penceresi" satırları (satır 799-800) | "Tepsi (SNI) ikonu" satırı **reddedilenlerden çıkarılıp** "koşullu kabul"e taşınmalı. "Kendi OSD penceresi" satırı **aynen kalır** (mutter'da layer-shell yok — bu KDE'de de gereksiz, çünkü `osdService` var). |

**Yeni bir §: "Masaüstü adaptör katmanı — geri bildirim"** açılmalı ve §5'teki
`Feedback` trait'i oraya konmalı. Kısayol (Ç1) ve 60 Hz (Ç2) adaptörleriyle
**aynı desen**: tespit veriyolundan, arka uç değiştirilebilir, ortak kod tek.

---

## 8. Açık sorular

1. **`org.kde.osdService.showText` gerçek bir Plasma 6 oturumunda test edilmedi.**
   Kaynak kodu açık ve net ama `[ÖLÇÜM]` yok. Plasma 6.4/6.5'te `Enabled`
   varsayılanının hâlâ `true` olduğu ve QML paketinin bulunduğu doğrulanmalı.
2. **`x-kde-user-action-feedback` hint'i `s` veya `i` tipinde gönderildiğinde
   KDE'nin `QVariant::toBool()`'u beklendiği gibi davranıyor mu?** Qt
   semantiğinden çıkarım yapıldı, ölçülmedi. `zbus` ile gerçek `b` göndermek
   riski sıfırlar.
3. **KDE'de `Notify` yanıtındaki `ExcessNotificationGeneration` hatası
   `notify-rust` tarafından hangi `Error` varyantına eşleniyor?** Ölçülmedi.
   Yakalama kodu yazarken tüm `Err` yollarının yutulduğundan emin ol.
4. **KDE'nin System Tray plasmoidi panelde yoksa** (kullanıcı sildiyse)
   SNI öğemiz hiçbir yerde görünmez ama `RegisterStatusNotifierItem` **başarılı**
   döner (`IsStatusNotifierHostRegistered` sabit `true`). Yani KDE'de "tepsi
   gerçekten görünüyor mu" sorusunun programatik cevabı **yok**. `CIKARIM`
   doğrulanmalı.
5. **GNOME uzantısının `Status = NeedsAttention` davranışı** (dikkat ikonu,
   yanıp sönme) okunmadı. KDE'de `PulseAnimation.qml` var; GNOME'da karşılığı
   belirsiz.
6. **`gud` systemd user servisi olarak plasmashell'den önce başlarsa**
   `org.kde.plasmashell` veriyolunda henüz yoktur → arka uç yanlış seçilir.
   `NameOwnerChanged` aboneliği bunu çözer ama akış tasarlanıp test edilmeli.

---

## 9. Kaynaklar

**KDE kaynak kodu** (github.com/KDE aynaları, hepsi 2026-07-31'de `master`'dan
`curl` ile ham olarak çekildi):

- https://raw.githubusercontent.com/KDE/plasma-workspace/master/shell/osd.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/shell/osd.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/v5.27.11/shell/osd.h (Plasma 5 farkı)
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/statusnotifierwatcher/statusnotifierwatcher.json
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/statusnotifieritemsource.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/systemtraymodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/systemtraysettings.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/main.xml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/qml/StatusNotifierItem.qml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/systemtray/CMakeLists.txt
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/server_p.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notification.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notification.h
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/settings.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/notificationfilterproxymodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/abstractnotificationsmodel.cpp
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/plasmanotifyrc
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/libnotificationmanager/kcfg/donotdisturbsettings.kcfg
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/notifications/NotificationPopup.qml
- https://raw.githubusercontent.com/KDE/plasma-workspace/master/applets/notifications/global/Globals.qml
- https://raw.githubusercontent.com/KDE/kstatusnotifieritem/master/src/org.kde.StatusNotifierItem.xml
- https://raw.githubusercontent.com/KDE/kstatusnotifieritem/master/src/org.kde.StatusNotifierWatcher.xml
- https://raw.githubusercontent.com/KDE/powerdevil/master/daemon/brightnessosdwidget.cpp
- https://invent.kde.org/plasma/plasma-workspace (üst kaynak; `-/raw/master/...` yolları 404 verdi, GitHub aynası kullanıldı)

**GNOME kaynak kodu:**

- `[YEREL/ÖLÇÜM]` `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/notificationDaemon.js`
- `[YEREL/ÖLÇÜM]` `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/messageTray.js`
- https://raw.githubusercontent.com/GNOME/gnome-shell-extensions/main/extensions/status-icons/extension.js
- https://gitlab.gnome.org/GNOME/gnome-shell/-/raw/main/js/ui/shellDBus.js (`ShowOSD` allow-list; arşiv 09 §E.4'ten alıntı)

**GNOME AppIndicator uzantısı:**

- https://github.com/ubuntu/gnome-shell-extension-appindicator
- https://raw.githubusercontent.com/ubuntu/gnome-shell-extension-appindicator/master/metadata.json (shell-version 45..51)
- https://api.github.com/repos/ubuntu/gnome-shell-extension-appindicator/releases (v65, 2026-07-25)
- https://raw.githubusercontent.com/ubuntu/gnome-shell-extension-appindicator/master/README.md
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://extensions.gnome.org/extension/1301/ubuntu-appindicators/ (Ubuntu'nun ad rezervasyonu)
- `[YEREL/ÖLÇÜM]` `~/.local/share/gnome-shell/extensions/appindicatorsupport@rgcjonas.gmail.com/` — `interfaces-xml/StatusNotifierItem.xml`, `indicatorStatusIcon.js`, `appIndicator.js`

**Rust crate'leri:**

- https://crates.io/api/v1/crates/ksni (0.3.6, 2026-07-15, 1 120 896 indirme)
- https://raw.githubusercontent.com/iovxw/ksni/master/Cargo.toml
- https://raw.githubusercontent.com/iovxw/ksni/master/src/lib.rs
- https://raw.githubusercontent.com/iovxw/ksni/master/src/tray.rs
- https://raw.githubusercontent.com/iovxw/ksni/master/src/compat.rs
- https://docs.rs/ksni/latest/ksni/
- https://crates.io/api/v1/crates/notify-rust (4.18.0, 2026-06-16)
- https://raw.githubusercontent.com/hoodie/notify-rust/main/src/hints.rs
- https://lib.rs/crates/tray-icon (reddedilen alternatif)

**Paketleme:**

- https://archlinux.org/packages/extra/any/gnome-shell-extension-appindicator/json/ (epoch 1, 64-1, 2026-03-24)
- https://archlinux.org/packages/extra/x86_64/libayatana-appindicator/json/ (0.6.0-1, 2026-06-20, `depends` içinde `gtk3`)
- https://archlinux.org/packages/extra/x86_64/libayatana-appindicator/files/json/ (`AyatanaAppIndicator3-0.1.typelib`)

**Spesifikasyon:**

- https://www.freedesktop.org/wiki/Specifications/StatusNotifierItem/
- https://specifications.freedesktop.org/notification-spec/latest/hints.html
- https://specifications.freedesktop.org/systemtray-spec/0.4/ (eski XEmbed, yalnız tarihsel)

**Bu makinede yapılan ölçümler (2026-07-31):**

```
gnome-shell --version                                          -> GNOME Shell 50.3
gsettings get org.gnome.shell enabled-extensions
gsettings get org.gnome.desktop.notifications show-banners      -> true
gsettings --schemadir .../schemas list-recursively org.gnome.shell.extensions.appindicator
busctl --user list | grep -i notif
busctl --user list | grep StatusNotifier
busctl --user introspect org.freedesktop.Notifications /org/freedesktop/Notifications
busctl --user call ... GetCapabilities                          -> actions body body-markup icon-static persistence sound
busctl --user call ... GetServerInformation                     -> "gnome-shell" "GNOME" "50.3" "1.2"
busctl --user introspect org.kde.StatusNotifierWatcher /StatusNotifierWatcher
busctl --user introspect org.gnome.Shell /org/gnome/Shell org.gnome.Shell
busctl --user call org.gnome.Shell /org/gnome/Shell org.gnome.Shell ShowOSD 'a{sv}' 2 label s "gu test" level d 0.5
                                                                -> Call failed: Access denied
pacman -Ss appindicator ; pacman -Q libayatana-appindicator
ls /usr/lib/girepository-1.0/ | grep -iE "ayatana|appind|dbusmenu"
python3 -c "import gi; gi.require_version('AyatanaAppIndicator3','0.1')"  -> Namespace not available
```

**Hiçbir bildirim gönderilmedi, hiçbir gsettings/dconf anahtarı yazılmadı,
hiçbir paket kurulmadı.** Tek yan etkili görünen çağrı `ShowOSD` idi ve
`Access denied` ile reddedildi — ekranda hiçbir şey çizilmedi.
