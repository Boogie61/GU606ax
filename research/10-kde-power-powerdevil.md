# 10 — KDE PowerDevil power profile architecture and its relationship to `power-profiles-daemon`

**Date:** 2026-07-31, night
**Machine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · **only GNOME/Wayland installed**
**Task:** work out the KDE side for the desktop adapter layer

> ## Evidence class rule — mandatory in this document
>
> | tag | meaning |
> |---|---|
> | `[MEASURED]` | obtained tonight by running a command on this machine. **GNOME/ppd/UPower/asusd/pacman side only.** |
> | `[SOURCE]` | read verbatim from KDE/ppd/tuned source code, with commit/file/line given |
> | `[DOC]` | official documentation, bug tracker, release notes |
> | `[INFERENCE]` | derived by reasoning from source code, **not verified by running it** |
>
> **KDE Plasma is NOT INSTALLED on this machine.** No KDE behavior in this document
> is "measured". The entire KDE side is `[SOURCE]`, `[DOC]` or `[INFERENCE]`.
> Tree used: `invent.kde.org/plasma/powerdevil` **master HEAD `54eded2`,
> 2026-07-30**, `PROJECT_VERSION = 6.7.80`; release branches `Plasma/6.0 … Plasma/6.7`
> were also pulled separately.

---

## Summary

**In one sentence:** PowerDevil contains **zero hardware code** where power profiles
are concerned; the words `platform_profile`, `asus`, `tuned` **never appear** in the
code base; all it does is connect to the `org.freedesktop.UPower.PowerProfiles`
system-bus name and re-publish it on the session bus as
`org.kde.Solid.PowerManagement.Actions.PowerProfile` — meaning that for KDE, ppd is
**the single, mandatory** gateway.

Twelve points:

1. **The bus name depends on the version.** Plasma **6.2 and earlier speak only
   `net.hadess.PowerProfiles`**, Plasma **6.3+ only
   `org.freedesktop.UPower.PowerProfiles`**. The transition commit is `223b927a`
   (2024-09-13); it landed on master after the 6.2 branch was cut. There is **no**
   version that listens on both names — if you take over, you must own **both names**
   (ppd 0.30 and tuned-ppd do exactly that).
2. **PowerDevil reads only 5 of ppd's properties:** `ActiveProfile`, `Profiles`,
   `PerformanceInhibited`, `PerformanceDegraded`, `ActiveProfileHolds`.
   `Version`, `Actions`, `ActionsInfo`, `BatteryAware`, `SetActionEnabled`
   are **never read/called.**
3. **Profile mapping is done BY NAME; ORDER matters in only two places:**
   (a) the profile cycle of the `Meta+B` / `Key_Battery` shortcut, (b) the
   **mouse wheel** on the tray icon. The slider and the KCM dropdown use KDE's own
   fixed `[power-saver, balanced, performance]` array and are unaffected by order.
   **NixOS#482325 was verified from source and narrowed down.**
4. **The `Driver` key is critical in exactly one place:** if the `Driver` value of the
   **first** element of `Profiles` is `"placeholder"`, PowerDevil **empties the
   profile list entirely.**
5. **If ppd is missing, KDE does not hide the control, it shows an explanatory text.**
   GNOME's `this.visible = g_name_owner !== null` behavior has no KDE equivalent;
   KDE prints one of three different texts (TLP installed / ppd installed but no
   profiles / no ppd at all). **This means the GNOME "the control vanishes" pitfall
   does not exist on KDE, but in its place there is the "wrong text that tries to make
   the user install a package" pitfall.**
6. **PowerDevil has NO TuneD support.** On a fresh clone,
   `grep -rin tuned --include=*.cpp,h,qml,json,kcfg` → **0 results**. TuneD works only
   because `tuned-ppd` owns the ppd bus name. Nothing called "tuned support" was added
   in Plasma 6.2+; what was added was tuned-ppd **taking the new bus name**
   (tuned PR #684).
7. **`isTlpInstalled` is TLP, not TuneD** — `QStandardPaths::findExecutable("tlp")`.
   It is used only for an informational text and has no functional effect whatsoever.
8. **`ActiveProfileHolds` IS SHOWN to the user on KDE**, and `ApplicationId` is turned
   into a human-readable name + icon via
   `KService::serviceByStorageId(ApplicationId + ".desktop")`. GNOME Shell Quick
   Settings **never shows** holds (gnome-control-center does).
   → **gud's hold is visible on KDE, invisible in the GNOME tray.** That is the
   asymmetry the adapter has to know about.
9. **The charge limit EXISTS on KDE and writes directly to sysfs.** The
   `chargethresholdhelper` KAuth root helper writes to the
   `/sys/class/power_supply/*/charge_control_start_threshold`,
   `charge_control_end_threshold` and `charge_types` nodes. **On this machine asusd
   also writes to the same node (`xyz.ljones` `ChargeControlEndThreshold`) and
   UPower 1.91.3 writes to it too (`EnableChargeThreshold`)** → three writers.
10. **KDE does not re-apply the charge limit at boot** (bug 450551, **CONFIRMED, still
    unfixed as of 2026-06-29**). The apparent resolution is to hand it off to UPower.
    UPower 1.90.5+ writes it on every boot. **[MEASURED]** on this machine UPower
    1.91.3 reports `ChargeThresholdEnabled=true`, `ChargeEndThreshold=80`,
    `ChargeStartThreshold=75`.
11. **PowerDevil has a "Switch to power profile" setting tied to the AC/battery
    profile** and **its default is empty** (= "Leave unchanged"). If the user fills it
    in, PowerDevil **forcibly changes** the ppd profile on every AC/battery transition
    — this is the most likely source of conflict for the gud bridge.
12. **On CachyOS the `tuned-cachy-ppd` package `Provides`+`Conflicts` with
    `power-profiles-daemon`.** **[MEASURED]** the package was downloaded and unpacked:
    the order in its `/etc/tuned/ppd.conf` is **correct**
    (`power-saver, balanced, performance`), so NixOS's ordering bug does not appear
    out of the box on CachyOS — but if the user edits the file and breaks the order,
    the wheel direction reverses on KDE.

---

## 0. The measured side — raw outputs

Everything in this section is `[MEASURED]`, on the night of 2026-07-31.

### 0.1 The full D-Bus face of ppd 0.30 on this machine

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

The `Profiles` property in full:

```
$ busctl --system get-property org.freedesktop.UPower.PowerProfiles \
        /org/freedesktop/UPower/PowerProfiles \
        org.freedesktop.UPower.PowerProfiles Profiles
aa{sv} 3 \
 4 "Profile" s "power-saver" "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple" \
 4 "Profile" s "balanced"    "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple" \
 4 "Profile" s "performance" "CpuDriver" s "intel_pstate" "PlatformDriver" s "platform_profile" "Driver" s "multiple"
```

**The order is `power-saver, balanced, performance`. `Driver` = `"multiple"`.**
The new `CpuDriver`/`PlatformDriver` keys exist in ppd 0.30; **PowerDevil does not
read them**, it looks only at the old `Driver` key (§1.4).

### 0.2 Bus name ownership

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

**ppd 0.30 owns both names at once** (same PID 2421). This means both Plasma 6.2 and
earlier and 6.3+ find the same daemon.

### 0.3 Installed packages and CachyOS's TuneD alternative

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

`power-profiles-daemon.service` is **disabled but running** → it comes up through
D-Bus activation. This shows why the `activatableServiceNames()` check (§1.3) is
critical.

### 0.4 Charge limit — three writers, one node

```
$ ls /sys/class/power_supply/
ACAD  BAT1  ucsi-source-psy-USBC000:001  ucsi-source-psy-USBC000:002

$ cat /sys/class/power_supply/BAT1/charge_control_end_threshold
80
# charge_control_start_threshold   → ABSENT
# charge_types                     → ABSENT  (only ucsi-source-psy has charge_type)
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

**Three separate owners manage the same `charge_control_end_threshold` node:**
asusd (`xyz.ljones.ChargeControlEndThreshold`), UPower 1.91.3
(`EnableChargeThreshold` + its own persistence) and — if KDE is installed —
PowerDevil's KAuth helper (§4.1). Note: the battery is **BAT1**, not BAT0;
and `charge_control_start_threshold` **does not exist** — the
`ChargeStartThreshold=75` that UPower reports does not come from the kernel but from
UPower's own computation.

### 0.5 The GNOME side — the comparison baseline

```
$ gnome-shell --version
GNOME Shell 50.3
$ gsettings list-recursively org.gnome.settings-daemon.plugins.power | grep profile
org.gnome.settings-daemon.plugins.power power-saver-profile-on-low-battery true
```

The interface XML that GNOME reads (extracted from the gresource) is **older** than
ppd 0.30: `BatteryAware`, `SetActionEnabled`, `ActionsInfo` are **missing**; the list
inside it is `HoldProfile`, `ReleaseProfile`, `ProfileReleased`, `ActiveProfile`,
`PerformanceInhibited`, `PerformanceDegraded`, `Profiles`, `Actions`,
`ActiveProfileHolds`, `Version`.

```bash
gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource \
  /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml
```

→ **KDE's `daemon/actions/bundled/org.freedesktop.UPower.PowerProfiles.xml` file and
the XML in GNOME's gresource are practically IDENTICAL** (full text in §1.6).
Both desktops target the ppd 0.20-era API. **This is the best possible news for a
common abstraction: the surface to target is single and narrow.**

---

## 1. How PowerDevil uses ppd

A single file: `daemon/actions/bundled/powerprofile.cpp` (+`.h`). The plugin id is
`PowerProfile`, in the `powerdevil/action` plugin namespace.

### 1.1 Bus name and path — by version

`[SOURCE]` `daemon/actions/bundled/powerprofile.cpp`, master:

```cpp
static const QString activeProfileProperty = QStringLiteral("ActiveProfile");
static const QString profilesProperty = QStringLiteral("Profiles");
static const QString performanceInhibitedProperty = QStringLiteral("PerformanceInhibited");
static const QString performanceDegradedProperty = QStringLiteral("PerformanceDegraded");
static const QString profileHoldsProperty = QStringLiteral("ActiveProfileHolds");

static const QString ppdName = QStringLiteral("org.freedesktop.UPower.PowerProfiles");
static const QString ppdPath = QStringLiteral("/org/freedesktop/UPower/PowerProfiles");
```

Branch-by-branch verification `[SOURCE]`:

| branch | `ppdName` | `ppdPath` |
|---|---|---|
| `Plasma/6.1` | `net.hadess.PowerProfiles` | `/net/hadess/PowerProfiles` |
| `Plasma/6.2` | `net.hadess.PowerProfiles` | `/net/hadess/PowerProfiles` |
| `Plasma/6.3` | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |
| `Plasma/6.4` | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |
| `Plasma/6.7` / master | `org.freedesktop.UPower.PowerProfiles` | `/org/freedesktop/UPower/PowerProfiles` |

The transition commit `[SOURCE]` — `223b927a`, **2024-09-13**,
_"daemon/actions/powerprofile: Use the new D-Bus names for p-p-d"_. The gist of the
diff:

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
The same commit also added the `Version` property to the XML (but it is **not read**,
§1.2).

The same commit deleted `daemon/dbus/net.hadess.PowerProfiles.xml`; an **orphaned
`net.hadess.PowerProfiles.xml.license` file is still sitting in the repository** — a
trace of the old name.

> **This exactly explains why tuned PR #684 ("tuned-ppd: Support the new UPower PPD
> namespace") had to make it in before Plasma 6.3.**
> From the PR comment: _"Plasma 6.3 release needs this change to properly detect that
> tuned-ppd is installed"_ — because 6.3 no longer looks at `net.hadess`.

### 1.2 The properties PowerDevil reads and DOES NOT read

`[SOURCE]` `PowerProfile::readProperties()` — only five keys:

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

A `GetAll` is done at startup, and after that it is fed by `PropertiesChanged`:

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

**Two critical points:**

- The `invalidated` list is **ignored** (`Q_UNUSED`). If a fake ppd reports a property
  as `invalidated`, KDE sees nothing at all.
  → **Sending the values in the `changed` map of the `PropertiesChanged` signal is
  MANDATORY**; the `invalidated` route is dead on KDE.
- If `GetAll` fails it **returns silently** and does not try again. There is no retry.

**Not read:** `Version`, `Actions`, `ActionsInfo`, `BatteryAware`.
**Not called:** `SetActionEnabled`.

### 1.3 `isSupported()` — the action may never exist at all

`[SOURCE]`:

```cpp
bool PowerProfile::isSupported()
{
    return QDBusConnection::systemBus().interface()->activatableServiceNames().value().contains(ppdName)
        || QDBusConnection::systemBus().interface()->isServiceRegistered(ppdName).value();
}
```

The second condition was added by `9f273691` (2024-06-08)
(_"PowerProfile: report supported when ppd service is already online"_).
In Plasma 6.1 and earlier there was **only** `activatableServiceNames()` — meaning a
daemon without a D-Bus activation `.service` file would not be seen on Plasma 6.1
even if it was already running.

If `isSupported()` returns `false`, the action is **never created** and
`/org/kde/Solid/PowerManagement/Actions/PowerProfile` is **not registered** on the
session bus `[SOURCE]` `daemon/powerdevilcore.cpp`:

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

Plugin metadata `[SOURCE]` `powerdevilpowerprofileaction.json`:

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

**Where `refreshActions()` is called** `[SOURCE]` — only two places:
once from inside `Core::onCoreReady` (line 177) and on the
`ScreenBrightnessController::displayIdsChanged` signal.
**There is no `QDBusServiceWatcher` for the ppd bus name.**

> `[INFERENCE]` **The sneakiest pitfall in the takeover scenario:** if gud masks ppd
> and takes over the name but **does not install** the
> `/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`
> file, PowerDevil will never see a gud that starts after PowerDevil, and the
> `PowerProfile` action stays absent for the whole session. For the user that means
> "the power mode disappeared on KDE". KDE bug **492859** ("As of
> power-profiles-daemon-0.22, Power and Battery Applet doesn't detect power
> profiles until powerdevil is restarted", RESOLVED FIXED, 6.2.3) is exactly this
> class of failure actually happening — the root cause in the comment is
> _"ppd starts too late for powerdevil"_.
> The fix was made on the applet side (`46a49ded`, `e096c7e2`, 6.2 backport
> `fdaf3a64`); **the `refreshActions()` race on the daemon side is still there**, the
> `activatableServiceNames()` check masks it.

### 1.4 How the `Profiles` array is interpreted — the `placeholder` rule

The interpretation rule is three lines (the block in §1.2):

1. If the array is **empty** → `profileChoices` is empty.
2. If the `Driver` value of the **first** element is **`"placeholder"`** →
   `profileChoices` is **completely empty** (the other elements are not even looked
   at).
3. Otherwise the `Profile` value of every element is appended to the list **in order**.

The `!profiles.isEmpty()` guard was added by `b4329f0e` (2024-03-12):

```diff
-        if (profiles.first()[QStringLiteral("Driver")] != QLatin1String("placeholder")) {
+        if (!profiles.isEmpty() && profiles.first()[QStringLiteral("Driver")] != QLatin1String("placeholder")) {
```
→ **On Plasma 6.0, sending an empty `Profiles` array drives PowerDevil into undefined
behavior via `first()`.** 6.1+ is safe.

What `placeholder` means on the ppd side `[SOURCE]` `src/ppd-driver-placeholder.c`:

```c
  g_object_set (object,
                "driver-name", "placeholder",
                "profiles", PPD_PROFILE_POWER_SAVER | PPD_PROFILE_BALANCED,
                NULL);
```

So when ppd cannot find any real platform driver it installs a fake driver offering
`power-saver`+`balanced`; KDE recognizes this and says **"no profiles"**.
GNOME has **no such check** — GNOME mistakes the placeholder for real profiles and
shows two buttons (but the menu does not open because of `menuEnabled = size > 2`).

What happens if the `Driver` key is **missing**? `[INFERENCE]`
`profiles.first()["Driver"]` returns an invalid `QVariant`, `!= "placeholder"` is
**true** → the list gets filled. So `Driver` is **technically optional** for
PowerDevil. But ppd 0.30 still sends it for compatibility (`"multiple"`) and
tuned-ppd sends `"tuned"` — **always send it when taking over**; any string other than
`"placeholder"` will do.

### 1.5 ORDER dependency — verifying NixOS#482325 from source

**The claim** `[DOC]` NixOS/nixpkgs issue **#482325**, title:
_"tuned: profiles in ppd.conf are listed in the wrong order (different from
power-profiles-daemon's) which causes KDE's plasma-powerdevil to misbehave"_.
Content: KDE's system tray power profile switcher expects the profiles in
`[power-saver, balanced, performance]` order; `/etc/tuned/ppd.conf` produces
`[balanced, performance, power-saver]` because _"the INI file generator
sorts the keys alphabetically"_.

**Result of verification from source: the claim is TRUE but NARROW.** PowerDevil
matches profiles **by name**; there are **exactly two** order-dependent places, no
third.

#### (a) ORDER DEPENDENT — the global shortcut cycle

`[SOURCE]` `powerprofile.cpp`, `PowerProfile::PowerProfile()`:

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

`indexOf` + `(i+1) % size` → **the order ppd gives is directly the cycle order.**
It arrived with commit `4ef20b21` (2024-09-10, _"Cycle through power profiles on
Meta+B with non-interactive OSD"_) → **Plasma 6.3+**.

**Shortcuts: `Qt::Key_Battery` (= XF86Battery) and `Meta+B`.**
Component: KGlobalAccel `powerdevil` / action id `powerProfile`.

#### (b) ORDER DEPENDENT — the mouse wheel on the tray icon

`[SOURCE]` `applets/batterymonitor/main.qml` (identical on master and `Plasma/6.4`):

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

`profiles` = `profileChoices` = the ppd order. **Scrolling the wheel up should move
toward "more performance"; if the ppd order is broken, both the direction and the
adjacency are broken.**

#### (c) ORDER INDEPENDENT — the slider

`[SOURCE]` `applets/batterymonitor/PowerProfileItem.qml`:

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

**The array is KDE's own constant.** The slider is unaffected by the ppd order.

> `[INFERENCE]` **But the slider has a bug of its own:** `from: 0, to: 2` is
> **hard-coded**, it does not look at `profiles.length`. If ppd offers only two
> profiles (e.g. no `performance`), the slider is still drawn with three positions and
> dragging to the third position sends
> `activateProfileRequested("performance")` → ppd returns the error
> `"Cannot switch to unavailable profile 'performance'"` →
> `m_profileError` → the user gets a **"Failed to activate performance mode"**
> notification. **The gud bridge must never drop the profile count below 3.**

#### (d) ORDER INDEPENDENT — the KCM dropdown

`[SOURCE]` `kcm/PowerProfileModel.cpp`:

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

`contains()` → **by name**, order is ignored. Also, **unknown profile names are
silently skipped** (same as GNOME's `PROFILE_PARAMS` behavior).

#### (e) Where the ordering bug comes from — the tuned side

`[SOURCE]` `tuned/ppd/controller.py`:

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

`[SOURCE]` `tuned/ppd/config.py`:

```python
        profile_dict_ac = dict(cfg[PROFILES_SECTION])
        ...
        profile_dict_dc = profile_dict_ac | dict(cfg[BATTERY_SECTION]) if self._battery_detection else profile_dict_ac
```

In Python 3's configparser, `dict(cfg[...])` **preserves file order**; the `|` merge
preserves the order of the left operand, and the `[battery]` keys must be a subset of
`[profiles]` (the code validates this). → **The `Profiles` order = the line order in
the `[profiles]` section of `/etc/tuned/ppd.conf`. Full stop.**

`[SOURCE]` tuned upstream's out-of-the-box `ppd.conf` is **in the correct order**:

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

`[MEASURED]` the `/etc/tuned/ppd.conf` extracted from CachyOS's own package
(`tuned-cachy-ppd-2.27.0-3-any.pkg.tar.zst` was downloaded and unpacked, **not
installed**) — **it is in the correct order too**:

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

→ **The ordering bug is NixOS's INI generator's fault, not tuned's.**
It does not occur out of the box on CachyOS or Arch. **But `/etc/tuned/ppd.conf` is a
user-editable file, and sorting its lines alphabetically breaks KDE.** An item for
gud's health check (`gu doctor`):
*"Is the ppd `Profiles` order `power-saver, balanced, performance`?"*

#### (f) ppd's own ordering guarantee — why this order is "correct"

`[SOURCE]` `src/ppd-profile.h`:

```c
typedef enum {
  PPD_PROFILE_POWER_SAVER  = 1 << 0,
  PPD_PROFILE_BALANCED     = 1 << 1,
  PPD_PROFILE_PERFORMANCE  = 1 << 2
} PpdProfile;
```

`[SOURCE]` `src/power-profiles-daemon.c`, `get_profiles_variant()`:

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

The order comes from the bit mask → **always** `power-saver, balanced, performance`.
It is also written down as a contract in the interface XML: _"This list is guaranteed
to be sorted in the same order that the profiles are listed above."_

### 1.6 PowerDevil's own D-Bus interface — the adapter's real target

Session bus, service `org.kde.Solid.PowerManagement`, path
`/org/kde/Solid/PowerManagement/Actions/PowerProfile`.

`[SOURCE]` `daemon/actions/bundled/org.kde.Solid.PowerManagement.Actions.PowerProfile.xml` — **full text**:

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

**Note: these are METHODS, not properties.** `profileChoices()` is a method, not a
D-Bus property. It cannot be read with `org.freedesktop.DBus.Properties.Get`.

For comparison, the interface XML PowerDevil copied from ppd
`[SOURCE]` `daemon/actions/bundled/org.freedesktop.UPower.PowerProfiles.xml` —
**full text** (practically identical to the copy in GNOME's gresource):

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

### 1.7 `setProfile` and the OSD

`[SOURCE]`:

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

**`setProfile` does NOT validate against `m_profileChoices`.** Only `holdProfile`
validates:

```cpp
unsigned int PowerProfile::holdProfile(const QString &profile, const QString &reason, const QString &applicationId)
{
    if (!m_profileChoices.contains(profile)) {
        sendErrorReply(QDBusError::InvalidArgs, QStringLiteral("%1 is not a valid profile").arg(profile));
        return 0; // ignored by QtDBus
    }
```

Holds are released automatically by watching **the caller's session-bus name**:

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

**The OSD contract** `[SOURCE]` `plasma-workspace/shell/osd.cpp`:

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

`[SOURCE]` `plasma-workspace/shell/osd.h`:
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

→ **`org.kde.plasmashell` `/org/kde/osdService`
`org.kde.osdService.powerProfileChanged(s)` on the session bus** is open to everyone.
If a string outside the three known names is passed, `icon` and `name` stay empty and
an **empty OSD** appears.

> `[INFERENCE]` **When a third party changes ppd's `ActiveProfile`, NO OSD appears on
> KDE.** PowerDevil sees `PropertiesChanged`, updates `m_currentProfile` and refreshes
> the applet, but the OSD is only sent along the `setProfile(..., ShowIndicator)`
> path. If gud wants its own change to be visible on KDE, it has to make the OSD call
> **itself** — but gud is a **system** daemon and this call is on the **session** bus.
> → The GTK GUI (or a future KDE helper process) has to do it.

### 1.8 Forcing a profile on AC/battery transitions — the most likely conflict

PowerDevil's own notion of "profile" (AC / Battery / Low Battery) and the ppd profile
are different things; but PowerDevil **can drive** the latter from the former.

`[SOURCE]`:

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

`[SOURCE]` `PowerDevilProfileSettings.kcfg`:

```xml
    <group name="Performance" parentGroupName="$(ProfileId)">
        <entry name="PowerProfile" type="String">
        </entry>
    </group>
```

**No `<default>` → the default is the empty string.** In the KCM this corresponds to
"Leave unchanged" (the first row of the model in §1.5-d).

`[SOURCE]` `kcm/ui/ProfileConfig.qml`:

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

> **Conclusion:** On a default KDE installation, an AC↔battery transition does not
> touch the ppd profile. But this setting sits in **System Settings → Power
> Management** separately for every profile, and ROG users are quite likely to fill it
> in ("Power Save on battery"). Once filled in: the user unplugs → PowerDevil writes
> `power-saver` → ppd **releases all holds** (§3.4) → gud's automation collapses.
> **gud's `gu doctor` should read this setting**:
> `kreadconfig6 --file powermanagementprofilesrc --group Battery --group Performance --key PowerProfile`
> `[INFERENCE]` — the group names were derived from the `$(ProfileId)` + `Performance`
> hierarchy in the kcfg; not verified because KDE is not installed.

There is **no** equivalent of this in GNOME; GNOME's only automatic behavior is
`power-saver-profile-on-low-battery` (`[MEASURED]` `true` on this machine), and
instead of writing `ActiveProfile` it uses **`HoldProfile('power-saver')`**
(gnome-settings-daemon `gsd-power`).

---

## 2. What happens when ppd is MISSING — and what GNOME's equivalent is

### 2.1 Three layers, three different outcomes

| layer | when the ppd bus name is missing |
|---|---|
| **PowerDevil daemon** | `isSupported()=false` → the action is never created → `/org/kde/Solid/PowerManagement/Actions/PowerProfile` is **absent** from the session bus. `isActionSupported("PowerProfile")` is false. |
| **Battery applet** | `isPowerProfileDaemonInstalled=false` → the wheel event returns early, `profiles=[]` → `profilesAvailable=false` → **the slider is hidden**, replaced by an explanatory text. The applet **does not disappear**. |
| **KCM (System Settings)** | `kcm.supportedActions["PowerProfile"] !== true` → the "Switch to power profile" combobox is **hidden**. The charge limit section is unaffected. |

`[SOURCE]` `applets/batterymonitor/plugin/powerprofilescontrol.cpp` — the applet
requires **both** services to be registered:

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

And both the session and system buses are watched with two `QDBusServiceWatcher`s
(the fix for bug 492859):

```cpp
    m_solidWatcher->setConnection(QDBusConnection::sessionBus());
    m_solidWatcher->setWatchMode(QDBusServiceWatcher::WatchForRegistration | QDBusServiceWatcher::WatchForUnregistration);
    m_solidWatcher->addWatchedService(SOLID_POWERMANAGEMENT_SERVICE);
    ...
    m_powerProfileWatcher->setConnection(QDBusConnection::systemBus());
    m_powerProfileWatcher->setWatchMode(QDBusServiceWatcher::WatchForRegistration | QDBusServiceWatcher::WatchForUnregistration);
    m_powerProfileWatcher->addWatchedService(UPOWER_POWERPROFILE_SERVICE);
```

**Note:** the applet watches the ppd name on the **system** bus but **never queries
ppd directly** — it gets all its data from PowerDevil's session interface.
The system bus watch exists only for the "is ppd present" flag.

### 2.2 The exact texts the user sees

`[SOURCE]` `applets/batterymonitor/PowerProfileItem.qml`:

```qml
        PlasmaComponents3.Label {
            visible: !root.profilesAvailable
            text: root.isTlpInstalled
                ? i18n("The TLP service automatically controls power profiles")
                : root.profilesInstalled
                ? i18n("Power profiles are not supported on your device.")
                : xi18n("Power profiles may be supported on your device.<nl/>Try installing the <command>power-profiles-daemon</command> package using your distribution's package manager and restarting the system.")
```

and the profile label:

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

Three cases:

| case | text |
|---|---|
| the `tlp` executable is on PATH | *"The TLP service automatically controls power profiles"* + label **"Automatic"** |
| ppd is present (`profilesInstalled`) but `Profiles` is empty / `placeholder` | *"Power profiles are not supported on your device."* + **"Not available"** |
| no ppd at all | *"Power profiles may be supported on your device. Try installing the **power-profiles-daemon** package…"* + **"Not available"** |

> **Critical for the adapter:** if gud takes over ppd and returns an empty `Profiles`
> on the KDE side, the user sees the advice **"install the power-profiles-daemon
> package"** — i.e. they will think gud's own installation is broken. In GNOME the
> control **simply becomes invisible** in the same situation; there is no misleading
> advice.
> **The two desktops have different failure modes: GNOME silently makes it vanish,
> KDE misdirects.**

### 2.3 TuneD support — NONE, with proof

`[SOURCE]` a clean clone of `invent.kde.org/plasma/powerdevil` at master `54eded2`:

```bash
$ git clone --depth 1 https://invent.kde.org/plasma/powerdevil.git
$ git log -1 --format="HEAD %h %ad %s" --date=short
HEAD 54eded2 2026-07-30 Demote kameleon supported/enabled messages to debugs

$ grep -rin "tuned" --include="*.cpp" --include="*.h" --include="*.qml" \
       --include="*.json" --include="*.kcfg" --include="*.txt" --include="*.md" . | grep -vi "^./po/"
(no results at all)

$ grep -rn "platform_profile\|firmware.attributes\|asus" \
       --include="*.cpp" --include="*.h" --include="*.qml" .
(no results at all)
```

**There is no such thing as "tuned support was added in Plasma 6.2".** What happened
is this: tuned-ppd also took ownership of ppd's **new** bus name (tuned PR **#684**,
_"tuned-ppd: Support the new UPower PPD namespace"_, January 2025) — because
Plasma 6.3 had dropped the old name. So the move happened **in tuned, not in KDE**.

`[SOURCE]` `tuned/consts.py`:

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

`[MEASURED]` the systemd unit extracted from the tuned-cachy-ppd 2.27.0-3 package
declares both at once:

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

The `Version` property `[SOURCE]`:

```python
    @exports.property_getter("Version")
    def version(self, caller):
        return PPD_API_COMPATIBILITY     # = "0.23"
```

→ tuned-ppd advertises itself as **"0.23"**, not the real tuned version.
It does not matter since PowerDevil does not read it; but `powerprofilesctl` and
`gnome-control-center` can see it.

### 2.4 TLP detection — purely cosmetic

`[SOURCE]` `powerprofilescontrol.cpp`:

```cpp
    setTlpInstalled(!QStandardPaths::findExecutable(QStringLiteral("tlp")).isEmpty());
```

It does not check whether `tlp` is **running**, only whether the binary is on `PATH`.
No service status, no D-Bus, nothing. **It has no functional effect whatsoever** — it
only changes the texts in §2.2. There is no GNOME equivalent.

`[MEASURED]` `tlp` is not installed on this machine (it would conflict with ppd; ppd's
systemd unit has `Conflicts=tuned.service tlp.service auto-cpufreq.service
system76-power.service`).

### 2.5 GNOME ↔ KDE behavior differences — one table

`[SOURCE]` for both sides. The GNOME rows come from the `powerProfiles.js` text in
`05-ecosystem-competitors.md` §4.1.

| topic | GNOME Shell 50.3 | KDE PowerDevil 6.3+ |
|---|---|---|
| bus name | `org.freedesktop.UPower.PowerProfiles` | same on 6.3+; **`net.hadess` on 6.2 and earlier** |
| bus name unowned | the control **disappears completely** (`this.visible = g_name_owner !== null`) | the applet stays, **"install power-profiles-daemon" text** |
| `Profiles` order | the menu is reversed with `.reverse()` (performance on top); **order determines menu order** | the slider and the KCM are order-independent; **the Meta+B cycle and the mouse wheel depend on order** |
| unknown profile name | **silently skipped** if not in `PROFILE_PARAMS` | **silently skipped** if not in `PowerProfileModel`; but it **does enter** `profileChoices` → it is included in the wheel and the Meta+B cycle |
| fewer than 3 profiles | `menuEnabled = size > 2` → **the menu does not open**, only the toggle | the slider **always has 3 positions** → it tries to request a nonexistent profile, **error notification** |
| `Driver == "placeholder"` | **does not care** | **the list is emptied completely** |
| unknown `ActiveProfile` value | **"Custom"** + `gnome-power-manager-symbolic` | `activeProfileIndex = -1` → slider position -1, label `"Not available"` `[INFERENCE]` |
| `PerformanceDegraded` | **not shown** in Quick Settings (g-c-c shows it) | **shown** in the applet (3 different texts) |
| `PerformanceInhibited` | **never used** | shown in the applet + the right half of the slider is visually drawn as "off" |
| `ActiveProfileHolds` | **not shown** in Quick Settings | **shown**, `ApplicationId` → name+icon via `.desktop` |
| does it call `HoldProfile` | **no**, it always writes `ActiveProfile` | **no** (it exposes its own `holdProfile` method **to others**) |
| shortcut | none (a Quick Settings click) | **`Meta+B`** and **`Qt::Key_Battery`** (KGlobalAccel `powerdevil`/`powerProfile`) |
| OSD | none | `org.kde.osdService.powerProfileChanged(s)`; **only when PowerDevil writes it itself** |
| automatic profile on AC/battery | none (`power-saver-profile-on-low-battery` via **hold**) | **yes, optional**, it **writes** `ActiveProfile` (not a hold) |
| `PropertiesChanged` `invalidated` | GDBusProxy handles `invalidated` | **ignored** (`Q_UNUSED`) |
| if the profile list changes at runtime | rebuilds the menu with `_syncProfiles()` | refreshes the applet via `profileChoicesChanged` |

---

## 3. If a third-party daemon impersonates ppd — the takeover specification

The user chose the **bridge**; this section is a specification in case a takeover is
wanted later. It mixes `[SOURCE]` + `[INFERENCE]`; every item is tagged.

### 3.1 Property matrix — who reads what

| property / method | PowerDevil | GNOME Shell 50.3 | `powerprofilesctl` | on takeover |
|---|---|---|---|---|
| `ActiveProfile` (rw) | reads + **writes** | reads + **writes** | reads+writes | **MANDATORY** |
| `Profiles` (aa{sv}) | reads | reads | reads | **MANDATORY** |
| `PerformanceInhibited` (s) | reads | — | reads | **MANDATORY** (empty string is enough) |
| `PerformanceDegraded` (s) | reads | — | reads | **MANDATORY** (empty string is enough) |
| `ActiveProfileHolds` (aa{sv}) | reads | — | reads | **MANDATORY** (empty array is enough) |
| `Version` (s) | — | — | reads | recommended |
| `Actions` (as) | — | — | reads | recommended (empty array) |
| `HoldProfile(sss)→u` | proxies | — | calls | **MANDATORY** |
| `ReleaseProfile(u)` | proxies | — | calls | **MANDATORY** |
| `ProfileReleased(u)` signal | listens | — | — | **MANDATORY** |
| `PropertiesChanged` | listens (the `changed` map) | listens | — | **MANDATORY** |
| `ActionsInfo`, `BatteryAware`, `SetActionEnabled` | — | — | uses them as of 0.30 | optional |

**Everything marked "MANDATORY" must be answered in a single
`org.freedesktop.DBus.Properties.GetAll` call** — PowerDevil does its first read with
`GetAll` and if it fails it **never tries again** (§1.2).

### 3.2 Order, name and count rules

1. **The `Profiles` order MUST be `power-saver, balanced, performance`.** Otherwise the
   `Meta+B` cycle and the tray wheel break on KDE (§1.5-a,b). `[SOURCE]`
2. **Exactly three profiles must be offered.** Fewer: KDE's slider is still drawn with
   three positions, and dragging to a nonexistent one produces a
   "Failed to activate X mode" notification (§1.5-c); GNOME's menu does not open
   (`size > 2`). `[SOURCE]`+`[INFERENCE]`
3. **DO NOT add a fourth profile name (e.g. `"quiet"`).** GNOME does not show it in the
   menu because it is not in `PROFILE_PARAMS`; KDE does not show it on the slider
   either **but** it does enter `profileChoices` → the `Meta+B` cycle becomes four
   steps and on two of them the user gets no visual feedback at all; the OSD comes up
   empty (§1.7). `[INFERENCE]`
4. **Include the `Driver` key on every element and never make it `"placeholder"`.**
   Only the **first** element is checked, but putting it on all of them is cheap.
   `[SOURCE]`
5. The `CpuDriver`/`PlatformDriver` keys are optional; neither desktop reads them, but
   `powerprofilesctl` displays them. `[SOURCE]`
6. **Rejecting an `ActiveProfile` write is legitimate**, but on KDE the error message
   surfaces to the user as a notification (`m_profileError` → *"Failed to activate
   %1 mode"*). ppd's wordings: `"Invalid profile name '%s'"` /
   `"Cannot switch to unavailable profile '%s'"`. `[SOURCE]`

### 3.3 Files that have to be installed

`[MEASURED]` it was verified that ppd 0.30 and tuned-cachy-ppd 2.27.0 install the
**exact same** set of files:

**(1) D-Bus activation** — **vital** for `isSupported()` (§1.3):
`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`

ppd 0.30's `[MEASURED]`:
```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=power-profiles-daemon.service
```
tuned-cachy-ppd's `[MEASURED]`:
```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=tuned-ppd.service
```
(+ the same for `net.hadess.PowerProfiles.service`)

**(2) Bus policy** — `/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`
`[MEASURED]` (ppd 0.30, the installed file):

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

**(3) polkit actions** — `/usr/share/polkit-1/actions/power-profiles-daemon.policy`
`[MEASURED]` (ppd 0.30, the installed file, **full text**):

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

ppd's polkit check `[SOURCE]` `handle_set_property`:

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

**(4) systemd unit** — `Type=dbus` + `BusName=` (ppd 0.30's `[MEASURED]`, the lockdown
section is not abridged):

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

> **Note:** `PrivateDevices=yes` + `ProtectKernelModules=yes` + `ProtectSystem=strict`
> **will not work** for gud — gud is going to write to sysfs. If a takeover is done,
> these locks have to be loosened, which is a cost of the takeover in its own right.

**(5) Own both names.** ppd 0.30 and tuned-ppd do exactly that; if you want to support
Plasma 6.2 and earlier you also need the `net.hadess.PowerProfiles` name +
`/net/hadess/PowerProfiles` path + `net.hadess.PowerProfiles` interface.

### 3.4 The `ActiveProfileHolds` contract

The dictionary keys are **exactly** `ApplicationId`, `Profile`, `Reason` (s).
`[SOURCE]` ppd XML + tuned `ProfileHold.as_dict()`:

```python
    def as_dict(self):
        return {
            "Profile": self.profile,
            "Reason": self.reason,
            "ApplicationId": self.app_id,
        }
```

The `HoldProfile` restriction — **only `power-saver` and `performance` can be held**:

`[SOURCE]` tuned:
```python
    @exports.export("sss", "u", "hold-profile")
    def HoldProfile(self, profile, reason, app_id, caller):
        if profile != PPD_POWER_SAVER and profile != PPD_PERFORMANCE:
            raise dbus.exceptions.DBusException(
                "Only '%s' and '%s' profiles may be held" % (PPD_POWER_SAVER, PPD_PERFORMANCE)
            )
        return self._profile_holds.add(profile, reason, app_id, caller)
```

With conflicting holds, **`power-saver` wins** `[SOURCE]` ppd:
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

**When the user writes `ActiveProfile`, ALL holds are dropped** `[SOURCE]` ppd
`set_active_profile()`:

```c
  if (g_hash_table_size (data->profile_holds) != 0 ) {
    g_debug ("Releasing active profile holds");
    release_all_profile_holds (data);
    mask |= PROP_ACTIVE_PROFILE_HOLDS;
  }
```

→ **A second independent confirmation from source of `00-STRATEGY.md` §1 item 4
("HoldProfile is not a lock against the user").** The same holds on KDE: when the user
moves the slider, PowerDevil does `Set(ActiveProfile)` and ppd drops the holds.

**KDE DOES SHOW the holds** `[SOURCE]` `powerprofilescontrol.cpp`:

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

The `ApplicationId` → human-readable name conversion `[SOURCE]`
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

The texts shown to the user `[SOURCE]` `PowerProfileItem.qml`:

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

And **only the holds on the active profile** are shown:
```qml
    readonly property var activeHolds: profileHolds.filter(hold => hold.Profile === activeProfile)
```

> **Direct consequence for gud:** send a reverse-DNS id such as `"dev.gu606ax.gud"` as
> the `ApplicationId` **and** install
> `/usr/share/applications/dev.gu606ax.gud.desktop`. Then a line like *"GU606AX
> Control: battery below 20%"* appears on KDE, complete with its icon. Without the
> `.desktop` the raw id string is shown (ugly but functional).
> The `Reason` string is **shown directly to the user**, so it must be
> human-readable.

### 3.5 The semantics of `PerformanceDegraded` and `PerformanceInhibited`

`PerformanceInhibited` has been **deprecated and unused since ppd 0.9** (per the XML's
own comment). But PowerDevil still reads and displays it:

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

And when `inhibited`, **the right half of the slider is drawn as visually disabled**
and dragging to that position is ignored (`canBeInhibited: true` only for
`performance`):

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

`PerformanceDegraded` is shown only while `ActiveProfile == "performance"`:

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

On the ppd side, `PerformanceDegraded` is joined from multiple drivers with commas
`[SOURCE]`:

```c
  return g_strjoin (",", cpu_degraded, platform_degraded, NULL);
```

→ **Combined values such as `"lap-detected,high-operating-temperature"` are possible**
and KDE's `switch` falls through to the `default` branch for them ("Performance may be
reduced."). An acceptable degradation.

> **Valuable for gud:** there is a real constraint on this machine — **running in turbo
> off a 60 W USB-C PD supply** (`[MEASURED]` `ucsi-source-psy-USBC000:001` = 20 V ×
> 3 A). If a takeover is done, putting an unknown but descriptive string (e.g.
> `"insufficient-power-supply"`) instead of
> `PerformanceDegraded = "high-operating-temperature"` falls back to the generic text
> **on both desktops**: KDE *"Performance may be reduced."*, GNOME (g-c-c) the generic
> text. So **inventing a new reason string is safe**.

### 3.6 `Version`

PowerDevil and GNOME Shell **do not read it**. `powerprofilesctl` does.
tuned-ppd says `"0.23"`, ppd 0.30 says `"0.30"` `[MEASURED]`.
On takeover, report **the ppd version you are impersonating** (`"0.30"`), not your own
version — if clients do a version comparison, a string lower than "0.30" (e.g.
`"gud-1.0"`) can lead to odd behavior. `[INFERENCE]`

### 3.7 What a takeover cannot do — the honest list

1. **A second bus name for KDE 6.2 and earlier** is required (maintenance burden).
2. For **`powerprofilesctl` compatibility** you also need
   `Actions`/`ActionsInfo`/`SetActionEnabled`/`BatteryAware` (ppd 0.30 offers all of
   them) — otherwise `powerprofilesctl list-actions` errors out. `[INFERENCE]`
3. You have to **`systemctl mask` ppd**; if a distro update reinstalls the
   `power-profiles-daemon` package, a conflict appears.
4. **Extra risk on CachyOS:** `tuned-cachy-ppd` `Provides`+`Conflicts` with
   `power-profiles-daemon` `[MEASURED]`. If the user installs it one day, gud's mask
   and pacman's conflict resolution intersect.
5. **The systemd locks** (§3.3-4) have to be loosened.
6. **Most importantly:** the rationale the user stated holds exactly —
   *"taking over the bus name means satisfying two different desktop clients at
   once."* This document confirms that those two clients' contracts **differ from each
   other** (the §2.5 table). **The bridge decision is backed by source code.**

---

## 4. KDE's own ASUS / laptop features

### 4.1 Charge limit — present, direct sysfs via a KAuth root helper

Component: `chargethresholdhelper`, KAuth id
`org.kde.powerdevil.chargethresholdhelper`.
`[SOURCE]` `daemon/CMakeLists.txt`:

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

The nodes it writes `[SOURCE]` `daemon/chargethresholdhelper_linux.cpp` — the
constants:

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

Battery discovery — **every PSU with `type == "Battery"` that has at least one of the
two thresholds**:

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

**It opens `ReadWrite` even for a read** — if it is not writable it counts as
"unsupported":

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

**Writing — it writes the same value to ALL batteries:**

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

**Automatic `charge_types` assignment** — `Standard` / `Custom`:

```cpp
    } else if (requiresCustomThresholds) { // best effort automatic assignment, no errors
        if ((startThreshold == 0 || startThreshold == 100) && (stopThreshold == 0 || stopThreshold == 100)) {
            setChargeType(s_chargeTypeStandard);
        } else {
            setChargeType(s_chargeTypeCustom);
        }
    }
```

Reading with multiple batteries — **the lowest stop threshold** is chosen:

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

**Prediction for this machine** `[INFERENCE]`: `BAT1` has `type=Battery` and
`charge_control_end_threshold` (the mode is readable/writable for root) →
`getBatteries()` returns `["BAT1"]`; `charge_control_start_threshold` is **absent** →
`chargeStartThreshold = -1` (unsupported); `charge_types` is **absent** →
`setChargeType()` is silently skipped (`if (!file.exists()) continue;`).
In the KCM **only the "stop" spinbox** is visible, "start" is hidden.

The KCM side `[SOURCE]` `kcm/ExternalServiceSettings.cpp`:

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

UI `[SOURCE]` `kcm/ui/GlobalConfig.qml`, the "Charge Limit" group:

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

The daemon also **reads** the threshold (for computing the notification threshold)
`[SOURCE]` `daemon/powerdevilcore.cpp`:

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

**But `setthreshold` is NEVER called at boot** — only in the KCM's `save()`.
`[SOURCE]` grep result: `setthreshold` appears only in
`kcm/ExternalServiceSettings.cpp`.

### 4.2 Persistence — unfixed, the solution is UPower

`[DOC]` KDE bug **450551**: _"Battery charge limit is not preserved after
reboot on many laptops that support charge limits; need to write it on every
boot"_ — **CONFIRMED**, last updated **2026-06-29**, "Version Fixed In" **empty**.
The apparent resolution in comment 60: _"UPower since version 1.90.5 supports enabling
charge limits. If enabled, it will set the charge threshold values on every
boot."_ → Plasma dropping direct sysfs writes and moving to UPower.
Several MRs are open in powerdevil / plasma-workspace / solid (2025-08 … 2026-03),
**none of them has reached users**.

`[DOC]` KDE bug **456537**: _"Changing battery charge limit does not persist
through subsequent boot (ASUS Specific)"_ — **RESOLVED DUPLICATE** of 450551.
The reporter noted: **asusctl preserves this setting**.

`[DOC]` LKML, 2026-03, _"[PATCH] platform/x86: asus-wmi: do not enforce a
battery charge threshold"_ — making `charge_control_end_threshold_show()` return
`-ENODATA` on an invalid threshold and removing the forcing to 100 at boot. In the
discussion, Antheas Kapenekakis: _"Powerdevil supports the Asus driver and has done so
for at least a year"_ (under Power Management → Advanced Power Settings), and that in
the `-ENODATA` case KDE does not error out but **falls back to 50%**.
Denis Benato: the problem that UPower does not recognize batteries with only an
`end_threshold` by default, freedesktop upower MR **#308**.

`[MEASURED]` **On this machine UPower 1.91.3 already manages the threshold:**
`ChargeThresholdSupported=true`, `ChargeThresholdEnabled=true`,
`ChargeEndThreshold=80`, `ChargeStartThreshold=75`,
`ChargeThresholdSettingsSupported=0`.
There is **no** charge threshold key in `/etc/UPower/UPower.conf` (only
`ExpectBatteryRecalibration=false` is present) → the values live in UPower's own state
store.

### 4.3 Three writers on this machine — the conflict map

`[MEASURED]` + `[INFERENCE]`:

```
/sys/class/power_supply/BAT1/charge_control_end_threshold   (single node, value 80)
   ├── asusd 6.3.10        xyz.ljones  ChargeControlEndThreshold (y, writable)  [MEASURED]
   ├── UPower 1.91.3       .../battery_BAT1  EnableChargeThreshold(b)          [MEASURED]
   │                       ChargeEndThreshold=80  ChargeStartThreshold=75
   └── PowerDevil (if KDE is installed)  chargethresholdhelper  KAuth root     [SOURCE]
                           writes only when KCM "Apply" is pressed, not at boot
```

> **gud decision `[INFERENCE]`:** gud **must not write** the charge limit itself.
> On this machine it already has two owners (asusd + UPower) and KDE would be the
> third. gud's correct role is to **read and display** it, and to warn via
> `gu doctor` if there is a conflict. If writing is wanted, write it **through asusd's
> D-Bus** (`xyz.ljones.ChargeControlEndThreshold`), not directly to sysfs — that way
> asusd's own persistence stays in play.

### 4.4 Lenovo "conservation mode" — no ASUS equivalent

`[SOURCE]` `chargethresholdhelper_linux.cpp`:

```cpp
static const QString s_conservationModeSysFsPath = QStringLiteral("/sys/bus/platform/drivers/ideapad_acpi/VPC2004:00/conservation_mode");
```
```cpp
// This handles Lenovo's "battery conservation mode" that limits the threshold to a fixed value
// This value differs from model to model (most 55-60%, others ~80%) and is unknown (last checked in Kernel 6.3)
ActionReply ChargeThresholdHelper::getconservationmode(const QVariantMap &args)
```

**This is the only vendor-specific code path in PowerDevil, and it belongs to Lenovo.**
There is no ASUS-specific code at all. This is proof that KDE does not take on
vendor-specific work (i.e. that nobody is going to replace gud).

### 4.5 Fan / profile widget — NONE; `platform_profile` — NONE

`[SOURCE]` grep results (§2.3): `platform_profile`, `firmware-attributes`,
`asus` → **0 results**. PowerDevil **never touches**
`/sys/firmware/acpi/platform_profile`; profile switching is entirely ppd's job.
`platform_profile` is **not visible** in KDE's "Power Management" settings; what is
visible is ppd's `Profiles` list.

**Fan control, PPT, TGP, Aura, MUX** — PowerDevil has **none of them**.
`daemon/discretegpuhelper.cpp` exists but it is only for
`hasDualGpu()` / "run the application on the discrete GPU", not power limits.

`[DOC]` A comparable example: MControlCenter (a third-party control application for
MSI) issue **#187** — the user reports that the MCC "Mode" setting gets overwritten by
PowerDevil, or that the two applications are out of sync. **Bridge mode is the right
decision precisely so that the same class of problem does not recur in gud.**

### 4.6 Profile oscillation on a weak charger — directly relevant to this machine

`[DOC]` KDE bug **502459**: _"Powerdevil switches to 'on battery' profile when
plugged in but discharging due to weak power supply, which can cause undesirable
effects"_ — **RESOLVED UPSTREAM**, first seen in 6.3.4, fixed in **UPower
1.90.9**. Symptoms: _"screen dimming, performance dropping, fans spinning down,
the electric plug pictogram disappearing… Then after a few seconds it is
switching back to On Power Supply and keeps cycling."_

`[MEASURED]` **This machine is exactly in that scenario:** `ACAD type=Mains online=1`
but the real source is `ucsi-source-psy-USBC000:001` = 20 V × 3 A = **60 W USB-C PD**,
with the battery "Not charging". UPower 1.91.3 is installed (> 1.90.9), so we are on
the fixed version. **But if the "Switch to power profile" setting from §1.8 were
filled in, this oscillation would translate directly into ppd profile oscillation.**
The two together are the worst-case scenario for gud.

---

## 5. What `gud` should publish in bridge mode

The definition of bridge mode (the user's decision): **ppd stays the owner**; gud
**listens** to ppd and writes `quiet` to the `asus-wmi` node itself.

### 5.1 Is gud's hold visible on KDE — YES

`[SOURCE]` the chain in §3.4. If gud calls
`HoldProfile(profile, reason, application_id)` on ppd over the system bus:

- ppd adds it to `ActiveProfileHolds` and emits `PropertiesChanged`
- PowerDevil picks it up via `readProperties` and emits `profileHoldsChanged`
- the applet resolves the `ApplicationId` from the `.desktop` in
  `updatePowerProfileHolds`
- **when the user opens the battery applet** they see the hold row with icon+name+reason

**It is NOT VISIBLE in GNOME Shell Quick Settings** (`powerProfiles.js` never looks at
holds); it is visible in `gnome-control-center`'s power panel
(`[MEASURED]` `strings /usr/bin/gnome-control-center` contains `ActiveProfileHolds`
and `No 'ActiveProfileHolds' property on power-profiles-daemon service` — from
`05-ecosystem-competitors.md` §4.1).

**But:** as soon as the user moves the slider on KDE, PowerDevil does
`Set(ActiveProfile)` → ppd **drops all holds** (§3.4).
The same on GNOME. **A hold is a layer against other applications, not against the
user** — `00-STRATEGY.md` §1 item 4 holds exactly, now confirmed by the KDE side as
well.

### 5.2 Does a gud profile change produce an OSD on KDE — NO

`[INFERENCE]` §1.7. When gud (or asusd, or the kernel path of Fn+F5) changes the ppd
profile, no OSD appears on KDE; **only the applet updates silently.**
If you want, the session-side GTK GUI can call:

```bash
gdbus call --session --dest org.kde.plasmashell \
  --object-path /org/kde/osdService \
  --method org.kde.osdService.powerProfileChanged "performance"
```

`[INFERENCE]` — not tried, because KDE is not installed. Only the strings
`power-saver`, `balanced`, `performance` are recognized; any other string produces an
**empty OSD**.

### 5.3 The tray icon (SNI) decision — should it be reversed?

The situation `[SOURCE]`: the `plasma-workspace` repository has `statusnotifierwatcher/`
and `xembed-sni-proxy/` directories; `statusnotifierwatcher.cpp` registers the
`/StatusNotifierWatcher` object. → **KDE supports StatusNotifierItem natively.**
GNOME does not (an extension is required).

> **Recommendation `[INFERENCE]`:** The decision should be **partially** reversed, but
> the tray icon **should not be the primary interface**. Rationale: as this document
> shows, KDE's battery applet already displays the power profile, the holds, the
> degraded/inhibited state and the charge limit. A separate gud tray icon would show
> **the same information a second time**. The **only unique** piece of information gud
> has that is worth showing in the tray is whether `quiet` mode was actually applied
> (the asus-wmi node ppd cannot reach). So:
>
> - The **no tray icon in Phase 1–2** decision **stands** (it does not work on GNOME
>   anyway, and it is redundant on KDE).
> - **Optional for Phase 3+:** the GTK GUI offering
>   `libayatana-appindicator` / `org.kde.StatusNotifierItem` behind a `--tray` flag,
>   showing **only the `quiet` state** and the fan RPM. The desktop adapter answers the
>   question "is SNI supported": is `org.kde.StatusNotifierWatcher` registered on the
>   session bus.

### 5.4 gud's concrete contract — in bridge mode

`[INFERENCE]`, derived from all the sources above:

1. **NEVER write ppd's `ActiveProfile`.** If you do, you end up out of sync with both
   GNOME's `last-selected-power-profile` GSetting and KDE's `configuredProfile`, and
   you **drop all holds**.
2. **Listen to `PropertiesChanged`**, treat an `ActiveProfile` change as an event
   source, and write `quiet` to asus-wmi yourself.
3. **If automation is needed, use `HoldProfile`**, not `ActiveProfile`.
   `ApplicationId` = a reverse-DNS id + a matching `.desktop` file
   (KDE resolves icon/name, GNOME's g-c-c displays it).
   `Reason` is shown directly to the user → write it clearly.
   Only `power-saver` and `performance` can be held.
4. **`gu doctor` checklist (desktop-independent):**
   - `busctl --system get-property … Profiles` → is the order `power-saver, balanced,
     performance`? If not, the wheel/`Meta+B` direction is broken on KDE.
   - Is the length of `Profiles` 3? If not, KDE's slider produces an error
     notification.
   - Is `Driver` on the first element `"placeholder"`? If so, KDE's profile list is
     empty.
   - Is `net.hadess.PowerProfiles` owned **too**? (for Plasma ≤ 6.2)
   - Does `/etc/tuned/ppd.conf` exist → we are in tuned-ppd mode, verify the order from
     there.
   - If KDE is present: are the `PowerProfile` keys in `powermanagementprofilesrc`
     empty? If they are filled in, warn about a conflict on AC/battery transitions.
   - How many owners does `charge_control_end_threshold` have? (asusd + UPower +
     PowerDevil)
5. **gud should not write the charge limit**; go through asusd's D-Bus (§4.3).
6. For **desktop detection**, `XDG_CURRENT_DESKTOP` is not enough; probe the bus name:
   - KDE: is `org.kde.Solid.PowerManagement` registered on the session bus
   - GNOME: is `org.gnome.Shell` registered on the session bus
   - SNI: is `org.kde.StatusNotifierWatcher` registered on the session bus

---

## 6. The TuneD / tuned-ppd situation and CachyOS

| question | answer | evidence |
|---|---|---|
| Does PowerDevil have native TuneD support? | **No**, not a single line | `[SOURCE]` grep, master `54eded2` |
| How does TuneD work on Plasma? | by `tuned-ppd` owning the ppd bus name | `[SOURCE]` `tuned/consts.py`, the systemd unit |
| Was tuned support added in Plasma 6.2? | No. Plasma **6.3** dropped the old `net.hadess` name, and tuned took the new name in **PR #684** | `[SOURCE]` `223b927a` + `[DOC]` PR #684 |
| Which bus names does tuned-ppd take? | **Both** (`org.freedesktop.UPower.PowerProfiles` + `net.hadess.PowerProfiles`) | `[MEASURED]` the `tuned-ppd.service` inside the package |
| What does tuned-ppd's `Version` say? | `"0.23"` (`PPD_API_COMPATIBILITY`), not the real tuned version | `[SOURCE]` |
| What does tuned-ppd's `Driver` say? | The constant `"tuned"` | `[SOURCE]` `DRIVER = "tuned"` |
| Is the ordering bug tuned's? | **No.** Both the upstream and the CachyOS `ppd.conf` are correctly ordered. NixOS's INI generator sorts alphabetically | `[SOURCE]` + `[MEASURED]` |
| What is CachyOS's default? | **`power-profiles-daemon 0.30-3` on this machine**; tuned is not installed | `[MEASURED]` `pacman -Q` |
| Could CachyOS switch to TuneD? | The packages are ready (`tuned-cachy`, `tuned-cachy-ppd`) and replace ppd via `Provides`+`Conflicts`. The proposal issue **CachyOS-Settings#216** is still open, no decision | `[MEASURED]` + `[DOC]` |
| What is tuned-ppd's `sysfs_acpi_monitor` feature? | It watches `/sys/firmware/acpi/platform_profile` with inotify and changes the PPD profile on a **firmware-originated** change (an Fn key). Default `true` | `[SOURCE]` |

The `sysfs_acpi_monitor` detail matters `[SOURCE]` `tuned/ppd/controller.py`:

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

> **Direct consequence for this machine `[INFERENCE]`:** in the situation measured in
> `00-STRATEGY.md` §0 — "the aggregate ACPI node is the intersection of two providers,
> no `quiet`" — tuned-ppd's `PLATFORM_PROFILE_MAPPING` looks for `low-power` but the
> aggregate node offers only `balanced`/`performance` → **tuned-ppd cannot reach
> `quiet` either.** Switching to TuneD does not solve this machine's real problem.
> Also, on this machine `Fn+F5` is translated inside the kernel into
> `platform_profile_cycle()` (`09-keys-shortcuts.md`) — meaning tuned-ppd's inotify
> watcher **would work** here, and ppd has no such feature. That is TuneD's **only
> concrete advantage** on this machine. Worth noting.

---

## 7. Impact on strategy r2

| r2 item | change |
|---|---|
| **Phase 1 shortcut** (`gsettings … custom-keybindings`) | Stays GNOME-specific **but KDE already has a ready-made shortcut**: PowerDevil offers a profile cycle on `Meta+B` and `Qt::Key_Battery` (KGlobalAccel component `powerdevil`, action `powerProfile`). **On KDE, gud MUST NOT install its own profile-cycle shortcut** — it would conflict and the user would see two different behaviors. The shortcuts gud installs on KDE must be limited to keys **PowerDevil does not use**, such as the ROG key / Fn+F4; the installation route is `kwriteconfig6 --file kglobalshortcutsrc` (cannot be verified on this machine). |
| **Phase 2, the 60 Hz switch** (`org.gnome.Mutter.DisplayConfig`) | Out of scope for this document; but the same pattern applies: the KDE equivalent is `org.kde.KWin.Display` / `kscreen-doctor`. The adapter's third method. |
| **The "no tray icon" decision** | **STANDS for Phase 1–2.** The rationale changed: it is no longer "GNOME does not support SNI" but "**KDE's battery applet already shows everything gud would show**" (profile, hold, degraded, inhibited, charge limit). `--tray` is optional for Phase 3+; detection via the `org.kde.StatusNotifierWatcher` bus name. |
| **The ppd "bridge" decision** | **Backed and strengthened by source code.** The §2.5 table shows that the two desktops' ppd contracts really do differ (placeholder, hold visibility, profile count, order dependency, bus name version). A takeover means installing **five** separate files + two bus names + loosening the systemd locks (§3.3). |
| **NEW — desktop adapter contract** | For power profiles the adapter should have **no desktop-specific code at all**: both desktops read the same `org.freedesktop.UPower.PowerProfiles` surface. The adapter's only jobs for power profiles are the **OSD** (`org.kde.osdService` on KDE, none on GNOME) and **shortcut installation**. |
| **NEW — `gu doctor` extension** | The seven checks in §5.4-4. Six of them are desktop-independent, one is KDE-specific. |
| **NEW — charge limit ownership warning** | This machine already has two owners (asusd + UPower 1.91.3); with KDE installed it becomes three, and KDE **does not rewrite it at boot** (bug 450551 open). gud should not write it and should go through asusd's D-Bus. |
| **NEW — AC/battery profile conflict** | KDE's "Switch to power profile" setting defaults to empty but can be filled in; if it is, gud's hold is dropped on every plug/unplug. `gu doctor` should warn. |

---

## 8. Open questions

1. **Things that cannot be verified without installing KDE.** The group/key structure
   of `kglobalshortcutsrc`, the group names in `powermanagementprofilesrc`, whether the
   `org.kde.osdService` call actually works, and the exact slider behavior in the
   2-profile case.
   → A Plasma session (a VM or a second session) should be set up and these verified
   **once**.
2. **Will the `PowerProfileItem.qml` slider be bound to `profiles.length` in Plasma
   6.8?** Right now `from: 0, to: 2` is hard-coded. An upstream MR could come out of
   this document.
3. **The behavior of the `Meta+B` cycle when an unknown profile name enters
   `profileChoices`** — if a fourth profile name is offered, does the cycle become four
   steps? From the source it looks like yes, but neither the empty OSD nor the slider
   dropping to -1 has been tried.
4. **What does `ChargeThresholdSettingsSupported = 0`** mean in UPower 1.91.3?
   (`[MEASURED]` it is 0 on this machine.) UPower's source was not read.
5. **If CachyOS switches to TuneD**, what effect would the `cachyos-gaming` /
   `cachyos-desktop` / `cachyos-powersave` profiles have on `platform_profile` and
   `epp` on this machine? The tuned-cachy profiles were not read.
6. **PowerDevil's `refreshActions()` race** — should adding a `QDBusServiceWatcher` for
   the ppd bus name be reported upstream? Right now `activatableServiceNames()` masks
   it, but it is a real bug for a provider without a `.service` file.

---

## 9. Sources

**KDE PowerDevil source code** — `invent.kde.org/plasma/powerdevil`,
master HEAD `54eded2` (2026-07-30), `PROJECT_VERSION = 6.7.80`, accessed 2026-07-31:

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
- Release branches: `.../-/raw/Plasma/6.1|6.2|6.3|6.4|6.7/daemon/actions/bundled/powerprofile.cpp`
- Commits: `223b927a` (2024-09-13, new bus name), `4ef20b21` (2024-09-10, Meta+B cycle), `9f273691` (2024-06-08, isSupported), `b4329f0e` (2024-03-12, empty list guard), `5c8fe351` + `510a47d9` (2021-08-03, hold + degraded), `374c6482` (2021-07-21, ppd integration)

**KDE plasma-workspace:**
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/shell/osd.cpp
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/shell/osd.h
- https://invent.kde.org/plasma/plasma-workspace/-/raw/master/statusnotifierwatcher/statusnotifierwatcher.cpp

**power-profiles-daemon** — `gitlab.freedesktop.org/upower/power-profiles-daemon`, `main`, accessed 2026-07-31:
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/power-profiles-daemon.c
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-profile.h
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-profile.c
- https://gitlab.freedesktop.org/upower/power-profiles-daemon/-/raw/main/src/ppd-driver-placeholder.c

**TuneD** — `github.com/redhat-performance/tuned`, `master`, accessed 2026-07-31:
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/controller.py
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/config.py
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/ppd.conf
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/consts.py
- https://github.com/redhat-performance/tuned/pull/684 — "tuned-ppd: Support the new UPower PPD namespace"

**Bug reports / discussions:**
- https://github.com/NixOS/nixpkgs/issues/482325 — tuned ppd.conf ordering bug → plasma-powerdevil
- https://bugs.kde.org/show_bug.cgi?id=492859 — after ppd 0.22 the applet sees ppd too late · RESOLVED FIXED · 6.2.3
- https://bugs.kde.org/show_bug.cgi?id=495602 — "KDE's power management expects tuned-ppd, does not work with power-profiles-daemon" · RESOLVED WORKSFORME · 6.2.2
- https://bugs.kde.org/show_bug.cgi?id=450551 — charge limit not preserved at boot · **CONFIRMED, open** (2026-06-29)
- https://bugs.kde.org/show_bug.cgi?id=456537 — ASUS-specific charge limit persistence · RESOLVED DUPLICATE (→450551)
- https://bugs.kde.org/show_bug.cgi?id=502459 — profile oscillation on a weak charger · RESOLVED UPSTREAM · UPower 1.90.9
- https://bugs.kde.org/show_bug.cgi?id=475255 — profile selection from the applet does not work, `powerprofilesctl` does
- https://github.com/dmitry-s93/MControlCenter/issues/187 — third-party vendor application ↔ PowerDevil ↔ ppd conflict
- https://github.com/CachyOS/CachyOS-Settings/issues/216 — CachyOS's ppd→TuneD migration proposal (open)
- https://gitlab.freedesktop.org/upower/upower/-/merge_requests/308 — recognizing batteries with only an `end_threshold` in UPower
- https://lkml.iu.edu/hypermail/linux/kernel/2603.0/06961.html — LKML, "platform/x86: asus-wmi: do not enforce a battery charge threshold" (2026-03)

**Documentation:**
- https://blogs.kde.org/2024/04/23/powerdevil-in-plasma-6.0-and-beyond/ — Plasma 6.0 OSD switcher, Meta+B
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://packages.cachyos.org/package/cachyos/any/tuned-cachy-ppd

**Measured on this machine (night of 2026-07-31):**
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
`tuned-cachy-ppd-2.27.0-3-any.pkg.tar.zst` downloaded and unpacked (not installed)

**Internal sources:**
- `/home/boogie/Projeler/gu606ax/00-STRATEGY.md` (r2, 856 lines)
- `/home/boogie/Projeler/gu606ax/research/05-ecosystem-competitors.md` §4.1–4.3 (full text of GNOME's `powerProfiles.js`)
- `/home/boogie/Projeler/gu606ax/research/09-keys-shortcuts.md` (the Fn+F5 kernel path)
