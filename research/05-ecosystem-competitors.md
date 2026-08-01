# Ecosystem and competitors — GU606AX control application

Research date: **2026-07-31** · Machine: ASUS ROG Zephyrus G16 GU606AX · CachyOS ·
kernel 7.1.5-1-cachyos · GNOME Shell **50.3** / Wayland · ppd **0.30-3** ·
asusctl **6.3.10-1** · supergfxctl **5.2.7-2** · nvidia-utils **610.43.03-1**

This file is an **archive.** Raw outputs (systemd units, D-Bus policy, source code
fragments, sysfs values) are reproduced unabridged. Claims carry a source URL.
Things measured on this machine at that moment are marked **[MEASUREMENT 2026-07-31]**,
unproven inferences are marked **INFERENCE**.

---

## Summary

**The six most important findings:**

1. **ppd 0.30 still writes to the aggregate node `/sys/firmware/acpi/platform_profile`.**
   It has **not moved** to the `/sys/class/platform-profile/` class interface. The only
   thing 0.30 does for kernel 6.14 is to **recognize and ignore** the aggregate node's
   `custom` value.
   Binary-level confirmation on this machine: the string table of the ppd binary
   **never mentions** `/sys/class/platform-profile`, only
   `/sys/firmware/acpi/platform_profile` and `..._choices` appear.

2. **On this machine ppd EMULATES power-saver — it never even tries to reach quiet.**
   The rule that falls out of the source code: if `platform_profile_choices` contains
   neither `low-power` nor `quiet`, then `has_low_power = FALSE` and **`"balanced"` is
   written to ACPI for power-saver.** On this machine the aggregate node's choices are
   exactly `balanced performance`. So the root of the "fans don't stop when I switch to
   power saving from GNOME" behavior is not the intersection, it is
   **ppd's deliberate emulation.**
   This is the real mechanism behind pitfall 7 in document 02.

3. **GNOME Shell 50.3 DOES NOT USE `HoldProfile`** — the power mode button writes the
   `ActiveProfile` property directly. In ppd, writing `ActiveProfile`
   **releases all holds** (`release_all_profile_holds()`).
   So protection via `HoldProfile` collapses the moment the user presses the GNOME button.
   Also, the button is only visible while `g_name_owner !== null` → **whoever owns the
   bus name, GNOME shows it.**

4. **ppd takes the name with the `ALLOW_REPLACEMENT` flag and supports `--replace`.**
   That means `gud`, running as root, can **take over** the name
   `org.freedesktop.UPower.PowerProfiles` with `ReplaceExisting`; ppd exits cleanly in
   `name_lost_handler`.
   This is exactly the mechanism the "gradual takeover" strategy is looking for.

5. **There are currently four separate writers on the EPP node:** ppd (intel_pstate
   driver), asusd (`platform_profile_linked_epp`, disabled on this machine),
   `asus-profil-oto` (udev), and indirectly nvidia-powerd (which writes `scaling_max_freq`).
   `gud` will be the fifth.

6. **nvidia-powerd is running on this machine, but the Dynamic Boost DC controller has
   been disabled by the SBIOS** — `ERROR! Client (presumably SBIOS) has
   requested to disable Dynamic Boost DC controller`. The same error was reported on
   RTX 5090 laptops as a kernel 7.0 regression and declared "fixed";
   on this machine it is **still present** on kernel 7.1.5. → see the contradictions section.

**Short conclusion for the application:** do not clone ppd, **take it over.** Do not
switch to tuned. Borrow **patterns**, not code, from the competitors (LACT's
daemon+socket split, rog-control-center's D-Bus client model). A tray icon works on this
machine because the `appindicatorsupport@rgcjonas.gmail.com` extension is installed and
enabled — but don't depend on it; let the primary interface be GNOME's own Quick Settings.

---

## 0. Writers currently running on this machine — [MEASUREMENT 2026-07-31]

```
$ systemctl list-units --type=service --state=running | grep -E 'asus|power|supergfx|nvidia|upower|switcheroo'
asus-ppd-izle.service          ← the USER's own script (gdbus monitor)
asus-shutdown.service
asusd.service
nvidia-powerd.service
power-profiles-daemon.service
supergfxd.service
switcheroo-control.service
upower.service
```

```
$ busctl list | grep -iE 'power|asus|supergfx|nvidia|upower'
net.hadess.PowerProfiles              2421  power-profiles-  root  power-profiles-daemon.service
nvidia.powerd.server                   873  nvidia-powerd    root  nvidia-powerd.service
org.freedesktop.UPower                 941  upowerd          root  upower.service
org.freedesktop.UPower.PowerProfiles  2421  power-profiles-  root  power-profiles-daemon.service
org.supergfxctl.Daemon                 836  supergfxd        root  supergfxd.service
xyz.ljones.Asusd                      1011  asusd            root  asusd.service
:1.1925                              51388  gsd-power        boogie user@1000.service   ← can call HoldProfile
:1.75                                 2544  gdbus            root  asus-ppd-izle.service
```

```
$ systemctl list-unit-files --state=enabled | grep -E 'asus|power|supergfx|nvidia'
asus-ppd-izle.service     enabled
nvidia-powerd.service     enabled
supergfxd.service         enabled
```
> `asusd.service` and `power-profiles-daemon.service` are absent from the list because
> both are **D-Bus activated** (`Type=dbus` + `system-services/*.service`); they are not
> `enabled` yet they are running. To "turn them off" you need `systemctl mask`;
> `disable` is not enough.

### Live profile state — the indexes have moved AGAIN

```
$ ls -d /sys/class/platform-profile/*/
/sys/class/platform-profile/platform-profile-0/  name=asus-wmi          profile=quiet     choices=quiet balanced performance
/sys/class/platform-profile/platform-profile-1/  name=SoC Power Slider  profile=balanced  choices=low-power balanced performance

$ cat /sys/firmware/acpi/platform_profile
custom
$ cat /sys/firmware/acpi/platform_profile_choices
balanced performance
```

**In document 04 (2026-07-30) it was `asus-wmi = platform-profile-1`. Today it is `-0`.**
Pitfall 1 confirmed live: the number changes across sessions too.
The directory name is **`platform-profile`** (hyphen), not `platform_profile`
(underscore) — kernel documentation sometimes spells it with an underscore, on this
machine it is a hyphen.

```
$ busctl --system get-property org.freedesktop.UPower.PowerProfiles \
    /org/freedesktop/UPower/PowerProfiles org.freedesktop.UPower.PowerProfiles \
    ActiveProfileHolds BatteryAware ActiveProfile PerformanceDegraded
aa{sv} 0
b true
s "power-saver"
s ""
```

So right now: ppd says `power-saver`, `asus-wmi` says `quiet` (the user's script wrote it),
`SoC Power Slider` says `balanced`, and the aggregate node reads `custom` because the two
disagree. **Four different "truths" exist at the same time.**

### Sources (section 0)
- Local measurement, `systemctl`, `busctl`, `sysfs` — 2026-07-31

---

## 1. Internal architecture of power-profiles-daemon 0.30

### 1.1 Version status

0.30 is **still the latest release** (as of 2026-07). The last upload on the Debian
tracker is 0.30-2 (2026-03-27), 0.30-3 on Arch. There is no such thing as 0.31/0.32.
Repository: `gitlab.freedesktop.org/upower/power-profiles-daemon` (moved from
`hadess/` to `upower/` in 0.20).

> ⚠ `gitlab.freedesktop.org` is currently behind **Anubis** bot protection; raw files
> cannot be fetched with WebFetch. `sources.debian.org` was used to read the source:
> `https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/<path>`

### 1.2 Driver architecture and probe order

ppd keeps drivers along two axes: a **CPU driver** and a **platform driver**.
Probe order (source: `src/power-profiles-daemon.c`):

```
fake → platform-profile → intel-pstate → amd-pstate → placeholder
```

Only **one CPU driver and one platform driver** stay active at a time.
Drivers returning `PPD_PROBE_RESULT_DEFER` remain in the `probed_drivers` list and are
retried via `driver_probe_request_cb()` (e.g. if `platform_profile_choices` changes later).

Result on this machine — [MEASUREMENT]:

```
$ powerprofilesctl
  performance:
    CpuDriver:	intel_pstate
    PlatformDriver:	platform_profile
    Degraded:   no

  balanced:
    CpuDriver:	intel_pstate
    PlatformDriver:	platform_profile

* power-saver:
    CpuDriver:	intel_pstate
    PlatformDriver:	platform_profile
```

So **two drivers are active at once**: every profile writes both to the ACPI aggregate
node and to EPP. The application pitfall "if the profile write blows up, EPP is never
reached" (document 02 §4.3) is asusd's problem; in ppd the two drivers work
**independently**.

### 1.3 The platform_profile driver — WHICH NODE IT WRITES TO

**Definitive answer: `/sys/firmware/acpi/platform_profile` (the aggregate/ACPI node).**
It has **not moved** to the `/sys/class/platform-profile/*` class interface.

String table of the installed binary — [MEASUREMENT 2026-07-31]:

```
$ strings /usr/lib/power-profiles-daemon | grep -E 'platform.profile|^/sys'
acpi_platform_profile_changed
acpi_platform_profile_value_to_profile
custom
dytc_lapmode
dytc_lapmode attribute changed (event: %d)
dytc_lapmode is now %s, so profile is %s
Failed to write to acpi_platform_profile: 
Failed to write to acpi_platform_profile: %s
Monitoring platform_profile sysfs file
No platform_profile sysfs file
Not switching to platform_profile %s, emulating for %s, already there
platform_profile
../power-profiles-daemon/src/ppd-driver-platform-profile.c
ppd_driver_platform_profile_activate_profile
ppd_driver_platform_profile_probe
profile_to_acpi_platform_profile_value
%s a dytc_lapmode sysfs attribute to thinkpad_acpi
self->acpi_platform_profile_mon
/sys/devices/system/cpu/
/sys/devices/system/cpu/amd_pstate/status
/sys/devices/system/cpu/cpufreq/
/sys/devices/system/cpu/intel_pstate/no_turbo
/sys/devices/system/cpu/intel_pstate/status
/sys/devices/system/cpu/intel_pstate/turbo_pct
/sys/firmware/acpi/platform_profile
/sys/firmware/acpi/platform_profile changed (%d)
/sys/firmware/acpi/platform_profile_choices
Unhandled ACPI platform profile '%d'
Unhandled ACPI platform profile '%s'
No "low-power" profile for device, will be emulated
```

**`/sys/class/platform-profile` does not appear at all.** Proof complete.

Monitoring: two `GFileMonitor`s are set up (`platform_profile` and
`platform_profile_choices`), reacting to the `G_FILE_MONITOR_EVENT_CHANGES_DONE_HINT`
event. If `choices` changes it re-probes; if `profile` changes it updates its state.

### 1.4 `probe()` logic and **low-power emulation** — the root cause on this machine

The probe flow in `src/ppd-driver-platform-profile.c`:

1. If the file `/sys/firmware/acpi/platform_profile` does not exist → **FAIL**
2. If `platform_profile_choices` cannot be read → **FAIL**
3. Choices check:
   - `balanced` **and** `performance` present **and** (`low-power` **or** `quiet`) present
     → `has_low_power = TRUE`, **SUCCESS**
   - `balanced` and `performance` present, no low-power variant
     → logs `No "low-power" profile for device, will be emulated`,
       `has_low_power = FALSE`, **SUCCESS**
   - Otherwise → **DEFER** (retried if the choices change)
4. Sets up the file monitors; looks for a Lenovo `thinkpad_acpi` + `dytc_lapmode` device

Profile → ACPI value mapping (`profile_to_acpi_platform_profile_value`):

| ppd profile | value written to ACPI |
|---|---|
| `power-saver` | `low-power` (if present) → else `quiet` (if present) → **else `balanced`** |
| `balanced` | `balanced` |
| `performance` | `performance` |

Reverse mapping (`acpi_platform_profile_value_to_profile`):

| ACPI string | ppd profile |
|---|---|
| `low-power`, `quiet` | `PPD_PROFILE_POWER_SAVER` |
| `balanced`, `balanced_performance`, `cool` | `PPD_PROFILE_BALANCED` |
| `performance` | `PPD_PROFILE_PERFORMANCE` |
| **`custom`** | `PPD_PROFILE_UNSET` (new behavior in 0.30) |
| `NULL` | `PPD_PROFILE_UNSET` |

**On this machine `platform_profile_choices = "balanced performance"`.**
Neither `low-power` nor `quiet` is present. Therefore **`has_low_power = FALSE` for
certain**, and **when `power-saver` is selected ppd writes `"balanced"` to the
aggregate node.**

`activate_profile()` logic:

```
If the current acpi_platform_profile == the target profile
   → already there, do not write
Otherwise, if converting the target to its ACPI value yields the current value
   → "Not switching to platform_profile %s, emulating for %s, already there"
     (no write; the ACPI layer gives the same behavior another name)
Otherwise → write to sysfs and update the state
Signal handlers are blocked during the write (to avoid a recursive update)
```

**Match with pitfall 7 in document 02:**

> "ppd's `power-saver` is path-dependent: request it from `performance` and ppd cancels
> the transition and drops to `balanced`; request it from `balanced` and it holds (and
> then it only applies `epp=power`, the fan profile stays at `ttp=0`)."

- **The `balanced` → `power-saver` case is PROVEN:** the target ACPI value is `balanced`,
  the current value is already `balanced` → "emulating for power-saver, already there" →
  **nothing is written to sysfs** → `throttle_thermal_policy` stays at 0 → the fans keep
  spinning. Only the intel_pstate driver applies `EPP=power`. Matches the measurement exactly.
- **The `performance` → `power-saver` case:** the target ACPI value is again `balanced`,
  the current value is `performance` → a write should happen and should succeed. Yet the
  measurement observed the transition being cancelled. **INFERENCE:** either the write to
  the aggregate node returns `ENOTSUP` (intersection of the two providers + asusd
  interfering), or after the write the monitor fires and the value asusd wrote back is
  read instead.
  **Definitive test: run `sudo systemctl stop power-profiles-daemon && sudo /usr/lib/power-profiles-daemon --replace -vv`
  and repeat the transition.** The verbose log gives the exact line.

> **Conclusion for your application:** trying to keep ppd *alive* and reach quiet through
> it is **architecturally impossible** — the code path never even looks for quiet.
> Document 02's rule "do not try to reach quiet by writing through ppd" is confirmed
> here at the source-code level.

### 1.5 "custom" support — 0.30's only platform_profile change

Kernel 6.14 allowed multiple drivers to register a platform profile at the same time.
The aggregate `/sys/firmware/acpi/platform_profile` node presents the **intersection of
all providers**; if the providers are in different positions, reading it returns `custom`.
In 0.2x this fell through to the `Unhandled ACPI platform profile 'custom'` warning;
0.30 added the `custom` → `PPD_PROFILE_UNSET` mapping.

**Practical effect on this machine:** the aggregate node currently reads `custom`
(asus-wmi=quiet, SoC Power Slider=balanced). ppd treats this as `UNSET` and
**does not resynchronize its own `ActiveProfile` from the hardware.** So ppd keeps
saying "power-saver". This is not a bug, it is deliberate — but
**the state ppd reports and the real state of the hardware can drift apart
independently.** The GUI has to surface this.

### 1.6 The intel_pstate driver — EPP/EPB tables (raw)

`src/ppd-driver-intel-pstate.c`, the paths it writes:

```
/sys/devices/system/cpu/cpufreq/policy*/energy_performance_preference
/sys/devices/system/cpu/cpu*/power/energy_perf_bias
/sys/devices/system/cpu/cpufreq/policy*/scaling_governor      → "powersave"
/sys/devices/system/cpu/intel_pstate/no_turbo                 → only MONITORED
```

`profile_to_epp_pref()`:

| ppd profile | EPP on AC | EPP on battery |
|---|---|---|
| `power-saver` | `power` | `power` |
| `balanced` | `balance_performance` | `balance_power` |
| `performance` | `performance` | `performance` |

`profile_to_epb_pref()`:

| ppd profile | EPB on AC | EPB on battery |
|---|---|---|
| `power-saver` | `15` | `15` |
| `balanced` | `6` | `8` |
| `performance` | `0` | `0` |

If it sees `no_turbo == 1` it sets `performance-degraded = "high-operating-temperature"`.

> **COLLISION WARNING:** documents 02/04 use the path
> `/sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference` for EPP;
> ppd uses `.../cpufreq/policy*/...`.
> **The two are two views of the same kernel object** (`cpuN/cpufreq` is a symlink
> pointing at `policyN`). So it is **the same node.** Writing via a different path does
> not protect you.

On battery/AC transitions `ppd_driver_intel_pstate_power_changed()` re-applies the
current profile → **ppd rewrites EPP the moment you plug in.** This is the ppd leg of
pitfall 3b in document 02 (in addition to asusd's).

### 1.7 `HoldProfile` semantics — the exact rules

Source: `src/power-profiles-daemon.c` + the D-Bus XML embedded in the installed binary.

```c
typedef struct {
  PpdProfile profile;
  char *reason;
  char *application_id;
  char *requester;          /* the caller's unique D-Bus name, e.g. ":1.75" */
  char *requester_iface;
} ProfileHold;
```

**A hold's lifetime is tied to the caller's D-Bus connection:**

```c
watch_id = g_bus_watch_name_on_connection (data->connection,
                                           hold->requester,
                                           G_BUS_NAME_WATCHER_FLAGS_NONE,
                                           NULL,
                                           holder_disappeared,
                                           data, NULL);
```

**`watch_id` is returned directly as the cookie.** When the caller goes away,
`holder_disappeared()` deletes every hold belonging to that name via `release_profile_hold()`.
The measurement in document 02 §7 (a cookie obtained via `busctl call` dying instantly)
is exactly explained by this — `busctl` does its job and closes the connection.

**Priority:** `effective_hold_profile()` scans all holds; **if a `power-saver` hold
exists, it wins:**

```c
if (hold->profile == PPD_PROFILE_POWER_SAVER) { profile = PPD_PROFILE_POWER_SAVER; break; }
```

**If the user picks a profile manually:** writing `ActiveProfile` calls
`release_all_profile_holds()` → **all holds are cancelled** →
each owner receives a `ProfileReleased(cookie)` signal **for its own hold only** →
the selected profile is stored as `selected_profile`.

**When the last hold is released:** if the active profile differs from
`selected_profile`, `activate_target_profile(data, data->selected_profile,
PPD_PROFILE_ACTIVATION_REASON_PROGRAM_HOLD, NULL)` **returns to the profile the user
selected manually.** In the log:
`No profile holds anymore going back to last manually activated profile`

**Constraints (from the binary's strings):**
```
Only profiles 'performance' and 'power-saver' can be a hold profile
Cannot hold profile '%s' as it is not available
Holder %s with cookie %u disappeared, adding to list
%s (%s) requesting to hold profile '%s', reason: '%s'
No hold with cookie %d
Removing profile hold for cookie %u
Releasing active profile holds
No profile holds anymore going back to last manually activated profile
```

**Polkit action:** `org.freedesktop.UPower.PowerProfiles.hold-profile`
(`yes` for the active session, `no` for remote/inactive sessions).

**Someone on this machine already asks for a hold:**
```
$ strings /usr/lib/gsd-power | grep -iE 'HoldProfile|power-saver'
Calling HoldProfile() did not return a uint32
Couldn't hold power-saver profile: %s
Holding power-saver profile with cookie %u
HoldProfile
power-saver
power-saver-profile-on-low-battery
ReleaseProfile
Releasing power-saver profile
Starting hold of power-saver profile

$ gsettings get org.gnome.settings-daemon.plugins.power power-saver-profile-on-low-battery
true
```
→ **When the battery gets critical, `gsd-power` will call `HoldProfile('power-saver')`**
and override your setting (at the ppd layer). This behavior can be turned off:
`gsettings set org.gnome.settings-daemon.plugins.power power-saver-profile-on-low-battery false`
— but don't turn it off, because it is sensible behavior; instead let `gud` **detect** it
(watch the `ActiveProfileHolds` property) and tell the user.

### 1.8 `PerformanceDegraded` / the "degraded" state

Values (from GNOME Shell 50.3's embedded XML, verbatim):

```
- "lap-detected" (the computer is sitting on the user's lap)
- "high-operating-temperature" (the computer is close to overheating)
- "" (the empty string, if not performance is not degraded)
```

Who sets it:
- The `platform_profile` driver → only from the `dytc_lapmode` attribute of Lenovo's
  `thinkpad_acpi` → `"lap-detected"`. **On ASUS this path is dead.**
- The `intel_pstate` driver → if it sees
  `/sys/devices/system/cpu/intel_pstate/no_turbo == 1` → `"high-operating-temperature"`.
  **This is the only path that can apply on this machine.**
- ppd ignores a change coming from a non-performance driver:
  `Ignored 'performance-degraded' change on non-performance driver '%s'`

On this machine right now `PerformanceDegraded = ""`, `powerprofilesctl` → `Degraded: no`.
`PerformanceInhibited` has been **unused since 0.9**, it only exists for backward compatibility.

Who displays it: `gnome-control-center` (its string table contains `PerformanceDegraded`,
`lap-detected`, `high-operating-temperature`, `ActiveProfileHolds`).
**`gnome-shell` Quick Settings DOES NOT display it** (source below).

### 1.9 Actions and BatteryAware (0.30 additions)

```
$ powerprofilesctl list-actions
Name: trickle_charge
Description: Configure power supply to trickle charge
Enabled: True

Name: amdgpu_panel_power
Description: Panel Power Savings (may affect color quality)
Enabled: False

Name: amdgpu_dpm
Description: Adjust GPU dynamic power management
Enabled: False
```

`Actions` (as) / `ActionsInfo` (aa{sv}) / `SetActionEnabled(sb)` — added in 0.30.
`BatteryAware` (b, readwrite) — turns the behavior introduced in 0.22 on and off at
runtime. `true` on this machine.

Polkit actions (raw file, `/usr/share/polkit-1/actions/power-profiles-daemon.policy`):

```xml
org.freedesktop.UPower.PowerProfiles.switch-profile            allow_active=yes
org.freedesktop.UPower.PowerProfiles.hold-profile              allow_active=yes
org.freedesktop.UPower.PowerProfiles.configure-action          allow_active=yes
org.freedesktop.UPower.PowerProfiles.configure-battery-aware   allow_active=yes
```
All of them have `allow_any=no`, `allow_inactive=no`.

### 1.10 Raw: systemd unit, D-Bus policy, activation file

`/usr/lib/systemd/system/power-profiles-daemon.service`:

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

**Note:** the `Conflicts=` line **does not include** `asusd.service` — even though ppd
and asusd write to the same node, they do not exclude each other at the systemd level.
This is intentional: the asus-linux project designed asusd to run *alongside* ppd.
The result is the documented fight.

`/usr/share/dbus-1/system.d/org.freedesktop.UPower.PowerProfiles.conf`:

```xml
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
(`net.hadess.PowerProfiles.conf` is a copy of the same file under the old name.)

`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`:

```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=power-profiles-daemon.service
```

**Critical for the takeover:** owning the name requires **root** (per the policy), and if
the name is free, D-Bus **auto-starts** `power-profiles-daemon.service`.
If `gud` is going to take over the name, **`systemctl mask power-profiles-daemon.service`
is mandatory**; `disable` is not enough.

### 1.11 Bus name ownership — **this is where the takeover mechanism lives**

`src/power-profiles-daemon.c`:

```c
own_data->flags = G_BUS_NAME_OWNER_FLAGS_ALLOW_REPLACEMENT;
/* if --replace was given: */
own_data->flags |= G_BUS_NAME_OWNER_FLAGS_REPLACE;

data->name_id = g_bus_own_name (G_BUS_TYPE_SYSTEM,
                                POWER_PROFILES_DBUS_NAME,         /* "org.freedesktop.UPower.PowerProfiles" */
                                own_data->flags,
                                bus_acquired_handler,
                                name_acquired_handler,
                                name_lost_handler,
                                own_data,
                                (GDestroyNotify) ppd_bus_own_data_free);

data->app->legacy_name_id = g_bus_own_name_on_connection (connection,
                                                          POWER_PROFILES_LEGACY_DBUS_NAME,  /* "net.hadess.PowerProfiles" */
                                                          data->flags,
                                                          legacy_name_acquired_handler,
                                                          name_lost_handler,
                                                          data, NULL);
```

`name_lost_handler` prints a warning and terminates the main loop
(`power-profiles-daemon is already running, or it cannot own its D-Bus name`).

**So ppd takes the name with `ALLOW_REPLACEMENT` → another process running as root can
take the name away with `REPLACE_EXISTING`, and ppd exits cleanly.**
This is the direct mechanism behind `gud`'s "gradual takeover" strategy.
(On the zbus side: `RequestNameFlags::ReplaceExisting | AllowReplacement`.)

> Careful: `Restart=on-failure` — systemd will not bring ppd back after a clean exit.
> But because of `Type=dbus` + the activation file, D-Bus may try to restart it when
> someone sends a message to that name. **`mask` is the safest option.**

### 1.12 0.2x → 0.30 changelog (NEWS summary)

| version | main changes |
|---|---|
| **0.30** | Configuring actions over D-Bus (`powerprofilesctl list-actions` / `configure-action`); turning battery/AC awareness on and off at runtime (`BatteryAware`); **better compatibility with kernel 6.14** (= recognizing the `custom` string) |
| **0.23** | Fix for a performance regression affecting users who change AMD dGPU settings manually with other software |
| **0.22** | Battery level awareness; AMD panel power in steps; amd-pstate core performance boost; amdgpu DPM clock; CLI options to disable the logind/upower integration |
| **0.21** | Battery state awareness (AMD and Intel P-State); `powerprofilesctl` man page + shell completion |
| **0.20** | Project moved to the freedesktop **UPower** group; support for **multiple drivers at once**; amdgpu panel power savings. **Bus name changed from `net.hadess.PowerProfiles` to `org.freedesktop.UPower.PowerProfiles`** (the old name is still published) |
| **0.13** | AMD P-State driver; fix for a profile mismatch on HP laptops |

### 1.13 ppd's own design stance (from the README)

- It exists for two reasons: (a) a **Low Power Mode** like the one on iOS/Android,
  (b) exposing to the desktop the **Performance Mode** that the vendor locks into UEFI.
- It **deliberately refuses to be a full power manager.** It does no automatic
  optimization based on measurement; it is built on **user intent**.
- Versus TLP/tuned: "they offer tuning for a wide variety of workloads, most of which are
  either destructive or should already be the default".
- Versus auto-cpufreq: "it does not take user intent into account, and has no D-Bus
  integration".
- Versus system76-power: "a similar project, more fine-grained; most of the differing
  features have either landed in the kernel or already exist in ppd".
- Development mode: `--replace` + `-vv`; for testing without hardware,
  `POWER_PROFILE_DAEMON_FAKE_DRIVER=1`.

### Sources (section 1)
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/ppd-driver-platform-profile.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/ppd-driver-intel-pstate.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/power-profiles-daemon.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/NEWS
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/README.md
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/gdbus-org.freedesktop.UPower.PowerProfiles.html
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/power-profiles-daemon-Platform-Profile-Drivers.html
- https://www.omgubuntu.co.uk/2025/02/power-profiles-daemon-0-30-preps-support-for-linux-6-14 (2025-02-19)
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://patchew.org/linux/20241031040952.109057-1-mario.limonciello@amd.com/ (multi-driver + `custom` patch set)
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html (platform profile class device registration)
- https://tracker.debian.org/pkg/power-profiles-daemon
- https://archlinux.org/packages/extra/x86_64/power-profiles-daemon/
- https://dbus.freedesktop.org/doc/api/html/group__DBusBus.html (REPLACE_EXISTING / ALLOW_REPLACEMENT)
- Local measurement: `strings /usr/lib/power-profiles-daemon`, unit/policy files, `busctl`

---

## 2. The tuned-ppd alternative

### 2.1 What it is

`tuned-ppd` is a **translation layer** shipped inside TuneD: it mimics the
`org.freedesktop.UPower.PowerProfiles` D-Bus API and applies TuneD profiles behind it.
The goal is that clients hard-coded against the ppd API, such as GNOME/KDE, keep working
unchanged.

Two change proposals were made for Fedora 41:
- `Changes/TunedReplacesPower-profiles-daemon` → **REJECTED**
- `Changes/TunedAsTheDefaultPowerProfileManagementDaemon` → **ACCEPTED**
  (FESCo #3222, `ChangeAcceptedF41`, last updated 2024-10-02)

### 2.2 The default mapping — `/etc/tuned/ppd.conf` (raw, verbatim)

```ini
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

### 2.3 API coverage

| API piece | ppd 0.30 | tuned-ppd |
|---|---|---|
| `ActiveProfile` (rw) | ✔ | ✔ |
| `Profiles` | ✔ | ✔ |
| `HoldProfile` / `ReleaseProfile` / `ProfileReleased` | ✔ | ✔ (same pattern: the sender's D-Bus name is watched, the hold drops when it goes away) |
| `ActiveProfileHolds` | ✔ | ✔ |
| `PerformanceDegraded` | ✔ (`no_turbo`, `dytc_lapmode`) | ✔ (the same two sources) |
| `Actions` / `ActionsInfo` / `SetActionEnabled` | ✔ (0.30) | ✘ (undocumented) |
| `BatteryAware` | ✔ (0.22+) | ✘ (no such property; the behavior exists via the `[battery]` section) |
| `Version` | ✔ | ? |

tuned-ppd **also** watches the `/sys/firmware/acpi/platform_profile` file
(`sysfs_acpi_monitor=true`) and applies the mapping `low-power → power-saver`,
`balanced → balanced`, `performance → performance`.

### 2.4 From the CachyOS / this-machine standpoint

- **tuned is NOT installed on this machine** — [MEASUREMENT]: `pacman -Q tuned tuned-ppd` →
  `hata: 'tuned' paketi bulunamadı`.
- ppd's systemd unit contains `Conflicts=tuned.service` → the two cannot run at the same
  time, systemd stops one of them.

### 2.5 Pros / cons — in the ASUS context

| | tuned-ppd |
|---|---|
| **Pro** | Far more profiles and fine-grained tuning; profiles are `.conf` files, not code → `gud` could define its own profile and wire it into `ppd.conf`; `sysfs`/`bootloader`/`scheduler` plugins are ready-made |
| **Con** | Python + more than 40 dependencies; lacks the **new** parts of the ppd API (Actions, BatteryAware); knows nothing ASUS-specific; **does not solve the quiet/`throttle_thermal_policy` problem** (it too looks at the aggregate ACPI node); on CachyOS/Arch ppd is the default, and switching to tuned adds extra fragility |
| **Known pitfall on NixOS** | Because the profile order in `ppd.conf` differs from ppd's, KDE powerdevil misbehaves (NixOS/nixpkgs#482325). Some clients depend on the ordering. |

**Recommendation: do not switch to tuned.** Adding one more Python daemon to the stack
buys nothing; your problem (quiet living only on the `asus-wmi` node) persists identically
under tuned. But **borrow the idea:** tuned's "profile = data file, daemon = interpreter"
split is a good pattern for `gud`.

### Sources (section 2)
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://fedoraproject.org/wiki/Changes/TunedReplacesPower-profiles-daemon
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/ppd.conf
- https://deepwiki.com/redhat-performance/tuned/3.4-power-profile-daemon
- https://www.phoronix.com/news/Fedora-41-Goes-Tuned-PPD
- https://github.com/nixos/nixpkgs/issues/482325
- https://man.archlinux.org/man/tuned-profiles.7.en

---

## 3. Competing / comparable applications

### 3.0 Comparison table

| project | language / stack | path | daemon | writes to the ASUS profile node? | will it fight `gud`? |
|---|---|---|---|---|---|
| **rog-control-center** | Rust + **Slint** | asusd D-Bus | no (asusd exists) | indirectly (through asusd) | **YES** — drives the same asusd, two GUIs contradict each other |
| **asusctl (asusd)** | Rust + zbus | sysfs (`ReadWritePaths=/sys/`) | **asusd** | **YES** | **YES** — the main competitor |
| **supergfxd** | Rust | sysfs + modprobe + PCI | **supergfxd** | no (GPU mode) | partly — `dgpu_disable`/`gpu_mux_mode` |
| **g-helper-linux** (utajum) | **C# / .NET AOT + Avalonia** | **directly `/sys/devices/platform/asus-nb-wmi/`** | no | **YES, directly** | **YES, the harshest** |
| **ghelper-for-linux** (Ichihiroy) | TUI | sysfs (focused on the battery charge limit) | no | partly | partly |
| **asusctltray** | Python + AppIndicator3 | asusd D-Bus | no | indirectly | mild (profile/GPU mode only) |
| **AsusLinuxTray** | tray widget | asusd D-Bus | no | indirectly | mild |
| **LACT** | Rust + **GTK4/libadwaita** | sysfs + NVML, **Unix socket** | **lactd** | no (GPU) | no (different domain) — but **it has a known clash with ppd** |
| **CoreCtrl** | C++/Qt | sysfs | **NO daemon** (setuid/polkit helper) | no (AMD GPU/CPU) | no (AMD-focused) |
| **auto-cpufreq** | Python | cpufreq sysfs | **yes** | no, but **it writes EPP/governor** | **YES** — EPP |
| **system76-power** | Rust | sysfs/procfs/PCI/port IO | **yes** | no | **YES** — it replaces ppd |
| **TLP** | shell | very broad sysfs | no (udev+systemd) | no, but it writes EPP/governor | **YES** — EPP |
| **tuned / tuned-ppd** | Python | very broad | **yes** | yes (ACPI aggregate) | **YES** |

---

### 3.1 rog-control-center (the official asus-linux GUI)

- **Stack: Rust + Slint** (not GTK/Qt). It talks to asusd **only over D-Bus**;
  every hardware feature has its own D-Bus interface.
- Fan curves: for CPU and GPU, **a separate curve per power profile**; on some models
  there is a "mid fan" curve too.
- The Aura page drives asusd's Aura D-Bus interface.
- A system tray exists as an **application setting**; which technology it uses
  (SNI or appindicator) is undocumented — **INFERENCE:** since Slint has no tray support
  of its own, probably an SNI library along the lines of `ksni`.
- **X11 is not supported and will not be** (an explicit policy of the asusctl project).
- It has a notification system: GPU mode changes, with an action button when a reboot is
  required.

**Worth borrowing:** the D-Bus interface partitioning (an object path per feature),
the "a separate fan curve per profile" data model, and the "reboot required"
notification flow on a GPU mode change.

**Conflict:** because it drives the same asusd, it must not be open at the same time as
`gud`. Once `gud` takes over asusd, rog-control-center **should be removed** (if it stays
installed, the user will open it by accident and corrupt the state).

**Not installed on this machine** — [MEASUREMENT]: it is not in the `pacman -Q` list, only
`asusctl 6.3.10-1` is.

### 3.2 asusd (asusctl) — the real competitor

Already measured in documents 02/03. Here I add the ecosystem side.

`/usr/lib/systemd/system/asusd.service` (raw, critical lines):

```ini
[Unit]
After=nvidia-powerd.service systemd-udevd.service
Before=asus-shutdown.service

[Service]
Type=dbus
BusName=xyz.ljones.Asusd
ExecStartPre=/bin/sleep 1     # to avoid hid_asus and MCU init problems
ExecStart=/usr/bin/asusd
Restart=on-failure

ProtectKernelTunables=false
ReadOnlyPaths=/
ReadWritePaths=/etc/asusd/
ReadWritePaths=/sys/          ← WRITE ACCESS TO ALL OF SYSFS
ConfigurationDirectory=asusd
```

**There is NO `Conflicts=` line.** asusd is designed to coexist with ppd.

`/usr/share/dbus-1/system.d/asusd.conf` (raw):

```xml
<busconfig>
    <policy group="adm">   <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="sudo">  <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="users"> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="wheel"> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy user="root">   <allow own="xyz.ljones.Asusd"/> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
</busconfig>
```
→ asusd **does not use polkit**, it uses a group-based D-Bus policy.
Anyone in the `users`/`wheel`/`adm`/`sudo` groups can do everything.
**Do not imitate this** in `gud`; use polkit (like ppd) — the active-session distinction
matters.

Current contents of `/etc/asusd/asusd.ron` — [MEASUREMENT 2026-07-31]:

```ron
(
    charge_control_end_threshold: 80,
    base_charge_control_end_threshold: 80,
    disable_nvidia_powerd_on_battery: true,
    ac_command: "",
    bat_command: "",
    platform_profile_linked_epp: false,          ← document 02's recommendation APPLIED
    platform_profile_on_battery: Quiet,
    change_platform_profile_on_battery: false,
    platform_profile_on_ac: Performance,
    change_platform_profile_on_ac: false,
    profile_quiet_epp: Power,
    profile_balanced_epp: BalancePower,
    profile_custom_epp: Performance,
    profile_performance_epp: Performance,
    ac_profile_tunings: { Balanced: (enabled: false, group: {}), Custom: (...), Performance: (...) },
    dc_profile_tunings: { Performance: (...), Custom: (...), Balanced: (...) },
    ...
)
```

**Where asusd writes** (upstream source `asusd/src/ctrl_platform.rs`):
- `/sys/firmware/acpi/platform_profile` (primary)
- `/sys/class/firmware-attributes/asus-armoury/attributes/` (PPT etc.)
- cpufreq EPP nodes (if `platform_profile_linked_epp` is on)
- the battery `charge_control_end_threshold`

Since asusd 6.1.0-rc6 it has **dropped `throttle_thermal_policy` and uses only the
`platform_profile` API.** On this machine `throttle_thermal_policy` is
still **readable** and can be used for effect confirmation — but asusd no longer
**writes** there. (This is exactly why document 02's "read `ttp` as effect confirmation"
rule works: it is an independent observation point.)

**The known ppd ↔ asusd fight** (Arch forum + asusctl issue #117):
`powerprofilesctl set performance` → asusctl switches to quiet;
set asusctl to performance and ppd drops to power-saver. Upstream's long-term plan is to
remove the `throttle_thermal_policy` sysfs and leave a single path.

### 3.3 supergfxd

- A Rust daemon, bus name `org.supergfxctl.Daemon`.
- It **reads** the `dgpu_disable`, `egpu_enable`, `gpu_mux_mode` states and puts the
  operating system into the right mode; it loads/unloads modules via modprobe.
- An ASUS MUX switch **always** requires a reboot (that is how ACPI works here).
- Its unit says `Before=nvidia-powerd.service` — so it starts before nvidia-powerd.
- **Projects it is known to conflict with:** optimus-manager, suse-prime, ubuntu-prime,
  system76-power, bbswitch.
- asusctl can also set MUX/G-Sync → **asusd and supergfxd touch the same bits.**
  Upstream's advice: if you are only going to use Hybrid, asusctl is enough.

[MEASUREMENT 2026-07-31]:
```
$ supergfxctl -g   → Hybrid
$ supergfxctl -S   → suspended
```
(This **differs** from the `xyz.ljones.Gpu → Mode="Integrated"` measurement in
document 03; that day it was in Integrated, today it is Hybrid. The state varies, do not
assume it is fixed.)

### 3.4 g-helper-linux (utajum) — **the most dangerous neighbor**

- **C# / .NET Native AOT + Avalonia UI.** A single binary, installed into `/opt/ghelper/`.
- Installation: `curl -sL .../install/install.sh | sudo bash` (udev rules,
  .desktop file, XDG autostart).
- What it controls: 8-point fan curves, AURA RGB, GPU MUX
  (Eco/Standard/Optimized/Ultimate), battery charge limit 40-100, **PL1/PL2/Dynamic Boost**,
  performance profiles (Silent/Balanced/Turbo), display (brightness, refresh rate,
  gamma, MiniLED), AMD Ryzen Curve Optimizer undervolt.
- **Path: the `/sys/devices/platform/asus-nb-wmi/` sysfs attributes directly.**
  The README's claim: these are the same interfaces Armoury Crate uses on Windows.
  **It has no daemon of its own** — the GUI writes directly with root privileges.
- Optionally, for older models, **raw ACPI/WMI calls over debugfs**.
- Supported: ROG, TUF, Flow, Z13, Ally, Zenbook, Vivobook, ProArt
  (+ experimental Lenovo IdeaPad/Legion).
- Last update: 271 commits on master, **2026-06** according to search results.

**Why it is dangerous:** it does not account for asusd's existence at all. If
g-helper-linux writes to sysfs while `asusd` is running, asusd wakes up via inotify and
writes over it (the very same pitfall 3b from document 02). **Do not install it.** But its
source code is a **very valuable reference:** it lists which `asus-nb-wmi` attribute does
what.

> **INFERENCE:** g-helper-linux claims a "raw ACPI/WMI over debugfs" path. In documents
> 01/02 no WMI method-call file was **found** on this machine.
> The two may be contradictory — either g-helper-linux's path is specific to older models,
> or `asus-nb-wmi` does not open debugfs on this machine. **To be verified:**
> `ls /sys/kernel/debug/asus-nb-wmi/` (root required).

### 3.5 ghelper-for-linux (Ichihiroy)

A terminal UI (TUI). Its focus is the **battery charge limit** (longevity).
Narrow scope; of little value for `gud` beyond inspiration for the CLI.

### 3.6 asusctltray (Baldomo) and AsusLinuxTray

- `asusctltray`: **Python + AppIndicator3**. Switching power profile and graphics mode
  + a turbo boost toggle. Everything via **D-Bus method calls**.
- Its own README warns: **GNOME dropped appindicator/tray support**, so it does not work
  on GNOME without an extension. It does work on desktops that support AppIndicator3,
  such as KDE.
- `AsusLinuxTray` (LionelSalesses): another tray widget doing the same job.
- `asusctl-argos` (vijay-prema): an Argos script for GNOME — extension-dependent.

**Lesson: on GNOME a tray icon is not a first-class path.** See §4.3 below.

### 3.7 LACT (GPU)

- **Rust. GTK4 + libadwaita GUI** (`lact`), the **`lactd` system daemon**, `lact-cli`.
- Communication is **NOT D-Bus, it is a Unix socket** (optionally TCP for remote
  management). Socket permissions are granted to the `wheel`/`sudo` group.
- Config: `/etc/lact/config.yaml`.
- The daemon is independent of the graphical session → it also works on headless systems.
- **NVIDIA support:** requires the NVIDIA proprietary driver + CUDA libraries.
  With 0.9.1 (2026-06) the **Nvidia VF (voltage/frequency) curve editor was extended to
  Turing**, and AMD RDNA3 fixes landed.
- **Known clash with ppd:** ppd can override the amdgpu performance level setting.
  LACT 0.7.5+ tries to resolve this automatically; older versions needed a manual systemd
  override.

**Pattern worth borrowing (important):**
`lactd` + Unix socket + `wheel` group permission is simpler and has fewer dependencies
than D-Bus + polkit. But **if you want GNOME integration, D-Bus is mandatory**
(to take over the ppd name). **Recommendation: stay on D-Bus.**

> **WARNING:** if you install LACT for NVIDIA it uses NVML, and NVML **wakes the card up**.
> Document 02's pitfall 6 ("do not use `nvidia-smi`") applies to LACT too.
> If you want to keep the dGPU asleep on this machine, **do not install** LACT, or
> only run it while gaming.

### 3.8 CoreCtrl

- C++/Qt. **No daemon** — a privileged helper via polkit.
- AMD GPU + CPU focused; Intel/NVIDIA coverage is very limited.
- **Irrelevant for this machine** (Intel CPU + NVIDIA dGPU).

### 3.9 auto-cpufreq

- Python, with its own systemd service. Writes the cpufreq governor + EPP
  **automatically**, based on load measurement.
- Its installer **detects and automatically disables the GNOME Power Profiles service**
  (its own documentation says so).
- ppd's unit contains `Conflicts=auto-cpufreq.service`.
- The ppd README's criticism: "does not take user intent into account, no D-Bus".

**Relation to `gud`: a direct competitor, the same EPP node. Do not run them at the same time.**

### 3.10 system76-power

- Rust. A root daemon; sysfs, procfs, the PCI bus, and direct hardware I/O when needed.
- **On installation it disables ppd and takes its place** — that is, a **working example**
  of the "third-party daemon replacing ppd" scenario.
- ppd's unit contains `Conflicts=system76-power.service`.

**This is the closest architectural example for `gud`.** Look at how it takes over.

### 3.11 TLP

- Shell + udev. Very broad sysfs coverage.
- ppd's unit contains `Conflicts=tlp.service`.
- TLP's own "Conflicts" document lists its clashes with ppd, tuned, auto-cpufreq and
  gnome-settings-daemon.

### Sources (section 3)
- https://gitlab.com/asus-linux/asusctl · https://gitlab.com/asus-linux/asusctl/-/blob/main/CHANGELOG.md
- https://gitlab.com/asus-linux/asusctl/-/issues/117 (ppd integration)
- https://bbs.archlinux.org/viewtopic.php?id=301200 (the asusctl ↔ ppd fight)
- https://deepwiki.com/flukejones/asusctl/3.2-rog-control-center-gui
- https://deepwiki.com/flukejones/asusctl/4.3-platform-and-power-profiles
- https://asus-linux.org/manual/asusctl-manual/ · https://wiki.archlinux.org/title/Asusctl
- https://gitlab.com/asus-linux/supergfxctl · https://asus-linux.org/manual/supergfxctl-manual/
- https://wiki.archlinux.org/title/Supergfxctl
- https://github.com/utajum/g-helper-linux · https://g-helper-linux.elevatech.xyz/
- https://github.com/Ichihiroy/ghelper-for-linux
- https://github.com/seerge/g-helper/discussions/1723 (upstream: "asusctl is the right tool on Linux")
- https://github.com/Baldomo/asusctltray · https://github.com/LionelSalesses/AsusLinuxTray
- https://github.com/ilya-zlobintsev/LACT · https://github.com/ilya-zlobintsev/LACT/blob/master/README.md
- https://www.linuxcompatible.org/story/lact-091-released-amd-rdna3-fixes-nvidia-vf-curve-and-faster-linux-gpu-monitoring/ (2026-06)
- https://github.com/AdnanHodzic/auto-cpufreq
- https://github.com/pop-os/system76-power/ · https://deepwiki.com/pop-os/system76-power
- https://linrunner.de/tlp/faq/conflicts.html
- https://www.gamingonlinux.com/2024/09/corectrl-adds-power-profiles-support-for-amd-rx-7600/

---

## 4. GNOME integration

### 4.1 Which API GNOME's power mode button calls — **the full source**

The actual code of **GNOME Shell 50.3** as installed on this machine.
Extraction command (for the archive):

```bash
gresource extract /usr/lib/gnome-shell/libshell-18.so \
  /org/gnome/shell/ui/status/powerProfiles.js
```

The complete file (152 lines, verbatim):

```javascript
import Gio from 'gi://Gio';
import GObject from 'gi://GObject';

import {QuickMenuToggle, SystemIndicator} from '../quickSettings.js';
import * as PopupMenu from '../popupMenu.js';
import {loadInterfaceXML} from '../../misc/fileUtils.js';

const BUS_NAME = 'org.freedesktop.UPower.PowerProfiles';
const OBJECT_PATH = '/org/freedesktop/UPower/PowerProfiles';

const PowerProfilesIface = loadInterfaceXML('org.freedesktop.UPower.PowerProfiles');
const PowerProfilesProxy = Gio.DBusProxy.makeProxyWrapper(PowerProfilesIface);

const PROFILE_PARAMS = {
    'performance': {
        name: C_('Power profile', 'Performance'),
        iconName: 'power-profile-performance-symbolic',
    },
    'balanced': {
        name: C_('Power profile', 'Balanced'),
        iconName: 'power-profile-balanced-symbolic',
    },
    'power-saver': {
        name: C_('Power profile', 'Power Saver'),
        iconName: 'power-profile-power-saver-symbolic',
    },
};

const FALLBACK_PARAMS = {
    name: C_('Power profile', 'Custom'),
    iconName: 'gnome-power-manager-symbolic',
};

const LAST_PROFILE_KEY = 'last-selected-power-profile';

const PowerProfilesToggle = GObject.registerClass(
class PowerProfilesToggle extends QuickMenuToggle {
    _init() {
        super._init({
            title: C_('Quick settings button title', 'Power Mode'),
            menuButtonAccessibleName: _('Open power profiles menu'),
        });

        this._profileItems = new Map();

        this.connect('clicked', () => {
            this._proxy.ActiveProfile = this.checked
                ? 'balanced'
                : global.settings.get_string(LAST_PROFILE_KEY);
        });

        this._proxy = new PowerProfilesProxy(Gio.DBus.system, BUS_NAME, OBJECT_PATH,
            (proxy, error) => {
                if (error) {
                    log(error.message);
                } else {
                    this._proxy.connect('g-properties-changed', (p, properties) => {
                        const profilesChanged = !!properties.lookup_value('Profiles', null);
                        if (profilesChanged)
                            this._syncProfiles();
                        this._sync();
                    });

                    if (this._proxy.g_name_owner)
                        this._syncProfiles();
                }
                this._sync();
            });

        this._profileSection = new PopupMenu.PopupMenuSection();
        this.menu.addMenuItem(this._profileSection);
        this.menu.setHeader('power-profile-balanced-symbolic', C_('Quick settings menu header', 'Power Mode'));
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        this.menu.addSettingsAction(_('Power Settings'),
            'gnome-power-panel.desktop');

        this._sync();
    }

    _syncProfiles() {
        this._profileSection.removeAll();
        this._profileItems.clear();

        const profiles = this._proxy.Profiles
            .map(p => p.Profile.unpack())
            .reverse();
        for (const profile of profiles) {
            if (!PROFILE_PARAMS[profile])
                continue;

            const {name, iconName} = PROFILE_PARAMS[profile];
            if (!name)
                continue;

            const item = new PopupMenu.PopupImageMenuItem(name, iconName);
            item.connect('activate',
                () => (this._proxy.ActiveProfile = profile));
            this._profileItems.set(profile, item);
            this._profileSection.addMenuItem(item);
        }

        this.menuEnabled = this._profileItems.size > 2;
    }

    _sync() {
        this.visible = this._proxy.g_name_owner !== null;

        if (!this.visible)
            return;

        const {ActiveProfile: activeProfile} = this._proxy;

        for (const [profile, item] of this._profileItems) {
            item.setOrnament(profile === activeProfile
                ? PopupMenu.Ornament.CHECK
                : PopupMenu.Ornament.NONE);
        }

        const {name: subtitle, iconName} = PROFILE_PARAMS[activeProfile] ?? FALLBACK_PARAMS;
        this.set({subtitle, iconName});

        this.checked = activeProfile !== 'balanced';

        if (this.checked)
            global.settings.set_string(LAST_PROFILE_KEY, activeProfile);
    }
});

export const Indicator = GObject.registerClass(
class Indicator extends SystemIndicator {
    _init() {
        super._init();

        this._indicator = this._addIndicator();

        this._powerProfilesToggle = new PowerProfilesToggle();

        this._powerProfilesToggle.bind_property('icon-name',
            this._indicator, 'icon-name',
            GObject.BindingFlags.SYNC_CREATE);
        this._powerProfilesToggle.bind_property('checked',
            this._indicator, 'visible',
            GObject.BindingFlags.SYNC_CREATE);

        this.quickSettingsItems.push(this._powerProfilesToggle);
    }
});
```

**Eight concrete rules that follow from this code:**

1. **`HoldProfile` IS NEVER USED.** The button always writes `ActiveProfile`.
   → In ppd this **releases all holds.** If you want to protect yourself with
   `HoldProfile`, a single user click kills that protection.
2. **`this.visible = this._proxy.g_name_owner !== null;`** — if the bus name is unowned,
   the button **disappears entirely**. If you mask ppd and put nothing in its place,
   GNOME's power mode button vanishes.
3. **It builds the menu from the `Profiles` property**, with `.reverse()`
   (ppd returns them in the order `power-saver, balanced, performance` → performance ends
   up at the top of the menu). **A profile name that is not in `PROFILE_PARAMS` is
   SILENTLY skipped.**
   → If `gud` takes over the name and puts a fourth profile called `"quiet"` into
   `Profiles`, **GNOME will not show it.** Offering more than the three names has no
   equivalent in GNOME.
4. `menuEnabled = this._profileItems.size > 2` → **if you offer two profiles the menu does
   not open**, you only get a toggle. You are obliged to offer three profiles.
5. `FALLBACK_PARAMS` → if `ActiveProfile` is not one of the three known names, GNOME
   displays **"Custom"** with the `gnome-power-manager-symbolic` icon.
   This is an **acceptable** degradation path for `gud` publishing an extra profile name
   (it will not appear in the menu, but "Custom" will be shown at the top).
6. `checked = activeProfile !== 'balanced'` → the top-bar indicator is only visible while
   the profile is not balanced (`bind_property('checked', indicator, 'visible')`).
7. Pressing the toggle: `balanced` if checked, otherwise the
   `last-selected-power-profile` GSetting. So "last selected" lives in GNOME's own memory,
   **separate** from ppd's `selected_profile`.
8. **`PerformanceDegraded` IS NOT SHOWN in Quick Settings.**
   But `gnome-control-center` does show it — [MEASUREMENT]:
   `strings /usr/bin/gnome-control-center` contains `PerformanceDegraded`,
   `lap-detected`, `high-operating-temperature`, `ActiveProfileHolds`, and
   `No 'ActiveProfileHolds' property on power-profiles-daemon service`.

### 4.2 The D-Bus interface GNOME sees — GNOME's own copy is OLDER than ppd's

```bash
gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource \
  /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml
```

What this XML contains: `HoldProfile`, `ReleaseProfile`, `ProfileReleased`,
`ActiveProfile`, `PerformanceInhibited`, `PerformanceDegraded`, `Profiles`,
`Actions`, `ActiveProfileHolds`, `Version`.

**What it does not contain: `BatteryAware`, `SetActionEnabled`, `ActionsInfo`.**
→ GNOME Shell 50.3 does not know the whole of ppd 0.30's API. `gud` is **not** obliged to
implement these three, but implement them if you want `powerprofilesctl` compatibility.

### 4.3 How a third-party daemon keeps the state GNOME displays correct

Three options, in increasing order of robustness:

**A. Mirror — ppd stays alive, `gud` watches it**
- `gud` listens to `PropertiesChanged` on
  `org.freedesktop.UPower.PowerProfiles` and synchronizes its own state.
- **Problem:** the `ActiveProfile` GNOME shows is ppd's opinion; the profile `gud`
  actually applies (`quiet`) is **never visible** in GNOME. The user sees
  "Power Saver" while the machine is in quiet — not a lie, but incomplete.
- **Additional problem:** `net.hadess.PowerProfiles` **publishes the same event a second
  time** (measured in document 03). Watch out for double triggering.
- This is what the `asus-ppd-izle` script does today.

**B. Takeover — `gud` replaces ppd** ⭐ **RECOMMENDED**
- `systemctl mask power-profiles-daemon.service`
- As root, `gud` owns both the `org.freedesktop.UPower.PowerProfiles` **and**
  `net.hadess.PowerProfiles` names
  (`ReplaceExisting | AllowReplacement`) and implements ppd's D-Bus API **exactly**.
- The GNOME button works entirely unchanged, but now **`gud` is behind it**:
  `power-saver` → `gud` really writes `quiet` to the `asus-wmi` node.
- Fill the `Driver`/`CpuDriver`/`PlatformDriver` fields in the `Profiles` property with
  your own name, e.g. `"gu606ax"` — `powerprofilesctl` displays it, so the user can see
  who is driving.
- **Proof that this is possible:** ppd takes the name with `ALLOW_REPLACEMENT` and
  supports `--replace`; `system76-power` already does the same thing.
- **The price:** you have to carry ppd's contract in full
  (holds, `ProfileReleased` to the caller only, `PerformanceDegraded`, `Actions`).
  Break the contract and `gnome-control-center` and `powerprofilesctl` break.

**C. Hybrid — take over, but do not imitate ppd's drivers**
- `gud` takes over the name, but internally **implements ppd's `intel_pstate` driver's
  EPP/EPB tables (§1.6) exactly** so the behavior stays familiar, while on the platform
  profile side it **does not** perform ppd's emulation:
  `power-saver` → really `quiet` on the `asus-wmi` node.
- **This is an implementation detail of B. In practice this is the recommendation.**

**Extra: keeping `gnome-control-center` happy**
Publish the `ActiveProfileHolds` property and expose `gud`'s own automation as a "hold"
(`ApplicationId="org.gu606ax.gud"`, `Reason="automatic quiet on battery"`).
The user sees in Settings > Power who is holding it. This heads off the
"silent automation" complaint from the start.

### 4.4 The tray icon — **what actually works on Wayland + GNOME 50**

**The fact: GNOME Shell itself has NO StatusNotifierItem/AppIndicator support.**
GNOME removed the old XEmbed tray a long time ago and never implemented SNI.
Under Wayland, XEmbed is technically impossible anyway.

The only path that works is a **gnome-shell extension**:
- `appindicatorsupport@rgcjonas.gmail.com` (ubuntu/gnome-shell-extension-appindicator)
  — adds AppIndicator + KStatusNotifierItem + legacy tray icons to the Shell.
  On Wayland you have to **log out and back in** after installing it.
- `status-tray` (keithvassallomt) — the same job with modern GNOME APIs,
  with theme-aware recoloring and ordering.

**On this machine — [MEASUREMENT 2026-07-31]:**
```
$ gnome-shell --version
GNOME Shell 50.3

$ gsettings get org.gnome.shell enabled-extensions
['dash-to-dock@micxgx.gmail.com', 'blur-my-shell@aunetx',
 'batt-watt-power-monitor@DarkPhilosophy', 'ding@rastersoft.com',
 'appindicatorsupport@rgcjonas.gmail.com']     ← INSTALLED AND ENABLED
```

→ **An SNI tray icon does work on this machine.** But:

> **Recommended decision: do not make the tray the PRIMARY interface.**
> Reason: if the user removes the extension, or the extension breaks on GNOME 51,
> your application becomes invisible. Let the tray be an **optional extra**.
> **Primary path: GNOME's own Quick Settings power mode button** (which, with §4.3-B,
> is already wired to your daemon) plus a normal GTK4/libadwaita window.
> If you additionally want an indicator like `batt-watt-power-monitor`,
> writing your own small gnome-shell extension is **more robust** than the tray:
> the extension talks to `gud`'s D-Bus directly and does not depend on the SNI bridge.

**Implementation libraries:**
- Rust: the **`ksni`** crate (iovxw/ksni) — a pure Rust implementation of the
  KDE/freedesktop SNI specification. Tokio by default; turn the `tokio` feature off and
  enable `async-io` to make it runtime-agnostic; **it also has a blocking API.**
- The `tray-icon` crate — on Linux it wants `gtk` + `libxdo` + `libappindicator`/
  `libayatana-appindicator`. **Heavier dependencies, prefer `ksni`.**
- On the Python/GTK4 side: the `libayatana-appindicator` GI binding, or implementing SNI
  straight over D-Bus. In GTK4 there is friction because AppIndicator menus want a GTK3
  menu object → **INFERENCE:** publishing from inside `gud` with `ksni` on the Rust side
  is cleaner than bolting a tray onto the Python GUI.

### Sources (section 4)
- Local: `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/status/powerProfiles.js`
- Local: `gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml`
- Local: `strings /usr/bin/gnome-control-center`, `strings /usr/lib/gsd-power`
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator
- https://github.com/keithvassallomt/status-tray
- https://github.com/iovxw/ksni · https://docs.rs/ksni/latest/ksni/ · https://lib.rs/crates/ksni
- https://lib.rs/crates/tray-icon
- https://github.com/Baldomo/asusctltray/blob/master/README.md (the appindicator problem on GNOME)
- https://github.com/dmy3k/auto-power-profile · https://github.com/eliapasquali/power-profile-switcher

---

## 5. The single-writer problem

### 5.1 Inventory of writers on this machine — who writes to which node

| node | writers (today) | what it should be after `gud` |
|---|---|---|
| `/sys/firmware/acpi/platform_profile` | ppd, asusd | **nobody** (intersection node, no quiet) |
| `/sys/class/platform-profile/<asus-wmi>/profile` | `asus-profil-oto`, `profil.fish` | **only `gud`** |
| `/sys/class/platform-profile/<SoC Power Slider>/profile` | (unknown — probably the firmware/Intel driver) | **open question** |
| cpufreq `energy_performance_preference` | ppd (intel_pstate), asusd (linked_epp — off), `asus-profil-oto` | **only `gud`** |
| cpufreq `scaling_governor` | ppd (`powersave`) | `gud` |
| cpufreq **`scaling_max_freq`** | **nvidia-powerd** | nvidia-powerd (don't touch, but know about it) |
| `/sys/devices/system/cpu/cpu*/power/energy_perf_bias` | ppd | `gud` |
| `intel-rapl:0/constraint_*` | (nobody) | `gud` |
| `asus_custom_fan_curve/pwm*` | asusd | `gud` or asusd (one of them) |
| `charge_control_end_threshold` | asusd | `gud` or asusd |
| `/dev/hidraw3` (Aura) | asusd | **`gud`** (asusd's path is dead) |
| `dgpu_disable` / `gpu_mux_mode` | asusd, supergfxd | supergfxd (don't touch) |
| `nvidia-powerd.service` (enable/disable) | **asusd** (`disable_nvidia_powerd_on_battery: true`) | asusd or `gud` (one of them) |

### 5.2 The available mechanisms and **which ones work, which ones don't**

**(a) ppd `HoldProfile` — partly works, NOT enough on its own**
- ✔ It lives as long as there is a long-lived D-Bus connection (`g_bus_watch_name_on_connection`).
- ✔ `power-saver` takes priority over `performance`.
- ✘ **If the user changes the profile from GNOME, all of them drop** (`release_all_profile_holds`).
- ✘ Only `performance` and `power-saver` can be held; `balanced` cannot.
- ✘ It only works for profiles ppd knows about — there is no such thing as `quiet`.
- **Conclusion:** if `gud` is going to keep ppd *alive*, HoldProfile is one layer of
  defense, but it is not a solid lock.

**(b) systemd-logind inhibitors — NOT SUITABLE FOR THIS JOB**
`logind` inhibitor locks are **limited to a fixed list**:
`shutdown`, `sleep`, `idle`, `handle-power-key`, `handle-suspend-key`,
`handle-hibernate-key`, `handle-lid-switch`, `handle-reboot-key`.
**They cannot be used to lock an arbitrary resource (a sysfs node).**
The only legitimate use for `gud`: taking a `sleep` inhibitor (`delay` mode) in order to
re-assert settings across suspend/resume cycles —
`systemd-inhibit --what=sleep --mode=delay`. This is **genuinely useful**:
if the profile has been measured to reset after S3/s2idle, re-apply it here.

**(c) A lock via D-Bus name ownership — THE STRONGEST, RECOMMENDED**
D-Bus itself is a mutex: a well-known name can have **only one primary owner**.
The flags:

| flag | meaning |
|---|---|
| `DBUS_NAME_FLAG_ALLOW_REPLACEMENT` | "someone else may unseat me" |
| `DBUS_NAME_FLAG_REPLACE_EXISTING` | "I want to unseat the current owner" |
| `DBUS_NAME_FLAG_DO_NOT_QUEUE` | "do not queue; if I can't have it, fail" |

Unseating happens **only** if the current owner granted `ALLOW_REPLACEMENT`.
ppd does. **`gud` MUST NOT GRANT `ALLOW_REPLACEMENT` for its OWN name**
(something like `org.gu606ax.Daemon`) → then a second `gud` instance cannot start, and it
becomes its own lock.

**(d) systemd `Conflicts=` — crude but necessary**
In `gud.service`:
```ini
Conflicts=power-profiles-daemon.service tuned.service tlp.service auto-cpufreq.service system76-power.service
```
systemd **stops** the others when `gud` starts. If they are masked they never come up anyway.

**(e) A `flock`/`O_EXCL` file lock — DOES NOT WORK on sysfs**
sysfs attributes are not ordinary files; a cooperative lock only works if **both sides
check the lock**. asusd does not check. **Do not use it.**

**(f) Keeping watch with inotify — THE ONLY REALISTIC DEFENSE**
As pitfall 3b in document 02 shows, the overwriter is asynchronous.
Let `gud` hold an `inotify` (or `GFileMonitor` equivalent) on the relevant nodes and,
**when it sees a change it did not expect, report who did it and re-assert its own
value.** The `GeriAlindi { fail }` type in the strategy document exists exactly for this.

> **How many times should it re-assert?** There is an infinite-loop risk: asusd writes →
> `gud` writes back → asusd wakes up via inotify → writes... **Recommendation: exponential
> backoff + a ceiling.** If it is not fixed after 3 attempts, freeze the state as
> `Reverted` and show it in red in the GUI.
> Instead of trying to win the fight, **report the fight and shut off the source.**

### 5.3 The recommended pattern — "Take over, own it, keep watch"

```
Phase A (today, install script):
  systemctl mask power-profiles-daemon.service
  systemctl mask asusd.service           ← in Phase 3, once Aura/fans are taken over
  systemctl disable --now asus-ppd-izle.service
  rm /etc/udev/rules.d/99-asus-profil-oto.rules ...
  KEEP supergfxd (GPU mode is a separate domain and works well)
  KEEP nvidia-powerd (but see §6)

Phase B (gud runtime):
  1. Take your own name:  org.gu606ax.Daemon
       flags = DO_NOT_QUEUE          (DO NOT GRANT ALLOW_REPLACEMENT)
       if you can't get it → error out and exit (second instance blocked)
  2. Take over the ppd names:
       org.freedesktop.UPower.PowerProfiles
       net.hadess.PowerProfiles
       flags = ReplaceExisting | AllowReplacement
       (grant AllowReplacement so the user can bring the real ppd back)
  3. Implement ppd's contract exactly (including the §1.7 semantics)
  4. Take a sleep inhibitor (mode=delay), re-assert on wake
  5. An inotify watch on every node you own
```

**Why GRANT `AllowReplacement` (for the ppd names):** if the user removes `gud` and runs
`sudo systemctl unmask --now power-profiles-daemon`, ppd cannot take the name without
`--replace`, but systemd stops `gud` via `Conflicts=` → no problem.
Granting it still makes rolling back easier. **Do not grant it for your own name.**

### 5.4 Who does what — how similar projects solved it (reference)

| project | its solution |
|---|---|
| **system76-power** | disables ppd and takes its place — the working example of the "takeover" pattern |
| **auto-cpufreq** | **automatically disables** the GNOME power profiles service at install time |
| **TLP** | documents its conflicts and tells the user to "pick one"; `Conflicts` at the package level |
| **ppd** | systemd `Conflicts=` + D-Bus name uniqueness; it does not try to talk to any other daemon |
| **LACT** | 0.7.5+ **automatically detects** ppd overriding its amdgpu setting and writes a systemd override |
| **asusd** | does nothing → the result is the documented fight |

### Sources (section 5)
- https://dbus.freedesktop.org/doc/api/html/group__DBusBus.html
- https://dbus.freedesktop.org/doc/dbus-specification.html (RequestName semantics)
- https://www.freedesktop.org/software/systemd/man/latest/systemd-inhibit.html
- https://www.freedesktop.org/wiki/Software/systemd/inhibit/
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/power-profiles-daemon.c
- https://github.com/pop-os/system76-power/
- https://github.com/AdnanHodzic/auto-cpufreq
- https://linrunner.de/tlp/faq/conflicts.html

---

## 6. nvidia-open 610 + Panther Lake — dynamic power management

### 6.1 The measured state of this machine

```
$ pacman -Q nvidia-utils
nvidia-utils 610.43.03-1

$ systemctl is-enabled nvidia-powerd.service ; systemctl is-active nvidia-powerd.service
enabled
active

$ journalctl -u nvidia-powerd.service -b
Tem 31 16:59:37 boogie systemd[1]: Started nvidia-powerd service.
Tem 31 16:59:37 boogie nvidia-powerd[873]: nvidia-powerd version:2.0 (build 1)
Tem 31 16:59:37 boogie nvidia-powerd[873]: DBus Connection is established
Tem 31 16:59:37 boogie nvidia-powerd[873]: ERROR! Client (presumably SBIOS) has requested to disable Dynamic Boost DC controller

$ cat /proc/driver/nvidia/gpus/0000:02:00.0/power
Runtime D3 status:          Enabled (fine-grained)
Tegra iGPU Rail-Gating:     Disabled
Video Memory:               Off

GPU Hardware Support:
 Video Memory Self Refresh: Supported
 Video Memory Off:          Supported

S0ix Power Management:
 Platform Support:          Supported
 Status:                    Disabled

Notebook Dynamic Boost:     Supported

$ supergfxctl -g ; supergfxctl -S
Hybrid
suspended
```

**Interpretation:**
- `Runtime D3 status: Enabled (fine-grained)` → RTD3 is on and fine-grained
  (i.e. the driver can cut power at the module level).
- `Video Memory: Off` + `Video Memory Self Refresh: Supported` → VRAM is off, the card is
  genuinely in deep sleep.
- **`S0ix Power Management: Status: Disabled`** → the S0ix (modern standby) path is
  closed. **INFERENCE:** this may be what prevents the GPU from powering down fully during
  s2idle; it may be related to the D3cold problems in document 05. **Not measured.**
- `Notebook Dynamic Boost: Supported` → **the hardware/SBIOS supports Dynamic Boost.**
  But `nvidia-powerd` says the **DC (battery) controller** has been disabled.

### 6.2 What nvidia-powerd does

NVIDIA's own documentation (`README/dynamicboost.html`):
- Dynamic Boost = a **system-wide power controller.** It shifts power between the GPU and
  the CPU according to the workload, without exceeding the total thermal/electrical budget.
- **How it throttles the CPU side:**
  by writing the `/sys/devices/system/cpu/cpu*/cpufreq/**scaling_max_freq**` nodes it
  makes a frequency request of the CPUFreq governor.
  → **This is a third writer entering `gud`'s cpufreq domain.**
- Hardware requirement: an Ampere or newer GPU + Intel CometLake or newer
  (Panther Lake meets this comfortably) / AMD Renoir+.
- Software requirement: systemd, D-Bus, the cpufreq infrastructure, and
  `nvidia-dbus.conf` copied into `/etc/dbus-1/system.d`.
- **AC/DC:** the 525-era documentation said "it does not engage on battery";
  the **580+ documentation says "it is active on AC and on battery too, but a total power
  limit is applied on DC".** The two documents contradict each other → a version
  difference. On 610 the 580 text applies.
  In any case, the DC controller is disabled by the SBIOS on this machine.

D-Bus policy (`/usr/share/dbus-1/system.d/nvidia-dbus.conf`, raw):

```xml
<busconfig>
  <type>system</type>
  <policy user="root">
    <allow own="nvidia.powerd.server"/>
  </policy>
  <policy context="default">
    <allow send_destination="nvidia.powerd.server"/>
  </policy>
</busconfig>
```

systemd unit (`/usr/lib/systemd/system/nvidia-powerd.service`, raw):

```ini
[Unit]
Description=nvidia-powerd service
StartLimitIntervalSec=infinity
StartLimitBurst=5

[Service]
Type=simple
ExecStart=/usr/bin/nvidia-powerd
Restart=on-failure
RestartSec=10

[Install]
WantedBy=multi-user.target
```

### 6.3 What `DisableNvidiaPowerdOnBattery` is for

asusd's D-Bus property `xyz.ljones.Platform.DisableNvidiaPowerdOnBattery`
(`true` on this machine), with the config counterpart `disable_nvidia_powerd_on_battery: true`.

**What it does:** on AC/battery transitions and on resume/boot, asusd
**enables/disables** `nvidia-powerd.service` (via systemd).

**Why:** the asusctl CHANGELOG's own justification —
*"It has been proven that this nvidia daemon can be problematic when on battery,
not allowing the dgpu to suspend within decent time and sometimes blocking it
completely."* That is, on battery nvidia-powerd delays the dGPU going to sleep or blocks
it entirely.

**Known side effect (asusctl issue #290):** asusd **tries to force-start**
`nvidia-powerd.service` even when it has been `disable`d at boot.
So the user's decision to `systemctl disable nvidia-powerd` can be overridden by asusd.

**Conclusion for `gud`:**
- You **have to take over** this behavior (if you are going to mask asusd).
- It is simple to implement: `AC → systemctl start nvidia-powerd`,
  `battery → systemctl stop nvidia-powerd` (use start/stop instead of enable/disable — it
  does not corrupt persistent state, and you avoid the pitfall of issue #290).
- **But measure first:** because the DC controller is already disabled in the SBIOS on
  this machine, how much harm nvidia-powerd does on battery is **unknown**.
  Measurement: nvidia-powerd on/off on battery, and the difference in
  `/sys/bus/pci/devices/0000:02:00.0/power/runtime_suspended_time`.

### 6.4 Runtime PM / D3cold — relationship with document 05

Measured in detail in document 05. What the ecosystem side adds:

- `supergfxd` starts with **`Before=nvidia-powerd.service`** → nvidia-powerd comes after
  the GPU mode has been determined. `asusd`, on the other hand, uses
  **`After=nvidia-powerd.service`**. So the ordering is: `supergfxd → nvidia-powerd → asusd`.
  If `gud` is going to join this chain, `After=dbus.service` is enough (document 02,
  pitfall 8: DO NOT WRITE `After=power-profiles-daemon.service` — it creates an ordering
  cycle).
  **INFERENCE:** the same pitfall may apply to `After=asusd.service` as well
  (asusd is `Type=dbus` too). **Not tested.**
- supergfxctl disabling nvidia-powerd when switching to `Integrated` mode is a separate
  upstream issue (supergfxctl #35) — so **three separate projects**
  (asusd, supergfxd, and NVIDIA itself) are trying to manage the same service.
- Reading `/proc/driver/nvidia/gpus/*/power` **does not wake the card**, and the
  `Notebook Dynamic Boost: Supported` line is the official way to confirm SBIOS support
  (NVIDIA's documentation recommends it).
  The alternative `nvidia-settings -q DynamicBoostSupport` → **wakes the card, do not use it.**

### Sources (section 6)
- https://download.nvidia.com/XFree86/Linux-x86_64/580.126.18/README/dynamicboost.html
- https://download.nvidia.com/XFree86/Linux-x86_64/525.60.13/README/dynamicboost.html (older, says AC-only)
- https://forums.developer.nvidia.com/t/dynamic-power-boost-using-nvidia-powerd-on-rtx-5090-laptop-disabled-after-updating-to-linux-kernel-7-0/368706 (2026-05-01 / 2026-06-18)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/966 ("Dynamic Boost feature is unreliable")
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/
- https://gitlab.com/asus-linux/asusctl/-/blob/main/CHANGELOG.md
- https://gitlab.com/asus-linux/asusctl/-/issues/290
- https://gitlab.com/asus-linux/supergfxctl/-/work_items/35
- https://www.phoronix.com/news/Ubuntu-25.04-NV-Dynamic-Boost
- Local measurement: `journalctl -u nvidia-powerd`, `/proc/driver/nvidia/gpus/0000:02:00.0/power`

---

## 7. Contradictions — source X says one thing, Y was measured on this machine

### 7.1 nvidia-powerd "the kernel 7.0 regression is fixed" vs. still present on this machine

| | |
|---|---|
| **Source** | NVIDIA Developer Forums #368706: on an RTX 5090 laptop, moving to kernel 7.0 broke Dynamic Boost, the GPU stayed at 95 W instead of 175 W, with the error `ERROR! Client (presumably SBIOS) has requested to disable Dynamic Boost DC controller`. **2026-06-18: "appears to have been fixed by a kernel update."** |
| **On this machine** | kernel **7.1.5**-1-cachyos, nvidia **610.43.03**, 2026-07-31: **the same error is still printed.** |

**Possible explanations:**
1. **The error message may actually be normal.** The message says "Dynamic Boost **DC**
   controller" — DC = battery. The SBIOS disabling the battery-side controller may be a
   **deliberate design decision**; the AC side may be unaffected.
   The forum user's complaint was not getting 175 W on AC, which is a different symptom.
   The presence of the `Notebook Dynamic Boost: Supported` line supports this reading.
2. **Model difference.** The forum user's machine was not specified; the GU606AX's SBIOS
   may behave differently.
3. **Mode difference.** On this machine the GPU is currently `Hybrid` + `suspended`. While
   the card is asleep nvidia-powerd cannot do anything meaningful. The forum measurement
   was under load.
4. **CachyOS kernel difference.** 7.1.5-1-cachyos is not upstream 7.1.5; it is patched.

**Discriminating test (not performed):** on AC, under a load that wakes the dGPU, read the
actual TGP with `nvidia-smi -q -d POWER`.
It is **striking that `nv_base_tgp = 95` (document 04) is the same number** as the 95 W the
forum user complained about — but `nv_tgp` returns `ENODEV` on this machine, so dynamic TGP
cannot be read anyway. **Open question.**

### 7.2 The ppd documentation says "the platform_profile kernel API is enough" — NOT on this machine

| | |
|---|---|
| **Source** | ppd developer documentation: *"There should not be a need to implement system-specific drivers, as the platform_profile kernel API offers a way to implement system-specific profiles which power-profiles-daemon can consume."* |
| **On this machine** | The aggregate node reports `balanced performance`; `quiet` **is dropped by the intersection**. ppd emulates `power-saver` as `balanced`. **The kernel API is not enough.** |

**Why:** ppd **does not use the per-driver class interface
(`/sys/class/platform-profile/*`) introduced in kernel 6.14.** This machine has two
providers (`asus-wmi` + `SoC Power Slider`) and the right answer sits in the class
interface. **ppd is one release behind.** → this is precisely one of `gud`'s reasons to exist.

### 7.3 "ppd 0.30 brought kernel 6.14 support" — how much did it bring

| | |
|---|---|
| **Source** | OMG!Ubuntu (2025-02-19) and NEWS: "better compatibility with kernel 6.14", "can parse the custom ACPI platform profile" |
| **Reality** | The single concrete change: mapping the `custom` string to `PPD_PROFILE_UNSET`. **There is NO move to the class interface.** The binary's string table confirms this. |

So "kernel 6.14 support" = "it no longer chokes on the new string 6.14 produces", not
"it uses the new capability 6.14 introduced".

### 7.4 The asusctltray README says "GNOME dropped appindicator" — true but incomplete

GNOME Shell **itself** does not support it, correct. But the
`appindicatorsupport@rgcjonas.gmail.com` extension is **installed and enabled** on this
machine and works on GNOME 50.3. → "a tray is impossible on GNOME" is wrong today,
"a tray on GNOME requires an extension" is right.

### 7.5 g-helper-linux's "raw ACPI/WMI over debugfs" — not confirmed on this machine

Documents 01/02: no WMI method-call file, char device, or bound driver was **found** on
this machine; 25 of G-Helper's 63 device IDs are real in the firmware but unreachable from
userspace.
The g-helper-linux README, however, claims the debugfs path (for older models, optional).
**The contradiction is unresolved.** Test: `sudo ls /sys/kernel/debug/asus-nb-wmi/`.

### 7.6 asusd dropped `throttle_thermal_policy` — document 04 still reads it

Since asusctl 6.1.0-rc6 it uses only the `platform_profile` API and does **not write** to
`throttle_thermal_policy`.
Documents 02/04 read this node for **effect confirmation** — **that is correct and
sustainable**, because it is now an independent observation point.
Not a contradiction, but worth dwelling on: upstream's future plan is to **remove this
sysfs entirely.** When that day comes, effect confirmation will need a new channel.
**Fallback plan: read back `/sys/class/platform-profile/<asus-wmi>/profile`.**

---

## 8. Open questions / not measured

1. **The full log of ppd's `performance → power-saver` transition.**
   Run `sudo systemctl stop power-profiles-daemon; sudo /usr/lib/power-profiles-daemon --replace -vv`
   then do `powerprofilesctl set power-saver` and capture the "emulating" / "Failed to write"
   lines. This would settle the INFERENCE in §1.4.
2. **Who writes to the `SoC Power Slider` provider?**
   `choices = low-power balanced performance`, currently `balanced`.
   This could be Intel's Panther Lake driver (`intel_pmc`/`intel-hid`?).
   If `gud` could also write `low-power` there, the aggregate node intersection and the
   quiet problem could be solved from a completely different angle.
   **The highest-payoff open question.**
3. **If `gud` puts a fourth profile into the `Profiles` property**, what does
   `gnome-control-center` do? (gnome-shell skips it, we know that.)
4. **Does `powerProfiles.js` change in `gnome-shell` 51?** The takeover strategy depends on
   this file's behavior; re-extract and compare it on every GNOME upgrade.
5. **Does nvidia-powerd really cause harm on battery (on this machine)?**
   The `runtime_suspended_time` difference was not measured.
6. **Does `After=asusd.service` create an ordering cycle?** (The asusd version of pitfall 8.)
7. **Does `/sys/kernel/debug/asus-nb-wmi/` exist?** (g-helper-linux's claim.)
8. **`S0ix Power Management: Status: Disabled`** — why is it off, can it be turned on, and
   what is its relationship with D3cold behavior?

---

## 9. Complete source list

**power-profiles-daemon**
- https://gitlab.freedesktop.org/upower/power-profiles-daemon (behind Anubis, WebFetch failed)
- https://sources.debian.org/src/power-profiles-daemon/0.30-2/ (the mirror used to read the source)
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/gdbus-org.freedesktop.UPower.PowerProfiles.html
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/power-profiles-daemon-Platform-Profile-Drivers.html
- https://www.omgubuntu.co.uk/2025/02/power-profiles-daemon-0-30-preps-support-for-linux-6-14
- https://www.linuxfromscratch.org/blfs/view/svn/general/power-profiles-daemon.html
- https://tracker.debian.org/pkg/power-profiles-daemon
- https://archlinux.org/packages/extra/x86_64/power-profiles-daemon/
- https://launchpad.net/ubuntu/+source/power-profiles-daemon/+changelog
- https://bugs.launchpad.net/ubuntu/+source/power-profiles-daemon/+bug/2115041 ("Can't recognize custom ACPI platform profile")
- https://github.com/Rongronggg9/power-profiles-daemon (fork with a TLP driver, for reference)

**Kernel / platform profile**
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://patchew.org/linux/20241031040952.109057-1-mario.limonciello@amd.com/
- https://lkml.iu.edu/2411.0/05686.html
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html
- https://lkml.rescloud.iu.edu/2502.3/03556.html (asus-wmi: the quiet → low-power renaming discussion)
- https://lkml.iu.edu/hypermail/linux/kernel/2108.1/06978.html (the first asus-wmi platform_profile patch)
- https://www.phoronix.com/news/Linux-ACPI-Platform-Profile

**tuned**
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://fedoraproject.org/wiki/Changes/TunedReplacesPower-profiles-daemon
- https://github.com/redhat-performance/tuned/blob/master/tuned/ppd/ppd.conf
- https://deepwiki.com/redhat-performance/tuned/3.4-power-profile-daemon
- https://www.phoronix.com/news/Fedora-41-Goes-Tuned-PPD
- https://github.com/nixos/nixpkgs/issues/482325
- https://man.archlinux.org/man/tuned-profiles.7.en

**ASUS ecosystem**
- https://gitlab.com/asus-linux/asusctl · .../blob/main/CHANGELOG.md · .../issues/117 · .../issues/290 · .../issues/23
- https://gitlab.com/asus-linux/supergfxctl · .../work_items/35 · .../issues/92
- https://asus-linux.org/manual/asusctl-manual/ · https://asus-linux.org/manual/supergfxctl-manual/
- https://asus-linux.org/faq/ · https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/
- https://wiki.archlinux.org/title/Asusctl · https://wiki.archlinux.org/title/Supergfxctl · https://wiki.archlinux.org/title/ASUS_Linux
- https://deepwiki.com/flukejones/asusctl/3.2-rog-control-center-gui
- https://deepwiki.com/flukejones/asusctl/4.3-platform-and-power-profiles
- https://bbs.archlinux.org/viewtopic.php?id=301200
- https://github.com/utajum/g-helper-linux · https://g-helper-linux.elevatech.xyz/
- https://github.com/Ichihiroy/ghelper-for-linux
- https://github.com/seerge/g-helper · https://github.com/seerge/g-helper/discussions/1723
- https://github.com/Baldomo/asusctltray · https://github.com/LionelSalesses/AsusLinuxTray
- https://github.com/vijay-prema/asusctl-argos
- https://anarchaeopteryx.bearblog.dev/2026-02-03-asus-bios-nvidia-driver-cachyos/ (G14 + CachyOS + NVIDIA diagnosis, 2026-02)

**GPU / power tools**
- https://github.com/ilya-zlobintsev/LACT · .../blob/master/README.md
- https://www.linuxcompatible.org/story/lact-091-released-amd-rdna3-fixes-nvidia-vf-curve-and-faster-linux-gpu-monitoring/
- https://github.com/pop-os/system76-power/ · https://deepwiki.com/pop-os/system76-power
- https://github.com/AdnanHodzic/auto-cpufreq
- https://linrunner.de/tlp/faq/conflicts.html
- https://www.gamingonlinux.com/2024/09/corectrl-adds-power-profiles-support-for-amd-rx-7600/
- https://wiki.archlinux.org/title/CPU_frequency_scaling

**GNOME / tray**
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator · .../pull/564
- https://github.com/keithvassallomt/status-tray
- https://github.com/iovxw/ksni · https://docs.rs/ksni/latest/ksni/ · https://lib.rs/crates/ksni
- https://lib.rs/crates/tray-icon
- https://github.com/dmy3k/auto-power-profile · https://github.com/eliapasquali/power-profile-switcher
- https://bbs.archlinux.org/viewtopic.php?id=304357 (appindicator + GNOME 48)

**D-Bus / systemd**
- https://dbus.freedesktop.org/doc/api/html/group__DBusBus.html
- https://dbus.freedesktop.org/doc/dbus-specification.html
- https://www.freedesktop.org/software/systemd/man/latest/systemd-inhibit.html
- https://www.freedesktop.org/wiki/Software/systemd/inhibit/
- https://linuxconfig.org/how-to-manage-power-profiles-over-d-bus-with-power-profiles-daemon-on-linux

**NVIDIA**
- https://download.nvidia.com/XFree86/Linux-x86_64/580.126.18/README/dynamicboost.html
- https://download.nvidia.com/XFree86/Linux-x86_64/525.60.13/README/dynamicboost.html
- https://forums.developer.nvidia.com/t/dynamic-power-boost-using-nvidia-powerd-on-rtx-5090-laptop-disabled-after-updating-to-linux-kernel-7-0/368706
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/966
- https://www.phoronix.com/news/Ubuntu-25.04-NV-Dynamic-Boost

**Local measurement commands (to reproduce)**
```bash
strings /usr/lib/power-profiles-daemon | grep -E 'platform.profile|^/sys|epp|hold'
gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/status/powerProfiles.js
gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource \
  /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml
strings /usr/lib/gsd-power | grep -iE 'HoldProfile|power-saver'
strings /usr/bin/gnome-control-center | grep -iE 'PerformanceDegraded|lap-detected'
busctl list | grep -iE 'power|asus|supergfx|nvidia'
powerprofilesctl ; powerprofilesctl list-actions
journalctl -u nvidia-powerd.service -b
cat /proc/driver/nvidia/gpus/*/power
for d in /sys/class/platform-profile/*/; do echo "$d $(cat $d/name) $(cat $d/profile) [$(cat $d/choices)]"; done
```
