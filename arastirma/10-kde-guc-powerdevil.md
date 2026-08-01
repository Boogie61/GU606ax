# 10 — KDE PowerDevil güç profili mimarisi ve `power-profiles-daemon` ile ilişkisi

**Tarih:** 2026-07-31 gece
**Makine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · **yalnız GNOME/Wayland kurulu**
**Görev:** masaüstü adaptör katmanı için KDE tarafını çıkarmak

> ## Kanıt sınıfı kuralı — bu belgede zorunlu
>
> | etiket | anlamı |
> |---|---|
> | `[ÖLÇÜM]` | bu makinede bu gece komut çalıştırılarak alındı. **Yalnız GNOME/ppd/UPower/asusd/pacman tarafı.** |
> | `[KAYNAK]` | KDE/ppd/tuned kaynak kodundan birebir okundu, commit/dosya/satır verildi |
> | `[BELGE]` | resmî belge, bug tracker, sürüm notu |
> | `[ÇIKARIM]` | kaynak koddan mantıkla türetildi, **çalıştırılarak doğrulanmadı** |
>
> **KDE Plasma bu makinede KURULU DEĞİLDİR.** Bu belgedeki hiçbir KDE davranışı
> "ölçüldü" değildir. KDE tarafının tamamı `[KAYNAK]`, `[BELGE]` veya `[ÇIKARIM]`dır.
> Kullanılan ağaç: `invent.kde.org/plasma/powerdevil` **master HEAD `54eded2`,
> 2026-07-30**, `PROJECT_VERSION = 6.7.80`; sürüm dalları `Plasma/6.0 … Plasma/6.7`
> ayrıca ayrı ayrı çekildi.

---

## Özet

**Bir cümle:** PowerDevil güç profili konusunda **sıfır donanım kodu içerir**;
`platform_profile`, `asus`, `tuned` kelimeleri kod tabanında **hiç geçmez**;
yaptığı tek şey `org.freedesktop.UPower.PowerProfiles` system-bus adına bağlanıp
onu session-bus'ta `org.kde.Solid.PowerManagement.Actions.PowerProfile` olarak
yeniden yayınlamaktır — yani KDE için ppd **tek ve zorunlu** kapıdır.

On iki madde:

1. **Bus adı sürüme bağlı.** Plasma **6.2 ve öncesi yalnız `net.hadess.PowerProfiles`**,
   Plasma **6.3+ yalnız `org.freedesktop.UPower.PowerProfiles`** konuşur. Geçiş
   commit'i `223b927a` (2024-09-13), 6.2 dalı kesildikten sonra master'a girdi.
   İki adı birden dinleyen bir sürüm **yok** — devralma yaparsan **iki adı da**
   sahiplenmelisin (ppd 0.30 ve tuned-ppd da öyle yapıyor).
2. **PowerDevil ppd'nin sadece 5 property'sini okur:** `ActiveProfile`, `Profiles`,
   `PerformanceInhibited`, `PerformanceDegraded`, `ActiveProfileHolds`.
   `Version`, `Actions`, `ActionsInfo`, `BatteryAware`, `SetActionEnabled`
   **hiç okunmaz/çağrılmaz.**
3. **Profil eşlemesi İSİMLE yapılır, SIRA yalnız iki yerde önemlidir:**
   (a) `Meta+B` / `Key_Battery` kısayolunun profil döngüsü, (b) tepsi ikonunda
   **fare tekerleği**. Slider ve KCM açılır listesi KDE'nin kendi sabit
   `[power-saver, balanced, performance]` dizisini kullanır, sıradan etkilenmez.
   **NixOS#482325 kaynak koddan doğrulandı ve daraltıldı.**
4. **`Driver` anahtarı tek bir yerde kritik:** `Profiles`'ın **ilk** elemanının
   `Driver` değeri `"placeholder"` ise PowerDevil profil listesini **tamamen boşaltır**.
5. **ppd yoksa KDE düğmeyi gizlemez, açıklama metni gösterir.** GNOME'un
   `this.visible = g_name_owner !== null` davranışının KDE karşılığı yoktur;
   KDE üç ayrı metinden birini basar (TLP kurulu / ppd kurulu ama profil yok /
   ppd hiç yok). **Bu, GNOME'daki "düğme yok olur" tuzağının KDE'de olmadığı,
   ama yerine "kullanıcıya paket kurdurmaya çalışan yanlış metin" tuzağının
   olduğu anlamına gelir.**
6. **PowerDevil'in TuneD desteği YOKTUR.** Fresh clone üzerinde
   `grep -rin tuned --include=*.cpp,h,qml,json,kcfg` → **0 sonuç**. TuneD yalnız
   `tuned-ppd`'nin ppd bus adını sahiplenmesiyle çalışır. Plasma 6.2+ "tuned desteği"
   diye bir şey eklenmedi; eklenen şey tuned-ppd'nin **yeni bus adını almasıydı**
   (tuned PR #684).
7. **`isTlpInstalled` TuneD değil TLP'dir** — `QStandardPaths::findExecutable("tlp")`.
   Yalnız bir bilgi metni için kullanılır, hiçbir işlevsel etkisi yoktur.
8. **`ActiveProfileHolds` KDE'de kullanıcıya GÖSTERİLİR** ve `ApplicationId`
   `KService::serviceByStorageId(ApplicationId + ".desktop")` ile insanca isme +
   ikona çevrilir. GNOME Shell Quick Settings holds'u **hiç göstermez**
   (gnome-control-center gösterir). → **gud'un hold'u KDE'de görünür, GNOME
   tepsisinde görünmez.** Adaptörün bilmesi gereken asimetri budur.
9. **Şarj eşiği KDE'de VAR ve doğrudan sysfs'e yazar.** `chargethresholdhelper`
   KAuth root yardımcısı `/sys/class/power_supply/*/charge_control_start_threshold`,
   `charge_control_end_threshold` ve `charge_types` düğümlerine yazar. **Bu
   makinede aynı düğüme asusd de yazıyor (`xyz.ljones` `ChargeControlEndThreshold`)
   ve UPower 1.91.3 de yazıyor (`EnableChargeThreshold`)** → üç yazıcı.
10. **KDE şarj eşiğini boot'ta yeniden uygulamıyor** (bug 450551, **CONFIRMED,
    2026-06-29 itibarıyla düzeltilmemiş**). Anlaşılan çözüm UPower'a devretmek.
    UPower 1.90.5+ her boot'ta yazıyor. **[ÖLÇÜM]** bu makinede UPower 1.91.3
    `ChargeThresholdEnabled=true`, `ChargeEndThreshold=80`, `ChargeStartThreshold=75`.
11. **PowerDevil'in AC/pil profiline bağlı "Switch to power profile" ayarı var**
    ve **varsayılanı boş** (= "Leave unchanged"). Kullanıcı doldurursa her AC/pil
    geçişinde PowerDevil ppd profilini **zorla değiştirir** — gud köprüsünün en
    olası çakışma kaynağı budur.
12. **CachyOS'ta `tuned-cachy-ppd` paketi `power-profiles-daemon` ile
    `Provides`+`Conflicts`.** **[ÖLÇÜM]** paket indirildi ve açıldı: içindeki
    `/etc/tuned/ppd.conf` sırası **doğru** (`power-saver, balanced, performance`),
    yani NixOS'un sıra hatası CachyOS'ta kutudan çıkmaz — ama kullanıcı dosyayı
    düzenleyip sırayı bozarsa KDE'de tekerlek yönü ters döner.

---

## 0. Ölçülen taraf — ham çıktılar

Bu bölümdeki her şey `[ÖLÇÜM]`, 2026-07-31 gecesi.

### 0.1 Bu makinede ppd 0.30'un tam D-Bus yüzü

```
$ busctl --system introspect org.freedesktop.UPower.PowerProfiles \
        /org/freedesktop/UPower/PowerProfiles
NAME                                 TYPE      SIGNATURE RESULT/VALUE       FLAGS
org.freedesktop.DBus.Introspectable  interface -         -                  -
.Introspect                          method    -         s                  -
org.freedesktop.DBus.Peer            interface -         -                  -
.GetMachineId                        method    -         s                  -
.Ping                                method    -         -                  -
org.freedesktop.DBus.Properties      interface -         -                  -
.Get                                 method    ss        v                  -
.GetAll                              method    s         a{sv}              -
.Set                                 method    ssv       -                  -
.PropertiesChanged                   signal    sa{sv}as  -                  -
org.freedesktop.UPower.PowerProfiles interface -         -                  -
.HoldProfile                         method    sss       u                  -
.ReleaseProfile                      method    u         -                  -
.SetActionEnabled                    method    sb        -                  -
.Actions                             property  as        1 "trickle_charge" emits-change
.ActionsInfo                         property  aa{sv}    3 3 "Name" s "trickle_charge" "Description" s "Configure power supply to trickle charge" "Enabled" … emits-change
.ActiveProfile                       property  s         "performance"      emits-change writable
.ActiveProfileHolds                  property  aa{sv}    0                  emits-change
.BatteryAware                        property  b         true               emits-change writable
.PerformanceDegraded                 property  s         ""                 emits-change
.PerformanceInhibited                property  s         ""                 emits-change
.Profiles                            property  aa{sv}    3 4 "Profile" s "power-saver" … emits-change
.Version                             property  s         "0.30"             emits-change
.ProfileReleased                     signal    u         -                  -
```

`Profiles` özelliğinin tamamı:

```
$ busctl --system get-property org.freedesktop.UPower.PowerProfiles \
        /org/freedesktop/UPower/PowerProfiles \
        org.freedesktop.UPower.PowerProfiles Profiles
aa{sv} 3 \
 4 "Profile" s "power-saver" "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple" \
 4 "Profile" s "balanced"    "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple" \
 4 "Profile" s "performance" "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple"
```

**Sıra `power-saver, balanced, performance`. `Driver` = `"multiple"`.**
Yeni `CpuDriver`/`PlatformDriver` anahtarları ppd 0.30'da var; **PowerDevil
bunları okumaz**, yalnız eski `Driver` anahtarına bakar (§1.4).

### 0.2 Bus adı sahipliği

```
$ busctl list --system | grep -Ei "PowerProfiles|tuned|ljones|asus"
:1.30                                   1011 asusd           root  :1.30  asusd.service
:1.31                                   1011 asusd           root  :1.31  asusd.service
:1.32                                   1051 asus-shutdown   root  :1.32  asus-shutdown.service
:1.75                                   2544 gdbus           root  :1.75  asus-ppd-izle.service
net.hadess.PowerProfiles                2421 power-profiles- root  :1.71  power-profiles-daemon.service
org.freedesktop.UPower.PowerProfiles    2421 power-profiles- root  :1.71  power-profiles-daemon.service
xyz.ljones.Asusd                        1011 asusd           root  :1.30  asusd.service
```

**ppd 0.30 iki adı birden sahipleniyor** (aynı PID 2421). Bu, Plasma 6.2 ve
öncesinin de, 6.3+'ın da aynı daemon'u bulması demek.

### 0.3 Kurulu paketler ve CachyOS'un TuneD alternatifi

```
$ pacman -Q power-profiles-daemon asusctl
power-profiles-daemon 0.30-3
asusctl 6.3.10-1
$ pacman -Q tuned tuned-ppd
hata: 'tuned' paketi bulunamadı
hata: 'tuned-ppd' paketi bulunamadı

$ pacman -Ss '^tuned'
cachyos/tuned-cachy 2.27.0-3
cachyos/tuned-cachy-ppd 2.27.0-3
extra/tuned 2.27.0-1
extra/tuned-ppd 2.27.0-1

$ pacman -Si cachyos/tuned-cachy-ppd
İsim          : tuned-cachy-ppd
Sürüm         : 2.27.0-3
Sağlananlar   : tuned-ppd  power-profiles-daemon
Bağımlılıkları: tuned-cachy  python-pyinotify
Çakışıyor     : tuned-ppd  power-profiles-daemon
İnşa Tarihi   : Cts 11 Nis 2026 10:18:40
```

```
$ systemctl list-unit-files | grep -Ei "power-profiles|tuned|asusd"
asusd.service                  static    -
power-profiles-daemon.service  disabled  disabled
```

`power-profiles-daemon.service` **disabled ama çalışıyor** → D-Bus etkinleştirme
ile ayağa kalkıyor. Bu, `activatableServiceNames()` kontrolünün (§1.3) neden
kritik olduğunu gösteriyor.

### 0.4 Şarj eşiği — üç yazıcı, tek düğüm

```
$ ls /sys/class/power_supply/
ACAD  BAT1  ucsi-source-psy-USBC000:001  ucsi-source-psy-USBC000:002

$ cat /sys/class/power_supply/BAT1/charge_control_end_threshold
80
# charge_control_start_threshold   → YOK
# charge_types                     → YOK  (yalnız ucsi-source-psy'de charge_type var)
```

```
$ busctl --system introspect org.freedesktop.UPower \
        /org/freedesktop/UPower/devices/battery_BAT1 | grep -i charge
.EnableChargeThreshold              method    b         -      -
.ChargeCycles                       property  i         -1     emits-change
.ChargeEndThreshold                 property  u         80     emits-change
.ChargeStartThreshold               property  u         75     emits-change
.ChargeThresholdEnabled             property  b         true   emits-change
.ChargeThresholdSettingsSupported   property  u         0      emits-change
.ChargeThresholdSupported           property  b         true   emits-change
.IsRechargeable                     property  b         true   emits-change

$ upower --version
UPower client version 1.91.3
UPower daemon version 1.91.3
```

```
$ busctl --system introspect xyz.ljones.Asusd /xyz/ljones | grep -i charge
.OneShotFullCharge                  method    -   -    -
.ChargeControlEndThreshold          property  y   80   emits-change writable
```

**Üç ayrı sahip aynı `charge_control_end_threshold` düğümünü yönetiyor:**
asusd (`xyz.ljones.ChargeControlEndThreshold`), UPower 1.91.3
(`EnableChargeThreshold` + kendi kalıcılığı) ve — KDE kurulursa —
PowerDevil'in KAuth yardımcısı (§4.1). Dikkat: pil **BAT1**, BAT0 değil;
ve `charge_control_start_threshold` **yok** — UPower'ın raporladığı
`ChargeStartThreshold=75` kernel'den değil UPower'ın kendi hesabından geliyor.

### 0.5 GNOME tarafı — karşılaştırma tabanı

```
$ gnome-shell --version
GNOME Shell 50.3
$ gsettings list-recursively org.gnome.settings-daemon.plugins.power | grep profile
org.gnome.settings-daemon.plugins.power power-saver-profile-on-low-battery true
```

GNOME'un okuduğu arayüz XML'i (gresource'tan çıkarıldı) ppd 0.30'dan **eski**:
`BatteryAware`, `SetActionEnabled`, `ActionsInfo` **yok**; içindeki liste
`HoldProfile`, `ReleaseProfile`, `ProfileReleased`, `ActiveProfile`,
`PerformanceInhibited`, `PerformanceDegraded`, `Profiles`, `Actions`,
`ActiveProfileHolds`, `Version`.

```bash
gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource \
  /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml
```

→ **KDE'nin `daemon/actions/bundled/org.freedesktop.UPower.PowerProfiles.xml`
dosyası ile GNOME'un gresource'undaki XML pratikte AYNI** (§1.6'daki tam metin).
İki masaüstü de ppd 0.20 dönemi API'sini hedefliyor. **Bu, ortak soyutlama için
en iyi haber: hedeflenmesi gereken yüzey tek ve dar.**

---

## 1. PowerDevil ppd'yi nasıl kullanıyor

Tek dosya: `daemon/actions/bundled/powerprofile.cpp` (+`.h`). Eklenti kimliği
`PowerProfile`, `powerdevil/action` eklenti ad alanında.

### 1.1 Bus adı ve yol — sürüme göre

`[KAYNAK]` `daemon/actions/bundled/powerprofile.cpp`, master:

```cpp
static const QString activeProfileProperty = QStringLiteral("ActiveProfile");
static const QString profilesProperty = QStringLiteral("Profiles");
static const QString performanceInhibitedProperty = QStringLiteral("PerformanceInhibited");
static const QString performanceDegradedProperty = QStringLiteral("PerformanceDegraded");
static const QString profileHoldsProperty = QStringLiteral("ActiveProfileHolds");

static const QString ppdName = QStringLiteral("org.freedesktop.UPower.PowerProfiles");
static const QString ppdPath = QStringLiteral("/org/freedesktop/UPower/PowerProfiles");
```

Dal dal doğrulama `[KAYNAK]`:

| dal | `ppdName` | `ppdPath` |
|---|---|---|
| `Plasma/6.1` | `net.hadess.PowerProfiles` | `/net/hadess/PowerProfiles` |
| `Plasma/6.2` | `net.hadess.PowerProfiles` | `/net/hadess/PowerProfiles` |
| `Plasma/6.3` | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |
| `Plasma/6.4` | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |
| `Plasma/6.7` / master | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |

Geçiş commit'i `[KAYNAK]` — `223b927a`, **2024-09-13**,
_"daemon/actions/powerprofile: Use the new D-Bus names for p-p-d"_. Diff'in
özü:

```diff
-static const QString ppdName = QStringLiteral("net.hadess.PowerProfiles");
-static const QString ppdPath = QStringLiteral("/net/hadess/PowerProfiles");
+static const QString ppdName = QStringLiteral("org.freedesktop.UPower.PowerProfiles");
+static const QString ppdPath = QStringLiteral("/org/freedesktop/UPower/PowerProfiles");
```
```diff
-        if (QDBusConnection::systemBus().interface()->isServiceRegistered(QStringLiteral("net.hadess.PowerProfiles"))) {
+        if (QDBusConnection::systemBus().interface()->isServiceRegistered(QStringLiteral("org.freedesktop.UPower.PowerProfiles"))) {
```
Aynı commit XML'e `Version` property'sini de ekledi (ama **okunmuyor**, §1.2).

Aynı commit `daemon/dbus/net.hadess.PowerProfiles.xml`'i sildi;
depoda hâlâ **öksüz bir `net.hadess.PowerProfiles.xml.license` dosyası duruyor**
— eski adın izi.

> **Bu, tuned PR #684'ün ("tuned-ppd: Support the new UPower PPD namespace")
> neden Plasma 6.3'ten önce yetişmek zorunda olduğunu birebir açıklıyor.**
> PR yorumu: _"Plasma 6.3 release needs this change to properly detect that
> tuned-ppd is installed"_ — çünkü 6.3 artık `net.hadess`'e bakmıyor.

### 1.2 PowerDevil'in okuduğu ve OKUMADIĞI property'ler

`[KAYNAK]` `PowerProfile::readProperties()` — sadece beş anahtar:

```cpp
void PowerProfile::readProperties(const QVariantMap &properties)
{
    if (properties.contains(activeProfileProperty)) {
        QString newCurrentProfile = properties[activeProfileProperty].toString();
        if (m_currentProfile != newCurrentProfile) {
            m_currentProfile = newCurrentProfile;
            Q_EMIT currentProfileChanged(m_currentProfile);
        }
    }

    if (properties.contains(profilesProperty)) {
        QList<QVariantMap> profiles;
        properties[profilesProperty].value<QDBusArgument>() >> profiles;
        QStringList newProfileChoices;
        if (!profiles.isEmpty() && profiles.first()[QStringLiteral("Driver")] != QLatin1String("placeholder")) {
            std::transform(profiles.cbegin(), profiles.cend(), std::back_inserter(newProfileChoices), [](const QVariantMap &dict) {
                return dict[QStringLiteral("Profile")].toString();
            });
        }
        if (m_profileChoices != newProfileChoices) {
            m_profileChoices = newProfileChoices;
            Q_EMIT profileChoicesChanged(m_profileChoices);
        }
    }

    if (properties.contains(performanceInhibitedProperty)) { /* m_performanceInhibitedReason */ }
    if (properties.contains(performanceDegradedProperty))  { /* m_degradationReason */ }
    if (properties.contains(profileHoldsProperty))         { /* m_profileHolds */ }
}
```

Başlangıçta bir `GetAll` yapılıyor, sonrası `PropertiesChanged` ile besleniyor:

```cpp
auto watcher = new QDBusPendingCallWatcher(m_powerProfilesPropertiesInterface->GetAll(m_powerProfilesInterface->interface()));
connect(watcher, &QDBusPendingCallWatcher::finished, this, [this, watcher] {
    watcher->deleteLater();
    QDBusPendingReply<QVariantMap> reply = *watcher;
    if (watcher->isError()) {
        return;
    }
    readProperties(reply.value());
});
```

```cpp
void PowerProfile::propertiesChanged(const QString &interface, const QVariantMap &changed, const QStringList &invalidated)
{
    Q_UNUSED(invalidated)
    if (interface != m_powerProfilesInterface->interface()) {
        return;
    }
    readProperties(changed);
}
```

**Kritik iki nokta:**

- `invalidated` listesi **yok sayılıyor** (`Q_UNUSED`). Bir sahte-ppd
  property'yi `invalidated` olarak bildirirse KDE hiçbir şey görmez.
  → **`PropertiesChanged` sinyalinde değerleri `changed` map'inde göndermek
  ZORUNLU**, `invalidated` yolu KDE'de ölü.
- `GetAll` hata verirse **sessizce döner**, tekrar denemez. Yeniden deneme yok.

**Okunmayanlar:** `Version`, `Actions`, `ActionsInfo`, `BatteryAware`.
**Çağrılmayanlar:** `SetActionEnabled`.

### 1.3 `isSupported()` — eylem hiç var olmayabilir

`[KAYNAK]`:

```cpp
bool PowerProfile::isSupported()
{
    return QDBusConnection::systemBus().interface()->activatableServiceNames().value().contains(ppdName)
        || QDBusConnection::systemBus().interface()->isServiceRegistered(ppdName).value();
}
```

İkinci koşul `9f273691` (2024-06-08) ile eklendi
(_"PowerProfile: report supported when ppd service is already online"_).
Plasma 6.1 ve öncesinde **sadece** `activatableServiceNames()` vardı — yani
D-Bus etkinleştirme `.service` dosyası olmayan bir daemon, zaten çalışıyor olsa
bile Plasma 6.1'de görünmezdi.

`isSupported()` `false` dönerse eylem **hiç oluşturulmaz** ve session-bus'ta
`/org/kde/Solid/PowerManagement/Actions/PowerProfile` **kaydedilmez**
`[KAYNAK]` `daemon/powerdevilcore.cpp`:

```cpp
void Core::refreshActions()
{
    bool actionsChanged = false;
    bool actionsAdded = false;
    const QList<KPluginMetaData> offers = KPluginMetaData::findPlugins(QStringLiteral("powerdevil/action"));

    for (const KPluginMetaData &data : offers) {
        const QString actionId = data.value(QStringLiteral("X-KDE-PowerDevil-Action-ID"));
        if (m_actionPool.contains(actionId)) {
            continue;
        }
        std::unique_ptr<PowerDevil::Action> action{KPluginFactory::instantiatePlugin<PowerDevil::Action>(data, this).plugin};
        if (action && action->isSupported()) {
            if (data.value(QStringLiteral("X-KDE-PowerDevil-Action-RegistersDBusInterface"), false)) {
                QDBusConnection::sessionBus().registerObject(QStringLiteral("/org/kde/Solid/PowerManagement/Actions/") + actionId, action.get());
            }
            m_actionPool.emplace(actionId, std::move(action));
            actionsAdded = true;
            actionsChanged = true;
        }
    }

    // Remove now-unsupported actions
    for (auto it = m_actionPool.begin(); it != m_actionPool.end();) {
        if (const auto &[actionId, action] = *it; !action->isSupported()) {
            m_activeActions.remove(actionId);
            ...
            it = m_actionPool.erase(it);
            actionsChanged = true;
        } else {
            ++it;
        }
    }
    ...
}
```

Eklenti meta verisi `[KAYNAK]` `powerdevilpowerprofileaction.json`:

```json
{
  "KPlugin": {
    "Icon": "preferences-system-power-management-profile",
    "Name": "Power management profile"
  },
  "X-KDE-PowerDevil-Action-HasRuntimeRequirement": true,
  "X-KDE-PowerDevil-Action-ID": "PowerProfile",
  "X-KDE-PowerDevil-Action-RegistersDBusInterface": true
}
```

**`refreshActions()` çağrılan yerler** `[KAYNAK]` — yalnız ikisi:
`Core::onCoreReady` içinden bir kez (satır 177) ve
`ScreenBrightnessController::displayIdsChanged` sinyalinde.
**ppd bus adı için `QDBusServiceWatcher` yok.**

> `[ÇIKARIM]` **Devralma senaryosunda en sinsi tuzak:** gud ppd'yi maskeleyip
> adı devralırsa ve `/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`
> dosyasını **kurmazsa**, PowerDevil'den sonra başlayan gud'u PowerDevil hiç
> göremez ve `PowerProfile` eylemi oturum boyunca yok kalır. Kullanıcı için
> "KDE'de güç kipi kayboldu" demektir. KDE bug **492859** ("As of
> power-profiles-daemon-0.22, Power and Battery Applet doesn't detect power
> profiles until powerdevil is restarted", RESOLVED FIXED, 6.2.3) tam bu sınıfın
> gerçekleşmiş hâli — kök neden yorumda _"ppd starts too late for powerdevil"_.
> Düzeltme applet tarafında yapıldı (`46a49ded`, `e096c7e2`, 6.2 backport
> `fdaf3a64`); **daemon tarafındaki `refreshActions()` yarışı hâlâ duruyor**,
> `activatableServiceNames()` kontrolü onu maskeliyor.

### 1.4 `Profiles` dizisi nasıl yorumlanıyor — `placeholder` kuralı

Yorum kuralı üç satır (§1.2'deki blok):

1. Dizi **boşsa** → `profileChoices` boş.
2. **İlk** elemanın `Driver` değeri **`"placeholder"`** ise → `profileChoices`
   **komple boş** (diğer elemanlara bakılmaz bile).
3. Aksi hâlde her elemanın `Profile` değeri **sırayla** listeye eklenir.

`!profiles.isEmpty()` koruması `b4329f0e` (2024-03-12) ile eklendi:

```diff
-        if (profiles.first()[QStringLiteral("Driver")] != QLatin1String("placeholder")) {
+        if (!profiles.isEmpty() && profiles.first()[QStringLiteral("Driver")] != QLatin1String("placeholder")) {
```
→ **Plasma 6.0'da boş `Profiles` dizisi göndermek PowerDevil'i `first()` ile
tanımsız davranışa sokar.** 6.1+ güvenli.

ppd tarafında `placeholder` ne demek `[KAYNAK]` `src/ppd-driver-placeholder.c`:

```c
  g_object_set (object,
                "driver-name", "placeholder",
                "profiles", PPD_PROFILE_POWER_SAVER | PPD_PROFILE_BALANCED,
                NULL);
```

Yani ppd hiçbir gerçek platform sürücüsü bulamadığında `power-saver`+`balanced`
sunan sahte bir sürücü koyar; KDE bunu tanıyıp **"profil yok"** der.
GNOME'un böyle bir kontrolü **yoktur** — GNOME placeholder'ı gerçek profil
sanıp iki düğme gösterir (ama `menuEnabled = size > 2` yüzünden menü açılmaz).

`Driver` anahtarı **yoksa** ne olur? `[ÇIKARIM]` `profiles.first()["Driver"]`
geçersiz `QVariant` döner, `!= "placeholder"` **doğru** olur → liste dolar.
Yani `Driver` PowerDevil için **teknik olarak opsiyonel**. Ama ppd 0.30 onu
uyumluluk için hâlâ gönderiyor (`"multiple"`), tuned-ppd `"tuned"` gönderiyor
— **devralmada mutlaka gönder**, `"placeholder"` dışında herhangi bir dize yeter.

### 1.5 SIRA bağımlılığı — NixOS#482325'in kaynak koddan doğrulaması

**İddia** `[BELGE]` NixOS/nixpkgs issue **#482325**, başlık:
_"tuned: profiles in ppd.conf are listed in the wrong order (different from
power-profiles-daemon's) which causes KDE's plasma-powerdevil to misbehave"_.
İçerik: KDE'nin sistray güç profili değiştiricisi profilleri
`[power-saver, balanced, performance]` sırasında bekliyor; `/etc/tuned/ppd.conf`
`[balanced, performance, power-saver]` üretiyor çünkü _"the INI file generator
sorts the keys alphabetically"_.

**Kaynak koddan doğrulama sonucu: iddia DOĞRU ama DAR.** PowerDevil profilleri
**isimle** eşliyor; sıraya bağlı **tam olarak iki** yer var, üçüncüsü yok.

#### (a) SIRA BAĞIMLI — global kısayol döngüsü

`[KAYNAK]` `powerprofile.cpp`, `PowerProfile::PowerProfile()`:

```cpp
    KActionCollection *actionCollection = new KActionCollection(this);
    actionCollection->setComponentDisplayName(i18nc("Name for powerdevil shortcuts category", "Power Management"));

    QAction *globalAction = actionCollection->addAction(QStringLiteral("powerProfile"));
    globalAction->setText(i18n("Switch Power Profile"));
    KGlobalAccel::setGlobalShortcut(globalAction, QList<QKeySequence>{Qt::Key_Battery, Qt::MetaModifier | Qt::Key_B});
    connect(globalAction, &QAction::triggered, this, [this] {
        auto newIndex = m_profileChoices.indexOf(m_currentProfile);
        if (newIndex != -1) { // cycle through profiles
            setProfile(m_profileChoices[(newIndex + 1) % m_profileChoices.size()], ProfileIndicatorVisibility::ShowIndicator);
        } else {
            // This can happen mainly if m_profileChoices is empty, e.g. power-profiles-daemon isn't available
            qCDebug(POWERDEVIL) << "Error cycling through power profiles: current profile" << m_currentProfile << "not found in list of available profiles"
                                << m_profileChoices;
        }
    });
```

`indexOf` + `(i+1) % size` → **ppd'nin verdiği sıra doğrudan döngü sırası.**
Commit `4ef20b21` (2024-09-10, _"Cycle through power profiles on Meta+B with
non-interactive OSD"_) ile geldi → **Plasma 6.3+**.

**Kısayollar: `Qt::Key_Battery` (= XF86Battery) ve `Meta+B`.**
Bileşen: KGlobalAccel `powerdevil` / eylem kimliği `powerProfile`.

#### (b) SIRA BAĞIMLI — tepsi ikonunda fare tekerleği

`[KAYNAK]` `applets/batterymonitor/main.qml` (master ve `Plasma/6.4`'te birebir aynı):

```qml
        onWheel: wheel => {
            if (!powerProfilesControl.isPowerProfileDaemonInstalled) {
                return;
            }

            let { profiles } = powerProfilesControl;
            if (profiles.length === 0) {
                return;
            }

            let { activeProfile } = powerProfilesControl;
            let newProfile = activeProfile;

            const delta = (wheel.inverted ? -1 : 1) * (wheel.angleDelta.y ? wheel.angleDelta.y : -wheel.angleDelta.x);
            // Magic number 120 for common "one click"
            // See: https://qt-project.org/doc/qt-5/qml-qtquick-wheelevent.html#angleDelta-prop
            const steps = Math.round(delta/120);
            const newProfileIndex = Math.max(0, Math.min(profiles.length - 1, profiles.indexOf(activeProfile) + steps));
            batterymonitor.activateProfileRequested(profiles[newProfileIndex])
        }
```

`profiles` = `profileChoices` = ppd sırası. **Tekerleği yukarı çevirmek
"daha performanslı"ya gitmeli; ppd sırası bozuksa yön ve komşuluk bozulur.**

#### (c) SIRA BAĞIMSIZ — slider (kaydırıcı)

`[KAYNAK]` `applets/batterymonitor/PowerProfileItem.qml`:

```qml
    readonly property var profileData: [
        {
            label: i18n("Power Save"),
            profile: "power-saver",
            canBeInhibited: false,
        }, {
            label: i18n("Balanced"),
            profile: "balanced",
            canBeInhibited: false,
        }, {
            label: i18n("Performance"),
            profile: "performance",
            canBeInhibited: true,
        }
    ]

    readonly property int activeProfileIndex: profileData.findIndex(data => data.profile === root.activeProfile)
```
```qml
        PlasmaComponents3.Slider {
            id: slider
            visible: root.profilesAvailable
            ...
            from: 0
            to: 2
            stepSize: 1
            value: root.activeProfileIndex
            snapMode: PlasmaComponents3.Slider.SnapAlways
            ...
            onMoved: {
                const { canBeInhibited, profile } = root.profileData[value];
                if (!(canBeInhibited && root.inhibited)) {
                    root.activateProfileRequested(profile);
                }
            }
```

**Dizi KDE'nin kendi sabiti.** Slider ppd sırasından etkilenmez.

> `[ÇIKARIM]` **Ama slider'ın kendi hatası var:** `from: 0, to: 2` **sabit**,
> `profiles.length`'e bakmıyor. ppd yalnız iki profil sunarsa (ör.
> `performance` yok) slider hâlâ üç konumlu çizilir ve üçüncü konuma sürüklemek
> `activateProfileRequested("performance")` gönderir → ppd
> `"Cannot switch to unavailable profile 'performance'"` hatası döner →
> `m_profileError` → kullanıcıya **"Failed to activate performance mode"**
> bildirimi. **gud köprüde profil sayısını asla 3'ün altına düşürmemeli.**

#### (d) SIRA BAĞIMSIZ — KCM açılır listesi

`[KAYNAK]` `kcm/PowerProfileModel.cpp`:

```cpp
        const PowerProfileModel::Data profiles[] = {
            {.name = i18nc("@option:combobox Power profile", "Power Save"), .iconName = u"battery-profile-powersave"_s, .value = u"power-saver"_s},
            {.name = i18nc("@option:combobox Power profile", "Balanced"), .iconName = u"battery-profile-balanced"_s, .value = u"balanced"_s},
            {.name = i18nc("@option:combobox Power profile", "Performance"), .iconName = u"battery-profile-performance"_s, .value = u"performance"_s}};

        beginResetModel();
        m_data.clear();
        m_data.append(PowerProfileModel::Data{.name = i18n("Leave unchanged"), .iconName = u"dialog-cancel-symbolic"_s, .value = QString()});

        const QStringList availableProfiles = reply.value();
        for (const auto &profile : profiles) {
            if (availableProfiles.contains(profile.value)) {
                m_data.append(profile);
            }
        }
        endResetModel();
```

`contains()` → **isimle**, sıra yok sayılıyor. Ayrıca **bilinmeyen profil adları
sessizce atlanır** (GNOME'un `PROFILE_PARAMS` davranışıyla aynı).

#### (e) Sıra hatası nereden geliyor — tuned tarafı

`[KAYNAK]` `tuned/ppd/controller.py`:

```python
DRIVER = "tuned"
...
    @exports.property_getter("Profiles")
    def get_profiles(self, caller):
        """
        Returns a DBus array of all available PPD profiles.
        """
        return dbus.Array(
            [{"Profile": profile, "Driver": DRIVER} for profile in self._config.ppd_to_tuned.keys(self._on_battery)],
            signature="a{sv}",
        )
```

`[KAYNAK]` `tuned/ppd/config.py`:

```python
        profile_dict_ac = dict(cfg[PROFILES_SECTION])
        ...
        profile_dict_dc = profile_dict_ac | dict(cfg[BATTERY_SECTION]) if self._battery_detection else profile_dict_ac
```

`dict(cfg[...])` Python 3 configparser'da **dosya sırasını korur**; `|` birleşimi
soldakinin sırasını korur ve `[battery]` anahtarları `[profiles]`in alt kümesi
olmak zorunda (kod bunu doğruluyor). → **`Profiles` sırası = `/etc/tuned/ppd.conf`
`[profiles]` bölümündeki satır sırası. Nokta.**

`[KAYNAK]` tuned upstream'in kutudan çıkan `ppd.conf`'u **doğru sıralı**:

```ini
[main]
# The default PPD profile
default=balanced
battery_detection=true
sysfs_acpi_monitor=true

[profiles]
# PPD = TuneD
power-saver=powersave
balanced=balanced
performance=throughput-performance

[battery]
# PPD = TuneD
balanced=balanced-battery
```

`[ÖLÇÜM]` CachyOS'un kendi paketinden çıkarılan `/etc/tuned/ppd.conf`
(`tuned-cachy-ppd-2.27.0-3-any.pkg.tar.zst` indirildi ve açıldı, **kurulmadı**)
— **o da doğru sıralı**:

```ini
[main]
# The default PPD profile
default=balanced
battery_detection=true
sysfs_acpi_monitor=true

[profiles]
# PPD = TuneD
power-saver=cachyos-powersave
balanced=cachyos-desktop
performance=cachyos-gaming

[battery]
# PPD = TuneD
balanced=cachyos-balanced-battery
```

→ **Sıra hatası tuned'ın değil, NixOS'un INI üreticisinin hatası.**
CachyOS'ta ve Arch'ta kutudan çıkmaz. **Ama `/etc/tuned/ppd.conf` kullanıcı
tarafından düzenlenebilir bir dosyadır ve satırları alfabetik sıralamak
KDE'yi bozar.** gud'un sağlık kontrolüne (`gu doctor`) girecek bir madde:
*"ppd `Profiles` sırası `power-saver, balanced, performance` mı?"*

#### (f) ppd'nin kendi sıra garantisi — neden bu sıra "doğru"

`[KAYNAK]` `src/ppd-profile.h`:

```c
typedef enum {
  PPD_PROFILE_POWER_SAVER  = 1 << 0,
  PPD_PROFILE_BALANCED     = 1 << 1,
  PPD_PROFILE_PERFORMANCE  = 1 << 2
} PpdProfile;
```

`[KAYNAK]` `src/power-profiles-daemon.c`, `get_profiles_variant()`:

```c
  for (i = 0; i < NUM_PROFILES; i++) {
    PpdDriver *platform_driver = PPD_DRIVER (data->platform_driver);
    PpdDriver *cpu_driver = PPD_DRIVER (data->cpu_driver);
    PpdProfile profile = 1 << i;
    ...
    /* check if any of the drivers support */
    if (!get_profile_available (data, profile))
      continue;
    ...
    /* compatibility with older API */
    if (cpu && platform)
      driver = "multiple";
    else if (cpu)
      driver = ppd_driver_get_driver_name (cpu_driver);
    else if (platform)
      driver = ppd_driver_get_driver_name (platform_driver);

    if (driver)
      g_variant_builder_add (&asv_builder, "{sv}", "Driver",
                             g_variant_new_string (driver));
```

Sıra bit maskesinden geliyor → **her zaman** `power-saver, balanced, performance`.
Arayüz XML'inde de sözleşme olarak yazılı: _"This list is guaranteed to be
sorted in the same order that the profiles are listed above."_

### 1.6 PowerDevil'in kendi D-Bus arayüzü — adaptörün gerçek hedefi

Session bus, servis `org.kde.Solid.PowerManagement`, yol
`/org/kde/Solid/PowerManagement/Actions/PowerProfile`.

`[KAYNAK]` `daemon/actions/bundled/org.kde.Solid.PowerManagement.Actions.PowerProfile.xml` — **tam metin**:

```xml
<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node>
  <interface name="org.kde.Solid.PowerManagement.Actions.PowerProfile">
    <method name="configuredProfile">
        <arg type="s" direction="out" />
    </method>
    <method name="currentProfile">
        <arg type="s" direction="out" />
    </method>
    <method name="profileChoices">
        <arg type="as" direction="out" />
    </method>
    <method name="setProfile">
        <arg type="s" direction="in"/>
    </method>
    <method name="performanceInhibitedReason">
        <arg type="s" direction="out" />
    </method>
    <method name="performanceDegradedReason">
        <arg type="s" direction="out" />
    </method>
    <method name="profileHolds">
        <arg type="aa{sv}" direction="out" />
        <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QVariantMap&gt;"/>
    </method>
    <method name="holdProfile">
        <arg name="profile" type="s" direction="in"/>
        <arg name="reason" type="s" direction="in"/>
        <arg name="application_id" type="s" direction="in" />
        <arg name="cookie" type="u" direction="out"/>
    </method>
    <method name="releaseProfile">
        <arg name="cookie" type="u" direction="in"/>
    </method>
    <signal name="configuredProfileChanged">
        <arg type="s" direction="out" />
    </signal>
    <signal name="currentProfileChanged">
        <arg type="s" direction="out" />
    </signal>
    <signal name="profileChoicesChanged">
        <arg type="as" direction="out" />
    </signal>
    <signal name="performanceInhibitedReasonChanged">
        <arg type="s" direction="out" />
    </signal>
    <signal name="performanceDegradedReasonChanged">
        <arg type="s" direction="out" />
    </signal>
    <signal name="profileHoldsChanged">
        <arg type="aa{sv}" direction="out" />
        <annotation name="org.qtproject.QtDBus.QtTypeName.Out0" value="QList&lt;QVariantMap&gt;"/>
    </signal>
  </interface>
</node>
```

**Dikkat: property değil, METOT.** `profileChoices()` bir metottur, D-Bus
property değil. `org.freedesktop.DBus.Properties.Get` ile okunamaz.

Karşılaştırma için PowerDevil'in ppd'den kopyaladığı arayüz XML'i
`[KAYNAK]` `daemon/actions/bundled/org.freedesktop.UPower.PowerProfiles.xml` —
**tam metin** (GNOME'un gresource'undaki kopyayla pratikte aynı):

```xml
<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN"
"http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">

<node>

  <!--
      org.freedesktop.UPower.PowerProfiles:
      @short_description: Power Profiles daemon

      The power-profiles-daemon API is meant to be used by parts of the OS or
      desktop environment to switch system power profiles based on user choice,
      or user intent.

      OS components would typically use the "Profiles" property to construct
      their UI (2 or 3 profiles available), and monitor the "ActiveProfile"
      and the "PerformanceDegraded" properties to update that UI. The UI
      would try to set the "ActiveProfile" property if the user selected
      a different one.

      Note that the reason why the project exists and how it is different from
      existing projects is explained <ulink href=" https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/blob/main/README.md">
      in the project's README file</ulink>.

      The object path will be "/org/freedesktop/UPower/PowerProfiles".
  -->
  <interface name="org.freedesktop.UPower.PowerProfiles">

    <!--
        HoldProfile:

        This forces the passed profile (either 'power-saver' or 'performance')
        to be activated until either the caller quits, "ReleaseProfile" is
        called, or the "ActiveProfile" is changed by the user.
        ...
        Those holds will be automatically cancelled if the user manually switches
        to another profile, and the "ProfileReleased" signal will be emitted.
    -->
    <method name="HoldProfile">
      <arg name="profile" type="s" direction="in"/>
      <arg name="reason" type="s" direction="in"/>
      <arg name="application_id" type="s" direction="in" />
      <arg name="cookie" type="u" direction="out"/>
    </method>

    <method name="ReleaseProfile">
      <arg name="cookie" type="u" direction="in"/>
    </method>

    <signal name="ProfileReleased">
      <arg name="cookie" type="u" direction="out"/>
    </signal>

    <property name="ActiveProfile" type="s" access="readwrite"/>

    <!-- This property is deprecated, and unused since version 0.9. -->
    <property name="PerformanceInhibited" type="s" access="read"/>

    <!--
        Possible values are:
        - "lap-detected" (the computer is sitting on the user's lap)
        - "high-operating-temperature" (the computer is close to overheating)
        - "" (the empty string, if not performance is not degraded)
    -->
    <property name="PerformanceDegraded" type="s" access="read"/>

    <!--
        The key named "Driver" (s) identifies the power-profiles-daemon backend
        code used to implement the profile.
        The key named "Profile" (s) will be one of:
        - "power-saver" / "balanced" / "performance"
        This list is guaranteed to be sorted in the same order that the profiles
        are listed above.
    -->
    <property name="Profiles" type="aa{sv}" access="read">
        <annotation name="org.qtproject.QtDBus.QtTypeName" value="QList&lt;QVariantMap&gt;"/>
    </property>

    <property name="Actions" type="as" access="read"/>

    <!--
      The keys in the dict are "ApplicationId", "Profile" and "Reason".
    -->
    <property name="ActiveProfileHolds" type="aa{sv}" access="read">
        <annotation name="org.qtproject.QtDBus.QtTypeName" value="QList&lt;QVariantMap&gt;"/>
    </property>

    <property name="Version" type="s" access="read"/>

  </interface>
</node>
```

### 1.7 `setProfile` ve OSD

`[KAYNAK]`:

```cpp
void PowerProfile::setProfile(const QString &profile, ProfileIndicatorVisibility indicatorVisibility)
{
    auto call = m_powerProfilesPropertiesInterface->Set(m_powerProfilesInterface->interface(), activeProfileProperty, QDBusVariant(profile));
    bool needsReply = calledFromDBus();
    ...
        if (indicatorVisibility == ProfileIndicatorVisibility::ShowIndicator && !watcher->isError()) {
            QDBusMessage osdMsg = QDBusMessage::createMethodCall(QStringLiteral("org.kde.plasmashell"),
                                                                 QStringLiteral("/org/kde/osdService"),
                                                                 QStringLiteral("org.kde.osdService"),
                                                                 QLatin1String("powerProfileChanged"));
            osdMsg << profile;
            QDBusConnection::sessionBus().asyncCall(osdMsg);
        }
```

**`setProfile` `m_profileChoices`'a karşı doğrulama YAPMAZ.** Doğrulamayı yalnız
`holdProfile` yapar:

```cpp
unsigned int PowerProfile::holdProfile(const QString &profile, const QString &reason, const QString &applicationId)
{
    if (!m_profileChoices.contains(profile)) {
        sendErrorReply(QDBusError::InvalidArgs, QStringLiteral("%1 is not a valid profile").arg(profile));
        return 0; // ignored by QtDBus
    }
```

Hold'lar **çağıranın session-bus adı** izlenerek otomatik serbest bırakılıyor:

```cpp
void PowerProfile::serviceUnregistered(const QString &name)
{
    const auto cookies = m_holdMap.equal_range(name);
    for (auto it = cookies.first; it != cookies.second; ++it) {
        m_powerProfilesInterface->ReleaseProfile(*it);
        m_holdMap.erase(it);
    }
    m_holdWatcher->removeWatchedService(name);
}
```

**OSD sözleşmesi** `[KAYNAK]` `plasma-workspace/shell/osd.cpp`:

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

`[KAYNAK]` `plasma-workspace/shell/osd.h`:
```cpp
class Osd : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.osdService")
public Q_SLOTS:
    ...
    void powerProfileChanged(const QString &profile);
    void showText(const QString &icon, const QString &text);
    void hide();
```

→ **Session bus'ta `org.kde.plasmashell` `/org/kde/osdService`
`org.kde.osdService.powerProfileChanged(s)`** herkese açık. Bilinen üç adın
dışında bir dize verilirse `icon` ve `name` boş kalır ve **boş bir OSD** çıkar.

> `[ÇIKARIM]` **Üçüncü bir taraf ppd'nin `ActiveProfile`'ını değiştirdiğinde
> KDE'de OSD ÇIKMAZ.** PowerDevil `PropertiesChanged` görüp `m_currentProfile`'ı
> günceller ve applet'i tazeler, ama OSD yalnız `setProfile(..., ShowIndicator)`
> yolunda gönderiliyor. gud kendi değişikliğini KDE'de görünür kılmak isterse
> OSD çağrısını **kendisi** yapmalı — ama gud bir **system** daemon; bu çağrı
> **session** bus'ta. → GTK GUI (veya ileride bir KDE yardımcı süreci) yapmalı.

### 1.8 AC/pil geçişinde profil zorlama — en olası çakışma

PowerDevil'in kendi "profil" kavramı (AC / Battery / Low Battery) ile ppd
profili farklı şeyler; ama PowerDevil ilkinden ikincisini **sürebilir**.

`[KAYNAK]`:

```cpp
void PowerProfile::onProfileLoad(const QString & /*previousProfile*/, const QString & /*newProfile*/)
{
    if (!m_configuredProfile.isEmpty()) {
        setProfile(m_configuredProfile);
    }
}

bool PowerProfile::loadAction(const PowerDevil::ProfileSettings &profileSettings)
{
    QString newConfiguredProfile = profileSettings.powerProfile();
    if (m_configuredProfile != newConfiguredProfile) {
        m_configuredProfile = newConfiguredProfile;
        Q_EMIT configuredProfileChanged(m_configuredProfile);
    }
    return !m_configuredProfile.isEmpty();
}
```

`[KAYNAK]` `PowerDevilProfileSettings.kcfg`:

```xml
    <group name="Performance" parentGroupName="$(ProfileId)">
        <entry name="PowerProfile" type="String">
        </entry>
    </group>
```

**`<default>` yok → varsayılan boş dize.** KCM'de karşılığı "Leave unchanged"
(§1.5-d'deki model'in ilk satırı).

`[KAYNAK]` `kcm/ui/ProfileConfig.qml`:

```qml
    ComboBoxWithIcon {
        id: powerProfileCombo
        Kirigami.FormData.label: i18nc(
            "@label:combobox Power Save, Balanced or Performance profile - same options as in the Battery applet",
            "Switch to po&wer profile:"
        )
        ...
        visible: kcm.supportedActions["PowerProfile"] === true && count > 1
        ...
        model: kcm.powerProfileModel
        textRole: "name"
        valueRole: "value"
        ...
        onActivated: {
            profileSettings.powerProfile = currentValue;
        }
    }
```

> **Sonuç:** Varsayılan KDE kurulumunda AC↔pil geçişi ppd profiline dokunmaz.
> Ama bu ayar **Sistem Ayarları → Güç Yönetimi**'nde her profil için ayrı ayrı
> duruyor ve ROG kullanıcılarının doldurma olasılığı yüksek ("pilde Power Save").
> Doldurulduğunda: kullanıcı fişi çeker → PowerDevil `power-saver` yazar →
> ppd **tüm hold'ları serbest bırakır** (§3.4) → gud'un otomasyonu düşer.
> **gud'un `gu doctor`'ı bu ayarı okumalı**:
> `kreadconfig6 --file powermanagementprofilesrc --group Battery --group Performance --key PowerProfile`
> `[ÇIKARIM]` — grup adları kcfg'deki `$(ProfileId)` + `Performance`
> hiyerarşisinden türetildi, KDE kurulu olmadığı için doğrulanmadı.

GNOME'da bunun karşılığı **yok**; GNOME'un tek otomatik davranışı
`power-saver-profile-on-low-battery` (`[ÖLÇÜM]` bu makinede `true`) ve o
`ActiveProfile` yazmak yerine **`HoldProfile('power-saver')`** kullanır
(gnome-settings-daemon `gsd-power`).

---

## 2. ppd YOKSA ne oluyor — GNOME'un karşılığı nedir

### 2.1 Üç katman, üç ayrı sonuç

| katman | ppd bus adı yoksa |
|---|---|
| **PowerDevil daemon** | `isSupported()=false` → eylem hiç oluşturulmaz → `/org/kde/Solid/PowerManagement/Actions/PowerProfile` session bus'ta **yok**. `isActionSupported("PowerProfile")` false. |
| **Pil applet'i** | `isPowerProfileDaemonInstalled=false` → tekerlek olayı erken döner, `profiles=[]` → `profilesAvailable=false` → **slider gizlenir**, yerine açıklayıcı metin. Applet **yok olmaz**. |
| **KCM (Sistem Ayarları)** | `kcm.supportedActions["PowerProfile"] !== true` → "Switch to power profile" combobox'ı **gizlenir**. Şarj limiti bölümü etkilenmez. |

`[KAYNAK]` `applets/batterymonitor/plugin/powerprofilescontrol.cpp` — applet
**iki** servisin birden kayıtlı olmasını şart koşuyor:

```cpp
static constexpr QLatin1StringView SOLID_POWERMANAGEMENT_SERVICE("org.kde.Solid.PowerManagement");
static constexpr QLatin1StringView UPOWER_POWERPROFILE_SERVICE("org.freedesktop.UPower.PowerProfiles");
...
void PowerProfilesControl::onServiceRegistered()
{
    if (QDBusConnection::systemBus().interface()->isServiceRegistered(UPOWER_POWERPROFILE_SERVICE)
        && QDBusConnection::sessionBus().interface()->isServiceRegistered(SOLID_POWERMANAGEMENT_SERVICE)) {
        ...
        m_isPowerProfileDaemonInstalled = true;
        Q_EMIT isPowerProfileDaemonInstalledChanged(true);
    }
}
```

Ve iki `QDBusServiceWatcher` ile hem session hem system bus izleniyor
(bug 492859'un düzeltmesi):

```cpp
    m_solidWatcher->setConnection(QDBusConnection::sessionBus());
    m_solidWatcher->setWatchMode(QDBusServiceWatcher::WatchForRegistration | QDBusServiceWatcher::WatchForUnregistration);
    m_solidWatcher->addWatchedService(SOLID_POWERMANAGEMENT_SERVICE);
    ...
    m_powerProfileWatcher->setConnection(QDBusConnection::systemBus());
    m_powerProfileWatcher->setWatchMode(QDBusServiceWatcher::WatchForRegistration | QDBusServiceWatcher::WatchForUnregistration);
    m_powerProfileWatcher->addWatchedService(UPOWER_POWERPROFILE_SERVICE);
```

**Not:** applet **system** bus'ta ppd adını izliyor ama ppd'yi **hiç doğrudan
sorgulamıyor** — tüm veriyi PowerDevil'in session arayüzünden alıyor.
System bus izlemesi sadece "ppd var mı" bayrağı için.

### 2.2 Kullanıcının gördüğü tam metinler

`[KAYNAK]` `applets/batterymonitor/PowerProfileItem.qml`:

```qml
        PlasmaComponents3.Label {
            visible: !root.profilesAvailable
            text: root.isTlpInstalled
                ? i18n("The TLP service automatically controls power profiles")
                : root.profilesInstalled
                ? i18n("Power profiles are not supported on your device.")
                : xi18n("Power profiles may be supported on your device.<nl/>Try installing the <command>power-profiles-daemon</command> package using your distribution's package manager and restarting the system.")
```

ve profil etiketi:

```qml
        PlasmaComponents3.Label {
            id: activeProfileLabel
            Layout.alignment: Qt.AlignRight
            text: (root.profilesAvailable && activeProfileData)
                ? activeProfileData.label 
                : root.isTlpInstalled 
                ? i18nc("Power profile", "Automatic") 
                : i18nc("Power profile", "Not available") 
```

Üç durum:

| durum | metin |
|---|---|
| `tlp` çalıştırılabiliri PATH'te | *"The TLP service automatically controls power profiles"* + etiket **"Automatic"** |
| ppd var (`profilesInstalled`) ama `Profiles` boş / `placeholder` | *"Power profiles are not supported on your device."* + **"Not available"** |
| ppd hiç yok | *"Power profiles may be supported on your device. Try installing the **power-profiles-daemon** package…"* + **"Not available"** |

> **Adaptör için kritik:** gud ppd'yi devralırsa ve KDE tarafında
> `Profiles` boş dönerse kullanıcı **"power-profiles-daemon paketini kur"**
> tavsiyesi görür — yani gud'un kendi kurulumunu bozuk sanır. GNOME'da
> aynı durumda düğme **görünmez olur**, yanlış tavsiye yoktur.
> **İki masaüstünün başarısızlık modu farklı: GNOME sessizce yok eder,
> KDE yanlış yönlendirir.**

### 2.3 TuneD desteği — YOK, kanıt

`[KAYNAK]` `invent.kde.org/plasma/powerdevil` master `54eded2` üzerinde
temiz klon:

```bash
$ git clone --depth 1 https://invent.kde.org/plasma/powerdevil.git
$ git log -1 --format="HEAD %h %ad %s" --date=short
HEAD 54eded2 2026-07-30 Demote kameleon supported/enabled messages to debugs

$ grep -rin "tuned" --include="*.cpp" --include="*.h" --include="*.qml" \
       --include="*.json" --include="*.kcfg" --include="*.txt" --include="*.md" . | grep -vi "^./po/"
(hiç sonuç yok)

$ grep -rn "platform_profile\|firmware.attributes\|asus" \
       --include="*.cpp" --include="*.h" --include="*.qml" .
(hiç sonuç yok)
```

**Plasma 6.2'de "tuned desteği eklendi" diye bir şey yoktur.** Olan şu:
tuned-ppd, ppd'nin **yeni** bus adını da sahiplendi (tuned PR **#684**,
_"tuned-ppd: Support the new UPower PPD namespace"_, Ocak 2025) — çünkü
Plasma 6.3 eski adı bırakmıştı. Yani hareket **KDE'de değil, tuned'da** oldu.

`[KAYNAK]` `tuned/consts.py`:

```python
PPD_CONFIG_FILE = "/etc/tuned/ppd.conf"
PPD_BASE_PROFILE_FILE = "/etc/tuned/ppd_base_profile"
PPD_API_COMPATIBILITY = "0.23"
PPD_DBUS_BUS = "org.freedesktop.UPower.PowerProfiles"
PPD_DBUS_BUS_LEGACY = "net.hadess.PowerProfiles"
PPD_DBUS_NAMES = [
	{
		"bus": PPD_DBUS_BUS,
		"namespace": PPD_DBUS_BUS,
		"interface": PPD_DBUS_BUS,
		...
	},
	{
		"bus": PPD_DBUS_BUS_LEGACY,
		"namespace": PPD_DBUS_BUS_LEGACY,
		"interface": PPD_DBUS_BUS_LEGACY,
		...
```

`[ÖLÇÜM]` tuned-cachy-ppd 2.27.0-3 paketinden çıkarılan systemd birimi
her ikisini birden ilan ediyor:

```ini
[Unit]
Description=PPD-to-TuneD API Translation Daemon
Requires=tuned.service
After=tuned.service
Before=multi-user.target display-manager.target

[Service]
Type=dbus
BusName=org.freedesktop.UPower.PowerProfiles
BusName=net.hadess.PowerProfiles
ExecStart=/usr/bin/tuned-ppd -l

[Install]
WantedBy=graphical.target
```

`Version` property'si `[KAYNAK]`:

```python
    @exports.property_getter("Version")
    def version(self, caller):
        return PPD_API_COMPATIBILITY     # = "0.23"
```

→ tuned-ppd kendini **"0.23"** diye tanıtıyor, gerçek tuned sürümünü değil.
PowerDevil bunu okumadığı için önemi yok; ama `powerprofilesctl` ve
`gnome-control-center` görebilir.

### 2.4 TLP algılama — sadece kozmetik

`[KAYNAK]` `powerprofilescontrol.cpp`:

```cpp
    setTlpInstalled(!QStandardPaths::findExecutable(QStringLiteral("tlp")).isEmpty());
```

`tlp` **çalışıyor mu** diye bakmıyor, sadece `PATH`'te ikili var mı. Servis
durumu, D-Bus, hiçbir şey. **İşlevsel hiçbir etkisi yok** — yalnızca §2.2'deki
metinleri değiştiriyor. GNOME'da hiçbir karşılığı yok.

`[ÖLÇÜM]` bu makinede `tlp` kurulu değil (ppd ile çakışırdı; ppd'nin
systemd birimi `Conflicts=tuned.service tlp.service auto-cpufreq.service
system76-power.service`).

### 2.5 GNOME ↔ KDE davranış farkları — tek tablo

`[KAYNAK]` iki taraf da. GNOME satırları `05-ekosistem-rakipler.md` §4.1'deki
`powerProfiles.js` metninden.

| konu | GNOME Shell 50.3 | KDE PowerDevil 6.3+ |
|---|---|---|
| bus adı | `org.freedesktop.UPower.PowerProfiles` | 6.3+ aynı; **6.2 ve öncesi `net.hadess`** |
| bus adı sahipsiz | düğme **tamamen kaybolur** (`this.visible = g_name_owner !== null`) | applet kalır, **"power-profiles-daemon kur" metni** |
| `Profiles` sırası | menü `.reverse()` ile ters çevrilir (performance üstte); **sıra menü sırasını belirler** | slider ve KCM sıradan bağımsız; **Meta+B döngüsü ve fare tekerleği sıraya bağlı** |
| bilinmeyen profil adı | `PROFILE_PARAMS`'ta yoksa **sessizce atlanır** | `PowerProfileModel`'de yoksa **sessizce atlanır**; ama `profileChoices`'a **girer** → tekerlek ve Meta+B döngüsüne dahil olur |
| profil sayısı < 3 | `menuEnabled = size > 2` → **menü açılmaz**, sadece toggle | slider **hep 3 konumlu** → var olmayan profili istemeye çalışır, **hata bildirimi** |
| `Driver == "placeholder"` | **umursamaz** | **liste komple boşaltılır** |
| `ActiveProfile` bilinmeyen değer | **"Custom"** + `gnome-power-manager-symbolic` | `activeProfileIndex = -1` → slider konumu -1, etiket `"Not available"` `[ÇIKARIM]` |
| `PerformanceDegraded` | Quick Settings'te **gösterilmez** (g-c-c gösterir) | applet'te **gösterilir** (3 ayrı metin) |
| `PerformanceInhibited` | **hiç kullanılmaz** | applet'te gösterilir + slider'ın sağ yarısı görsel olarak "kapalı" çizilir |
| `ActiveProfileHolds` | Quick Settings'te **gösterilmez** | **gösterilir**, `ApplicationId` → `.desktop` ile isim+ikon |
| `HoldProfile` çağırır mı | **hayır**, hep `ActiveProfile` yazar | **hayır** (kendi `holdProfile` metodunu **başkalarına** açar) |
| kısayol | yok (Quick Settings tıklaması) | **`Meta+B`** ve **`Qt::Key_Battery`** (KGlobalAccel `powerdevil`/`powerProfile`) |
| OSD | yok | `org.kde.osdService.powerProfileChanged(s)`; **yalnız PowerDevil kendi yazınca** |
| AC/pil'de otomatik profil | yok (`power-saver-profile-on-low-battery` **hold** ile) | **var, opsiyonel**, `ActiveProfile` **yazar** (hold değil) |
| `PropertiesChanged` `invalidated` | GDBusProxy `invalidated`'ı işler | **yok sayılır** (`Q_UNUSED`) |
| profil listesi çalışırken değişirse | `_syncProfiles()` ile menüyü yeniden kurar | `profileChoicesChanged` ile applet'i tazeler |

---

## 3. Üçüncü parti bir daemon ppd'yi taklit ederse — devralma şartnamesi

Kullanıcı **köprü** seçti; bu bölüm ileride devralma istenirse diye
şartnamedir. `[KAYNAK]` + `[ÇIKARIM]` karışıktır, her madde etiketli.

### 3.1 Property matrisi — kim neyi okuyor

| property / metot | PowerDevil | GNOME Shell 50.3 | `powerprofilesctl` | devralmada |
|---|---|---|---|---|
| `ActiveProfile` (rw) | okur + **yazar** | okur + **yazar** | okur+yazar | **ZORUNLU** |
| `Profiles` (aa{sv}) | okur | okur | okur | **ZORUNLU** |
| `PerformanceInhibited` (s) | okur | — | okur | **ZORUNLU** (boş dize yeter) |
| `PerformanceDegraded` (s) | okur | — | okur | **ZORUNLU** (boş dize yeter) |
| `ActiveProfileHolds` (aa{sv}) | okur | — | okur | **ZORUNLU** (boş dizi yeter) |
| `Version` (s) | — | — | okur | önerilir |
| `Actions` (as) | — | — | okur | önerilir (boş dizi) |
| `HoldProfile(sss)→u` | proxy'ler | — | çağırır | **ZORUNLU** |
| `ReleaseProfile(u)` | proxy'ler | — | çağırır | **ZORUNLU** |
| `ProfileReleased(u)` sinyali | dinler | — | — | **ZORUNLU** |
| `PropertiesChanged` | dinler (`changed` map'i) | dinler | — | **ZORUNLU** |
| `ActionsInfo`, `BatteryAware`, `SetActionEnabled` | — | — | 0.30 ile kullanır | opsiyonel |

**"ZORUNLU" olanların hepsi `org.freedesktop.DBus.Properties.GetAll` çağrısına
tek seferde cevap vermelidir** — PowerDevil ilk okumayı `GetAll` ile yapar ve
hata alırsa **bir daha denemez** (§1.2).

### 3.2 Sıra, isim ve sayı kuralları

1. **`Profiles` sırası `power-saver, balanced, performance` OLMALI.** Aksi hâlde
   KDE'de `Meta+B` döngüsü ve tepsi tekerleği bozulur (§1.5-a,b). `[KAYNAK]`
2. **Tam üç profil sunulmalı.** Daha az: KDE slider'ı hâlâ üç konumlu çizer,
   var olmayana sürüklemek "Failed to activate X mode" bildirimi doğurur
   (§1.5-c); GNOME menüsü açılmaz (`size > 2`). `[KAYNAK]`+`[ÇIKARIM]`
3. **Dördüncü bir profil adı (ör. `"quiet"`) EKLEME.** GNOME `PROFILE_PARAMS`'ta
   olmadığı için menüde göstermez; KDE slider'ında da göstermez **ama**
   `profileChoices`'a girer → `Meta+B` döngüsü dört adımlı olur ve iki adımda
   kullanıcı hiçbir görsel geri bildirim almaz; OSD boş çıkar (§1.7). `[ÇIKARIM]`
4. **`Driver` anahtarı her elemanda bulunsun ve asla `"placeholder"` olmasın.**
   Yalnız **ilk** eleman kontrol ediliyor ama hepsine koymak ucuz. `[KAYNAK]`
5. `CpuDriver`/`PlatformDriver` anahtarları isteğe bağlı; iki masaüstü de
   okumuyor, ama `powerprofilesctl` gösteriyor. `[KAYNAK]`
6. **`ActiveProfile` yazımını reddetmek meşru**, ama hata mesajı KDE'de
   kullanıcıya bildirim olarak çıkar (`m_profileError` → *"Failed to activate
   %1 mode"*). ppd'nin ifadeleri: `"Invalid profile name '%s'"` /
   `"Cannot switch to unavailable profile '%s'"`. `[KAYNAK]`

### 3.3 Kurulması gereken dosyalar

`[ÖLÇÜM]` ppd 0.30 ve tuned-cachy-ppd 2.27.0'ın **birebir aynı** dosya
kümesini kurduğu doğrulandı:

**(1) D-Bus etkinleştirme** — `isSupported()` için **hayati** (§1.3):
`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`

ppd 0.30'unki `[ÖLÇÜM]`:
```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=power-profiles-daemon.service
```
tuned-cachy-ppd'ninki `[ÖLÇÜM]`:
```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=tuned-ppd.service
```
(+ `net.hadess.PowerProfiles.service` aynısı)

**(2) Bus politikası** — `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`
`[ÖLÇÜM]` (ppd 0.30, kurulu dosya):

```xml
<?xml version="1.0" encoding="UTF-8"?> <!-- -*- XML -*- -->

<!DOCTYPE busconfig PUBLIC
 "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>

  <!-- Only root can own the service -->
  <policy user="root">
    <allow own="org.freedesktop.UPower.PowerProfiles"/>
  </policy>

  <!-- Anyone can talk to the main interface -->
  <policy context="default">
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.UPower.PowerProfiles"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Introspectable"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Properties"/>
    <allow send_destination="org.freedesktop.UPower.PowerProfiles" send_interface="org.freedesktop.DBus.Peer"/>
  </policy>

</busconfig>
```

**(3) polkit eylemleri** — `/usr/share/polkit-1/actions/power-profiles-daemon.policy`
`[ÖLÇÜM]` (ppd 0.30, kurulu dosya, **tam metin**):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE policyconfig PUBLIC
 "-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd">

<policyconfig>

  <vendor>power-profiles-daemon</vendor>
  <vendor_url>https://gitlab.freedesktop.org/hadess/power-profiles-daemon</vendor_url>

  <action id="org.freedesktop.UPower.PowerProfiles.switch-profile">
    <description>Switch Power Profile</description>
    <message>Privileges are required to switch power profiles.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.freedesktop.UPower.PowerProfiles.hold-profile">
    <description>Hold Power Profile</description>
    <message>Privileges are required to hold power profiles.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.freedesktop.UPower.PowerProfiles.configure-action">
    <description>Configure action</description>
    <message>Privileges are required to configure actions.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

  <action id="org.freedesktop.UPower.PowerProfiles.configure-battery-aware">
    <description>Configure action</description>
    <message>Privileges are required to configure battery-awareness.</message>
    <defaults>
      <allow_any>no</allow_any>
      <allow_inactive>no</allow_inactive>
      <allow_active>yes</allow_active>
    </defaults>
  </action>

</policyconfig>
```

ppd'nin polkit kontrolü `[KAYNAK]` `handle_set_property`:

```c
  if (g_str_equal (property_name, "ActiveProfile")) {
    const char *profile;

    if (!check_action_permission (data, sender,
                                  POWER_PROFILES_POLICY_NAMESPACE ".switch-profile",
                                  error))
      return FALSE;

    g_variant_get (value, "&s", &profile);
    return set_active_profile (data, profile, error);
```
(`POWER_PROFILES_POLICY_NAMESPACE` = `"org.freedesktop.UPower.PowerProfiles"`)

**(4) systemd birimi** — `Type=dbus` + `BusName=` (ppd 0.30'unki `[ÖLÇÜM]`,
kilitleme kısmı kısaltılmadı):

```ini
[Unit]
Description=Power Profiles daemon
Conflicts=tuned.service tlp.service auto-cpufreq.service system76-power.service
After=multi-user.target display-manager.target

[Service]
Type=dbus
BusName=org.freedesktop.UPower.PowerProfiles
# To enable debugging add a -vv to the ExecStart line
ExecStart=/usr/lib/power-profiles-daemon
Restart=on-failure
# This always corresponds to /var/lib/power-profiles-daemon
StateDirectory=power-profiles-daemon

# Lockdown
CapabilityBoundingSet=CAP_SYS_ADMIN
DevicePolicy=closed
IPAddressDeny=any
KeyringMode=private
LockPersonality=yes
MemoryDenyWriteExecute=yes
NoNewPrivileges=yes
PrivateDevices=yes
PrivateTmp=yes
PrivateNetwork=yes
PrivateUsers=yes
ProtectClock=yes
ProtectControlGroups=yes
ProtectHome=yes
ProtectHostname=yes
ProtectKernelLogs=yes
ProtectKernelModules=yes
ProtectProc=invisible
ProtectSystem=strict
RemoveIPC=yes
RestrictAddressFamilies=AF_UNIX AF_LOCAL AF_NETLINK
MemoryDenyWriteExecute=true
RestrictRealtime=true
RestrictNamespaces=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
SystemCallFilter=@system-service
SystemCallFilter=~@resources @privileged
SystemCallErrorNumber=EPERM
SystemCallArchitectures=native

[Install]
WantedBy=graphical.target
```

> **Not:** `PrivateDevices=yes` + `ProtectKernelModules=yes` + `ProtectSystem=strict`
> gud için **çalışmaz** — gud sysfs'e yazacak. Devralma yapılırsa bu kilitler
> gevşetilmeli, ki bu tek başına devralmanın bir maliyeti.

**(5) İki adı birden sahiplen.** ppd 0.30 ve tuned-ppd öyle yapıyor; Plasma
6.2 ve öncesini desteklemek istiyorsan `net.hadess.PowerProfiles` +
`/net/hadess/PowerProfiles` + `net.hadess.PowerProfiles` arayüzü de gerekli.

### 3.4 `ActiveProfileHolds` sözleşmesi

Sözlük anahtarları **tam olarak** `ApplicationId`, `Profile`, `Reason` (s).
`[KAYNAK]` ppd XML + tuned `ProfileHold.as_dict()`:

```python
    def as_dict(self):
        return {
            "Profile": self.profile,
            "Reason": self.reason,
            "ApplicationId": self.app_id,
        }
```

`HoldProfile` kısıtı — **sadece `power-saver` ve `performance` tutulabilir**:

`[KAYNAK]` tuned:
```python
    @exports.export("sss", "u", "hold-profile")
    def HoldProfile(self, profile, reason, app_id, caller):
        if profile != PPD_POWER_SAVER and profile != PPD_PERFORMANCE:
            raise dbus.exceptions.DBusException(
                "Only '%s' and '%s' profiles may be held" % (PPD_POWER_SAVER, PPD_PERFORMANCE)
            )
        return self._profile_holds.add(profile, reason, app_id, caller)
```

Çakışan hold'larda **`power-saver` kazanır** `[KAYNAK]` ppd:
```c
static PpdProfile
effective_hold_profile (PpdApp *data)
{
  ...
    if (hold->profile == PPD_PROFILE_POWER_SAVER) {
      profile = PPD_PROFILE_POWER_SAVER;
      break;
    }
    profile = hold->profile;
  ...
}
```

**Kullanıcı `ActiveProfile` yazınca TÜM hold'lar düşer** `[KAYNAK]` ppd
`set_active_profile()`:

```c
  if (g_hash_table_size (data->profile_holds) != 0 ) {
    g_debug ("Releasing active profile holds");
    release_all_profile_holds (data);
    mask |= PROP_ACTIVE_PROFILE_HOLDS;
  }
```

→ **`00-STRATEJI.md` §1 madde 4'ün ("HoldProfile kullanıcıya karşı kilit
değildir") kaynak koddan ikinci bağımsız doğrulaması.** KDE'de de aynı:
kullanıcı slider'ı oynatınca PowerDevil `Set(ActiveProfile)` yapar, ppd
hold'ları düşürür.

**KDE hold'ları GÖSTERİR** `[KAYNAK]` `powerprofilescontrol.cpp`:

```cpp
void PowerProfilesControl::updatePowerProfileHolds(QList<QVariantMap> holds)
{
    QList<QVariantMap> out;
    std::transform(holds.cbegin(), holds.cend(), std::back_inserter(out), [this](const QVariantMap &hold) {
        QString prettyName;
        QString icon;

        m_data.populateApplicationData(hold[QStringLiteral("ApplicationId")].toString(), &prettyName, &icon);

        return QVariantMap{
            {QStringLiteral("Name"), prettyName},
            {QStringLiteral("Icon"), icon},
            {QStringLiteral("Reason"), hold[QStringLiteral("Reason")]},
            {QStringLiteral("Profile"), hold[QStringLiteral("Profile")]},
        };
    });
    m_profileHolds = std::move(out);

    Q_EMIT profileHoldsChanged(m_profileHolds);
}
```

`ApplicationId` → insanca isim dönüşümü `[KAYNAK]`
`applets/batterymonitor/plugin/applicationdata_p.cpp`:

```cpp
void ApplicationData::populateApplicationData(const QString &name, QString *prettyName, QString *icon)
{
    if (auto it = m_applicationInfo.constFind(name); it != m_applicationInfo.cend()) {
        const auto &info = it.value();
        *prettyName = info.first;
        *icon = info.second;
    } else {
        KService::Ptr service = KService::serviceByStorageId(name + QLatin1String(".desktop"));
        if (service) {
            *prettyName = service->name(); // cannot be null
            *icon = service->icon();

            m_applicationInfo.insert(name, std::pair(*prettyName, *icon));
        } else {
            *prettyName = name;
            *icon = name.section(QLatin1Char('/'), -1).toLower();
            if (!QIcon::hasThemeIcon(*icon)) {
                icon->clear();
            }
        }
    }
}
```

Kullanıcıya çıkan metinler `[KAYNAK]` `PowerProfileItem.qml`:

```qml
        InhibitionHint {
            id: inhibitionHoldersHint
            visible: root.activeHolds.length > 0 && root.activeProfileData !== undefined
            text: root.activeProfileData !== undefined
                ? i18np("One application has requested activating %2:",
                        "%1 applications have requested activating %2:",
                        root.activeHolds.length,
                        root.activeProfileData.label)
                : ""
        }

        Repeater {
            id: repeater
            model: root.activeHolds
            InhibitionHint {
                ...
                iconSource: modelData.Icon
                text: i18nc("%1 is the name of the application, %2 is the reason provided by it for activating performance mode",
                            "%1: %2", modelData.Name, modelData.Reason)
            }
        }
```

Ve **yalnız aktif profildeki hold'lar** gösteriliyor:
```qml
    readonly property var activeHolds: profileHolds.filter(hold => hold.Profile === activeProfile)
```

> **gud için doğrudan sonuç:** `ApplicationId` olarak `"dev.gu606ax.gud"` gibi
> bir ters-DNS kimlik gönder **ve** `/usr/share/applications/dev.gu606ax.gud.desktop`
> kur. O zaman KDE'de *"GU606AX Kontrol: pil %20'nin altında"* gibi bir satır
> ikonuyla çıkar. `.desktop` yoksa ham kimlik dizesi çıkar (çirkin ama çalışır).
> `Reason` dizesi **doğrudan kullanıcıya gösterilir**, Türkçe/anlaşılır olmalı.

### 3.5 `PerformanceDegraded` ve `PerformanceInhibited` semantiği

`PerformanceInhibited` ppd 0.9'dan beri **deprecated ve kullanılmıyor**
(XML'in kendi yorumu). Ama PowerDevil hâlâ okuyor ve gösteriyor:

```qml
        InhibitionHint {
            id: inhibitionReasonHint
            visible: root.inhibited
            iconSource: "dialog-information"
            text: {
                switch (root.inhibitionReason) {
                case "lap-detected":
                    return i18n("Performance mode has been disabled to reduce heat generation because the computer has detected that it may be sitting on your lap.")
                case "high-operating-temperature":
                    return i18n("Performance mode is unavailable because the computer is running too hot.")
                default:
                    return i18n("Performance mode is unavailable.")
                }
            }
        }
```

Ve `inhibited` olunca slider'ın **sağ yarısı görsel olarak devre dışı çizilir**
ve o konuma sürüklemek yok sayılır (`canBeInhibited: true` yalnız
`performance` için):

```qml
            // fake having a disabled second half
            Rectangle {
                z: -1
                visible: root.inhibited
                color: Kirigami.Theme.backgroundColor
                anchors {
                    top: parent.background.top
                    left: parent.horizontalCenter
                    leftMargin: 1
                    right: parent.right
                    bottom: parent.background.bottom
                }
                opacity: 0.4
            }
```

`PerformanceDegraded` yalnız `ActiveProfile == "performance"` iken gösteriliyor:

```qml
        InhibitionHint {
            id: inhibitionPerformanceHint
            visible: root.activeProfile === "performance" && root.degradationReason !== ""
            ...
                case "lap-detected":
                    return i18n("Performance may be lowered to reduce heat generation because the computer has detected that it may be sitting on your lap.")
                case "high-operating-temperature":
                    return i18n("Performance may be reduced because the computer is running too hot.")
                default:
                    return i18n("Performance may be reduced.")
        }
```

ppd tarafında `PerformanceDegraded` birden çok sürücüden virgülle birleşiyor
`[KAYNAK]`:

```c
  return g_strjoin (",", cpu_degraded, platform_degraded, NULL);
```

→ **`"lap-detected,high-operating-temperature"` gibi birleşik değerler mümkün**
ve KDE'nin `switch`'i bunu `default` dalına düşürür ("Performance may be
reduced."). Kabul edilebilir düşüş.

> **gud için değerli:** Bu makinede gerçek bir kısıtlama var — **60 W USB-C PD
> ile turboda çalışmak** (`[ÖLÇÜM]` `ucsi-source-psy-USBC000:001` = 20 V × 3 A).
> Devralma yapılırsa `PerformanceDegraded = "high-operating-temperature"` yerine
> bilinmeyen ama açıklayıcı bir dize (ör. `"insufficient-power-supply"`) koymak
> **iki masaüstünde de** genel metne düşer: KDE *"Performance may be reduced."*,
> GNOME (g-c-c) genel metin. Yani **yeni bir sebep dizesi uydurmak güvenli**.

### 3.6 `Version`

PowerDevil ve GNOME Shell **okumaz**. `powerprofilesctl` okur.
tuned-ppd `"0.23"` diyor, ppd 0.30 `"0.30"` diyor `[ÖLÇÜM]`.
Devralmada **ppd'nin taklit ettiğin sürümünü** ver (`"0.30"`), kendi
sürümünü değil — istemciler sürüm karşılaştırması yaparsa "0.30"dan küçük
bir dize (ör. `"gud-1.0"`) tuhaf davranışa yol açabilir. `[ÇIKARIM]`

### 3.7 Devralmanın yapamayacakları — dürüst liste

1. **KDE 6.2 ve öncesi için ikinci bir bus adı** gerekir (bakım yükü).
2. **`powerprofilesctl` uyumu** için `Actions`/`ActionsInfo`/`SetActionEnabled`/
   `BatteryAware` de gerekir (ppd 0.30 hepsini sunuyor) — yoksa
   `powerprofilesctl list-actions` hata verir. `[ÇIKARIM]`
3. **ppd'yi `systemctl mask` etmek** gerekir; bir dağıtım güncellemesi
   `power-profiles-daemon` paketini yeniden kurarsa çakışma çıkar.
4. **CachyOS'ta ekstra risk:** `tuned-cachy-ppd` `power-profiles-daemon` ile
   `Provides`+`Conflicts` `[ÖLÇÜM]`. Kullanıcı bir gün onu kurarsa gud'un
   maskesi ile pacman'ın çakışma çözümü kesişir.
5. **Systemd kilitleri** (§3.3-4) gevşetilmeli.
6. **En önemlisi:** kullanıcının belirttiği gerekçe aynen geçerli —
   *"bus adını devralmak iki farklı masaüstü istemcisini birden tutturmak
   demek."* Bu belge o iki istemcinin sözleşmelerinin **birbirinden farklı**
   olduğunu (§2.5 tablosu) doğruluyor. **Köprü kararı kaynak koduyla desteklendi.**

---

## 4. KDE'nin kendi ASUS / dizüstü özellikleri

### 4.1 Şarj eşiği — var, KAuth root yardımcısı ile doğrudan sysfs

Bileşen: `chargethresholdhelper`, KAuth kimliği
`org.kde.powerdevil.chargethresholdhelper`.
`[KAYNAK]` `daemon/CMakeLists.txt`:

```cmake
# KAuth charge threshold helper
add_executable(chargethresholdhelper powerdevil_debug.cpp)
if (CMAKE_SYSTEM_NAME MATCHES "OpenBSD")
    target_sources(chargethresholdhelper PRIVATE chargethresholdhelper_openbsd.cpp)
else()
    target_sources(chargethresholdhelper PRIVATE chargethresholdhelper_linux.cpp)
endif()
target_link_libraries(chargethresholdhelper Qt::Core KF6::AuthCore)
install(TARGETS chargethresholdhelper DESTINATION ${KAUTH_HELPER_INSTALL_DIR})
kauth_install_helper_files(chargethresholdhelper org.kde.powerdevil.chargethresholdhelper root)
kauth_install_actions(org.kde.powerdevil.chargethresholdhelper chargethreshold_helper_actions.actions)
```

Yazdığı düğümler `[KAYNAK]` `daemon/chargethresholdhelper_linux.cpp` — sabitler:

```cpp
static const QString s_powerSupplySysFsPath = QStringLiteral("/sys/class/power_supply");
static const QString s_conservationModeSysFsPath = QStringLiteral("/sys/bus/platform/drivers/ideapad_acpi/VPC2004:00/conservation_mode");

static const QString s_chargeStartThreshold = QStringLiteral("charge_control_start_threshold");
static const QString s_chargeEndThreshold = QStringLiteral("charge_control_end_threshold");
static const QString s_chargeTypesFilename = QStringLiteral("charge_types");

// Charge types supported by this helper, the device & kernel may support more than these. Docs:
// https://www.kernel.org/doc/Documentation/ABI/testing/sysfs-class-power - see "charge_type" and "charge_types"
static const QByteArray s_chargeTypeStandard = QByteArrayLiteral("Standard");
static const QByteArray s_chargeTypeCustom = QByteArrayLiteral("Custom");
```

Pil keşfi — **`type == "Battery"` ve iki eşikten en az biri var olan her PSU**:

```cpp
static QStringList getBatteries()
{
    const QStringList power_supplies = QDir(s_powerSupplySysFsPath).entryList(QDir::Dirs | QDir::NoDotAndDotDot);
    QStringList batteries;

    for (const QString &psu : power_supplies) {
        QDir psuDir(QString(s_powerSupplySysFsPath + u'/' + psu));
        QFile file(psuDir.filePath(u"type"_s));
        if (!file.open(QIODevice::ReadOnly)) {
            continue;
        }

        QString psu_type;
        QTextStream stream(&file);
        stream >> psu_type;

        if (psu_type.trimmed() != QLatin1String("Battery")) {
            continue; // Not a battery, skip
        }

        if (!psuDir.exists(s_chargeStartThreshold) && !psuDir.exists(s_chargeEndThreshold)) {
            continue; // No charge thresholds, skip
        }

        batteries.append(psu);
    }

    return batteries;
}
```

**Okumada `ReadWrite` açıyor** — yazılamıyorsa "desteklenmiyor" sayıyor:

```cpp
static int getThreshold(const QString &battery, const QString &which)
{
    QFile file(s_powerSupplySysFsPath + QLatin1Char('/') + battery + QLatin1Char('/') + which);

    // We don't need write access here, but if we can't write then it's better to mark this
    // threshold as unsupported so we won't try to write to it later. To the user, a read-only
    // value that's fixed by the firmware won't be very interesting anyway.
    if (!file.open(QIODevice::ReadWrite)) {
        return -1;
    }

    int threshold = -1;
    QTextStream stream(&file);
    stream >> threshold;

    if (threshold < 0 || threshold > 100) {
        qWarning() << file.fileName() << "contains invalid threshold" << threshold;
        return -1;
    }

    return threshold;
}
```

**Yazma — TÜM pillere aynı değeri yazıyor:**

```cpp
static bool setThresholds(const QString &which, int threshold)
{
    const QStringList batteries = getBatteries();
    for (const QString &battery : batteries) {
        QFile file(s_powerSupplySysFsPath + QLatin1Char('/') + battery + QLatin1Char('/') + which);
        // TODO should we check the current value before writing the new one or is it clever
        // enough not to shred some chip by writing the same thing again?
        if (!file.open(QIODevice::WriteOnly)) {
            qWarning() << "Failed to open" << file.fileName() << "for writing";
            return false;
        }

        if (file.write(QByteArray::number(threshold)) == -1) {
            qWarning() << "Failed to write threshold into" << file.fileName();
            return false;
        }
    }

    return true;
}
```

**`charge_types` otomatik ayarı** — `Standard` / `Custom`:

```cpp
    } else if (requiresCustomThresholds) { // best effort automatic assignment, no errors
        if ((startThreshold == 0 || startThreshold == 100) && (stopThreshold == 0 || stopThreshold == 100)) {
            setChargeType(s_chargeTypeStandard);
        } else {
            setChargeType(s_chargeTypeCustom);
        }
    }
```

Birden çok pilde okuma — **en düşük stop eşiği** seçiliyor:

```cpp
    QMap<QString, int> stopThresholds = getThresholds(s_chargeEndThreshold);

    // In the rare case there are multiple batteries with varying charge thresholds, try to use something sensible
    const auto stopThresholdIt = std::ranges::min_element(std::as_const(stopThresholds));
    if (stopThresholdIt == stopThresholds.cend()) {
        auto reply = ActionReply::HelperErrorReply();
        reply.setErrorDescription(QStringLiteral("Charge thresholds are not supported by the kernel for this hardware"));
        return reply;
    }
```

**Bu makinedeki tahmin** `[ÇIKARIM]`: `BAT1` `type=Battery` ve
`charge_control_end_threshold` var (mod okunabilir/yazılabilir root için) →
`getBatteries()` `["BAT1"]` döner; `charge_control_start_threshold` **yok** →
`chargeStartThreshold = -1` (desteklenmiyor); `charge_types` **yok** →
`setChargeType()` sessizce atlanır (`if (!file.exists()) continue;`).
KCM'de **yalnız "stop" spinbox'ı** görünür, "start" gizli.

KCM tarafı `[KAYNAK]` `kcm/ExternalServiceSettings.cpp`:

```cpp
void ExternalServiceSettings::executeChargeThresholdHelperAction(const QString &actionName,
                                                                 QWindow *parentWindowForKAuth,
                                                                 ...
{
    KAuth::Action action(QStringLiteral("org.kde.powerdevil.chargethresholdhelper.%1").arg(actionName));
    action.setHelperId(QStringLiteral("org.kde.powerdevil.chargethresholdhelper"));
    action.setParentWindow(parentWindowForKAuth);
    ...
    KAuth::ExecuteJob *job = action.execute();
```

UI `[KAYNAK]` `kcm/ui/GlobalConfig.qml`, "Charge Limit" grubu:

```qml
        Item {
            id: chargeLimitHeader
            Kirigami.FormData.label: i18nc("@title:group", "Charge Limit")
            Kirigami.FormData.isSection: true
            visible: chargeStopThresholdSpin.visible || chargeStartThresholdSpin.visible || batteryConservationModeCheck.visible
        }

        QQC2.CheckBox {
            id: batteryConservationModeCheck
            visible: kcm.isBatteryConservationModeSupported
            ...
            text: i18nc("@text:checkbox", "Limit the maximum battery charge")
        }

        QQC2.SpinBox {
            id: chargeStopThresholdSpin
            Kirigami.FormData.label: i18nc(
                "@label:spinbox Battery will stop charging when this charge percentage is reached", ...)
            visible: kcm.isChargeStopThresholdSupported
            ...
        }

        QQC2.SpinBox {
            id: chargeStartThresholdSpin
            Kirigami.FormData.label: i18nc(
                "@label:spinbox Battery will start charging again when this charge percentage is reached, after having hit the stop-charging threshold earlier", ...)
            visible: kcm.isChargeStartThresholdSupported
            to: chargeStopThresholdSpin.value // max value == "always charge right up to charge limit"
            ...
        }
```

Ayrıca daemon da eşiği **okuyor** (bildirim eşiği hesabı için)
`[KAYNAK]` `daemon/powerdevilcore.cpp`:

```cpp
void Core::readChargeThreshold()
{
    KAuth::Action action(QStringLiteral("org.kde.powerdevil.chargethresholdhelper.getthreshold"));
    action.setHelperId(QStringLiteral("org.kde.powerdevil.chargethresholdhelper"));
    KAuth::ExecuteJob *job = action.execute();
    connect(job, &KJob::result, this, [this, job] {
        ...
        qCDebug(POWERDEVIL) << "Charge thresholds: start at" << chargeStartThreshold << "- stop at" << chargeStopThreshold;
    });
    job->start();
}
```

**Ama HİÇBİR YERDE `setthreshold` boot'ta çağrılmıyor** — yalnız KCM'in
`save()`'inde. `[KAYNAK]` grep sonucu: `setthreshold` yalnız
`kcm/ExternalServiceSettings.cpp`'de.

### 4.2 Kalıcılık — düzeltilmemiş, çözüm UPower

`[BELGE]` KDE bug **450551**: _"Battery charge limit is not preserved after
reboot on many laptops that support charge limits; need to write it on every
boot"_ — **CONFIRMED**, son güncelleme **2026-06-29**, "Version Fixed In" **boş**.
Yorum 60'taki anlaşılan çözüm: _"UPower since version 1.90.5 supports enabling
charge limits. If enabled, it will set the charge threshold values on every
boot."_ → Plasma'nın doğrudan sysfs yazmayı bırakıp UPower'a geçmesi.
powerdevil / plasma-workspace / solid'de birden çok MR açık (2025-08 … 2026-03),
**hiçbiri kullanıcıya ulaşmadı**.

`[BELGE]` KDE bug **456537**: _"Changing battery charge limit does not persist
through subsequent boot (ASUS Specific)"_ — **RESOLVED DUPLICATE** of 450551.
Rapor eden not düşmüş: **asusctl bu ayarı koruyor**.

`[BELGE]` LKML, 2026-03, _"[PATCH] platform/x86: asus-wmi: do not enforce a
battery charge threshold"_ — `charge_control_end_threshold_show()`'un geçersiz
eşikte `-ENODATA` dönmesi ve boot'ta 100'e zorlamanın kaldırılması. Tartışmada
Antheas Kapenekakis: _"Powerdevil supports the Asus driver and has done so for
at least a year"_ (Power Management → Advanced Power Settings altında) ve
`-ENODATA` durumunda KDE'nin hata vermeyip **%50'ye düştüğü**.
Denis Benato: UPower'ın yalnız `end_threshold`'u olan pilleri varsayılan olarak
tanımaması sorunu, freedesktop upower MR **#308**.

`[ÖLÇÜM]` **Bu makinede UPower 1.91.3 eşiği zaten yönetiyor:**
`ChargeThresholdSupported=true`, `ChargeThresholdEnabled=true`,
`ChargeEndThreshold=80`, `ChargeStartThreshold=75`,
`ChargeThresholdSettingsSupported=0`.
`/etc/UPower/UPower.conf` içinde charge threshold anahtarı **yok** (yalnız
`ExpectBatteryRecalibration=false` bulunuyor) → değerler UPower'ın kendi
durum deposunda.

### 4.3 Bu makinede üç yazıcı — çakışma haritası

`[ÖLÇÜM]` + `[ÇIKARIM]`:

```
/sys/class/power_supply/BAT1/charge_control_end_threshold   (tek düğüm, değer 80)
   ├── asusd 6.3.10        xyz.ljones  ChargeControlEndThreshold (y, writable)  [ÖLÇÜM]
   ├── UPower 1.91.3       .../battery_BAT1  EnableChargeThreshold(b)          [ÖLÇÜM]
   │                       ChargeEndThreshold=80  ChargeStartThreshold=75
   └── PowerDevil (KDE kurulursa)  chargethresholdhelper  KAuth root           [KAYNAK]
                           yalnız KCM "Uygula" anında yazar, boot'ta yazmaz
```

> **gud kararı `[ÇIKARIM]`:** gud şarj eşiğine **kendi yazmamalı**.
> Bu makinede zaten iki sahibi var (asusd + UPower) ve KDE üçüncüsü olacak.
> gud'un doğru rolü **okuyup göstermek** ve çakışma varsa `gu doctor` ile
> uyarmak. Yazma isteniyorsa **asusd'nin D-Bus'ı üzerinden** yaz
> (`xyz.ljones.ChargeControlEndThreshold`), sysfs'e doğrudan değil — böylece
> asusd'nin kendi kalıcılığı devrede kalır.

### 4.4 Lenovo "conservation mode" — ASUS'ta karşılığı yok

`[KAYNAK]` `chargethresholdhelper_linux.cpp`:

```cpp
static const QString s_conservationModeSysFsPath = QStringLiteral("/sys/bus/platform/drivers/ideapad_acpi/VPC2004:00/conservation_mode");
```
```cpp
// This handles Lenovo's "battery conservation mode" that limits the threshold to a fixed value
// This value differs from model to model (most 55-60%, others ~80%) and is unknown (last checked in Kernel 6.3)
ActionReply ChargeThresholdHelper::getconservationmode(const QVariantMap &args)
```

**PowerDevil'deki tek satıcıya özel kod yolu budur ve Lenovo'ya aittir.**
ASUS için hiçbir özel kod yoktur. Bu, KDE'nin satıcıya özel işleri
üstlenmediğinin (yani gud'un yerini kimsenin almayacağının) kanıtı.

### 4.5 Fan / profil widget'ı — YOK; `platform_profile` — YOK

`[KAYNAK]` grep sonuçları (§2.3): `platform_profile`, `firmware-attributes`,
`asus` → **0 sonuç**. PowerDevil `/sys/firmware/acpi/platform_profile`'a
**hiç dokunmaz**; profil değişimi tamamen ppd'nin işi.
KDE'nin "Power Management" ayarlarında `platform_profile` **görünmez**;
görünen şey ppd'nin `Profiles` listesidir.

**Fan kontrolü, PPT, TGP, Aura, MUX** — PowerDevil'de **hiçbiri yok**.
`daemon/discretegpuhelper.cpp` var ama o yalnız
`hasDualGpu()` / "uygulamayı ayrık GPU ile çalıştır" içindir, güç limiti değil.

`[BELGE]` Karşılaştırılabilir örnek: MControlCenter (MSI için üçüncü parti
kontrol uygulaması) issue **#187** — kullanıcı MCC "Mode" ayarının PowerDevil
tarafından üzerine yazıldığını veya iki uygulamanın senkron olmadığını
bildiriyor. **Aynı sınıf sorunun gud'da tekrarlanmaması için köprü modu doğru
karar.**

### 4.6 Zayıf şarj aletinde profil salınımı — bu makineyi doğrudan ilgilendiren

`[BELGE]` KDE bug **502459**: _"Powerdevil switches to 'on battery' profile when
plugged in but discharging due to weak power supply, which can cause undesirable
effects"_ — **RESOLVED UPSTREAM**, ilk görüldüğü 6.3.4, düzeltildiği **UPower
1.90.9**. Belirti: _"screen dimming, performance dropping, fans spinning down,
the electric plug pictogram disappearing… Then after a few seconds it is
switching back to On Power Supply and keeps cycling."_

`[ÖLÇÜM]` **Bu makine tam o senaryoda:** `ACAD type=Mains online=1` ama gerçek
kaynak `ucsi-source-psy-USBC000:001` = 20 V × 3 A = **60 W USB-C PD**, pil
"Not charging". UPower 1.91.3 kurulu (> 1.90.9), yani hata düzeltilmiş
sürümdeyiz. **Ama §1.8'deki "Switch to power profile" ayarı doldurulmuşsa
bu salınım doğrudan ppd profil salınımına dönüşürdü.** İkisi birlikte
gud için en kötü senaryodur.

---

## 5. `gud` köprü modunda ne yayınlamalı

Köprü modunun tanımı (kullanıcının kararı): **ppd sahibi kalır**; gud ppd'yi
**dinler** ve `quiet`'i `asus-wmi` düğümüne kendi yazar.

### 5.1 gud'un hold'u KDE'de görünür mü — EVET

`[KAYNAK]` §3.4'teki zincir. gud system bus'ta ppd'ye
`HoldProfile(profile, reason, application_id)` çağırırsa:

- ppd `ActiveProfileHolds`'a ekler ve `PropertiesChanged` yayınlar
- PowerDevil `readProperties` ile alır, `profileHoldsChanged` sinyali atar
- applet `updatePowerProfileHolds` ile `ApplicationId`'yi `.desktop`'tan çözer
- kullanıcı **pil applet'ini açtığında** hold satırını ikon+isim+sebeple görür

**GNOME Shell Quick Settings'te GÖRÜNMEZ** (`powerProfiles.js` holds'a hiç
bakmıyor); `gnome-control-center`'ın güç panelinde görünür
(`[ÖLÇÜM]` `strings /usr/bin/gnome-control-center` içinde `ActiveProfileHolds`
ve `No 'ActiveProfileHolds' property on power-profiles-daemon service` var —
`05-ekosistem-rakipler.md` §4.1'den).

**Ama:** kullanıcı KDE'de slider'ı oynatır oynatmaz PowerDevil
`Set(ActiveProfile)` yapar → ppd **tüm hold'ları düşürür** (§3.4).
GNOME'da da aynı. **Hold, kullanıcıya karşı değil, diğer uygulamalara karşı
bir katmandır** — `00-STRATEJI.md` §1 madde 4 aynen geçerli, artık KDE
tarafından da doğrulanmış.

### 5.2 gud'un profil değişikliği KDE'de OSD çıkarır mı — HAYIR

`[ÇIKARIM]` §1.7. gud (veya asusd, veya Fn+F5'in kernel yolu) ppd profilini
değiştirdiğinde KDE'de OSD çıkmaz; **yalnız applet sessizce güncellenir.**
İstersen session tarafındaki GTK GUI şunu çağırabilir:

```bash
gdbus call --session --dest org.kde.plasmashell \
  --object-path /org/kde/osdService \
  --method org.kde.osdService.powerProfileChanged "performance"
```

`[ÇIKARIM]` — KDE kurulu olmadığı için denenmedi. Yalnız `power-saver`,
`balanced`, `performance` dizeleri tanınır; başka dize **boş OSD** üretir.

### 5.3 Tepsi ikonu (SNI) kararı — tersine dönmeli mi?

Durum `[KAYNAK]`: `plasma-workspace` deposunda `statusnotifierwatcher/` ve
`xembed-sni-proxy/` dizinleri var; `statusnotifierwatcher.cpp`
`/StatusNotifierWatcher` nesnesini kaydediyor. → **KDE StatusNotifierItem'ı
yerel olarak destekliyor.** GNOME desteklemiyor (eklenti gerekiyor).

> **Öneri `[ÇIKARIM]`:** Karar **kısmen** tersine dönmeli ama tepsi ikonu
> **birincil arayüz olmamalı**. Gerekçe: bu belgede görüldüğü gibi KDE'nin
> pil applet'i zaten güç profilini, hold'ları, degraded/inhibited durumunu ve
> şarj limitini gösteriyor. gud'un ayrı bir tepsi ikonu **aynı bilgiyi ikinci
> kez** göstermek olur. gud'un tepside göstermeye değer **tek özgün** bilgisi
> `quiet` kipinin gerçekten uygulanıp uygulanmadığıdır (ppd'nin ulaşamadığı
> asus-wmi düğümü). Yani:
>
> - **Faz 1–2'de tepsi ikonu YOK** kararı **korunur** (GNOME'da zaten
>   çalışmaz, KDE'de gereksiz tekrar).
> - **Faz 3+ için opsiyonel:** GTK GUI'nin bir `--tray` bayrağı ile
>   `libayatana-appindicator` / `org.kde.StatusNotifierItem` sunması,
>   **yalnız `quiet` durumunu** ve fan devrini göstermesi. Masaüstü adaptörü
>   `SNI destekleniyor mu` sorusuna cevap verir:
>   `org.kde.StatusNotifierWatcher` session bus'ta kayıtlı mı.

### 5.4 gud'un somut sözleşmesi — köprü modunda

`[ÇIKARIM]`, yukarıdaki tüm kaynaklardan türetilmiş:

1. **ppd'nin `ActiveProfile`'ını ASLA yazma.** Yazarsan hem GNOME'un
   `last-selected-power-profile` GSetting'i hem KDE'nin `configuredProfile`'ı
   ile senkronsuz kalırsın ve **tüm hold'ları düşürürsün**.
2. **`PropertiesChanged` dinle**, `ActiveProfile` değişimini olay kaynağı say,
   `quiet`'i asus-wmi'ye kendin yaz.
3. **Otomasyon gerekiyorsa `HoldProfile` kullan**, `ActiveProfile` değil.
   `ApplicationId` = ters-DNS kimlik + eşleşen `.desktop` dosyası
   (KDE ikon/isim çözer, GNOME g-c-c gösterir).
   `Reason` doğrudan kullanıcıya gösteriliyor → anlaşılır yaz.
   Yalnız `power-saver` ve `performance` tutulabilir.
4. **`gu doctor` kontrol listesi (masaüstünden bağımsız):**
   - `busctl --system get-property … Profiles` → sıra `power-saver, balanced,
     performance` mi? Değilse KDE'de tekerlek/`Meta+B` yönü bozuk.
   - `Profiles` uzunluğu 3 mü? Değilse KDE slider'ı hata bildirimi üretir.
   - `Driver` ilk elemanda `"placeholder"` mı? Öyleyse KDE profil listesi boş.
   - `net.hadess.PowerProfiles` **de** sahipli mi? (Plasma ≤ 6.2 için)
   - `/etc/tuned/ppd.conf` var mı → tuned-ppd modundayız, sırayı oradan doğrula.
   - KDE varsa: `powermanagementprofilesrc` içindeki `PowerProfile`
     anahtarları boş mu? Dolu ise AC/pil geçişinde çakışma uyarısı ver.
   - `charge_control_end_threshold` kaç sahipli? (asusd + UPower + PowerDevil)
5. **Şarj eşiğini gud yazmasın**, asusd D-Bus'ı üzerinden geç (§4.3).
6. **Masaüstü tespiti** için `XDG_CURRENT_DESKTOP` yetmez; bus adı yokla:
   - KDE: session bus'ta `org.kde.Solid.PowerManagement` kayıtlı mı
   - GNOME: session bus'ta `org.gnome.Shell` kayıtlı mı
   - SNI: session bus'ta `org.kde.StatusNotifierWatcher` kayıtlı mı

---

## 6. TuneD / tuned-ppd durumu ve CachyOS

| soru | cevap | kanıt |
|---|---|---|
| PowerDevil'in yerel TuneD desteği var mı? | **Hayır**, tek satır bile yok | `[KAYNAK]` grep, master `54eded2` |
| TuneD Plasma'da nasıl çalışıyor? | `tuned-ppd` ppd bus adını sahiplenerek | `[KAYNAK]` `tuned/consts.py`, systemd birimi |
| Plasma 6.2'de tuned desteği eklendi mi? | Hayır. Plasma **6.3** eski `net.hadess` adını bıraktı, tuned **PR #684** ile yeni adı aldı | `[KAYNAK]` `223b927a` + `[BELGE]` PR #684 |
| tuned-ppd hangi bus adlarını alıyor? | **İkisini de** (`org.freedesktop.UPower.PowerProfiles` + `net.hadess.PowerProfiles`) | `[ÖLÇÜM]` paket içindeki `tuned-ppd.service` |
| tuned-ppd `Version` ne diyor? | `"0.23"` (`PPD_API_COMPATIBILITY`), gerçek tuned sürümü değil | `[KAYNAK]` |
| tuned-ppd `Driver` ne diyor? | Sabit `"tuned"` | `[KAYNAK]` `DRIVER = "tuned"` |
| Sıra hatası tuned'ın mı? | **Hayır.** Upstream ve CachyOS `ppd.conf`'ları doğru sıralı. NixOS'un INI üreticisi alfabetik sıralıyor | `[KAYNAK]` + `[ÖLÇÜM]` |
| CachyOS varsayılanı ne? | **Bu makinede `power-profiles-daemon 0.30-3`**; tuned kurulu değil | `[ÖLÇÜM]` `pacman -Q` |
| CachyOS TuneD'e geçebilir mi? | Paketleri hazır (`tuned-cachy`, `tuned-cachy-ppd`), `Provides`+`Conflicts` ile ppd'nin yerine geçiyor. Öneri issue **CachyOS-Settings#216** hâlâ açık, karar yok | `[ÖLÇÜM]` + `[BELGE]` |
| tuned-ppd'nin `sysfs_acpi_monitor` özelliği ne? | `/sys/firmware/acpi/platform_profile`'ı inotify ile izleyip **firmware kaynaklı** değişimde (Fn tuşu) PPD profilini değiştiriyor. Varsayılan `true` | `[KAYNAK]` |

`sysfs_acpi_monitor` ayrıntısı önemli `[KAYNAK]` `tuned/ppd/controller.py`:

```python
PLATFORM_PROFILE_PATH = "/sys/firmware/acpi/platform_profile"
PLATFORM_PROFILE_MAPPING = {
    "low-power": PPD_POWER_SAVER,
    "balanced": PPD_BALANCED,
    "performance": PPD_PERFORMANCE
}
```

```python
class PlatformProfileEventHandler(pyinotify.ProcessEvent):
    """
    Event handler for switching PPD profiles based on the
    ACPI platform profile

    This handler should only invoke a PPD profile change if the
    change of the file at PLATFORM_PROFILE_PATH comes from within
    the kernel (e.g., when the user presses Fn-L on a Thinkpad laptop).
    This is currently detected as the file being modified without
    being opened before.
    """
```

> **Bu makine için doğrudan sonuç `[ÇIKARIM]`:** `00-STRATEJI.md` §0'da
> ölçülen "toplu ACPI düğümü iki sağlayıcının kesişimi, `quiet` yok" durumunda
> tuned-ppd'nin `PLATFORM_PROFILE_MAPPING`'i `low-power` arıyor ama toplu
> düğüm yalnız `balanced`/`performance` sunuyor → **tuned-ppd de `quiet`'e
> ulaşamaz.** TuneD'e geçmek bu makinenin asıl sorununu çözmez.
> Ayrıca `Fn+F5` bu makinede kernel içinde `platform_profile_cycle()`'a
> çevriliyor (`09-tuslar-kisayollar.md`) — yani tuned-ppd'nin inotify izleyicisi
> burada **çalışırdı**, ppd'nin öyle bir özelliği yok. Bu, TuneD'in bu makinede
> **tek somut avantajı**. Not olarak dursun.

---

## 7. Strateji r2'ye etkileri

| r2 maddesi | değişiklik |
|---|---|
| **Faz 1 kısayolu** (`gsettings … custom-keybindings`) | GNOME'a özel kalır **ama KDE'de zaten hazır bir kısayol var**: PowerDevil `Meta+B` ve `Qt::Key_Battery` ile profil döngüsü sunuyor (KGlobalAccel bileşeni `powerdevil`, eylem `powerProfile`). **KDE'de gud kendi profil-döngü kısayolunu KURMAMALI** — çakışır ve kullanıcı iki farklı davranış görür. gud'un KDE'de kuracağı kısayollar ROG tuşu / Fn+F4 gibi **PowerDevil'in kullanmadığı** tuşlarla sınırlı olmalı; kurulum yolu `kwriteconfig6 --file kglobalshortcutsrc` (bu makinede doğrulanamaz). |
| **Faz 2, 60 Hz geçişi** (`org.gnome.Mutter.DisplayConfig`) | Bu belgenin kapsamı dışı; ama aynı kalıp geçerli: KDE'de karşılığı `org.kde.KWin.Display` / `kscreen-doctor`. Adaptörün üçüncü metodu. |
| **"Tepsi ikonu YOK" kararı** | **Faz 1–2 için KORUNUR.** Gerekçe değişti: artık "GNOME SNI desteklemiyor" değil, "**KDE'nin pil applet'i gud'un göstereceği her şeyi zaten gösteriyor**" (profil, hold, degraded, inhibited, şarj limiti). Faz 3+ için `--tray` opsiyonel; tespit `org.kde.StatusNotifierWatcher` bus adıyla. |
| **ppd "köprü" kararı** | **Kaynak koduyla desteklendi ve güçlendi.** §2.5 tablosu iki masaüstünün ppd sözleşmesinin gerçekten farklı olduğunu gösteriyor (placeholder, hold görünürlüğü, profil sayısı, sıra bağımlılığı, bus adı sürümü). Devralma **beş** ayrı dosya kurulumu + iki bus adı + systemd kilitlerini gevşetme demek (§3.3). |
| **YENİ — masaüstü adaptörü sözleşmesi** | Güç profili için adaptörün **hiçbir masaüstüne özel kodu olmamalı**: iki masaüstü de aynı `org.freedesktop.UPower.PowerProfiles` yüzeyini okuyor. Adaptörün güç profili için tek işi **OSD** (KDE'de `org.kde.osdService`, GNOME'da yok) ve **kısayol kurulumu**. |
| **YENİ — `gu doctor` genişletmesi** | §5.4-4'teki yedi kontrol. Bunların altısı masaüstünden bağımsız, biri KDE'ye özel. |
| **YENİ — şarj eşiği sahiplik uyarısı** | Bu makinede zaten iki sahip var (asusd + UPower 1.91.3); KDE kurulunca üç olur ve KDE **boot'ta yeniden yazmaz** (bug 450551 açık). gud yazmamalı, asusd D-Bus'ı üzerinden geçmeli. |
| **YENİ — AC/pil profil çakışması** | KDE'nin "Switch to power profile" ayarı varsayılan boş ama doldurulabilir; doldurulursa her fiş takma/çekmede gud'un hold'u düşer. `gu doctor` uyarmalı. |

---

## 8. Açık sorular

1. **KDE kurulmadan doğrulanamayanlar.** `kglobalshortcutsrc` grup/anahtar
   yapısı, `powermanagementprofilesrc` grup adları, `org.kde.osdService`
   çağrısının gerçekten çalışması, slider'ın 2-profil durumundaki tam davranışı.
   → Bir Plasma oturumu (VM veya ikinci session) kurulup **tek seferlik**
   doğrulanmalı.
2. **Plasma 6.8'de `PowerProfileItem.qml` slider'ı `profiles.length`'e
   bağlanacak mı?** Şu an `from: 0, to: 2` sabit. Upstream'e bir MR bu
   belgeden çıkabilir.
3. **`Meta+B` döngüsünün `profileChoices`'a bilinmeyen profil adı girdiğinde
   davranışı** — dördüncü bir profil adı sunulursa döngü dört adımlı olur mu?
   Kaynak koddan evet görünüyor ama OSD'nin boş çıkması ve slider'ın -1'e
   düşmesi denenmedi.
4. **`ChargeThresholdSettingsSupported = 0`** UPower 1.91.3'te ne anlama
   geliyor? (`[ÖLÇÜM]` bu makinede 0.) UPower kaynak kodu okunmadı.
5. **CachyOS TuneD'e geçerse** `cachyos-gaming` / `cachyos-desktop` /
   `cachyos-powersave` profillerinin bu makinedeki `platform_profile` ve
   `epp` üzerindeki etkisi ne olur? tuned-cachy profilleri okunmadı.
6. **PowerDevil'in `refreshActions()` yarışı** — ppd bus adı için
   `QDBusServiceWatcher` eklenmesi upstream'e bildirilmeli mi? Şu an
   `activatableServiceNames()` maskeliyor ama `.service` dosyası olmayan
   bir sağlayıcı için gerçek bir hata.

---

## 9. Kaynaklar

**KDE PowerDevil kaynak kodu** — `invent.kde.org/plasma/powerdevil`,
master HEAD `54eded2` (2026-07-30), `PROJECT_VERSION = 6.7.80`, erişim 2026-07-31:

- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/actions/bundled/powerprofile.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/actions/bundled/powerprofile.h
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/actions/bundled/org.freedesktop.UPower.PowerProfiles.xml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/actions/bundled/org.kde.Solid.PowerManagement.Actions.PowerProfile.xml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/actions/bundled/powerdevilpowerprofileaction.json
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/powerdevilcore.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/chargethresholdhelper_linux.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/daemon/CMakeLists.txt
- https://invent.kde.org/plasma/powerdevil/-/raw/master/kcm/PowerProfileModel.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/kcm/ExternalServiceSettings.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/kcm/ui/GlobalConfig.qml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/kcm/ui/ProfileConfig.qml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/PowerDevilProfileSettings.kcfg
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/main.qml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/PowerProfileItem.qml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/PopupDialog.qml
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/plugin/powerprofilescontrol.cpp
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/plugin/powerprofilescontrol.h
- https://invent.kde.org/plasma/powerdevil/-/raw/master/applets/batterymonitor/plugin/applicationdata_p.cpp
- Sürüm dalları: `.../-/raw/Plasma/6.1|6.2|6.3|6.4|6.7/daemon/actions/bundled/powerprofile.cpp`
- Commit'ler: `223b927a` (2024-09-13, yeni bus adı), `4ef20b21` (2024-09-10, Meta+B döngüsü), `9f273691` (2024-06-08, isSupported), `b4329f0e` (2024-03-12, boş liste koruması), `5c8fe351` + `510a47d9` (2021-08-03, hold + degraded), `374c6482` (2021-07-21, ppd entegrasyonu)

**KDE plasma-workspace:**
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/shell/osd.cpp
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/shell/osd.h
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/statusnotifierwatcher/statusnotifierwatcher.cpp

**power-profiles-daemon** — `gitlab.freedesktop.org/upower/power-profiles-daemon`, `main`, erişim 2026-07-31:
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/power-profiles-daemon.c
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-profile.h
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-profile.c
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-driver-placeholder.c

**TuneD** — `github.com/redhat-performance/tuned`, `master`, erişim 2026-07-31:
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/controller.py
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/config.py
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/ppd.conf
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/consts.py
- https://github.com/redhat-performance/tuned/pull/684 — "tuned-ppd: Support the new UPower PPD namespace"

**Hata kayıtları / tartışmalar:**
- https://github.com/NixOS/nixpkgs/issues/482325 — tuned ppd.conf sıra hatası → plasma-powerdevil
- https://bugs.kde.org/show_bug.cgi?id=492859 — ppd 0.22 sonrası applet ppd'yi geç görüyor · RESOLVED FIXED · 6.2.3
- https://bugs.kde.org/show_bug.cgi?id=495602 — "KDE's power management expects tuned-ppd, does not work with power-profiles-daemon" · RESOLVED WORKSFORME · 6.2.2
- https://bugs.kde.org/show_bug.cgi?id=450551 — şarj limiti boot'ta korunmuyor · **CONFIRMED, açık** (2026-06-29)
- https://bugs.kde.org/show_bug.cgi?id=456537 — ASUS'a özgü şarj limiti kalıcılığı · RESOLVED DUPLICATE (→450551)
- https://bugs.kde.org/show_bug.cgi?id=502459 — zayıf şarj aletinde profil salınımı · RESOLVED UPSTREAM · UPower 1.90.9
- https://bugs.kde.org/show_bug.cgi?id=475255 — applet'ten profil seçimi çalışmıyor, `powerprofilesctl` çalışıyor
- https://github.com/dmitry-s93/MControlCenter/issues/187 — üçüncü parti satıcı uygulaması ↔ PowerDevil ↔ ppd çakışması
- https://github.com/CachyOS/CachyOS-Settings/issues/216 — CachyOS'un ppd→TuneD geçiş önerisi (açık)
- https://gitlab.freedesktop.org/upower/upower/-/merge_requests/308 — yalnız `end_threshold` olan pillerin UPower'da tanınması
- https://lkml.iu.edu/hypermail/linux/kernel/2603.0/06961.html — LKML, "platform/x86: asus-wmi: do not enforce a battery charge threshold" (2026-03)

**Belgeler:**
- https://blogs.kde.org/2024/04/23/powerdevil-in-plasma-6.0-and-beyond/ — Plasma 6.0 OSD switcher, Meta+B
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://packages.cachyos.org/package/cachyos/any/tuned-cachy-ppd

**Bu makinede ölçülenler (2026-07-31 gecesi):**
`busctl --system introspect org.freedesktop.UPower.PowerProfiles …` ·
`busctl --system get-property … Profiles Version Actions ActiveProfileHolds` ·
`busctl list --system` · `busctl --system tree xyz.ljones.Asusd` ·
`busctl --system introspect org.freedesktop.UPower /org/freedesktop/UPower/devices/battery_BAT1` ·
`pacman -Q/-Si/-Ss` · `systemctl list-unit-files` ·
`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service` ·
`/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf` ·
`/usr/share/polkit-1/actions/power-profiles-daemon.policy` ·
`/usr/lib/systemd/system/power-profiles-daemon.service` ·
`gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml` ·
`gsettings list-recursively org.gnome.settings-daemon.plugins.power` ·
`upower --version` · `ls /sys/class/power_supply/` ·
`tuned-cachy-ppd-2.27.0-3-any.pkg.tar.zst` indirildi ve açıldı (kurulmadı)

**İç kaynaklar:**
- `/home/boogie/Projeler/gu606ax/00-STRATEJI.md` (r2, 856 satır)
- `/home/boogie/Projeler/gu606ax/arastirma/05-ekosistem-rakipler.md` §4.1–4.3 (GNOME `powerProfiles.js` tam metni)
- `/home/boogie/Projeler/gu606ax/arastirma/09-tuslar-kisayollar.md` (Fn+F5 kernel yolu)
