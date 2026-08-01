# GU606AX control application — strategy, revision 2

**Machine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME/Wayland · fish
**Measurement base:** `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` (hardware measurements)
**Research base:** `~/Projeler/gu606ax/research/01..09` (~31,000 lines, 2026-07-31)

Revision date: **2026-07-31, night.** This document was written to replace
`00-STRATEGY.md`; its structure was kept and its content corrected against nine
research files and the live measurements taken tonight.

> **Priority rule (unchanged):** measurement > source code > documentation > guess.
> Every `[MEASUREMENT]` tag in this document was taken on this machine between
> 22:45 and 23:05 on 2026-07-31. The `INFERENCE` tag means an unverified inference.

## Independent verification — 2026-07-31 23:20

Before putting this document into force, the seven most expensive claims made by
the research agents were **re-measured** in the main session. All seven held:

| claim | verification |
|---|---|
| the debugfs raw WMI interface is compiled in | inside `asus-wmi.ko.zst`: `asus_wmi_debugfs_io_ops`, `asus_wmi_debugfs_open`, `debugfs_create_dir`, `dev_id`, `ctrl_param`, `DEVS`, `dsts`, `DEVS(%#x, %#x) = %#x` — all present. debugfs is mounted, the directory is `drwx------ root` |
| the custom fan curve is not engaged | `asus_custom_fan_curve`: `pwm1_enable = pwm2_enable = 2` |
| the machine is in turbo on 60 W USB-C | `ACAD type=Mains online=1`, the real source is `ucsi-source-psy-USBC000:001` = 20 V × 3 A; `ttp=1`, `epp=performance` |
| the Aura limit is a data-file limit | the `asusd` binary contains the strings `/etc/asusd/asusd_user_ledmodes.ron`, `BOARD_NAME` and `"the aura_support.ron file has no entry for this model"`; there is no such file in `/etc/asusd/`; `aura_support.ron` has GU603/GU604/**GU605**, but **no** GU606 |
| there is no measurement infrastructure | `turbostat`/`stress-ng`/`perf`/`evtest`/`wev` are not installed; `energy_uj` is mode 400; `perf_event_paranoid = 2` |
| the `ppt_*` contradiction | **Two separate paths, both of them correct:** `/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl` **exists**, mode 644, value 5 · `/sys/class/firmware-attributes/asus-armoury/attributes/ppt_pl1_spl/current_value` → **ENODEV**. The "ENODEV" measurement in the older documents covered only the armoury path |
| the Aura D-Bus path | `busctl tree` → `/xyz/ljones/aura/19b6_2_4` (the `/xyz/ljones/asusd/aura/19b6` of the older documents does not exist) |

**And the reason Quiet disappears now has a name:** the aggregate ACPI node is
the intersection of two providers, and the second provider is Panther Lake itself —

```
platform-profile-0 -> asus-wmi           [quiet balanced performance]
platform-profile-1 -> SoC Power Slider   [low-power balanced performance]
intersection = /sys/firmware/acpi/platform_profile   [balanced performance]
```

`quiet` and `low-power` are two names for the same thing, but the kernel does not
map one onto the other. The `hidden_choices` patch in Phase 8c exists precisely to
close this gap.

Also verified: GNOME custom shortcuts are `@as []` (the ROG key is unbound),
`TCC Offset` cur=3/max=127, `intel-rapl-mmio:0` present,
`intel_uncore_frequency/package_00_die_00` present.

## Phase -1 results — what came back

Raw output: `research/20-phase-minus-1-measurements.md`. What follows is the part
that **invalidates** the rest of the document.

### -1.1 · debugfs raw WMI · **YES** `[MEASUREMENT 2026-07-31 23:37]`

`/sys/kernel/debug/asus-nb-wmi/` exists: `call ctrl_param dev_id devs dsts method_id`.
16 device IDs were queried, and **12 returned a meaningful value**.

**The decoding rule is confirmed** — it matched hwmon exactly on four independent
signals: `supported = v & 0x10000` · `value = v & 0xFFFF`

| ID | name | DSTS | decoded | cross-check |
|---|---|---|---|---|
| `0x00120094` | Temp_CPU | `0x10030` | **48 °C** | `coretemp` read 48 °C at that moment ✔ |
| `0x00110013` | CPU_Fan | `0x1001b` | **2700 rpm** | `acpi_fan1` 2729 ✔ |
| `0x00110014` | GPU_Fan | `0x10018` | **2400 rpm** | `asus fan2` 2400 ✔ |
| `0x00090016` | GPUMuxROG | `0x10001` | **1** | `gpu_mux_mode` 1 ✔ |
| `0x001200D2` | **CORES_CPU** | `0x10804` | **8 and 4** | 8 E-cores (cap 726) + 4 P (cap 1005/1024) ✔ |
| `0x00120098` | GPU_POWER/nv_tgp | `0x10014` | 20 | unit unknown |
| `0x001200A0/A3/C1` | PPT_* | `0x10000` | 0 | present, value zero |
| `0x0012006C` | ChargerMode | `0x10032` | 50 | **not decoded** |
| `0x00110034` | FanHysteresis | `0x0` | — | **NOT SUPPORTED** |
| `0x0012005A` | BatteryDischarge | `0x0` | — | not supported |
| `0x00120097` | Temp_GPU | ENODEV | — | dGPU temperature **absent** (third independent confirmation) |
| `0x001200B0/B1`, `0x00110031` | PPT_CPU*, Mid_Fan | ENODEV | — | absent |

**Two corrections, both against the archive:**

1. **`FanHysteresis 0x00110034` does NOT exist on this BIOS.** r1 §0 and
   `01-g-helper.md` counted it among the "three that are real in firmware but
   the kernel does not expose". DSTS returned `0x0` — no support bit. Even a
   kernel patch would not surface it.
2. **`CORES_* 0x001200D2` EXISTS and can be read.** The same list counted it as
   "inaccessible". It is now a lever readable from userspace — the P/E core count.

→ The scope sentence in §2 is void. `wmi_debugfs` enters Phase 6 as an
**optional backend**; the main path takes no dependency on it (there is no
debugfs API guarantee, `dev_id`/`ctrl_param` are global state → a mutex is
mandatory, and `devs` writes **when it is read**).

### -1.2 · Aura capability table · **SOLVED** `[MEASUREMENT 2026-07-31 23:37]`

```
BEFORE:  SupportedBasicModes = au 1  0                → Static only
AFTER :  SupportedBasicModes = au 5  0 1 2 3 10       → Static Breathe Strobe Rainbow Pulse
```

A nine-line `/etc/asusd/asusd_user_ledmodes.ron` (`device_name: "GU606"`,
`layout_name: "ga401q"`) was enough. Prefix matching worked — DMI is `GU606AX`.

**VISUALLY CONFIRMED** `[2026-08-01 00:0x]` — `asusctl aura effect rainbow-cycle
--speed med` ran and the LEDs really changed. So the limit was asusd's capability
table, not the hardware; a nine-line data file lifted it.

**Phase 3 is effectively done.** It had been planned as two weeks of hidraw
reverse engineering, then cut down to a two-hour timebox, and **it took one
minute.** The remaining work devolves to Phase 1: the `gu aura <effect>` wrapper
and the `XF86Launch4` (Fn+F4) binding. **Phase 8a (hidraw) has completely lost
its trigger** — it only comes back if per-key/addressable effects are wanted.

Persistence: because the file lives under `/etc/asusd/`, it survives an asusd
restart and a reboot. Regression test: if an asusctl update adds GU606 to
`aura_support.ron`, this file becomes redundant but does no harm (the user file
is read **first**).

The CLI syntax was verified on asusctl 6.3.10 — effects live under `aura effect`:
```bash
asusctl aura effect static -c 00ff00
asusctl aura effect breathe --colour ff0000 --colour2 0000ff --speed med
asusctl aura effect rainbow-cycle --speed med
```

### -1.5 · Charge limit · **FREE** `[MEASUREMENT 2026-07-31 23:43]`

60 · 65 · 70 · 75 · 80 · 85 · 90 · 95 · 100 → **all nine stuck**, read-back exact.
There is **no** 60/80/100 lattice. → A **free slider** in Phase 5. The old value (80) was written back.

### -1.3 · Measurement infrastructure · **THRESHOLD DERIVED** `[MEASUREMENT 2026-07-31 23:50]`

```
IDLE    n=12  mean=10.486 W  σ=1.108 W   → 3σ = 3.323 W
LOADED  n=12  mean=39.297 W  σ=4.242 W
```

**`RAPL / PL1` decision threshold = 3.323 W** (5 s window) — this fills in the
`THRESHOLD UNDETERMINED` row of the §8.4 table.

**Correction to K1: `turbostat` was not needed.** The install was cancelled and
the measurement was taken anyway — the critical piece was not the package but
`kernel.perf_event_paranoid = 0` (made persistent in `/etc/sysctl.d/99-gu-perf.conf`).
`rapl-perf` reads all four fields through the perf PMU: `energy-pkg`,
`energy-cores`, `energy-gpu`, `energy-ram`. turbostat stays optional, needed only
in Phase 6 if a C-state/throttle cause has to be identified.

⚠️ **Side finding — live proof of the precondition rule.** The 12 windows under
load form a falling series: `43.9 → 34.9 W`. PL1 reads **110 W** in sysfs, yet the
package settles at ~34.5 W. The limiter is not PL1 — the machine is on
**60 W USB-C PD**. So §8.2 rule 10 (adapter power is recorded with every
measurement) is not a precaution but a **directly measured** necessity on this
machine. The RAPL tests in Phase 6 do not count as valid until they are repeated
with the real adapter.

### -1.4 · Custom fan curve · **WORKS** `[MEASUREMENT 2026-07-31 23:45]`

```
A  (firmware, pwm1_enable=2)    = 2699.4 RPM
B  (aggressive, pwm1_enable=1)  = 4465.4 RPM
A2 (firmware, back)             = 2736.8 RPM
A_ref = 2718.1     delta = +1747.3 RPM     threshold = 8 RPM
→ Outcome::Applied
```

**218×** the threshold. `pwm1_enable=1` is accepted, 16 values go down, and the
fan really changes. **The whole foundation of Phase 4 is sound.**

Two side observations:
- Package temperature is ~49 °C in all three phases (49.5 / 48.8 / 49.3). The
  aggressive curve does not lower the temperature at idle — as expected, the CPU
  is not thermally limited at idle. **The effect metric of a fan curve is RPM,
  not temperature** (the §8.4 table already said so).
- A2's `max` was 4154 RPM — the fan was still spinning down. The EC lag is
  visible to the naked eye; the ≥90 s window rule is right.

---

## Locked decisions — 2026-07-31

The rest of the document is subject to these four decisions. Where there is a
conflict **this section wins**; the affected sections are updated with §K1–K4 notes.

**K1 · The measurement infrastructure will be installed.** `turbostat` (265 KiB)
gets installed and `kernel.perf_event_paranoid` gets lowered. Phase -1.3 stands as
written; the PkgWatt noise floor is measured and the `Applied` threshold derived
from it. Without this decision the three thresholds in §8.4 would stay
`ThresholdUndetermined` forever.

**K2 · ppd will not be taken over — the bridge is permanent.** In §6.2,
**Case A is the permanent solution** and Case B (taking over the bus name) is
**removed from the plan**. Rationale K4: taking it over means *impersonating* ppd,
and then you have to satisfy two different desktop clients at once. Documented
breakage: KDE powerdevil misbehaves because the **order** of the profiles in
`ppd.conf` differs
([NixOS/nixpkgs#482325](https://github.com/NixOS/nixpkgs/issues/482325),
`research/05-ecosystem-competitors.md:740`); the symmetric fragility on the GNOME
side is `powerProfiles.js` destroying the button while the bus name is unowned.
→ The ppd item in Phase 7 is deleted; the `Ownership` property stays.

**K3 · Upstream contribution is part of the plan and runs in parallel.** §10
Phase 8c is no longer a "note for later". Priority order: (1) `hidden_choices`
for `asus-wmi` (~10 lines) — if it lands, `quiet` shows up on the aggregate node
and ppd reaches it by itself, which makes even K2's bridge unnecessary;
(2) an `asus-armoury.h` DMI entry for GU606AX; (3) an asusctl `aura_support.ron`
record. No phase's exit criterion is tied to any of these — the upstream process
takes months.

**K4 · Target desktops: GNOME **and** KDE Plasma.** r2 was written entirely around
GNOME. The research is **complete** → `research/10`–`13`, with the design in
`research/14-desktop-adapter.md`. Five conclusions:

**(a) The adapter is not one layer but four dimensions — and in two of them no
adapter is needed at all.**

| dimension | KDE-specific lines | rationale |
|---|---|---|
| power profile | **0** | both desktops read the same system-bus `org.freedesktop.UPower.PowerProfiles` surface |
| tray (SNI) | **0** | `ksni` with a single `impl Tray`; the watcher is `org.kde.StatusNotifierWatcher` on both sides |
| display (Hz) | ~150 | Mutter DisplayConfig ↔ `kscreen-doctor` — genuinely two backends |
| feedback | ~20 | fdo Notifications on both; on KDE an **optional** `org.kde.osdService` layer on top |

**(b) NO KDE-specific shortcut code WILL BE WRITTEN.** `KdeNativeBackend`
(kglobalaccel) rested on four stacked unverified assumptions — `(ai)` marshalling,
the `getComponent()` path format, the `doRegister` field order, `.desktop` hot
reload — and **all four fail silently**: the call returns OK, you press the key,
nothing happens. In its place: the **XDG GlobalShortcuts portal**, with a floor of
**Plasma 6.5+** (Arch/CachyOS ships 6.7.3 today). This single decision deletes
**~80%** of the planned blind code. **[MEASUREMENT 2026-08-01]** the portal is
**live on this machine today**:
`org.freedesktop.portal.GlobalShortcuts version = 1` → the same code can be tested
on GNOME.

**(c) The blind-code budget is ~75 lines, in three places, and all of it is
marked.** Running the `kscreen-doctor` command (~40, fails loudly), the
`osdService` call (~20, **silent** — the riskiest), the portal `configure()` v2
path (~15). Every backend gets `fn verified(&self) -> bool`, a list of unverified
assumptions at the top of the file, and `tests/kde-verification.md` as the
blind-assumption ledger.

**(d) Plasma will not be installed until the end of Phase 2.** If it were
installed today there would be nothing to test with it. When it is installed, it
will **not** be `plasma-meta` (212 packages / 462 MB, and `drkonqi` drops a
symlink under `systemd-coredump@.service.wants/`, changing **system-wide crash
handling** in the GNOME session too) but a minimal set of 137 packages — and
**a separate `kdetest` user is mandatory**, because `/home` is a separate subvolume
and snapper only covers root. Preferred option: a QEMU VM (zero risk to the metal).
There is **no** portal conflict: `gnome-portals.conf` with `default=gnome;gtk;`
never selects the kde backend.

**(e) The layer rule is structural.** `gud` is root and **cannot reach the session
bus** (no `DBUS_SESSION_BUS_ADDRESS`/`WAYLAND_DISPLAY`). Display, shortcuts, the
portal and the OSD move into `gu agent` (systemd --user); `gud` keeps only sysfs +
listening to ppd + the optional `ksni`. **The r2 §Phase 5 sentence "the portal
client lives in the GUI" is wrong** — a portal shortcut only works *while the
registering process is alive*, and the GUI gets closed.

---

## 0. The state of the machine tonight — the case for this revision in one screenful

```
profile (asus-wmi)   = performance      ttp = 1        epp = performance
profile (SoC slider) = performance      aggregate node = performance
power source         = ACAD type=Mains online=1
                       BUT the real source: ucsi-source-psy-USBC000:001
                       20 V × 3 A = 60 W USB-C PD
battery              = 81%, "Not charging", limit 80
fans                 = acpi_fan1 2698 rpm · asus fan1 2600 · asus fan2 2300
dGPU                 = suspended (D3cold)
pwm1_enable = 2, pwm2_enable = 2   →  custom fan curve NOT engaged at all
GNOME custom shortcuts = @as []    →  ROG key and Fn+F4 sit unbound
```

The machine is idle, plugged into a 60 W USB-C charger, **on the turbo profile**,
the fans are spinning and the battery is not charging. On Windows, G-Helper would
keep this machine in Silent and the fans would be at zero RPM. **What is missing
is not a control panel — it is this behaviour.**

This single measurement determined the phase order (see §4 and §10).

---

## 1. Assumptions the research changed

Heaviest first. "Old belief" = `00-STRATEGY.md` r1 and/or the
`~/Masaüstü/GU606AX/` documents.

| # | Old belief | New reality | Source |
|---|---|---|---|
| 1 | **"There is no free DEVS/DSTS on Linux, that is a ceiling"** (r1 §0) — the entire scope rested on this | **WRONG. Measured 2026-07-31 23:37 — the interface exists and works** (§Phase -1 results). Mainline `asus-wmi.c` calls `asus_wmi_debugfs_init()` unconditionally: `/sys/kernel/debug/asus-nb-wmi/{dev_id,ctrl_param,method_id,devs,dsts,call}`. **[MEASUREMENT]** the interface is compiled into the installed module: the strings `asus_wmi_debugfs_io_ops`, `asus_wmi_debugfs_open`, `debugfs_create_dir`, `dev_id`, `ctrl_param`, `DEVS`, `dsts`, `DEVS(%#x, %#x) = %#x` are present inside `asus-wmi.ko.zst`. `CONFIG_DEBUG_FS=y`, the module is loaded, debugfs is mounted rw. The directory was listed: `call ctrl_param dev_id devs dsts method_id`; of the 16 device IDs, **12 returned a meaningful DSTS**. Its limit is real but narrow: at most 2 dword arguments | 01 §12–13; `asus-wmi.ko.zst` via `strings` **[MEASUREMENT]**; `utajum/g-helper-linux` "Raw WMI Mode" |
| 2 | `pwmN_enable`: **2 = custom curve engaged, 1 = firmware** | **EXACTLY BACKWARDS.** `fan_curve_enable_show()`: `if (data->enabled) out = 1`. 1 = custom curve ON, 2 = firmware/automatic, 3 = re-read factory + turn off. The hwmon ABI says the same. **[MEASUREMENT]** on this machine `pwm1_enable = pwm2_enable = 2` → the custom curve is **not engaged at all**; every curve observation in the documents was built on this wrong assumption | 03 §4.2; 08 §5.4; kernel `asus-wmi.c` |
| 3 | The fan duty lattice is **`floor(percent × 255/100)`** | **Wrong direction.** On read the kernel does `raw = 255·pct/100` (floor); on write, `pct = 100·raw/255` (floor). The floor lattice is **unstable** on a round trip: 95 of the 101 percent values shift downwards (130→50%→127). The stable lattice is **`ceil(percent × 255/100)`** = floor+1, stable for 101/101. So the old rule explains "the curve walking downwards" but does not **prevent** it | 03 §4.3; 08 §5.4 |
| 4 | `HoldProfile` is **a lock against the user's GNOME button** (r1 §6 Phase 1, pitfall 7) | **The mechanism cannot do that.** (a) GNOME Shell 50.3's `powerProfiles.js` never calls `HoldProfile`; it always writes `ActiveProfile`; (b) when ppd sees a user-originated set it runs `release_all_profile_holds()` → gud's hold drops along with the rest; (c) only `performance` and `power-saver` can be held. HoldProfile is a layer against **other applications**, not against the user | 05 §1.7, §4; `powerProfiles.js` extracted with `gresource` |
| 5 | ppd fails to reach quiet only because of the intersection | **It goes deeper:** in ppd 0.30's `ppd-driver-platform-profile.c`, if `low-power`/`quiet` is missing from choices it sets `has_low_power=FALSE` and **writes `balanced`** to ACPI for power-saver; if it is already balanced it takes the `"already there"` path and **writes nothing at all**. Even if the intersection were fixed, ppd would not go to quiet | 05 §1.3–1.4 |
| 6 | `/etc/asusd/asusd_user_ledmodes.ron` **no longer exists** | **It is alive.** **[MEASUREMENT]** the installed `asusd` binary contains the strings `/etc/asusd/asusd_user_ledmodes.ron` and `BOARD_NAME`; the code loads this file **before** `aura_support.ron`. What got confused was the distinction between `aura_19b6.ron` (a state file, asusd overwrites it) and this one (a capability file, asusd only reads it). **[MEASUREMENT]** the file is **not there at all** in `/etc/asusd/` → this path had **never been tried** | 02, 04, 07 (three independent sources); `strings /usr/bin/asusd` **[MEASUREMENT]** |
| 7 | Aura being limited to a single mode is a **hardware limit** | **A data-file limit — SOLVED 2026-07-31 23:37.** With a nine-line `asusd_user_ledmodes.ron`, `SupportedBasicModes` went `[0]` → `[0,1,2,3,10]`. The asusd log: `"the aura_support.ron file has no entry for this model"` → fallback `basic_modes: vec![Static]`. **[MEASUREMENT]** `/usr/share/asusd/aura_support.ron` contains GU603/GU604/GU605 but **not GU606**. That is exactly what `SupportedBasicModes = [0]` is | 04 §1; 07 §3 |
| 8 | The Aura D-Bus object is `/xyz/ljones/asusd/aura/19b6` | **[MEASUREMENT]** the real path is **`/xyz/ljones/aura/19b6_2_4`**. Queries against the old path return "Unknown object" — some of the measurements taken as "asusd is not answering" may be exactly this | `busctl --system tree xyz.ljones.Asusd` **[MEASUREMENT]** |
| 9 | `DirectAddressingRaw` is dead = the hardware lacks the capability | **An asusd bug.** On the `write_effect_block()` path asusd does **not pad** the packets and sends `5d bc 00` as init; G-Helper uses `5d bc 01` + 50 ms on modern devices. On top of that, G-Helper has put GU606 on its `IsNoDirectRGB()` list → `0xBC` simply **does not exist** on this hardware. The correct path is `0xB3` static + `0xB5` | 04 §7; 01 §7 |
| 10 | `ppt_pl1_spl` and its siblings are **ENODEV, dead** | True only for the **asus-armoury path**; the cause is a missing DMI whitelist entry (`dmesg`: `"No matching power limits found for this system"`). **[MEASUREMENT]** under `/sys/devices/platform/asus-nb-wmi/`, `ppt_pl1_spl`, `ppt_pl2_sppt`, `ppt_fppt`, `nv_dynamic_boost` and `nv_temp_target` are **present and mode 644** (root can write). The unit of their values is unknown (5, 5, 5, 5, 75 — they cannot be watts) | 03 §3; 07 §2; 08 §2 **[MEASUREMENT]** |
| 11 | `GPU_POWER 0x00120098` is an ID the kernel does not expose | **Wrong.** `0x00120098 = ASUS_WMI_DEVID_DGPU_SET_TGP` is defined in mainline and wired to the `nv_tgp` attribute. The reason for ENODEV is once again the DMI table. The ones genuinely absent from mainline are `FanHysteresis 0x00110034` and `CORES_* 0x001200D2/D3/D4` | 07 §2; kernel `asus-wmi.h` |
| 12 | The dGPU has **no temperature sensor** | Not in hwmon (correct), but **NVML has one**: temperature, instantaneous power, enforced/default/max limits, throttle counters. Reading it, however, **wakes the card**. The accurate phrasing: "no hwmon, but NVML, and NVML wakes the card" | 07 §5 |
| 13 | RAPL = a single node (`intel-rapl:0`) | **[MEASUREMENT]** there are six powercap zones: `intel-rapl:0`, `:0:0`, `:0:1`, `:0:2`, **`intel-rapl-mmio:0`**, `intel-rapl-mmio:0:0`. The MMIO tree was added to the kernel for exactly the "the BIOS sets a lower limit through MMIO" scenario — the most likely explanation for "the write stuck but had no effect" | 08 §2.1–2.2 **[MEASUREMENT]** |
| 14 | The `asus` hwmon is the right place to read fans | **`acpi_fan` is 100× better.** **[MEASUREMENT]** tonight: `acpi_fan/fan1_input = 2698`, `asus/fan1_input = 2600` — the same fan. asus-wmi masks the WMI value with 0xffff and multiplies it by 100; in 375/375 samples `asus = floor(acpi/100)·100`. Noise floor: acpi 6.7 RPM, asus ≥ 28.9 RPM | 08 §2.5 |
| 15 | The aggregate node **always** reads `custom` (03 §10) | **It depends on the moment.** **[MEASUREMENT]** tonight the aggregate node reads `performance`, because both providers are on performance. `custom` is returned only when the providers **diverge**. Rule: **never trust the value** of the aggregate node; use it only as an event source | 03 §2; **[MEASUREMENT]** |
| 16 | The Fn+F5 profile cycle works | Fn+F5 **never reaches evdev**; it is cut off at two layers: `hid-asus` catches 0xAE at the HID level in `asus_raw_event()` (`return -1`), and `asus-wmi` turns it into `platform_profile_cycle()` in `handle_event_code()`. It cannot be captured; only its **result** can be watched. By contrast, **the ROG key, Fn+F4 and Fn+←/→ do reach the compositor and nobody consumes them** | 09 §A.9, §B.2–B.3 |
| 17 | Reading the fan curve back verifies the firmware | **It comes from the driver's RAM cache** (`fan_curve_show → data->percents[]`). The only read that reaches firmware is `fan_curve_get_factory_default()`, and it is triggered only on `pwmN_enable=3` / boot / module load. A "write and read ten times, zero drift" test **passes no matter what** | 03 §4.2 |
| 18 | A profile change does not touch the fan curve | **Every** profile change sets `custom_fan_curves[CPU/GPU/MID].enabled = false`; even writing a single curve point does the same. The curve has to be **re-enabled** after every profile change | 03 §4.2 |
| 19 | asusd can write PPT | **It never will be able to.** The only thing that turns on asusd's `Tuning.enabled` flag is the `ppt_enabled` firmware attribute, and that does **not exist at all** in mainline asus-armoury. D-Bus returns success; nothing reaches sysfs | 07 §3; asusctl issue #149 |
| 20 | The asusctl repository is on GitLab | **It moved to GitHub on 2026-06-02**: `github.com/OpenGamingCollective/asusctl` (6.3.11, 2026-07-29). The GitLab HEAD was frozen at 6.3.8. The installed package is 6.3.10-1 but the binary calls itself **v6.3.9** | 02 §1.1; 09 §D.1 |
| 21 | The measurement infrastructure is ready | **[MEASUREMENT]** `turbostat`, `stress-ng`, `perf`, `evtest`, `wev` — **none of them are installed**; `energy_uj` is mode 0400; `kernel.perf_event_paranoid = 2`. Which means that today **no CPU power lever can honestly say `Applied`**. Also, "linux-tools" is not a package but a **group**; the only package needed is `turbostat` (265 KiB) | 08 §2.9–2.10, §3.5 **[MEASUREMENT]** |

---

## 2. Goals and non-goals (the corrected version of r1 §0)

**Goal:** a single owner that uses every real lever on this machine correctly,
without conflicts and with **its effect measured**; and G-Helper behaviour that is
**felt in daily use**.

**Non-goals:**
- Code parity with G-Helper (the same thing menu for menu).
- Levers that need a kernel patch (the PPT/TGP DMI table) — **not on the main
  path**, but no longer "out of scope" either: the §10 Phase 7 upstream item.
- MUX / Ultimate mode. The risk is real (a black screen), the benefit imaginary.

**The old ceiling sentence in §0 is withdrawn.** The claim "DEVS/DSTS cannot be
done from userspace" is true as far as `/sys/bus/wmi` goes, but **it was looking
in the wrong place**: the debugfs interface sits compiled into the installed
module. Verification is **a single root command**:

```bash
sudo ls -l /sys/kernel/debug/asus-nb-wmi/
```

Until this command has been run, the scope sentence of §2 **cannot be rewritten**.
That is item 1 of Phase -1.

---

## 3. The main thesis: ownership — corrected

Today there are **six** things writing to the same nodes (r1 said five; `gsd-power`
was missing):

```
asusd · power-profiles-daemon · supergfxd · nvidia-powerd
asus-ppd-izle · asus-profil-oto(udev) · gsd-power (HoldProfile on critical battery)
```

**[MEASUREMENT]** the bus owners tonight:
`org.freedesktop.UPower.PowerProfiles` + `net.hadess.PowerProfiles` → ppd (pid 2421);
`xyz.ljones.Asusd` → asusd (1011); `org.supergfxctl.Daemon` → supergfxd (836);
and a `gdbus` (2544) alive inside `asus-ppd-izle.service`.

The thesis stands — **there is no owner, the last writer wins** — with two
corrections:

1. **The "single owner" goal does not mean "own it right now".** Ownership is
   taken over area by area, and `gud` **does not write** to an area it has not
   taken over (the `Ownership` property).
2. **Replacing ppd is not mandatory, but getting by with HoldProfile is
   impossible.** There are two consistent options, and the middle ground hurts
   the user (§6).

---

## 4. The chosen lens — and the alternatives that were rejected

Three independent strategy proposals came in. All are technically sound; they
diverge in **ordering**. The winner and the reasoning:

### Winner: the **"the user's daily life" lens** (proposal 3)

Thesis: *what makes G-Helper missed is not a control panel; it is switching mode
with one key and getting feedback, a correct power-source model, and the display
not staying at 240 Hz on battery. All three can be delivered inside the user
session, with zero new root code, by the end of the first week.*

**Why it won:** the live measurement in §0 confirms it. Right now the machine is
on a 60 W USB-C source, on the turbo profile, with the fans spinning — a problem
no daemon architecture can solve but a three-line power-source rule can. And
**[MEASUREMENT]** the root bridge (`asus-ppd-izle`) **is working** tonight, so the
road to quiet is open today.

### Ideas grafted in

**From proposal 2 (the devil's advocate) — every technical correction was taken.**
Proposal 2 won every technical contradiction because its claims were sourced from
kernel code + measurement: the `pwmN_enable` semantics, the `ceil` lattice,
`poll(POLLPRI)` as the event source, removing the writable D-Bus properties, the
5th enum state, fixing the regression asserts. Also, **Phase -1 (five cheap
measurements) was moved to the very front** — the highest return/cost part of the
whole plan.

**From proposal 1 (rewrite nothing) — the entire reuse and licensing architecture
was taken.** The measured crate costs and the licence wall are in §5.

### Open contradictions and how they were settled

| # | Contradiction | Decision | Rationale |
|---|---|---|---|
| C1 | **When is `gud` born?** Proposals 1 and 2: Phase 1, first thing. Proposal 3: Phase 4 | **Proposal 3 won.** `gud` is born in Phase 4 | `asus-ppd-izle` **[MEASUREMENT]** works today and delivers quiet; the one job of `gud` that nothing else can do (re-enabling the fan curve after a profile change) **does not exist until the fan curve exists**. Writing the daemon earlier produces architecture, not delivery |
| C2 | **ppd: take it over, or live alongside it?** Proposals 1 and 2: take it over (mask + bus name). Proposal 3: live with the bridge | **Both get done, but the takeover is OFF BY DEFAULT and late-phase** | GNOME Shell 50.3: `this.visible = this._proxy.g_name_owner !== null`. If the takeover is left half-finished, the power-mode button does not **look** broken — it **vanishes**, and it is the only working interface the user has. The takeover becomes a capability, not a precondition |
| C3 | **Aura: the RON file, the `rog_aura` crate, or hidraw?** | **All three, in order.** RON in Phase 3 (2 hours, a hard timebox) → if that fails, the `rog_aura` git dependency → if that is not enough, hidraw | Not a contradiction but a cost ordering. The RON attempt is 9 lines; **[MEASUREMENT]** the file does not exist at all, so it was never tried |
| C4 | **Phase order: telemetry or the fan curve first?** r1: Phase 2 telemetry, Phase 3 curve. Proposal 2: telemetry **has to** come first | **Proposal 2 won** | Verifying the curve's effect *is* telemetry (`acpi_fan`, a ≥90 s window, a 23.2 s EC lag). An editor written without telemetry cannot see its own output |
| C5 | **Should `rog_platform` / `rog_profiles` be borrowed?** | **No** (proposal 1) | The measured cost is **+26 crates** (rusb, libusb1-sys, nvml-wrapper, tokio, darling, cc), and `RogPlatform::new()` **hard-codes** `pp_path` to `/sys/firmware/acpi` — writing quiet, which is the project's whole reason for existing, is **impossible** with this crate |
| C6 | **The tray icon** is in r1 Phase 2 | ~~Removed~~ → **CONDITIONALLY ACCEPTED** (post-§K4) | The old rationale (libayatana GTK3) only held for the **Python/GTK4 path**; `ksni` 0.3.6 is pure Rust on zbus 5, with **no** GTK dependency. **[MEASUREMENT 2026-08-01]** `org.kde.StatusNotifierWatcher` is owned on this machine — and the owner is **gnome-shell** (`:1.117`) → the SNI code can be tested on GNOME **today**, without installing KDE. Decision: inside `gud`, switched on by configuration, **off by default**, never the primary interface |

---

## 5. The stack and the **reuse decision**

### 5.1 The stack (unchanged from r1)

| layer | choice | reason |
|---|---|---|
| core + daemon | **Rust** (`gu-core`, `gud`) | hidraw/ioctl, timing, a single binary |
| D-Bus (server) | **`zbus` 5.18** | in zbus 5, `SignalContext→SignalEmitter`, `ConnectionBuilder→connection::Builder` — the zbus 3/4 examples out on the internet **will not compile** |
| polkit | **`zbus_polkit` 5.0** | its dependency is `zbus ^5.0`, compatible with 5.18. Subject: **`Subject::new_for_message_header`** (`new_for_owner` is open to TOCTOU) |
| CLI | **Rust** (`gu`) | runs without a daemon in Phases 1–3 |
| GUI | **Python + PyGObject** (GTK4 4.22 + libadwaita 1.9) | already installed; the D-Bus client is **`Gio.DBusProxy`** (not dbus-python): the same `GMainContext` as GTK, a ready-made property cache, and with `gi.events.GLibEventLoopPolicy` Gio async can be `await`ed directly |

### 5.2 What to borrow — with measured costs

| what | decision | measured cost / rationale |
|---|---|---|
| **`rog_aura`** (git dep, `tag = "6.3.11"`) | **TAKE** | `+9 crates` (103→112). In return, ~3170 lines of types + protocol. Verified: `<[u8;17]>::from(&AuraEffect)` for Breathe red→blue = `5d b3 00 01 ff 00 00 eb 01 00 00 00 ff 00 00 00 00`. ⚠️ `default-features = false` is **broken upstream** (`error.rs` uses `ron::Error` unconditionally) — leave it on default features |
| `rog_platform`, `rog_profiles` | **DON'T TAKE** | `+26 crates` (112→138): rusb, libusb1-sys (a system libusb dependency), nvml-wrapper, tokio, darling, cc. `pp_path` is hard-coded and the fields are private. On top of that, `CurveData::write_to_device()` **swallows** its final step with `.ok()` and still returns `Ok(())` — precisely the error `Outcome` exists to catch |
| `rog-dbus` | **DON'T TAKE** | its `Cargo.toml` has `asusd = { path = "../asusd" }` — taking the client proxies means compiling **the entire daemon** |
| **`nvml-wrapper` 0.12** | TAKE (via dlopen) | dGPU telemetry; nvidia is not in hwmon and never will be |
| **`notify-rust` 4.18** | TAKE | `org.gnome.Shell.ShowOSD` is closed off behind a three-name allow-list; there is no layer-shell in `libmutter-18` |
| `udev` 0.9, `nix` 0.31, `inotify` 0.11 | TAKE | node resolution, hidraw ioctl, watching |
| the `powercap` crate (0.3.5) | **DON'T TAKE** | docs: "Library for **READING** powercap files", last updated 2022-01-01, **no write support**, no `intel-rapl-mmio`. 60 lines of your own code is more accurate |
| `hidapi` | DON'T TAKE | `Outcome::Rejected(errno)` needs the raw errno and hidapi swallows it. `nix` + a direct ioctl instead |

### 5.3 The licence wall — written into the architecture (entirely absent from r1)

| project | licence | what may be taken |
|---|---|---|
| asusctl, supergfxctl | **MPL-2.0** (per file) | **Code may be taken**: it can be linked, and files can be copied (with the header preserved, under `src/vendor/`). `cargo vendor` satisfies the MPL source-availability obligation by itself |
| OpenRGB | **GPL-2.0** | ⛔ **FACTS only** |
| seerge/g-helper, utajum/g-helper-linux, Traciges/Ayuz | **GPL-3.0** | ⛔ **FACTS only** |

"Facts" = byte tables, device ID lists, `MSC_SCAN` codes, protocol sequences,
architectural ideas. **Not one line of code is taken** — a single function copied
from a GPL project drags the whole project into GPL.

---

## 6. Ownership and conflict architecture

### 6.1 Area-by-area ownership table (target state, phase by phase)

| area | today | Phases 1–3 | Phases 4–6 | Phase 7 (optional) |
|---|---|---|---|---|
| platform profile | ppd + asus-ppd-izle | ppd + bridge, wrapped by `gu` | **gud** (bridge retired) | gud takes over the ppd name |
| EPP | ppd + asus-profil-oto | ppd + `gu` | **gud** | gud |
| fan curve | nobody (off) | — | **gud** | gud |
| Aura | asusd | asusd, wrapped by `gu` | asusd or gud | gud |
| charge limit | asusd | asusd | asusd | asusd |
| GPU mode | supergfxd | supergfxd | supergfxd | **supergfxd (permanent)** |
| display Hz | nobody | **`gu`/GUI (session)** | session | session |
| keys | nobody | **gsettings + `gu`** | + portal | + portal |

The `Ownership` D-Bus property publishes this table at runtime.
**`gud` does not write to an area it has not taken over.**

### 6.2 How to live with ppd — three cases, two of them legitimate

**Case A (Phases 1–3, the default):** ppd lives, the `asus-ppd-izle` bridge
delivers quiet, and `gu` writes `ActiveProfile` to ppd. The GNOME button works.
⚠️ **The bridge is fragile:** a shell script plus a `gdbus monitor` pipe; if ppd
restarts, the pipe breaks and the service **goes silently useless** (`is-active`
stays green). That is why a **health check is mandatory** in `gu status`: write
power-saver to ppd and check whether `throttle_thermal_policy == 2` — do not go by
whether the service is up.

**Case B (Phase 7, OFF by default):** `systemctl mask power-profiles-daemon`, and
`gud` takes both the `org.freedesktop.UPower.PowerProfiles` **and**
`net.hadess.PowerProfiles` names with `ReplaceExisting|AllowReplacement`, then
implements the ppd contract exactly (2 methods, 1 signal, 7 properties, 101 lines
of XML). power-saver → **`quiet`** on the asus-wmi class node.
- **Obey GNOME's three-profile lattice:** publish exactly
  power-saver/balanced/performance in the `Profiles` property. GNOME **silently
  skips** any profile that is not in `PROFILE_PARAMS`, and
  `menuEnabled = size > 2`. The ASUS-specific Quiet is mapped **underneath**
  "power-saver", not as a fourth profile.
- **`ActiveProfileHolds` is genuinely implemented**, and gud's own automation is
  published as a hold (`ApplicationId`, `Reason`) — gnome-control-center shows
  this, which settles the "silent automation" complaint up front.
- **`gsd-power` is the sixth writer:** when the battery goes critical it calls
  `HoldProfile('power-saver')`, and on this machine
  `power-saver-profile-on-low-battery = true`.

**Case C (forbidden):** masking ppd without taking its bus name. The power-mode
button **disappears entirely**. This is the one option that harms the user.

### 6.3 Invariant conflict rules

1. **`Conflicts=asusd.service` MUST NOT BE WRITTEN.** systemd would stop asusd,
   and the Aura state, the keyboard power zones, the charge limit and the
   asus_armoury D-Bus objects would all go with it. The gradual-takeover thesis
   is cancelled by that one line. `Conflicts=` is only for **real** competitors
   such as ppd/tuned/tlp (and even then only in Phase 7).
2. **`gud`'s own name** is taken with `DO_NOT_QUEUE`, and `ALLOW_REPLACEMENT` is
   **not** granted — a free mutex that keeps out a second gud instance.
3. **`After=dbus.service`.** `After=power-profiles-daemon.service` **must not be
   written**: ppd's unit contains `After=multi-user.target display-manager.target`,
   and combined with `WantedBy=multi-user.target` this closes an ordering cycle
   that **silently deletes** the service (the root cause of the failure measured
   on 2026-07-30).
4. **Do not try to win the fight — try to report it.** A change coming from
   outside is reported as `Reverted { culprit }`; exponential backoff, and if
   3 attempts do not fix it, freeze and show red in the GUI.
5. **supergfxd is never touched** — permanently. It is the owner of the GPU-mode
   area.

### 6.4 `gud.service` — the four lines that break it silently

```ini
PrivateDevices=false          # otherwise /dev/hidraw* and /dev/input disappear
ProtectKernelTunables=false   # otherwise /sys is read-only
ReadWritePaths=/sys
RestrictAddressFamilies=AF_UNIX AF_NETLINK   # otherwise udev monitor gets EAFNOSUPPORT
DevicePolicy=closed
DeviceAllow=char-input r      # if an evdev reader is added
```

In `asusd.service` the first two are set that way **on purpose**. Anyone who
blindly copies a hardening template will "fix" them and leave the daemon useless.
**The Phase 4 exit criteria must include "the tests pass with hardening enabled".**

⚠️ **Packaging pitfall:** `/etc/makepkg.conf.d/rust.conf` sets
`RUSTFLAGS="-C target-cpu=native"` (so the package only runs on Panther Lake) and
`check` is enabled in `OPTIONS` → unless the tests that touch hardware are
separated out with `#[ignore]` + `--test-threads=1`, **building the package
changes the machine's profile**.

---

## 7. Repository layout

```
~/Projeler/gu606ax/            (git, branch: main)
  00-STRATEGY.md               this document (r2)
  research/                    01..09, archive — never shortened
  Cargo.toml                   workspace
  crates/
    gu-core/                   node resolution, write-verify, sensors, thresholds, hidraw
    gu-cli/                    `gu` — the only output of Phase 1
    gud/                       system daemon + D-Bus              (Phase 4)
  gui/                         Python + PyGObject                 (Phase 5)
  paket/                       systemd unit, polkit policy, udev, .desktop
  tests/                       regression suite + measurement harness
    gu-load.c                  AVX2-FMA load generator (via make, Cargo does not see it)
    gu-harness.py              A/B/A runner
    p1..p6                     protocol scripts
  vendor/                      MPL-2.0 file copies (header preserved)
```

---

## 8. The core contract — `gu-core`

### 8.1 `Outcome` — five states (r1 had four)

```rust
enum Outcome {
    /// written, read back, EFFECT measured with a delta above the threshold
    Applied { effect: Effect },
    /// written, read back, effect measured and it stayed BELOW the threshold
    WrittenNoEffect { effect: Effect },
    /// written, read back, but the effect COULD NOT BE MEASURED
    WrittenEffectUnmeasurable { reason: MeasurementBlocker },
    Rejected(i32),                  // errno: ENODEV 19, EACCES 13, ENOTSUP 95
    Reverted { culprit: String },   // written, then somebody else overwrote it
}

struct Effect {
    metric: &'static str,   // "acpi_fan1_rpm" | "pkg_watt" | "mean_mhz" | "ttp"
    a_mean: f64,            // mean of the A phases (drift cancelled out)
    b_mean: f64,
    delta: f64,
    threshold: f64,         // from the §8.4 table
    n_repeats: u32,
}

enum MeasurementBlocker {
    NoInstrument,           // there is no dGPU temperature sensor
    NoPermission,           // energy_uj 0400, perf_event_paranoid=2
    PreconditionUnmet(String),  // "60 W adapter", "dGPU suspended", "no turbostat"
    ThresholdUndetermined,  // the noise floor was never measured for this lever
}
```

**Why the fifth state is mandatory:** with today's four, gud ends up reporting
*"I am not root / the adapter is 60 W / the dGPU is asleep, which is why I saw no
effect"* as `WrittenNoEffect`. That is **one level worse** than the
`asus-profil-oto` mistake the documents warn about (logging the intent).
**[MEASUREMENT]** today no CPU power lever can say `Applied` — it is
`ThresholdUndetermined`.

### 8.2 Invariants (r1's four + six new)

1. **Resolve the node by `name`/identity on every access.** `platform-profile-N`,
   `hwmonN`, `hidrawN`, `cooling_deviceN`, `constraint_N` — they all move.
   **[MEASUREMENT]** tonight `platform-profile-0 = asus-wmi` (the opposite of the
   example in the documentation); `hidraw3 = 0b05:19b6` but `hidraw0/1/2` are the
   Logitech receiver — pull the receiver out and Aura shifts.
   **No index is ever cached. There are no fixed paths.**
2. ppd/asusd write first, you write after.
3. EPP is applied **independently** of the profile.
4. **Verify the EFFECT, not the value** — and the measure of the effect differs
   from lever to lever (§8.4).
5. 🆕 **The fan duty lattice is `ceil(percent × 255/100)`**, the canonical state
   is kept as a **percent**, and raw pwm is never persisted. This makes "the
   curve walking downwards" mathematically impossible.
6. 🆕 **No write-back through the aggregate ACPI node.** Any code that
   read-modify-writes its value breaks the moment the providers diverge and it
   returns `custom` (`custom` cannot be written, -EINVAL). The aggregate node is
   **an event source only**.
7. 🆕 **A RAPL write goes to both the `intel-rapl:*` AND the `intel-rapl-mmio:*`
   trees**, with the constraint index resolved through `constraint_N_name`; then
   both are read back.
8. 🆕 **Read the fan from the `acpi_fan` hwmon**, and fall back to `asus` only
   when you must (for the GPU fan `asus` is unavoidable, and there the threshold
   is three times higher).
9. 🆕 **No waking the dGPU.** Before every NVML call,
   `/sys/bus/pci/devices/0000:02:00.0/power/runtime_status` is read; if it says
   `suspended` the call is not made →
   `WrittenEffectUnmeasurable(PreconditionUnmet("dGPU suspended"))`.
10. 🆕 **A precondition checker.** Every measurement record carries **adapter
    power**, the active profile, the dGPU `runtime_status` and `loadavg` as
    mandatory fields; without them the measurement is invalid. Reason:
    **[MEASUREMENT]** the machine is on "AC" but on 60 W USB-C PD — a 110 W PL
    test is **meaningless** with this adapter.

11. 🆕 **Desktop detection is NOT done with `XDG_CURRENT_DESKTOP` but with a
    D-Bus name probe.** The question is not "who you are" but "what is there":
    is `org.gnome.Mutter.DisplayConfig` present, is `org.kde.KWin` present, which
    version does the portal report. `NameOwnerChanged` is listened to and the
    choice re-made. An unsupported feature does not raise an error, it is
    **silently hidden** — the single exception being that when the user asks for
    it explicitly, the reason plus a one-line fix is shown.
12. 🆕 **Only `XF86Launch1..4` as shortcut triggers.** `_EVDEVK` keysyms quietly
    turn into an empty shortcut on KDE.
13. 🆕 **Refresh rate is mHz (`u32`) everywhere.** Mode ids never cross the
    backend boundary and are never written into persistent configuration — what
    gets stored is the `(w, h, mHz)` triple. Reason: a GNOME mode id is a literal
    string, KDE's is numeric and `qRound`ed.

Additional (kept from r1): AC state is filtered with `type=Mains` — **but that is
not enough**, see §8.3. GPU probing does not use `nvidia-smi`; PCI vendor `0x10de`
is scanned instead.

### 8.3 🆕 The power source — **three-state** (r1 had two)

```
AC_STRONG : ACAD Mains online=1  AND  (no USB-C PD  OR  PD >= 100 W)
AC_WEAK   : ACAD Mains online=1  BUT  USB-C PD < 100 W        ← tonight: 60 W
BATTERY   : ACAD online=0
```

Power is computed from `ucsi-source-psy-*/voltage_max × current_max`.
Each state gets **its own remembered profile** (the `performance_<source>`
pattern, G-Helper 9.7). The user never sees a separate "AC profile" screen; the
choice is learned.

This one rule closes the live bug in §0 (turbo on 60 W).

### 8.4 🆕 Effect confirmation — instrument and threshold per lever

| lever | instrument | decision threshold (30 s window) | note |
|---|---|---|---|
| profile | `throttle_thermal_policy` 0/1/2 | instant, no threshold | free, needs no load |
| EPP | read-back of 16 policies | instant, no threshold | |
| fan curve | `acpi_fan/fan1_input` | **8 RPM** (σ=6.7 → 3σ@5s=20, over √6) | window **≥ 90 s** (EC lag 23.2 s) |
| GPU fan | `asus/fan2_input` | **36 RPM** | 100 RPM quantisation |
| package temperature | `coretemp/temp1_input` | 0.4 °C (settled) / 2.5 °C (under load) | |
| mean frequency | 16× `scaling_cur_freq` | **130 MHz** | |
| RAPL / PL1 | perf PMU `power/energy-pkg` | **3.323 W** (3σ, idle σ=1.108 W) `[MEASUREMENT]` | window ≥ 60 s (τ=27.98 s); recording the adapter is **mandatory** |
| uncore | `current_freq_khz` | THRESHOLD UNDETERMINED | 0400 |
| dGPU power | NVML | THRESHOLD UNDETERMINED | the card is asleep |

**A/B/A statistics:** `A_ref = (A1+A2)/2` (linear drift cancelled),
`delta = B − A_ref`, at least 3 repetitions, median. The measured `|max|` error of
a single A/B/A: 5.40% for throughput.

⚠️ **Three thresholds are undetermined** because `energy_uj` is 0400,
`/dev/cpu/*/msr` is 0600, `perf_event_paranoid=2`, and `turbostat` is not
installed. That is item 3 of Phase -1. There is a third energy path that never
appeared anywhere in the corpus: **the RAPL perf PMU**
(`/sys/bus/event_source/devices/power/`, `energy-pkg`, scale 2⁻³² J) — readable
**without root, via `CAP_PERFMON`**. This directly affects `gud`'s privilege model.

---

## 9. D-Bus interface (Phase 4 draft)

Name `org.gu606ax.Gud` (system bus, `/org/gu606ax/Gud`).

```
org.gu606ax.Platform
  property  Profile            s   read-only       ← was writable in r1
  property  Epp                s   read-only       ← was writable in r1
  property  EffectiveProfile   s   confirmed from ttp
  property  PowerSource        (sud)  state, watts, is_pd
  property  Ownership          a{ss}
  method    ApplyProfile(s)    → (s outcome, s detail)
  method    ApplyEpp(s)        → (s outcome, s detail)
  signal    StateChanged(a{sv})
  signal    ChangedExternally(s field, s culprit)

org.gu606ax.Telemetry   property Sensors a{sd}             (Phase 5)
org.gu606ax.FanCurve    method   ApplyCurve(...) → Outcome  (Phase 4)
org.gu606ax.Aura        method   ApplyEffect(...)           (Phase 3/6)
org.gu606ax.Display     method   ApplyHz(u)                 (on the session side)
```

### 🆕 Writable properties removed — three reasons

1. **`Properties.Set` returns nothing.** Four of the five `Outcome` states
   (especially `WrittenNoEffect` and `WrittenEffectUnmeasurable`) **cannot be
   expressed** through a property setter — and §8 declares those the very reason
   the project exists.
2. **The interactive polkit dialog** can exceed D-Bus's default 25 s method
   timeout.
3. It is **not documented** that `#[zbus(header)]` works in a property setter.

**Everything that needs authorisation becomes a method and returns
`(s outcome, s detail)`.**

The polkit model is **ppd's, not asusd's**: **[MEASUREMENT]** `pacman -Ql asusctl |
grep polkit` is empty — asusd installs no polkit policy at all and leaves
authorisation to the D-Bus group policy. ppd installs both a `.policy` and a
`context="default"` bus policy. `auth_admin` = the `wheel` group
(`50-default.rules`).

---

## 10. Phase plan

Every phase has a **measurable** exit criterion. No phase is entered before the
previous criterion has been met. If a criterion cannot be reached, the phase is
**closed** rather than left in an intermediate state.

---

### Phase -1 — Five cheap measurements · **no code** · half a day · difficulty: LOW

Five questions that could **change the scope** of every phase that follows. None
takes more than 15 minutes and none has been done.

| # | Measurement | What it changes |
|---|---|---|
| 1 | `sudo ls -l /sys/kernel/debug/asus-nb-wmi/` — if it is there, try `DSTS(0x00120097)` (dGPU temperature) and `DEVS(0x001200A3, 80)` (PL1) | the §2 scope sentence + the size of Phase 6 |
| 2 | a GU606/19b6 entry in `/etc/asusd/asusd_user_ledmodes.ron` (or first, asusd with the `BOARD_NAME=GU605M` environment variable) → `busctl get-property xyz.ljones.Asusd /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura SupportedBasicModes` | how long Phase 3 takes: 2 hours or 2 weeks |
| 3 | `sudo pacman -S turbostat` (265 KiB, a single package — "linux-tools" is a **group**), `sysctl kernel.perf_event_paranoid=0`, the **PkgWatt noise floor** from 12×5 s idle + 12×5 s loaded windows, threshold = 3σ | Phase 6's right to say `Applied` |
| 4 | `pwm1_enable=1` + a 16-point aggressive curve → watch `acpi_fan/fan1_input` for 90 s → write `2` back | the foundation of Phase 4; **never tried** (today it is `=2`) |
| 5 | write **70** to `charge_control_end_threshold`, read it back | is GU606 really on a 60/80/100 lattice |

**The scripts are written and pass a syntax check** (2026-07-31):
`tests/f1-debugfs.sh` … `tests/f5-charge-limit.sh`, with shared helpers in
`tests/common.sh` and the run order and risk table in `tests/README.md`.
In addition, the 17 protocol files inside `research/08-measurement-harness.md`
(`gu-load.c`, `rapl-perf.c`, `gu-harness.py`, `p1`–`p6`) were extracted into
`tests/`; the two C files compiled and `rapl-perf` returned **EACCES** as expected
(`paranoid=2`) — a live confirmation of the rationale behind K1.

**Exit criterion:** all five questions written up with dates in
`research/20-phase-minus-1-measurements.md`; a clear "yes / no / unknown" for each.
**Safety:** 1 is read-only; 2 and 5 are reverted; in 4 the original 16 curve values
plus `pwmN_enable` are saved up front and written back verbatim at the end, a
`trap` reverts them on Ctrl-C as well, and the test aborts if the package
temperature exceeds 90 °C. The curve that gets written is **aggressive** (it
increases cooling) — the dangerous direction is never attempted.

---

### Phase 1 — **the ROG key works** · one evening · difficulty: LOW

*This phase did not exist in r1; the word "key" did not appear in any of the 13
documents.*

A single-file `gu` (the prototype may be fish/python, ported to Rust later):
`gu status`, `gu profile quiet|balanced|performance|cycle`.

- **Write path:** ppd `ActiveProfile`, and on the way to power-saver it is
  **two-step** (balanced first, then power-saver) — the path dependency was
  measured.
- **Effect confirmation:** `throttle_thermal_policy` is read back. **Not** the
  return value.
- **Notification:** `notify-send`/`notify-rust`, with `replaces_id` + `transient`
  + `urgency=low`. Text: *"Quiet — 60 W USB-C, battery 81%"*.
  Without `replaces_id`, three presses of the ROG key pile up three notifications.
- **Shortcut:** two custom-keybindings via `gsettings`: **`XF86Launch1` AND
  `XF86Launch3`** → `gu profile cycle` (whether the ROG key arrives via WMI or via
  HID has not been physically verified; binding both costs one line).
  `XF86Launch4` (Fn+F4) is reserved for Aura in Phase 3.
- **No root code.** `asus-ppd-izle` stays where it is and `gu status` tests that
  it **actually works** (the §6.2 health check).
- Fn+F5 and Fn+F2/F3 **cannot be captured** — the kernel swallows them at two
  layers. Their results are watched, not the keys.

**Exit criterion:** three presses of the ROG key cycle quiet → balanced →
performance with `ttp` reading **2 / 0 / 1** in turn; **one** notification per
press; it still works after the lock screen and after suspend/resume;
`gu profile quiet` is confirmed with `ttp=2` both on 60 W USB-C and on battery.

#### ✅ **PHASE 1 DONE** `[2026-08-01]`

`gu shortcut install` → ROG (`XF86Launch1`) profile cycle, Fn+F4 (`XF86Launch3`)
Aura cycle. **Physically verified by the user: the keys work.**

Two sub-criteria are still waiting on user testing: the `ttp=2` confirmation after
suspend/resume and **on battery** (it is verified on 60 W USB-C).

Side fix: `gu status | head` used to **panic** on EPIPE (Rust `println!` panics on
a broken pipe). Fixed by restoring `SIGPIPE` to its default.

#### Phase 1 development notes

`crates/gu-core` (sysfs · outcome · power_source · ppd · profile · sensor) +
`crates/gu-cli`. The only external dependency is `zbus 5.18`. `cargo test`
**13/13** — including the §11 regression asserts (no quiet on the aggregate node,
`intel-rapl-mmio` present, no nvidia hwmon).

Measured: `performance → quiet` **6/6**, ~700 ms on average, all confirmed with
`ttp=2`. The cycle runs 2 → 0 → 1 in the right order.

> **🆕 A measured race condition — a single sample is not enough.**
> In the first implementation the confirmation was sampled **once**, after a fixed
> 150 ms sleep. The same transition (`performance → quiet`) gave `✘ NO EFFECT`
> (ttp=0) on one attempt and `✔` on the next. The cause is that the path is
> asynchronous: ppd accepts `power-saver` immediately, but the
> **`asus-ppd-izle` bridge** that writes `quiet` to the asus-wmi node waits for the
> D-Bus signal and writes ~400–500 ms later.
>
> **Rule (an addition to §8.2):** effect confirmation is **polling**, not a single
> sample. Exit the moment the target is reached; if it is not reached, report the
> last value when the maximum time is up. `wait_ttp(target, 1500)` does this.
>
> This finding also strengthens the case for `gud` (Phase 4): the road to quiet
> today runs through **three processes** (`gu` → ppd → bridge → sysfs). Once `gud`
> takes over there will be a single process and the race disappears.

#### Remaining work — the KDE research is **complete** and the list is final

**Two measurements first (today, no Plasma needed):**
1. **The keysym of the ROG key.** `xkbcli` is installed on this machine
   (`/usr/bin/xkbcli`). `xkbcli interactive-wayland` → press the key → is it
   `XF86Launch1` or `XF86Launch3`. Both will be bound for now, but knowing which
   one arrives makes diagnosis easier.
2. **The portal `app_id`.** Once the `.desktop` is installed and the app is
   launched from the GNOME menu, is `CreateSession` accepted? For a process
   started from a terminal the `app_id` stays empty and it is rejected →
   **`dev.gu606ax.Gu.desktop` was pulled from Phase 3 into Phase 1.**

**Then the code:**
- The `ShortcutBackend` trait + **two** implementations: `GnomeNativeBackend`
  (gsettings, primary on GNOME, two separate entries for `XF86Launch1` **and**
  `XF86Launch3`) and `XdgPortalBackend` (primary on KDE, fallback on GNOME and in
  the development environment). `KdeNativeBackend` **will not be written** (§K4b).
  The profile-cycle shortcut is **not installed** on KDE — PowerDevil already
  offers `Meta+B`.
- The `Feedback` trait; in Phase 1 only `FdoNotifyFeedback`. Three measured
  behavioural differences go into the code: `expire_timeout` is **completely
  ignored on GNOME**; `replaces_id` does **not** get around KDE's
  `ExcessNotificationGeneration` limit; on KDE an `urgency=2` notification never
  expires → **never critical** on a profile change.
- **The icon names have been corrected.** The `battery-profile-powersave-symbolic`
  and `speedometer-symbolic` suggested in the design **[MEASUREMENT]** do not
  resolve in any theme; the real names in Adwaita are
  `power-profile-{power-saver,balanced,performance}-symbolic` — all three exist.
  Fallback chain: our own icon → the desktop's name → text.
- The `gu aura` wrapper (`XF86Launch4`).

**Open:** on rapid successive presses `cycle` reads the current `ttp` — with a
transition in flight, a second press can advance twice. An intent lock will be
needed at the shortcut step.

---

### Phase 2 — **Power-source model + 60 Hz** · one day · difficulty: LOW-MEDIUM

*r1 had no display handling at all; this is one of G-Helper's four automations.*

- Three-state source detection (§8.3), with a **remembered** profile per source.
- `gu display 60|max|auto`: **the `DisplayBackend` trait + two backends**, selected
  by a D-Bus name probe (§8.2 rule 11), living in the **`gu agent`** layer (the
  session bus; `gud` cannot reach it).
  - **GNOME** — `org.gnome.Mutter.DisplayConfig`, `GetCurrentState` → serial + mode
    id (**a literal string**), `ApplyMonitorsConfig`.
    ⚠️ **r2's sentence "the temporary method is chosen so that HDR does not break"
    was HALF WRONG:** `method=1` preserves `monitors.xml` but **does not preserve
    live HDR** — if `color-mode` and `rgb-range` **are not sent back on every
    call, HDR turns off** [MEASUREMENT]. `method=2` is not used (a 20 s modal
    confirmation). `MonitorsChanged` is listened to.
  - **KDE** — `kscreen-doctor -j`, with a **numeric** mode id (`WxH@Hz` is
    ambiguous and `qRound`ed). ⚠️ **The exit code lies:** `doctor.cpp` calls
    `qApp->exit(0)` even on failure — the only confirmation is a read-back. There
    is **no** temporary mode.
  - `Persistence` is **not** a call parameter but a capability query:
    `persistence_support()` → GNOME `TemporaryOnly`, KDE `PersistentOnly`. What is
    missing is not faked; the way back is an explicit `restore()` method.
- Rules: BATTERY → 60 Hz + remembered (quiet by default); AC_WEAK → 60/120 Hz +
  balanced (**never performance**); AC_STRONG → 240 Hz + remembered.
- Trigger: a `systemd --user` service, UPower `OnBattery` + a change in
  `ucsi-source-psy-*`, with a **2 s settle delay** (the G-Helper debounce pattern).

#### Status `[2026-08-01]` — the display layer is **written and the HDR test passed**

`gu-core/src/display.rs`: the `DisplayBackend` trait + `MutterDisplay` (live,
verified) + `KScreenDisplay` (**blind**, marked with `verified() → false`).
`gu display status|60|max` works. 20/20 tests.

**The most critical regression passed** — over a 240 → 60 → 240 round trip:
```
BEFORE color-mode=1 rgb-range=1 mode=2560x1600@240.000
60 Hz  color-mode=1 rgb-range=1 mode=2560x1600@60.000
AFTER  color-mode=1 rgb-range=1 mode=2560x1600@240.000
```
HDR and rgb-range were preserved. The code reads both out of `GetCurrentState` and
writes them back into the monitor `a{sv}` of `ApplyMonitorsConfig`; without that
they would have been switched off.

The panel has **9 modes** at the same resolution: 240 · 164.965 · 143.956 ·
119.963 · 119.935 · 89.950 · 60 · 59.987 · 59.972 Hz. The last three collapse to
the same number in a `qRound`ed implementation — that is why mHz is carried as an
integer.

**VRR is the user's deliberate setting** `[user confirmation 2026-08-01]` — the
`+vrr` variant was picked by hand on the panel; it is not a GNOME fallback. When
`nearest()` selects, it matches the `vrr` state as well, so dropping to 60 Hz
selects `@60.000+vrr`. Verified: 240+vrr → 60+vrr → 240+vrr, with `color-mode=1`
and `rgb-range=1` unchanged.

#### ✅ The rest of Phase 2 is written — **the rules are configurable**

`gu-core/src/rule.rs` + `gu-cli/src/agent.rs`. The agent runs under
`systemd --user` (`gu-agent.service`, `WantedBy=graphical-session.target`), with
1 s polling + a **2 s settle delay**. Polling was chosen because when the USB-C
power contract is renegotiated, the wattage of `ucsi-source-psy-*` changes
**without producing a signal to UPower**.

> **🆕 A user decision — the rules are not baked into the code.** In the first
> implementation "weak AC → 60 Hz + balanced" was a fixed rule. The user rejected
> it: *"Let weak AC stay at 240 Hz; only drop to 60 on battery for extra power
> saving, and not as a rule either — let me set it from the interface."*
>
> The result: a `~/.config/gu/rules` file. Three fields per source —
> `hz` (`max`|`leave`|mHz), `hz_quiet` (which takes the place of `hz` when the
> active profile is **Quiet**), and `profile` (`remember`|`leave`|a fixed value).
> **The Phase 5 GUI edits this file; it does not keep a separate copy.**
>
> The new defaults impose nothing: all three sources get `hz=max` and
> `profile=remember`; the single exception is `battery.hz_quiet=60000`.
> `gu rule` lists them, `gu rule battery.hz_quiet=60000` writes one, and
> `gu rule --reset` resets them.

⚠️ **The learning can get polluted.** The agent treats a profile change as a user
preference and remembers it; the `gu profile performance` tests run during
development were learned as `ac_weak → performance`. It separates out its own
writes with a 6 s window but **cannot separate out scripts coming from outside**.
Phase 5 will need a "forget this source" button in the GUI.

**Exit criterion:** plugging and unplugging gives the right Hz and the right
profile 10 times out of 10; with 60 W USB-C plugged in the profile **never**
becomes `performance` (the live bug in §0 is closed); `gu status` reports the
source in **watts**; the HDR setting survives the transition (`colormode` in
`monitors.xml` is still `bt2100`); the screen does not black out on the 240→60 Hz
change.
⚠️ **`~/.config/monitors.xml` is backed up before the first attempt.**

---

### Phase 3 — **Re-open Aura with a data file** · 2 hours, HARD TIMEBOX · difficulty: LOW

1. A file-free pre-test: asusd with `BOARD_NAME=GU605M` → does
   `SupportedBasicModes` change.
2. If that holds, `/etc/asusd/asusd_user_ledmodes.ron`:
   `device_name: "GU606", product_id: "19b6", basic_modes: [Static, Breathe,
   RainbowCycle, RainbowWave, Pulse], advanced_type: Zoned([SingleZone])`.
   Two candidates for `layout_name`: `ga401q` and `GU605_2025`, which appears in
   the binary.
3. `systemctl restart asusd`, try the nine effects one by one, verify them
   **by eye**.

⚠️ The file to edit is **NOT `aura_19b6.ron`** — asusd overwrites that on every
start (`config_loaded.builtins = config_init.builtins`). The wrong file had been
edited before, leading to the conclusion that "it does not work".

Whatever the result, `gu aura <effect>` / `gu aura cycle` wraps the asusd D-Bus
(`/xyz/ljones/aura/19b6_2_4`) and is bound to `XF86Launch4`.

**Exit criterion:** at least three effects visibly change the LEDs **by eye** and
`SupportedBasicModes` is no longer `[0]`.
**If it does not happen within two hours the phase is CLOSED**,
`asusctl aura effect static -c COLOUR` is accepted as good enough, and the work is
handed to Phase 6. It is not left half-finished.

---

### Phase 4 — **Silence under load: the fan curve + the birth of `gud`** · 2–3 days · difficulty: MEDIUM-HIGH

This is the first time persistent root is needed, and **the reason is concrete**:
at the end of `throttle_thermal_policy_write()` the kernel sets
`custom_fan_curves[*].enabled = false` — the curve silently drops on every profile
change, and only something that **keeps watch continuously** can fix that.

`gud` (system daemon, zbus 5.18) does three jobs:

**(a) The fan curve.** A **verified preset curve** per profile (not an editor —
see §12). The protocol:
```
write 16 values (ceil lattice)  →  pwmN_enable=1 LAST  →  verify the EFFECT from acpi_fan1
```
Errors are **not swallowed** (asusctl's `write_to_device()` bug). After every
profile change `pwmN_enable=1` is **written again**. The lesson from asusctl
6.3.11's `reapply_ppt()`: **fan curve first, power values second**.
The safety rule `(T−70)×1.2` as the minimum duty goes **into the WRITE PATH, not
the UI** — this is exactly where G-Helper goes wrong (the rule only applies when
dragging the graph, `Fans.cs:1456/1554`; a curve arriving from the CLI or D-Bus is
unprotected).

**(b) Keeping watch.** `poll(POLLPRI)` on
`/sys/firmware/acpi/platform_profile`.
- This is the **only** node woken by all four write paths (the class node, the
  aggregate node, the Fn key, `ttp`). **Do not watch the class node's own
  `profile` attribute:** `profile_store()` does **not** `sysfs_notify` its own
  attribute — so you would miss every path that writes quiet.
- ⚠️ **If a fresh fd is polled WITHOUT being read first, `POLLPRI|POLLERR` comes
  back instantly and continuously** ([MEASUREMENT]: 6 attributes × 3 polls) → a
  100% CPU busy loop. **Read to EOF, then poll.** `POLLIN` is not watched (sysfs is
  always ready thanks to `DEFAULT_POLLMASK`).
- The aggregate node's **value is not used** (§8.2 rule 6), only its trigger.
- **EPP never notifies** (INFERENCE) → an additional periodic read-back every 10 s.

**(c) EPP** independently of the profile, with a read-back.

**Takeover:** `asus-ppd-izle` + `asus-profil-oto` + the udev rule are retired; the
session side of Phases 1–2 connects to `gud` over D-Bus. `asusd` and `supergfxd`
**stay alive**.

**Exit criteria:**
1. `systemctl is-active gud` is green **after a reboot** (starting it by hand does
   not count — the 2026-07-30 pitfall).
2. After changing the profile with the ROG key, `pwm1_enable` is **still 1**.
3. The `acpi_fan/fan1_input` difference between the quiet and the aggressive curve
   is **≥ 8 RPM**, over a **≥ 90 s** window, as the median of 3 repetitions.
4. `gu watch` uses **0% CPU** for 10 minutes (the only observable proof against the
   busy-loop pitfall).
5. Profile writing + the udev event + the hidraw open test all pass **with
   hardening enabled**.
6. ⛔ **The criterion "writing and reading the same curve 10 times gives zero
   drift" has been DELETED** — the read-back comes from the driver cache, it
   passes unconditionally, and it tests nothing.

---

### ✅ Phase 5 — the GUI · **written** `[2026-08-01]`

`gui/gu-gui.py` (GTK4 4.22 + libadwaita 1.9). Six sections: Status · Power profile ·
Display · **Keyboard backlight** (effect, colour, second colour, speed, brightness) ·
**Automation rules** · Hardware keys. It appears in the application menu via
`dev.gu606ax.Gu.desktop`. Installation is a single command: `./install.sh`.

**The layer contract:** the GUI never touches hardware. All reads come from
`gu json` (16 ms), all writes go through `gu <command>`. When `gud` arrives in
Phase 4 and the CLI turns into a D-Bus client, not one line changes on the Python
side.

**Aura was extended** — colour, second colour, speed and direction via
`LedModeData` (`(uu(yyy)(yyy)ss)`); `Brightness` 0–3. Two measured pitfalls are
written into the code:
1. **Writing also clears the mode field** → to change the colour, read first and
   write back; otherwise the effect is reset.
2. **The read-back is asynchronous.** `set_property` returns immediately but
   `LedModeData` keeps reporting the old value for a while. A single sample
   produced a false `✘ NO EFFECT` — while the keyboard had in fact already
   changed. `set_effect_verified()` polls until the target is reached. This is the
   Aura version of the race on the profile side; the **third** occurrence of the
   same pattern.

⚠️ **A lesson in diagnosis.** I reasoned my way to a diagnosis of the "it freezes
when going from Static to Breathe" bug — `set_model` → a delayed
`notify::selected` → an infinite loop — and wrote a fix. Then I **measured** the
mechanism: the signal is not delayed, the diagnosis was wrong. The real cause was
that the install script killed the old instance and started the new one 1 s later,
and the new instance was left half-dead with `Failed to register: NoReply`. The
guards that were written are harmless and useful, but **they were not what fixed
the bug**. §8's "verify the effect, not the value" rule turns out to apply here
too: a diagnosis should not be acted on before it is verified either.

### Phase 5 — the original plan (for reference)

A single window with six sections: source state (**including watts**), profile +
the remembered mapping, refresh rate, charge limit (60/80/100 or free, depending
on the answer from Phase -1.5), Aura, and the choice of preset fan curve.

Telemetry: CPU temperature (`coretemp`), both fan RPMs (from **`acpi_fan`**),
battery watts = `current_now × voltage_now / 1e12`, battery health =
`charge_full / charge_full_design`.

**dGPU:** only `runtime_status` plus the names of the processes holding the card.
**NO temperature** (NVML wakes the card; the card is `suspended` tonight and is
suspended for ~92% of the total time). If the user asks explicitly, a "wake it and
read" button — never a silent poll.

**Tray icon:** via `ksni`, **off by default** (§4 C6 — the decision was reversed in
§K4). If there is no watcher the GUI shows a one-line `pacman` suggestion rather
than breaking silently.

**The portal client lives in `gu agent`** — not in the GUI and not in `gud`
either. A three-layer rationale: the portal lives on the **session** bus (a root
daemon cannot reach it), a shortcut registration only works **while the
registering process is alive** (the GUI gets closed), and the agent is already
running continuously for the Hz automation of Phase 2. **The `.desktop` is
mandatory and was pulled into Phase 1** (`Registry.Register` requires the app_id
to match the basename of the `.desktop`; it is `dev.gu606ax.Gu` everywhere).

The colour scheme is read from `org.freedesktop.portal.Settings`, **not** from
`gsettings` — so that one piece of code works on both desktops.

**Exit criterion:** every number on screen has been read back (not an intent);
all automation keeps working **while the GUI is closed**; leaving the telemetry
panel open for 10 minutes leaves `runtime_suspended_time` **still increasing**
(i.e. it does not wake the card).

---

### Phase 6 — **Power levers: RAPL + TCC + uncore** (+ debugfs PPT) · difficulty: HIGH

**It cannot start before Phase -1.3 is done** — without a threshold no lever can
say `Applied`.

- **Three RAPL scenarios:** `intel-rapl:*` only, `intel-rapl-mmio:*` only, and both
  together. The constraint index comes from `constraint_N_name`. Window **≥ 60 s**
  (τ=27.98 s).
- **The adapter is recorded** — a 110 W PL test on 60 W is meaningless.
- **New levers** (which never appeared anywhere in the corpus):
  `intel_uncore_frequency` (`package_00_die_00`, 400 MHz–4.3 GHz, writable) and
  **TCC Offset** (`cooling_device{type='TCC Offset'}/cur_state`, currently 3,
  max 127) — this could be a genuine "silence" lever.
- **If Phase -1.1 confirmed debugfs**, PPT (`0x001200A3` PL1_SPL, `0x001200A0`
  PL2_SPPT), `nv_tgp` (`0x00120098`), `nv_dynamic_boost` and `nv_temp_target` are
  added here — all single-dword, so they fit within debugfs's 2-dword limit.
  ⚠️ `wmi_debugfs` becomes a **separate and optional** backend layer; its
  capability is probed at startup and if it is absent the features are silently
  hidden. The main path takes **no** dependency on it (there is no debugfs API
  guarantee, `dev_id`/`ctrl_param` are global state → a mutex is mandatory, and the
  `devs` file performs a write **when it is read**).
- **asusd's PPT path is not attempted** (assumption 19).
- Phase -1.1 also scans for the unit of the old `asus-nb-wmi/ppt_*` nodes (the
  values are 5/5/5/5/75 — they cannot be watts).

**Exit criterion:** an A/B/A has been run for every lever and the decision rests on
a **measured** threshold. Any lever that turns out to have no effect is permanently
marked "no effect on this machine" and is **not shown** in the UI.

---

### Phase 7 — **Ownership / taking over ppd** · OFF by default · difficulty: MEDIUM

The `Ownership` property + an optional takeover of the ppd bus name (§6.2 Case B).
Because it depends on GNOME's behaviour it comes **with a regression test**: on
every GNOME upgrade, re-extract and compare with
`gresource extract /usr/lib/gnome-shell/libshell-*.so
/org/gnome/shell/ui/status/powerProfiles.js`.

**Exit criterion:** `gu ownership` reports the correct owner for every area; the
takeover can be switched on and off and the GNOME power-mode button **stays
visible in both states**; the recovery command
(`systemctl unmask --now power-profiles-daemon`) is in both the README and the
`gu recovery` subcommand.

---

### Phase 8 — **Only if needed** · difficulty: HIGH, duration open

**(a) Aura hidraw** — if Phase 3 fails. The `rog_aura` git dependency (§5.2) plus
the small part you write yourself: 64-byte zero padding (in asusd, not in the
crate), and **branching on the report id** — `HIDIOCSFEATURE` is **mandatory** for
`0x5A` (this device has **no** interrupt OUT endpoint, only `ep_81` IN; `0x5A` has
no OUTPUT counterpart defined at all), while `write()` also works for `0x5D`. The
report sizes (`0x5A`=62, `0x5D`=127) are **not hard-coded**; they are derived from
the `report_descriptor`. First read the hardware's **own** capability table with
**AuraProbe** (`5d b9` → `5d 'ASUS Tech.Inc.'` → `5d 05 20 31 00 20` →
GET_FEATURE). `0xBC` is **never attempted**. `0xB4` (APPLY) writes to flash → never
on every frame of an animation; in the GUI, "Apply" and "Make permanent" are two
separate actions.
udev: **`TAG+="uaccess"`**, ⛔ never `MODE=0666` (it would also make the `0x5D`
INPUT keyboard reports readable = a keylogger surface; `g-helper-linux`'s
`90-ghelper.rules` does exactly that).
asusd does **not open the device exclusively** — the fight is limited to
boot/reload/resume; listen for logind `PrepareForSleep(false)` and re-apply after
~1 s.

**(b) GPU recovery** — MUX is **never entered**; only a boot-time safety net
(`gpu_mux_mode==0` + no `/dev/nvidia*` → after 30 s go back to hybrid + reboot) and
a permanent GRUB recovery entry. More reliable than G-Helper's "hold M4 for 3 s"
shortcut, because it does not require a screen.

**(c) Upstream patches** — they delete code without any code being written, and
run in parallel:
1. **`hidden_choices` for `asus-wmi`** (~10 lines). It has existed since kernel
   6.15 (commit `778b94d7ac17`), with exactly this rationale: *"one driver uses
   low-power but another uses quiet ... neither is exported"*; `amd-pmf` uses it,
   `asus-wmi` does not. **If it lands, the Phase 7 takeover stops being
   mandatory.**
2. A GU606AX DMI entry in the `power_limits[]` table of `asus-armoury.h`
   (~26 lines; the FX517ZR patch is an exact template) → `ppt_*` + `nv_tgp` +
   `nv_dynamic_boost` + `nv_temp_target` come out of ENODEV.
3. A GU606AX `aura_support.ron` record for asusctl.
4. Changing `pp_path` in `rog-platform` to
   `/sys/class/platform-profile/<name=asus-wmi>` → asusd would reach quiet too.

**(d) A real GNOME OSD** — an optional Shell extension.

---

## 11. Regression: the hardware-facts test suite

**Three** of r1 §7's asserts were faulty and would have turned today's known
errors into permanent tests. The corrected list:

**Kept**
- `quiet` **is present** on the `asus-wmi` class node *(its absence on the
  aggregate node is now a separate assert — a test that **should blow up** if the
  `hidden_choices` patch lands)*
- `ACAD` is `type=Mains`; **and** the wattage of `ucsi-source-psy-*` is recorded
  separately

**Corrected**
- ~~`ppt_pl1_spl` is ENODEV~~ → **ENODEV on the `asus-armoury` path, present and
  mode 644 on the `asus-nb-wmi` platform node**
- ~~There is no dGPU temperature sensor~~ → **not in hwmon, but in NVML**
- ~~Writing `gpu_mux_mode` has no effect~~ → **measured for the platform node; the
  `asus-armoury` path (+ `pending_reboot`) has never been tested** → not an
  assert but an open question

**New asserts**
- The `intel-rapl-mmio:0` zone **exists** (six powercap zones)
- PL1 `time_window_us` ≈ 28 s (`constraint_0`)
- The `floor(·/100)·100` relationship between `acpi_fan/fan1_input` and `asus/fan1_input`
- There is **no** `"locked by BIOS"` line in `journalctl -k` (RAPL is not locked)
- The TCC offset is **equal** on both paths (`cooling_device`, `tcc_offset_degree_celsius`)
- `pwmN_enable` semantics: 1=custom, 2=firmware (consistent with the hwmon ABI)
- The ppd version (0.30) — Phase 1's two-step trick depends on the internal
  behaviour of this version
- The kernel version — **on 7.2 `charge_control_end_threshold` is force-written to
  100 at boot** (commit `78bf392ba77d`, 2026-07-10); on 7.1 the kernel does not
  touch the EC. If gud is going to manage the charge limit it has to re-impose it
  on every boot, and must **not confuse** this difference with `Reverted`

**Rule:** when a kernel/asusctl update breaks an assumption, it is the **test**
that blows up, not the application. It is run at every boot and after every
update.

---

## 12. Rejected — what will not be done, and why

| what | why |
|---|---|
| **Setting PPT/TDP through asusd** | The `ppt_enabled` attribute that turns on asusd's `Tuning.enabled` **does not exist at all** in mainline. D-Bus returns success, nothing reaches sysfs. Even with a kernel patch this path would not work |
| **MUX / Ultimate mode** | The second of two independent obstacles was never solved (the EDID was removed, the mode list came back, the screen was still dark). The benefit is imaginary, the risk real. The only thing to build is **recovery** (Phase 8b) |
| **My own GPU mode-switching code** | supergfxd's `StagedAction` chain works and is MPL-2.0; asusd 6.3.9 removed the integration entirely and queued GPU writes to shutdown. Rewriting the ecosystem's riskiest code for a mode that changes twice a year is a bad trade |
| **A `rog_platform` / `rog_profiles` dependency** | +26 crates, a hard-coded `pp_path`, and `write_to_device()` swallows the error (§4 C5) |
| **Copying code from GPL projects** | Even a single function pulls the project into GPL (§5.3) |
| **The `powercap` crate** | Read-only, no MMIO, not updated since 2022 |
| ~~The tray (SNI) icon~~ → **only** the Python/libayatana route and the `tray-icon` crate | `ksni` was not rejected (§4 C6). What was rejected: the libayatana route, which drags a second toolkit into a GTK4 application |
| **`KdeNativeBackend` (kglobalaccel)** | Four unverified assumptions, all four producing **silent** failure. The portal does the same job on both desktops with a single body of code (§K4b) |
| **Faking `Persistence` in the display abstraction** | GNOME offers only temporary modes, KDE only persistent ones. Rather than faking whichever is missing: a `persistence_support()` capability query + an explicit `restore()` |
| **Detecting the desktop with `XDG_CURRENT_DESKTOP`** | The environment variable can lie. Detection is done **with a D-Bus name probe** (§8.2 rule 11) |
| **Our own OSD window** | `ShowOSD` is closed off by an allow-list; there is no layer-shell in `libmutter-18`; `gtk4-layer-shell` is not installed |
| **Locking the user out with `HoldProfile`** | The mechanism cannot do it (§1, assumption 4) |
| **Masking ppd without taking its bus name** | The GNOME power-mode button **disappears** (§6.2 Case C) |
| **`Conflicts=asusd.service`** | It cancels the gradual-takeover thesis in a single line |
| **A UI for brightness / volume / microphone / keyboard-backlight brightness** | They all work already and are consumed by GNOME; mutter already exposes a `Backlight` property. A second slider would create two sources of truth |
| **Silently polling the dGPU temperature** | NVML wakes the card; the card is suspended 92% of the time. The panel would become the very problem it is trying to show |
| **A fan-curve GUI editor (in the first release)** | There are four measured pitfalls in this area (the inverted `pwmN_enable`, the silent shutdown on a profile change, the read-back from cache, the wrong lattice direction). Instead: 2–3 **preset, once-verified** curves per profile. An editor only if the user complains about the presets |
| **`EVIOCGRAB`** | If the grabbing process crashes, the user is left without a keyboard. A "no" criterion in code review |
| **An evdev reader inside `gud` (for now)** | Not added without one of three concrete triggers: if long-press is needed, if a key is needed outside the session, or if it moves off GNOME |
| **`gud` changing the system `sysctl`** | `perf_event_paranoid` only in the test harness, and only through the user's own command |
| **`gud` stopping another daemon** | The gradual-takeover strategy forbids it |

---

## 13. Loose ends and how they get closed

| # | Loose end | How it gets closed | When |
|---|---|---|---|
| 1 | **Does debugfs raw WMI exist?** The scope sentence of §2 depends on it | `sudo ls -l /sys/kernel/debug/asus-nb-wmi/` | **Phase -1.1** |
| 2 | **Does `asusd_user_ledmodes.ron` work?** Is `layout_name` `ga401q` or `GU605_2025` | Write the file, restart asusd, read `SupportedBasicModes`, check by eye | **Phase -1.2** |
| 3 | **The PkgWatt noise floor** — three thresholds are undetermined | Install turbostat + `perf_event_paranoid=0` + 12×5 s windows | **Phase -1.3** |
| 4 | **What does `pwmN_enable=1` do on this machine?** Never tried | The Phase -1.4 protocol, with the revert command standing by | **Phase -1.4** |
| 5 | **Charge-limit granularity** — does 70 stick | Write 70, read it back | **Phase -1.5** |
| 6 | **What does Fn+F5 do today?** If the aggregate node is not `custom`, `platform_profile_cycle()` may work | Press the key, watch `ttp` | Phase 1 |
| 7 | **Does the ROG key come from WMI or from HID?** | Both are bound in Phase 1 → zero risk; `showkey`/`xkbcli` will settle it | Phase 1 |
| 8 | **The unit of the `asus-nb-wmi/ppt_*` nodes** (5, 5, 5, 5, 75) | Scan the set of accepted values + compare against RAPL/turbostat | Phase 6 |
| 9 | **How are MSR and MMIO RAPL arbitrated?** No source documents it | An empirical protocol with six scenarios | Phase 6 |
| 10 | **`hwmon6/pwm2_enable = 0`** — the `pwmN_enable`s of the two hwmons mean different things and the meaning of 0 is unknown | Kernel source + measurement | Phase 4 |
| 11 | **The D-Bus namespace** `org.gu606ax` is provisional | It changes if a domain name is acquired | Before Phase 4 |
| 12 | **Does `gud` have to stay root?** `CAP_PERFMON` is enough for RAPL (perf PMU); `energy_uj` and `msr` are not needed | The capability set is measured in Phase 6 | Phase 6 |
| 13 | **Has the D3cold fault gone away?** The documents called it a "rule carrier" (`kural taşıyıcı`); today there is **no** rule and the card does go down to D3cold | Long-term monitoring: `journalctl -k \| grep "not ready.*giving up"`, the lid, suspend cycles, with Electron applications open | continuous |
| 14 | **Does `powerProfiles.js` change in GNOME 51?** | `gresource extract` + compare on every upgrade (a regression test) | Phase 7 |
| 15 | **Will `turbostat` be installed permanently, and will `perf_event_paranoid` be lowered?** | **A user decision** — if it is refused, no CPU power lever will ever be able to say `Applied` and Phase 6 will produce a permanent `WrittenEffectUnmeasurable` | Phase -1 |

---

## 14. In one page: what changed

1. **The phase order was turned around.** It used to be Phase 0 = the CLI
   (porting the existing scripts to Rust, zero new capability). Now Phase -1 =
   five measurements, Phase 1 = **the ROG key works**, Phase 2 = power source +
   60 Hz. The daemon is born in Phase 4.
2. **`gud` was postponed and its rationale made concrete.** Its birth trigger: the
   need to re-enable the fan curve after a profile change.
3. **Three new areas came in:** the hardware keys, the display refresh rate, and
   the measurement harness. All three were zero lines across the 13 documents.
4. **Five technical assumptions were reversed:** `pwmN_enable`, the fan lattice
   (`ceil`), `HoldProfile`, Aura's "hardware limit", and the debugfs ceiling.
5. **`Outcome` gained a fifth state.** Without `WrittenEffectUnmeasurable`, the
   application lies about its own contract.
6. **A licensing and reuse section was added** — entirely absent from r1, and the
   only real wall around the borrowing strategy.

---

*This draft was written to take the place of `00-STRATEGY.md` r1. If it is
approved, it is moved into place as `00-STRATEGY.md` and r1 is archived as
`research/00-STRATEGY-r1.md`.*
