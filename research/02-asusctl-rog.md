# asusctl / rog-control-center / supergfxctl — source code review

**Research date:** 2026-07-31
**This machine:** ASUS ROG Zephyrus G16 GU606AX, CachyOS, kernel 7.1.5-1-cachyos,
asusctl 6.3.10-1 (cachyos repo), supergfxctl 5.2.7-2 (cachyos repo),
power-profiles-daemon 0.30-3.
**Upstream reviewed:** asusctl `main` @ 6.3.11 (2026-07-31 commit `e36a23f1`),
tag 6.3.10, supergfxctl `main` (last commit 2025-11-08), the Linux `asus-armoury`
driver (mainline).

---

## Summary

Seven findings proven in this document that **change** the user's existing docs:

1. **The project moved.** `gitlab.com/asus-linux/asusctl` was frozen at 6.3.8 on
   2026-06-02; development moved to `github.com/OpenGamingCollective/asusctl`.
   The GitLab README carries an explicit migration note. `asus-linux.org` still
   points at the old GitLab — **out of date**. supergfxctl, on the other hand,
   stayed on GitLab and has had **no commits since 2025-11-08** (effectively
   unmaintained).

2. **`PlatformProfileChoices` = `[Balanced, Performance]`, two entries not three.**
   What appears as "au 2 0 1" in the user's `03-dbus-arayuzleri.md` is busctl's
   `<length> <value...>` format; that is, **length 2, values 0 and 1**.
   Verified with `gdbus`: `(<[uint32 0, 1]>,)`. Quiet really is absent.

3. **`PlatformProfile` = 4 is not Quiet but `Custom`.** In the source the enum reads
   `Balanced=0, Performance=1, Quiet=2, LowPower=3, Custom=4`. asusd reads this
   value as a **string** from `/sys/firmware/acpi/platform_profile` and converts it;
   that file currently says `custom` (the two providers are not on the same profile).
   So 4 means "the aggregate ACPI node reports that the providers diverge", not
   "quiet". The user's inference that "a read of 4 = quiet" is wrong.

4. **The exact cause of the PPT `-ENODEV` was found and proven on the machine.**
   Kernel log: `asus_armoury: No matching power limits found for this system`.
   The DMI table in the driver (`drivers/platform/x86/asus-armoury.h`,
   `power_limits[]`) lists 75 board names; **GU606 is not among them** (GU605CP/CR/CW/CX,
   GU605MU, GU605M are). `tunables->power_limits == NULL` → the read returns `-ENODEV`.
   This is not an asusd bug but a **missing kernel table entry** — and the fix is a
   20-line kernel patch.

5. **Aura `NotSupported` is 100% a software gate, not hardware.** Before writing an
   effect, `asusd` checks `config.support_data.basic_modes.contains(&effect.mode)`.
   That list comes from `/usr/share/asusd/aura_support.ron` and there is
   **no GU606 entry** (neither locally nor upstream) → the default is `[Static]`.
   **Contrary to what the user assumed, the workaround still exists:**
   the `/etc/asusd/asusd_user_ledmodes.ron` file was not removed — it is still there
   as a string inside the installed 6.3.10 binary, and **user-defined entries are
   loaded first**. It had been confused with `aura_19b6.ron` (the state file).

6. **The empty `quiet` fan curve has the same root cause.** asusd reads the factory
   curves by **switching into** every profile that `get_platform_profile_choices()`
   returns. Since Choices = [Balanced, Performance], it never switches to Quiet →
   `quiet: []` in `fan_curves.ron`. Verified on the machine.

7. **asusd 6.3.9 dropped supergfxctl entirely and the GPU-mode-switching architecture
   changed.** The new model: `dgpu_disable`/`gpu_mux_mode` values are **queued** over
   D-Bus (`QueuedGpuValue`), and the `asus-shutdown` service writes them at shutdown
   after the nvidia modules have been unloaded. No log-out; it takes effect on the
   next boot. This is **diametrically opposed** to supergfxd's `WaitLogout` +
   `StopDisplayManager` model — and both are installed at once (the situation on this
   machine).

Also: **there is nothing on crates.io that is any use to you.** Apart from
`rog_anime` (1.3.0, 2021-12-19) none of them are published. The only way to borrow
code is a git/path dependency or copying files; the license is MPL-2.0 (per-file
copyleft).

---

## 1. Crate map

### 1.1 Workspace members (main, raw `Cargo.toml`)

```toml
[workspace.package]
version = "6.3.11"
rust-version = "1.82"
license = "MPL-2.0"
readme = "README.md"
authors = [
  "Luke <luke@ljones.dev>",
  "Denis Benato <benato.denis96@gmail.com>"
]
repository = "https://github.com/OpenGamingCollective/asusctl"
homepage = "https://github.com/OpenGamingCollective/asusctl"
description = "Laptop feature control for ASUS ROG laptops and others"
edition = "2021"

[workspace]
resolver = "2"
members = [
  "asusctl",
  "asusd",
  "asus-shutdown",
  "asusd-user",
  "config-traits",
  "dmi-id",
  "rog-platform",
  "rog-dbus",
  "rog-anime",
  "rog-aura",
  "rog-profiles",
  "rog-control-center",
  "rog-slash",
  "simulators",
  "rog-scsi",
]

default-members = ["asusctl", "asusd", "asus-shutdown", "asusd-user", "rog-control-center"]
```

> `main` on GitLab says `version = "6.3.8"` and
> `repository = "https://gitlab.com/asus-linux/asusctl"` in the same file. The
> difference is the proof of the migration.

### 1.2 What each crate does

| crate | role | value to you |
|---|---|---|
| **`rog-platform`** | The whole sysfs/udev/hidraw access layer. `platform.rs` (platform_profile + GpuMode enum), `asus_armoury.rs` (firmware-attributes wrapper), `gpu_pci.rs` (dGPU detection + power status), `hid_raw.rs`, `power.rs` (battery/AC), `cpu.rs` (governor/EPP), `keyboard_led.rs`, `backlight.rs`, `cled.rs`, `usb_raw.rs`, `macros.rs` | **The most valuable piece.** Around 70% of the work your `gu-core` has to do is here. Unpublished, but copyable. |
| **`rog-aura`** | Aura type system + **HID packet generation**. `builtin_modes.rs` (the 0x5d 0xb3 packet), `usb.rs` (SET/APPLY packets), `keyboard/advanced.rs` (per-key 0xbc packets), `keyboard/power.rs` (power-zone bitmap), `aura_detection.rs` (support database), `effects/` | **Exactly what you are after for driving Aura from hidraw.** The raw bytes are in section 7. |
| **`rog-profiles`** | Fan curve types. `lib.rs` (`find_fan_curve_node()`, `FanCurveProfiles`), `fan_curve_set.rs` (`CurveData`, percent↔pwm conversion, writing to the device) | Small but correct. The `pwm{n}_enable` semantics live here. |
| **`rog-anime`** | AniMe Matrix image/gif processing (glam, pix, png_pong, gif) | **This machine has no AniMe.** Irrelevant. |
| **`rog-slash`** | Slash lighting (the side strip on GA403/GU605 and similar) | Not present on the GU606AX. Irrelevant. |
| **`rog-scsi`** | RGB for ROG external drives (STRIX Arion), over SG_IO | Irrelevant. |
| **`rog-dbus`** | zbus **client proxies** (`zbus_platform.rs`, `zbus_aura.rs`, `zbus_fan_curves.rs`, `asus_armoury.rs`, ...). Has a **path dependency** on `asusd`. | Only if you are going to talk to asusd. Temporary in the takeover plan. |
| **`asusd`** | The system daemon. `ctrl_platform.rs` (44 KB — profile/EPP/AC-DC), `ctrl_fancurves.rs`, `asus_armoury.rs`, `ctrl_gpu.rs`, `ctrl_backlight.rs`, `aura_laptop/`, `aura_anime/`, `aura_slash/`, `aura_scsi/`, `aura_manager.rs`, `config.rs` | Reference behaviour. Not to be copied but to be **understood**. |
| **`asusctl`** | The CLI. `main.rs`, `cli_opts.rs`, `aura_cli.rs`, `fan_curve_cli.rs`, `anime_cli.rs`, `slash_cli.rs`, `scsi_cli.rs`, `xgm_led_cli.rs` | An interface example for your `gu` CLI. |
| **`asusd-user`** | User-session daemon (AniMe animations) | Irrelevant. |
| **`asus-shutdown`** | The service that applies queued GPU firmware writes at shutdown | **Very important** — section 5.4. |
| **`rog-control-center`** | Slint GUI + tray (`ksni`) | What your GTK4 GUI will replace. `ui/setup_*.rs` is a good reference. |
| **`config-traits`** | `StdConfig`/`StdConfigLoad` — RON config load/write traits | Small, copyable. |
| **`dmi-id`** | `/sys/class/dmi/id/*` reader | 1 file. Copy it and move on. |
| **`simulators`** | AniMe LED map simulator + (in 6.3.11) a hardware test runner | Irrelevant. |

### 1.3 Usability as a standalone library — crates.io status

Queried through `https://crates.io/api/v1/crates/<name>` (2026-07-31):

| crate name | crates.io | note |
|---|---|---|
| `rog_anime` | **PRESENT** — max 1.3.0, last update **2021-12-19**, 6951 downloads | 4.5 years old, unrelated to the 6.3.11 in the workspace |
| `rog_aura` | **ABSENT** | |
| `rog_platform` | **ABSENT** | |
| `rog_dbus` | **ABSENT** | |
| `rog_profiles` | **ABSENT** | |
| `rog_slash` | **ABSENT** | |
| `rog_scsi` | **ABSENT** | |
| `asusctl` / `asusd` | **ABSENT** | |
| `supergfxctl` | **ABSENT** | |
| `dmi_id` / `config_traits` | **ABSENT** | |

The hyphenated variants (`rog-aura`, `rog-platform` ...) are missing too.

**Why they cannot be published:** the crate manifests use path dependencies, and
crates.io does not accept path dependencies:

```toml
# rog-aura/Cargo.toml
[dependencies]
dmi_id = { path = "../dmi-id" }

# rog-profiles/Cargo.toml
rog_platform = { path = "../rog-platform" }

# rog-dbus/Cargo.toml
asusd       = { path = "../asusd" }
rog_anime   = { path = "../rog-anime", features = ["dbus"] }
rog_slash   = { path = "../rog-slash", features = ["dbus"] }
rog_scsi    = { path = "../rog-scsi", features = ["dbus"] }
rog_aura    = { path = "../rog-aura" }
rog_profiles= { path = "../rog-profiles" }
rog_platform= { path = "../rog-platform" }
```

`rog-dbus` additionally depends on **`asusd` itself** — so taking the client
library means compiling the entire daemon. That kills the "just take the proxies"
idea.

### 1.4 Crate manifests (raw)

```toml
# ---- rog-platform/Cargo.toml ----
[package]
name = "rog_platform"
license.workspace = true
version.workspace = true
readme.workspace = true
authors.workspace = true
repository.workspace = true
homepage.workspace = true
edition.workspace = true

[dependencies]
log.workspace = true
serde.workspace = true
zbus.workspace = true
concat-idents.workspace = true
udev.workspace = true
inotify.workspace = true
rusb.workspace = true
thiserror.workspace = true
nvml-wrapper.workspace = true

[dev-dependencies]
serde_json = { workspace = true, features = ["preserve_order"] }
```

```toml
# ---- rog-aura/Cargo.toml ----
[package]
name = "rog_aura"
license.workspace = true
version.workspace = true
description = "Types useful for fancy keyboards on ASUS ROG laptops"
keywords = ["ROG", "ASUS", "Aura"]
exclude = ["data"]

[features]
default = ["dbus", "ron"]
dbus = ["zbus"]

[dependencies]
serde.workspace = true
zbus = { workspace = true, optional = true }
dmi_id = { path = "../dmi-id" }
log.workspace = true
ron = { workspace = true, optional = true }
thiserror.workspace = true
```

```toml
# ---- rog-profiles/Cargo.toml ----
[package]
name = "rog_profiles"
license.workspace = true

[features]
default = ["dbus"]
dbus = ["zbus"]

[dependencies]
log.workspace = true
udev.workspace = true
serde.workspace = true
rog_platform = { path = "../rog-platform" }
zbus = { workspace = true, optional = true }
thiserror.workspace = true
```

### 1.5 Workspace dependencies (versions — the ones you will be using too)

```toml
argh = "^0.1.19"
ashpd = { version = "^0.13.13", default-features = false, features = ["async-io", "global_shortcuts"] }
concat-idents = "^1.1.5"
console-subscriber = "^0.5.0"
dirs = "^6.0.0"
env_logger = "^0.11.11"
futures-util = "^0.3.33"
gif = "^0.14.2"
glam = { version = "^0.33.2", features = ["serde"] }
image = "^0.25.10"
inotify = "^0.11.4"
ksni = { version = "^0.3.6", default-features = false, features = ["async-io"] }
libc = "^0.2.189"
log = "^0.4.33"
logind-zbus = { version = "^5.3.2" }
mio = "^1.2.2"
notify-rust = { version = "^4.18.0", features = ["z", "async"] }
nvml-wrapper = "^0.12.1"
pix = "^1.0.1"
png = "^0.18.1"
png_pong = "^0.12.0"
ron = "^0.12.2"
rusb = "^0.9.4"
# ... (tokio, zbus 5.x, serde, slint, udev, thiserror follow)
```

Important: **zbus 5.x** and **logind-zbus 5.3.x**. Your `gud` should use these as
well, otherwise you will run into mismatches in the D-Bus type signatures.

### 1.6 Sources (section 1)

- https://raw.githubusercontent.com/flukejones/asusctl/main/Cargo.toml
- https://gitlab.com/asus-linux/asusctl/-/raw/main/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/Cargo.toml
- https://crates.io/api/v1/crates/rog_anime  (PRESENT, 1.3.0, 2021-12-19)
- https://crates.io/api/v1/crates/rog_platform  (404)

---

## 2. License — MPL-2.0, and the terms for borrowing code

The `LICENSE` file: **Mozilla Public License Version 2.0**, 373 lines, standard
text. There are also copies at `rog-anime/LICENSE`, `rog-aura/LICENSE` and
`simulators/LICENSE`. `Cargo.toml`: `license = "MPL-2.0"`. README:

> "Mozilla Public License 2 (MPL-2.0)"

supergfxctl `Cargo.toml`: `license = "MPL-2.0"` (the same).

**What MPL-2.0 means in practice (for your situation):**

| what you do | your obligation |
|---|---|
| Copy a **file** out of `rog-platform` into `gu-core` | That **file** stays MPL-2.0. Keep the license header at the top. You have to publish its source. The rest of the project can carry whatever license you like. |
| Take a **function/data table** from a file and paste it into a file of your own | Your file counts as "Modifications" → it falls under the MPL. The safe route: **keep it in a separate file** (something like `src/vendor/rog_platform_hidraw.rs`) and mark it with a header. |
| Learn only the **protocol** (the byte format, the sysfs paths) from documentation and write it from scratch | **No obligation whatsoever.** Facts are not copyrightable. |
| Link it as a git dependency (`rog_platform = { git = "..." }`) | The library stays MPL, your code is unaffected. But you inherit the version-pinning headache (see 1.3). |
| Distribute binaries | The MPL requires you to keep the source code accessible; because it is "per-file", only the MPL files. |

MPL-2.0 is **not GPL**: it does not infect the whole project, it stops at the file
boundary. For your "core in Rust, GUI in Python" stack this is the **most
comfortable** scenario.

> **Recommendation:** collect every MPL file you copy under `src/vendor/`, note in
> the `README` that "this directory was taken from asusctl, MPL-2.0", and do not
> delete the file headers. When you take protocol knowledge (byte tables, sysfs
> paths) from this document and write your own code, there is no obligation at all.

**Sources:** https://raw.githubusercontent.com/flukejones/asusctl/main/LICENSE ·
https://raw.githubusercontent.com/flukejones/asusctl/main/README.md (the
"License & Trademarks" section) · https://gitlab.com/asus-linux/supergfxctl/-/raw/main/Cargo.toml

---

## 3. The D-Bus API — the full picture, and what changed in 6.3.x

### 3.1 asusd — `xyz.ljones.Asusd` (system bus)

The object tree on this machine (6.3.10):

```
/xyz/ljones                       → xyz.ljones.Platform, xyz.ljones.FanCurves, xyz.ljones.Backlight
/xyz/ljones/Gpu                   → xyz.ljones.Gpu                (READ ONLY)
/xyz/ljones/asus_armoury/<attr>   → xyz.ljones.AsusArmoury        (one object per attr)
/xyz/ljones/aura/19b6_2_4         → xyz.ljones.Aura
```

`rog-dbus/src/lib.rs` discovers these with **ObjectManager** — it does not hardcode
paths:

```rust
let f = zbus::fdo::ObjectManagerProxy::new(&conn, "xyz.ljones.Asusd", "/").await?;
let interfaces = f.get_managed_objects().await?;
// collect paths by interface name, sort them, build proxies
```

**Your implementation should do the same.** The `19b6_2_4` path is formed from the
product ID and the USB interface/endpoint numbers; do not hardcode it.

### 3.2 `xyz.ljones.Platform` — live values on this machine (via gdbus)

```
NextPlatformProfile          method  -      -
OneShotFullCharge            method  -      -
SupportedProperties          method  -      as
ChangePlatformProfileOnAc    prop b  false      writable
ChangePlatformProfileOnBattery prop b false     writable
ChargeControlEndThreshold    prop y  80         writable
DisableNvidiaPowerdOnBattery prop b  true       writable
EnablePptGroup               prop b  false      writable
PlatformProfile              prop u  4          writable   ← Custom
PlatformProfileChoices       prop au [0, 1]                ← Balanced, Performance
PlatformProfileLinkedEpp     prop b  false      writable
PlatformProfileOnAc          prop u  1          writable
PlatformProfileOnBattery     prop u  2          writable
ProfileBalancedEpp           prop u  3          writable
ProfilePerformanceEpp        prop u  1          writable
ProfileQuietEpp              prop u  4          writable
Version                      prop s  "6.3.9"
```

Verification commands and their output (2026-07-31):

```
$ gdbus call --system --dest xyz.ljones.Asusd --object-path /xyz/ljones \
    --method org.freedesktop.DBus.Properties.Get xyz.ljones.Platform PlatformProfileChoices
(<[uint32 0, 1]>,)

$ gdbus ... PlatformProfile
(<uint32 4>,)
```

### 3.3 ⚠️ CONTRADICTION — `PlatformProfileChoices` has two entries, not three

In the user's `03-dbus-arayuzleri.md`:

```
.PlatformProfileChoices  property  au  2 0 1   emits-change
```

and in `02-yol-haritasi.md`:

> `PlatformProfileChoices` = `[2, 0, 1]`. That is, asusd reports quiet as **4 when
> read, 2 when written**

**This is a misreading.** `busctl` prints arrays as `<element_count> <element...>`.
`au 2 0 1` = "a u array with 2 elements: 0, 1". `gdbus` answers the same query with
`(<[uint32 0, 1]>,)`. The same format appears on other lines of that document, and
there it was read correctly:

| busctl line | actual content |
|---|---|
| `.SupportedBasicModes property au 1 0` | 1 element: `[Static]` ✔ read correctly |
| `.SupportedBrightness property au 4 0 1 2 3` | 4 elements: `[0,1,2,3]` ✔ |
| `.PossibleValues property ai 2 0 1` | 2 elements: `[0,1]` ✔ |
| `.PlatformProfileChoices property au 2 0 1` | 2 elements: `[0,1]` ✘ taken as 3 |

**Conclusion:** Quiet really is absent from choices. No reading along the lines of
"asusd's own enum list" is needed — the list comes straight from the
`/sys/firmware/acpi/platform_profile_choices` file (section 3.5).

### 3.4 ⚠️ CONTRADICTION — `PlatformProfile = 4` is not Quiet, it is **Custom**

`rog-platform/src/platform.rs`:

```rust
#[repr(u32)]
#[zvariant(signature = "u")]
pub enum PlatformProfile {
    #[default]
    Balanced = 0,
    Performance = 1,
    Quiet = 2,
    LowPower = 3,
    Custom = 4,
}

impl From<&PlatformProfile> for &str {
    fn from(profile: &PlatformProfile) -> &'static str {
        match profile {
            PlatformProfile::Balanced    => "balanced",
            PlatformProfile::Performance => "performance",
            PlatformProfile::Quiet       => "quiet",
            PlatformProfile::LowPower    => "low-power",
            PlatformProfile::Custom      => "custom",
        }
    }
}
```

`asusd/src/ctrl_platform.rs`:

```rust
#[zbus(property)]
fn platform_profile(&self) -> Result<PlatformProfile, FdoErr> {
    let policy: PlatformProfile = self.platform.get_platform_profile()?.as_str().into();
    Ok(policy)
}
```

So **a string is read and converted into the enum.** On this machine:

```
$ cat /sys/firmware/acpi/platform_profile
custom
```

→ `"custom"` → `Custom = 4`. Reading and writing are **not asymmetric**; there is a
single, consistent enum. It is only that the value reported by the aggregate node
is "custom".

`LowPower = 3` and `Custom = 4` **were added in the 6.3.x series** (CHANGELOG 6.3.1:
"Fix improper Quiet profile usage when only LowPower is available"). Older docs do
not have these two values.

### 3.5 Which file asusd reads — the root cause

`rog-platform/src/platform.rs`:

```rust
impl RogPlatform {
    attr_string!("platform_profile", pp_path);
    attr_string_array!("platform_profile_choices", pp_path);

    pub fn new() -> Result<Self> {
        // udev: subsystem=platform, sysname=asus-nb-wmi
        ...
        return Ok(Self {
            path: device.syspath().to_owned(),
            pp_path: PathBuf::from("/sys/firmware/acpi"),   // ← AGGREGATE NODE
        });
    }
}
```

**`pp_path` is hardcoded to `/sys/firmware/acpi`.** asusd **never** uses the driver
node (`/sys/class/platform-profile/platform-profile-N/profile`). The state measured
on this machine:

```
$ cat /sys/firmware/acpi/platform_profile
custom
$ cat /sys/firmware/acpi/platform_profile_choices
balanced performance

$ for d in /sys/class/platform-profile/platform-profile-*; do ... done
platform-profile-0  name=asus-wmi          profile=quiet     choices=quiet balanced performance
platform-profile-1  name="SoC Power Slider" profile=balanced choices=low-power balanced performance
```

There are two providers: `asus-wmi` and **`SoC Power Slider`** (Intel Panther Lake).
The intersection = `{balanced, performance}`. `quiet` exists only on asus-wmi and
`low-power` only on the SoC → both drop out of the aggregate node. Because the
profiles diverge, the aggregate node reports `custom`.

**The decision for the user's implementation:** do not hardcode `pp_path`. First
look for `asus-wmi` among `/sys/class/platform-profile/*/name`, then read/write
`profile`+`choices` from there; use the aggregate node only to observe "what is ppd
doing". This is exactly the thing asusctl does not do.

### 3.6 `xyz.ljones.FanCurves`

```
FanCurveData             method  u                            → a(s(yyyyyyyy)(yyyyyyyy)b)
SetCurvesToDefaults      method  u                            → -
SetFanCurve              method  u(s(yyyyyyyy)(yyyyyyyy)b)    → -
SetFanCurvesEnabled      method  ub                           → -
SetProfileFanCurveEnabled method usb                          → -
```

Tuple order: `(fan_name: s, pwm: [u8;8], temp: [u8;8], enabled: b)`.
The `fan` field is a `FanCurvePU` and serializes as a **string**
(`zvariant(signature = "s")`): `"cpu"` / `"gpu"` / `"mid"` — in introspection it
shows up as `CPU`, `GPU`.

Live output (2026-07-31):

```
$ gdbus call --system --dest xyz.ljones.Asusd --object-path /xyz/ljones \
    --method xyz.ljones.FanCurves.FanCurveData 0        # 0 = Balanced
([('CPU', (0x02,0x0c,0x1c,0x2d,0x38,0x56,0x70,0x82),
          (0x00,0x37,0x3b,0x3f,0x43,0x47,0x4b,0x4f), false),
  ('GPU', (0x02,0x0c,0x1c,0x2b,0x38,0x51,0x66,0x75),
          (0x00,0x31,0x35,0x39,0x3d,0x41,0x44,0x47), false)],)

$ ... FanCurveData 2                                     # 2 = Quiet
(@a(s(yyyyyyyy)(yyyyyyyy)b) [],)                        ← EMPTY
```

Quiet is empty. The reason is in section 6.3.

### 3.7 `xyz.ljones.AsusArmoury` (one object per attr)

```
ApplyQueuedGpuValue  method    -   → b
RestoreDefault       method    -   → -
AvailableAttrs       prop as
CurrentValue         prop i        writable
DefaultValue         prop i
MaxValue             prop i
MinValue             prop i
Name                 prop s
PossibleValues       prop ai
QueuedGpuValue       prop i
ScalarIncrement      prop i
```

`QueuedGpuValue` + `ApplyQueuedGpuValue` **arrived with 6.3.9+** — so that a GPU
mode change can be deferred to shutdown (section 5.4).

The objects on this machine:
`boot_sound, charge_mode, dgpu_disable, gpu_mux_mode, nv_base_tgp,
nv_dynamic_boost, nv_temp_target, nv_tgp, ppt_pl1_spl, ppt_pl2_sppt, ppt_pl3_fppt`
(on D-Bus). In sysfs there is additionally `pending_reboot`, and **`ppt_enabled` is
ABSENT** — that matters, see section 4.4.

All attribute names asusd knows about (from `strings` on the installed binary):

```
boot_sound  nv_tgp  apu_mem  charge_mode  egpu_enable  nv_base_tgp  ppt_pl1_spl
dgpu_disable  gpu_mux_mode  ppt_apu_sppt  ppt_pl2_sppt  ppt_pl3_fppt
mcu_powersave  mini_led_mode  panel_hd_mode  egpu_connected  nv_temp_target
cores_performance  ppt_platform_sppt  screen_auto_brightness
ppt_enabled  panel_overdrive  pending_reboot
```

### 3.8 `xyz.ljones.Aura`

```
AllModeData          method  -    → a{u(uu(yyy)(yyy)ss)}
DirectAddressingRaw  method  aay  → -
Brightness           prop u       writable
DeviceType           prop u
LedMode              prop u       writable
LedModeData          prop (uu(yyy)(yyy)ss)  writable
LedPower             prop (a(ubbbb))        writable
SupportedBasicModes  prop au
SupportedBasicZones  prop au
SupportedBrightness  prop au
SupportedPowerZones  prop au
```

The `LedModeData` tuple layout (`AuraEffect`):
`(mode: u, zone: u, colour1: (yyy), colour2: (yyy), speed: s, direction: s)`.
`speed` and `direction` serialize as **strings** (`zvariant(signature="s")`),
like `"Med"` / `"Right"` — which is why introspection shows `ss`.

`LedPower` = `(a(ubbbb))` = `[(zone: u, boot: b, awake: b, sleep: b, shutdown: b)]`.

`DirectAddressingRaw(aay)` = an array of raw per-key/zoned packets. On the client
side, `rog-dbus` **blocks for 33 ms** on every call:

```rust
const BLOCKING_TIME: u64 = 33; // 100ms = 10 FPS, max 50ms = 20 FPS, 40ms = 25 FPS
pub fn direct_addressing_raw(&self, direct_raw: AuraLaptopUsbPackets) -> Result<()> {
    self.0.direct_addressing_raw(direct_raw)?;
    std::thread::sleep(std::time::Duration::from_millis(BLOCKING_TIME));
    Ok(())
}
```

→ **a ceiling of ~30 FPS.** If you write to hidraw directly there is no such limit.

### 3.9 `xyz.ljones.Gpu` — READ ONLY

`asusd/src/ctrl_gpu.rs` (tag 6.3.10):

```rust
const GPU_ZBUS_PATH: &str = "/xyz/ljones/Gpu";

#[interface(name = "xyz.ljones.Gpu")]
impl CtrlGpu {
    #[zbus(property)] fn power_status(&self) -> &str  { ... }
    #[zbus(property)] fn vendor(&self) -> String      { ... }
    #[zbus(property)] fn mode(&self) -> String {
        if asus_dgpu_disable_exists() {
            if let Ok(disabled) = asus_dgpu_disabled() {
                if disabled { return "Integrated".to_string(); }
            }
        }
        if asus_gpu_mux_exists() {
            if let Ok(discreet) = asus_gpu_mux_discreet() {
                if discreet { return "Ultimate".to_string(); }
            }
        }
        match self.power_status {
            GfxPower::Active | GfxPower::Suspended | GfxPower::Off => "Optimus".to_string(),
            _ => "Unknown".to_string(),
        }
    }
}
```

**There is no setter.** `Mode` is merely **derived** from two sysfs attributes. To
change the mode you write to the `asus_armoury/dgpu_disable` or `.../gpu_mux_mode`
object (and even that gets queued — section 5.4).

`power_status` comes from the `runtime_status` file through an inotify watcher; if
there is no dGPU, periodic re-detection runs **every 3 seconds**
(`"CtrlGpu: starting periodic re-detection (every 3s)"`).

### 3.10 What changed on D-Bus in 6.3.x (from the CHANGELOG)

| version | D-Bus/architecture change |
|---|---|
| **6.0.0** | move to zbus 4.0.1; slint UI; **all interfaces moved under `/org/asuslinux/`**; the Aura interface restructured for multi-device + hotplug |
| 6.0.6 | dbus paths sanitized; **ObjectManager moved to the root (`/`)** |
| 6.1.5 | fan-curve proxy type signatures fixed |
| 6.1.15 | asus-armoury state is updated according to the AC plug state |
| 6.1.22 | `nv_tgp` made writable; dGPU attributes handled like a power profile |
| **6.3.0** | TUF keyboard powerstate; the CLI simplified |
| 6.3.1 | **"Fix improper Quiet profile usage when only LowPower is available"** — this is where the `LowPower` enum value comes from |
| 6.3.4 | `ppt_pl3_sppt` was not being classified as PPT → fixed |
| 6.3.5 | `dgpu_base_tgp` → `nv_base_tgp` name fix; `nv_tgp` slider |
| 6.3.8 | **"Prevent setting custom TDP without a custom fan curve"**; aura packet size fix; `asusd.service` 226/NAMESPACE |
| **6.3.9** | **"Remove supergfxctl completely"**; `QueuedGpuValue`/`ApplyQueuedGpuValue`; XG Mobile LED interface; the slash CLI changed |
| 6.3.10 | hardware monitoring section (GUI); XDG shortcuts |
| 6.3.11 | GPU power draw calculation; GPU state detection loop; tray icon colour |

> **The `Version` property says "6.3.9" but the package is 6.3.10.** In the 6.3.10
> tag the workspace `version` field was not updated. Base your version detection on
> the package manager or on a behaviour test, not on `Version`.

### 3.11 power-profiles-daemon — unchanged, but it has a pitfall

```
org.freedesktop.UPower.PowerProfiles
  HoldProfile      method sss → u
  ReleaseProfile   method u
  SetActionEnabled method sb
  ActiveProfile    prop s   writable
  Profiles         prop aa{sv}
    → {"Profile":"power-saver","CpuDriver":"intel_pstate","PlatformDriver":"platform_profile",...}
  Version          prop s  "0.30"
```

Inside `Profiles`: `"PlatformDriver": "platform_profile"` — ppd writes to the
**same aggregate node**. And the event is emitted twice:

```
/org/freedesktop/UPower/PowerProfiles : org.freedesktop.DBus.Properties.PropertiesChanged
/net/hadess/PowerProfiles            : the SAME event under the old interface name
```

Listen to both and you get double triggering. (Already in the user's document,
confirmed.)

### 3.12 Sources (section 3)

- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/src/platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/6.3.10/asusd/src/ctrl_gpu.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/src/zbus_aura.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/src/lib.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/CHANGELOG.md
- Local measurement: `gdbus call --system --dest xyz.ljones.Asusd ...` (2026-07-31)

---

## 4. `asus_armoury` support — the kernel side and the asusd side

### 4.1 Kernel: where the driver comes from

The `asus-armoury` driver was written by Luke D. Jones + Denis Benato, uses the
`fw_attributes_class` framework, and **landed in mainline in Linux 6.19**.
The asusctl README:

> "Support for TDP is tied to the new asus-armoury driver: available mainline
> since linux 6.19: everything older is not supported."

On this machine:

```
$ modinfo asus-armoury
filename:    /lib/modules/7.1.5-1-cachyos/kernel/drivers/platform/x86/asus-armoury.ko.zst
import_ns:   ASUS_WMI
author:      Luke Jones <luke@ljones.dev>
description: ASUS BIOS Configuration Driver
license:     GPL
alias:       wmi:0B3CBB35-E3C2-45ED-91C2-4C5A6D195D1C
intree:      Y
```

> **Note:** the driver's license is **GPL** (kernel module), separate from
> asusctl's MPL.

The kernel also prints this warning:

```
asus_wmi: Accessing attributes through /sys/bus/platform/asus_wmi is deprecated
          and will be removed in a future release.
          Please switch over to /sys/class/firmware_attributes.
```

### 4.2 Which path asusd uses

`rog-platform/src/asus_armoury.rs`:

```rust
/// The root sysfs path. This path should never change in kernel so
/// using udev to find it *should* not be required.
const BASE_DIR: &str = "/sys/class/firmware-attributes/asus-armoury/attributes/";
```

`rog-platform/src/gpu_pci.rs` (6.3.11), on the other hand, uses a **dual path** and
explains why:

```rust
// Both locations read the same WMI devstate and report the same values. The
// `asus-nb-wmi` attributes are deprecated in the kernel and are compiled out
// with CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n, so firmware-attributes comes first.
const ASUS_DGPU_DISABLE_PATHS: [&str; 2] = [
    "/sys/class/firmware-attributes/asus-armoury/attributes/dgpu_disable/current_value",
    "/sys/devices/platform/asus-nb-wmi/dgpu_disable",
];
const ASUS_GPU_MUX_PATHS: [&str; 2] = [
    "/sys/class/firmware-attributes/asus-armoury/attributes/gpu_mux_mode/current_value",
    "/sys/devices/platform/asus-nb-wmi/gpu_mux_mode",
];
```

On this machine **both** are present (CachyOS compiles with
`CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y`):

```
/sys/class/firmware-attributes/asus-armoury/attributes/
  boot_sound  charge_mode  dgpu_disable  gpu_mux_mode  nv_base_tgp
  nv_dynamic_boost  nv_temp_target  nv_tgp  pending_reboot
  ppt_pl1_spl  ppt_pl2_sppt  ppt_pl3_fppt

/sys/devices/platform/asus-nb-wmi/
  boot_sound  cpufv  dgpu_disable  gpu_mux_mode  nv_dynamic_boost
  nv_temp_target  ppt_fppt  ppt_pl1_spl  ppt_pl2_sppt
  throttle_thermal_policy  platform-profile  hwmon  leds  input
```

**The rule for your implementation:** `firmware-attributes` first, `asus-nb-wmi` as
the fallback. Code that writes only to `asus-nb-wmi` (= supergfxctl, see 5.2) will
silently die on future kernel builds.

### 4.3 ⚠️ The exact cause of `-ENODEV` — GU606 is missing from the kernel DMI table

Measured on this machine (AC plugged in, `online=1`):

| attribute | `current_value` | `min/max/default` | `type` |
|---|---|---|---|
| `ppt_pl1_spl` | **ENODEV** | none | integer |
| `ppt_pl2_sppt` | **ENODEV** | none | integer |
| `ppt_pl3_fppt` | **ENODEV** | none | integer |
| `nv_tgp` | **ENODEV** | none | integer |
| `nv_dynamic_boost` | **ENODEV** | none | integer |
| `nv_temp_target` | **ENODEV** | none | integer |
| `nv_base_tgp` | **95** | none | integer |
| `dgpu_disable` | 0 | poss=`0;1` | enumeration |
| `gpu_mux_mode` | 1 | poss=`0;1` | enumeration |
| `charge_mode` | 50 | poss=`0;1;2` | enumeration |
| `boot_sound` | 0 | poss=`0;1` | enumeration |

Kernel log (boot, 2026-07-31 16:59:36):

```
asus_armoury: No matching power limits found for this system
asus_wmi: Initialization: 0x1
asus_wmi: SFUN value: 0x21
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
```

The code in the driver (`drivers/platform/x86/asus-armoury.c`):

```c
#define __ROG_TUNABLE_SHOW(...)  \
    ...                          \
    if (!tunables || !tunables->power_limits) \
        return -ENODEV;
```

and the part that keeps the attribute from being created at all:

```c
/*
 * It returns false if limits is NULL or if the corresponding limit value is zero.
 */
static bool has_valid_limit(const char *name, const struct power_limits *limits)
{
    u32 limit_value = 0;
    if (!limits)
        return false;
    if (!strcmp(name, ATTR_PPT_PL1_SPL))       limit_value = limits->ppt_pl1_spl_max;
    else if (!strcmp(name, ATTR_PPT_PL2_SPPT)) limit_value = limits->ppt_pl2_sppt_max;
    else if (!strcmp(name, ATTR_PPT_PL3_FPPT)) limit_value = limits->ppt_pl3_fppt_max;
    else if (!strcmp(name, ATTR_PPT_APU_SPPT)) limit_value = limits->ppt_apu_sppt_max;
    else if (!strcmp(name, ATTR_PPT_PLATFORM_SPPT)) limit_value = limits->ppt_platform_sppt_max;
    else if (!strcmp(name, ATTR_NV_DYNAMIC_BOOST)) limit_value = limits->nv_dynamic_boost_max;
    else if (!strcmp(name, ATTR_NV_TEMP_TARGET))   limit_value = limits->nv_temp_target_max;
    ...
}
```

The `power_limits[]` DMI table inside `drivers/platform/x86/asus-armoury.h` holds
**75 board names**:

```
FA401EA FA401UM FA401UV FA401W FA507N FA507UV FA507R FA507X FA507Z FA607NU
FA607P FA608UM FA608WI FA617NS FA617NT FA617XS FA617XT FX507VI FX507VV FX507Z
FX607VU FX608JPR GA401Q GA402NJ GA402R GA402X GA403UI GA403UM GA403UV GA403WM
GA403WR GA403WW GA503QM GA503QR GA503R GA605W GU603Z GU604V GU605CP GU605CR
GU605CW GU605CX GU605MU GU605M GV301Q GV301R GV302XU GV302XV GV601R GV601V
GX650P GX650RX GZ302EA G513I G513QM G513QY G513R G614FP G614FR G614J G614PR
G615LR G634J G713PV G733C G733P G733QS G814J G834J G835LR G835LW H7606W
RC71 RC72 RC73XA
```

**`GU606` is not there.** This machine reports `/sys/class/dmi/id/board_name` =
`GU606AX`.

The structs (from the v14/v15 patch):

```c
struct power_limits {
    u8 ppt_pl1_spl_min, ppt_pl1_spl_def, ppt_pl1_spl_max;
    u8 ppt_pl2_sppt_min, ppt_pl2_sppt_def, ppt_pl2_sppt_max;
    u8 ppt_pl3_fppt_min, ppt_pl3_fppt_def, ppt_pl3_fppt_max;
    u8 ppt_apu_sppt_min, ppt_apu_sppt_def, ppt_apu_sppt_max;
    u8 ppt_platform_sppt_min, ppt_platform_sppt_def, ppt_platform_sppt_max;
    u8 nv_dynamic_boost_min, nv_dynamic_boost_max;
    u8 nv_temp_target_min, nv_temp_target_max;
    u8 nv_tgp_min, nv_tgp_def, nv_tgp_max;
};

struct power_data {
    const struct power_limits *ac_data;
    const struct power_limits *dc_data;
    bool requires_fan_curve;
};
```

The nearest neighbour — the **GU605CX** entry (raw):

```c
{
    .matches = {
        DMI_MATCH(DMI_BOARD_NAME, "GU605CX"),
    },
    .driver_data = &(struct power_data) {
        .ac_data = &(struct power_limits) {
            .ppt_pl1_spl_min = 45,
            .ppt_pl1_spl_max = 85,
            .ppt_pl2_sppt_min = 56,
            .ppt_pl2_sppt_max = 110,
            .nv_dynamic_boost_min = 5,
            .nv_dynamic_boost_max = 20,
            .nv_temp_target_min = 7,
            .nv_temp_target_max = 87,
            .nv_tgp_min = 95,
            .nv_tgp_def = 100,
            .nv_tgp_max = 110,
        },
        .dc_data = &(struct power_limits) {
            .ppt_pl1_spl_min = 25,
            .ppt_pl1_spl_max = 85,
            .ppt_pl2_sppt_min = 32,
            .ppt_pl2_sppt_max = 110,
            .nv_temp_target_min = 75,
            .nv_temp_target_max = 87,
        },
        .requires_fan_curve = true,
    },
},
```

and the AC block of the GU605MU (for comparison):

```c
.ac_data = &(struct power_limits) {
    .ppt_pl1_spl_min = 28,
    .ppt_pl1_spl_max = 90,
    .ppt_pl2_sppt_min = 28,
    .ppt_pl2_sppt_max = 135,
    .nv_dynamic_boost_min = 5,
    .nv_dynamic_boost_max = 20,
    .nv_temp_target_min = 75,
    .nv_temp_target_max = 87,
    ...
}
```

**An interesting match:** the GU605CX's `nv_tgp_min = 95` is the same as the
`nv_base_tgp = 95` on this machine. The real ceiling for the GU606AX's RTX 5090
Max-Q has to be measured, but the table structure can be copied verbatim.

**What this means for you:**
- PPT/TDP control is **currently impossible from userspace on this machine** — the
  cause is the kernel, not asusd.
- There are two routes: (a) add a GU606AX entry to the kernel and send it upstream
  (~25 lines, `asus-armoury.h`), (b) drop PPT from scope entirely and make do with
  Intel RAPL.
- The `requires_fan_curve: true` flag is the kernel-side counterpart of asusd's
  6.3.8 "Prevent setting custom TDP without a custom fan curve" behaviour.

**Extra finding:** `fan_curve_get_factory_default (0x00110032) failed: -19` (-19 =
ENODEV). The WMI factory fan curve query fails for **at least one profile**. This
may be a second contributor to the `quiet` fan curve staying empty (on top of the
missing choice). Which profile it blows up for was not measured — an **INFERENCE**,
not verified.

### 4.4 ⚠️ The asusd side: without `ppt_enabled`, PPT writes are **silently swallowed**

`asusd/src/asus_armoury.rs` — inside `set_current_value`:

```rust
FirmwareAttributeType::Ppt => {
    ...
    match tuning.enabled {
        true => {
            debug!("Tuning is enabled: setting value to PPT property {name} = {value}");
            AttrValue::Integer(value)
        }
        false => {
            warn!("Tuning is disabled: skipping setting value to PPT property {name}");
            AttrValue::None
        }
    }
}
...
// Only write to sysfs if we have a real value to apply.
if !matches!(apply_value, AttrValue::None) {
    self.attr.set_current_value(&apply_value)...
}
// write config after setting value  ← the config is written ANYWAY
self.config.lock().await.write();
```

So **the D-Bus call returns success, the config is written, the hardware is not.**
Upstream issue #149 (2026-07-02, open):

> "set_current_value for a Ppt attribute only writes to sysfs when the current
> profile's `Tuning.enabled == true`" — if the kernel does not expose the
> `ppt_enabled` attribute, that flag is never turned on.

Affected: asusctl 6.3.8+, kernel 7.1.2+ (mainline asus-armoury, ≥6.19).
Example board: ROG Strix SCAR 17 (G634JZ). **This machine has no `ppt_enabled`
either.**

The `asusd.ron` on this machine confirms it:

```ron
ac_profile_tunings: {
    Balanced:    ( enabled: false, group: {} ),
    Custom:      ( enabled: false, group: {} ),
    Performance: ( enabled: false, group: {} ),
},
dc_profile_tunings: {
    Performance: ( enabled: false, group: {} ),
    Custom:      ( enabled: false, group: {} ),
    Balanced:    ( enabled: false, group: {} ),
},
armoury_settings: {},
```

All three profiles are `enabled: false`, and **Quiet is absent entirely** (because
it is not in choices). Its D-Bus counterpart is `EnablePptGroup = false`.

**Conclusion:** on the GU606AX there are **two independent walls** in front of PPT
— the kernel DMI table (ENODEV) and asusd's tuning gate. Until both are cleared,
not a single watt changes.

### 4.5 ⚠️ If one attribute is rejected, **all of them** go down (issue #132)

`asusd/src/asus_armoury.rs:587` or thereabouts — inside `start_attributes_zbus()`,
a `break` (rather than `continue`) is used on a reload error:

> "When a single firmware attribute fails to reload during boot, the entire
> asus-armoury D-Bus interface fails to register, making rog-control-center
> report 'The asus-armoury driver is not loaded' despite the kernel module being
> active."

The trigger: `nv_dynamic_boost`. When booting on battery in Balanced/Quiet, asusd
tries to restore the saved value of `20`, and the firmware rejects it with `EINVAL`
(on battery the real ceiling is lower than `max_value = 20`).

Status: still present in 6.3.8 `main`. The proposed fix is `break` → `continue`.

What is seen in the user's document:

```
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'ppt_pl1_spl':
        Zbus(FDO(Failed("Could not read current value")))
```

This is the loop inside `emit_limits()` — there, `last_err` is collected and the
loop continues (nothing is lost wholesale), but the `break` on the `reload` path is
a separate problem.

`ArmouryAttributeRegistry::emit_limits` (main):

```rust
pub async fn emit_limits(&self, connection: &Connection) -> Result<(), RogError> {
    let mut last_err: Option<RogError> = None;
    for attr in &self.attrs {
        if let Err(e) = attr.emit_limits(connection).await {
            error!("Failed to emit updated limits for attribute '{}': {e:?}",
                   attr.attribute_name());
            last_err = Some(e);
        }
    }
    ...
}
```

**The lesson for your `gud`:** register every attribute **independently**. If one of
them returns ENODEV/EINVAL, do not cancel the others. On this machine six
attributes are ENODEV — `break` logic would be catastrophic here.

### 4.6 Sources (section 4)

- https://lwn.net/Articles/1042745/  (asus-armoury patch series, v15, 2025-10-20)
- https://lkml.iu.edu/hypermail/linux/kernel/2510.1/07378.html  ([PATCH v14 9/9] ppt_* and nv_* knobs)
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h
- https://github.com/OpenGamingCollective/asusctl/issues/149  (PPT silently dropped, open)
- https://github.com/OpenGamingCollective/asusctl/pull/150  (the fix PR, open)
- https://github.com/OpenGamingCollective/asusctl/issues/132  (break → continue, open)
- Local measurement: `journalctl -k`, `/sys/class/firmware-attributes/asus-armoury/attributes/*`

---

## 5. supergfxd — EXACTLY how it changes GPU modes

supergfxctl 5.2.7, MPL-2.0, `gitlab.com/asus-linux/supergfxctl`.
**Last commit 2025-11-08** (`5d503b1e`, "Merge branch 'asusmuxdgpu-fix'").
The AUR package was last changed **2025-06-18**. Effectively unmaintained.

### 5.1 Constants — which files it touches

`src/lib.rs`:

```rust
pub const CONFIG_PATH: &str        = "/etc/supergfxd.conf";
pub const DBUS_DEST_NAME: &str     = "org.supergfxctl.Daemon";
pub const DBUS_IFACE_PATH: &str    = "/org/supergfxctl/Gfx";
pub const CONFIG_NVIDIA_VKICD: &str = "/usr/share/vulkan/icd.d/nvidia_icd.json";
pub const KERNEL_CMDLINE: &str     = "/proc/cmdline";
const SLOTS: &str                  = "/sys/bus/pci/slots";
const MODPROBE_PATH: &str          = "/etc/modprobe.d/supergfxd.conf";
const DISPLAY_MANAGER: &str        = "display-manager.service";

const NOUVEAU_DRIVERS: [&str; 1] = ["nouveau"];
const NVIDIA_DRIVERS: [&str; 5] = [
    "nvidia_drm", "nvidia_modeset", "nvidia_uvm", "nvidia", "nvidia_wmi_ec_backlight"
];
const VFIO_DRIVERS: [&str; 6] = [
    "vfio_pci", "vfio_pci_core", "vfio_iommu_type1", "vfio_virqfd", "vfio_mdev", "vfio",
];
```

`src/special_asus.rs`:

```rust
const ASUS_DGPU_DISABLE_PATH: &str    = "/sys/devices/platform/asus-nb-wmi/dgpu_disable";
const ASUS_EGPU_ENABLE_PATH: &str     = "/sys/devices/platform/asus-nb-wmi/egpu_enable";
const ASUS_GPU_MUX_PATH: &str         = "/sys/devices/platform/asus-nb-wmi/gpu_mux_mode";
const ASUS_EGPU_ALT_ENABLE_PATH: &str = "/sys/bus/platform/devices/asus-nb-wmi/egpu_enable";

pub const ASUS_MODULES_LOAD_PATH: &str = "/etc/modules-load.d/asus.conf";
pub const ASUS_MODULES_LOAD: &[u8] = br#"
asus-wmi
asus-nb-wmi
"#;
```

### 5.2 ⚠️ supergfxctl uses ONLY the old (deprecated) path

All three paths above sit under `/sys/devices/platform/asus-nb-wmi/`.
The `firmware-attributes` path **never appears** (zero occurrences in the source
tree).

The kernel deprecated this path, and on kernels built with
`CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n` it **is not created at all**. asusctl 6.3.11
noticed this and switched to the dual path (section 4.2); supergfxctl did not, and
development stopped.

**Prediction (INFERENCE):** if CachyOS one day sets
`CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n`, supergfxd's `asus_dgpu_disable_exists()` will
return `false`, `get_supported_modes()` will only offer `[Integrated]`, and GPU
switching will die completely. This is a **concrete justification for your
application to take over**.

### 5.3 The mechanism — the `StagedAction` list and `perform()`

A supergfxd mode change is **not atomic**: each transition is produced as an
**action list** and then executed in order.

All the actions (`src/actions.rs`, `enum StagedAction`):

```rust
pub enum StagedAction {
    WaitLogout,                 // wait for the user to log out (logind)
    StopDisplayManager,         // stop display-manager.service
    StartDisplayManager,        // start display-manager.service
    NoLogind,                   // marker: logind is not in use
    LoadGpuDrivers,             // modprobe nvidia*
    UnloadGpuDrivers,           // rmmod nvidia*
    KillNvidia,                 // kill everything holding the nvidia device (lsof)
    KillAmd,                    // TODO: empty
    EnableNvidiaPersistenced,
    DisableNvidiaPersistenced,
    EnableNvidiaPowerd,
    DisableNvidiaPowerd,
    LoadVfioDrivers,
    UnloadVfioDrivers,
    DevTreeManaged,             // no hotplug, just unbind/remove
    RescanPci,
    UnbindRemoveGpu,            // unbind + remove (take it out of the PCI tree)
    UnbindGpu,                  // unbind only
    HotplugUnplug,              // /sys/bus/pci/slots/<n>/power ← "0"
    HotplugPlug,                // ... ← "1"
    AsusDgpuDisable,            // dgpu_disable ← 1
    AsusDgpuEnable,             // dgpu_disable ← 0
    AsusEgpuDisable,
    AsusEgpuEnable,
    AsusMuxIgpu,                // gpu_mux_mode ← 1
    AsusMuxDgpu,                // gpu_mux_mode ← 0
    WriteModprobeConf,          // write /etc/modprobe.d/supergfxd.conf
    CheckVulkanIcd,             // nvidia_icd.json ↔ nvidia_icd.json_inactive
    NotNvidia,
    None,
}
```

The `perform()` dispatch (raw):

```rust
pub async fn perform(&self, changing_to: GfxMode, device: &mut DiscreetGpu,
                     loop_exit: Arc<AtomicBool>) -> Result<(), GfxError> {
    match self {
        StagedAction::WaitLogout => wait_logout(loop_exit).await,
        StagedAction::StopDisplayManager => {
            do_systemd_unit_action(SystemdUnitAction::Stop, DISPLAY_MANAGER)?;
            wait_systemd_unit_state(SystemdUnitState::Inactive, DISPLAY_MANAGER)
        }
        StagedAction::StartDisplayManager =>
            do_systemd_unit_action(SystemdUnitAction::Start, DISPLAY_MANAGER),
        StagedAction::LoadGpuDrivers   => device.do_driver_action(DriverAction::Load),
        StagedAction::UnloadGpuDrivers => device.do_driver_action(DriverAction::Remove),
        StagedAction::LoadVfioDrivers  => do_driver_action("vfio-pci", DriverAction::Load),
        StagedAction::UnloadVfioDrivers => { for d in VFIO_DRIVERS.iter() { do_driver_action(d, DriverAction::Remove)?; } Ok(()) }
        StagedAction::KillNvidia       => kill_nvidia_lsof(),
        StagedAction::KillAmd          => Ok(()),   // TODO: do this
        StagedAction::EnableNvidiaPersistenced  => toggle_nvidia_persistenced(true, device.vendor()),
        StagedAction::DisableNvidiaPersistenced => toggle_nvidia_persistenced(false, device.vendor()),
        StagedAction::EnableNvidiaPowerd  => toggle_nvidia_powerd(true, device.vendor()),
        StagedAction::DisableNvidiaPowerd => toggle_nvidia_powerd(false, device.vendor()),
        StagedAction::RescanPci        => rescan_pci(device),
        StagedAction::UnbindRemoveGpu  => device.unbind_remove(),
        StagedAction::UnbindGpu        => device.unbind(),
        StagedAction::HotplugUnplug    => device.set_hotplug(HotplugState::Off),
        StagedAction::HotplugPlug      => device.set_hotplug(HotplugState::On),
        StagedAction::AsusDgpuDisable  => asus_dgpu_set_disabled(true),
        StagedAction::AsusDgpuEnable   => asus_dgpu_set_disabled(false),
        StagedAction::AsusEgpuDisable  => asus_egpu_set_enabled(false),
        StagedAction::AsusEgpuEnable   => asus_egpu_set_enabled(true),
        StagedAction::AsusMuxIgpu      => asus_gpu_mux_set_igpu(true),
        StagedAction::AsusMuxDgpu      => asus_gpu_mux_set_igpu(false),
        StagedAction::WriteModprobeConf => create_modprobe_conf(changing_to, device),
        StagedAction::CheckVulkanIcd   => { check_vulkan_icd(changing_to)...; Ok(()) }
        StagedAction::DevTreeManaged | StagedAction::NoLogind
            | StagedAction::NotNvidia | StagedAction::None => Ok(()),
    }
}
```

### 5.4 The action chains that apply to this machine (`hotplug_type: "Asus"`)

`/etc/supergfxd.conf` (right now):

```json
{
  "mode": "Hybrid",
  "vfio_enable": false,
  "vfio_save": false,
  "always_reboot": false,
  "no_logind": false,
  "logout_timeout_s": 180,
  "hotplug_type": "Asus"
}
```

`hotplug_type: Asus` determines two actions:

```rust
let hotplug_rm_type = match config.hotplug_type {
    HotplugType::Std  => Self::HotplugUnplug,     // /sys/bus/pci/slots/*/power
    HotplugType::Asus => Self::AsusDgpuDisable,   // dgpu_disable = 1   ← US
    HotplugType::None => Self::DevTreeManaged,
};
let hotplug_add_type = match config.hotplug_type {
    HotplugType::Std  => Self::HotplugPlug,
    HotplugType::Asus => Self::AsusDgpuEnable,    // dgpu_disable = 0   ← US
    HotplugType::None => Self::DevTreeManaged,
};
```

**Hybrid → Integrated** (`supergfxctl -m Integrated` on this machine):

```rust
Action::StagedActions(vec![
    wait_logout,                    // WaitLogout   ← THE LOG-OUT HAPPENS HERE
    stop_display,                   // StopDisplayManager (+wait until Inactive)
    disable_nvidia_persistenced,
    disable_nvidia_powerd,
    kill_gpu_use,                   // KillNvidia (via lsof)
    Self::UnloadGpuDrivers,         // rmmod nvidia_drm, nvidia_modeset, nvidia_uvm, nvidia, nvidia_wmi_ec_backlight
    Self::UnbindRemoveGpu,          // unbind + remove
    Self::WriteModprobeConf,        // /etc/modprobe.d/supergfxd.conf
    Self::CheckVulkanIcd,           // nvidia_icd.json → nvidia_icd.json_inactive
    hotplug_rm_type,                // AsusDgpuDisable → dgpu_disable = 1
    start_display,                  // StartDisplayManager
])
```

**Integrated → Hybrid**:

```rust
Action::StagedActions(vec![
    wait_logout,
    stop_display,
    Self::WriteModprobeConf,
    Self::CheckVulkanIcd,           // nvidia_icd.json_inactive → nvidia_icd.json
    hotplug_add_type,               // AsusDgpuEnable → dgpu_disable = 0 (+500ms +50ms +rescan)
    Self::RescanPci,
    Self::LoadGpuDrivers,           // modprobe nvidia*
    enable_nvidia_persistenced,
    enable_nvidia_powerd,
    start_display,
])
```

**Hybrid/Integrated → AsusMuxDgpu** — note, **there is NO log-out**:

```rust
GfxMode::AsusMuxDgpu => Action::StagedActions(vec![
    Self::WriteModprobeConf,
    Self::CheckVulkanIcd,
    hotplug_add_type,               // "must always assume the possibility dgpu_disable was set"
    enable_nvidia_persistenced,
    enable_nvidia_powerd,
    Self::AsusMuxDgpu,              // gpu_mux_mode = 0
])
```

But `UserActionRequired::mode_change_action()` always returns `Reboot` for
`AsusMuxDgpu` — so the user is told to "reboot", yet the driver chain performs no
precondition check whatsoever.

**At boot (`action_list_for_boot`)** — not a mode change, but applying the saved
mode:

```rust
GfxMode::Hybrid => vec![
    Self::WriteModprobeConf, Self::CheckVulkanIcd,
    hotplug_add_type, Self::RescanPci, Self::LoadGpuDrivers,
    enable_nvidia_persistenced, enable_nvidia_powerd,
],
GfxMode::Integrated | GfxMode::NvidiaNoModeset => vec![
    disable_nvidia_persistenced, disable_nvidia_powerd,
    kill_gpu_use, Self::UnloadGpuDrivers, Self::UnbindRemoveGpu,
    Self::WriteModprobeConf, Self::CheckVulkanIcd, hotplug_rm_type,
],
```

The boot list has **no `WaitLogout`/`StopDisplayManager`** — which is why no session
is closed at boot.

### 5.5 The low level — exactly what gets written

**`asus_dgpu_set_disabled` (raw):**

```rust
/// Special ASUS only feature. On toggle to `off` it will rescan the PCI bus.
pub fn asus_dgpu_set_disabled(disabled: bool) -> Result<(), GfxError> {
    // Do not try to set it again if it has already been changed
    if asus_dgpu_disabled()? == disabled {
        debug!("asus_dgpu_set_disabled: already set to {disabled}. Early return");
        return Ok(());
    }
    debug!("asus_dgpu_set_disabled: {disabled}");
    // There is a sleep here because this function is generally called after a hotplug
    // enable, and the deivces require at least a touch of time to finish powering up/down
    std::thread::sleep(Duration::from_millis(500));
    // Need to set, scan, set to ensure mode is correctly set
    asus_gpu_toggle(disabled, ASUS_DGPU_DISABLE_PATH)?;
    if !disabled {
        // Purposefully blocking here. Need to force enough time for things to wake
        std::thread::sleep(Duration::from_millis(50));
        rescan_pci_bus()?;
    }
    debug!("asus_dgpu_set_disabled: success");
    Ok(())
}

fn asus_gpu_toggle(status: bool, path: &str) -> Result<(), GfxError> {
    let mut file = OpenOptions::new().write(true).open(Path::new(path))?;
    let status = if status { 1 } else { 0 };
    file.write_all(status.to_string().as_bytes())?;
    debug!("switched {path} to {status}");
    Ok(())
}
```

> "already set to true. Early return" — this is **exactly** the line the user saw in
> the log. It is not deference to the EC, just "it is already that way, do not
> write".

**PCI operations (`src/pci_device.rs`):**

```rust
pub fn rescan_pci_bus() -> Result<(), GfxError> {
    let path = PathBuf::from("/sys/bus/pci").join("rescan");
    write(&path, "1")...
}

pub fn unbind(&self) -> Result<(), GfxError> {
    if let Ok(mut path) = self.driver() {        // canonicalize(dev_path/driver)
        if path.exists() {
            path.push("unbind");
            return Self::write_file(path, self.name.as_bytes());  // "0000:02:00.0"
        }
    }
    Ok(())
}

pub fn remove(&self) -> Result<(), GfxError> {
    if self.dev_path.exists() {
        let mut path = self.dev_path.clone();
        path.push("remove");
        return Self::write_file(path, "1".as_bytes());
    }
    Ok(())
}

pub fn unbind_remove(&self) -> Result<(), GfxError> {
    self.unbind()?;
    self.remove()
}

fn set_hotplug(&self, state: HotplugState) -> Result<(), GfxError> {
    if let Some(path) = self.hotplug_path.as_ref() {   // /sys/bus/pci/slots/<n>/power
        let mut file = OpenOptions::new().write(true).open(path)?;
        file.write_all(<&str>::from(state).as_bytes())?;
    }
    Ok(())
}

pub fn set_runtime_pm(&self, state: RuntimePowerManagement) -> Result<(), GfxError> {
    // <dev_path>/power/control ← "auto" | "on" | "off"
}
```

`DiscreetGpu::unbind()` / `remove()` walk the devices in **reverse order**
(`.iter().rev()`) — the audio function (`02:00.1`) first, then the GPU (`02:00.0`).

**Loading/unloading modules (`src/lib.rs`)** — `modprobe`/`rmmod` are **external
commands**:

```rust
pub enum DriverAction { Remove, Load }
impl From<DriverAction> for &str {
    fn from(a: DriverAction) -> Self {
        match a { DriverAction::Remove => "rmmod", DriverAction::Load => "modprobe" }
    }
}

fn do_driver_action(driver: &str, action: DriverAction) -> Result<(), GfxError> {
    let mut cmd = Command::new(<&str>::from(action));
    cmd.arg(driver);
    let mut count = 0;
    const MAX_TRIES: i32 = 6;
    loop {
        if count > MAX_TRIES { ... break; }
        let output = cmd.output()?;
        if !output.status.success() {
            if output.stderr.ends_with("is not currently loaded\n".as_bytes()) { break; }
            if output.stderr.ends_with("is builtin.\n".as_bytes()) { return Err(GfxError::VfioBuiltin); }
            if output.stderr.ends_with("Permission denied\n".as_bytes()) { warn!(...); break; }
            if String::from_utf8_lossy(&output.stderr).contains(&format!("Module {} not found", driver)) {
                return Err(GfxError::MissingModule(driver.into()));
            }
            ...
        } else { break; }
        count += 1;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}
```

**6 attempts, 50 ms apart.** The `rmmod` dependency order is fixed by the
`NVIDIA_DRIVERS` array: `nvidia_drm → nvidia_modeset → nvidia_uvm → nvidia →
nvidia_wmi_ec_backlight`.

**Vulkan ICD (`src/config.rs`) — raw:**

```rust
pub(crate) fn check_vulkan_icd(mode: GfxMode) -> Result<(), GfxError> {
    let inactive_nv_icd: String = CONFIG_NVIDIA_VKICD.to_owned() + "_inactive";
    info!("check_vulkan_icd: checking for Vulkan ICD profiles...");
    if mode == GfxMode::Vfio || mode == GfxMode::Integrated {
        if std::path::Path::new(CONFIG_NVIDIA_VKICD).exists() {
            std::fs::rename(CONFIG_NVIDIA_VKICD, inactive_nv_icd)?;
        }
    } else if std::path::Path::new(&inactive_nv_icd).exists() {
        std::fs::rename(inactive_nv_icd.clone(), CONFIG_NVIDIA_VKICD)?;
    }
    Ok(())
}
```

**The modprobe.d content (raw):**

```rust
static MODPROBE_NVIDIA_BASE: &[u8] = br#"# Automatically generated by supergfxd
blacklist nouveau
alias nouveau off
"#;

static MODPROBE_NVIDIA_DRM_MODESET_ON: &[u8] = br#"
options nvidia-drm modeset=1
"#;

static MODPROBE_INTEGRATED: &[u8] = br#"# Automatically generated by supergfxd
blacklist nouveau
blacklist nvidia_drm
blacklist nvidia_uvm
blacklist nvidia_modeset
blacklist nvidia
blacklist nvidia-wmi-ec-backlight
"#;

static MODPROBE_NVIDIA_EC_BKLT: &[u8] = br#"
options nvidia-wmi-ec-backlight force=1
"#;

static MODPROBE_VFIO: &[u8] = br#"options vfio-pci ids="#;
```

Mode → content mapping:

```rust
let content = match mode {
    GfxMode::Hybrid | GfxMode::AsusEgpu | GfxMode::NvidiaNoModeset =>
        BASE + DRM_MODESET_ON + EC_BKLT,
    GfxMode::Vfio => create_vfio_conf(device),
    GfxMode::Integrated =>
        INTEGRATED + DRM_MODESET_ON + EC_BKLT,
    GfxMode::None | GfxMode::AsusMuxDgpu => vec![],   // ← THE FILE IS EMPTIED IN MUX
};
// /etc/modprobe.d/supergfxd.conf truncate + write + sync_all
```

> ⚠️ **In `AsusMuxDgpu` mode `/etc/modprobe.d/supergfxd.conf` is written EMPTY.**
> This is a candidate for the user's "the screen goes black in MUX" problem: the
> `nvidia-drm modeset=1` option disappears. Untested — an **INFERENCE**.

**Waiting for log-out (`wait_logout`) — raw:**

```rust
async fn wait_logout(loop_exit: Arc<AtomicBool>) -> Result<(), GfxError> {
    const SLEEP_PERIOD: Duration = Duration::from_millis(100);
    let logout_timeout_s = 30;                       // ← HARDCODED 30 s
    let start_time = Instant::now();
    let connection = Connection::system().await?;
    let manager = ManagerProxy::new(&connection).await?;
    while !loop_exit.load(Ordering::Acquire) {
        let sessions = manager.list_sessions().await?;
        if !graphical_user_sessions_exist(&connection, &sessions).await? { break; }
        if logout_timeout_s != 0
            && Instant::now().duration_since(start_time).as_secs() > logout_timeout_s {
            return Err(GfxError::SystemdUnitWaitTimeout(...));
        }
        sleep(SLEEP_PERIOD).await;
    }
    Ok(())
}
```

> ⚠️ **`logout_timeout_s = 30` is hardcoded inside the function.** The
> `"logout_timeout_s": 180` in `/etc/supergfxd.conf` **is not used on this code
> path.** The config field is read (`GfxConfig`) but `wait_logout` uses its own
> value. The real timeout is 30 seconds. (The comment also says "exit if 3 minutes
> pass" — the comment is wrong too.)

The criterion in `graphical_user_sessions_exist`: `SessionClass::User` **and**
`SessionType::{X11, Wayland, MIR}` **and** `SessionState::{Online, Active}`.
`Closing` does not count.

**`rescan_pci` (smart rescan):**

```rust
fn rescan_pci(device: &mut DiscreetGpu) -> Result<(), GfxError> {
    let mut do_find_device = device.devices().is_empty();
    for dev in device.devices() {
        if dev.is_dgpu() { do_find_device = false; break; }
        do_find_device = true;
    }
    if do_find_device {
        info!("do_rescan: Device rescan required");
        match DiscreetGpu::new() { Ok(dev) => *device = dev, Err(e) => warn!(...) }
    } else {
        info!("do_rescan: Rescanning PCI bus");
        rescan_pci_bus()?;   // should force re-attach of driver
    }
    Ok(())
}
```

### 5.6 `asus_boot_safety_check` — the BIOS wins in both directions (raw)

```rust
pub async fn asus_boot_safety_check(mode: GfxMode, asus_use_dgpu_disable: bool)
    -> Result<GfxMode, GfxError>
{
    if asus_use_dgpu_disable && !asus_dgpu_disable_exists() {
        if !create_asus_modules_load_conf()? {
            warn!("asus_boot_safety_check: Reboot required due to {} creation", ASUS_MODULES_LOAD_PATH);
        }
        warn!("... HotPlug type Asus is set but asus-wmi appear not loaded yet. Trying for 2 seconds. ...");
        let mut count = 2000 / 50;
        while !asus_dgpu_disable_exists() && count != 0 {
            sleep(Duration::from_millis(50)).await;
            count -= 1;
        }
    }

    if asus_gpu_mux_exists() {
        match asus_gpu_mux_mode()? {
            AsusGpuMuxMode::Discreet => {
                if asus_dgpu_disable_exists() && asus_dgpu_disabled()? {
                    error!("... dgpu_disable is on while gpu_mux_mode is descrete, can't continue safely, attempting to set dgpu_disable off");
                    asus_dgpu_set_disabled(false)?;
                }
                return Ok(GfxMode::AsusMuxDgpu);        // ← THE BIOS IMPOSES IT
            }
            AsusGpuMuxMode::Optimus => {
                if mode == GfxMode::AsusMuxDgpu {
                    warn!("... MUX is in Optimus mode but mode is set to AsusMuxDgpu. Switching to Hybrid");
                    return Ok(GfxMode::Hybrid);         // ← THE BIOS IMPOSES IT
                }
            }
        }
    }

    if asus_dgpu_disable_exists() {
        let dgpu_disabled = asus_dgpu_disabled()?;
        if !asus_use_dgpu_disable && dgpu_disabled {
            warn!("It appears dgpu_disable is true on boot with HotPlug type not set to Asus, will attempt to re-enable dgpu");
            if asus_dgpu_set_disabled(false).is_ok() { return Ok(GfxMode::Hybrid); }
            else { return Ok(GfxMode::Integrated); }
        } else if dgpu_disabled && mode != GfxMode::Integrated {
            warn!("... dgpu_disable is on but the mode isn't Integrated, setting mode to Integrated");
            return Ok(GfxMode::Integrated);
        }
    }
    ...
}
```

The MUX enum conversion (careful — **inverted logic**):

```rust
impl From<i8> for AsusGpuMuxMode {
    fn from(v: i8) -> Self {
        if v != 0 { return Self::Optimus; }   // 1 = Optimus
        Self::Discreet                        // 0 = Discreet (dGPU)
    }
}
```

The observation in the user's `05-gpu-modlari.md` — "without hotplug_type: Asus,
supergfxd used to force the card back on whenever it saw `dgpu_disable=1`" — is
**confirmed verbatim in the source**: it is the `!asus_use_dgpu_disable &&
dgpu_disabled` branch above.

### 5.7 The D-Bus interface (live, this machine)

```
$ busctl --system introspect org.supergfxctl.Daemon /org/supergfxctl/Gfx
org.supergfxctl.Daemon              interface -         -
.Config                             method    -         (ubbbbtu)
.Mode                               method    -         u
.PendingMode                        method    -         u
.PendingUserAction                  method    -         u
.Power                              method    -         u
.SetConfig                          method    (ubbbbtu) -
.SetMode                            method    u         u
.Supported                          method    -         au
.Vendor                             method    -         s
.Version                            method    -         s
.NotifyAction                       signal    u
.NotifyGfx                          signal    u
.NotifyGfxStatus                    signal    u
```

> **These are METHODS, not properties.** asusd uses properties, supergfxd uses
> methods. The two daemons need separate client code.

`(ubbbbtu)` = `GfxConfigDbus`:

```rust
pub struct GfxConfigDbus {
    pub mode: GfxMode,          // u
    pub vfio_enable: bool,      // b
    pub vfio_save: bool,        // b
    pub always_reboot: bool,    // b
    pub no_logind: bool,        // b
    pub logout_timeout_s: u64,  // t
    pub hotplug_type: HotplugType, // u
}
```

`SetMode(u) → u` returns a `UserActionRequired`
(`Logout=0, Reboot=1, SwitchToIntegrated=2, AsusEgpuDisable=3, Nothing=4`).

The full `UserActionRequired::mode_change_action()` table (the rows that apply to
this machine are in bold):

| →↓ current | Hybrid | Integrated | NvidiaNoModeset | Vfio | AsusEgpu | AsusMuxDgpu |
|---|---|---|---|---|---|---|
| **Hybrid** | Nothing | **Logout** | Nothing | SwitchToIntegrated | Logout | **Reboot** |
| **Integrated** | **Logout** | Nothing | Nothing | Nothing | Logout | **Reboot** |
| NvidiaNoModeset | Nothing | Nothing | Nothing | Nothing | Logout | Reboot |
| Vfio | Logout | Nothing | Nothing | Nothing | Logout | Reboot |
| AsusEgpu | Logout | Logout | Logout | SwitchToIntegrated | Nothing | Reboot |
| AsusMuxDgpu | Reboot | Reboot | Reboot | Reboot | Reboot | Nothing |

If `config.always_reboot = true`, everything falls through to `Reboot` and the
`wait_logout`/`stop_display` actions **never enter the list at all**:

```rust
if !config.no_logind & !config.always_reboot {
    wait_logout   = Self::WaitLogout;
    stop_display  = Self::StopDisplayManager;
    start_display = Self::StartDisplayManager;
};
```

> 💡 **Actionable tip:** set `"always_reboot": true` in `/etc/supergfxd.conf` and
> supergfxd will not close your session — it writes the mode, says "reboot
> required", and you reboot when you are done. This is the part of the user's
> "switching to Integrated closes my session" complaint that **can be solved with
> config**. (Not tried on this machine — an **INFERENCE**, but the code path is
> clear.)

### 5.8 asusd's NEW model — apply at shutdown (6.3.9+)

`asusd/src/asus_armoury.rs`:

```rust
FirmwareAttributeType::Gpu => {
    debug!("Queueing GPU attribute {name} = {value} for delayed apply");
    self.queued_gpu.lock().await.insert(self.name(), value);
    return Ok(());        // ← NOTHING IS WRITTEN TO SYSFS
}
```

```rust
/*
// This code would override the current_value with queued GPU value if present
// but I don't want to do that for now because it would cause confusion where
// current_value doesn't reflect actual firmware state until apply_queued_gpu_value
// is called. Instead, queued GPU values are only visible through the
// queued_gpu_value property and are applied on shutdown without affecting current_value.
*/
```

The header of `asus-shutdown/src/main.rs`:

```rust
const SERVICE_NAME: &str        = "asus-shutdown";
const SHUTDOWN_REASON: &str     = "defer risky ASUS GPU firmware writes until shutdown";
const WAIT_FOR_GPU_IDLE: Duration        = Duration::from_secs(15);
const GPU_IDLE_POLL_INTERVAL: Duration   = Duration::from_millis(500);
const GPU_IDLE_STABLE_FOR: Duration      = Duration::from_secs(2);
const ASUSD_BUS_NAME: &str      = "xyz.ljones.Asusd";
const ASUSD_ARMOURY_IFACE: &str = "xyz.ljones.AsusArmoury";
const NVIDIA_POWERD_SERVICE: &str = "nvidia-powerd.service";
const NVIDIA_SERVICES: &[&str] = &[
    NVIDIA_POWERD_SERVICE, "nvidia-persistenced.service", "nvidia-fabricmanager.service",
];
const NVIDIA_MODULE_PATHS: &[&str] = &[
    "/sys/module/nvidia", "/sys/module/nvidia_drm",
    "/sys/module/nvidia_modeset", "/sys/module/nvidia_uvm",
];
```

The flow: take a **shutdown inhibitor** from `logind` → wait for the
`PrepareForShutdown` signal → wait until the dGPU goes idle (15 s ceiling, 500 ms
poll, must be stable for 2 s) → stop the nvidia services and check the modules →
call `ApplyQueuedGpuValue()` → release the inhibitor.

**A comparison of the two architectures:**

| | supergfxd 5.2.7 | asusd 6.3.9+ |
|---|---|---|
| When it is applied | Immediately (by closing the session) | **At shutdown** |
| Session | `WaitLogout` + `StopDisplayManager` | **Untouched** |
| Module management | `rmmod`/`modprobe` (6 attempts) | They are unloaded at shutdown anyway |
| PCI | `unbind` + `remove` + `rescan` | None |
| Vulkan ICD | `nvidia_icd.json` ↔ `_inactive` | None |
| modprobe.d | Written | Not written |
| Effect | In the same session | **On the next boot** |
| Risk | High (D3cold lockups, DM restart) | Low |
| Knowing the outcome | Visible immediately | Unknown until boot |

### 5.9 ⚠️ BOTH are installed on this machine — risk of conflict

`asusd` 6.3.10 carries GPU control inside itself (`ctrl_gpu.rs`, the `asus_armoury`
queue, `asus-shutdown`), and `supergfxd` is running as well. Both look at the same
two sysfs attributes.

Observed conflict scenarios (from source analysis, all **INFERENCE** — not
triggered live):

1. If you write `asus_armoury/dgpu_disable.CurrentValue = 1` from the GUI, asusd
   queues it. At shutdown `asus-shutdown` writes it. On the next boot supergfxd
   sees `dgpu_disable=1` in `asus_boot_safety_check` and **forces** the config to
   `Integrated` (the `dgpu_disabled && mode != Integrated` branch). So asusd's
   queued value changes supergfxd's config.
2. The reverse: `supergfxctl -m Hybrid` makes supergfxd set `dgpu_disable=0`, and
   asusd's `current_value` inotify watcher emits `CurrentValueChanged`. Harmless,
   but the GUI shows an "unexpected" change.
3. asusd does not use the `asus-nb-wmi` path, supergfxd uses only that one. Since
   they look at the same WMI devstate they produce the same result today. When the
   kernel drops the deprecated attrs, **supergfxd goes blind while asusd keeps
   working**.

`asusctl` upstream **removed supergfxctl from optdepends** (issue #206, closed). On
Arch/AUR, `asusctl` 6.3.8-1 and `supergfxctl` 5.2.7-2 are still separate packages;
in the CachyOS repo it is `asusctl 6.3.10-1`, `supergfxctl 5.2.7-2`.

A related open complaint — issue #129 (2026-06-20):
> "Control over [Integrated, Hybrid] lost in rog-control-center" — the dropdown is
> frequently greyed out; mode switching works "about 20% of the time"; the tray
> icon shows no colour. The user went back to `supergfxctl` ("works 90% of the
> time"). It was fine in 6.3.8 and broke in later development releases. **Open.**

### 5.10 Sources (section 5)

- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/actions.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/special_asus.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/pci_device.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/config.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/lib.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/controller.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/zbus_iface.rs
- https://gitlab.com/api/v4/projects/asus-linux%2Fsupergfxctl/repository/commits (last commit 2025-11-08)
- https://raw.githubusercontent.com/flukejones/asusctl/main/asus-shutdown/src/main.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/src/gpu_pci.rs
- https://github.com/OpenGamingCollective/asusctl/issues/129
- https://github.com/OpenGamingCollective/asusctl/issues/206
- Local: `busctl --system introspect org.supergfxctl.Daemon /org/supergfxctl/Gfx`

---

## 6. The fan curve code — 0-255, the lattice, and the quantization that does not exist

### 6.1 Data structure and sysfs (raw, `rog-profiles/src/fan_curve_set.rs`)

```rust
pub(crate) fn pwm_str(fan: char, index: usize) -> String {
    format!("pwm{fan}_auto_point{}_pwm", index + 1)
}
pub(crate) fn temp_str(fan: char, index: usize) -> String {
    format!("pwm{fan}_auto_point{}_temp", index + 1)
}

#[derive(Deserialize, Serialize, Default, Debug, Clone)]
pub struct CurveData {
    pub fan: FanCurvePU,
    pub pwm: [u8; 8],
    pub temp: [u8; 8],
    pub enabled: bool,
}
```

Fan → pwm number:

```rust
impl From<FanCurvePU> for char {
    fn from(pu: FanCurvePU) -> char {
        match pu { FanCurvePU::CPU => '1', FanCurvePU::GPU => '2', FanCurvePU::MID => '3' }
    }
}
```

On this machine hwmon7 = `asus_custom_fan_curve`, and only `pwm1_*` and `pwm2_*`
exist (there is no MID fan).

Finding the node — **by name**, not by index:

```rust
pub fn find_fan_curve_node() -> Result<Device, ProfileError> {
    let mut enumerator = udev::Enumerator::new()?;
    enumerator.match_subsystem("hwmon")?;
    for device in enumerator.scan_devices()? {
        if device.parent_with_subsystem("platform")?.is_some() {
            if let Some(name) = device.attribute_value("name") {
                if name == "asus_custom_fan_curve" { return Ok(device); }
            }
        }
    }
    Err(ProfileError::NotSupported)
}
```

> The user's rule "find the node by `name`, do not cache the index" is **already
> implemented** in asusctl. Inherit it.

### 6.2 Writing to the device — the order is critical (raw)

```rust
/// Write this curve to the device fan specified by `self.fan`
pub fn write_to_device(&self, device: &mut Device) -> std::io::Result<()> {
    let pwm_num: char = self.fan.into();
    let enable = if self.enabled { '1' } else { '2' };

    for (index, out) in self.pwm.iter().enumerate() {
        let pwm = pwm_str(pwm_num, index);
        device.set_attribute_value(&pwm, out.to_string())?;
    }
    for (index, out) in self.temp.iter().enumerate() {
        let temp = temp_str(pwm_num, index);
        device.set_attribute_value(&temp, out.to_string())?;
    }
    // Enable must be done *after* all points are written pwm3_enable
    device.set_attribute_value(format!("pwm{pwm_num}_enable"), enable.to_string())
        .map_err(|e| error!("Failed to set pwm{pwm_num}_enable to {enable}: {e:?}")).ok();
    Ok(())
}
```

**The semantics of `pwm{n}_enable`:**

| value | meaning |
|---|---|
| `1` | custom curve **enabled** |
| `2` | custom curve **off** (firmware automatic) |
| `3` | **reset to factory defaults** (`set_active_curve_to_defaults` writes this) |

On this machine right now: `pwm1_enable=2`, `pwm2_enable=2` (off).

The profile write order (`rog-profiles/src/lib.rs`):

```rust
pub fn write_profile_curve_to_platform(&mut self, profile: PlatformProfile, device: &mut Device)
    -> Result<(), ProfileError>
{
    let fans = match profile { ... };
    for fan in fans.iter().filter(|f| !f.enabled) {
        fan.write_to_device(device)?;
    }
    // Write enabled fans last because the kernel currently resets *all* if one is
    // disabled
    for fan in fans.iter().filter(|f| f.enabled) {
        fan.write_to_device(device)?;
    }
    Ok(())
}
```

> **Kernel behaviour:** if one fan is set to `pwm*_enable=2`, **all** fans revert to
> automatic. So the disabled ones must be written first and the enabled ones after.
> Your implementation should do exactly the same.

Reading the factory defaults — **you have to switch into the profile**:

```rust
/// Each `platform_profile` has a different default and the defualt can be
/// read only for the currently active profile.
pub fn set_active_curve_to_defaults(&mut self, profile: PlatformProfile, device: &mut Device)
    -> Result<(), ProfileError>
{
    let fans = Self::supported_fans()?;
    for fan in fans {
        let pwm_num: char = fan.into();
        device.set_attribute_value(&format!("pwm{pwm_num}_enable"), "3")?;
    }
    self.read_from_dev_profile(profile, device)?;
    Ok(())
}
```

### 6.3 ⚠️ The root cause of the empty Quiet curve

`asusd/src/ctrl_fancurves.rs`, `CtrlFanCurveZbus::new()`:

```rust
if config.profiles.balanced.is_empty() || !config.file_path().exists() {
    info!("Fetching default fan curves");
    let current  = platform.get_platform_profile()?;
    let profiles = platform.get_platform_profile_choices()?;   // ← [Balanced, Performance]
    for this in profiles {
        // For each profile we need to switch to it before we
        // can read the existing values from hardware. The ACPI method used
        // for this is what limits us.
        platform.set_platform_profile(this.into())?;
        let mut dev = find_fan_curve_node()?;
        fan_curves.set_active_curve_to_defaults(this, &mut dev)?;
        ...
    }
    platform.set_platform_profile(current.as_str())?;
    config.profiles = fan_curves;
    config.write();
}
```

`get_platform_profile_choices()` reads
`/sys/firmware/acpi/platform_profile_choices` → `balanced performance`. **Quiet is
simply not in the loop**, so that profile is never entered and its factory curve is
never read.

The `/etc/asusd/fan_curves.ron` on this machine (raw) — the evidence:

```ron
(
    profiles: (
        balanced: [
            ( fan: CPU, pwm: (2, 12, 28, 45, 56, 86, 112, 130),
                        temp: (0, 55, 59, 63, 67, 71, 75, 79), enabled: false ),
            ( fan: GPU, pwm: (2, 12, 28, 43, 56, 81, 102, 117),
                        temp: (0, 49, 53, 57, 61, 65, 68, 71), enabled: false ),
        ],
        performance: [
            ( fan: CPU, pwm: (28, 45, 56, 86, 112, 130, 160, 181),
                        temp: (0, 57, 61, 65, 69, 73, 78, 83), enabled: false ),
            ( fan: GPU, pwm: (28, 43, 56, 81, 102, 117, 155, 181),
                        temp: (0, 45, 50, 55, 60, 65, 70, 75), enabled: false ),
        ],
        quiet: [],      ← EMPTY
        custom: [],     ← EMPTY
    ),
)
```

**The way out (for your implementation):** when reading the factory curves, use the
**driver node** (`/sys/class/platform-profile/platform-profile-N`, `name=asus-wmi`)
rather than the aggregate node. There, `choices=quiet balanced performance`. Switch
to `quiet`, write `pwm*_enable=3`, read, and switch back.

### 6.4 ⚠️ CONTRADICTION — the "lattice/quantization logic" does **not exist** in asusctl

Item 4 in the user's `OKU-BENI.md`:

> Duty is stored as 0-255 while the firmware's unit is percent. Before writing,
> snap it onto the `floor(percent × 255 / 100)` lattice.

**There is no such lattice in asusctl.** There is only a percent→pwm conversion in
the CLI's string parser, and even that uses **`round`**, not `floor`:

```rust
if percentages {
    if r > 100 { return Err(ProfileError::ParseFanCurvePercentOver100(r)); }
    p = (p as f32 * 2.55).round() as u8;        // ← ROUND
}
```

The reverse conversion (for display) is integer division:

```rust
(c.pwm[0] as u32) * 100 / 255
```

On the D-Bus path (`SetFanCurve`) there is **no conversion at all** — whatever
`[u8;8]` you hand over is written to sysfs verbatim.

**asusctl's own unit test documents the loss:**

```rust
#[test]
fn curve_data_from_str_to_str() -> Result<(), Box<dyn std::error::Error>> {
    let mut curve =
        CurveData::from_str("30c:1%,49c:2%,59c:3%,69c:4%,79c:31%,89c:49%,99c:56%,109c:58%")?;
    curve.enabled = true;
    assert_eq!(curve.temp, [30, 49, 59, 69, 79, 89, 99, 109]);
    assert_eq!(curve.pwm,  [3, 5, 8, 10, 79, 125, 143, 148]);

    let string: String = (&curve).into();
    // End result is slightly different due to type conversions and rounding errors
    assert_eq!(
        string.as_str(),
        "CPU: enabled: true, 30c:1%,49c:1%,59c:3%,69c:3%,79c:30%,89c:49%,99c:56%,109c:58%"
    );
    ...
}
```

Input `1%,2%,3%,4%,31%` → output `1%,1%,3%,3%,30%`. **This is the upstream-tested
version of the "the curve walks downwards" phenomenon the user observed.** Even the
comment says "rounding errors".

### 6.5 The firmware's real lattice — confirmed by measurement

This machine's **factory** balanced CPU curve: `pwm = (2, 12, 28, 45, 56, 86, 112, 130)`

| pwm | percent that satisfies `floor(p × 2.55)` | result of `round(p × 2.55)` | match |
|---|---|---|---|
| 2 | 1% → `floor(2.55)` = 2 ✔ | `round(2.55)` = **3** ✘ | floor |
| 12 | 5% → `floor(12.75)` = 12 ✔ | `round(12.75)` = **13** ✘ | floor |
| 28 | 11% → `floor(28.05)` = 28 ✔ | `round(28.05)` = 28 ✔ | both |
| 45 | 18% → `floor(45.90)` = 45 ✔ | `round(45.90)` = **46** ✘ | floor |
| 56 | 22% → `floor(56.10)` = 56 ✔ | `round(56.10)` = 56 ✔ | both |
| 86 | 34% → `floor(86.70)` = 86 ✔ | `round(86.70)` = **87** ✘ | floor |
| 112 | 44% → `floor(112.20)` = 112 ✔ | 112 ✔ | both |
| 130 | 51% → `floor(130.05)` = 130 ✔ | 130 ✔ | both |

**Eight points out of eight are `floor(percent × 255 / 100)`.** The user's
measurement is right; **asusctl's `round()` does not match the firmware lattice**
(4 deviations out of 8 points).

Performance CPU: `(28, 45, 56, 86, 112, 130, 160, 181)` → 11,18,22,34,44,51,63,71 %
— `floor(63×2.55)=160` ✔, `floor(71×2.55)=181` ✔. The same lattice.

> **Conclusion:** your `floor(percent × 255 / 100)` rule is correct and **better**
> than asusctl's. To avoid the loss: (a) store the **raw pwm**, not the percent, as
> the canonical state, (b) convert to percent only for display, (c) apply `floor`
> when the user enters a percent. Never build a read→percent→write loop.

### 6.6 The fan curve ↔ PPT link (added in 6.3.11)

`asusd/src/ctrl_fancurves.rs`:

```rust
/// Re-apply PPT values after fan curve writes. Fan curve changes reset
/// the EC fan mode, and PPT values must be re-sent afterwards.
async fn reapply_ppt(&self, profile: PlatformProfile) { ... }
```

`set_fan_curve`, `set_fan_curves_enabled` and `set_profile_fan_curve_enabled` all
call `reapply_ppt()` after writing.

The kernel-side counterpart is `struct power_data { ... bool requires_fan_curve; }`
together with CHANGELOG 6.3.8, "Prevent setting custom TDP without a custom fan
curve".

**The lesson:** writing a fan curve resets the EC's fan mode and drops the PPT
values. Your implementation must apply PPT + the fan curve **together** and **in
this order**: the fan curve first, PPT afterwards.

### 6.7 Related open bugs

**#196 — "Fan curves for Quiet profile silently reverted to enabled:false"**
(2026-07-23, open). The root-cause chain (from the issue text):

1. `CurveData::from_str` always initializes with `enabled: false`
   (verified in the source: `Ok(Self { fan: FanCurvePU::CPU, pwm, temp, enabled: false })`).
2. On save, the whole object (including enabled) is overwritten
   (`save_fan_curve`: `*this_curve = curve;`).
3. The `/sys/firmware/acpi/platform_profile` watcher fires while the config update
   is half-done → an inconsistent in-memory state is applied.
4. When the disabled curves are written first, the kernel flips **all** the fans to
   automatic; then only the enabled fan comes back and the others stay off.
5. The daemon **never reads** the `pwmX_enable` value → it cannot detect the
   divergence between the EC and memory.

Proposed fixes: (A) preserve the enabled flag, (B) a final "enable them all" pass
after writing, (C) read `pwmX_enable` back.

**#136 — "Fan curves desync from platform profile after boot"** (2026-06-25, open):
at boot the balanced curve stays active under the performance profile.

**#162 — "GA401QE: Custom fan curves are not reapplied after AC power events
despite remaining enabled"** (2026-07-12, open).

> **The takeaway for your implementation:** **read the state back from the device**
> (`pwmX_enable` + all 16 points), do not trust the in-memory config. The user's
> "verify the EFFECT, not the value" rule applies here verbatim, and it is exactly
> what upstream does not do.

### 6.8 Sources (section 6)

- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/src/fan_curve_set.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/src/lib.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_fancurves.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusctl/src/fan_curve_cli.rs
- https://github.com/OpenGamingCollective/asusctl/issues/196
- https://github.com/OpenGamingCollective/asusctl/issues/136
- https://github.com/OpenGamingCollective/asusctl/issues/162
- Local: `/etc/asusd/fan_curves.ron`, `/sys/class/hwmon/hwmon7/*`

---

## 7. Aura — the root cause of `NotSupported` and the COMPLETE HID protocol

### 7.1 ⚠️ `NotSupported` is 100% a software gate

`asusd/src/aura_laptop/trait_impls.rs`:

```rust
async fn set_led_mode_data(&mut self, effect: AuraEffect) -> Result<(), ZbErr> {
    let mut config = self.0.config.lock().await;
    if !config.support_data.basic_modes.contains(&effect.mode)
        || effect.zone != AuraZone::None
            && !config.support_data.basic_zones.contains(&effect.zone)
    {
        return Err(ZbErr::NotSupported(format!(
            "The Aura effect is not supported: {effect:?}"
        )));
    }
    self.0.write_effect_and_apply(config.led_type, &effect).await?;
    ...
}
```

**The hardware is never queried.** `support_data` comes from a RON file.

### 7.2 The support database — two files, the user file FIRST

`rog-aura/src/aura_detection.rs`:

```rust
pub const ASUS_LED_MODE_CONF: &str      = "/usr/share/asusd/aura_support.ron";
pub const ASUS_LED_MODE_USER_CONF: &str = "/etc/asusd/asusd_user_ledmodes.ron";

pub fn load_from_support_db() -> Option<Self> {
    let mut loaded = false;
    let mut data = LedSupportFile::default();
    // Load user configs first so they are first to be checked
    if let Ok(file) = std::fs::read_to_string(ASUS_LED_MODE_USER_CONF) {
        if file.is_empty() { warn!("{} is empty", ASUS_LED_MODE_USER_CONF); }
        else {
            if let Ok(mut tmp) = ron::from_str::<LedSupportFile>(&file) { data.0.append(&mut tmp.0); }
            info!("Loaded user-defined LED support data from {}", ASUS_LED_MODE_USER_CONF);
        }
    }
    if let Ok(file) = std::fs::read_to_string(ASUS_LED_MODE_CONF) { ... loaded = true; ... }
    data.0.sort_by(|a, b| a.device_name.cmp(&b.device_name));
    if loaded { return Some(data); }
    // fallback: include_str!("../data/aura_support.ron")
    ...
}
```

The matching:

```rust
/// The list is stored in ordered format, so the iterator must be reversed
/// to ensure we match to *whole names* first before doing a glob match
fn match_device(&self, device_name: &str, product_id: &str) -> LedSupportData {
    for config in self.0.iter().rev() {
        if device_name.contains(&config.device_name) {
            if !config.product_id.is_empty() {
                if config.product_id == product_id { return config.clone(); }
                else { continue; }
            }
            return config.clone();
        }
    }
    warn!("the aura_support.ron file has no entry for this model: {device_name}, {product_id}. Using a default");
    LedSupportData {
        device_name: device_name.to_owned(),
        product_id: product_id.to_owned(),
        layout_name: "Default".to_owned(),
        basic_modes: vec![AuraModeNum::Static],      // ← [Static], i.e. [0]
        basic_zones: vec![],
        advanced_type: AdvancedAuraType::None,
        power_zones: vec![PowerZones::Keyboard],
    }
}
```

`device_name` comes from DMI and **can be overridden** with the `BOARD_NAME`
environment variable:

```rust
let mut dmi = DMIID::new().unwrap_or_default();
if let Ok(board_name) = env::var("BOARD_NAME") { dmi.board_name = board_name; }
```

### 7.3 ⚠️ Proven on this machine: there is no GU606 entry

```
$ cat /sys/class/dmi/id/board_name
GU606AX

$ grep -c 'GU606' /usr/share/asusd/aura_support.ron
0
$ grep -c 'GU606' <upstream main rog-aura/data/aura_support.ron>   # 1225 lines
0
```

asusd's warning from the kernel log is present as a string in the installed binary
as well:

```
$ strings /usr/bin/asusd | grep ledmodes
... the aura_support.ron file has no entry for this model: ...
... /usr/share/asusd/aura_support.ron ... BOARD_NAME ... /etc/asusd/asusd_user_ledmodes.ron ...
```

→ **the `/etc/asusd/asusd_user_ledmodes.ron` path IS PRESENT in the installed 6.3.10
binary.**

### 7.4 ⚠️ CONTRADICTION — the "GONE NOW" claim in the user's document is wrong

`01-donanim-gercekleri.md`:

> `/etc/asusd/aura_19b6.ron` ← formerly named `asusd_user_ledmodes.ron`, **GONE NOW**

**These are two different files; one is not the other's new name:**

| file | what it is | who writes it |
|---|---|---|
| `/etc/asusd/aura_19b6.ron` | **state**: the selected mode, colours, brightness, power zones. The name comes from the `aura_<product_id>.ron` template. Type `AuraConfig`. | asusd writes it; if you edit it by hand it **gets overwritten** |
| `/etc/asusd/asusd_user_ledmodes.ron` | the **capability definition**. Type `LedSupportFile` (= the same schema as `aura_support.ron`). | asusd only **reads** it, never writes it |

Having edited `aura_19b6.ron` and watched asusd overwrite it, the user concluded
that "if the config is edited by hand asusd overwrites it". True — but they edited
**the wrong file**. The capability file is empty and asusd does not touch it.

### 7.5 The fix — a user entry for the GU606AX

The nearest neighbour is the **GU605C** entry in the upstream `aura_support.ron`
(raw):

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
```

The GU603H/GU603V/GU603Z/GU604V/GU605C/GU605M entries are **all identical**:
`layout_name: "ga401q"`, `basic_modes: [Static, Breathe, RainbowCycle,
RainbowWave, Pulse]`, `advanced_type: Zoned([SingleZone])`,
`power_zones: [Keyboard]`.

The file to try (`/etc/asusd/asusd_user_ledmodes.ron`) — **NOT TESTED, a proposal**:

```ron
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

Then `sudo systemctl restart asusd` and:

```bash
gdbus call --system --dest xyz.ljones.Asusd \
  --object-path /xyz/ljones/aura/19b6_2_4 \
  --method org.freedesktop.DBus.Properties.Get xyz.ljones.Aura SupportedBasicModes
# expected: (<[uint32 0, 1, 2, 3, 10]>,)   Static, Breathe, RainbowCycle, RainbowWave, Pulse
```

> Since `device_name` is matched with **`contains()`**, `"GU606"` is enough;
> `GU606AX` contains it. The outermost format of the file is `([ ... ])` —
> `LedSupportFile` is a newtype tuple struct (`LedSupportFile(Vec<LedSupportData>)`)
> and serializes as `([...])` in RON.
>
> Note: `basic_modes` must be **sorted** (by the `a as u8` value).
> Static=0, Breathe=1, RainbowCycle=2, RainbowWave=3, Pulse=10 → the order is right.

**Even so, writing to hidraw directly is the most robust route** — the protocol
below is complete.

### 7.6 Device type detection (`rog-aura/src/lib.rs`)

```rust
pub enum AuraDeviceType {
    LaptopKeyboard2021 = 0,     // ← this machine (19b6)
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
            "19b6" | "1a30" => Self::LaptopKeyboard2021,      // ← 0b05:19b6
            _ => Self::Unknown,
        }
    }
}
```

The `DeviceType = 0` seen on D-Bus confirms this.

### 7.7 The HID packet — built-in effects (`0x5d 0xb3`)

`rog-aura/src/lib.rs`: `pub const AURA_LAPTOP_LED_MSG_LEN: usize = 17;`

`rog-aura/src/builtin_modes.rs` — **raw documentation + code**:

```
/// Byte structure where colour is RGB, one byte per R, G, B:
/// | 0 | 1 | 2   | 3   | 4, 5, 6 | 7    | 8        | 9 | 10, 11, 12|
/// |---|---|-----|-----|---------|------|----------|---|-----------|
/// |5d |b3 |Zone |Mode |Colour 1 |Speed |Direction |00 |Colour 2   |
```

```rust
impl From<&AuraEffect> for [u8; AURA_LAPTOP_LED_MSG_LEN] {
    fn from(aura: &AuraEffect) -> Self {
        let mut msg = [0u8; AURA_LAPTOP_LED_MSG_LEN];
        msg[0]  = 0x5d;
        msg[1]  = 0xb3;
        msg[2]  = aura.zone as u8;
        msg[3]  = aura.mode as u8;
        msg[4]  = aura.colour1.r;
        msg[5]  = aura.colour1.g;
        msg[6]  = aura.colour1.b;
        msg[7]  = aura.speed as u8;
        msg[8]  = aura.direction as u8;
        msg[10] = aura.colour2.r;
        msg[11] = aura.colour2.g;
        msg[12] = aura.colour2.b;
        msg
    }
}
```

`rog-aura/src/usb.rs` — **the complete file**:

```rust
// Only these two packets must be 17 bytes
pub const AURA_LAPTOP_LED_APPLY: [u8; 17] = [
    0x5d, 0xb4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
pub const AURA_LAPTOP_LED_SET: [u8; 17] = [
    0x5d, 0xb5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
```

### 7.8 Enum values (raw)

```rust
pub enum AuraModeNum {
    Static = 0,  Breathe = 1,  RainbowCycle = 2,  RainbowWave = 3,
    Star = 4,    Rain = 5,     Highlight = 6,     Laser = 7,
    Ripple = 8,  /* no 9 */    Pulse = 10,        Comet = 11,   Flash = 12,
}
```

The name mapping (note `Star` → `"Stars"`):

```
Static "Static" | Breathe "Breathe" | RainbowCycle "RainbowCycle"
RainbowWave "RainbowWave" | Star "Stars" | Rain "Rain" | Highlight "Highlight"
Laser "Laser" | Ripple "Ripple" | Pulse "Pulse" | Comet "Comet" | Flash "Flash"
```

> CHANGELOG 6.0.11: "Strobe" was renamed to "RainbowCycle" and "Rainbow" to
> "RainbowWave". Older documents may still use the old names.

```rust
pub enum Speed { Low = 0xe1, Med = 0xeb, High = 0xf5 }
```

⚠️ **There are two different Speed encodings:**

```rust
impl From<Speed> for u8 {                 // ← THE ONE USED IN THE PACKET
    fn from(s: Speed) -> u8 {
        match s { Speed::Low => 0, Speed::Med => 1, Speed::High => 2 }
    }
}
```

But packet generation does `msg[7] = aura.speed as u8;` — that is the **enum
discriminant**, i.e. `0xe1 / 0xeb / 0xf5`. The unit test confirms it too (`0xeb`,
`0xe1`). `From<Speed> for u8` (0/1/2) is only for D-Bus/UI. **Do not mix them up.**

```rust
pub enum Direction { Right = 0, Left = 1, Up = 2, Down = 3 }

pub enum AuraZone {
    None = 0,      // the whole keyboard / no zones
    Key1 = 1,      // leftmost
    Key2 = 2,
    Key3 = 3,
    Key4 = 4,      // rightmost
    Logo = 5,      // the lid logo
    BarLeft = 6,   // lightbar left
    BarRight = 7,  // lightbar right
}

pub enum LedBrightness { Off = 0, Low = 1, Med = 2, High = 3 }
```

The default colour: `Colour { r: 166, g: 0, b: 0 }` (0xa6, ASUS red) — the
`aura_19b6.ron` on this machine says `r: 166` too.

### 7.9 Verified packet examples (from the asusctl unit tests, raw)

```rust
// Static, zone=None, colour1 = ff11dd, speed=Med(0xeb), direction=Right(0),
// colour2 = default (a6,00,00)
let check = [
    0x5d, 0xb3, 0x0, 0x0, 0xff, 0x11, 0xdd, 0xeb, 0x0, 0x0, 0xa6, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0,
];
```

The zone tests (the first 9 bytes are compared):

```
zone Key1     ff0000  speed Low(0xe1) dir Left(1) →  5d b3 01 00 ff 00 00 e1 01
zone Key2     ffff00                              →  5d b3 02 00 ff ff 00 e1 01
zone Key3     00ffff                              →  5d b3 03 00 00 ff ff e1 01
zone Key4     ff00ff                              →  5d b3 04 00 ff 00 ff e1 01
zone Logo     2cff00                              →  5d b3 05 00 2c ff 00 e1 01
zone BarLeft  ff0000                              →  5d b3 06 00 ff 00 00 e1 01
zone BarRight ff00cd                              →  5d b3 07 00 ff 00 cd e1 01
mode RainbowWave (=3), zone BarRight               →  5d b3 07 03 ff 00 cd e1 01
```

### 7.10 ⚠️ 64-BYTE PADDING — MANDATORY on newer Zephyrus models

`asusd/src/aura_laptop/mod.rs` (raw):

```rust
} else if let Some(hid_raw) = &self.hid {
    // Some keyboard controllers (e.g. G533QS firmware) silently drop
    // short HID writes and only honour packets matching the OUTPUT
    // report size declared in the HID descriptor (64 bytes for the
    // 0x5d report). Pad effect/SET/APPLY here so we keep working on
    // newer Strix/Zephyrus models without regressing older laptops.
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

**Three packets, in this order, each zero-padded to 64 bytes:**

```
1)  5d b3 <zone> <mode> <r1 g1 b1> <speed> <dir> 00 <r2 g2 b2> 00...00   (64 bytes)
2)  5d b5 00 00 ... 00                                                    (64 bytes)  SET
3)  5d b4 00 00 ... 00                                                    (64 bytes)  APPLY
```

> CHANGELOG 6.3.8: "Fix packet size for aura: thanks @sikuthenomad" — this is where
> the padding fix came from. **The fact that the user previously got effects working
> with their own program** supports either this padding (or 17 bytes being enough at
> the time); on the GU606AX, try **64 bytes** first.

### 7.11 The write layer — a raw `write()` to the `hidraw` file

`rog-platform/src/hid_raw.rs`:

```rust
pub fn new(id_product: &str) -> Result<Self> {
    // udev: subsystem=hidraw, parent usb/usb_device, idProduct match
    ...
    return Ok(Self {
        file: RefCell::new(OpenOptions::new().write(true).open(dev_node)?),
        devfs_path: dev_node.to_owned(),
        prod_id: this_id_product.to_string_lossy().into(),
        syspath: endpoint.syspath().into(),
        _device_bcd: usb_device.attribute_value("bcdDevice")...,
    });
}

/// Write an array of raw bytes to the device using the hidraw interface
pub fn write_bytes(&self, message: &[u8]) -> Result<()> {
    if let Ok(mut file) = self.file.try_borrow_mut() {
        file.write_all(message)...;
    }
    Ok(())
}

/// This method was added for certain devices like AniMe to prevent them
/// waking the laptop
pub fn set_wakeup_disabled(&self) -> Result<()> {
    let mut dev = Device::from_syspath(&self.syspath)?;
    Ok(dev.set_attribute_value("power/wakeup", "disabled")?)
}
```

**No `ioctl`, no `hidapi` — a plain `write()`.** The first byte (`0x5d`) goes out as
the HID Report ID. On this machine it is `/dev/hidraw3`, permissions
`root:root 0600` → the daemon must be root, or a udev rule is needed.

There may be several hidraw nodes for `0b05:19b6`; asusd writes to the **first one
it finds** by `idProduct` match. CHANGELOG v6.1.17: "a single HID device is now
shared across operations". In addition, `strings /usr/bin/asusd` contains "Skipping
duplicate hidraw for USB parent already processed" — meaning that if there are
several nodes, the first is picked and the rest are skipped. **Find out by
experiment which node works** (the number and order of nodes can change from boot
to boot).

### 7.12 The power zones packet (`0x5d 0xbd`)

`asusd/src/aura_laptop/mod.rs`:

```rust
let bytes = config.enabled.to_bytes(config.led_type);
let msg = [ 0x5d, 0xbd, 0x01, bytes[0], bytes[1], bytes[2], bytes[3] ];
hid_raw.write_bytes(&msg)?;
```

A separate one for the Ally: `[0x5d, 0xd1, 0x09, 0x01, <byte>, 0x0, 0x0]`.

`rog-aura/src/keyboard/power.rs` — **the bitmap (raw documentation)**:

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

The bit arithmetic (raw):

```rust
pub fn new_to_byte(&self) -> u32 {
    match self.zone {
        PowerZones::Logo => {
            self.boot as u32 | ((self.awake as u32) << 2)
                | ((self.sleep as u32) << 4) | ((self.shutdown as u32) << 6)
        }
        PowerZones::Ally => {
            (self.boot as u32) | ((self.awake as u32) << 1)
                | ((self.sleep as u32) << 2) | ((self.shutdown as u32) << 3)
        }
        PowerZones::Keyboard => {
            ((self.boot as u32) << 1) | ((self.awake as u32) << 3)
                | ((self.sleep as u32) << 5) | ((self.shutdown as u32) << 7)
        }
        PowerZones::Lightbar => {
            ((self.boot as u32) << (7 + 2)) | ((self.awake as u32) << (7 + 3))
                | ((self.sleep as u32) << (7 + 4)) | ((self.shutdown as u32) << (7 + 5))
        }
        PowerZones::Lid => {
            ((self.boot as u32) << (15 + 1)) | ((self.awake as u32) << (15 + 2))
                | ((self.sleep as u32) << (15 + 3)) | ((self.shutdown as u32) << (15 + 4))
        }
        PowerZones::RearGlow => {
            ((self.boot as u32) << (23 + 1)) | ((self.awake as u32) << (23 + 2))
                | ((self.sleep as u32) << (23 + 3)) | ((self.shutdown as u32) << (23 + 4))
        }
        PowerZones::None | PowerZones::KeyboardAndLightbar => 0,
    }
}

fn new_to_bytes(&self) -> Vec<u8> {
    let mut a: u32 = 0;
    for state in self.states.iter() { a |= state.new_to_byte(); }
    vec![ (a & 0xff) as u8, ((a & 0xff00) >> 8) as u8,
          ((a & 0xff0000) >> 16) as u8, ((a & 0xff000000) >> 24) as u8 ]
}
```

This machine has only `PowerZones::Keyboard` (`SupportedPowerZones = [1]`). With
everything on (`boot=awake=sleep=shutdown=true`):
`(1<<1)|(1<<3)|(1<<5)|(1<<7) = 0xAA` → the packet is `5d bd 01 aa 00 00 00`.

The `PowerZones` enum:

```rust
pub enum PowerZones {
    Logo = 0, Keyboard = 1, Lightbar = 2, Lid = 3,
    RearGlow = 4, KeyboardAndLightbar = 5, Ally = 6, None = 255,
}
```

### 7.13 Per-key / zoned direct addressing (`0x5d 0xbc`)

`rog-aura/src/keyboard/advanced.rs` (raw):

```rust
/// Set up a series of per-key packets. This includes setting all the
/// required starting bytes per packet, but does not set any colours.
pub fn new_per_key() -> Self {
    let mut set = vec![vec![0u8; 64]; 11];       // ← 11 packets × 64 bytes
    for (count, row) in set.iter_mut().enumerate() {
        row[0] = 0x5d;                  // Report ID
        row[1] = 0xbc;                  // Mode = custom??, 0xb3 is builtin
        row[2] = 0x00;
        row[3] = 0x01;                  // ??
        row[4] = 0x01;                  // ??, 4,5,6 are normally RGB for builtin mode colours
        row[5] = 0x01;                  // ??
        row[6] = (count as u8) << 4;    // Key group
        if count == 10 { row[7] = 0x08; }   // 0b00001000
        else           { row[7] = 0x10; }   // 0b00010000 addressing? flips for group a0
        row[8] = 0x00;
    }
    Self { usb_packets: set, zoned: false }
}

/// Wireshark captures show:
/// ```ignore
/// 5d,bc,01,01,00,00,00,00,00,ff,00,00, RED, single zone
/// 5d,bc,01,01,04,00,00,00,00,ff,00,00, RED, multizone
/// ```
pub fn new_zoned(multizoned: bool) -> Self {
    let mut pkt = vec![0u8; 64];
    pkt[0] = 0x5d;
    pkt[1] = 0xbc;
    pkt[2] = 0x01;
    pkt[3] = 0x01;
    if !multizoned { pkt[4] = 0x00; } else { pkt[4] = 0x04; }
    Self { usb_packets: vec![pkt], zoned: true }
}

/// Initialise and clear the keyboard for custom effects, this must be done
/// for every time mode switches from builtin to custom
pub const fn get_init_msg() -> [u8; 64] {
    let mut init = [0u8; 64];
    init[0] = 0x5d;
    init[1] = 0xbc;
    init
}
```

The write flow (`asusd/src/aura_laptop/mod.rs::write_effect_block`):

```rust
let pkt_type = effect[0][1];
const PER_KEY_TYPE: u8 = 0xbc;
if pkt_type != PER_KEY_TYPE {
    config.per_key_mode_active = false;
    hid_raw.write_bytes(&effect[0])?;
    hid_raw.write_bytes(&AURA_LAPTOP_LED_SET)?;
    // hid_raw.write_bytes(&LED_APPLY)?;         ← APPLY is commented out
} else {
    if !config.per_key_mode_active {
        let init = LedUsbPackets::get_init_msg();
        hid_raw.write_bytes(&init)?;
        config.per_key_mode_active = true;
    }
    for row in effect.iter() { hid_raw.write_bytes(row)?; }
}
```

> **Important:** on every transition from the built-in mode (`0xb3`) to the custom
> mode (`0xbc`), `get_init_msg()` (`5d bc 00...`) must be sent once.

`AdvancedAuraType`:

```rust
pub enum AdvancedAuraType {
    None,                   // the effect is applied to the whole keyboard as basic-static
    Zoned(Vec<LedCode>),
    PerKey,
}
```

The GU605C family is `Zoned([SingleZone])` — that is, not per-key but a **single
zone**. Probably the same for the GU606AX (**INFERENCE**).

The `LedCode` names (from the installed binary, full list):

```
VolUp VolDown MicMute RogApp RogFan Esc F1..F12 Del Tilde N1..N0 Hyphen Equals
Backspace Backspace3_1 Backspace3_2 Backspace3_3 Tab Q W E R T Y U I O P
BackSlash A S D F G H J K L SemiColon Quote Return Return3_1 Return3_2 Return3_3
LShift LShift3_1 LShift3_2 LShift3_3 Z X V N M Comma Period
NumPadDel NumPadPlus NumPadEnter NumPadPause NumPadPrtSc NumPadHome NumLock
Rshift Rshift3_1 Rshift3_2 Rshift3_3 End LCtrl LFn
Spacebar5_1 Spacebar5_2 Spacebar5_3 Spacebar5_4 Spacebar5_5
Pause PrtSc RCtrl Up Right RFn MediaPlay MediaStop MediaNext MediaPrev
Lid LogoLid LeftLightbar RightLightbar RightCorner RightBottom
LeftBottom LeftCorner
SingleZone ZonedKbLeft ZonedKbLeftMid ZonedKbRightMid ZonedKbRight Spacing
```

The layout names (from the installed binary): `GA401I GA401Q GA402R GA402X GA402N
GU604V G635L G835L Arion` plus `GA403_2024 GA403_2025 GA605_2024 GA605_2025
GU605_2024 GU605_2025 G614_2025`.

> There is a layout called `GU605_2025` — that is the **first one to try** for the
> GU606AX (2026).

### 7.14 Brightness — sysfs, not hidraw

```rust
pub async fn set_brightness(&self, value: u8) -> Result<(), RogError> {
    if let Some(backlight) = &self.backlight {
        backlight.lock().await.set_brightness(value)?;
        return Ok(());
    }
    Err(RogError::MissingFunction("No LED backlight control available".to_string()))
}
```

`rog-platform/src/keyboard_led.rs` → the `asus::kbd_backlight` LED class
(`/sys/class/leds/asus::kbd_backlight/brightness`, 0-3).

### 7.15 Sources (section 7)

- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/usb.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/builtin_modes.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/aura_detection.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/lib.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/keyboard/advanced.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/src/keyboard/power.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/data/aura_support.ron
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/aura_laptop/mod.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/aura_laptop/trait_impls.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/src/hid_raw.rs
- Local: `/usr/share/asusd/aura_support.ron`, `strings /usr/bin/asusd`, `/etc/asusd/aura_19b6.ron`

---

## 8. EPP chaining (`PlatformProfileLinkedEpp`) and profile bugs

### 8.1 The code — where and how

`asusd/src/ctrl_platform.rs` (6.3.10 and main, identical):

```rust
fn check_and_set_epp(&self, enegy_pref: CPUEPP, change_epp: bool) {
    if !change_epp {
        info!("ThrottlePolicy unlinked from EPP");
        return;
    }
    info!("ThrottlePolicy setting EPP");
    if let Some(cpu) = self.cpu_control.as_ref() {
        if let Ok(epp) = cpu.get_available_epp() {
            debug!("Available EPP: {epp:?}");
            if epp.contains(&enegy_pref) {
                debug!("Setting {enegy_pref:?}");
                cpu.set_epp(enegy_pref).ok();
            } else if let Ok(gov) = cpu.get_governor() {
                if gov != CPUGovernor::Powersave {
                    warn!("powersave governor is not is use, trying to set.");
                    cpu.set_governor(CPUGovernor::Powersave)...;
                    if epp.contains(&enegy_pref) { cpu.set_epp(enegy_pref)...; }
                }
            }
        }
    }
}

async fn get_config_epp_for_throttle(&self, throttle: PlatformProfile) -> CPUEPP {
    match throttle {
        PlatformProfile::Balanced    => self.config.lock().await.profile_balanced_epp,
        PlatformProfile::Performance => self.config.lock().await.profile_performance_epp,
        PlatformProfile::Quiet       => self.config.lock().await.profile_quiet_epp,
        PlatformProfile::LowPower    => self.config.lock().await.profile_quiet_epp,   // ← same as Quiet
        PlatformProfile::Custom      => self.config.lock().await.profile_custom_epp,
    }
}
```

**The order differs between two separate code paths:**

| code path | order |
|---|---|
| `update_policy_ac_or_bat()` (AC/battery transition) | **PROFILE first, EPP second** — `debug!("Setting {throttle:?} before EPP")`, then `set_platform_profile()`, then `check_and_set_epp()` |
| `set_platform_profile()` (D-Bus property) | **EPP first, profile second** |
| `next_platform_profile()` (Fn key) | **EPP first, profile second** |

The `Setting Quiet before EPP` → `ThrottlePolicy setting EPP` the user saw in the
log is the **AC/battery transition path**. If the profile write blows up (`quiet` is
absent from the aggregate node → `ENOTSUP`) the function **returns early** and the
EPP line is never reached. Verified in the source (6.3.10, lines 362-368):

```rust
debug!("Setting {throttle:?} before EPP");
if let Err(err) = self.platform.set_platform_profile(throttle.into()) {
    ...
}
self.check_and_set_epp(epp, change_epp);
```

### 8.2 The normalization added in `main` (6.3.11)

```rust
async fn select_power_profile_for_source(&self, power_plugged: bool) -> PlatformProfile {
    let configured = if power_plugged {
        self.config.lock().await.platform_profile_on_ac
    } else {
        self.config.lock().await.platform_profile_on_battery
    };
    // Older configs may still contain Quiet on devices that only support LowPower.
    // Normalize at apply-time so AC/BAT transitions still work correctly.
    if configured == PlatformProfile::Quiet {
        if let Ok(choices) = self.platform.get_platform_profile_choices() {
            if !choices.contains(&PlatformProfile::Quiet)
                && choices.contains(&PlatformProfile::LowPower)
            {
                ... cfg.platform_profile_on_battery = PlatformProfile::LowPower;
                cfg.write();
                warn!("Configured profile Quiet is unavailable, falling back to LowPower for {}", ...);
            }
        }
    }
    ...
}
```

⚠️ **This fix DOES NOT HELP on this machine.** The aggregate node's choices are
`[Balanced, Performance]` — neither `Quiet` nor `LowPower` is present. The fallback
condition (`choices.contains(&LowPower)`) is not satisfied. `asusd.ron` says
`platform_profile_on_battery: Quiet` and it **can never be applied**.

PR #133 ("Fix: bidirectional Quiet<->LowPower fallback in platform_profile
setters", 2026-06-22, **open**) tries to widen this — but it still depends on the
choices list.

### 8.3 ⚠️ The ppd conflict — open upstream, and **there is not even a warning**

**Issue #205** (2026-07-26, open):

> "asusd: no warning when power-profiles-daemon is running — PPD contention
> silently resets EPP to amd_pstate default (was: profile_balanced_epp ignored)"

The gist: when asusd switches to Balanced it writes `balance_performance` instead of
`profile_balanced_epp`. The log says "Setting BalancePower" while
`balance_performance` goes to sysfs — **intent and outcome diverge**. The reporter's
workaround:

> "Restart asusd while the profile already matches the configured one, so no
> transition is required."

**PR #217** ("feat(asusd): add PPD conflict detection warning", 2026-07-27, open)
only adds a **warning**; it does not resolve the conflict.

The table in the user's `01-donanim-gercekleri.md` is the **Intel side of the same
phenomenon**:

| state | resulting `epp` |
|---|---|
| asusd stopped | `power` ✔ |
| asusd running, `platform_profile_linked_epp: true` | `performance` ✘ overwritten |
| asusd running, `platform_profile_linked_epp: false` | `power` ✔ holds |

The local `asusd.ron` is currently set correctly:

```ron
platform_profile_linked_epp: false,
change_platform_profile_on_battery: false,
change_platform_profile_on_ac: false,
```

D-Bus confirmation: `PlatformProfileLinkedEpp = false`.

> **This setting is NOT the upstream default** (the default is `true`). It comes
> back on a fresh install or if the config is reset. The user's observation that
> "in the 2026-07-31 backup it was `linked_epp: true`" confirms this.

### 8.4 Known bugs — summary table

| # | Problem | Upstream issue | Status | On this machine | Workaround |
|---|---|---|---|---|---|
| a | **the quiet profile is absent from the ACPI aggregate node** | No direct issue; #133 and the `select_power_profile_for_source` normalization are related | Unresolved (asusd is still hardwired to `/sys/firmware/acpi`) | ✔ Applies. The aggregate node is `custom`, choices are `[balanced, performance]`. The second provider: **SoC Power Slider** | Write to the driver node: `/sys/class/platform-profile/*/profile` (name=`asus-wmi`). asusd **never** does this. |
| b | **PlatformProfileLinkedEpp takes EPP back** | #205 (open), PR #217 (open, warning only) | Unresolved | ✔ Applies. Silenced with `linked_epp: false` | `platform_profile_linked_epp: false` + write EPP yourself. On the AC/battery path, if the profile write blows up, EPP is never applied. |
| c | **Aura effects NotSupported / SupportedBasicModes=[0]** | Model-addition issues (#169, #130, #92 etc.); **none** for the GU606 | Fixed per model | ✔ Applies. `aura_support.ron` has no GU606 → the default `[Static]` | (1) Create `/etc/asusd/asusd_user_ledmodes.ron` (section 7.5), (2) **or** write to hidraw directly (sections 7.7-7.13) |
| d | **asus_armoury attributes are ENODEV** | Kernel side: the missing DMI table entry. asusd side: #149/#150, #132 | Kernel: the model needs adding. asusd: open | ✔ Applies. `No matching power limits found for this system`. There is no `ppt_enabled` either | Add a GU606AX entry to the kernel `asus-armoury.h` (using the GU605CX template). On the asusd side there is also the `Tuning.enabled` gate. |
| e | If one attribute is rejected they all go down (`break`) | #132 | Open, 6.3.8+ | Likely (six attributes are ENODEV) | Use `continue` in your own code |
| f | PPT writes are silently dropped without `ppt_enabled` | #149 / PR #150 | Open | ✔ no `ppt_enabled` | — |
| g | Quiet fan curves revert to `enabled:false` | #196 | Open | Partly (there is no quiet curve at all) | Read `pwmX_enable` back |
| h | Fan curves are not in sync with the profile at boot | #136 | Open | Not measured | — |
| i | Fan curves are not reapplied after an AC event | #162 | Open | Not measured | Rewrite the curve on the AC/DC signal |
| j | rog-control-center lost GPU control | #129 | Open | Relevant (two daemons) | Use supergfxctl directly |
| k | asusd-user crashes on an Aura D-Bus path mismatch | #232 | Open | asusd-user is not used on this machine | — |
| l | asusd overloads logind | #235; PR #242 (logind polling → signal) | Open | Not measured | Listen to logind **by signal**, do not poll |

### 8.5 Sources (section 8)

- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/6.3.10/asusd/src/ctrl_platform.rs
- https://github.com/OpenGamingCollective/asusctl/issues/205
- https://github.com/OpenGamingCollective/asusctl/pull/217
- https://github.com/OpenGamingCollective/asusctl/pull/133
- https://github.com/OpenGamingCollective/asusctl/issues/232
- https://github.com/OpenGamingCollective/asusctl/issues/235
- https://github.com/OpenGamingCollective/asusctl/pull/242
- Local: `/etc/asusd/asusd.ron`

---

## 9. Repository / packaging status

### 9.1 The migration

The GitLab `README.md` (raw quote):

> # OGC Migration
>
> This project has been migrated to the [OGC](https://github.com/opengamingcollective)
> on [GitHub](https://github.com/opengamingcollective/asusctl) and future
> development will happen there.

The last GitLab commits:

```
2026-06-02  321b1114  Chore: note about project migration
2026-06-02  47bf9b13  Release: 6.3.8
2026-06-02  4f9ed4c1  Chore: update aura_support.ron
```

The last GitHub commits:

```
2026-07-31  e36a23f1  fix(rog-control-center): resolve legacy types and broken imports in mocking module
2026-07-31  5698334c  refactor: Remove rust-cache from release.yml and .spec check from cargo-husky
2026-07-29  4d8a45b3  Release: 6.3.11
```

**`asus-linux.org` still points at GitLab and does not mention the migration.**
The copyright line says "© 2020-2026 asus-linux.org". The site is out of date — do
not use it as a source.

Mirrors: `github.com/flukejones/asusctl` (Luke Jones's personal mirror, `main` has
the same content), `github.com/OpenGamingCollective/asusctl` (canonical),
`github.com/OpenGamingCollective/asusctl-personal`, and various forks
(NeroReflex, MattJones0, eagleusb, atopx — all stale).

### 9.2 Tags (GitHub)

```
6.3.11  6.3.10  6.3.9  6.3.8  6.3.7  6.3.6  6.3.5  6.3.4  6.3.3  6.3.2  6.3.1
6.3.0   6.2.0   6.1.22 6.1.21 6.1.20 6.1.18 6.1.17 6.1.16 6.1.15 6.1.14 6.1.13
6.1.12  6.1.11  6.1.10 6.1.9  6.1.8  6.1.7  ...   (v1.0.0 / v1.0.1 unrelated)
```

### 9.3 Packages

| package | AUR | CachyOS | installed |
|---|---|---|---|
| `asusctl` | 6.3.8-1, **flagged out-of-date (2026-07-19)**, last change 2026-06-06, `URL: https://asus-linux.org` | **6.3.10-1** | **6.3.10-1** (cachyos) |
| `rog-control-center` | 6.3.8-1, out-of-date | 6.3.10-1 | — |
| `supergfxctl` | 5.2.7-2, **not** flagged out-of-date, last change **2025-06-18**, `URL: https://gitlab.com/asus-linux/supergfxctl` | 5.2.7-2 | **5.2.7-2** (cachyos) |

**None of them are in the official Arch repositories** (an `archlinux.org/packages`
query returns nothing).

> The AUR packages still list `asus-linux.org` as the URL and may be pulling from
> GitLab. CachyOS has updated to 6.3.10. Both are behind 6.3.11.

### 9.4 Contribution policy (relevant to you)

The README:

> - X11 explicitly unsupported
> - Arch Linux is the "main supported OS"
> - "The project welcomes AI-generated contributions provided they receive human
>   review and testing before merging"

So submitting an `aura_support.ron` entry and a kernel `asus-armoury.h` entry for
the GU606AX would be received reasonably.

### 9.5 Sources (section 9)

- https://gitlab.com/asus-linux/asusctl/-/raw/main/README.md  (the OGC Migration note)
- https://gitlab.com/api/v4/projects/asus-linux%2Fasusctl/repository/commits
- https://api.github.com/repositories/359649764/commits  (asusctl, 2026-07-31)
- https://api.github.com/repositories/359649764/tags
- https://aur.archlinux.org/rpc/v5/info?arg[]=asusctl&arg[]=supergfxctl&arg[]=rog-control-center
- https://archlinux.org/packages/search/json/?q=asusctl  (empty)
- https://asus-linux.org/  (out of date)
- Local: `pacman -Si asusctl`, `pacman -Q asusctl supergfxctl`

---

## 10. Concrete conclusions for your application

### 10.1 Architecture

1. **Your own code has to replace `rog-platform`, but copy its design.**
   In particular: `find_fan_curve_node()` (finding by name), `HidRaw::new()` (udev +
   idProduct), `first_existing()` (firmware-attributes → asus-nb-wmi fallback).
   You cannot get it from crates.io (section 1.3); either put the MPL files under
   `src/vendor/` or read the protocol out of this document and write it yourself.

2. **Hardcoding `pp_path` is asusctl's biggest design mistake.**
   Search for `asus-wmi` among `/sys/class/platform-profile/*/name`. Read the
   aggregate node only for **observation** ("what is ppd doing"). This single change
   unlocks the `quiet` profile, the `quiet` fan curve and `profile_quiet_epp` all at
   once.

3. **Model the reality of two providers.** This machine has `asus-wmi` **and**
   `SoC Power Slider`. Your application should show both and know that the aggregate
   node saying `custom` means "they diverge". G-Helper has no such concept — it is
   Linux-specific.

4. **Pick a third route for the GPU mode.** supergfxd's `WaitLogout +
   StopDisplayManager` model is aggressive, asusd's "apply at shutdown" model is
   delayed. A reasonable suggestion: offer the user a choice —
   *(a)* use supergfxd without closing the session via `always_reboot: true`
   (the tip in section 5.7), *(b)* write to dgpu_disable directly and do the
   `rescan`/`unbind+remove` yourself. Both **have to be measured**.

5. **The fan curve + PPT must be applied together, in this order.** Writing the fan
   curve resets the EC fan mode and drops PPT (`reapply_ppt`).

6. **Listen to logind by signal, do not poll.** PR #242 fixes exactly this upstream
   (#235 "asusd seems to be overloading logind").

7. **Every attribute must be registered independently** (`continue`, not `break`) —
   six attributes return ENODEV on this machine.

### 10.2 Effects on the phase plan

| phase | change |
|---|---|
| **Phase 1 (reads/telemetry)** | Unchanged — asusd already provides zero telemetry. hwmon + RAPL + `nvml-wrapper` (asusctl uses it too: `nvml-wrapper = "^0.12.1"`, `get_gpu_temp()`/`get_gpu_usage_pct()`). |
| **Phase 2 (profile)** | **The big win arrives early.** Unlocking `quiet` by writing to the driver node is something asusd cannot do. That alone justifies the application. |
| **Phase 3 (fan curve)** | Read the `quiet` factory curve by switching into it on the driver node (the thing asusd does not read). The `floor` lattice + raw pwm as the canonical state. Read `pwmX_enable` back. |
| **Phase 4 (Aura)** | **Do the cheap experiment first:** `asusd_user_ledmodes.ron` (5 minutes). If it works you can postpone hidraw. If it does not, the protocol is ready in section 7. |
| **Phase 5 (PPT)** | **Take it out of the phase order or push it to the end.** It needs a kernel patch. The alternative: Intel RAPL (`intel-rapl` powercap) — absent from asusctl, so it becomes your differentiator. |
| **Phase N (GPU)** | Taking over from supergfxd is **more valuable than expected**: upstream is unmaintained (2025-11) and tied to the deprecated sysfs path. But do not rush — the current setup works. |

### 10.3 Three measurements you can run right away

```bash
# 1) Enable the Aura capability (5 minutes, reversible)
sudo tee /etc/asusd/asusd_user_ledmodes.ron >/dev/null <<'EOF'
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
EOF
sudo systemctl restart asusd
gdbus call --system --dest xyz.ljones.Asusd --object-path /xyz/ljones/aura/19b6_2_4 \
  --method org.freedesktop.DBus.Properties.Get xyz.ljones.Aura SupportedBasicModes
asusctl aura effect breathe --colour ff0000 --colour2 0000ff --speed high

# 2) Write quiet to the driver node (what asusd cannot do)
sudo systemctl stop asusd power-profiles-daemon
for d in /sys/class/platform-profile/platform-profile-*; do
  [ "$(cat $d/name)" = "asus-wmi" ] && echo quiet | sudo tee $d/profile
done
cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy   # expecting 2

# 3) Run supergfxd without closing the session (test)
sudo sed -i 's/"always_reboot": false/"always_reboot": true/' /etc/supergfxd.conf
sudo systemctl restart supergfxd
supergfxctl -m Integrated     # should return "Reboot", the session must not close
supergfxctl -P                # the pending action
```

---

## 11. Open questions / not measured

1. Which profile does **`fan_curve_get_factory_default (0x00110032) failed: -19`**
   blow up for? Balanced and Performance were read, Quiet was not (but the reason
   for that is choices). Is this -19 a third thing? **Not measured.**
2. Do the effects actually work with `asusd_user_ledmodes.ron`? Is `layout_name`
   `ga401q` or `GU605_2025`? **Not tried.**
3. What are the correct PPT min/max values for the GU606AX? Whether the GU605CX's
   (45-85 / 56-110 on AC) fit Panther Lake is unknown. Intel PL1/PL2 can be read
   from RAPL — a comparison should be made.
4. Does `always_reboot: true` really stop supergfxd from closing the session?
   **Not tried.**
5. Is **emptying** `/etc/modprobe.d/supergfxd.conf` in `AsusMuxDgpu` mode the cause
   of the MUX blackout? (`nvidia-drm modeset=1` disappears.) **Not tested — a strong
   candidate.**
6. Do asusd's queued GPU value and supergfxd's boot check actually conflict in
   practice? **Not triggered.**
7. Is the 64-byte padding required on the GU606AX's ITE 8910, or would 17 bytes do
   as well? **Not measured.**
8. How many hidraw nodes does `0b05:19b6` have and which one accepts writes? The
   user's note says `/dev/hidraw3`, but the numbering can change from boot to boot;
   it has to be found by `idProduct`. **Persistence not measured.**

