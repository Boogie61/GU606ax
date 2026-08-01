# Phase -1 measurements — GU606AX

Strategy: `00-STRATEGY.md` §10 Phase -1.
Every section is the output of a script; it is not hand-edited, only appended to.

---

## Phase -1.1 · asus-wmi debugfs raw WMI interface

`2026-07-31T23:37:28+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`48°C` · load=`2.44 2.43 2.07`

**RESULT: YES.** `/sys/kernel/debug/asus-nb-wmi` exists.

```
toplam 0
-r--r--r-- 1 root root 0 Tem 31 16:59 call
-rw-r--r-- 1 root root 0 Tem 31 16:59 ctrl_param
-rw-r--r-- 1 root root 0 Tem 31 16:59 dev_id
-r--r--r-- 1 root root 0 Tem 31 16:59 devs
-r--r--r-- 1 root root 0 Tem 31 16:59 dsts
-rw-r--r-- 1 root root 0 Tem 31 16:59 method_id
```

### DSTS queries (read-only)

```
dev_id       ad               DSTS sonucu
------------ ---------------- -----------
0x00120094   Temp_CPU         DSTS(0x120094) = 0x10030 
0x00120097   Temp_GPU         cat: /sys/kernel/debug/asus-nb-wmi/dsts: Böyle bir aygıt yok 
0x00120098   GPU_POWER/nv_tgp DSTS(0x120098) = 0x10014 
0x001200A0   PPT_APUA0        DSTS(0x1200a0) = 0x10000 
0x001200A3   PPT_APUA3        DSTS(0x1200a3) = 0x10000 
0x001200B0   PPT_CPUB0        cat: /sys/kernel/debug/asus-nb-wmi/dsts: Böyle bir aygıt yok 
0x001200B1   PPT_CPUB1        cat: /sys/kernel/debug/asus-nb-wmi/dsts: Böyle bir aygıt yok 
0x001200C1   PPT_APUC1        DSTS(0x1200c1) = 0x10000 
0x00110013   CPU_Fan          DSTS(0x110013) = 0x1001b 
0x00110014   GPU_Fan          DSTS(0x110014) = 0x10018 
0x00110031   Mid_Fan          cat: /sys/kernel/debug/asus-nb-wmi/dsts: Böyle bir aygıt yok 
0x00110034   FanHysteresis    DSTS(0x110034) = 0x0 
0x001200D2   CORES_CPU        DSTS(0x1200d2) = 0x10804 
0x0012006C   ChargerMode      DSTS(0x12006c) = 0x10032 
0x0012005A   BatteryDischarge DSTS(0x12005a) = 0x0 
0x00090016   GPUMuxROG        DSTS(0x90016) = 0x10001 
```

How to read this: `0xFFFFFFFF` / `0x00000000` generally means **unsupported**;
an ID that returns a meaningful value has a real implementation behind it on this BIOS.

→ **Impact:** the §2 scope sentence gets rewritten; every ID that returns a meaningful
DSTS enters Phase 6 as an **optional `wmi_debugfs` backend** (the main path takes no dependency on it).

---

## Phase -1.2 · Aura capability table — `asusd_user_ledmodes.ron`

`2026-07-31T23:37:33+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`49°C` · load=`2.41 2.42 2.07`

DMI `board_name` = `GU606AX`

### BEFORE
```
SupportedBasicModes: au 1 0 
SupportedBasicZones: au 0 
asusd gunlugu (aura):
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
Tem 31 23:37:23 boogie asusd[1011]: [ERROR asusd::asus_armoury] Failed to read: Io(Os { code: 19, kind: Uncategorized, message: "No such device" })
```

### FILE WRITTEN `/etc/asusd/asusd_user_ledmodes.ron`
```ron
// asusd_user_ledmodes.ron — user-defined LED capability table for the GU606AX.
// asusd reads this file BEFORE /usr/share/asusd/aura_support.ron.
// Schema source: the GU605M entry inside aura_support.ron (verbatim).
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

### AFTER
```
SupportedBasicModes: au 5 0 1 2 3 10 
SupportedBasicZones: au 0 
asusd gunlugu (aura):
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd::aura_manager] Tested device was not Slash
Tem 31 23:37:35 boogie asusd[111230]: [DEBUG asusd::aura_types] Testing for USB AniMe
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd::aura_types] No Anime Matrix capable laptop found
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd::aura_manager] Tested device was not AniMe Matrix
Tem 31 23:37:35 boogie asusd[111230]: [DEBUG asusd::aura_manager] No serial for SCSI device: "/devices/virtual/block/zram0"
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd::aura_manager] Found 1 valid devices on startup
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd::ctrl_xgm_led] XG Mobile LED not found: Missing functionality: CledDevice::new_from_pattern(): no LED containing 'asus:xgm' found
Tem 31 23:37:35 boogie asusd[111230]: [INFO  asusd] XG Mobile LED: not present
```

### DECISION
- If `SupportedBasicModes` is **no longer** `[0]` → Phase 3 is a two-hour job, no hidraw needed.
- If it is still `[0]` → the second candidate, `device_name: "GU606AX"` with `layout_name: "GU605_2025"`, is tried.
- If neither sticks → Phase 3 is dropped and the work is handed over to Phase 8a (hidraw).

**Visual verification is mandatory** — even if `SupportedBasicModes` changes, you still
have to see the LEDs actually change:
```bash
asusctl aura breathe -c ff0000
asusctl aura rainbow-cycle
asusctl aura static -c 00ff00
```

To revert: `sudo ./f2-aura-ledmodes.sh --revert`

---

## Phase -1.5 · Charge limit granularity

`2026-07-31T23:43:35+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`51°C` · load=`2.68 2.51 2.21`

Initial value: **80**

Kernel 7.1.5-1-cachyos · commit 78bf392ba77d (7.2) forces this node to 100 at boot;
7.1 does not. The table below shows what this machine accepts.

```
yazilan  geri_okuma sonuc      not
-------- ---------- ---------- ---
60       60         TUTTU      
65       65         TUTTU      
70       70         TUTTU      
75       75         TUTTU      
80       80         TUTTU      
85       85         TUTTU      
90       90         TUTTU      
95       95         TUTTU      
100      100        TUTTU      
```

The old value was written back: **80** (target 80)

### DECISION
- If every value stuck → a **free slider** in the GUI (Phase 5).
- If only 60/80/100 stuck → **three buttons**, no intermediate values shown.
- `asusd` remains the owner of this node (§6.1) — `gud` does not write to it, it only reads.

---

## Phase -1.3 · Measurement infrastructure + PkgWatt noise floor

`2026-07-31T23:43:43+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`54°C` · load=`2.80 2.55 2.23`

### 1. turbostat
Installing (`pacman -S --needed turbostat`)…
```
```

### 2. `kernel.perf_event_paranoid`
`2` → `0`
Made persistent: `/etc/sysctl.d/99-gu-perf.conf`
To revert: `sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=2`

### 3. `rapl-perf` verification
```
power PMU type=37  paranoid=0
energy-pkg    delta=113238960282 raw  -> 26.366 J  -> 13.183 W
energy-cores  delta=48021976170 raw  -> 11.181 J  -> 5.590 W
energy-gpu    delta=41181616728 raw  -> 9.588 J  -> 4.794 W
energy-ram    delta=8305214526 raw  -> 1.934 J  -> 0.967 W
```

### 4. Noise floor — 12 × 5 s

**IDLE** (no load):

---

## Phase -1.4 · `pwm1_enable=1` and a custom fan curve

`2026-07-31T23:45:40+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`suspended` · pkg=`63°C` · load=`2.26 2.44 2.22`

The profile was pinned to **`performance`** for the whole test (the curve is bound to the profile — §5.4.2).
asusd was stopped for the duration of the test (so that it would not overwrite).

**Original state saved:** `pwm1_enable=2`
```
temp: 0 57 61 65 69 73 78 83 
pwm : 28 45 56 86 112 130 160 181 
```

### A — firmware curve (`pwm1_enable=2`), 90 s
```
```

### B — aggressive custom curve, `pwm1_enable=1`, 90 s

The temperature points were **not changed** (identical to the original); only the duty was raised.
Lattice: `raw = ceil(percent × 255 / 100)` → percentages `30 50 60 70 80 90 95 100` = raw `77 128 153 179 204 230 243 255`

Read-back: `pwm1_enable=1`  (1 expected)
```
temp: 0 57 61 65 69 73 78 83 
pwm : 77 128 153 179 204 230 243 255 
```

```
```

### A2 — original curve restored, 90 s (A/B/A drift cancellation)
Read-back: `pwm1_enable=2`  (`2` expected)
```
```

### DECISION
```
A  = 2699.4 RPM
B  = 4465.4 RPM
A2 = 2736.8 RPM
A_ref = (A+A2)/2 = 2718.1
fark = B - A_ref = +1747.3 RPM
esik = 8 RPM (acpi_fan sigma=6,7)

SONUC: Uygulandi — ozel egri GERCEKTEN etki ediyor.
```

Note: a single A/B/A round. The strategy asks for the median of ≥3 repetitions (§Phase 4 exit criterion 3);
for Phase -1 this measurement fixes the **direction**, it is not Phase 4's acceptance test.

**Final state:** `pwm1_enable=2` · asusd: active

---

## Phase -1.3 · Measurement infrastructure + PkgWatt noise floor

`2026-07-31T23:50:28+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Preconditions:** adapter=`ACAD(Mains)` USB-C PD=`60 W` · profile=`performance` (ttp=1) · epp=`performance` · dGPU=`suspended` · pkg=`49°C` · load=`2.12 2.28 2.21`

### 1. turbostat
Installing (`pacman -S --needed turbostat`)…
```
```

### 2. `kernel.perf_event_paranoid`
`0` → `0`
Made persistent: `/etc/sysctl.d/99-gu-perf.conf`
To revert: `sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=0`

### 3. `rapl-perf` verification
```
power PMU type=37  paranoid=0
energy-pkg    delta=87100157466 raw  -> 20.280 J  -> 10.140 W
energy-cores  delta=49494433401 raw  -> 11.524 J  -> 5.762 W
energy-gpu    delta=19317055527 raw  -> 4.498 J  -> 2.249 W
energy-ram    delta=6459465663 raw  -> 1.504 J  -> 0.752 W
```

### 4. Noise floor — 12 × 5 s

**IDLE** (no load):
```
11.881 9.855 9.198 10.172 10.784 11.679 10.756 12.567 10.168 9.806 8.811 10.153 
```

**UNDER LOAD** (`gu-load`, 16 threads):
```
43.857 43.281 41.950 43.282 42.830 44.092 38.315 34.484 34.826 34.489 35.232 34.927 
```

### 5. Derived decision threshold
```
BOSTA      n=12  ort= 10.486 W  sigma= 1.108 W  3sigma= 3.323 W
YUKTE      n=12  ort= 39.297 W  sigma= 4.242 W  3sigma=12.725 W

bos->yuk farki = +28.811 W

KARAR ESIGI (PkgWatt, 5 s pencere) = 3*sigma_bosta = 3.323 W
Bu esikten buyuk fark -> Sonuc::Uygulandi
Kucuk fark            -> Sonuc::YazildiEtkiYok
```

⚠️ PL1 τ was measured at 27.98 s — **in RAPL lever tests the window must be ≥ 60 s.**
The 5 s here is only for the noise floor, not for a PL test.

→ This threshold goes into the `RAPL / PL1` row of the §8.4 table in `00-STRATEGY.md`.
