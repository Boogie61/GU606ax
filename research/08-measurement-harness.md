# 08 — Effect measurement harness: the method that produces the difference between `Applied` and `WrittenNoEffect`

**Produced:** 2026-07-31
**Machine:** ASUS ROG Zephyrus G16 **GU606AX** · CachyOS · kernel **7.1.5-1-cachyos** · GNOME/Wayland · fish
**Every `[MEASUREMENT]` tag in this file** is a live reading taken on this machine between 21:30 and 22:00 on 2026-07-31,
**unprivileged** (no sudo, no writes, no package installs).
The `INFERENCE` tag marks a guess. Where it says `unknown`, it genuinely is unknown.

> **Why this file exists.** `00-STRATEGY.md` §4 defines the project's distinguishing contract as
> `Outcome::Applied = "written, read back, EFFECT confirmed"`.
> Not one of the seven research files — twenty thousand lines — says **how** that EFFECT is to be
> measured. The word `energy_uj` appears zero times in the entire corpus. Without a harness, `gud`
> rests every `Applied` answer it produces on read-back alone — and the corpus itself
> proves in three separate places that this is meaningless (the fan-curve read-back comes
> from the driver's RAM cache; a RAPL write can be silently accepted;
> the `gpu_mux_mode` write sticks but has no effect). This file closes that gap.

---

## 0. Executive summary — what was found, in twelve points

1. **`energy_uj` is `0400` (root) on this machine.** The cause is CVE-2020-8694 / PLATYPUS;
   kernel commit `949dd0104c496fa7c14991a23c03c62e44637e71` ("powercap: restrict
   energy meter to root access", Len Brown, **2020-11-10**, v5.10-rc4).
   → RAPL energy **cannot be read unprivileged**. `[MEASUREMENT]` + source.
2. **But there is a third path, and the corpus never mentions it: the RAPL perf PMU.**
   `/sys/bus/event_source/devices/power/` exists, `type=37`,
   the `energy-pkg/-cores/-gpu/-ram` events are present, `scale = 2^-32 J`. `[MEASUREMENT]`
   This path can be opened with `CAP_PERFMON` — **`gud` does not have to be full root.**
   Today `perf_event_paranoid=2`, so an unprivileged `perf_event_open()` returns
   **EACCES**; a C program was written and tried. `[MEASUREMENT]`
3. **The `acpi_fan` hwmon reports the same CPU fan as the `asus` hwmon, at 1 RPM resolution.**
   In 375 of 375 samples, `asus/fan1_input == floor(acpi_fan/fan1_input / 100) × 100`.
   `[MEASUREMENT]` The corpus always reads the fan from the `asus` hwmon — meaning **97% of the
   usable sensitivity is thrown away.** Fan-effect measurement must be done from `acpi_fan`.
4. **Fan response latency is 23.2 s.** The load started at t=20.0 s, the package reached 63 °C
   within 0.8 s, and fan RPM left the idle band at **t=43.2 s**; the peak (3406 RPM) came
   **6 s after** the load ended. `[MEASUREMENT]` → Fan effect **cannot be measured** with a
   30-second A/B/A; the phase duration must be ≥ 90 s.
5. **PL1's time constant is τ = 27.98 s** (`constraint_0_time_window_us = 27983872`),
   PL2's is τ = **976 µs**. `[MEASUREMENT]` DPTF confirms this with `power_limit_0_tmin_us=28000000`
   `tmax_us=32000000`. → **A PL1 effect is physically invisible in a window shorter than
   28 s.** No measurement duration can be chosen without knowing this — and the number
   appears nowhere in the corpus.
6. **`intel-rapl-mmio:0` exists on this machine and carries exactly the same three
   constraints as `intel-rapl:0`** (110 W / 110 W / 239 W). `[MEASUREMENT]` The corpus (`04-sysfs-haritasi.md`)
   lists only `intel-rapl:0`. The MMIO path was added to the kernel **for platforms where the
   BIOS imposes a lower limit over MMIO** (Zhang Rui, 2019-07-04) — that is,
   exactly the situation the "I wrote the MSR and it didn't stick" scenario targets.
7. **RAPL is NOT locked by the BIOS on this machine.** The kernel reports locked limits
   with `pr_info("...locked by BIOS")` and returns `-EACCES` on write;
   there is **no** such line in the `journalctl -k` output. `[MEASUREMENT]`
   → If "the write stuck but there is no effect" occurs, the cause is not a lock but
   **the EC/firmware being the real limiter**.
8. **`set_power_limit()` does not read back and verify what it wrote** (kernel source).
   → The powercap layer saying "accepted" means nothing at all; verification is
   entirely userspace's job.
9. **This machine is currently fed from a 45 W USB-C PD source**
   (`ucsi-source-psy-USBC000:001`: 20 V × 2.25 A, `usb_type = C [PD] PD_PPS`)
   and under a 16-thread load **the battery starts to discharge** (`BAT1/current_now`
   3 mA → 1132 mA ≈ 19 W). `[MEASUREMENT]` → **A PL1 = 110 W test is meaningless with this adapter**;
   the limiter becomes the power supply, not RAPL. Every protocol must record the adapter.
10. **TCC Offset is reachable over two separate paths and both report the same value (3 °C):**
    `cooling_device22/cur_state` (max 127) and
    `0000:00:04.0/tcc_offset_degree_celsius`. `[MEASUREMENT]` The fact that they track
    each other gives the TCC protocol **a free cross-check**.
11. **On the `asus-nb-wmi` platform node, `ppt_pl1_spl`, `ppt_pl2_sppt`, `ppt_fppt`,
    `nv_dynamic_boost` and `nv_temp_target` are present, mode 644 (root-writable).**
    `[MEASUREMENT]` The corpus closed the book on these as "ENODEV in asus-armoury"; the old path
    is **alive** and its values read back (5, 5, 5, 5, 75). Their effect was not measured.
12. **The decision thresholds were not invented; they were derived by measuring the noise floor.**
    A five-minute idle sampling run plus a controlled A/B/A load test produced the
    standard deviation of each signal's 5 s window mean (§4). For the one signal that
    could not be measured (`energy_uj`), the entry reads "threshold undetermined, this measurement must be made".

---

## 1. The contract: the `Outcome` enum made measurable

The enum in `00-STRATEGY.md` §4 is incomplete from a measurement standpoint. The case where no
measurement can be made and the case where a measurement was made and found no effect are
**not the same thing**, and today's enum collapses both into `WrittenNoEffect`. Proposed extension:

```rust
enum Outcome {
    /// written, read back, EFFECT measured with a delta above the threshold
    Applied { effect: Effect },
    /// written, read back, effect measured and stayed BELOW the threshold
    WrittenNoEffect { effect: Effect },
    /// written, read back, but the effect could not be measured (no instrument / no permission /
    /// precondition unmet — e.g. AC adapter too weak, dGPU asleep, not root)
    WrittenEffectUnmeasurable { reason: MeasurementBlocker },
    Rejected(i32),                         // errno — ENOTSUP 95, ENODEV 19, EACCES 13
    Reverted { culprit: String },          // written, then someone else overwrote it
}

struct Effect {
    metric: &'static str,   // "acpi_fan1_rpm" | "pkg_watt" | "mean_mhz" | ...
    a_mean: f64,            // mean of the A phases (drift removed)
    b_mean: f64,
    delta: f64,
    threshold: f64,         // decision threshold derived in §4
    n_repeats: u32,
}

enum MeasurementBlocker {
    NoInstrument,              // e.g. no dGPU temperature sensor
    NoPermission,              // energy_uj 0400, perf paranoid=2
    PreconditionUnmet(String), // "45 W adapter", "dGPU suspended", "no load generator"
    ThresholdUndetermined,     // the noise floor for this lever has not been measured yet
}
```

> **Why `WrittenEffectUnmeasurable` is mandatory.** Today's binary split leads `gud` to
> report "I am not root, so I could not see an effect" as "no effect". This is
> exactly the `asus-profil-oto` mistake the corpus warns about (logging the intent),
> just one level up.

---

## 2. (A) INSTRUMENT INVENTORY — measured on this machine

Rule: **never hard-code an index.** All the tables below show nodes resolved by
`name`; the `hwmonN` / `intel-rapl:N` / `cooling_deviceN` numbers change even within a single
session (`01-donanim-gercekleri.md`, measured).
**`constraint_N` indices are not hard-coded either** — they are resolved via `constraint_N_name`.

### 2.1 `/sys/class/powercap` — full dump `[MEASUREMENT 2026-07-31 21:30]`

```
/sys/class/powercap/
  intel-rapl              (control type root, only `enabled`)
  intel-rapl:0            name=package-0
  intel-rapl:0:0          name=core
  intel-rapl:0:1          name=uncore
  intel-rapl:0:2          name=dram
  intel-rapl-mmio         (control type root)
  intel-rapl-mmio:0       name=package-0
  intel-rapl-mmio:0:0     name=dram
```

| zone | `name` | `enabled` | `energy_uj` permission | `max_energy_range_uj` |
|---|---|---|---|---|
| `intel-rapl:0` | `package-0` | **1** | `-r--------` (0400, root) | `262143328850` |
| `intel-rapl:0:0` | `core` | 0 | 0400 | `262143328850` |
| `intel-rapl:0:1` | `uncore` | 0 | 0400 | `262143328850` |
| `intel-rapl:0:2` | `dram` | 0 | 0400 | `262143328850` |
| `intel-rapl-mmio:0` | `package-0` | **1** | 0400 | `262143328850` |
| `intel-rapl-mmio:0:0` | `dram` | 0 | 0400 | `262143328850` |

Constraints — **resolved by `constraint_N_name`, not by index**:

| zone | constraint | `_name` | `_power_limit_uw` | `_max_power_uw` | `_time_window_us` |
|---|---|---|---|---|---|
| `intel-rapl:0` | 0 | `long_term` | **110000000** | 25000000 | **27983872** |
| `intel-rapl:0` | 1 | `short_term` | **110000000** | 0 | **976** |
| `intel-rapl:0` | 2 | `peak_power` | **239000000** | 0 | *ENODATA* |
| `intel-rapl:0:0` | 0 | `long_term` | 0 | *ENODATA* | 976 |
| `intel-rapl:0:1` | 0 | `long_term` | 0 | *ENODATA* | 976 |
| `intel-rapl:0:2` | 0 | `long_term` | 0 | *ENODATA* | 976 |
| `intel-rapl-mmio:0` | 0 | `long_term` | **110000000** | 25000000 | **27983872** |
| `intel-rapl-mmio:0` | 1 | `short_term` | **110000000** | 0 | **976** |
| `intel-rapl-mmio:0` | 2 | `peak_power` | **239000000** | 0 | *ENODATA* |
| `intel-rapl-mmio:0:0` | 0 | `long_term` | 0 | *ENODATA* | 976 |
| `intel-rapl-mmio:0:0` | 1 | `short_term` | 0 | *ENODATA* | 976 |

**Derived facts:**

- Energy unit = `262143328850 / (2³²−1)` = **61.035 µJ/count**.
  (Theoretical `1/2¹⁴ J = 61.03515625 µJ`; the kernel's integer truncation explains the difference.)
- **Wraparound:** the counter is 32-bit. A full turn = **262 143 J**.
  - at 110 W, **2383 s ≈ 39.7 minutes**
  - at 20 W, **13107 s ≈ 3.6 hours**
  - at 5 W, **≈ 14.6 hours**
  → No protocol in this file (≤ 5 min) runs into a wrap, **but the code must still
  handle wrapping**: `delta = (e1 < e0) ? e1 + max_range − e0 : e1 − e0`.
- `constraint_0_max_power_uw = 25 W` **is not a ceiling, it is the nominal (TDP) power** —
  the corpus already reads this correctly (`01-donanim-gercekleri.md`).
- `intel-rapl:0:{0,1,2}` (`core`/`uncore`/`dram`) have **`enabled=0` and limit 0** →
  the sub-zones are off. Writing to them is meaningless, and no effect test should be run either.

### 2.2 ✅ CONTRADICTION — the corpus never lists `intel-rapl-mmio`

Under the heading "RAPL — the only working CPU power lever", `04-sysfs-haritasi.md` shows only
`intel-rapl:0`. **This machine has six powercap zones, and a second
`package-0` (`intel-rapl-mmio:0`) carries exactly the same three constraints.**
The corpus is not wrong, it is **incomplete** — and it conceals one of the most likely
explanations for the "the write stuck but there is no effect" failure (you wrote the MSR, the real limit is in MMIO).

### 2.3 DPTF power-limit metadata `[MEASUREMENT]`

`/sys/devices/pci0000:00/0000:00:04.0/power_limits/` — this reports **the range the firmware
allows**; it tells you in advance what powercap will accept:

```
power_floor_enable        644   0
power_floor_status        444   0
power_limit_0_max_uw      444   110000000     ← PL1 ceiling = 110 W
power_limit_0_min_uw      444     125000      ← PL1 floor = 0.125 W
power_limit_0_step_uw     444     500000      ← 0.5 W step
power_limit_0_tmax_us     444   32000000      ← PL1 tau upper bound = 32 s
power_limit_0_tmin_us     444   28000000      ← PL1 tau lower bound = 28 s
power_limit_1_max_uw      444   110000000
power_limit_1_min_uw      444   110000000     ← PL2 FIXED: min == max == 110 W
power_limit_1_step_uw     444     500000
power_limit_1_tmax_us     444          0
power_limit_1_tmin_us     444          0
```

**This table shapes protocol 3 all by itself:**

- A PL1 write must land on the 0.5 W lattice; an off-lattice value is silently rounded
  (the RAPL counterpart of the `floor` pitfall in the fan curve — absent from the corpus).
- **For PL2, `min == max == 110 W`** → the firmware does not consider PL2 changeable.
  `INFERENCE:` writing anything other than 110 W to `intel-rapl:0/constraint_1_power_limit_uw`
  will either be rejected or come back as `WrittenNoEffect`. **Protocol 3 measures this.**
- PL1's tau is confined to the 28–32 s range → **measurement window ≥ 2τ ≈ 60 s.**

The same PCI device also exposes (all `[MEASUREMENT]`):

```
tcc_offset_degree_celsius 644   3
workload_hint/workload_type_index    444   2
workload_hint/workload_hint_enable   644   1
workload_hint/notification_delay_ms  644   128
dlvr/dlvr_freq_mhz        444   2227.2
dvfs/ddr_data_rate_point_{0,1,2}  444  144 / 288 / 384
ptc_{0,1,2}_control/{enable,temperature_target,thermal_tolerance}  644  0 / 0 / 0
```

### 2.4 hwmon — full dump `[MEASUREMENT]`

`name` → node mapping (the numbers belong to this boot, **do not use them**):

```
hwmon0  ACAD                          (no inputs)
hwmon1  acpi_fan                      fan1_input
hwmon2  acpitz_0                      temp1_input
hwmon3  BAT1                          curr1_input, in0_input
hwmon4  nvme     (0000:01:00.0)       temp1..2
hwmon5  nvme     (0000:2e:00.0)       temp1..3
hwmon6  asus                          fan1_input, fan2_input, pwm1_enable, pwm2_enable
hwmon7  asus_custom_fan_curve         pwm{1,2}_auto_point{1..8}_{temp,pwm}, pwm{1,2}_enable
hwmon8  coretemp                      temp1 (Package id 0) + 20 cores
hwmon9  ucsi_source_psy_USBC000:001   curr1_input, in0_input
hwmon10 iwlwifi_1_8                   temp1_input
hwmon11 ucsi_source_psy_USBC000:002   curr1_input, in0_input
```

**Signals usable for effect measurement** (unit / permission / update / type):

| path (resolved via `name`) | unit | perm | update | type | wrap | read cost `[MEASUREMENT]` |
|---|---|---|---|---|---|---|
| `acpi_fan/fan1_input` | RPM, **1 RPM step** | 0444 | fresh on every read (`_FST` AML) | instant | none | **57 µs** median |
| `asus/fan1_input` (cpu_fan) | RPM, **100 RPM step** | 0444 | ~1.05 s | instant | none | **210 µs** median (WMI) |
| `asus/fan2_input` (gpu_fan) | RPM, 100 RPM step | 0444 | ~1.11 s | instant | none | ~210 µs |
| `coretemp/temp1_input` | m°C, 1000-unit step | 0444 | changes ~every 2.9 s | instant | none | **3.6 µs** |
| `thermal_zone7/temp` (`x86_pkg_temp`) | m°C, 1000-unit step | 0444 | changes ~every 0.80 s | instant | none | 6.1 µs |
| `thermal_zone5/temp` (`TCPU`) | m°C (+50 offset) | 0444 | changes ~every 0.78 s | instant | none | 6.4 µs |
| `thermal_zone0/temp` (`acpitz`) | m°C | 0444 | ~2.6 s | instant | none | ~6 µs |
| `cpufreq/policyN/scaling_cur_freq` | kHz | 0444 | scheduler tick (HZ=1000) | instant | none | **0.57 µs** |
| `cpufreq/policyN/cpuinfo_avg_freq` | kHz | 0444 | same | instant | none | 0.66 µs |
| `BAT1/current_now` | µA, **1000-unit step** | 0444 | EC, heavily filtered (τ≈15–30 s) | instant | none | 0.63 µs |
| `BAT1/voltage_now` | µV, 1000-unit step | 0444 | ~1.6 s | instant | none | ~0.6 µs |
| `cpu*/thermal_throttle/package_throttle_count` | count | 0444 | on event | **counter** | none (u64) | ~1 µs |
| `cpu*/thermal_throttle/package_throttle_total_time_ms` | ms | 0444 | on event | **counter** | none | ~1 µs |
| `cooling_device{TCC}/cur_state` | °C offset | 0644 | on write | instant | none | 1.4 µs |
| `powercap/.../energy_uj` | µJ | **0400 root** | ~1 ms (hardware) | **counter** | **wraps at 262 143 J** | unknown (unreadable) |

### 2.5 ⚠️ THE MOST IMPORTANT INSTRUMENT FINDING: `acpi_fan` = the `asus` fan at 100× the resolution

In the 375-sample A/B/A data set, **without a single exception**:

```
asus/fan1_input  ==  floor( acpi_fan/fan1_input / 100 ) * 100      375/375 samples
```

Verification samples `[MEASUREMENT]`:

| t (s) | `acpi_fan1` | `asus_fan1` | `floor(acpi/100)*100` |
|---|---|---|---|
| 43.6 | 3062 | 3000 | 3000 ✔ |
| 56.0 | 3406 | 3400 | 3400 ✔ |
| 59.2 | 2475 | 2400 | 2400 ✔ |
| 60.0 | 2833 | 2800 | 2800 ✔ |
| 63.2 | 2722 | 2700 | 2700 ✔ |

**The cause is in the kernel source:** `fan2_input_show` (and its sibling) in `asus-wmi.c` masks the
value it reads through WMI method `0x00110014` with `0xffff` and **multiplies it by 100**
(`sysfs_emit(buf, "%d\n", value * 100)`) — i.e. the EC keeps it in the hundreds digit.
On the `acpi_fan` side, `show_fan_speed()` in `drivers/acpi/fan_attr.c` →
`acpi_fan_get_fst()` → **re-evaluates the `_FST` AML method on every read, with no
cache**.

**Conclusion (harness rule):** the CPU fan's effect is **always** measured from `acpi_fan`.
The 100 RPM quantization of the `asus` hwmon adds σ = 100/√12 = **28.9 RPM** of noise
floor; the measured 5 s window noise of `acpi_fan` is **6.7 RPM** (§4). The difference is
**4.3× the sensitivity.**

> **There is no equivalent for the GPU fan.** `acpi_fan` exposes only `fan1_input`
> (PNP0C0B:00 is the only device with a tachometer; PNP0C0B:01..04 offer only `thermal_cooling`).
> GPU fan effect will be measured from `asus/fan2_input`, with 100 RPM quantization →
> **its threshold has to be three times higher.**

### 2.6 thermal_zone / cooling_device — full dump `[MEASUREMENT]`

```
thermal_zone0  acpitz        48000     step_wise   trip: critical 124000, hot 117000
thermal_zone1  INT3400       20000     step_wise   no trips
thermal_zone2  SEN1          41050     step_wise   critical 124050, hot 75050, passive 65050, active 60050/50050/40050
thermal_zone3  SEN2          39050     step_wise   critical 80050, hot 75050, passive 65050, active 60050/50050/40050
thermal_zone4  SEN3             50     step_wise   (same template)
thermal_zone5  TCPU          51050     step_wise   critical 110050, hot 110050, passive 110050, active 109050..103050
thermal_zone6  TCPU_PCI      51000     step_wise   passive -274000 (off)
thermal_zone7  x86_pkg_temp  51000     step_wise   passive -274000 ×2 (off)
thermal_zone8  iwlwifi_1     53000     step_wise   all -274000
```

```
cooling_device0..4    Fan                 cur=1/0/0/0/0   max=1      → PNP0C0B:00..04, BINARY (0/1)
cooling_device5..20   Processor           cur=0           max=3      → ACPI0007:00..0f (P-state throttling)
cooling_device21      intel_powerclamp    cur=0           max=100
cooling_device22      TCC Offset          cur=3           max=127    ← TCC OFFSET CANDIDATE, 0644
cooling_device23      iwlwifi             cur=0           max=19
```

**TCC Offset semantics (kernel source, `drivers/thermal/intel/intel_tcc_cooling.c`):**
`cur_state` = the TCC offset **in °C**; it reaches `MSR_IA32_TEMPERATURE_TARGET` through
`intel_tcc_get_offset(-1)` / `intel_tcc_set_offset(-1, state)`.
`max_state` = `intel_tcc_get_offset_mask()` = 127. The driver's model list
**contains `X86_MATCH_VFM(INTEL_PANTHERLAKE_L, NULL)`** → this CPU is supported.
`intel_tcc_cooling` is loaded according to `lsmod`. `[MEASUREMENT]`

Second path: `0000:00:04.0/tcc_offset_degree_celsius = 3` (0644).
**Both read 3** → two views of the same MSR. `INFERENCE:` writing one should change
the other; protocol 5 checks this in its first step (a free cross-check).

Its effect: TjMax (`coretemp/temp1_crit = 100000` → 100 °C) minus the offset =
the real throttle point. Offset 3 → ~97 °C. **Raising the offset lowers the throttle
point** — which is why protocol 5 picks a *large* offset (§5.5), so the effect can be
measured without heating the CPU to 97 °C.

### 2.7 `intel_uncore_frequency` `[MEASUREMENT]`

```
/sys/devices/system/cpu/intel_uncore_frequency/package_00_die_00/
  current_freq_khz       0400  (root!)  ← could not be read
  initial_max_freq_khz   0444  4300000
  initial_min_freq_khz   0444   400000
  max_freq_khz           0644  4300000
  min_freq_khz           0644   400000
```

⚠️ `current_freq_khz` is **0400** — unreadable unprivileged. Uncore effect
can only be measured as root. Single die, single package.

### 2.8 cpufreq / intel_pstate `[MEASUREMENT]`

16 policies (`policy0..policy15`), `scaling_driver = intel_pstate`,
`scaling_governor = powersave`, `status = active`.

```
energy_performance_available_preferences = default performance balance_performance balance_power power
energy_performance_preference            = performance     (0644)
scaling_cur_freq / cpuinfo_avg_freq      (0444)
intel_pstate/no_turbo        0644  0
intel_pstate/max_perf_pct    0644  100
intel_pstate/min_perf_pct    0644  9
intel_pstate/hwp_dynamic_boost 0644 0
```

Heterogeneous core map `[MEASUREMENT]` (thread placement during effect measurement must account for it):

| cpu | `cpu_capacity` | `cpuinfo_max_freq` | `base_frequency` | class (INFERENCE) |
|---|---|---|---|---|
| 0 | 1024 | 5 000 000 | 2 100 000 | P (preferred) |
| 1–3 | 1005 | 4 900 000 | 2 100 000 | P |
| 4–11 | 726 | 3 900 000 | 1 700 000 | E |
| 12–15 | 651 | 3 500 000 | 1 600 000 | LPE (INFERENCE) |

`/sys/devices/system/cpu/cpu*/topology/core_type` **does not exist** — classification rests
solely on `cpu_capacity`. `CONFIG_SCHED_MC_PRIO=y`. `[MEASUREMENT]`

**`scaling_cur_freq` and `cpuinfo_avg_freq` are byte-for-byte identical on this machine** — equal in
400 out of 400 samples. `[MEASUREMENT]` The reason is in the kernel config:

```
CONFIG_CPUFREQ_ARCH_CUR_FREQ=y
  "... scaling_cur_freq maintains the provision of a counter based frequency,
   for compatibility reasons."          (drivers/cpufreq/Kconfig.x86)
```

So both are derived from the APERF/MPERF counters. A read costs 0.57 µs → **it sends no IPI;
it returns the snapshot refreshed by the scheduler tick (CONFIG_HZ=1000)**.
`INFERENCE:` reading does not force a fresh sample; sampling faster than 10 Hz carries no information.

### 2.9 MSR and perf infrastructure `[MEASUREMENT]`

```
/dev/cpu/0/msr    crw------- root root 202,0     ← CONFIG_X86_MSR=y, but 0600
/dev/cpu/0/cpuid  crw------- root root 203,0
lsmod: intel_rapl_msr, intel_tcc_cooling, processor_thermal_rapl,
       intel_rapl_common, processor_thermal_soc_slider, int340x_thermal_zone
/proc/sys/kernel/perf_event_paranoid = 2
/proc/sys/kernel/nmi_watchdog        = 0
```

**The RAPL perf PMU — never mentioned in the corpus; the full dump is here:**

```
/sys/bus/event_source/devices/power/type = 37
/sys/bus/event_source/devices/power/events/
  energy-cores        = event=0x01
  energy-pkg          = event=0x02
  energy-ram          = event=0x03
  energy-gpu          = event=0x04
  *.scale             = 2.3283064365386962890625e-10     (= 2^-32 J)
  *.unit              = Joules
```

There is also an `msr` PMU: `aperf`, `mperf`, `pperf`, `tsc`, `smi` and
**`cpu_thermal_margin`** (`event=0x07`, `unit = C`, `snapshot = 1`) —
added in the Panther Lake era, it reports the throttle margin directly.

`dmesg` `[MEASUREMENT]`:
```
intel_rapl_msr: PL4 support detected (updated).
intel_rapl_msr: MSR-based RAPL PMU support enabled (updated)
intel_rapl_common: Found RAPL domain package / core / uncore / dram
proc_thermal_pci 0000:00:04.0: enabling device (0400 -> 0402)
asus_armoury: No matching power limits found for this system
```

**There is NO "locked by BIOS" line** → the RAPL PLs are not locked (if the kernel found them locked,
`rapl_detect_powerlimit()` would print `pr_info("%s:%s:%s locked by BIOS\n", ...)`,
and `rapl_write_pl_data()` would return `-EACCES`).

### 2.10 ⚠️ MEASURED: unprivileged `perf_event_open(power/energy-pkg)` = EACCES

The following C program was written, compiled and run both idle and under load:

```
power PMU type=37  paranoid=2
energy-pkg    COULD NOT OPEN: Permission denied (errno 13)
energy-cores  COULD NOT OPEN: Permission denied (errno 13)
energy-gpu    COULD NOT OPEN: Permission denied (errno 13)
energy-ram    COULD NOT OPEN: Permission denied (errno 13)
```

Reason: RAPL events must be opened **system-wide** (per-cpu, `pid = -1`);
`perf_event_paranoid ≥ 1` closes that off to unprivileged users.

**One of three fixes the user must run (all require root):**

```bash
# (a) temporary, for the duration of the harness — leaves the least persistent trace
sudo sysctl -w kernel.perf_event_paranoid=0
#     revert:
sudo sysctl -w kernel.perf_event_paranoid=2

# (b) grant the capability to this binary only — without changing the system setting
sudo setcap cap_perfmon=ep ./rapl-perf

# (c) run as root
sudo ./rapl-perf 3
```

> **This has a direct consequence for `gud`'s architecture.** `06-rust-stack.md` §12
> open question 8: "Is it possible to run `gud` unprivileged with `User=`? … which
> capability set suffices was not measured." **Part of the answer has now been measured
> for energy measurement: `CAP_PERFMON` suffices, `CAP_SYS_RAWIO` and root are not needed** — because
> the perf PMU can be used instead of `energy_uj` (0400) and `/dev/cpu/*/msr` (0600).
> The other levers (sysfs writes, hidraw) still need separate privileges.

### 2.11 `power_supply` and the ⚠️ 45 W adapter pitfall `[MEASUREMENT]`

```
ACAD                          type=Mains   online=1     (NO current/voltage fields)
BAT1                          type=Battery status="Not charging" capacity=82
   current_now=5000 µA  voltage_now=16821000 µV
   charge_now=4659000  charge_full=5704000  charge_full_design=5650000
   charge_control_end_threshold=80   cycle_count=0
ucsi-source-psy-USBC000:001   type=USB     online=1  status=Charging
   voltage_now=20000000 µV  current_now=2250000 µA  current_max=3000000
   voltage_max=20000000  voltage_min=5000000  usb_type="C [PD] PD_PPS"
ucsi-source-psy-USBC000:002   type=USB     online=0  (all zero)
```

**20 V × 2.25 A = 45 W.** And in the A/B/A load test `[MEASUREMENT]`:

| phase | course of `BAT1/current_now` |
|---|---|
| A1 (idle, 20 s) | 1 000 → 5 000 µA (≈ 0.08 W) |
| B (16-thread AVX2-FMA load, 30 s) | 3 000 → **1 132 000 µA**, a clean ramp |
| A2 (idle) | drops to 40 000 µA 3.2 s after the load ends, then decays exponentially |

`charge_now` went 4 671 000 → 4 659 000 over the test (a 12 mAh drop) → **the battery really is
discharging.** So although the machine is "on AC", once the system exceeds 45 W it draws the difference from the battery.

**Three hard consequences for the harness:**

1. **No test that targets PL1 = 110 W is valid with this adapter.** The limiter becomes
   the power supply, not RAPL; it must return
   `WrittenEffectUnmeasurable(PreconditionUnmet("45 W adapter"))`.
   The adapter is recorded at the start of every protocol, and if
   `voltage_now × current_max` < target PL1 + 25 W the test is **skipped**.
2. **At the same time this is a free system-level power meter.** The battery discharge current is an
   **unprivileged** measure of how far the system overshoots the adapter ceiling.
   But: it is heavily filtered (τ ≈ 15–30 s `INFERENCE`), quantized to 1 mA, and it is a
   derived signal that only works **when the ceiling is exceeded**. Weak as a decision
   metric, valuable as a confirmation metric.
3. `BAT1` **does not expose `power_now`** (the corpus is right): power = `current_now ×
   voltage_now / 1e12` W. Resolution = 1 mA × 16.84 V ≈ **16.8 mW**.
   `current_now` is **unsigned** — `status` is what tells you charge from discharge.

### 2.12 dGPU — measurement rule `[MEASUREMENT]`

```
/sys/bus/pci/devices/0000:02:00.0/power/runtime_status   = suspended
/sys/bus/pci/devices/0000:02:00.0/power_state            = D3cold
/sys/bus/pci/devices/0000:02:00.0/power/runtime_suspended_time = 8386422
/sys/bus/pci/devices/0000:02:00.0/power/runtime_active_time    =  870011
systemctl is-active nvidia-powerd   = active
systemctl is-enabled nvidia-powerd  = enabled
```

`/proc/driver/nvidia/gpus/0000:02:00.0/power` — readable **without waking the card**:

```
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
```

> **HARNESS RULE (mandatory, in every protocol):**
> ```
> An nvidia-smi / NVML call WAKES the dGPU.
> Read /sys/bus/pci/devices/0000:02:00.0/power/runtime_status before calling.
> If it says "suspended", DO NOT CALL — return WrittenEffectUnmeasurable(PreconditionUnmet("dGPU suspended")).
> ```
> Source: the NVIDIA/open-gpu-kernel-modules #905 discussion and Arch forum threads;
> users moved from `nvidia-smi` to reading `power_state`/`runtime_status`.
> The corpus reached the same conclusion on this machine (`04-sysfs-haritasi.md`).
> **The PCI address is never hard-coded** — it is found by scanning for vendor `0x10de`
> (`01:00.0` is an NVMe on this machine).

### 2.13 iGPU (`xe`) — bonus instrument `[MEASUREMENT]`

Never mentioned in the corpus; when the iGPU lever is touched, this is where the effect is measured:

```
/sys/class/drm/card0/device/tile0/gt0/freq0/
  act_freq 444 2400   cur_freq 444 2367   max_freq 644 2500   min_freq 644 700
  rp0_freq 2500   rpa_freq 2500   rpe_freq 700   rpn_freq 100
  power_profile 644  [base] power_saving
/sys/class/drm/card0/device/tile0/gt1/freq0/   (media engine)
  act_freq 600  cur_freq 600  max_freq 1200  min_freq 600
```

`act_freq` = the frequency actually achieved → **the "effect" metric for the iGPU is ready-made and 0444.**

---

## 3. (B) SOURCE RESEARCH

### 3.1 `energy_uj` semantics — kernel documentation

`Documentation/power/powercap/powercap.rst` (v7.1), verbatim quotes:

| attribute | definition in the documentation |
|---|---|
| `energy_uj` | *"Current energy counter in micro joules. Write "0" to reset. If the counter can not be reset, then this attribute is read only."* |
| `max_energy_range_uj` | *"Range of the above energy counter in micro-joules."* |
| `constraint_X_name` | *"An optional name of the constraint"* |
| `constraint_X_power_limit_uw` | *"Power limit in micro watts, which should be applicable for the time window specified by constraint_X_time_window_us."* |
| `constraint_X_time_window_us` | *"Time window in micro seconds."* |
| `enabled` | *"Enable/Disable controls at zone level or for all zones using a control type."* |

Source: https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/power/powercap/powercap.rst

**The documentation does not explain wrapping.** ⚠️ `max_energy_range_uj` only says "range";
that the counter resumes from zero after it wraps **is not stated in the documentation** — it is
derived from the kernel code: `get_max_energy_counter()` applies
`ENERGY_STATUS_MASK = GENMASK(31,0)` → 32 bits, incrementing mod 2³². The harness code has to assume this.
(`drivers/powercap/intel_rapl_common.c`)

### 3.2 Why `energy_uj` is 0400 — commit and date

```
commit 949dd0104c496fa7c14991a23c03c62e44637e71
Author:  Len Brown <len.brown@intel.com>
Subject: powercap: restrict energy meter to root access
Author date:    2020-11-10
Committer date: 2020-11-10 16:40:57
File: drivers/powercap/powercap_sys.c
  line 370:  S_IWUSR | S_IRUGO  →  S_IWUSR | S_IRUSR
  line 372:  S_IRUGO            →  S_IRUSR
Version: v5.10-rc4
```

Rationale (summary of the commit message): unprivileged users reading power data opens the door to
security attacks; privileged consumers such as `thermald` need the data, so restricting the
permissions was preferred over `CONFIG_INTEL_RAPL=n`.

The attack is named **PLATYPUS**; Intel assigned CVE-2020-8694 (Linux) and CVE-2020-8695 (SGX).
AES-NI keys (even inside an SGX enclave) and KASLR could be leaked through the power
side channel.

Sources:
- https://api.github.com/repos/torvalds/linux/commits/949dd0104c496fa7c14991a23c03c62e44637e71
- https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/advisory-guidance/running-average-power-limit-energy-reporting.html
- https://bugzilla.redhat.com/show_bug.cgi?id=CVE-2020-8694
- https://github.com/moby/moby/security/advisories/GHSA-jq35-85cj-fj4p (the same problem in containers)

### 3.3 The difference between MSR and MMIO RAPL

**Why there are two of them** — from the cover letter of the series that added MMIO RAPL support,
Zhang Rui, **2019-07-04**, verbatim:

> *"Currently, we only have RAPL MSR interface in Linux kernel, this brings
> problems on some platforms that BIOS performs a low power limits via the MMIO
> interface by default. This results in poor system performance, and there is no
> way for us to change the MMIO MSR setting in Linux."*

Source: https://patchwork.kernel.org/project/linux-pm/cover/1562258085-3165-1-git-send-email-rui.zhang@intel.com/

**Register-level differences (kernel source):**

| | MSR path | MMIO path |
|---|---|---|
| module | `intel_rapl_msr` | `processor_thermal_rapl` (int340x) |
| control type name | `intel-rapl` | `intel-rapl-mmio` |
| access | `MSR_PKG_POWER_LIMIT` etc., `rdmsrq_safe_on_cpu` / `smp_call_function_single` | MCHBAR PCU, `readq`/`writeq` |
| package register offsets | MSR addresses | `reg_unit = 0x5938`, `regs[PACKAGE] = {0x59a0, 0x593c, 0x58f0, 0, 0x5930, 0x59b0}` |
| package limits | `BIT(POWER_LIMIT2)` (+PL4 if detected) | `BIT(POWER_LIMIT2) \| BIT(POWER_LIMIT4)` |
| DRAM | separate domain | `regs[DRAM] = {0x58e0, 0x58e8, 0x58ec, 0, 0}` |

`0x59a0` = **PACKAGE_RAPL_LIMIT (0_0_0_MCHBAR_PCU)** — documented in the Intel EDC
(Core Ultra H/U series CFG/MEM registers).

**Which one wins?** — ⚠️ **unknown.** None of the sources I found documents how the
hardware arbitrates when the two interfaces are written *at the same time* with different
values. The kernel does not arbitrate either: they register as two separate powercap
control types and know nothing about each other.
`INFERENCE:` On most client parts these two are two windows onto the same PUNIT register and
the last writer wins; but on some parts they are separate registers and the effective limit is
**their minimum**. **Protocol 3 measures exactly this question** (MSR alone,
MMIO alone, both together — three separate scenarios).

### 3.4 PL1 / PL2 tau semantics — this is what determines the measurement duration

The kernel's `rapl_default_compute_time_window()`, Intel SDM formula **2^Y × (1 + F/4)**:

```c
if (!to_raw) {
    f = (value & 0x60) >> 5;
    y = value & 0x1f;
    value = (1ULL << y) * (4 + f) * rd->time_unit / 4;
} else {
    y = ilog2(value);
    f = div64_u64(4 * (value - BIT_ULL(y)), BIT_ULL(y));
    value = (y & 0x1f) | ((f & 0x3) << 5);
}
```
7-bit encoding: bit[4:0] = Y, bit[6:5] = F.

**Values measured on this machine `[MEASUREMENT]`:**

| constraint | `_time_window_us` | seconds | meaning |
|---|---|---|---|
| `long_term` (PL1) | 27 983 872 | **27.98 s** | long-term averaging window |
| `short_term` (PL2) | 976 | **0.976 ms** | burst/turbo window |
| `peak_power` (PL4) | *ENODATA* | — | no window concept, instantaneous current protection |

**Direct translation into protocol design:**

- **A PL1 effect requires ≥ 2τ = 56 s of sustained load.** A 30 s B phase **cannot see**
  a PL1 change — because RAPL has not yet filled its average over that window.
  → In the PL1 protocol the phase duration is **90 s** (30 s warm-up + 60 s measurement).
- **A PL2 effect shows up in ~1 ms**, but the measuring instrument (fan 1 s, temperature 0.8 s,
  frequency tick) is nowhere near that fast. → For PL2, **5 s windows are enough**,
  total phase 20 s.
- If PL1 and PL2 are changed at the same time, you cannot tell which one acted →
  **they are tested separately in the protocol.**

### 3.5 turbostat — package, version, privilege, Panther Lake

`pacman -Si turbostat` `[MEASUREMENT 2026-07-31]`:

```
Repository      : extra
Name            : turbostat
Version         : 7.1.5-1            ← the SAME version as the running kernel
Description     : Report processor frequency and idle statistics
Architecture    : x86_64
Licenses        : GPL-2.0-only
Groups          : linux-tools        ← group name; the PACKAGE NAME is "turbostat"
Provides        : None
Depends On      : glibc  libcap      ← only two dependencies
Download Size   : 265.93 KiB
```

> ⚠️ **CONTRADICTION — the corpus says "installing linux-tools is a precondition".**
> `07-gu606ax-panther-lake.md` §9.7: *"turbostat → not installed (linux-tools; the right way
> to measure the RAPL effect)"* and *"installing `linux-tools` is a precondition for the second
> measurement."* **On Arch, `linux-tools` is not a package, it is a GROUP.**
> The only package that needs installing is `turbostat` (266 KiB, glibc + libcap).
> Installing the `linux-tools` group also drags in `perf` (3.17 MiB, ~20 dependencies), `cpupower`,
> `bpf`, `x86_energy_perf_policy` and the rest — **unnecessary.**
> The correct command is `sudo pacman -S turbostat` (not the group).

**Privilege requirement** (turbostat man page):

> *"must be run as root"* — the alternative:
> `setcap cap_sys_rawio=ep ./turbostat` **and** `chmod +r /dev/cpu/*/msr`.
> The tool **only reads** `/dev/cpu/*/msr`, it never writes.

On this machine `/dev/cpu/0/msr` = `crw------- root root` → so `chmod +r` needs root too.
`CONFIG_X86_MSR=y` (built in, not a module) → `modprobe msr` is not needed. `[MEASUREMENT]`

**Columns** (definitions from the man page):

| column | definition |
|---|---|
| `Avg_MHz` | *"actual number of elapsed cycles divided by the entire sample interval — including idle time"* |
| `Busy%` | percentage of time the processor was active (MPERF_delta/TSC_delta) |
| `Bzy_MHz` | mean frequency during active execution only |
| `TSC_MHz` | TSC frequency |
| `PkgTmp` | package temperature (in the summary row, the maximum across cores) |
| `CoreTmp` | per-core temperature |
| **`PkgWatt`** | *"Watts consumed by the whole package"* — **from the RAPL MSR** |
| `CorWatt` | watts of the core portion of the package |
| `GFXWatt` | watts of the graphics domain (client processors only) |
| `RAMWatt` | (not documented in this man page, but present in the tool) |

Options: `--interval <s>` (default 5 s), `--show <columns>`,
`--hide`, `--out <file>`, `--Summary`, `--add`, `--debug`.
`--num_iterations`, `--quiet` and `--enable` are not documented in this man page
(they exist in the tool, version-dependent — **verify with `turbostat --help` once installed**).

**Panther Lake support:** Panther Lake and Clearwater Forest platform support landed in
turbostat with **kernel 6.14**; `turbostat.c` contains an `INTEL_PANTHERLAKE_L`
entry. The same release also began reporting the `RAPL SysWatt` column by default.
Since the version to be installed is 7.1.5, **support is certain.**
Source: https://www.phoronix.com/news/Turbostat-Intel-CWF-PTL

**Recommended invocation for the harness** (the user runs it as root):

```bash
sudo turbostat --quiet --interval 1 --num_iterations 60 \
  --show Package,Avg_MHz,Busy%,Bzy_MHz,PkgTmp,PkgWatt,CorWatt,GFXWatt \
  --out /tmp/gu-harness/turbostat-B.txt
```
(If `--quiet`/`--num_iterations` turn out to be unsupported, `--Summary` + `timeout 60` gives
the same result — verify after installing.)

### 3.6 Load generators — determinism and core pinning

Four candidates were compared. **Two were actually measured on this machine.**

| generator | installed? | determinism | pinning | notes |
|---|---|---|---|---|
| `stress-ng` | **no** (`cachyos-extra-v3`, 0.21.04-2.1, 10 dependencies) | **weak** — its own documentation warns | has `--taskset` | see below |
| `openssl speed -multi N` | yes (`/usr/bin/openssl`) | medium | externally via `taskset` | AES-NI: **not** power-hungry |
| `yes > /dev/null` | yes | very weak | `taskset` | runs in kernel mode, does not heat the RAPL core domain |
| **`gu-load` (in this file, AVX2-FMA)** | compiled locally (gcc present) | **measured: CV 2.53%** | built-in `pthread_setaffinity_np` | recommended |

**`stress-ng`'s determinism warning — from its own documentation:**
> The bogo ops figure "must not be used as an accurate benchmark metric";
> unless the run time approaches 60 s, `bogo ops/s (usr+sys time)` drifts;
> when several instances are run on the same CPU under `taskset`, context
> switching corrupts both the expected load and the bogo ops report.
> Sources: https://wiki.ubuntu.com/Kernel/Reference/stress-ng ,
> https://github.com/ColinIanKing/stress-ng/issues/391 ,
> https://www.mankier.com/1/stress-ng

**`sysbench`** (not installed, `cachyos-extra-v3` 1.0.20-2.1) depends on `luajit`,
`mariadb-libs` and `postgresql-libs` → **unacceptable weight next to a 266 KiB
turbostat**, and its CPU test is a single-threaded prime sieve that does not use
AVX → unsuitable for testing a power lever. `s-tui` depends on the `stress` package
and is itself a TUI — it cannot be driven from a script.

**Repeatability measured on this machine `[MEASUREMENT]`:**

`gu-load`, 16 threads, 6 s, 10 s of cooldown in between, 7 runs:

```
run0  iters=4.8775e+15   pkg 52→64 °C
run1  iters=4.7169e+15   pkg 49→58 °C
run2  iters=4.9427e+15   pkg 51→66 °C
run3  iters=5.1400e+15   pkg 50→67 °C
run4  iters=4.8097e+15   pkg 50→60 °C
run5  iters=4.8374e+15   pkg 50→59 °C
run6  iters=4.8413e+15   pkg 50→60 °C

raw:  mean=4.8808e+15  std=1.233e+14   CV = 2.53%
linear drift slope = −0.00 %/run   (i.e. NO MONOTONIC DRIFT)
A/B/A deltas [(v[i]+v[i+2])/2 − v[i+1]]:
   +3.96 %   −0.29 %   −5.40 %   +3.67 %   −0.24 %
A/B/A delta std = 3.40%   |max| = 5.40%
```

4 threads, `taskset -c 0-3` (P cores), 8 s, 5 runs:

```
2.18652e+15 / 2.33848e+15 / 2.23397e+15 / 2.23044e+15 / 2.42407e+15
CV = 3.79%      A/B/A deltas: −5.618 %  +2.212 %  +4.319 %
```

> ⚠️ **A counter-intuitive measurement: pinning made things WORSE** (CV 2.53% → 3.79%).
> `INFERENCE:` with 16 threads running, the background noise is a small fraction of the
> total work; with 4 threads the same noise grows proportionally. On top of that, on
> heterogeneous cores (`cpu_capacity` 1024/1005/726/651) turbo residency varies from run to
> run. **Conclusion: on this machine throughput is a weak effect detector.**
> Frequency/temperature/fan should be preferred as the decision metric; throughput is only a
> **confirmation** metric.

**Background noise was measured** (the real state during the test) `[MEASUREMENT]`:

```
load average: 2,27 / 2,62 / 2,67
%CPU  COMMAND
52,6  claude-desktop
30,0  claude-desktop
22,1  brave
11,6  claude
10,7  gnome-shell
 9,6  brave
```

**This means every noise floor in §4 is an UPPER BOUND.**
In a clean session (browser closed) the thresholds could be pushed lower still.
**Every protocol records `loadavg` and warns if the 1-minute average is > 0.5.**

### 3.7 Fan RPM source and latency — kernel source + measurement

**The source side (kernel):**
- `asus` hwmon: `asus-wmi.c`, `fanN_input_show` → WMI DSTS (`0x00110014` for the GPU
  fan), value `& 0xffff`, then **`* 100`**. → resolution only in the hundreds digit.
- `acpi_fan` hwmon: `drivers/acpi/fan_attr.c` `show_fan_speed()` →
  `acpi_fan_get_fst()` → **the `_FST` AML method is re-evaluated on every read, with no
  cache** (`CONFIG_ACPI_FAN=y` `[MEASUREMENT]`).

**Measured update latencies `[MEASUREMENT]`, 10 Hz × 40 s idle:**

| signal | changes / 400 samples | mean Δt | resolution |
|---|---|---|---|
| `acpi_fan/fan1_input` | 296 | 0.13 s | 1 RPM |
| `asus/fan1_input` | 37 | 1.05 s | 100 RPM |
| `asus/fan2_input` | 35 | 1.11 s | 100 RPM |
| `coretemp/temp1_input` | 12 | 2.89 s | 1000 m°C |
| `thermal_zone7/temp` | 51 | 0.80 s | 1000 m°C |
| `thermal_zone5/temp` | 52 | 0.78 s | 1000 m°C |
| `BAT1/voltage_now` | 24 | 1.58 s | 1000 µV |
| `BAT1/current_now` | 5 | 9.08 s | 1000 µA |

**And the number that really matters — the EC's fan controller latency `[MEASUREMENT]`:**

```
t = 20.0 s   16-thread AVX2 load STARTED
t = 20.8 s   package temperature 48 → 63 °C  (0.8 s)
t = 20.0..43.0 s  acpi_fan1 inside the idle band (2642..2743 RPM) — DID NOT MOVE AT ALL
t = 43.2 s   acpi_fan1 = 2982   ← first departure.  LATENCY = 23.2 s
t = 50.0 s   load ENDED
t = 56.0 s   acpi_fan1 = 3406   ← PEAK, 6 s AFTER the load ended
t = 58.8 s   drops to 2570, then damped oscillation
t = 65.0 s   back inside the idle band
```

> **This single measurement dictates the design of the fan protocol.**
> Every "watch the fan RPM" suggestion in the corpus (03 §10 question 3, 01 §15 question 7)
> ignores the latency. **A 30-second A/B/A cannot measure the effect of
> `pwm1_enable=1`** — it will even return a wrong-signed result (the load phase's RPM comes
> out low and the following idle phase's RPM high; the raw data in §4 shows exactly
> this: B phase mean 2760 RPM, A2 phase mean 2812 RPM).
> **Phase duration ≥ 90 s, and the first 45 seconds of every phase are discarded.**

---

## 4. THE NOISE FLOOR — measured; this is where the thresholds come from

Method: an A/B/A pattern (A1 idle 20 s → B load 30 s → A2 idle 25 s), 5 Hz sampling,
375 samples. Plus a separate, fully idle 10 Hz × 40 s run. For each signal the standard
deviation of the **5-second window means** was computed — since the decision rests on a
window mean rather than on a single sample, that is the correct measure of noise.

### 4.1 Phase means `[MEASUREMENT]`

| signal | A1 (idle) | B (16-thread AVX2) | A2 (idle) |
|---|---|---|---|
| package temperature (°C) | 48.4 ± 0.8 | **65.4 ± 3.4** | 52.4 ± 3.5 |
| TCPU (°C) | 47.6 ± 1.6 | **64.9 ± 2.9** | 51.2 ± 2.4 |
| `asus/fan1_input` (RPM) | 2634 ± 47 | 2714 ± 135 | 2761 ± 200 |
| `asus/fan2_input` (RPM) | 2370 ± 46 | 2429 ± 125 | 2472 ± 195 |
| `acpi_fan/fan1_input` (RPM) | 2683 ± 25 | 2761 ± 130 | 2813 ± 195 |
| mean frequency over 16 CPUs (MHz) | 1710 ± 354 | **2945 ± 229** | 1642 ± 354 |
| `BAT1` power (W) | 0.0 ± 0.0 | **12.9 ± 5.2** | 2.6 ± 5.9 |

⚠️ The fan rows coming out **B < A2** is a genuine measurement, not a malfunction — it is a
direct consequence of the 23 s latency in §3.7.

### 4.2 Distribution of the 5-second window means — **the basis of the thresholds** `[MEASUREMENT]`

```
A1 (fully idle, thermally settled):
   w0: meanMHz=1618,9  pkgC=48,72  acpiFan=2690,6
   w1: meanMHz=1865,0  pkgC=48,00  acpiFan=2676,3
   w2: meanMHz=1606,7  pkgC=48,68  acpiFan=2689,6
   w3: meanMHz=1750,3  pkgC=48,24  acpiFan=2677,0
   → window-mean std:  MHz = 105,6   pkgC = 0,30   fan = 6,7

B (steady 16-thread load):
   w0: 2872,9 / 61,76 / 2690,6
   w1: 2966,1 / 64,64 / 2705,0
   w2: 2941,8 / 64,60 / 2697,9
   w3: 3107,7 / 68,00 / 2680,6
   w4: 2808,8 / 66,04 / 2808,7
   w5: 2970,9 / 67,32 / 2981,0
   → window-mean std:  MHz = 92,5   pkgC = 2,05   fan = 107,4

A2 (idle but still cooling — CONTAINS DRIFT):
   → window-mean std:  MHz = 100,1   pkgC = 1,72   fan = 131,8
```

> The high `fan` std in B and A2 is not noise, it is **the fan still being in motion** —
> that is, the latency itself. The real fan noise floor is the **6.7 RPM** from A1,
> and it only applies once the fan has settled.

### 4.3 Derived decision thresholds

**Rule:** threshold = `3 × σ_window` (roughly 99.7% confidence), window length 5 s.
Lengthening the window by a factor of `k` lowers σ by ≈ `√k` (assuming independent
samples, `INFERENCE`). The table below gives both the 5 s and the 30 s window.

| metric | instrument | σ (5 s window) `[MEASUREMENT]` | threshold @5 s (3σ) | σ (30 s, via √6) | **threshold @30 s (3σ)** |
|---|---|---|---|---|---|
| CPU fan RPM | `acpi_fan/fan1_input` | **6.7 RPM** | 20 RPM | 2.7 RPM | **8 RPM** |
| CPU fan RPM (the bad path) | `asus/fan1_input` | ≥ 28.9 RPM (quantization) | 87 RPM | 11.8 | **36 RPM** |
| GPU fan RPM | `asus/fan2_input` | ≥ 28.9 RPM | 87 RPM | 11.8 | **36 RPM** |
| package temperature (settled) | `coretemp/temp1_input` | **0.30 °C** | 0.9 °C | 0.12 °C | **0.4 °C** |
| package temperature (under load) | same | 2.05 °C | 6.2 °C | 0.84 °C | **2.5 °C** |
| mean frequency (16 CPUs) | `scaling_cur_freq` | **92–106 MHz** | 320 MHz | 43 MHz | **130 MHz** |
| work done (throughput) | `gu-load` | CV 2.53%; A/B/A delta std 3.40% | — | — | **10%** (3 × 3.40) |
| battery power | `BAT1` | 5.2 W (under load) | 15.6 W | 2.1 W | **6.4 W** |
| package power (RAPL) | `energy_uj` / perf | **COULD NOT BE MEASURED (no permission)** | — | — | **threshold undetermined** |
| uncore frequency | `current_freq_khz` | **COULD NOT BE MEASURED (0400)** | — | — | **threshold undetermined** |
| dGPU power | NVML | **NOT MEASURED (card asleep)** | — | — | **threshold undetermined** |

### 4.4 The three metrics whose threshold could not be determined — what to do

**(a) `PkgWatt` / `energy_uj` — the project's single most important metric, and it has no threshold.**
It could not be measured because `energy_uj` is 0400, `/dev/cpu/*/msr` is 0600, and `perf_event_paranoid=2`.

> **MEASUREMENT FOR THE USER TO RUN (to derive the threshold, ~4 minutes):**
> ```bash
> # 1) temporarily open up the perf PMU
> sudo sysctl -w kernel.perf_event_paranoid=0
>
> # 2) fully idle, 12 × 5 s windows → σ_idle
> for i in $(seq 12); do ./rapl-perf 5; done | grep energy-pkg
>
> # 3) under steady load, 12 × 5 s windows → σ_load
> ./gu-load 16 70 >/dev/null &
> sleep 5; for i in $(seq 12); do ./rapl-perf 5; done | grep energy-pkg
> wait
>
> # 4) revert
> sudo sysctl -w kernel.perf_event_paranoid=2
> ```
> Threshold = `3 × pstdev(the watt values of the load windows)`.
> **Expectation (INFERENCE, unverified):** σ ≈ 0.5–1.5 W → threshold ≈ 2–5 W.
> Until this number is measured, protocol 3's (RAPL) verdict **cannot be issued**.

**(b) uncore frequency** — `current_freq_khz` is 0400. It is derived as root with the same
method (12 × 5 s idle + 12 × 5 s load). But uncore is a secondary metric for the RAPL
lever; it is not a priority.

**(c) dGPU power** — the card is `suspended`. The measurement can only be made while the card is
awake, and **waking it changes the test itself** (coming out of D3cold shifts the power
profile completely). Protocol 6 runs the dGPU lever **only when the card is already awake**;
if it is asleep it returns `WrittenEffectUnmeasurable`.

### 4.5 Drift, and what A/B/A actually corrects

In the `gu-load` repeatability test the **measured linear drift slope came out at ~0
(−0.00 %/run)** `[MEASUREMENT]` — i.e. across a sequence of 7 × 16 s on this machine there is
**no** systematic shift caused by monotonic heat build-up. The remaining variance is random.

**A/B/A is mandatory nonetheless**, because:
1. The absence of drift was measured **under these conditions** (10 s cooldown, light load). In a
   test that lowers PL1 the B phase is far longer and hotter; that is where drift comes from.
2. The fan latency (23 s) is precisely a source of drift, and A/B/A cancels it
   **partially** (once A1 and A2 are averaged).
3. The background load (browser, shell) changes over time; averaging A1 and A2
   removes this to first order.

**The statistic used:**
```
A_ref   = (A1_mean + A2_mean) / 2      ← linear drift cancellation
delta   = B_mean − A_ref
verdict : |delta| > threshold   →  Applied
          |delta| ≤ threshold   →  WrittenNoEffect
```
At least **3 repetitions** (A1 B A2 B A3 …) are run and the median of the repetitions is
taken; the `|max|` error of a single A/B/A was measured: **5.40%** for throughput.

---

## 5. (C) PROTOCOL DESIGN

### 5.0 Shared infrastructure — three files

All of them go under `~/gu-harness/`. **No external dependencies:** only `gcc`,
`python3` (stdlib) and `coreutils`. All three were compiled/run on this machine.

#### 5.0.1 `gu-load.c` — deterministic AVX2-FMA load generator

Compilation and the repeatability measurement are in §3.6. `gcc`, `clang`, `cargo` and `rustc`
are installed on this machine `[MEASUREMENT]`. CPU flags: `aes avx avx2 sha_ni avx_vnni vaes`
— **NO AVX-512** `[MEASUREMENT]`, which is why the inner loop is AVX2/FMA.

```c
/* gu-load: deterministic AVX2-FMA load generator with no external dependencies.
 * Build:  gcc -O2 -mavx2 -mfma -pthread -o gu-load gu-load.c
 * Usage:  ./gu-load <thread_count> <seconds> [pin_start_cpu]
 * Output: total number of FMA operations (work done) -> throughput metric
 */
#define _GNU_SOURCE
#include <immintrin.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <stdint.h>

static volatile int dur = 0;
static double secs = 5.0;

typedef struct { int cpu; unsigned long long iters; } arg_t;

static double now(void) {
    struct timespec ts; clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec + ts.tv_nsec * 1e-9;
}

static void *work(void *p) {
    arg_t *a = (arg_t *)p;
    if (a->cpu >= 0) {
        cpu_set_t s; CPU_ZERO(&s); CPU_SET(a->cpu, &s);
        pthread_setaffinity_np(pthread_self(), sizeof(s), &s);
    }
    __m256d x0 = _mm256_set1_pd(1.0000001), x1 = _mm256_set1_pd(1.0000002);
    __m256d x2 = _mm256_set1_pd(1.0000003), x3 = _mm256_set1_pd(1.0000004);
    __m256d x4 = _mm256_set1_pd(1.0000005), x5 = _mm256_set1_pd(1.0000006);
    __m256d k  = _mm256_set1_pd(0.9999999);
    unsigned long long n = 0;
    double t_end = now() + secs;
    while (!dur) {
        for (int i = 0; i < 4096; i++) {
            x0 = _mm256_fmadd_pd(x0, k, k); x1 = _mm256_fmadd_pd(x1, k, k);
            x2 = _mm256_fmadd_pd(x2, k, k); x3 = _mm256_fmadd_pd(x3, k, k);
            x4 = _mm256_fmadd_pd(x4, k, k); x5 = _mm256_fmadd_pd(x5, k, k);
        }
        n += 4096ULL * 6;
        if ((n & 0xFFFFF) == 0 && now() > t_end) break;
    }
    double sink[4]; _mm256_storeu_pd(sink, _mm256_add_pd(_mm256_add_pd(x0,x1),
                    _mm256_add_pd(_mm256_add_pd(x2,x3), _mm256_add_pd(x4,x5))));
    if (sink[0] == 12345.6789) printf("");
    a->iters = n;
    return NULL;
}

int main(int argc, char **argv) {
    int nt = argc > 1 ? atoi(argv[1]) : 1;
    secs   = argc > 2 ? atof(argv[2]) : 5.0;
    int pin_base = argc > 3 ? atoi(argv[3]) : -1;
    pthread_t *th = calloc(nt, sizeof(*th));
    arg_t *ar = calloc(nt, sizeof(*ar));
    for (int i = 0; i < nt; i++) {
        ar[i].cpu = pin_base >= 0 ? pin_base + i : -1;
        pthread_create(&th[i], NULL, work, &ar[i]);
    }
    unsigned long long tot = 0;
    for (int i = 0; i < nt; i++) { pthread_join(th[i], NULL); tot += ar[i].iters; }
    printf("%llu\n", tot);
    return 0;
}
```

#### 5.0.2 `rapl-perf.c` — package energy WITHOUT `energy_uj` and WITHOUT the `msr` device

It was compiled and run on this machine; with `paranoid=2` it returned **EACCES** (§2.10).
It works with `CAP_PERFMON` or with `paranoid=0`.

```c
/* rapl-perf: reads the RAPL "power" PMU through perf_event_open.
 * Build:     gcc -O2 -o rapl-perf rapl-perf.c
 * Usage:     ./rapl-perf <seconds>
 * Privilege: kernel.perf_event_paranoid <= 0  or  CAP_PERFMON
 */
#define _GNU_SOURCE
#include <linux/perf_event.h>
#include <sys/syscall.h>
#include <sys/ioctl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>

static long perf_open(struct perf_event_attr *a, pid_t p, int cpu, int grp, unsigned long f) {
    return syscall(__NR_perf_event_open, a, p, cpu, grp, f);
}
static double rdscale(const char *ev) {
    char path[256]; snprintf(path, sizeof path,
        "/sys/bus/event_source/devices/power/events/%s.scale", ev);
    FILE *f = fopen(path, "r"); if (!f) return 0;
    double s = 0; if (fscanf(f, "%lf", &s) != 1) s = 0; fclose(f); return s;
}
static int rdcfg(const char *ev) {
    char path[256]; snprintf(path, sizeof path,
        "/sys/bus/event_source/devices/power/events/%s", ev);
    FILE *f = fopen(path, "r"); if (!f) return -1;
    int c = -1; if (fscanf(f, "event=%x", &c) != 1) c = -1; fclose(f); return c;
}
static int rdtype(void) {
    FILE *f = fopen("/sys/bus/event_source/devices/power/type", "r");
    if (!f) return -1; int t = -1; if (fscanf(f, "%d", &t) != 1) t = -1; fclose(f); return t;
}

int main(int argc, char **argv) {
    double secs = argc > 1 ? atof(argv[1]) : 2.0;
    const char *evs[] = {"energy-pkg", "energy-cores", "energy-gpu", "energy-ram"};
    int type = rdtype();
    printf("power PMU type=%d  paranoid=", type);
    { FILE *f = fopen("/proc/sys/kernel/perf_event_paranoid","r"); int p=-99;
      if (f) { if (fscanf(f,"%d",&p)!=1) p=-99; fclose(f);} printf("%d\n", p); }

    int fd[4]; double sc[4]; unsigned long long v0[4];
    for (int i = 0; i < 4; i++) {
        struct perf_event_attr a; memset(&a, 0, sizeof a);
        a.type = type; a.size = sizeof a; a.config = rdcfg(evs[i]);
        sc[i] = rdscale(evs[i]);
        fd[i] = perf_open(&a, -1, 0, -1, 0);   /* pid=-1, cpu=0 -> system-wide */
        if (fd[i] < 0) {
            printf("%-13s COULD NOT OPEN: %s (errno %d)\n", evs[i], strerror(errno), errno);
            continue;
        }
        if (read(fd[i], &v0[i], 8) != 8) { printf("%-13s first read FAILED\n", evs[i]); close(fd[i]); fd[i]=-1; }
    }
    struct timespec ts = { (time_t)secs, (long)((secs - (long)secs) * 1e9) };
    nanosleep(&ts, NULL);
    for (int i = 0; i < 4; i++) {
        if (fd[i] < 0) continue;
        unsigned long long v1;
        if (read(fd[i], &v1, 8) == 8)
            printf("%-13s delta=%llu raw  -> %.3f J  -> %.3f W\n",
                   evs[i], v1 - v0[i], (v1 - v0[i]) * sc[i], (v1 - v0[i]) * sc[i] / secs);
        close(fd[i]);
    }
    return 0;
}
```

#### 5.0.3 `gu-harness.py` — sampler + A/B/A engine + decision

A single file, Python stdlib only. **It resolves nodes by `name` and never caches
an index. It resolves `constraint_N` through `constraint_N_name`.**
It performs no writes of its own — it runs the commands supplied via
`--apply-cmd`/`--restore-cmd`; those commands contain `sudo` and run **with the user's consent**.

```python
#!/usr/bin/env python3
# gu-harness.py — GU606AX power/thermal lever EFFECT measurement engine
# Dependencies: Python stdlib only.
# Usage examples at the bottom (--help).
import argparse, glob, json, os, statistics as st, subprocess, sys, time, signal

# ------------------------------------------------------------ node resolution
def hwmon(name):
    """Resolve the hwmon node BY NAME. The index is NEVER cached."""
    for d in sorted(glob.glob('/sys/class/hwmon/hwmon*')):
        try:
            if open(d + '/name').read().strip() == name:
                return d
        except OSError:
            pass
    return None

def thermal_zone(t):
    for d in sorted(glob.glob('/sys/class/thermal/thermal_zone*')):
        try:
            if open(d + '/type').read().strip() == t:
                return d
        except OSError:
            pass
    return None

def cooling_device(t):
    for d in sorted(glob.glob('/sys/class/thermal/cooling_device*')):
        try:
            if open(d + '/type').read().strip() == t:
                return d
        except OSError:
            pass
    return None

def platform_profile_node(name):
    for d in sorted(glob.glob('/sys/class/platform-profile/platform-profile-*')):
        try:
            if open(d + '/name').read().strip() == name:
                return d
        except OSError:
            pass
    return None

def powercap_zone(ctrl, zname):
    """ctrl: 'intel-rapl' | 'intel-rapl-mmio' ; zname: 'package-0' | 'dram' ..."""
    for d in sorted(glob.glob('/sys/class/powercap/%s:*' % ctrl)):
        try:
            if open(d + '/name').read().strip() == zname:
                return d
        except OSError:
            pass
    return None

def constraint_index(zone, cname):
    """Resolve the constraint index BY NAME — 0/1/2 is NEVER hard-coded."""
    for i in range(8):
        p = '%s/constraint_%d_name' % (zone, i)
        try:
            if open(p).read().strip() == cname:
                return i
        except OSError:
            continue
    return None

# -------------------------------------------------------------------- readers
class Signal:
    def __init__(self, name, path, scale=1.0, unit=''):
        self.name, self.path, self.scale, self.unit = name, path, scale, unit
        self.fd = None
        try:
            self.fd = os.open(path, os.O_RDONLY)
        except OSError as e:
            print('  ! could not open %-16s %s (%s)' % (name, path, e), file=sys.stderr)
    def read(self):
        if self.fd is None:
            return None
        try:
            os.lseek(self.fd, 0, 0)
            return int(os.read(self.fd, 64).decode().split()[0]) * self.scale
        except Exception:
            return None

def signal_set(request):
    """request: set of keys. Silently skips the ones that do not exist."""
    A, F, C = hwmon('asus'), hwmon('acpi_fan'), hwmon('coretemp')
    tz5, tz7 = thermal_zone('TCPU'), thermal_zone('x86_pkg_temp')
    all_signals = {}
    if F: all_signals['acpi_fan1']  = Signal('acpi_fan1', F + '/fan1_input', 1, 'RPM')
    if A: all_signals['asus_fan1']  = Signal('asus_fan1', A + '/fan1_input', 1, 'RPM')
    if A: all_signals['asus_fan2']  = Signal('asus_fan2', A + '/fan2_input', 1, 'RPM')
    if C: all_signals['pkg_temp']   = Signal('pkg_temp',  C + '/temp1_input', 1e-3, 'C')
    if tz5: all_signals['tcpu']     = Signal('tcpu', tz5 + '/temp', 1e-3, 'C')
    if tz7: all_signals['x86pkg']   = Signal('x86pkg', tz7 + '/temp', 1e-3, 'C')
    all_signals['bat_cur']  = Signal('bat_cur',  '/sys/class/power_supply/BAT1/current_now', 1e-6, 'A')
    all_signals['bat_volt'] = Signal('bat_volt', '/sys/class/power_supply/BAT1/voltage_now', 1e-6, 'V')
    for i in range(os.cpu_count()):
        p = '/sys/devices/system/cpu/cpufreq/policy%d/scaling_cur_freq' % i
        if os.path.exists(p):
            all_signals['f%d' % i] = Signal('f%d' % i, p, 1e-3, 'MHz')
    thr = '/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count'
    if os.path.exists(thr):
        all_signals['throttle_cnt'] = Signal('throttle_cnt', thr, 1, 'count')
    return {k: v for k, v in all_signals.items() if (not request or k in request or k.startswith('f'))}

def mean_mhz(rec, n):
    v = [rec['f%d' % i] for i in range(n) if rec.get('f%d' % i) is not None]
    return st.mean(v) if v else None

# --------------------------------------------------------------------- safety
class Abort(Exception):
    pass

def safety_check(rec, ceiling_c):
    t = rec.get('pkg_temp')
    if t is not None and t > ceiling_c:
        raise Abort('package temperature %.1f C > %.1f C' % (t, ceiling_c))

# ----------------------------------------------------------------------- load
class Load:
    def __init__(self, exe, nthread, duration, pin=None):
        self.exe, self.nthread, self.duration, self.pin = exe, nthread, duration, pin
        self.p = None
    def start(self):
        if not self.exe:
            return
        argv = [self.exe, str(self.nthread), str(int(self.duration) + 10)]
        if self.pin is not None:
            argv.append(str(self.pin))
        self.p = subprocess.Popen(argv, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, start_new_session=True)
    def stop(self):
        if self.p:
            try:
                os.killpg(os.getpgid(self.p.pid), signal.SIGKILL)
            except Exception:
                pass
            try:
                self.p.wait(timeout=5)
            except Exception:
                pass
            self.p = None

# --------------------------------------------------------------- phase runner
def run_phase(name, duration, sig, hz, ceiling_c, load=None, warmup=0.0):
    """A single phase. The first `warmup` seconds are dropped as WARM-UP (excluded from the stats)."""
    if load: load.start()
    rows, t0, n = [], time.monotonic(), 0
    try:
        while time.monotonic() - t0 < duration:
            t = time.monotonic() - t0
            rec = {'t': round(t, 3), 'phase': name, 'warmup': t < warmup}
            for k, s in sig.items():
                rec[k] = s.read()
            safety_check(rec, ceiling_c)
            rows.append(rec)
            n += 1
            nap = t0 + n / hz - time.monotonic()
            if nap > 0: time.sleep(nap)
    finally:
        if load: load.stop()
    return rows

# ----------------------------------------------------------------- statistics
def metric(rows, phase, key, ncpu):
    v = []
    for r in rows:
        if r['phase'] != phase or r['warmup']:
            continue
        if key == 'mean_mhz':
            x = mean_mhz(r, ncpu)
        elif key == 'bat_w':
            c, u = r.get('bat_cur'), r.get('bat_volt')
            x = c * u if (c is not None and u is not None) else None
        else:
            x = r.get(key)
        if x is not None:
            v.append(x)
    return v

def decide(rows, key, threshold, ncpu):
    """A/B/A: A_ref = (A1+A2)/2, delta = B - A_ref."""
    a1 = metric(rows, 'A1', key, ncpu)
    b  = metric(rows, 'B',  key, ncpu)
    a2 = metric(rows, 'A2', key, ncpu)
    if not (a1 and b and a2):
        return None
    A = (st.mean(a1) + st.mean(a2)) / 2.0
    B = st.mean(b)
    delta = B - A
    return {
        'metric': key, 'A1': st.mean(a1), 'A2': st.mean(a2), 'A_ref': A, 'B': B,
        'delta': delta, 'threshold': threshold,
        'A1_sd': st.pstdev(a1) if len(a1) > 1 else 0.0,
        'A2_sd': st.pstdev(a2) if len(a2) > 1 else 0.0,
        'B_sd':  st.pstdev(b)  if len(b)  > 1 else 0.0,
        'n': (len(a1), len(b), len(a2)),
        'outcome': 'Applied' if abs(delta) > threshold else 'WrittenNoEffect',
    }

# -------------------------------------------------------------- preconditions
def preconditions():
    d = {}
    try:
        d['loadavg'] = float(open('/proc/loadavg').read().split()[0])
    except Exception:
        d['loadavg'] = None
    d['ac_mains'] = None
    for p in glob.glob('/sys/class/power_supply/*'):
        try:
            if open(p + '/type').read().strip() == 'Mains':
                d['ac_mains'] = int(open(p + '/online').read())
        except OSError:
            pass
    # USB-C PD source -> adapter ceiling
    d['adapter_w'] = None
    for p in glob.glob('/sys/class/power_supply/ucsi-source-psy-*'):
        try:
            if int(open(p + '/online').read()) == 1:
                v = int(open(p + '/voltage_now').read()) / 1e6
                i = int(open(p + '/current_max').read()) / 1e6
                d['adapter_w'] = round(v * i, 1)
        except OSError:
            pass
    # is the dGPU awake (WITHOUT WAKING IT)
    d['dgpu'] = None
    for p in glob.glob('/sys/bus/pci/devices/*'):
        try:
            if open(p + '/vendor').read().strip() == '0x10de' and \
               open(p + '/class').read().strip().startswith('0x0300'):
                d['dgpu'] = open(p + '/power/runtime_status').read().strip()
                d['dgpu_pci'] = os.path.basename(p)
        except OSError:
            pass
    d['profile'] = None
    n = platform_profile_node('asus-wmi')
    if n:
        try: d['profile'] = open(n + '/profile').read().strip()
        except OSError: pass
    try:
        d['ttp'] = open('/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy').read().strip()
    except OSError:
        d['ttp'] = None
    try:
        d['epp0'] = open('/sys/devices/system/cpu/cpufreq/policy0/energy_performance_preference').read().strip()
    except OSError:
        d['epp0'] = None
    return d

# ----------------------------------------------------------------------- main
def main():
    ap = argparse.ArgumentParser(description='GU606AX effect measurement harness (A/B/A)')
    ap.add_argument('--name', required=True, help='protocol name (used in the file name)')
    ap.add_argument('--apply-cmd', required=True, help='command to run BEFORE the B phase (contains sudo)')
    ap.add_argument('--restore-cmd', required=True, help='command to run AFTER the B phase')
    ap.add_argument('--metric', required=True, help='decision metric: acpi_fan1|asus_fan2|pkg_temp|mean_mhz|bat_w|throttle_cnt')
    ap.add_argument('--threshold', required=True, type=float, help='decision threshold (in the metric unit)')
    ap.add_argument('--phase-duration', type=float, default=60.0)
    ap.add_argument('--warmup', type=float, default=15.0, help='discarded head of each phase (s)')
    ap.add_argument('--hz', type=float, default=5.0)
    ap.add_argument('--ceiling-c', type=float, default=95.0, help='ABORT temperature')
    ap.add_argument('--load', default='', help='path to ./gu-load; empty means no load')
    ap.add_argument('--load-threads', type=int, default=os.cpu_count())
    ap.add_argument('--load-pin', type=int, default=None)
    ap.add_argument('--load-phases', default='A1,B,A2', help='which phases carry load')
    ap.add_argument('--repeat', type=int, default=3)
    ap.add_argument('--out', default='/tmp/gu-harness')
    a = ap.parse_args()

    os.makedirs(a.out, exist_ok=True)
    ncpu = os.cpu_count()
    sig = signal_set(None)
    ok = preconditions()
    print('# preconditions:', json.dumps(ok, ensure_ascii=False))
    if ok['loadavg'] and ok['loadavg'] > 0.5:
        print('!! WARNING: loadavg=%.2f > 0.5 — background noise may invalidate the thresholds.'
              % ok['loadavg'], file=sys.stderr)

    load_phases = set(a.load_phases.split(','))
    def mkload(phase):
        if a.load and phase in load_phases:
            return Load(a.load, a.load_threads, a.phase_duration, a.load_pin)
        return None

    all_rows, decisions = [], []
    try:
        for repeat in range(a.repeat):
            print('== repeat %d/%d' % (repeat + 1, a.repeat))
            rows = []
            rows += run_phase('A1', a.phase_duration, sig, a.hz, a.ceiling_c, mkload('A1'), a.warmup)
            subprocess.run(a.apply_cmd, shell=True, check=False)
            rows += run_phase('B',  a.phase_duration, sig, a.hz, a.ceiling_c, mkload('B'),  a.warmup)
            subprocess.run(a.restore_cmd, shell=True, check=False)
            rows += run_phase('A2', a.phase_duration, sig, a.hz, a.ceiling_c, mkload('A2'), a.warmup)
            k = decide(rows, a.metric, a.threshold, ncpu)
            decisions.append(k)
            all_rows += [dict(r, repeat=repeat) for r in rows]
            print('   ', json.dumps(k, ensure_ascii=False))
    except Abort as e:
        print('!! ABORT: %s' % e, file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)
    except KeyboardInterrupt:
        print('!! interrupted by the user — running the restore command', file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)

    deltas = [k['delta'] for k in decisions if k]
    summary = {
        'protocol': a.name, 'metric': a.metric, 'threshold': a.threshold,
        'preconditions': ok, 'repeats': len(deltas),
        'deltas': deltas,
        'median_delta': st.median(deltas) if deltas else None,
        'outcome': ('Applied' if deltas and abs(st.median(deltas)) > a.threshold
                    else ('WrittenNoEffect' if deltas else 'WrittenEffectUnmeasurable')),
        'decisions': decisions,
    }
    p = os.path.join(a.out, a.name + '.json')
    json.dump({'summary': summary, 'raw': all_rows}, open(p, 'w'), ensure_ascii=False)
    print('\n=== OUTCOME:', summary['outcome'], ' median delta =',
          summary['median_delta'], ' threshold =', a.threshold)
    print('raw data:', p)

if __name__ == '__main__':
    main()
```

**Verification note:** the sampling core of the file above (`Signal`, `run_phase`,
`decide`) was actually run on this machine to produce every number in §4;
the `--apply-cmd`/`--restore-cmd` part **was not run, because it requires root**
(the safety boundary of the task). The user's first job should be to run §5.1 and verify
the engine end to end — that protocol is the most harmless one.

---

### 5.1 PROTOCOL 1 — `platform_profile` (quiet / balanced / performance)

| | |
|---|---|
| **Lever** | the `asus-wmi` driver node `profile` |
| **Primary effect metric** | `throttle_thermal_policy` (0/1/2) — **instant, deterministic** |
| **Secondary effect metric** | `acpi_fan/fan1_input` (RPM), under a steady load |
| **Thermal risk** | **low** |
| **Duration** | confirmation 10 s; for the RPM effect 3 × 3 × 90 s ≈ 13.5 min |

**Why two metrics.** The `ttp` effect is *binary and immediate* — the corpus has already
verified it (writing `quiet` moves `ttp` 1→2). That is **sufficient** for `Applied` and
requires no measurement. But "does the profile actually change the fan" is a separate question,
and only RPM answers it.

**Step 1 — instant confirmation (requires root, run by the user):**

```bash
#!/bin/bash
# p1-instant.sh — INSTANT effect confirmation of a profile write. Run with sudo.
set -u
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
TTP=/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy
# mapping measured in 04-sysfs-haritasi.md: quiet=2 balanced=0 performance=1
declare -A EXPECTED=( [quiet]=2 [balanced]=0 [performance]=1 )

OLD=$(cat "$PP/profile"); OLD_TTP=$(cat "$TTP")
echo "start: profile=$OLD ttp=$OLD_TTP  node=$PP"
for prof in quiet balanced performance; do
  if ! grep -qw "$prof" "$PP/choices"; then echo "$prof: NOT in choices, skipped"; continue; fi
  if ! echo "$prof" > "$PP/profile" 2>/tmp/p1.err; then
    echo "$prof: Rejected errno=$(cat /tmp/p1.err)"; continue
  fi
  sleep 0.25;  T1=$(cat "$TTP"); P1=$(cat "$PP/profile")
  sleep 1.75;  T2=$(cat "$TTP"); P2=$(cat "$PP/profile")
  if [ "$P1" != "$prof" ]; then echo "$prof: read-back DID NOT STICK ($P1)"; continue; fi
  if [ "$T1" = "${EXPECTED[$prof]}" ] && [ "$T2" = "${EXPECTED[$prof]}" ]; then
    echo "$prof: Applied   ttp=$T1 (+250ms) / $T2 (+2s)"
  elif [ "$T1" = "${EXPECTED[$prof]}" ] && [ "$T2" != "$T1" ]; then
    echo "$prof: Reverted  ttp=$T1 at 250ms, $T2 at 2s  <- SOMEONE ELSE OVERWROTE IT"
  else
    echo "$prof: WrittenNoEffect  ttp=$T1/$T2 expected=${EXPECTED[$prof]}"
  fi
done
echo "$OLD" > "$PP/profile"; echo "restored: $(cat "$PP/profile") ttp=$(cat "$TTP")"
```

> **Critical precondition (from the corpus):** `asusd` and `ppd` write to the same node.
> Stopping both before the test is the only way to separate out "who overwrote it":
> ```bash
> sudo systemctl stop asusd power-profiles-daemon
> # ... test ...
> sudo systemctl start asusd power-profiles-daemon
> ```
> If `asusd` is left running, getting `Reverted` is the **expected** result, and that is
> a separate, valuable measurement in itself (a live reproduction of pitfall 3b).

**Step 2 — fan effect (A/B/A):**

```bash
# p2-profile-fan.sh — the FAN effect of a profile change. Run with sudo.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
python3 gu-harness.py \
  --name p1-profile-quiet-vs-performance \
  --metric acpi_fan1 --threshold 8 \
  --phase-duration 90 --warmup 45 --hz 5 --ceiling-c 90 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "echo quiet       > $PP/profile" \
  --restore-cmd "echo performance > $PP/profile"
```

- **45 s warm-up** — about 2× the 23.2 s fan latency measured in §3.7.
- **90 s phase** → the window that enters the statistics is 45 s.
- **8 RPM threshold** — §4.3, `acpi_fan1`, 30 s window. To be conservative,
  **20 RPM** (the 5 s window threshold) can be used instead.
- The load is on **in all three phases** — it holds the fan at a constant thermal load, so the
  only variable is the profile.

**Expectation (INFERENCE, not measured):** since `quiet` (ttp=2) has a markedly lower fan
curve than `performance`, the difference should be **hundreds of RPM**; the 8 RPM threshold
is cleared by a wide margin. If it turns out otherwise, that is **a major finding**: it would
mean the profile changes `ttp` but not the EC's fan curve.

---

### 5.2 PROTOCOL 2 — EPP (`energy_performance_preference`)

| | |
|---|---|
| **Lever** | `cpufreq/policyN/energy_performance_preference`, **all 16 policies** |
| **Primary effect metric** | `mean_mhz` (mean `scaling_cur_freq` over 16 CPUs), **under a steady load** |
| **Secondary** | `gu-load` throughput; `PkgWatt` (if root is available) |
| **Thermal risk** | **low–medium** (sustained load) |
| **Duration** | 3 × 3 × 45 s ≈ 7 min |

**Why the load is mandatory.** EPP does nothing while idle. The difference between
`epp=performance` and `epp=power` appears only **when there is work to do**. In §4.1 the idle-phase
mean is 1710 MHz and the load-phase mean is 2945 MHz — so the measurement window
must sit inside the load.

```bash
#!/bin/bash
# p2-epp.sh — EPP effect. Run with sudo.
# Writes to ALL policies (rule 3: EPP is applied INDEPENDENTLY of the profile).
epp_write() { for p in /sys/devices/system/cpu/cpufreq/policy*; do
              echo "$1" > "$p/energy_performance_preference" 2>/dev/null; done; }
export -f epp_write

python3 gu-harness.py \
  --name p2-epp-power-vs-performance \
  --metric mean_mhz --threshold 130 \
  --phase-duration 45 --warmup 10 --hz 5 --ceiling-c 95 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   'bash -c "epp_write power"' \
  --restore-cmd 'bash -c "epp_write performance"'
```

- **130 MHz threshold** — §4.3, `mean_mhz`, 30 s window (35 s effective window).
- **Read-back is mandatory:** after `apply`, **all** 16 policies must be read;
  if even one did not stick, the outcome is `Rejected` or partial. `gu-harness.py` does not
  do this — an extra step:

```bash
# EPP read-back confirmation (run separately, after apply)
for p in /sys/devices/system/cpu/cpufreq/policy*; do
  printf '%s=%s\n' "$(basename $p)" "$(cat $p/energy_performance_preference)"
done | sort | uniq -c
# All 16 lines must show the same value. If they differ: partial write.
```

> ⚠️ **The `asusd` EPP-overwrite failure (corpus, `01-donanim-gercekleri.md`,
> 2026-07-31).** With `platform_profile_linked_epp: true`, asusd wakes up on inotify
> and puts EPP back to `performance` — **within 75 ms**. If this protocol is
> run while `asusd` is up, it will produce `Reverted`.
> Before the test: `busctl --system get-property xyz.ljones.Asusd /xyz/ljones
> xyz.ljones.Platform PlatformProfileLinkedEpp` → must read `b false`.

---

### 5.3 PROTOCOL 3 — RAPL PL1 / PL2, MSR and MMIO separately and together

**This is the most important protocol in the file** and it answers four open questions by itself.

| | |
|---|---|
| **Lever** | `intel-rapl:0` and `intel-rapl-mmio:0`, `long_term` / `short_term` |
| **Primary effect metric** | **`PkgWatt`** (requires root/`CAP_PERFMON`) |
| **Fallback metric (unprivileged)** | `mean_mhz`, `pkg_temp` |
| **Thermal risk** | **medium** — 60+ s of full load |
| **Duration** | 3 × 3 × 90 s ≈ 13.5 min per scenario; **six scenarios → ~80 min** |

#### 5.3.1 Preconditions — skip them and the result is void

```bash
#!/bin/bash
# p3-precondition.sh — preconditions of the RAPL protocol. sudo NOT required.
echo "--- adapter"
for p in /sys/class/power_supply/ucsi-source-psy-*; do
  [ "$(cat $p/online 2>/dev/null)" = 1 ] || continue
  v=$(cat $p/voltage_now); i=$(cat $p/current_max)
  echo "  $(basename $p): $((v/1000000)) V x $((i/1000000)) A = $((v/1000000*i/1000000)) W"
done
echo "  ACAD online = $(cat /sys/class/power_supply/ACAD/online)"
echo "--- BIOS lock (must be empty)"
journalctl -k -b | grep -i "locked by BIOS" || echo "  NO lock  ✔"
echo "--- is there an MMIO zone"
for d in /sys/class/powercap/intel-rapl-mmio:*; do
  [ -f "$d/name" ] && echo "  $d name=$(cat $d/name) enabled=$(cat $d/enabled 2>/dev/null)"
done
echo "--- DPTF allowed range"
P=/sys/devices/pci0000:00/0000:00:04.0/power_limits
for f in $P/*; do echo "  $(basename $f) = $(cat $f)"; done
echo "--- perf PMU access"
echo "  perf_event_paranoid = $(cat /proc/sys/kernel/perf_event_paranoid)"
./rapl-perf 1 | sed 's/^/  /'
echo "--- background"
echo "  loadavg = $(cut -d' ' -f1-3 /proc/loadavg)"
```

**Pass criteria:**
- Adapter power ≥ target PL1 + 25 W. **A PL1 = 110 W test is not run with a 45 W adapter**
  → `WrittenEffectUnmeasurable(PreconditionUnmet("45 W adapter"))`.
  With this adapter the **meaningful test range is ≈ 15–35 W** (`INFERENCE`).
- No `locked by BIOS` line.
- `rapl-perf` returns a number (if not, `sudo sysctl -w kernel.perf_event_paranoid=0`).

#### 5.3.2 Six scenarios

`X_HIGH` and `X_LOW` are two PL1 values. **Recommended with the 45 W adapter:**
`HIGH = 35 W`, `LOW = 15 W` (both below the adapter, the 20 W gap ≫ the threshold).
With a 240 W barrel adapter: `HIGH = 110 W`, `LOW = 45 W`.

| # | scenario | what is written | question |
|---|---|---|---|
| S1 | **MSR PL1** | `intel-rapl:0` `long_term` | is the MSR path effective on its own |
| S2 | **MMIO PL1** | `intel-rapl-mmio:0` `long_term` | is the MMIO path effective on its own |
| S3 | **Both PL1s** | both | does writing them together make a difference |
| S4 | **MSR PL2** | `intel-rapl:0` `short_term` | is `min==max==110W` really a lock |
| S5 | **MMIO PL2** | `intel-rapl-mmio:0` `short_term` | the same question on MMIO |
| S6 | **PL1 tau** | `constraint_<long_term>_time_window_us` | can tau be written, and what does it do |

#### 5.3.3 Shared write helper

```bash
#!/bin/bash
# rapl-write.sh <control-type> <zone-name> <constraint-name> <uW>
# Example: rapl-write.sh intel-rapl package-0 long_term 15000000
# NO HARD-CODED INDEX: both the zone and the constraint are resolved BY NAME.
set -u
CT=$1; ZN=$2; CN=$3; VAL=$4
ZONE=""
for d in /sys/class/powercap/${CT}:*; do
  [ -f "$d/name" ] || continue
  [ "$(cat $d/name)" = "$ZN" ] && ZONE="$d" && break
done
[ -n "$ZONE" ] || { echo "zone not found: $CT/$ZN" >&2; exit 2; }
IDX=""
for i in 0 1 2 3 4 5 6 7; do
  [ -f "$ZONE/constraint_${i}_name" ] || continue
  [ "$(cat $ZONE/constraint_${i}_name)" = "$CN" ] && IDX=$i && break
done
[ -n "$IDX" ] || { echo "constraint not found: $CN" >&2; exit 2; }
F="$ZONE/constraint_${IDX}_power_limit_uw"
BEFORE=$(cat "$F")
if ! echo "$VAL" > "$F" 2>/tmp/rapl.err; then
  echo "Rejected $CT/$ZN/$CN: $(cat /tmp/rapl.err)"; exit 1
fi
sleep 0.25; G1=$(cat "$F")
sleep 1.75; G2=$(cat "$F")
echo "$CT/$ZN/$CN: before=$BEFORE written=$VAL readback250ms=$G1 readback2s=$G2"
[ "$G1" != "$VAL" ] && echo "  !! READ-BACK DID NOT STICK (DPTF step is 0.5 W — snap to the lattice)"
[ "$G2" != "$G1" ]  && echo "  !! Reverted: it changed within 2 s"
exit 0
```

#### 5.3.4 The runner

```bash
#!/bin/bash
# p3-rapl.sh — RAPL PL effect test. Run with sudo.
# ADJUST TO THE ADAPTER:
HIGH=35000000     # 35 W  (110000000 on a 240 W adapter)
LOW=15000000      # 15 W  ( 45000000 on a 240 W adapter)

run() {  # $1=name  $2=apply  $3=restore
  python3 gu-harness.py \
    --name "$1" --metric mean_mhz --threshold 130 \
    --phase-duration 90 --warmup 30 --hz 5 --ceiling-c 95 \
    --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
    --repeat 3 --apply-cmd "$2" --restore-cmd "$3"
}

run p3-S1-msr-pl1 \
  "./rapl-write.sh intel-rapl package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 long_term $HIGH"

run p3-S2-mmio-pl1 \
  "./rapl-write.sh intel-rapl-mmio package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl-mmio package-0 long_term $HIGH"

run p3-S3-both-pl1 \
  "./rapl-write.sh intel-rapl package-0 long_term $LOW; ./rapl-write.sh intel-rapl-mmio package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 long_term $HIGH; ./rapl-write.sh intel-rapl-mmio package-0 long_term $HIGH"

run p3-S4-msr-pl2 \
  "./rapl-write.sh intel-rapl package-0 short_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 short_term 110000000"

run p3-S5-mmio-pl2 \
  "./rapl-write.sh intel-rapl-mmio package-0 short_term $LOW" \
  "./rapl-write.sh intel-rapl-mmio package-0 short_term 110000000"
```

#### 5.3.5 Rationale for the duration — this number comes from τ

```
PL1 tau              = 27.98 s          [MEASUREMENT]
warmup (discarded)   = 30 s   > tau     -> the RAPL averaging window has filled
measurement window   = 60 s   > 2*tau   -> steady state
phase total          = 90 s
A1+B+A2              = 270 s = 4.5 min  -> complies with the "at most 5 minutes" rule
repeat 3             = 13.5 min (per protocol)
```

**For PL2 (S4/S5)**, since τ = 976 µs, a 10 s warm-up and a 30 s phase are enough;
but because the `mean_mhz` instrument is itself slow, you never go below 30 s.

#### 5.3.6 Decision rule and reinforcing it with `PkgWatt`

The unprivileged fallback (`mean_mhz`, threshold 130 MHz) has **low sensitivity**: dropping PL1
from 35 W to 15 W should lower the frequency by hundreds of MHz, so it suffices.
But it is not enough for small PL changes.

**Simultaneous measurement with `PkgWatt` (recommended, root):** while running
`gu-harness.py`, in parallel

```bash
sudo turbostat --interval 1 --Summary --show PkgWatt,Avg_MHz,PkgTmp \
     --out /tmp/gu-harness/p3-S1-turbostat.txt &
TS=$!
# ... gu-harness.py ...
kill $TS
```

and the decision is made on `PkgWatt`. **Derive the threshold with the measurement in §4.4(a).**
Right now the **threshold is undetermined**, so `PkgWatt` *cannot be defined* in this file as the
primary decision metric — only the protocol and the method for deriving the threshold
are defined.

#### 5.3.7 Interpretation table — what the combinations of the six scenarios mean

| S1 (MSR) | S2 (MMIO) | S3 (both) | interpretation |
|---|---|---|---|
| Applied | Applied | Applied | The two mirror the same register; it is enough for `gud` to write **one** |
| WrittenNoEffect | Applied | Applied | **The BIOS is limiting through MMIO** — the case Zhang Rui described. `gud` must write MMIO |
| Applied | WrittenNoEffect | Applied | MSR is the real lever; MMIO is dead |
| WrittenNoEffect | WrittenNoEffect | **Applied** | The effective limit is **min(MSR, MMIO)**; both must be written |
| WrittenNoEffect | WrittenNoEffect | WrittenNoEffect | **RAPL is not the real limiter on this machine** — the EC/firmware is in control. This would confirm `01-donanim-gercekleri.md`'s warning that "the vendor leaves RAPL open and does the limiting in the embedded controller" |

**If the last row comes out**, `gud` must mark the RAPL lever as `WrittenNoEffect` *permanently*
and show "ineffective on this machine" in the GUI — exactly what the corpus does for
`gpu_mux_mode`.

---

### 5.4 PROTOCOL 4 — Fan curve + `pwmN_enable`

**This protocol has a difficulty all its own:** the corpus (`03-kernel-drivers.md` §4.4)
proved from the kernel source that **the fan-curve read-back comes from the driver's RAM
cache** (`fan_curve_show()` → `data->percents[index]`, the firmware is never consulted).
So on this lever, "write, read back, verify" **verifies nothing** — an RPM measurement is
the only valid evidence. And the **23.2 s EC latency** measured in §3.7 makes it harder.

| | |
|---|---|
| **Lever** | `asus_custom_fan_curve` hwmon: `pwm1_enable`, `pwm1_auto_pointN_{temp,pwm}` |
| **Primary effect metric** | `acpi_fan/fan1_input` (CPU), `asus/fan2_input` (GPU) |
| **Thermal risk** | **HIGH** — lowering the curve reduces cooling |
| **Duration** | 3 × 3 × 120 s = 18 min |

#### 5.4.1 ⚠️ `pwmN_enable` semantics — the corpus contradicts itself

| source | claim |
|---|---|
| `01-donanim-gercekleri.md`, `04-sysfs-haritasi.md`, `02-yol-haritasi.md` | `2` = custom curve engaged, `1` = firmware curve |
| `03-kernel-drivers.md` §4.2 (**from the kernel source**) | **`1` = custom curve ON**, `2` = firmware curve, `3` = re-read the factory curve + disable |
| hwmon ABI (`Documentation/ABI/testing/sysfs-class-hwmon`) | `1` = manual, `2+` = automatic |

**`03` is right.** This file takes its side. **On this machine right now:**
```
asus_custom_fan_curve/pwm1_enable = 2      → custom curve OFF, firmware curve   [MEASUREMENT]
asus_custom_fan_curve/pwm2_enable = 2      → same                               [MEASUREMENT]
asus/pwm1_enable                  = 2                                           [MEASUREMENT]
asus/pwm2_enable                  = 0      ← DIFFERENT! 0 in the asus hwmon      [MEASUREMENT]
```
⚠️ `asus/pwm2_enable = 0` — in the hwmon ABI, `0` = "fan at full speed / no control".
What this value means here is **unknown**; the `asus` hwmon's `pwm2_enable` is
**not the same thing** as the one in `asus_custom_fan_curve`. Protocol 4 must separate these
first (step 0).

#### 5.4.2 ⚠️ A NEW CONTRADICTION, MEASURED: the curve values change with the profile

`04-sysfs-haritasi.md` (2026-07-30, `ttp=2`, i.e. **quiet**) side by side with today's
measurement (2026-07-31 21:31, `ttp=1`, i.e. **performance**):

| point | document (quiet) temp/pwm | **today (performance)** temp/pwm `[MEASUREMENT]` |
|---|---|---|
| 1 | 0 / 2 | **0 / 28** |
| 2 | 55 / 12 | **57 / 45** |
| 3 | 59 / 28 | **61 / 56** |
| 4 | 63 / 45 | **65 / 86** |
| 5 | 67 / 56 | **69 / 112** |
| 6 | 71 / 86 | **73 / 130** |
| 7 | 75 / 112 | **78 / 160** |
| 8 | 79 / 130 | **83 / 181** |

The GPU curve has shifted the same way (document `0/2 49/12 … 71/117`, today
`0/28 45/43 50/56 55/81 60/102 65/117 70/155 75/181`).

**Today's values are the documented ones shifted two positions to the left** —
`[2,12,28,45,56,86,112,130]` → `[28,45,56,86,112,130,160,181]`.

**Explanation (`INFERENCE`, strong):** in the kernel code, `fan_curve_get_factory_default()`
issues a different DSTS query depending on `asus->throttle_thermal_policy_mode`
(modes 1↔2 are swapped inside the code: *"DEVID_<C/G>PU_FAN_CURVE is switched for
OVERBOOST vs SILENT"*). When the profile changes, the driver re-reads **that profile's
factory curve**. The two measurements were taken under two different profiles, hence the different values.

**What this means for the harness — a new and mandatory rule:**
> **Reading and writing the fan curve is PROFILE-DEPENDENT.** When `gud` stores a curve
> it must also store which profile it read it under; once the profile changes the cache is **invalid**.
> Protocol 4 cannot be run without pinning the profile.
> Alternative explanation (`INFERENCE`, weaker): `asusd` wrote a new curve in between.
> **Discriminating test:** with `asusd` stopped, toggle `ttp` between 2 and 1 and read the
> curve each time; if the values change along with the profile, the first explanation
> is confirmed. **This measurement takes under 5 minutes and is thermally risk-free.**

```bash
#!/bin/bash
# p4-step0-profile-curve-link.sh — separates out whether the curve depends on the profile.
# Run with sudo. NO thermal risk.
sudo systemctl stop asusd 2>/dev/null
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
      [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
OLD=$(cat "$PP/profile")
curve() { for i in 1 2 3 4 5 6 7 8; do
            printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)";
          done; echo; }
for prof in quiet balanced performance; do
  grep -qw "$prof" "$PP/choices" || continue
  echo "$prof" > "$PP/profile" || continue
  sleep 1
  printf '%-12s ttp=%s  cpu-curve: ' "$prof" "$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
  curve
done
echo "$OLD" > "$PP/profile"
sudo systemctl start asusd 2>/dev/null
```

#### 5.4.3 ⚠️ The write lattice — `ceil`, NOT `floor`

`03-kernel-drivers.md` §4.3 derived this from the kernel source:
```
driver read:  raw = (255 * percent) / 100      (integer -> floor)
driver write: percent = (100 * raw) / 255      (integer -> floor)
the floor lattice BREAKS the round trip for 95 of the 101 percent values
the ceil  lattice breaks it for 0 of the 101        ← THE CORRECT LATTICE
raw = ceil(percent * 255 / 100)
```
The `floor(percent × 255 / 100)` rule in `01-donanim-gercekleri.md` is **wrong**, and it is
exactly why "the curve walks downward". Protocol 4's write step uses `ceil`.

#### 5.4.4 The protocol

**Step 1 — the effect of `pwm1_enable` (without changing the curve).**
With the same factory curve, `enable` is toggled 2→1→2. Since the curve does not change,
**an RPM difference of zero is expected**; if it is *not* zero, then `enable` itself is doing
something (e.g. re-writing the curve to the EC follows a different path).

```bash
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
python3 gu-harness.py \
  --name p4a-pwm1-enable-1-vs-2 \
  --metric acpi_fan1 --threshold 8 \
  --phase-duration 120 --warmup 60 --hz 5 --ceiling-c 88 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "echo 1 > $H/pwm1_enable" \
  --restore-cmd "echo 2 > $H/pwm1_enable"
```

**Step 2 — the curve effect (the real test).**
With `pwm1_enable=1` pinned, the curve is switched between **aggressive** ↔ **factory**.
**Only the upward direction is tested** (aggressive = more cooling) — testing downward is
thermally risky and unnecessary.

```bash
#!/bin/bash
# p4b-curve-write.sh <mode:aggressive|factory>   — run with sudo
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
ceil255() { python3 -c "import math,sys; print(math.ceil(255*int(sys.argv[1])/100))" "$1"; }

if [ "$1" = aggressive ]; then
  # the temperature points are left alone; only the duty is raised
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 30 45 55 65 75 85 95 100)      # percent
else
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 11 18 22 34 44 51 63 71)       # ~factory (28,45,56,86,112,130,160,181 raw)
fi
for i in 0 1 2 3 4 5 6 7; do
  n=$((i+1))
  echo "${TEMPS[$i]}" > "$H/pwm1_auto_point${n}_temp"
  echo "$(ceil255 ${PCTS[$i]})" > "$H/pwm1_auto_point${n}_pwm"
done
echo 1 > "$H/pwm1_enable"      # makes the driver WRITE the curve to firmware (kernel: enabled=true -> fan_curve_write)
# READ-BACK WARNING: the read below comes from the DRIVER CACHE, it does not show the firmware!
for i in 1 2 3 4 5 6 7 8; do
  printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)"
done; echo
```

```bash
python3 gu-harness.py \
  --name p4b-curve-aggressive-vs-factory \
  --metric acpi_fan1 --threshold 8 \
  --phase-duration 120 --warmup 60 --hz 5 --ceiling-c 88 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "./p4b-curve-write.sh aggressive" \
  --restore-cmd "./p4b-curve-write.sh factory && ./p4c-curve-off.sh"
```

```bash
#!/bin/bash
# p4c-curve-off.sh — turn the custom curve off + RE-READ THE FACTORY CURVE FROM FIRMWARE.
# Writing "3" means fan_curve_get_factory_default() + enabled=false in the kernel;
# writing "2" does not repair the driver cache (03-kernel-drivers.md 4.2).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
echo 3 > "$H/pwm1_enable"
echo 3 > "$H/pwm2_enable"
```

**Step 3 — the GPU fan.** The same test is repeated with `pwm2_*` and
`--metric asus_fan2 --threshold 36`. The threshold is three times higher because the `asus`
hwmon quantizes to 100 RPM and there is **no** `acpi_fan` counterpart (§2.5).

#### 5.4.5 Duration rationale

```
EC fan latency (measured)  = 23.2 s
peak latency               = 36 s (from the start of the load)
warmup (discarded)         = 60 s   >  2 x 23.2
measurement window         = 60 s
phase                      = 120 s
A1+B+A2                    = 360 s = 6 min  ← EXCEEDS the "5 minutes" rule
```
> **This is the only protocol in the file that runs past five minutes, and its justification is a
> measured hardware latency.** The only way to shorten it is to cut the warm-up to 45 s
> (phase 90 s, total 4.5 min) — the measurement window then drops to 45 s and the threshold
> grows by a factor of `√(60/45)` = 1.15 → **9 RPM**. Acceptable.

---

### 5.5 PROTOCOL 5 — TCC Offset

| | |
|---|---|
| **Lever** | `cooling_device{type="TCC Offset"}/cur_state` **and** `0000:00:04.0/tcc_offset_degree_celsius` |
| **Primary effect metric** | **`package_throttle_count` / `package_throttle_total_time_ms`** (a counter!) |
| **Secondary** | the `pkg_temp` plateau, the drop in `mean_mhz` |
| **Thermal risk** | **LOW — because by design the throttle point is pulled DOWN** |
| **Duration** | 3 × 3 × 60 s = 9 min |

#### 5.5.1 The design idea: take the CPU to the threshold instead of taking the threshold to the CPU

The naive approach: drop the offset from 3 to 0 and heat the CPU up to 97 °C.
**Dangerous and slow** — in §4.1, 16 threads of AVX2 only reached 70 °C in 30 s.

**The right approach:** **raise** the offset. `max_state = 127` `[MEASUREMENT]`.
TjMax = 100 °C (`coretemp/temp1_crit`) `[MEASUREMENT]`.

```
offset = 3   -> throttle ~97 °C   (hard to reach, risky)
offset = 35  -> throttle ~65 °C   (REACHABLE under 30 s of AVX2 load — measured: 65.4 °C)
offset = 45  -> throttle ~55 °C   (very easy to reach, very pronounced effect)
```

So **we do not heat the CPU to measure the effect, we lower the throttle point.**
That takes the risk out of this protocol and greatly increases its sensitivity.

#### 5.5.2 Step 0 — verify that the two paths are linked (risk-free, ~10 s)

```bash
#!/bin/bash
# p5-step0-tcc-two-paths.sh — run with sudo. No load, no risk.
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)
PT=/sys/devices/pci0000:00/0000:00:04.0/tcc_offset_degree_celsius
echo "start: cooling=$(cat $CD/cur_state)  pci=$(cat $PT)  max=$(cat $CD/max_state)"
for v in 5 10 3; do
  echo "$v" > "$CD/cur_state"; sleep 0.3
  echo "  wrote $v to cooling -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
for v in 7 3; do
  echo "$v" > "$PT"; sleep 0.3
  echo "  wrote $v to pci     -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
```
**Expectation:** the two always match. If they differ, it means **there are two separate levers**,
and `gud` must pick which one to write by measuring.

#### 5.5.3 The main protocol

```bash
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)

# (a) the counter metric — the most definitive. A throttle event either happens or it does not.
python3 gu-harness.py \
  --name p5a-tcc-offset-35-throttlecount \
  --metric throttle_cnt --threshold 0.5 \
  --phase-duration 60 --warmup 5 --hz 5 --ceiling-c 95 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "echo 35 > $CD/cur_state" \
  --restore-cmd "echo 3  > $CD/cur_state"

# (b) the temperature-plateau metric — corroboration
python3 gu-harness.py \
  --name p5b-tcc-offset-35-pkgtemp \
  --metric pkg_temp --threshold 2.5 \
  --phase-duration 60 --warmup 20 --hz 5 --ceiling-c 95 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "echo 35 > $CD/cur_state" \
  --restore-cmd "echo 3  > $CD/cur_state"
```

**Decision rule — the counter metric is binary:**
`package_throttle_count` is a **monotonic counter** (`[MEASUREMENT]` currently 0, 0444).
`gu-harness.py`'s mean difference is meaningless for this metric; the correct rule is:

```
counter at end of A1 == counter at start of A1   (no throttling)  AND
counter at end of B  >  counter at start of B    (throttling DID happen)  AND
counter at end of A2 == counter at start of A2   (no throttling again)
   -> Applied   (threshold: >= 1 event)
```
This is the **only** metric that needs no noise floor — which is why it is the most reliable.
`--threshold 0.5` is an approximation of this rule in mean-difference terms; for the exact
rule, inspect the `throttle_cnt` series in the `raw` JSON by hand.

⚠️ `core_throttle_count` is per-CPU, `package_throttle_count` is package-wide.
Since TCC Offset operates at package level, the **package counter** is the one to use.
`CONFIG_THERMAL_STATISTICS is not set` `[MEASUREMENT]` → there is no `/sys/class/thermal/*/stats/`,
so these counters come through the `x86` path — and they **do** exist.

---

### 5.6 PROTOCOL 6 — `nv_tgp` / NVML power limit / Dynamic Boost

**This protocol is largely a "cannot be measured" report** and it is the part of the file
that has to be the most honest.

| | |
|---|---|
| **Lever A** | `asus-armoury/nv_tgp`, `nv_dynamic_boost`, `nv_temp_target` — **ENODEV** |
| **Lever B** | `asus-nb-wmi/nv_dynamic_boost` (=5), `nv_temp_target` (=75) — **mode 644, present** |
| **Lever C** | NVML power limit (`nvidia-smi -pl`) |
| **Lever D** | restarting `nvidia-powerd` → Dynamic Boost |
| **Effect metric** | NVML `power.draw`, `clocks.sm`, `clocks_throttle_reasons` |
| **Thermal risk** | **medium** (dGPU load) |

#### 5.6.1 ⛔ ABSOLUTE PRECONDITION

```bash
#!/bin/bash
# p6-precondition.sh — PRECONDITION of the dGPU protocol. sudo NOT required, does NOT wake the card.
DGPU=""
for d in /sys/bus/pci/devices/*; do
  [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] || continue
  case "$(cat $d/class 2>/dev/null)" in 0x0300*) DGPU="$d";; esac
done
[ -n "$DGPU" ] || { echo "dGPU not found"; exit 2; }
ST=$(cat "$DGPU/power/runtime_status")
echo "dGPU = $(basename $DGPU)  runtime_status = $ST  power_state = $(cat $DGPU/power_state)"
cat /proc/driver/nvidia/gpus/$(basename $DGPU)/power 2>/dev/null
if [ "$ST" = suspended ]; then
  echo
  echo ">>> THE CARD IS ASLEEP. nvidia-smi / NVML WILL NOT BE CALLED."
  echo ">>> Outcome: WrittenEffectUnmeasurable(PreconditionUnmet(\"dGPU suspended\"))"
  exit 3
fi
echo ">>> The card is awake, an NVML query is safe."
```

**On this machine today it exits with `3`** — `runtime_status = suspended`,
`power_state = D3cold` `[MEASUREMENT]`. Protocol 6 **cannot be run.**

#### 5.6.2 The only thing readable without waking the card

```
/proc/driver/nvidia/gpus/0000:02:00.0/power        [MEASUREMENT, read while the card was asleep]
  Runtime D3 status:      Enabled (fine-grained)
  S0ix Power Management:  Platform Support: Supported / Status: Disabled
  Notebook Dynamic Boost: Supported
```
**"Supported" ≠ "Enabled/Active".** This file does **not** tell you whether Dynamic Boost was
running at that moment. The open question in the corpus
(`05-ecosystem-competitors.md` §8.5: *"does nvidia-powerd really hurt on battery?
the difference in runtime_suspended_time was not measured"*) cannot be answered from this file.

**But `runtime_suspended_time` / `runtime_active_time` can answer it** —
both are 0444, neither wakes the card, and both are **monotonic counters** (ms):
```
runtime_suspended_time = 8386422    [MEASUREMENT]
runtime_active_time    =  870011    [MEASUREMENT]
```

```bash
#!/bin/bash
# p6a-powerd-rtd3.sh — the effect of nvidia-powerd on RTD3. sudo required (stopping the service).
# The card is NOT woken. NO thermal risk. Duration: 2 x 300 s = 10 min.
D=$(for d in /sys/bus/pci/devices/*; do
      [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] &&
      case "$(cat $d/class)" in 0x0300*) echo "$d";; esac; done)
measure() {  # $1 = label, $2 = seconds
  s0=$(cat $D/power/runtime_suspended_time); a0=$(cat $D/power/runtime_active_time)
  sleep "$2"
  s1=$(cat $D/power/runtime_suspended_time); a1=$(cat $D/power/runtime_active_time)
  printf '%-16s dsuspended=%s ms  dactive=%s ms  (window %s s)\n' "$1" $((s1-s0)) $((a1-a0)) "$2"
}
measure "powerd ON"    300
sudo systemctl stop nvidia-powerd
measure "powerd OFF"   300
sudo systemctl start nvidia-powerd
measure "powerd ON-2"  300
```
**Decision:** if the difference in `dactive` is > 3σ, `nvidia-powerd` is waking the card.
σ was not measured → **the threshold is undetermined**; on the first run the `dactive`
values of the three windows must be recorded and σ derived. `INFERENCE:` while idle, `dactive`
should be very close to 0, so in practice **any non-zero `dactive`**
is meaningful.

#### 5.6.3 The protocol to run while the card is awake (once the user starts a 3D workload)

```bash
#!/bin/bash
# p6b-nvml.sh — ONLY while the card is awake. sudo is needed for -pl.
./p6-precondition.sh || exit $?
Q='power.draw,power.limit,power.default_limit,power.min_limit,power.max_limit,enforced.power.limit,clocks.sm,clocks.mem,temperature.gpu,utilization.gpu,clocks_throttle_reasons.active'
nvidia-smi --query-gpu="$Q" --format=csv,noheader,nounits
```
> ⚠️ **Not all** of the field names above were verified on this machine (`nvidia-smi` was not
> called because the card is asleep — the safety rule of the task).
> Which fields exist in driver 610.43.03 must be verified with `nvidia-smi --help-query-gpu`
> **while the card is awake**. A field that does not exist makes the whole query fail.

**Effect test (A/B/A):** lower `power.limit` with `nvidia-smi -pl <W>`, and measure
`power.draw` and `clocks.sm` under a steady GPU load.
**There is no GPU load generator on this machine** — a `glxgears`/`vkcube`/CUDA sample is needed;
the installation list is in §7. **This is why protocol 6 CANNOT BE FULLY DESIGNED right now;
the missing piece is settling on a GPU load generator.**

#### 5.6.4 The old `asus-nb-wmi` nodes — the door the corpus closed but which is open

```
/sys/devices/platform/asus-nb-wmi/           [MEASUREMENT 2026-07-31]
  nv_dynamic_boost   644   5
  nv_temp_target     644   75
  ppt_pl1_spl        644   5
  ppt_pl2_sppt       644   5
  ppt_fppt           644   5
  dgpu_disable       644   0
  gpu_mux_mode       644   1
  boot_sound         644   0
  throttle_thermal_policy 644 1
  cpufv              200   (write-only)
```

> ⚠️ **A difference in nuance with the corpus.** `01-donanim-gercekleri.md` closes the PPT/nv_*
> group off as "ENODEV, dead" — which is **correct for the `asus-armoury` path**
> (`dmesg`: `asus_armoury: No matching power limits found for this system`
> `[MEASUREMENT]`). But **the old `asus-nb-wmi` path exists on this machine and is 644.**
> The corpus passes over this in one sentence ("the old asus-nb-wmi nodes are still
> readable") and **does not say that they are writable.**
>
> The value `ppt_pl1_spl = 5` cannot be watts. `INFERENCE:` it is an **index/level**, or
> some scale written by asusd. **Unknown.**
>
> **Protocol 6e (must be measured, ~5 min, low risk):**
> ```bash
> # With sudo. Write and read back; work out the set of accepted values.
> F=/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl
> OLD=$(cat $F)
> for v in 0 1 5 10 20 45 80 110 255; do
>   if echo $v > $F 2>/tmp/e; then echo "written $v -> readback: $(cat $F)"
>   else echo "rejected $v : $(cat /tmp/e)"; fi
> done
> echo $OLD > $F
> ```
> Then §5.3's A/B/A is run with the two extreme accepted values, using
> `--metric mean_mhz --threshold 130`.
> **This is the only measured candidate for getting past the `nv_tgp` ENODEV wall.**

---

## 6. (D) SAFETY — abort conditions and the marking of risky tests

### 6.1 Mandatory abort conditions (in every protocol)

`gu-harness.py` enforces these (`safety_check`, `--ceiling-c`):

| condition | threshold | action |
|---|---|---|
| package temperature | `--ceiling-c` (default **95 °C**) | kill the load **immediately**, run `restore-cmd`, exit |
| `Ctrl-C` / SIGINT | — | kill the load, run `restore-cmd` |
| Python exception | — | the load is killed in the `finally` block |
| load duration | `phase_duration + 10 s` | `gu-load` ends by itself (watchdog) |

**Additional checks that must be made by hand (the harness does not automate them):**

| condition | threshold | rationale |
|---|---|---|
| `thermal_zone5` (TCPU) | > 100 °C | passive trip at 110.05 °C `[MEASUREMENT]` — 10 °C of margin |
| if the `acpi_fan1` fan stops | temperature > 70 °C while RPM < 500 | fan failure / wrong curve |
| `nvme` temperature | `temp1_crit = 84.85 °C` `[MEASUREMENT]` | SSD throttling corrupts the test |
| if AC is lost | `ACAD/online` 1→0 | all power measurements become invalid, stop the test |
| battery `capacity` | < 20% | with the 45 W adapter the load drains the battery (§2.11) |

### 6.2 The minimum-duty rule in the fan-curve test

G-Helper's only thermal safety rule (`01-donanim-gercekleri.md`):
> above 70 °C the minimum duty = `(temperature − 70) × 1.2` percent.

**How it is applied in this harness — for every curve point written:**

```python
def safe_duty(temp_c, wanted_pct):
    """G-Helper rule: force a floor above 70 C."""
    if temp_c > 70:
        base = int((temp_c - 70) * 1.2)
        return max(wanted_pct, min(base, 100))
    return wanted_pct

def curve_is_safe(temps, pcts):
    """Call BEFORE writing. If it returns False, DO NOT WRITE."""
    if len(temps) != 8 or len(pcts) != 8:
        return False
    if any(temps[i] > temps[i+1] for i in range(7)):
        return False                       # temperatures must not decrease
    if any(pcts[i] > pcts[i+1] for i in range(7)):
        return False                       # duty must not decrease (monotonicity)
    for t, p in zip(temps, pcts):
        if p < safe_duty(t, 0):
            return False                   # violates the floor above 70 C
    if pcts[-1] < 60:
        return False                       # the topmost point must be at least 60%
    return True
```

**Does the "factory" curve in §5.4.4 pass this rule?**
`temps = [0,57,61,65,69,73,78,83]`, `pcts = [11,18,22,34,44,51,63,71]`.
- 73 °C → floor `(73−70)×1.2 = 3.6` → 51 ≥ 3 ✔
- 78 °C → floor `9.6` → 63 ≥ 9 ✔
- 83 °C → floor `15.6` → 71 ≥ 15 ✔
- last point 71 ≥ 60 ✔ · monotonic ✔
→ **it passes.** The factory curve is already safe; the harness does not break it.

### 6.3 Tests marked thermally RISKY

| protocol | risk | reason | mitigation |
|---|---|---|---|
| **5.4 (fan curve)** | 🔴 **HIGH** | it changes cooling directly; a wrong curve = permanent overheating | test in the UPWARD direction only; `curve_is_safe()` is mandatory; `--ceiling-c 88`; after every `restore` the curve is read back and verified |
| **5.5 (TCC offset)** | 🟡 **MEDIUM** | if the offset is written **in the wrong direction** (made smaller), the throttle point rises | the protocol only RAISES it (3 → 35). Writing `cur_state < 3` is **forbidden** |
| **5.3 (RAPL)** | 🟡 **MEDIUM** | 60+ s of full load; and raising PL drains the battery on a 45 W adapter | `--ceiling-c 95`; battery `capacity` check; PL is only written below the current value |
| **5.2 (EPP)** | 🟢 low | load only | — |
| **5.1 (profile)** | 🟢 low | `quiet` reduces cooling, but the firmware curve is in charge | `--ceiling-c 90` |
| **5.6 (dGPU)** | 🟡 **MEDIUM** | waking the card + GPU load | the precondition script; it never runs if the card is asleep |

### 6.4 Mandatory cleanup after every protocol

```bash
#!/bin/bash
# gu-cleanup.sh — run after every test. With sudo.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)

echo 3 > "$CD/cur_state"                                   # restore the TCC offset
echo 3 > "$H/pwm1_enable"; echo 3 > "$H/pwm2_enable"       # RE-READ the factory curve + turn off
./rapl-write.sh intel-rapl      package-0 long_term  110000000
./rapl-write.sh intel-rapl      package-0 short_term 110000000
./rapl-write.sh intel-rapl-mmio package-0 long_term  110000000
./rapl-write.sh intel-rapl-mmio package-0 short_term 110000000
for p in /sys/devices/system/cpu/cpufreq/policy*; do
  echo performance > "$p/energy_performance_preference"
done
echo performance > "$PP/profile"
sysctl -w kernel.perf_event_paranoid=2
systemctl start asusd power-profiles-daemon nvidia-powerd 2>/dev/null
echo "--- final state"
echo "profile=$(cat $PP/profile) ttp=$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
echo "tcc=$(cat $CD/cur_state) pwm1_en=$(cat $H/pwm1_enable)"
echo "pl1=$(cat /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw)"
```

> In the kernel code, writing `pwm{1,2}_enable = 3` **re-reads the factory default from the
> firmware and turns the custom curve off** (`03-kernel-drivers.md` §4.2 table).
> That is the correct way to clean up — writing `2` does not repair the cache.

---

## 7. (E-i) Measurement code that goes INSIDE `gud` vs. code that stays in the TEST package

The dividing rule: **whatever `gud` needs in production, at the moment it writes a power lever,
in order to produce an `Outcome` goes in. Deriving thresholds, extracting a noise floor and
generating load are test work.**

### 7.1 What goes PERMANENTLY into `gu-core` / `gud` (production code)

| component | why it is required in production | where |
|---|---|---|
| **node resolution by `name`** (`hwmon`, `platform-profile`, `cooling_device`, `powercap` zone) | the indices change within a session (measured) | `gu-core::node` |
| **constraint resolution via `constraint_N_name`** | the `long_term`/`short_term`/`peak_power` indices can differ per platform | `gu-core::rapl` |
| **the `Signal` reader** (a held-open `fd` + `lseek(0)` + `read`) | an `open()` on every read costs 100× more; 0.57 µs vs ~20 µs | `gu-core::sensor` |
| **`acpi_fan` first**, falling back to the `asus` hwmon | a 4.3× difference in sensitivity (measured) | `gu-core::fan` |
| **energy counter delta + wrap handling** (`if e1 < e0: e1 += max_range`) | it wraps at 262 kJ; unavoidable in a long session | `gu-core::energy` |
| **the RAPL perf PMU reader** (`perf_event_open`, `power/energy-pkg`) | the only alternative while `energy_uj` is 0400; root-free with `CAP_PERFMON` | `gu-core::energy` |
| **the A/B/A decision engine — a reduced form** | `gud` verifies live effect only on the *fast* levers (profile, EPP) | `gu-core::effect` |
| **instant effect confirmations** (`ttp` 0/1/2, the equality of the two TCC paths, the 16-policy EPP read-back) | free, requires no load | `gu-core::effect` |
| **the `+250 ms` / `+2 s` re-reads** (detecting `Reverted`) | already decided in `00-STRATEGY.md` §4 | `gu-core::write` |
| **the precondition checker** (adapter W, `loadavg`, dGPU `runtime_status`, `locked by BIOS`) | it produces the reason for `WrittenEffectUnmeasurable` | `gu-core::precondition` |
| **`curve_is_safe()` + `safe_duty()`** | must run **every single time** before a curve is written | `gu-core::fan` |
| **the `ceil` lattice** (`percent_to_raw`/`raw_to_percent`) | it makes the curve walking downward mathematically impossible | `gu-core::fan` |
| **the threshold table (constants)** | §4.3's numbers are baked into the code; if the kernel/hardware changes, the test breaks | `gu-core::threshold` |
| **the ban on waking the dGPU** | a `runtime_status` check before any NVML call | `gu-core::gpu` |

**Estimated size:** ~900–1300 lines of Rust. The minimum required for `gud` to be able to
return an `Outcome` over D-Bus.

### 7.2 What stays in the test package ONLY (`tests/` — never in the production binary)

| component | why it must not be in production |
|---|---|
| **`gu-load` (the AVX2-FMA load generator)** | `gud` never generates load on purpose; this is a measuring instrument |
| **`gu-harness.py`** (the A/B/A runner, 3 repetitions, phase management) | 5–18 minute runs; not daemon behaviour |
| **the `rapl-perf` CLI** | its library form goes into `gu-core`; a separate binary does not |
| **the noise-floor deriver** (12 × 5 s windows, σ computation) | thresholds are derived once and enter the code as constants |
| **the turbostat wrapper** | **not** a production dependency (§7.3) |
| **the `p1..p6` protocol scripts** | one-off calibration/regression |
| **changing `sysctl perf_event_paranoid`** | ⛔ `gud` must **never** change a system sysctl |
| **stopping services** (`systemctl stop asusd ppd`) | ⛔ `gud` does not stop other daemons; the gradual-takeover strategy forbids it |

> **Compliance with `06-rust-stack.md`'s warning:** this split directly solves the problem of
> test dependencies being compiled during `cargo test`. `gu-load` and
> `rapl-perf` are **C files, not Rust crates**; under `tests/` they are built separately with
> `make`, *not* via `build.rs`. That way neither `cargo build` nor `cargo test`
> pulls in a single new dependency. `gu-harness.py` is Python and lies outside Cargo's
> field of view.
>
> The alternative (worse): writing the load generator in Rust and putting it under
> `#[cfg(test)]` — then the AVX2 intrinsics come in through `core::arch::x86_64`,
> `target-feature` flags become necessary, and **it affects the production build**. Don't.

### 7.3 (E-iii) Packages that need installing — NONE of them is a PRODUCTION dependency

| package | repo | version | download | dependencies | required? |
|---|---|---|---|---|---|
| **`turbostat`** | `extra` | 7.1.5-1 | **265.93 KiB** | `glibc`, `libcap` | **yes** — the only ready-made tool for `PkgWatt` |
| `stress-ng` | `cachyos-extra-v3` | 0.21.04-2.1 | ~1 MiB | `acl apparmor gmp judy kmod libbsd libjpeg-turbo lksctp-tools mpfr xxhash` (10) | **no** — `gu-load` replaces it, and its determinism measured better |
| `perf` | `extra` | 7.1.5-1 | **3.17 MiB** | 20+ (`perl python slang elfutils libunwind binutils numactl audit glib2 xz zlib libelf zstd libcap libtraceevent openssl llvm-libs libpfm`) | **no** — `rapl-perf` (60 lines of C) does the same job |
| `powertop` | `cachyos-extra-v3` | 2.15-2.1 | 206.82 KiB | `gcc-libs libnl ncurses pciutils` | optional — diagnostics, not measurement |
| `s-tui` | `extra` | 1.4.0-1 | 122.33 KiB | `python python-psutil python-urwid stress` | **no** — a TUI, cannot be driven from a script |
| `sysbench` | `cachyos-extra-v3` | 1.0.20-2.1 | 121.50 KiB | `luajit mariadb-libs postgresql-libs` | **no** — does not use AVX, heavy dependencies |
| `cpupower` | `extra` | 7.1.5-1 | 212.41 KiB | `glibc bash pciutils` | optional |
| `powerstat` | — | — | — | — | **NOT in the Arch repositories** `[MEASUREMENT]` |
| `lm_sensors` | `cachyos-extra-v3` | 1:3.6.2-1.1 | — | `bash glibc` | **already installed** (`/usr/bin/sensors`) |

**Install command — a single package is enough:**

```bash
sudo pacman -S turbostat
```

> ⛔ **DO NOT TYPE `sudo pacman -S linux-tools`.** `linux-tools` is a **group**, not a
> package; it also brings in `perf` (3.17 MiB + 20 dependencies), `bpf`, `cpupower`,
> `x86_energy_perf_policy`, `usbip` and the rest.
> The statement in `07-gu606ax-panther-lake.md` §9.7 — *"installing `linux-tools` is a
> precondition for the second measurement"* — **must be corrected.**

**Tools already installed and sufficient `[MEASUREMENT]`:** `gcc`, `clang`, `cc`, `make`,
`cargo`, `rustc`, `python3` (stdlib), `openssl`, `sensors`, `taskset`, `chrt`,
`nproc`, `nvidia-smi`.
**Not installed and not needed:** `turbostat` (to be installed), `stress-ng`, `perf`,
`powerstat`, `s-tui`, `powertop`, `rdmsr`, `sysbench`, `numpy`.

**PRODUCTION DEPENDENCY DECLARATION:**
```
gu-core / gud / gu (CLI) / gui  ->  DOES NOT DEPEND on turbostat
                                ->  DOES NOT DEPEND on stress-ng
                                ->  DOES NOT DEPEND on the perf binary
                                ->  DOES NOT DEPEND on the gu-load / rapl-perf binaries
```
`gud` reads energy through the *library form* of `rapl-perf.c` (the `perf_event_open`
syscall directly, via `libc`) — no external binary is invoked.
In the PKGBUILD, `depends=()` contains none of these tools; only
`checkdepends=('turbostat')` (optional) could be considered — but
**`cargo test` must not call them** (§7.2).

---

## 8. (E-iv) OPEN QUESTION → PROTOCOL MAPPING TABLE

The "Open questions / not measured" sections of the seven research files were scanned.
**54 open questions in total.** Below, which protocol answers which, and
which fall outside this harness's scope.

### 8.1 `01-g-helper.md` §15 — "Open questions — things to measure" (14)

| # | question | protocol | note |
|---|---|---|---|
| 1 | does `/sys/kernel/debug/asus-nb-wmi/` exist | — | out of scope (debugfs, root ls). **On this machine `/sys/kernel/debug` could not be read unprivileged** `[MEASUREMENT]` |
| 2 | what does `DSTS(0x00090020)` return | — | debugfs; not the harness's scope |
| 3 | `DSTS(0x00120097)` dGPU temperature | **P6** precondition | if debugfs exists; otherwise there is **no** dGPU temperature (the corpus is confirmed) |
| 4 | does `DEVS(0x001200A3, 80)` PL1 stick | **P3**'s method | a debugfs path; but **P3's RAPL A/B/A answers the same question through RAPL** |
| 5 | `DEVS(0x00120075, 4)` Manual mode | a **P1** variant | the `ttp` read-back metric is ready |
| 6 | `DSTS(0x001200D2)` E/P core | — | debugfs |
| 7 | **when `pwm1_enable=1` is written, is the curve really applied** | **P4 Step 1** ✅ | exactly this protocol |
| 8 | what happens with `charge_control_end_threshold=70` | **P-helper** | instant write + read-back; script in §8.7 |
| 9 | is there a Slash strip on the lid | — | check by eye |
| 10 | the `AuraProbe` response | — | Aura, out of scope |
| 11 | `5D B3 01 …` Breathe hidraw | — | Aura, out of scope |
| 12 | **fan max RPM (GU606AX)** | a **P4** derivative ✅ | calibration at 1 RPM resolution with `acpi_fan`; §8.7 |
| 13 | `DEVS(0x00110034)` hysteresis | — | debugfs |
| 14 | **is the profile preserved after resume from sleep** | a **P1** variant ✅ | suspend + read `ttp` back |

### 8.2 `02-asusctl-rog.md` §11 (8)

| # | question | protocol | note |
|---|---|---|---|
| 1 | which profile produces `fan_curve_get_factory_default (0x00110032) failed: -19` | **P4 Step 0** ✅ | `03` already answered it (there is no middle fan); P4 Step 0 verifies the per-profile curve read |
| 2 | `asusd_user_ledmodes.ron` effects | — | Aura |
| 3 | **what are the correct PPT min/max for the GU606AX; the Intel PL1/PL2 can be read from RAPL — a comparison must be made** | **P3** ✅ + §2.3 | **Partly answered:** the DPTF `power_limits` directory gives the PL1 range as `0.125 W – 110 W` with a `0.5 W` step, and PL2 as **a fixed 110 W** `[MEASUREMENT]`. P3 measures which one is *effective* |
| 4 | `always_reboot: true` | — | supergfxd |
| 5 | `AsusMuxDgpu` modprobe.d | — | GPU mode |
| 6 | the asusd/supergfxd GPU conflict | — | GPU mode |
| 7 | 64-byte padding, ITE 8910 | — | Aura |
| 8 | `0b05:19b6` hidraw persistence | — | Aura |

### 8.3 `03-kernel-drivers.md` §10 (8)

| # | question | protocol | note |
|---|---|---|---|
| 1 | does Fn+F5 work | — | key test |
| 2 | does the `hidden_choices` patch help | — | compiling a kernel patch |
| 3 | **what actually happens on this machine when `pwmN_enable=1` is written** | **P4 Step 1** ✅ | *"This is the first thing the user has to verify"* — the protocol is ready |
| 4 | **does `fan_curve_get_factory_default()` read the factory curve or the applied one** | **P4 Step 0** ✅ | **new evidence** was produced in §5.4.2: the values change with the profile. P4 Step 0 separates the cause |
| 5 | is `0x0012007A` / Whisper Mode in the DSDT | — | DSDT |
| 6 | BMOF blob | — | DSDT |
| 7 | when will `throttle_thermal_policy` go away | — | upstream tracking |
| 8 | will the firmware-attributes path change | — | upstream tracking |

### 8.4 `04-aura-hid-protocol.md` (7) — **none of these is in this harness's scope**

The Aura/HID protocol is not a power/thermal lever. Measuring its effect means "did the LED
change" — that requires a camera or the naked eye, there is no sysfs signal.
`gud` needs a separate "visual effect" verification path; **this file does not cover it.**

### 8.5 `05-ecosystem-competitors.md` §8 (8)

| # | question | protocol | note |
|---|---|---|---|
| 1 | the full log of ppd `performance → power-saver` | — | log analysis |
| 2 | **who writes to the `SoC Power Slider` provider** ("the highest-yield open question") | a **P1** variant ✅ | write `low-power` to `platform-profile-{name="SoC Power Slider"}/profile` and measure the effect **with P1's `ttp` + `acpi_fan1` metrics**. Script in §8.7 |
| 3 | what does g-c-c do if `gud` adds a fourth profile | — | GUI |
| 4 | gnome-shell 51 `powerProfiles.js` | — | GUI |
| 5 | **does `nvidia-powerd` hurt on battery; the `runtime_suspended_time` difference was never measured** | **P6a** ✅ | exactly this; without waking the card, 3 × 300 s |
| 6 | the `After=asusd.service` cycle | — | systemd |
| 7 | `/sys/kernel/debug/asus-nb-wmi/` | — | debugfs |
| 8 | **why is `S0ix Status: Disabled`** | **P6 precondition**, partly | `/proc/driver/nvidia/gpus/*/power` was read `[MEASUREMENT]`; *why* it is off is **unknown** |

### 8.6 `06-rust-stack.md` §12 (8)

| # | question | protocol | note |
|---|---|---|---|
| 1 | `#[zbus(header)]` in a property setter | — | Rust micro-test |
| 2 | the lifetime of `auth_admin_keep` | — | polkit |
| 3 | `_store_and_notify()` | — | reading the kernel |
| 4 | **do the hwmon `fanN_input`/`tempN_input` call `sysfs_notify()`** | **answered (indirectly)** ✅ | `acpi_fan` runs `_FST` on every read, **with no notification** → `poll()` is useless. The `asus` hwmon is a WMI call, and it does not notify either. **Polling is the only way** — the update periods in §2.4 set the sampling rate |
| 5 | cpufreq EPP `sysfs_notify()` | — | `INFERENCE` no; not measured |
| 6 | ITE 8910: `write()` or `HIDIOCSFEATURE` | — | Aura |
| 7 | `DeviceAllow=char-hidraw rw` | — | systemd |
| 8 | **is it possible to run `gud` unprivileged with `User=`; which capability set suffices** | **partly answered** ✅ | **`CAP_PERFMON` suffices for energy measurement** (§2.10); `energy_uj` (0400) and `/dev/cpu/*/msr` (0600) are not needed. sysfs writes and hidraw still need separate privileges — the full set is **still unknown** |

### 8.7 `07-gu606ax-panther-lake.md` §8.4 "List of things to measure" (10) — **the greatest overlap**

| # | question | protocol | note |
|---|---|---|---|
| 1 | Aura effects, `asusd_user_ledmodes.ron` | — | Aura |
| 2 | **does writing to `intel-rapl-mmio:0` really change CPU power?** *"measure with stress-ng + turbostat"* | **P3 / S2, S3** ✅ | **Fully covered.** It was also measured that `stress-ng` is not needed (§3.6) and that the single package `turbostat` is enough instead of `linux-tools` (§7.3) |
| 3 | **does the GU605CP's "stuck at 20 W" failure exist here too?** | **a P3 + P1 combination** ✅ | Protocol: run the profile transitions with P1, then measure **`PkgWatt` under load**. The same line **is present on this machine too** in `dmesg`: `asus_armoury: No matching power limits found for this system` `[MEASUREMENT]` — i.e. **the same root cause is present**. The measurement is in §8.8 |
| 4 | **does `performance` + `systemctl restart nvidia-powerd` enable Dynamic Boost? does `enforced.power.limit` go 55 → 95+?** | **P6b** ⚠️ | The protocol is designed but **cannot be run**: the card is `suspended`. There is also no GPU load generator |
| 5 | **is `nvidia-smi -pl 160` accepted?** | **P6b** ⚠️ | the same obstacle |
| 6 | **what happens when `TCC Offset` (cooling_device22) is written? it could be a quietness lever** | **P5** ✅ | **Fully covered.** §5.5.1 also contains a design that removes the risk (measuring by raising the offset), and §2.6 found a second path (`tcc_offset_degree_celsius`) |
| 7 | **what does lowering the `intel_uncore_frequency` max contribute to battery life?** | a **P3** variant ⚠️ | The lever is writable (`max_freq_khz` 0644) but **the effect metric `current_freq_khz` is 0400** `[MEASUREMENT]` → root is mandatory. For the battery-life metric, `BAT1` power is used (on battery only) |
| 8 | does the `asus-armoury.h` patch open up ppt_* | **P3 + P6e**, partly | Outside the patch; but **the old `asus-nb-wmi/ppt_pl1_spl` node is already 644 and present** `[MEASUREMENT]` → the protocol in §5.6.4 measures it |
| 9 | has the D3cold failure gone away | **P6a**, partly | the `runtime_suspended_time`/`active_time` counters are the natural metric for this measurement |
| 10 | **the effect of `hwp_dynamic_boost=1`** | a **P2** variant ✅ | `/sys/devices/system/cpu/intel_pstate/hwp_dynamic_boost` is 0644, currently `0` `[MEASUREMENT]`. P2's A/B/A is used unchanged with `--metric mean_mhz --threshold 130` |

### 8.8 Additional protocols — the three short scripts the mapping table calls for

```bash
#!/bin/bash
# P-EXTRA-1: does the GU605CP "20 W lock" failure exist on this machine  (question 07/#3)
# With sudo. Duration ~6 min. turbostat must be installed.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
measure() {   # $1 = label
  ./gu-load 16 40 >/dev/null &
  L=$!
  sleep 8
  turbostat --interval 1 --Summary --show PkgWatt,Avg_MHz,PkgTmp 2>/dev/null | head -25 \
    | awk -v e="$1" 'NR>1 && $1!="" {p+=$1; m+=$2; n++} END{if(n)printf "%-28s PkgWatt=%.1f Avg_MHz=%.0f (n=%d)\n", e, p/n, m/n, n}'
  kill $L 2>/dev/null; wait 2>/dev/null
  sleep 20
}
measure "start(performance)"
for p in balanced quiet balanced performance; do
  echo "$p" > "$PP/profile"; sleep 3
  measure "transition->$p"
done
# FAILURE CRITERION: if after ANY transition PkgWatt drops below 40% of the starting
# value and DOES NOT RECOVER when the profile is put back -> the GU605CP failure IS present.
```

```bash
#!/bin/bash
# P-EXTRA-2: the effect of the SoC Power Slider provider  (question 05/#2 — "the highest-yield")
# With sudo. Duration ~5 min. Thermal risk LOW.
SOC=$(for p in /sys/class/platform-profile/platform-profile-*; do
        [ "$(cat "$p/name")" = "SoC Power Slider" ] && echo "$p"; done)
echo "SoC node: $SOC  choices=$(cat $SOC/choices)  now=$(cat $SOC/profile)"
# 1) instant: does the write stick, does it affect the asus side?
for v in low-power balanced performance; do
  echo "$v" > "$SOC/profile" 2>/dev/null && sleep 1
  printf '%-12s -> soc=%s  acpi_aggregate=%s  ttp=%s  aggregate_choices=%s\n' "$v" \
    "$(cat $SOC/profile)" "$(cat /sys/firmware/acpi/platform_profile)" \
    "$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)" \
    "$(cat /sys/firmware/acpi/platform_profile_choices)"
done
# 2) effect: low-power vs performance, frequency under load
python3 gu-harness.py --name pek2-soc-slider \
  --metric mean_mhz --threshold 130 --phase-duration 45 --warmup 10 --ceiling-c 95 \
  --load ./gu-load --load-threads 16 --repeat 3 \
  --apply-cmd   "echo low-power   > $SOC/profile" \
  --restore-cmd "echo performance > $SOC/profile"
```

```bash
#!/bin/bash
# P-EXTRA-3: fan max RPM calibration (question 01/#12) + charge threshold (question 01/#8)
# With sudo. The fan calibration is LOUD but thermally SAFE (the fan speeds up).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
F=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = acpi_fan ] && echo "$d"; done)
A=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus ] && echo "$d"; done)
# push every point to 100% -> the fan should go to full speed
for i in 1 2 3 4 5 6 7 8; do echo 255 > "$H/pwm1_auto_point${i}_pwm"; done
for i in 1 2 3 4 5 6 7 8; do echo 255 > "$H/pwm2_auto_point${i}_pwm"; done
echo 1 > "$H/pwm1_enable"; echo 1 > "$H/pwm2_enable"
echo "waiting 60 s (the EC latency was measured at 23 s)..."
MAX1=0; MAX2=0
for i in $(seq 60); do
  r1=$(cat "$F/fan1_input"); r2=$(cat "$A/fan2_input")
  [ "$r1" -gt "$MAX1" ] && MAX1=$r1
  [ "$r2" -gt "$MAX2" ] && MAX2=$r2
  sleep 1
done
echo "CPU fan max = $MAX1 RPM (acpi_fan, 1 RPM resolution)"
echo "GPU fan max = $MAX2 RPM (asus, 100 RPM resolution)"
echo 3 > "$H/pwm1_enable"; echo 3 > "$H/pwm2_enable"   # re-read the factory curve + turn off

# charge threshold rounding
B=/sys/class/power_supply/BAT1/charge_control_end_threshold
OLD=$(cat $B)
for v in 60 65 70 75 80 100; do
  echo $v > $B 2>/dev/null && echo "  written $v -> read-back: $(cat $B)" \
                           || echo "  rejected $v"
done
echo $OLD > $B
```

### 8.9 The questions left out of scope, and why

| group | count | why this harness cannot answer it |
|---|---|---|
| Aura / HID packet format (all of `04` + `01`/#10,#11 + `02`/#2,#7,#8 + `06`/#6) | 12 | The effect is "did the LED change" — there is **no** sysfs signal. Visual/camera verification is required; a topic for a separate harness |
| debugfs / DSTS / DEVS (`01`/#1,2,3,6,13 + `03`/#5,6 + `05`/#7) | 8 | `/sys/kernel/debug` does not open unprivileged on this machine `[MEASUREMENT]`; and the WMI call path is closed to userspace (the corpus's "ceiling" finding) |
| GPU mode / supergfxd (`02`/#4,5,6) | 3 | Requires a reboot/log-out; the A/B/A pattern cannot be applied |
| GUI / GNOME / systemd / polkit (`05`/#3,4,6 + `06`/#1,2,3,7) | 7 | No hardware effect; a software behaviour test |
| upstream tracking (`03`/#7,8) | 2 | Not measurement, but monitoring |

**Summary:** of the 54 open questions, **19** have become answerable — directly or as a
variant — by the protocols in this file; **3** were already partly answered here
(02/#3 the DPTF range, 06/#4 sysfs_notify, 06/#8 CAP_PERFMON); **32** are out of scope.

> The task statement said "at least fifteen of them are unanswerable" — **a protocol and a
> threshold were produced for 19 of them.**

---

## 9. This file's own open questions — not measured, not invented

1. **The `PkgWatt` noise floor was not measured** → the RAPL protocol's primary decision
   threshold is **undetermined**. The method is in §4.4(a), a 4-minute measurement as root.
   **This is the most important gap in the file.**
2. **How MSR and MMIO RAPL writes are arbitrated at the hardware level is
   unknown.** No Intel/kernel source documents it. P3's six
   scenarios answer it empirically.
3. **The unit of `asus-nb-wmi/ppt_pl1_spl = 5` is unknown.** It cannot be watts.
   Index/level/scale — the accepted-value scan in §5.6.4 is needed.
4. **The meaning of `asus/pwm2_enable = 0` is unknown** (it is 2 in `asus_custom_fan_curve`).
   The two hwmons' `pwmN_enable` are different things; they were not separated.
5. **That the fan curve depends on the profile is an `INFERENCE`, not verified.** Two readings
   taken on two different days under two different profiles were compared. The Step-0
   script in §5.4.2 settles it within a single session (risk-free, ~1 min).
6. **The time constant of `BAT1/current_now` was not measured** — from observation, τ ≈ 15–30 s
   `INFERENCE`. A step-response test (load on/off, 1 Hz, 120 s) would pin it down.
7. **Which adapter this machine is fed from is not certain.** `ACAD` (Mains) reports
   `online=1` but gives no current/voltage; `ucsi-source-psy-USBC000:001` reports 45 W PD
   and the battery discharges under load. `INFERENCE:` the barrel adapter is not
   plugged in. **The user must repeat every measurement with the 240 W adapter** — even §4's
   noise floors may change.
8. **The `--apply-cmd`/`--restore-cmd` path of `gu-harness.py` was not run on this
   machine** (the ban on root writes). The sampler/decision core was run and
   produced all of §4's numbers. On first use it must be verified end to end with P1.
9. **The exact semantics of `cpuinfo_avg_freq`** (whether a read forces a fresh sample)
   was **not verified verbatim** from the kernel source; `CONFIG_CPUFREQ_ARCH_CUR_FREQ=y`
   and the 0.57 µs read time say "it comes from a cache", but
   the staleness threshold of `arch_freq_get_on_cpu()` was not read.
10. **Whether `turbostat --quiet` / `--num_iterations` exist in this version is unknown** —
    the man page used does not document them. After installing, it must be verified with
    `turbostat --help`.
11. **No GPU load generator has been settled on.** P6b cannot be completed. Candidates:
    `glxgears` (mesa-utils), `vkcube` (vulkan-tools), an idle load via
    `nvidia-smi -q -d PERFORMANCE` — none of them was measured.
12. **Whether 3 repetitions are enough was not demonstrated statistically.**
    For `gu-load` the A/B/A delta std was measured at 3.40% and |max| at 5.40% → the probability
    of the median of 3 repetitions crossing the threshold was not computed. `INFERENCE:` 3 is enough, 5 is better.
13. **There is no effect metric for `intel_uncore_frequency`** (`current_freq_khz` is 0400).
    It can be measured as root; but uncore's contribution to `BAT1` power was not measured.
14. **The `cpu_thermal_margin` event of the `msr` PMU was not tried.** `unit = C`,
    `snapshot = 1` `[MEASUREMENT]`. For the TCC protocol it could be a more continuous signal
    than `package_throttle_count` — testable in 20 lines with the `rapl-perf.c` template.

---

## 10. SOURCES

### 10.1 Kernel source code and documentation (v7.1 / master, fetched 2026-07-31)

- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/power/powercap/powercap.rst
  — the definitions of `energy_uj`, `max_energy_range_uj`, `constraint_X_*`, `enabled`
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/powercap/intel_rapl_common.c
  — `rapl_default_compute_time_window()` (2^Y×(1+F/4)), `pl_names[]`,
    `set_power_limit()` (**no** read-back), `rapl_detect_powerlimit()`
    (`locked by BIOS`), `rapl_write_pl_data()` (`-EACCES`),
    `get_max_energy_counter()` (`ENERGY_STATUS_MASK = GENMASK(31,0)`)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/powercap/intel_rapl_msr.c
  — `rapl_msr_priv_intel`, `MSR_PKG_POWER_LIMIT`, `FW_LOCK`(bit 31)/`FW_HIGH_LOCK`(bit 63),
    `limits[RAPL_DOMAIN_PACKAGE] = BIT(POWER_LIMIT2)`, the `intel_rapl_msr` platform device
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/int340x_thermal/processor_thermal_rapl.c
  — `rapl_mmio_default`: `reg_unit = 0x5938`,
    `regs[PACKAGE] = {0x59a0, 0x593c, 0x58f0, 0, 0x5930, 0x59b0}`,
    `regs[DRAM] = {0x58e0, 0x58e8, 0x58ec, 0, 0}`,
    `limits[PACKAGE] = BIT(POWER_LIMIT2)|BIT(POWER_LIMIT4)`, control type `"intel-rapl-mmio"`
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/intel_tcc_cooling.c
  — `cur_state` = the °C offset, `MSR_IA32_TEMPERATURE_TARGET`, `MSR_PLATFORM_INFO`,
    `intel_tcc_get_offset_mask()`, **`X86_MATCH_VFM(INTEL_PANTHERLAKE_L, NULL)` is present**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/fan_attr.c
  — `show_fan_speed()` → `acpi_fan_get_fst()` → `_FST`, **no cache**
- https://github.com/torvalds/linux/blob/master/drivers/platform/x86/asus-wmi.c
  — `fan2_input_show`: WMI `0x00110014`, `& 0xffff`, **`* 100`**
  (the file could not be fetched in full with WebFetch — size; the relevant code was verified
  through a WebSearch excerpt and the verbatim quotations in `03-kernel-drivers.md`)
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/fan_hwmon.c
  — could not be fetched (HTTP 429). The `acpi_fan` hwmon channels were inventoried by `[MEASUREMENT]`
- `/usr/lib/modules/7.1.5-1-cachyos/build/drivers/cpufreq/Kconfig.x86`
  — the `CONFIG_CPUFREQ_ARCH_CUR_FREQ` text was **read from the local file** `[MEASUREMENT]`
- https://github.com/torvalds/linux/blob/master/tools/power/x86/turbostat/turbostat.c
  — the `INTEL_PANTHERLAKE_L` entry

### 10.2 CVE / security

- https://api.github.com/repos/torvalds/linux/commits/949dd0104c496fa7c14991a23c03c62e44637e71
  — "powercap: restrict energy meter to root access", Len Brown, 2020-11-10, v5.10-rc4
- https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/advisory-guidance/running-average-power-limit-energy-reporting.html
  — INTEL-SA-00389, CVE-2020-8694 / CVE-2020-8695 (PLATYPUS)
- https://bugzilla.redhat.com/show_bug.cgi?id=CVE-2020-8694
- https://github.com/moby/moby/security/advisories/GHSA-jq35-85cj-fj4p
- https://github.com/containerd/containerd/security/advisories/GHSA-7ww5-4wqc-m92c
- https://vulners.com/cve/CVE-2020-8694

### 10.3 RAPL MSR vs MMIO

- https://patchwork.kernel.org/project/linux-pm/cover/1562258085-3165-1-git-send-email-rui.zhang@intel.com/
  — Zhang Rui, 2019-07-04, "[V2,00/13] intel_rapl: RAPL abstraction and MMIO RAPL support"
- https://edc.intel.com/content/www/us/en/design/publications/14th-generation-core-processors-cfg-and-mem-registers/package-power-limit-package-rapl-limit-0-0-0-mchbar-pcu-offset-59a0/
  — PACKAGE_RAPL_LIMIT MCHBAR PCU offset 0x59a0
- https://lwn.net/Articles/929547/ — RAPL TPMI support (on this machine `CONFIG_INTEL_RAPL_TPMI=m`)
- https://www.kernel.org/doc/html/latest/power/powercap/powercap.html
- https://kernel-internals.org/power/power-capping/
- https://docs.codecarbon.io/latest/explanation/rapl/ — deduplication that prefers MMIO
- https://lkml.rescloud.iu.edu/2309.0/04538.html — "powercap: intel_rapl: Fix invalid setting of Power Limit 4"

### 10.4 turbostat / measurement tools

- https://www.systutorials.com/docs/linux/man/8-turbostat/ — column definitions,
  `must be run as root`, `setcap cap_sys_rawio=ep`, `chmod +r /dev/cpu/*/msr`
- https://www.phoronix.com/news/Turbostat-Intel-CWF-PTL — Panther Lake support (kernel 6.14)
- https://firefox-source-docs.mozilla.org/performance/turbostat.html
- https://manpages.debian.org/unstable/linux-cpupower/turbostat.8.en.html (unreachable, ETIMEOUT)
- https://www.mankier.com/8/turbostat (unreachable, ETIMEOUT)
- https://wiki.ubuntu.com/Kernel/Reference/stress-ng — bogo ops is not an "accurate benchmark metric"
- https://github.com/ColinIanKing/stress-ng/issues/391 — the taskset + context-switching problem
- https://medium.com/@wrightchen/stress-ng-cpu-benchmark-research-inaccurate-timing-issue-debug-c0c6e72a09e2
- https://www.mankier.com/1/stress-ng
- `pacman -Si turbostat|stress-ng|perf|s-tui|powertop|lm_sensors|sysbench|cpupower` `[MEASUREMENT 2026-07-31]`

### 10.5 dGPU / NVIDIA

- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/905 — the RTD3 D3cold cycle
- https://bbs.archlinux.org/viewtopic.php?id=306526&p=2 — `nvidia-smi` wakes the card
- https://bbs.archlinux.org/viewtopic.php?pid=2305488#p2305488 — monitoring via `power_state`
- https://github.com/secureblue/secureblue/issues/2404 — the kernel 7.0.x dGPU sleep regression
- https://forums.developer.nvidia.com/t/nvidia-rtx-2070-super-mobile-consuming-34-watts-of-power-while-suspended/167704

### 10.6 The ASUS ecosystem

- https://gitlab.com/asus-linux/asusctl/-/issues/758 — **the GU605CP 20 W lock**;
  symptom: after a profile transition the package power drops to ~20 W; measured with `stress-ng`;
  root cause `asus_armoury: No matching power limits found for this system`
  + `ppt_pl1_spl`/`ppt_pl2_sppt`/`nv_dynamic_boost` ENODEV(19).
  **The same dmesg line is present on this machine** `[MEASUREMENT]`. The repository is archived, the issue unresolved.
- https://github.com/OpenGamingCollective/asusctl — the new main repository
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/

### 10.7 Measurements taken on this machine (all 2026-07-31, unprivileged, read-only)

```
/sys/class/powercap/*                         (6 zones, all constraints, permissions)
/sys/class/hwmon/hwmon0..11                   (name + all temp/fan/pwm/curr/in inputs)
/sys/class/thermal/thermal_zone0..8           (type, temp, policy, all trip points)
/sys/class/thermal/cooling_device0..23        (type, cur_state, max_state, device)
/sys/devices/pci0000:00/0000:00:04.0/         (power_limits, workload_hint, dlvr, dvfs,
                                               ptc_*_control, tcc_offset_degree_celsius)
/sys/devices/system/cpu/intel_uncore_frequency/package_00_die_00/
/sys/devices/system/cpu/cpufreq/policy0..15/  (all attributes)
/sys/devices/system/cpu/intel_pstate/
/sys/devices/system/cpu/cpu*/cpu_capacity
/sys/devices/system/cpu/cpu0/thermal_throttle/
/sys/bus/event_source/devices/                (power PMU type+events+scale, msr PMU events)
/sys/class/power_supply/{ACAD,BAT1,ucsi-source-psy-*}/
/sys/bus/pci/devices/0000:02:00.0/power/      (runtime_status, power_state, time counters)
/proc/driver/nvidia/gpus/0000:02:00.0/power
/sys/devices/platform/asus-nb-wmi/            (all files + permissions)
/sys/class/firmware-attributes/asus-armoury/attributes/
/sys/class/platform-profile/platform-profile-{0,1}/
/sys/class/drm/card0/device/tile{0}/gt{0,1}/freq0/
/proc/config.gz, /proc/sys/kernel/perf_event_paranoid, /proc/loadavg, /proc/cpuinfo
journalctl -k -b                              (RAPL/thermal/asus lines)
/dev/cpu/0/{msr,cpuid}                        (permissions)
```

**Active measurements performed (NO writes, only load + sampling):**
```
idle40.json    400 samples, 10 Hz, 40 s, fully idle     -> update periods, resolution
yuk1.json      375 samples,  5 Hz, 75 s, A/B/A          -> phase means, fan latency
read latency   9 nodes x 200 reads                      -> median/p95 ns
gu-load repeatability   7 x 16 threads x 6 s            -> CV 2.53%, A/B/A std 3.40%
gu-load pinned          5 x  4 threads x 8 s (cpu0-3)   -> CV 3.79%
rapl-perf perf_event_open  idle + under load            -> EACCES (paranoid=2)
openssl speed -multi 16 aes-256-cbc                     -> alternative load characterization
```

---

*This file was produced on 2026-07-31. If the kernel, `nvidia-open`, `asusctl` or the adapter
changes, **re-measure** §2 and §4 — especially §4's noise floors
(they were taken with `claude-desktop` + `brave` running in the background, at `loadavg ≈ 2.3`;
in a clean session they will come out lower and the thresholds can be tightened).*
