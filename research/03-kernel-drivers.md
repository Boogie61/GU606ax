# Kernel side — asus-wmi, asus-armoury, platform_profile, fan curve, sysfs monitoring

**Research date:** 2026-07-31
**Verification base:** the actual source code of the Linux **v7.1** tag (downloaded, read
line by line) + live measurement on this machine + mainline commit history + the lore/marc
patch archive.
**Machine:** ASUS ROG Zephyrus G16 **GU606AX**, board_name=`GU606AX`, BIOS `GU606AX.304`
(05/29/2026), kernel `7.1.5-1-cachyos`.

> This document is an **archive.** Raw code fragments, full tables and ID lists were
> included without abridgement. Every section ends with its source URLs.

---

## Summary

**The five most important findings:**

1. **The reason Quiet drops out of the aggregate node was verified one-to-one from the
   code** — and the kernel **already has a ready-made fix for it that asus-wmi does not
   use.** The `hidden_choices` mechanism (commit `778b94d7ac17`, 6.15) was written for
   exactly the "one driver says low-power, the other says quiet, and both drop out"
   situation. `amd-pmf` uses it, `asus-wmi` does not. **A ~10-line upstream patch would
   fix the problem at its source.** → §1.5

2. **The semantics of `pwmN_enable` are written BACKWARDS in the existing documents.**
   Kernel code and the hwmon ABI standard say: **1 = custom curve ON (manual), 2 = OFF
   (firmware), 3 = re-read the factory default + turn off.** On this machine right now
   `pwm1_enable=2` `pwm2_enable=2` → meaning **the custom curve is currently NOT in
   effect**, the firmware's own curve is running. → §4.2

3. **The fan-curve lattice rule is backwards too.** The `floor(percent × 255 / 100)` rule
   in the documents is the **read** lattice; it is NOT stable on the write path. **95 of**
   the 101 percent values drift downward on a round-trip through that lattice. The stable
   lattice is **`ceil(percent × 255 / 100)`** = floor + 1 (101/101 stable). → §4.3

4. **The cause of the `ppt_pl1_spl` ENODEV was verified and is exactly fixable:**
   `asus-armoury`'s `power_limits[]` DMI table has 71 entries, and **`GU606` is not among
   them** (still absent in 7.2-rc5). Live evidence: `dmesg` → `asus_armoury: No matching
   power limits found for this system`. The firmware is ready, the driver whitelist is
   missing. → §3.2, §3.4

5. **The right way to watch profile changes is to watch
   `/sys/firmware/acpi/platform_profile` with `poll(POLLPRI)`** — its value is useless (it
   says `custom`) but **it is woken on all four of the four write paths.** The class node's
   own `profile` attribute **is not woken when it is written to itself** (an asymmetry in
   the kernel). → §5.3

**Other important findings:**

- `throttle_thermal_policy` is **writable** (`DEVICE_ATTR_RW`) but is now gated behind
  `CONFIG_ASUS_WMI_DEPRECATED_ATTRS`; 17 attributes in the ASUS ABI document are stamped
  "DEPRECATED, WILL BE REMOVED SOON" and the kernel prints a warning at boot. → §2.2
- **Every profile change silently turns the custom fan curve off**
  (`throttle_thermal_policy_write()` → `custom_fan_curves[*].enabled = false`). → §2.5
- **The fan-curve read-back comes from the driver's RAM cache, not from the firmware** —
  so the "read back and verify" rule **verifies nothing at all** for fan curves. → §4.4
- **There really is NO arbitrary WMI call from userspace** — the user's measurement was
  confirmed. The WMI bus only exposes metadata in sysfs; there is no `miscdevice`/ioctl on
  ASUS like the one in `dell-smbios-wmi`. → §6
- **Regression risk arriving in 7.2:** `charge_control_end_threshold` will be **forcibly
  written to 100** at boot (commit `78bf392ba77d`, 2026-07-10). It is not like that in
  7.1. → §7.2
- The WMI core moved from `drivers/platform/x86/wmi.c` to **`drivers/platform/wmi/`**
  (core.c + marshalling.c + string.c). → §7.4
- Pending on lore: the **Whisper Mode** WMI IDs (`0x0012007A`, `0x00090022`,
  `0x00090023`) — searchable in the user's DSDT dump. → §7.3

---

## 0. Method — how the claims in this document were verified

The source code was not guessed at, it was **downloaded and read**:

```
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/acpi/platform_profile.c        (717 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c        (5406 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.c    (1167 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.h    (2280 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-nb-wmi.c     ( 719 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/core.c            (1605 lines)
https://raw.githubusercontent.com/torvalds/linux/v7.1/fs/kernfs/file.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/int340x_thermal/processor_thermal_soc_slider.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/amd/pmf/sps.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/include/linux/platform_data/x86/asus-wmi.h
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-platform-asus-wmi
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-hwmon
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/userspace-api/sysfs-platform_profile.rst
```

> **Note:** `git.kernel.org` and `lore.kernel.org` are currently behind the Anubis bot
> protection (HTTP 403 / "Making sure you're not a bot"). `raw.githubusercontent.com`
> (the torvalds/linux mirror), the GitHub commit API and `marc.info` do work; this
> document used those.

**No local source:** the `linux-cachyos-headers` package installs only the header tree;
there are **0 `.c` files** in `/usr/src/linux-cachyos`. Anyone who wants to read the
source has to download it as above.

**Live verification base (2026-07-31, this machine):**

```
$ cat /sys/class/dmi/id/board_name          → GU606AX
$ cat /sys/class/dmi/id/product_name        → ROG Zephyrus G16 GU606AX
$ cat /sys/class/dmi/id/bios_version        → GU606AX.304

$ journalctl -k -b | grep -iE "asus|armoury"
DMI: ASUS ROG Zephyrus G16 GU606AX/GU606AX, BIOS GU606AX.304 05/29/2026
asus_armoury: No matching power limits found for this system
asus_wmi: Initialization: 0x1
asus_wmi: SFUN value: 0x21
asus-nb-wmi asus-nb-wmi: Detected ATK, not ASUSWMI, use DSTS
asus-nb-wmi asus-nb-wmi: Using throttle_thermal_policy for platform_profile support
input: Asus WMI hotkeys as /devices/platform/asus-nb-wmi/input/input29
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
asus_wmi: Accessing attributes through /sys/bus/platform/asus_wmi is deprecated and
          will be removed in a future release. Please switch over to
          /sys/class/firmware_attributes.
asus 0003:0B05:19B6.0001: input,hiddev97,hidraw3: USB HID v1.10 Keyboard
          [ITE Tech. Inc. ITE Device(8910)] on usb-0000:00:14.0-4/input0
```

**Kernel configuration (`/proc/config.gz`):**

```
CONFIG_ACPI_PLATFORM_PROFILE=y
CONFIG_ASUS_WMI=m
CONFIG_ASUS_NB_WMI=m
CONFIG_ASUS_ARMOURY=m
CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y      ← throttle_thermal_policy exists because of this
CONFIG_SENSORS_ASUS_WMI=m
CONFIG_SENSORS_ASUS_EC=m
CONFIG_HID_ASUS=m
CONFIG_SURFACE_PLATFORM_PROFILE=m
CONFIG_INSPUR_PLATFORM_PROFILE=m
```

**Loaded modules:**

```
asus_wmi              118784  3 asus_armoury,asus_nb_wmi,hid_asus
asus_armoury          114688  0
asus_nb_wmi            32768  0
firmware_attributes_class 12288 1 asus_armoury
wmi                    45056  5 video,nvidia_wmi_ec_backlight,asus_armoury,asus_wmi,wmi_bmof
wmi_bmof               12288  0
processor_thermal_soc_slider  16384  1 processor_thermal_device
processor_thermal_device      24576  1 processor_thermal_device_pci
```

**Sources §0**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Makefile (the v7.1 tag exists; `master` = 7.2-rc5)
- https://marc.info/?l=linux-kernel&m=178490620407110&w=2 (Greg KH, "Linux 7.1.5", 2026-07-24)

---

## 1. The `platform_profile` subsystem — the class API and the intersection

### 1.1 History — which commit did what

The **full commit history** of `drivers/acpi/platform_profile.c` (GitHub API, `sha=v7.1`,
newest to oldest):

| commit | date | title |
|---|---|---|
| `32a92f8c8932` | 2026-02-22 | Convert more 'alloc_obj' cases to default GFP_KERNEL arguments |
| `69050f8d6d07` | 2026-02-21 | treewide: Replace kmalloc with kmalloc_obj for non-scalar types |
| `5aefbf5b6879` | 2025-11-27 | acpi: platform_profile - Add **max-power** profile option |
| `dd133162c9cf` | 2025-05-22 | ACPI: platform_profile: Avoid initializing on non-ACPI platforms |
| `3035a6dd2d47` | 2025-03-25 | ACPI: platform_profile: Optimize `_aggregate_choices()` |
| `778b94d7ac17` | 2025-02-28 | **ACPI: platform_profile: Add support for hidden choices** |
| `d403120cb9d4` | 2025-02-12 | Fix memory leak in `profile_class_is_visible()` |
| `bb519cf61134` | 2025-02-12 | Improve `platform_profile_unregister()` |
| `dd4f730b557c` | 2025-02-11 | Fix CFI violation when accessing sysfs files |
| `0025d83a3c20` | 2025-01-16 | Add a prefix to log messages |
| `ee7f3e2b4942` | 2025-01-16 | Add documentation |
| `c4f7d255be32` | 2025-01-16 | Clean platform_profile_handler |
| `6ef338955035` | 2025-01-16 | Move platform_profile_handler |
| `07f531b395db` | 2025-01-16 | Remove platform_profile_handler from exported symbols |
| `58d5629dc8b8` | 2025-01-16 | Add `probe` to `platform_profile_ops` |
| `b5ca1a4488a5` | 2025-01-16 | Add `ops` member to handlers |
| `cf3ea098dd3a` | 2025-01-16 | Remove platform_profile_handler from callbacks |
| `249c576f0f9d` | 2025-01-16 | Let drivers set drvdata to the class device |
| `d960f14800b5` | 2025-01-16 | Replace `*class_dev` member with `class_dev` |
| `b651ea8a44aa` | 2024-12-24 | Add `devm_platform_profile_register()` |
| **`688834743d67`** | **2024-12-06** | **ACPI: platform_profile: Allow multiple handlers** |
| `37a6853d83f8` | 2024-12-06 | Notify class device from `platform_profile_notify()` |
| `70246f89c55f` | 2024-12-06 | Check all profile handler to calculate next |
| **`e836b7dfbaba`** | **2024-12-06** | **Make sure all profile handlers agree on profile** |
| **`494637cf5bf0`** | **2024-12-06** | **Add concept of a "custom" profile** |
| **`06ec24388f1d`** | **2024-12-06** | **Only show profiles common for all handlers** ← INTERSECTION |
| `e5fe5ddc38ff` | 2024-12-06 | Notify change events on register and unregister |
| `d2785e39429a` | 2024-12-06 | Add `profile` attribute for class interface |
| `52a67be8ee27` | 2024-12-06 | Add `choices` attribute for class interface |
| `97cab71d712b` | 2024-12-06 | Add `name` attribute to class interface |
| **`77be5cacb2c2`** | **2024-12-06** | **Create class for ACPI platform profile** |
| `1f3ac55c2e65` | 2024-12-06 | Use `scoped_cond_guard` |
| `55b1e68134bf` | 2024-12-06 | Use `guard(mutex)` for register/unregister |
| `ab431a20756a` | 2024-12-06 | Move matching string for new profile out of mutex |
| `585484003ded` | 2024-12-06 | Move sanity check out of the mutex |
| `4d5c027bf556` | 2024-12-06 | Pass the profile handler into `platform_profile_notify()` |
| `9b3bb37b44a3` | 2024-12-06 | Add platform handler argument to `platform_profile_remove()` |
| `ba95eb44676d` | 2024-04-08 | add `platform_profile_cycle()` |
| `b25d5a1cd198` | 2021-08-16 | call `sysfs_notify()` from `platform_profile_store()` |
| `6c0b5e3fc6b5` | 2021-02-11 | Add balanced-performance platform profile |
| `a2ff95e018f1` | 2020-12-30 | ACPI: platform: Add platform profile support (the first one) |

**The block of 20 commits dated 2024-12-06 is Mario Limonciello's (AMD) series and it
landed in kernel 6.14.** The user's documents are right that this is "since kernel 6.14".

**The series' original motivation was exactly ASUS** — in LWN's article introducing the
series: there are ASUS products on the market that have the ACPI objects `amd-pmf` can
attach to **and** on which `asus-wmi` provides the platform profile; the kernel was
changed so both could register, and to avoid confusion only the **common** entries are
exposed on the legacy node.

### 1.2 The intersection logic — verified from the code

The user's assumption is **exactly right**. `drivers/acpi/platform_profile.c` (v7.1):

```c
struct aggregate_choices_data {
	unsigned long aggregate[BITS_TO_LONGS(PLATFORM_PROFILE_LAST)];
	int count;
};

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

`aggregate` starts with **all bits set to 1**, then gets `AND`ed for every provider →
mathematically an **intersection**:

```c
static ssize_t platform_profile_choices_show(struct kobject *kobj,
					     struct kobj_attribute *attr, char *buf)
{
	struct aggregate_choices_data data = {
		.aggregate = { [0 ... BITS_TO_LONGS(PLATFORM_PROFILE_LAST) - 1] = ~0UL },
		.count = 0,
	};
	...
	err = class_for_each_device(&platform_profile_class, NULL, &data, _aggregate_choices);
	...
	if (data.count == 1) {
		err = class_for_each_device(&platform_profile_class, NULL,
					    &data, _remove_hidden_choices);
	...
```

The **fixed** list of profile names and their indices (the entire ABI):

```c
static const char * const profile_names[] = {
	[PLATFORM_PROFILE_LOW_POWER]           = "low-power",
	[PLATFORM_PROFILE_COOL]                = "cool",
	[PLATFORM_PROFILE_QUIET]               = "quiet",
	[PLATFORM_PROFILE_BALANCED]            = "balanced",
	[PLATFORM_PROFILE_BALANCED_PERFORMANCE]= "balanced-performance",
	[PLATFORM_PROFILE_PERFORMANCE]         = "performance",
	[PLATFORM_PROFILE_MAX_POWER]           = "max-power",
	[PLATFORM_PROFILE_CUSTOM]              = "custom",
};
static_assert(ARRAY_SIZE(profile_names) == PLATFORM_PROFILE_LAST);
```

> `max-power` is **new** (commit `5aefbf5b6879`, 2025-11-27, the 7.0 cycle). `cool` and
> `balanced-performance` are offered by no provider on this machine.

### 1.3 The two providers on this machine — the code side

**asus-wmi** (`drivers/platform/x86/asus-wmi.c:4158`):

```c
static int asus_wmi_platform_profile_probe(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_QUIET, choices);
	set_bit(PLATFORM_PROFILE_BALANCED, choices);
	set_bit(PLATFORM_PROFILE_PERFORMANCE, choices);

	return 0;
}

static const struct platform_profile_ops asus_wmi_platform_profile_ops = {
	.probe       = asus_wmi_platform_profile_probe,
	.profile_get = asus_wmi_platform_profile_get,
	.profile_set = asus_wmi_platform_profile_set,
};
```

→ **No** `.hidden_choices`.

**Intel SoC Power Slider**
(`drivers/thermal/intel/int340x_thermal/processor_thermal_soc_slider.c:246`):

```c
static int power_slider_platform_profile_probe(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_LOW_POWER, choices);
	set_bit(PLATFORM_PROFILE_BALANCED, choices);
	set_bit(PLATFORM_PROFILE_PERFORMANCE, choices);
	...
}
...
	ppdev = devm_platform_profile_register(&pdev->dev, "SoC Power Slider", proc_priv,
```

→ **No** `.hidden_choices` here either.

**Result (computed):**

```
asus-wmi           : { quiet,     balanced, performance }
SoC Power Slider   : { low-power, balanced, performance }
────────────────────────────────────────────────────────  AND
/sys/firmware/acpi : {            balanced, performance }
```

**Live verification (2026-07-31, around 20:10):**

```
/sys/class/platform-profile/platform-profile-0  name=asus-wmi          profile=quiet    choices=quiet balanced performance
/sys/class/platform-profile/platform-profile-1  name=SoC Power Slider  profile=balanced choices=low-power balanced performance
/sys/firmware/acpi/platform_profile             = custom
/sys/firmware/acpi/platform_profile_choices     = balanced performance
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 2
```

> ⚠️ **The indices have swapped again.** On 2026-07-30 `04-sysfs-haritasi.md` said
> `profile-0 = SoC Power Slider`, `profile-1 = asus-wmi`. Today it is **exactly the
> opposite.** The rule of resolving by `name` is confirmed once more. The reason is plain
> in the code: `dev_set_name(&pprof->dev, "platform-profile-%d", pprof->minor)` and
> `minor` is the result of an `ida_alloc()` — it **depends on module load order** and is
> not a stable identity.

### 1.4 Where `custom` comes from — from the code

The aggregate node saying `custom` is not a fault, it is **defined behaviour**:

```c
static int _aggregate_profiles(struct device *dev, void *data)
{
	enum platform_profile_option *profile = data;
	enum platform_profile_option val;
	int err;

	err = get_class_profile(dev, &val);
	if (err)
		return err;

	if (*profile != PLATFORM_PROFILE_LAST && *profile != val)
		*profile = PLATFORM_PROFILE_CUSTOM;
	else
		*profile = val;

	return 0;
}
```

asus-wmi says `quiet` while the SoC slider says `balanced` → they disagree → `custom`.
The rationale of commit `494637cf5bf0` describes exactly this:

> "When two profile handlers don't agree on the current profile it's ambiguous
> what to show to the legacy sysfs interface. Add a "custom" profile string that
> userspace will be able to use the legacy sysfs interface to distinguish this
> situation."

**Implementation consequence:** **never use the value of
`/sys/firmware/acpi/platform_profile` as a profile source.** On this machine the two
providers will never be in sync, so it will read `custom` almost all the time. (Only when
both are `balanced` or both are `performance` does it return a real name.)

### 1.5 Where ENOTSUP(95) comes from — and why asusd gets it

```c
static ssize_t platform_profile_store(struct kobject *kobj,
				      struct kobj_attribute *attr,
				      const char *buf, size_t count)
{
	struct aggregate_choices_data data = {
		.aggregate = { [0 ... BITS_TO_LONGS(PLATFORM_PROFILE_LAST) - 1] = ~0UL },
		.count = 0,
	};
	int ret;
	int i;

	/* Scan for a matching profile */
	i = sysfs_match_string(profile_names, buf);
	if (i < 0 || i == PLATFORM_PROFILE_CUSTOM)
		return -EINVAL;

	scoped_cond_guard(mutex_intr, return -ERESTARTSYS, &profile_lock) {
		ret = class_for_each_device(&platform_profile_class, NULL,
					    &data, _aggregate_choices);
		if (ret)
			return ret;
		if (!test_bit(i, data.aggregate))
			return -EOPNOTSUPP;          /* ← errno 95 */
		...
```

`EOPNOTSUPP == ENOTSUP == 95` (Linux/x86). The line in the user's log

```
[WARN asusd::ctrl_platform] Failed to set platform profile Quiet on AC/BAT change:
        platform_profile Operation not supported (os error 95)
```

comes from **exactly that statement**. The same check also exists when writing to the
class node, but per provider:

```c
static int _store_class_profile(struct device *dev, void *data)
{
	...
	if (!test_bit(*bit, handler->choices) && !test_bit(*bit, handler->hidden_choices))
		return -EOPNOTSUPP;

	return handler->ops->profile_set(dev, *bit);
}
```

→ Writing `quiet` to the class node **succeeds** because it is in asus-wmi's `choices`;
writing it to the aggregate node **gives 95** because it is not in the intersection. The
user's measurement that "writing it by hand WORKS" is now fully explained by the code.

### 1.6 ✅ THE FIX IS ALREADY IN THE KERNEL: `hidden_choices` — but asus-wmi does not use it

This is the **most valuable finding** of this research. Commit `778b94d7ac17` (2025-02-28,
6.15); its rationale is word for word the user's situation:

> "When two drivers don't support all the same profiles the legacy interface
> only exports the common profiles.
>
> **This causes problems for cases where one driver uses low-power but another
> uses quiet because the result is that neither is exported to sysfs.**
>
> To allow two drivers to disagree, add support for "hidden choices".
> Hidden choices are platform profiles that a driver supports to be
> compatible with the platform profile of another driver."
>
> `Fixes: 688834743d67 ("ACPI: platform_profile: Allow multiple handlers")`
> `Reported-by: Antheas Kapenekakis`

**`amd-pmf` uses it** (`drivers/platform/x86/amd/pmf/sps.c:396`):

```c
static int amd_pmf_hidden_choices(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_QUIET, choices);
	set_bit(PLATFORM_PROFILE_BALANCED_PERFORMANCE, choices);

	return 0;
}

static int amd_pmf_profile_probe(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_LOW_POWER, choices);
	set_bit(PLATFORM_PROFILE_BALANCED, choices);
	set_bit(PLATFORM_PROFILE_PERFORMANCE, choices);

	return 0;
}

static const struct platform_profile_ops amd_pmf_profile_ops = {
	.probe          = amd_pmf_profile_probe,
	.hidden_choices = amd_pmf_hidden_choices,
	.profile_get    = amd_pmf_profile_get,
	.profile_set    = amd_pmf_profile_set,
};
```

**asus-wmi does not use it.** If it were added (`INFERENCE` — untested, but the logic is
certain from the `_aggregate_choices` code):

```c
static int asus_wmi_platform_profile_hidden_choices(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_LOW_POWER, choices);   /* compatibility with the SoC slider */
	return 0;
}
```
+ add `case PLATFORM_PROFILE_LOW_POWER: tp = ASUS_THROTTLE_THERMAL_POLICY_SILENT; break;` to `asus_wmi_platform_profile_set()`

The new intersection:

```
asus-wmi  choices|hidden = { low-power, quiet, balanced, performance }
SoC slider choices|hidden = { low-power,        balanced, performance }
──────────────────────────────────────────────────────────────────────  AND
/sys/firmware/acpi        = { low-power,        balanced, performance }
```

Consequences:
- `power-profiles-daemon`'s `power-saver` (which writes `low-power` to the aggregate node)
  **works**, and it applies `ttp=2` (silent) on the asus-wmi side too.
- The "path dependency" pitfall on GNOME's power-mode button (pitfall 7 in the documents)
  **disappears entirely.**
- And `asusd`'s `platform_profile_on_battery: Quiet` setting... **no**, that still blows up,
  because asusd tries to write `quiet` and `quiet` is still not in the intersection. But
  the ppd path is fixed.

> **The alternative, and the cleaner one:** add `hidden_choices = { quiet }` to
> `processor_thermal_soc_slider`. Then the intersection becomes
> `{quiet, balanced, performance}` and **asusd is fixed too.** Which driver gets patched is
> an upstream discussion; the spirit of the `Fixes:` tag says "let one of the two declare
> compatibility".

**This is a fix outside the scope of the application, but it is the permanent one.** In the
short term `gud` must keep writing to the sysfs driver node; in the long term, if this
patch is submitted, the whole mechanism (ppd, GNOME, asusd) fixes itself.

### 1.7 The Fn key: `platform_profile_cycle()` — and why it can never reach Quiet

`asus-wmi.c:4578`:

```c
	if (code == NOTIFY_KBD_FBM || code == NOTIFY_KBD_TTP) {
		if (asus->fan_boost_mode_available)
			fan_boost_mode_switch_next(asus);
		if (asus->throttle_thermal_policy_dev)
			platform_profile_cycle();
		return;
	}
```
```c
#define NOTIFY_KBD_FBM			0x99
#define NOTIFY_KBD_TTP			0xae
```

`platform_profile_cycle()` also cycles through the **intersection**:

```c
int platform_profile_cycle(void)
{
	...
	err = class_for_each_device(&platform_profile_class, NULL, &data, _aggregate_choices);
	...
	/* never iterate into a custom or max power if all drivers supported it */
	clear_bit(PLATFORM_PROFILE_MAX_POWER, data.aggregate);
	clear_bit(PLATFORM_PROFILE_CUSTOM, data.aggregate);

	next = find_next_bit_wrap(data.aggregate, PLATFORM_PROFILE_LAST, profile + 1);

	err = class_for_each_device(&platform_profile_class, NULL, &next, _store_and_notify);
	...
	sysfs_notify(acpi_kobj, NULL, "platform_profile");
```

**Conclusion (INFERENCE, certain from the code but not tested by actually pressing the
key):** on this machine Fn+F5 (the fan-mode key) can only cycle between **balanced ↔
performance**; it never visits `quiet`. On top of that, the first condition is
`return -EINVAL` if `profile == PLATFORM_PROFILE_CUSTOM` — meaning **the key does not work
at all as long as the two providers disagree.** The machine is in exactly that state right
now (`platform_profile = custom`).

> **For your application:** this is one reason to hijack the Fn key for your own shortcut.
> `asus-nb-wmi` does **not** report this code as an input event (it exits via `return`), so
> you cannot catch it from `evdev`; the only way is to watch `throttle_thermal_policy` /
> the aggregate node and react to "someone changed it from outside" (→ §5).

**Sources §1**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/acpi/platform_profile.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/int340x_thermal/processor_thermal_soc_slider.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/amd/pmf/sps.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/userspace-api/sysfs-platform_profile.rst
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://api.github.com/repos/torvalds/linux/commits/06ec24388f1d — "Only show profiles common for all handlers"
- https://api.github.com/repos/torvalds/linux/commits/778b94d7ac17 — "Add support for hidden choices"
- https://api.github.com/repos/torvalds/linux/commits/688834743d67 — "Allow multiple handlers"
- https://api.github.com/repos/torvalds/linux/commits/494637cf5bf0 — "Add concept of a custom profile"
- https://lwn.net/Articles/995985/ — LWN: "Add support for binding ACPI platform profile to multiple drivers"
- https://patchew.org/linux/20241107060254.17615-1-mario.limonciello@amd.com/20241107060254.17615-21-mario.limonciello@amd.com/

---

## 2. `asus-wmi` / `asus-nb-wmi` — profile, throttle_thermal_policy, deprecation

### 2.1 Profile ↔ `throttle_thermal_policy` mapping (raw code)

```c
/* asus-wmi.c */
#define PLATFORM_PROFILE_MAX 2

/* not in include/linux/platform_data/x86/asus-wmi.h, but inside asus-wmi.c: */
ASUS_THROTTLE_THERMAL_POLICY_DEFAULT    = 0
ASUS_THROTTLE_THERMAL_POLICY_OVERBOOST  = 1
ASUS_THROTTLE_THERMAL_POLICY_SILENT     = 2

static int asus_wmi_platform_profile_get(struct device *dev,
					enum platform_profile_option *profile)
{
	struct asus_wmi *asus;
	int tp;

	asus = dev_get_drvdata(dev);
	tp = asus->throttle_thermal_policy_mode;

	switch (tp) {
	case ASUS_THROTTLE_THERMAL_POLICY_DEFAULT:
		*profile = PLATFORM_PROFILE_BALANCED;
		break;
	case ASUS_THROTTLE_THERMAL_POLICY_OVERBOOST:
		*profile = PLATFORM_PROFILE_PERFORMANCE;
		break;
	case ASUS_THROTTLE_THERMAL_POLICY_SILENT:
		*profile = PLATFORM_PROFILE_QUIET;
		break;
	default:
		return -EINVAL;
	}

	return 0;
}

static int asus_wmi_platform_profile_set(struct device *dev,
					enum platform_profile_option profile)
{
	struct asus_wmi *asus;
	int tp;

	asus = dev_get_drvdata(dev);

	switch (profile) {
	case PLATFORM_PROFILE_PERFORMANCE:
		tp = ASUS_THROTTLE_THERMAL_POLICY_OVERBOOST;
		break;
	case PLATFORM_PROFILE_BALANCED:
		tp = ASUS_THROTTLE_THERMAL_POLICY_DEFAULT;
		break;
	case PLATFORM_PROFILE_QUIET:
		tp = ASUS_THROTTLE_THERMAL_POLICY_SILENT;
		break;
	default:
		return -EOPNOTSUPP;
	}

	asus->throttle_thermal_policy_mode = tp;
	return throttle_thermal_policy_write(asus);
}
```

| `platform_profile` | `throttle_thermal_policy` | ASUS name |
|---|---|---|
| `balanced` | **0** | DEFAULT |
| `performance` | **1** | OVERBOOST |
| `quiet` | **2** | SILENT |

The `0=balanced 1=turbo 2=quiet` table the user measured is **correct**.

> ⚠️ **`profile_get` does not read the firmware** — it reads the driver's in-RAM
> `asus->throttle_thermal_policy_mode` field. So the profile read from the class node is
> also a **cache**. There is no way at all to read from sysfs what the firmware is actually
> doing. The "verify the effect" rule must be applied here through **fan RPM** (the `asus`
> hwmon `fan1_input`/`fan2_input`), not through `ttp`.

### 2.2 `throttle_thermal_policy` — is it deprecated? Is it writable?

**Writable: YES.** `asus-wmi.c:4102`:

```c
/*
 * Throttle thermal policy: 0 - default, 1 - overboost, 2 - silent
 */
static DEVICE_ATTR_RW(throttle_thermal_policy);
```

**Deprecated: YES, but in two different ways, and the two contradict each other.**

The code side — **inside** the `#if IS_ENABLED(CONFIG_ASUS_WMI_DEPRECATED_ATTRS)` block
(lines 4059–4103):

```c
#if IS_ENABLED(CONFIG_ASUS_WMI_DEPRECATED_ATTRS)
static ssize_t throttle_thermal_policy_show(struct device *dev,
				   struct device_attribute *attr, char *buf)
{
	struct asus_wmi *asus = dev_get_drvdata(dev);
	u8 mode = asus->throttle_thermal_policy_mode;

	return sysfs_emit(buf, "%d\n", mode);
}

static ssize_t throttle_thermal_policy_store(struct device *dev,
				    struct device_attribute *attr,
				    const char *buf, size_t count)
{
	struct asus_wmi *asus = dev_get_drvdata(dev);
	u8 new_mode;
	int result;
	int err;

	result = kstrtou8(buf, 10, &new_mode);
	if (result < 0)
		return result;

	if (new_mode > PLATFORM_PROFILE_MAX)
		return -EINVAL;

	asus->throttle_thermal_policy_mode = new_mode;
	err = throttle_thermal_policy_write(asus);
	if (err)
		return err;

	/*
	 * Ensure that platform_profile updates userspace with the change to ensure
	 * that platform_profile and throttle_thermal_policy_mode are in sync.
	 */
	platform_profile_notify(asus->ppdev);

	return count;
}

static DEVICE_ATTR_RW(throttle_thermal_policy);
#endif /* IS_ENABLED(CONFIG_ASUS_WMI_DEPRECATED_ATTRS) */
```

Kconfig (`drivers/platform/x86/Kconfig:290`):

```
config ASUS_WMI_DEPRECATED_ATTRS
	bool "BIOS option support in WMI platform (DEPRECATED)"
	depends on ASUS_WMI
	default y
	help
	  Say Y to expose the configurable BIOS options through the asus-wmi
	  driver.

	  This can be used with or without the asus-armoury driver which
	  has the same attributes, but more, and better features.
```

**CONTRADICTION (small but worth recording):** in
`Documentation/ABI/testing/sysfs-platform-asus-wmi`, **17 attributes** explicitly carry the
`DEPRECATED, WILL BE REMOVED SOON: please use asus-armoury` stamp, but
**`throttle_thermal_policy` does not carry that stamp** — even though in the code it sits
inside the deprecated block. So the ABI document and the code disagree.

**The `throttle_thermal_policy` entry in the ABI document (raw, unstamped):**

```
What:		/sys/devices/platform/<platform>/throttle_thermal_policy
Date:		Dec 2019
KernelVersion:	5.6
Contact:	"Leonid Maksymchuk" <leonmaxx@gmail.com>
Description:
		Throttle thermal policy mode:
			* 0 - default,
			* 1 - overboost,
			* 2 - silent
```

**The 17 DEPRECATED-stamped attributes (full list, from the ABI document):**

```
gpu_mux_mode  dgpu_disable  egpu_enable  panel_od  charge_mode  egpu_connected
mini_led_mode  available_mini_led_mode  ppt_pl1_spl  ppt_pl2_sppt  ppt_fppt
ppt_apu_sppt  ppt_platform_sppt  nv_dynamic_boost  nv_temp_target  boot_sound
mcu_powersave
```

**The runtime warning (`asus-wmi.c:347`) — printed at boot on this machine:**

```c
pr_notice_once("Accessing attributes through /sys/bus/platform/asus_wmi is deprecated "
               "and will be removed in a future release. Please switch over to "
               "/sys/class/firmware_attributes.\n");
```

**Removal plan:** Phoronix's article of 2025-11-21:
> "The ASUS Armoury driver provides new BIOS attributes using the fw_attributes_class
> while **deprecating all the existing attributes from the ASUS-WMI driver with plans
> to then remove them in the next Linux LTS kernel version.**"

**Decision for the application:**
`throttle_thermal_policy` is today **the most reliable monitoring point** (shown in §5) but
it **depends on the distribution's configuration** (`CONFIG_ASUS_WMI_DEPRECATED_ATTRS`,
`default y`) and **has been announced for removal.** `gud` should:
- use it for **reading/monitoring**, but write code that assumes it **may not exist**;
- not make it the primary **write** path — the primary path is
  `/sys/class/platform-profile/<name=asus-wmi>/profile`.

### 2.3 ⚠️ Every profile write TURNS OFF the custom fan curve

`throttle_thermal_policy_write()` (asus-wmi.c:4005), the single function that runs on
**every** profile change:

```c
static int throttle_thermal_policy_write(struct asus_wmi *asus)
{
	u8 value;
	int err;

	if (asus->throttle_thermal_policy_dev == ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY_VIVO) {
		switch (asus->throttle_thermal_policy_mode) {
		case ASUS_THROTTLE_THERMAL_POLICY_DEFAULT:
			value = ASUS_THROTTLE_THERMAL_POLICY_DEFAULT_VIVO;
			break;
		case ASUS_THROTTLE_THERMAL_POLICY_OVERBOOST:
			value = ASUS_THROTTLE_THERMAL_POLICY_OVERBOOST_VIVO;
			break;
		case ASUS_THROTTLE_THERMAL_POLICY_SILENT:
			value = ASUS_THROTTLE_THERMAL_POLICY_SILENT_VIVO;
			break;
		default:
			return -EINVAL;
		}
	} else {
		value = asus->throttle_thermal_policy_mode;
	}

	/* Some machines do not return an error code as a result, so we ignore it */
	err = asus_wmi_set_devstate(asus->throttle_thermal_policy_dev, value, NULL);

	sysfs_notify(&asus->platform_device->dev.kobj, NULL,
			"throttle_thermal_policy");

	if (err) {
		pr_warn("Failed to set throttle thermal policy: %d\n", err);
		return err;
	}

	/* Must set to disabled if mode is toggled */
	if (asus->cpu_fan_curve_available)
		asus->custom_fan_curves[FAN_CURVE_DEV_CPU].enabled = false;
	if (asus->gpu_fan_curve_available)
		asus->custom_fan_curves[FAN_CURVE_DEV_GPU].enabled = false;
	if (asus->mid_fan_curve_available)
		asus->custom_fan_curves[FAN_CURVE_DEV_MID].enabled = false;

	return 0;
}
```

**Three critical details:**

1. `/* Some machines do not return an error code as a result, so we ignore it */`
   → the success of the write is **not cared about**; `err` is checked afterwards, but
   `sysfs_notify` is fired **before** the error check. So "a notification arrived" ≠ "the
   firmware accepted it". This is the **in-kernel source** of the user's rule that "the
   write stuck ≠ something happened". (Commit `25fb5f47f34d`, 2024-11-24, "asus-wmi: Ignore
   return value when writing thermal policy" — this behaviour is deliberate.)

2. **Every profile change turns off the CPU + GPU custom fan curve.** When writing the fan
   curve editor in Phase 3: after a profile change the curve must be **re-enabled**,
   otherwise it silently falls back to the firmware curve.

3. `sysfs_notify(..., "throttle_thermal_policy")` — this node is woken on **every** write
   path (matrix in §5.3).

### 2.4 Profile registration and boot behaviour

```c
static int platform_profile_setup(struct asus_wmi *asus)
{
	struct device *dev = &asus->platform_device->dev;
	int err;

	/*
	 * Not an error if a component platform_profile relies on is unavailable
	 * so early return, skipping the setup of platform_profile.
	 */
	if (!asus->throttle_thermal_policy_dev)
		return 0;

	/*
	 * We need to set the default thermal profile during probe or otherwise
	 * the system will often remain in silent mode, causing low performance.
	 */
	err = throttle_thermal_policy_set_default(asus);
	if (err < 0) {
		pr_warn("Failed to set default thermal profile\n");
		return err;
	}

	dev_info(dev, "Using throttle_thermal_policy for platform_profile support\n");

	asus->ppdev = devm_platform_profile_register(dev, "asus-wmi", asus,
						     &asus_wmi_platform_profile_ops);
	...
	asus->platform_profile_support = true;
	return 0;
}
```

> **On every boot the profile is forced to `balanced`(0)** and the fan curves are turned
> off. The `Using throttle_thermal_policy for platform_profile support` line seen in
> `dmesg` on this machine comes from exactly this function. **`gud` must re-impose the
> profile at boot**; the assumption that "the kernel remembers my setting" is wrong.

### 2.5 The `asus-nb-wmi` DMI quirk table — what is there for GU606?

`asus-nb-wmi.c` contains an `asus_quirks[]` table, but **they are all old models**
(Q500A, X55U, X200CA, X550LB, U32U, X302UA, X401U, X401A, X45U, X456UA, X456UF,
X501U, X501A, X550CA/CC/CL/VB, X551CA, X55A, X55C, X55VD, X75A, ...) plus a few new
special cases (`quirk_asus_zenbook_duo_kbd`, `quirk_asus_z13`, `quirk_asus_tablet_mode`,
`quirk_asus_use_lid_flip_devid`, ...).

**For new ROG boards such as GU605/GU606/GA605 there is NO quirk on the `asus-nb-wmi` side
and NONE IS NEEDED** — this machine runs with the default `quirk_asus_unknown`. That is
**correct**; what the new ROG models need is `asus-armoury`'s `power_limits[]` table
(→ §3), not an `asus-nb-wmi` quirk.

The detection line at boot:
```
asus-nb-wmi asus-nb-wmi: Detected ATK, not ASUSWMI, use DSTS
```
This is **good news**: `asus-armoury` only loads on DSTS machines
(`asus_fw_init()` → `if (!strcmp(wmi_uid, ASUS_ACPI_UID_ASUSWMI)) return -ENODEV;`).

### 2.6 The ASUS WMI device ID table (v7.1, raw — for the archive)

`include/linux/platform_data/x86/asus-wmi.h`:

```c
/* WMI Methods */
#define ASUS_WMI_METHODID_SPEC          0x43455053 /* BIOS SPECification */
#define ASUS_WMI_METHODID_SFBD          0x44424653 /* Set First Boot Device */
#define ASUS_WMI_METHODID_GLCD          0x44434C47 /* Get LCD status */
#define ASUS_WMI_METHODID_GPID          0x44495047 /* Get Panel ID?? (Resol) */
#define ASUS_WMI_METHODID_QMOD          0x444F4D51 /* Quiet MODe */
#define ASUS_WMI_METHODID_SPLV          0x4C425053 /* Set Panel Light Value */
#define ASUS_WMI_METHODID_AGFN          0x4E464741 /* Atk Generic FuNction */
#define ASUS_WMI_METHODID_SFUN          0x4E554653 /* FUNCtionalities */
#define ASUS_WMI_METHODID_SDSP          0x50534453 /* Set DiSPlay output */
#define ASUS_WMI_METHODID_GDSP          0x50534447 /* Get DiSPlay output */
#define ASUS_WMI_METHODID_DEVP          0x50564544 /* DEVice Policy */
#define ASUS_WMI_METHODID_OSVR          0x5256534F /* OS VeRsion */
#define ASUS_WMI_METHODID_DCTS          0x53544344 /* Device status (DCTS) */
#define ASUS_WMI_METHODID_DSTS          0x53545344 /* Device status (DSTS) */
#define ASUS_WMI_METHODID_BSTS          0x53545342 /* Bios STatuS ? */
#define ASUS_WMI_METHODID_DEVS          0x53564544 /* DEVice Set */
#define ASUS_WMI_METHODID_CFVS          0x53564643 /* CPU Frequency Volt Set */
#define ASUS_WMI_METHODID_KBFT          0x5446424B /* KeyBoard FilTer */
#define ASUS_WMI_METHODID_INIT          0x54494E49 /* INITialize */
#define ASUS_WMI_METHODID_HKEY          0x59454B48 /* Hot KEY ?? */
#define ASUS_WMI_METHODID_NOTIF         0x00100021 /* Notify method */

#define ASUS_WMI_UNSUPPORTED_METHOD     0xFFFFFFFE

/* Wireless */
#define ASUS_WMI_DEVID_HW_SWITCH        0x00010001
#define ASUS_WMI_DEVID_WIRELESS_LED     0x00010002
#define ASUS_WMI_DEVID_CWAP             0x00010003
#define ASUS_WMI_DEVID_WLAN             0x00010011
#define ASUS_WMI_DEVID_WLAN_LED         0x00010012
#define ASUS_WMI_DEVID_BLUETOOTH        0x00010013
#define ASUS_WMI_DEVID_GPS              0x00010015
#define ASUS_WMI_DEVID_WIMAX            0x00010017
#define ASUS_WMI_DEVID_WWAN3G           0x00010019
#define ASUS_WMI_DEVID_UWB              0x00010021

/* LED */
#define ASUS_WMI_DEVID_LED1             0x00020011
#define ASUS_WMI_DEVID_LED2             0x00020012
#define ASUS_WMI_DEVID_LED3             0x00020013
#define ASUS_WMI_DEVID_LED4             0x00020014
#define ASUS_WMI_DEVID_LED5             0x00020015
#define ASUS_WMI_DEVID_LED6             0x00020016
#define ASUS_WMI_DEVID_MICMUTE_LED      0x00040017
#define ASUS_WMI_DEVID_CAMERA_LED_NEG   0x00060078 /* 0 = on (unused) */
#define ASUS_WMI_DEVID_CAMERA_LED       0x00060079 /* 1 = on */

/* Backlight / panel */
#define ASUS_WMI_DEVID_ALS_ENABLE       0x00050001 /* Ambient Light Sensor */
#define ASUS_WMI_DEVID_BACKLIGHT        0x00050011
#define ASUS_WMI_DEVID_BRIGHTNESS       0x00050012
#define ASUS_WMI_DEVID_KBD_BACKLIGHT    0x00050021
#define ASUS_WMI_DEVID_LIGHT_SENSOR     0x00050022 /* ?? */
#define ASUS_WMI_DEVID_LIGHTBAR         0x00050025
#define ASUS_WMI_DEVID_OOBE             0x0005002F
#define ASUS_WMI_DEVID_SCREENPAD_POWER  0x00050031
#define ASUS_WMI_DEVID_SCREENPAD_LIGHT  0x00050032
#define ASUS_WMI_DEVID_PANEL_HD         0x0005001C
#define ASUS_WMI_DEVID_PANEL_OD         0x00050019
#define ASUS_WMI_DEVID_MINI_LED_MODE    0x0005001E
#define ASUS_WMI_DEVID_MINI_LED_MODE2   0x0005002E
#define ASUS_WMI_DEVID_SCREEN_AUTO_BRIGHTNESS 0x0005002A

/* Fan / thermal */
#define ASUS_WMI_DEVID_THERMAL_CTRL     0x00110011
#define ASUS_WMI_DEVID_FAN_CTRL         0x00110012 /* deprecated */
#define ASUS_WMI_DEVID_CPU_FAN_CTRL     0x00110013
#define ASUS_WMI_DEVID_GPU_FAN_CTRL     0x00110014
#define ASUS_WMI_DEVID_MID_FAN_CTRL     0x00110031
#define ASUS_WMI_DEVID_CPU_FAN_CURVE    0x00110024
#define ASUS_WMI_DEVID_GPU_FAN_CURVE    0x00110025
#define ASUS_WMI_DEVID_MID_FAN_CURVE    0x00110032
#define ASUS_WMI_DEVID_FAN_BOOST_MODE   0x00110018
#define ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY      0x00120075
#define ASUS_WMI_DEVID_THROTTLE_THERMAL_POLICY_VIVO 0x00110019

/* Power limits (asus-armoury) */
#define ASUS_WMI_DEVID_PPT_PL2_SPPT     0x001200A0
#define ASUS_WMI_DEVID_PPT_PL1_SPL      0x001200A3
#define ASUS_WMI_DEVID_PPT_APU_SPPT     0x001200B0
#define ASUS_WMI_DEVID_PPT_PLAT_SPPT    0x001200B1
#define ASUS_WMI_DEVID_PPT_PL3_FPPT     0x001200C1
#define ASUS_WMI_DEVID_NV_DYN_BOOST     0x001200C0
#define ASUS_WMI_DEVID_NV_THERM_TARGET  0x001200C2
#define ASUS_WMI_DEVID_DGPU_BASE_TGP    0x00120099
#define ASUS_WMI_DEVID_DGPU_SET_TGP     0x00120098   /* ← "GPU_POWER" */

/* Other */
#define ASUS_WMI_DEVID_PROCESSOR_STATE  0x00120012
#define ASUS_WMI_DEVID_LID_RESUME       0x00120031
#define ASUS_WMI_DEVID_RSOC             0x00120057   /* charge limit */
#define ASUS_WMI_DEVID_KBD_DOCK         0x00120063
#define ASUS_WMI_DEVID_CHARGE_MODE      0x0012006C
#define ASUS_WMI_DEVID_MCU_POWERSAVE    0x001200E2
#define ASUS_WMI_DEVID_EGPU_CONNECTED   0x00090018
#define ASUS_WMI_DEVID_EGPU             0x00090019
#define ASUS_WMI_DEVID_DGPU             0x00090020
#define ASUS_WMI_DEVID_APU_MEM          0x000600C1
#define ASUS_WMI_DEVID_GPU_MUX          0x00090016
#define ASUS_WMI_DEVID_GPU_MUX_VIVO     0x00090026
#define ASUS_WMI_DEVID_TUF_RGB_MODE     0x00100056
#define ASUS_WMI_DEVID_TUF_RGB_MODE2    0x0010005A
#define ASUS_WMI_DEVID_TUF_RGB_STATE    0x00100057
#define ASUS_WMI_DEVID_BOOT_SOUND       0x00130022
#define ASUS_WMI_DEVID_CARDREADER       0x00080013
#define ASUS_WMI_DEVID_TOUCHPAD         0x00100011
#define ASUS_WMI_DEVID_TOUCHPAD_LED     0x00100012
#define ASUS_WMI_DEVID_FNLOCK           0x00100023
#define ASUS_WMI_DEVID_CAMERA           0x00060013
#define ASUS_WMI_DEVID_LID_FLIP         0x00060062
#define ASUS_WMI_DEVID_LID_FLIP_ROG     0x00060077

/* DSTS return bits */
#define ASUS_WMI_DSTS_STATUS_BIT        0x00000001
#define ASUS_WMI_DSTS_UNKNOWN_BIT       0x00000002
#define ASUS_WMI_DSTS_PRESENCE_BIT      0x00010000
#define ASUS_WMI_DSTS_USER_BIT          0x00020000
#define ASUS_WMI_DSTS_BIOS_BIT          0x00040000
#define ASUS_WMI_DSTS_BRIGHTNESS_MASK   0x000000FF
#define ASUS_WMI_DSTS_MAX_BRIGTH_MASK   0x0000FF00
#define ASUS_WMI_DSTS_LIGHTBAR_MASK     0x0000000F
```

**The only new ID added in 7.2-rc5:**

```c
/* Keystone dongle insert/remove state.
 * PRESENCE_BIT (0x00010000) encodes insert state:
 * 0x00010000 = inserted, 0x00000000 = absent. STATUS_BIT is never set.
 * 0xFFFFFFFE means no keystone slot on this machine.
 */
#define ASUS_WMI_DEVID_KEYSTONE		0x00120091
```

### 2.7 ✏️ CORRECTION — the user's "the trio the kernel does not expose" list

`01-donanim-gercekleri.md` and `02-yol-haritasi.md` say:

> The trio that is real in firmware but not exposed by the kernel:
> `FanHysteresis 0x00110034`, `CORES_* 0x001200D2/D3/D4`, `GPU_POWER 0x00120098`.

**One of the three is wrong:**

| ID | mainline status | note |
|---|---|---|
| `0x00110034` FanHysteresis | **NOT** in v7.1, **NOT** in 7.2-rc5 either | ✔ the list is right |
| `0x001200D2/D3/D4` CORES_* | **NOT** in v7.1, **NOT** in 7.2-rc5 either | ✔ the list is right (Phoronix said "P/E core count control" but it never landed in mainline; in `asus-armoury.c` it only appears in a comment line) |
| **`0x00120098` GPU_POWER** | **PRESENT** — `ASUS_WMI_DEVID_DGPU_SET_TGP`, exposed in `asus-armoury` as the **`nv_tgp`** attribute | ✘ **the list is wrong** |

So `GPU_POWER 0x00120098` **is** exposed by the kernel; the reason it returns `ENODEV` on
this machine is not "the kernel does not expose it" but the **missing DMI table entry** in
§3.2. If a GU606AX entry were added, `nv_tgp` **would start working by itself.**

Likewise, the label in the line from `01-donanim-gercekleri.md`

> the `0x001200A0` (PL1) DEVS body in the DSDT is real

is inverted: in the kernel header `0x001200A0 = PPT_PL2_SPPT`,
`0x001200A3 = PPT_PL1_SPL`.

**Sources §2**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-nb-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/Kconfig
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-platform-asus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/include/linux/platform_data/x86/asus-wmi.h
- https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19

---

## 3. `asus-armoury` — the real cause of the ENODEV and its fix

### 3.1 Which release it landed in mainline

**Tag test (conclusive):**

```
v6.18  drivers/platform/x86/asus-armoury.c → HTTP 404   (ABSENT)
v7.0   drivers/platform/x86/asus-armoury.c → HTTP 200   (PRESENT)
v7.1   drivers/platform/x86/asus-armoury.c → HTTP 200   (PRESENT)
```

→ **`asus-armoury` landed in mainline with Linux 7.0.**

> ⚠️ **Source contradiction — resolved.** Phoronix's article of 2025-11-21 says
> "Expected to be introduced in the upcoming **Linux 6.19** kernel cycle".
> But the release after 6.18 **was 7.0, not 6.19** (Linus skipped the version number).
> The tag test confirms it: the tags `v6.18`, `v7.0`, `v7.1` exist, `v6.19` does not, and
> `master` = `VERSION=7 PATCHLEVEL=2 EXTRAVERSION=-rc5`. So Phoronix is not wrong,
> **the release was still called 6.19 when the article was written.**

**The initial merge commits (all 2025-11-02, Denis Benato / Luke D. Jones):**

| commit | title |
|---|---|
| `f99eb098090e` | platform/x86: asus-armoury: move existing tunings to asus-armoury module |
| `628cb03b15f2` | platform/x86: asus-armoury: add panel_hd_mode attribute |
| `9c7dacf5d519` | platform/x86: asus-armoury: add apu-mem control support |
| `7725a2dc5863` | platform/x86: asus-armoury: add screen auto-brightness toggle |
| `39ae6c50e599` | platform/x86: asus-armoury: **add ppt_\* and nv_\* tuning knobs** |
| `d849a9f2380d` | platform/x86: asus-wmi: rename ASUS_WMI_DEVID_PPT_FPPT |
| `c683651b6791` | platform/x86: asus-wmi: **deprecate bios features** |
| `22ea7b9d96e2` | platform/x86: asus-wmi: export symbols used for read/write WMI |

**Later fixes:**

| commit | date | title |
|---|---|---|
| `6b87f7ea7417` | 2025-11-20 | fix mini-led mode show |
| `0a69fe8f097f` | 2025-11-21 | Fix error code in `mini_led_mode_current_value_store()` |
| `f72c8ab57927` | 2025-11-23 | **fix only DC tunables being available** |
| `69050f8d6d07` | 2026-02-21 | treewide kmalloc_obj |
| `32a92f8c8932` | 2026-02-22 | alloc_obj GFP_KERNEL |
| `d2d2e7c8fb37` | 2026-05-17 | fix mini-LED mode get/set on MODE2 devices |

The rationale of `f72c8ab57927`:
> "Module asus-armoury must use AC tunables to check availability of power-related
> firmware attributes: fix missing attributes by using AC attributes instead of DC."

> **Note:** the `v7.1` and `master` (7.2-rc5) `asus-armoury.c` files are **byte-for-byte
> identical** (empty diff). So moving to 7.2 changes nothing in this module.

### 3.2 🔬 Why `ppt_pl1_spl` gives ENODEV — the full code chain

The user's hypothesis (`Cause: no GU606 entry in the driver's DMI table (rog_tunables
NULL)`) is **EXACTLY RIGHT.** The chain, step by step:

**Step 1 — the DMI match fails** (`asus-armoury.c:992`):

```c
static void init_rog_tunables(void)
{
	const struct power_limits *ac_limits, *dc_limits;
	struct rog_tunables *ac_rog_tunables = NULL, *dc_rog_tunables = NULL;
	const struct power_data *power_data;
	const struct dmi_system_id *dmi_id;

	/* Match the system against the power_limits table */
	dmi_id = dmi_first_match(power_limits);
	if (!dmi_id) {
		pr_warn("No matching power limits found for this system\n");
		return;                       /* ← rog_tunables[] stays NULL */
	}
	...
```

**Live evidence — this machine's boot log:**
```
Tem 31 16:59:36 boogie kernel: asus_armoury: No matching power limits found for this system
```

**Step 2 — the attribute groups get created ANYWAY** (`asus-armoury.c:937`):

```c
	for (i = 0; i < ARRAY_SIZE(armoury_attr_groups); i++) {
		if (!armoury_has_devstate(armoury_attr_groups[i].wmi_devid))
			continue;

		/* Always create by default, unless PPT is not present */
		should_create = true;
		name = armoury_attr_groups[i].attr_group->name;

		/* Check if this is a power-related tunable requiring limits */
		if (ac_rog_tunables && ac_rog_tunables->power_limits &&
		    is_power_tunable_attr(name)) {
			limits = ac_rog_tunables->power_limits;
			/* Check only AC: if not present then DC won't be either */
			should_create = has_valid_limit(name, limits);
			if (!should_create)
				pr_debug("Missing max value for tunable %s\n", name);
		}

		if (should_create) {
			err = sysfs_create_group(&asus_armoury.fw_attr_kset->kobj,
						 armoury_attr_groups[i].attr_group);
			...
```

Because `ac_rog_tunables == NULL` the `if` block is **never entered** → `should_create`
stays `true` → **the group is created.** That is why the directories exist.

The only condition for the group to be created is the firmware declaring the device:

```c
static bool armoury_has_devstate(u32 dev_id)
{
	u32 retval;
	int status;

	status = asus_wmi_evaluate_method(ASUS_WMI_METHODID_DSTS, dev_id, 0, &retval);
	pr_debug("%s called (0x%08x), retval: 0x%08x\n", __func__, dev_id, retval);

	return status == 0 && (retval & ASUS_WMI_DSTS_PRESENCE_BIT);
}
```

→ **the very existence of the `ppt_pl1_spl` directory is PROOF that the firmware sets the
PRESENCE bit for `0x001200A3`.** The user's finding that "the firmware is ready — the DEVS
body in the DSDT is real and the DSTS presence bit is set" is independently confirmed.

**Step 3 — reading gives ENODEV** (`asus-armoury.h:254`, the macro body):

```c
#define __ROG_TUNABLE_RW(_attr, _wmi)						\
	static ssize_t _attr##_current_value_store(				\
		struct kobject *kobj, struct kobj_attribute *attr,		\
		const char *buf, size_t count)					\
	{									\
		struct rog_tunables *tunables = get_current_tunables();		\
										\
		if (!tunables || !tunables->power_limits)			\
			return -ENODEV;						\
										\
		if (tunables->power_limits->_attr##_min ==			\
		    tunables->power_limits->_attr##_max)			\
			return -EINVAL;						\
										\
		return armoury_attr_uint_store(kobj, attr, buf, count,		\
				       tunables->power_limits->_attr##_min,	\
				       tunables->power_limits->_attr##_max,	\
				       &tunables->_attr, _wmi);			\
	}									\
	static ssize_t _attr##_current_value_show(				\
		struct kobject *kobj, struct kobj_attribute *attr, char *buf)	\
	{									\
		struct rog_tunables *tunables = get_current_tunables();		\
										\
		if (!tunables)							\
			return -ENODEV;						\
										\
		return sysfs_emit(buf, "%u\n", tunables->_attr);		\
	}									\
	...

#define __ROG_TUNABLE_SHOW(_prop, _attrname, _val)				\
	static ssize_t _attrname##_##_prop##_show(				\
		struct kobject *kobj, struct kobj_attribute *attr, char *buf)	\
	{									\
		struct rog_tunables *tunables = get_current_tunables();		\
										\
		if (!tunables || !tunables->power_limits)			\
			return -ENODEV;						\
										\
		return sysfs_emit(buf, "%d\n", tunables->power_limits->_val);	\
	}									\
	...
```

```c
static inline struct rog_tunables *get_current_tunables(void)
{
	if (power_supply_is_system_supplied())
		return asus_armoury.rog_tunables[ASUS_ROG_TUNABLE_AC];

	return asus_armoury.rog_tunables[ASUS_ROG_TUNABLE_DC];
}
```

**Step 4 — live verification, exactly the expected pattern:**

```
$ for f in /sys/class/firmware-attributes/asus-armoury/attributes/ppt_pl1_spl/*; do
      printf "%s = " "$(basename $f)"; cat "$f" 2>&1 | head -1; done

current_value    = cat: ...: Böyle bir aygıt yok        ← ENODEV, get_current_tunables()==NULL
default_value    = cat: ...: Böyle bir aygıt yok        ← ENODEV
max_value        = cat: ...: Böyle bir aygıt yok        ← ENODEV
min_value        = cat: ...: Böyle bir aygıt yok        ← ENODEV
display_name     = Set the CPU slow package limit       ← static string, WORKS
scalar_increment = 1                                    ← static, WORKS
type             = integer                              ← static, WORKS
```

**The fact that `display_name`/`type`/`scalar_increment` work while the others give ENODEV
is the signature of the diagnosis** — those are constant strings compiled in via
`__ATTR_SHOW_FMT`, they never look at `tunables` at all.

**CONCLUSIVE RESULT:** the cause is NOT firmware support and NOT model identification (DMI
is read fine), it is **the absence of a GU606 entry in the driver's `power_limits[]`
whitelist table.**

### 3.3 The `power_limits[]` DMI table — FULL LIST (v7.1, 71 boards)

All the `DMI_BOARD_NAME` matches of the
`static const struct dmi_system_id power_limits[]` table in `asus-armoury.h`, in file
order:

```
FA401EA   FA401UM   FA401UV   FA401W    FA507N    FA507UV   FA507R    FA507X
FA507Z    FA607NU   FA607P    FA608UM   FA608WI   FA617NS   FA617NT   FA617XS
FA617XT   FX507VI   FX507VV   FX507Z    FX607VU   GA401Q    GA402R    GA402X
GA403UI   GA403UV   GA403WM   GA403WR   GA403WW   GA503QM   GA503QR   GA503R
GA605W    GU603Z    GU604V    GU605CP   GU605CR   GU605CW   GU605CX   GU605MU
GU605M    GV301Q    GV301R    GV302XU   GV302XV   GV601R    GV601V    GX650P
GX650RX   GZ302EA   G513I     G513QM    G513QY    G513R     G614FP    G614FR
G614J     G615LR    G634J     G713PV    G733C     G733P     G733QS    G814J
G834J     G835LR    G835LW    H7606W    RC71      RC72      RC73XA
```

**`GU606` is NOT there.** `GU605*` is present with six variants, `GA605W` is present, but
the 2026 model `GU606AX` is not.

**Difference against 7.2-rc5 (master) — 4 boards added, still no GU606:**

```
+ FX608JPR
+ GA402NJ
+ GA403UM
+ G614PR
```

> **`dmi_first_match()` + `DMI_MATCH()` do substring matching**
> (`DMI_EXACT_MATCH` is the exact one). That is why the `"GU605M"` entry also catches the
> `GU605MU` board. But no table entry occurs inside `"GU606AX"` → no match.
> Table ordering matters too: the `GU605MU` entry comes **before** `GU605M`, otherwise
> `GU605M` would steal `GU605MU`. That ordering must be preserved when adding a new entry.

**The structures used (raw):**

```c
/* Default is always the maximum value unless *_def is specified */
struct power_limits {
	u8 ppt_pl1_spl_min;
	u8 ppt_pl1_spl_def;
	u8 ppt_pl1_spl_max;
	u8 ppt_pl2_sppt_min;
	u8 ppt_pl2_sppt_def;
	u8 ppt_pl2_sppt_max;
	u8 ppt_pl3_fppt_min;
	u8 ppt_pl3_fppt_def;
	u8 ppt_pl3_fppt_max;
	u8 ppt_apu_sppt_min;
	u8 ppt_apu_sppt_def;
	u8 ppt_apu_sppt_max;
	u8 ppt_platform_sppt_min;
	u8 ppt_platform_sppt_def;
	u8 ppt_platform_sppt_max;
	/* Nvidia GPU specific, default is always max */
	u8 nv_dynamic_boost_def; // unused. exists for macro
	u8 nv_dynamic_boost_min;
	u8 nv_dynamic_boost_max;
	u8 nv_temp_target_def;   // unused. exists for macro
	u8 nv_temp_target_min;
	u8 nv_temp_target_max;
	u8 nv_tgp_def;           // unused. exists for macro
	u8 nv_tgp_min;
	u8 nv_tgp_max;
};

struct power_data {
		const struct power_limits *ac_data;
		const struct power_limits *dc_data;
		bool requires_fan_curve;
};
```

> **`requires_fan_curve` is a dead field.** It is set 35 times in `asus-armoury.h` but
> **read 0 times** in `asus-armoury.c` (`grep -c` → 0). A new entry should set it to `true`
> for consistency, but it does nothing.

### 3.4 🛠 The patch needed for GU606AX — a concrete draft

**The closest sibling board is `GU605CX`** (2025 Zephyrus G16, Core Ultra 9 285H + RTX 50
series).
Its v7.1 entry (raw):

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
				.nv_temp_target_min = 7,      /* ← probably a typo, should be 75 */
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

> **`nv_tgp_min = 95` is interesting:** this machine reads `nv_base_tgp = 95`. RTX 5090
> Max-Q base TGP 95 W + dynamic boost ⇒ a 110 W ceiling. Exactly consistent with GU605CX's
> table. **`nv_temp_target_min = 7`**, on the other hand, looks like a typo sitting in
> mainline (all the sibling entries have 75). `INFERENCE`.

**Skeleton of a GU606AX patch** (the values **MUST BE MEASURED**; the ones below are
placeholders):

```c
	{
		.matches = {
			DMI_MATCH(DMI_BOARD_NAME, "GU606AX"),
		},
		.driver_data = &(struct power_data) {
			.ac_data = &(struct power_limits) {
				.ppt_pl1_spl_min  = /* ? */,
				.ppt_pl1_spl_max  = /* ? */,
				.ppt_pl2_sppt_min = /* ? */,
				.ppt_pl2_sppt_max = /* ? */,
				.ppt_pl3_fppt_min = /* ? */,   /* the directory EXISTS on this machine → required */
				.ppt_pl3_fppt_max = /* ? */,
				.nv_dynamic_boost_min = 5,
				.nv_dynamic_boost_max = /* ? */,
				.nv_temp_target_min = 75,
				.nv_temp_target_max = 87,
				.nv_tgp_min = 95,              /* the measured nv_base_tgp */
				.nv_tgp_max = /* ? */,
			},
			.dc_data = &(struct power_limits) { /* ... */ },
			.requires_fan_curve = true,
		},
	},
```

**⚠️ Critical warning:** if a `*_max` value is 0, `has_valid_limit()` does **not create the
group at all**:

```c
static bool has_valid_limit(const char *name, const struct power_limits *limits)
{
	u32 limit_value = 0;

	if (!limits)
		return false;

	if (!strcmp(name, ATTR_PPT_PL1_SPL))
		limit_value = limits->ppt_pl1_spl_max;
	else if (!strcmp(name, ATTR_PPT_PL2_SPPT))
		limit_value = limits->ppt_pl2_sppt_max;
	else if (!strcmp(name, ATTR_PPT_PL3_FPPT))
		limit_value = limits->ppt_pl3_fppt_max;
	else if (!strcmp(name, ATTR_PPT_APU_SPPT))
		limit_value = limits->ppt_apu_sppt_max;
	else if (!strcmp(name, ATTR_PPT_PLATFORM_SPPT))
		limit_value = limits->ppt_platform_sppt_max;
	else if (!strcmp(name, ATTR_NV_DYNAMIC_BOOST))
		limit_value = limits->nv_dynamic_boost_max;
	else if (!strcmp(name, ATTR_NV_TEMP_TARGET))
		limit_value = limits->nv_temp_target_max;
	else if (!strcmp(name, ATTR_NV_BASE_TGP) ||
		 !strcmp(name, ATTR_NV_TGP))
		limit_value = limits->nv_tgp_max;

	return limit_value > 0;
}
```

So **if you copy the GU605CX entry as-is, the `ppt_pl3_fppt` directory DISAPPEARS**
(GU605CX has no `ppt_pl3_fppt_max`). On this machine the `ppt_pl3_fppt` directory exists,
i.e. the firmware supports it — it must be in the entry.

Also, if `_min == _max` a write returns `-EINVAL` (`__ROG_TUNABLE_RW`).

**Where the values come from — the accepted method.** The rationale of the `FX517ZR` patch
dated 2026-07-29 (AbdElRahman Soliman) describes exactly this:

> "AC and DC min/max values for ppt_pl1_spl, ppt_pl2_sppt, nv_dynamic_boost and
> nv_temp_target were read from the **sliders in ASUS Armoury Crate's manual
> performance-tuning mode on Windows** for this exact model, since ASUS does not
> publish these limits on the Web.
>
> Tested locally: values now report correctly via 'asusctl armoury list' instead of
> unavailable, and Dynamic Boost via nvidia-powerd measurably raises GPU power limit
> under load, consistent with the 80W base + 25W boost = 105W max TGP in ASUS's own
> spec sheet for this configuration."

The whole patch is 26 lines and touches only `asus-armoury.h`. **This shows how small the
user's "upstream patch" option really is.**

> **From the application's point of view:** this should be added to the phase plan as a
> **new phase**, but `gud` must not depend on it. `gu-core` should handle the `ppt_*` paths
> with "hide if absent" logic (the current plan already says so). If the patch is accepted,
> the PPT sliders will appear by themselves in the Phase 2 GUI.

### 3.5 `asus-armoury` on this machine — the full live dump

```
/sys/class/firmware-attributes/asus-armoury/attributes/
  boot_sound        current_value=0   possible_values=0;1   type=enumeration  ✔
  charge_mode       current_value=50  possible_values=0;1;2 type=enumeration  ⚠ (see below)
  dgpu_disable      current_value=0   possible_values=0;1   type=enumeration  ✔
  gpu_mux_mode      current_value=1   possible_values=0;1   type=enumeration  ✔
  nv_base_tgp       current_value=95                        type=integer      ✔
  nv_dynamic_boost  ENODEV ✘
  nv_temp_target    ENODEV ✘
  nv_tgp            ENODEV ✘
  ppt_pl1_spl       ENODEV ✘
  ppt_pl2_sppt      ENODEV ✘
  ppt_pl3_fppt      ENODEV ✘
  pending_reboot    = 0
```

**Why exactly these five work:** two are `ASUS_ATTR_GROUP_BOOL_RW`, two are enums, one is
`ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO` — **none of them looks at `rog_tunables`**, they read
WMI DSTS directly:

```c
ASUS_ATTR_GROUP_ENUM_INT_RO(charge_mode, "charge_mode", ASUS_WMI_DEVID_CHARGE_MODE, "0;1;2\n",
			    "Show the current mode of charging");
ASUS_ATTR_GROUP_BOOL_RW(boot_sound, "boot_sound", ASUS_WMI_DEVID_BOOT_SOUND,
			"Set the boot POST sound");
ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO(nv_base_tgp, ATTR_NV_BASE_TGP, ASUS_WMI_DEVID_DGPU_BASE_TGP,
				  "Read the base TGP value");
/* ↓ these depend on rog_tunables, they are the ones giving ENODEV: */
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl1_spl,   ATTR_PPT_PL1_SPL,   ASUS_WMI_DEVID_PPT_PL1_SPL,   "Set the CPU slow package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl2_sppt,  ATTR_PPT_PL2_SPPT,  ASUS_WMI_DEVID_PPT_PL2_SPPT,  "Set the CPU fast package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl3_fppt,  ATTR_PPT_PL3_FPPT,  ASUS_WMI_DEVID_PPT_PL3_FPPT,  "Set the CPU fastest package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_dynamic_boost, ATTR_NV_DYNAMIC_BOOST, ASUS_WMI_DEVID_NV_DYN_BOOST,   "Set the Nvidia dynamic boost limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_temp_target,   ATTR_NV_TEMP_TARGET,   ASUS_WMI_DEVID_NV_THERM_TARGET,"Set the Nvidia max thermal limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_tgp,           "nv_tgp",              ASUS_WMI_DEVID_DGPU_SET_TGP,   "Set the additional TGP on top of the base TGP");
```

**The attributes that never appear at all** — they were not created because
`armoury_has_devstate()` found no PRESENCE bit in the firmware (meaning **this machine does
not have that feature**):

```
egpu_connected  egpu_enable  apu_mem  ppt_apu_sppt  ppt_platform_sppt
mcu_powersave   panel_overdrive  panel_hd_mode  screen_auto_brightness  mini_led_mode
```

**⚠️ `charge_mode = 50` — a driver bug/gap (new finding).**
`type=enumeration`, `possible_values=0;1;2`, but `current_value=50` (0x32). The reason:

```c
static int armoury_get_devstate(struct kobj_attribute *attr, u32 *retval, u32 dev_id)
{
	...
	err = asus_wmi_get_devstate_dsts(dev_id, retval);
	...
	/*
	 * asus_wmi_get_devstate_dsts will populate retval with WMI return, but
	 * the true value is expressed when ASUS_WMI_DSTS_PRESENCE_BIT is clear.
	 */
	*retval &= ~ASUS_WMI_DSTS_PRESENCE_BIT;

	return 0;
}
```

Only the PRESENCE bit is masked off; **the raw DSTS value is dumped into sysfs as-is.**
The ASUS ABI document says `1=barrel, 2=USB-C, 3=both` for `charge_mode`; 50 is not in that
set. **`gud`/the GUI must not present `charge_mode` as an enum** — it should show it as a
raw number without interpretation, or not show it at all.

**Sources §3**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.h
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h (the 7.2-rc5 DMI list)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-firmware-attributes
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 — AbdElRahman Soliman, "[PATCH] platform/x86: asus-armoury: add support for FX517ZR", 2026-07-29
- https://api.github.com/repos/torvalds/linux/commits/f72c8ab57927 — "fix only DC tunables being available"
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/20250813165620.1131127-3-benato.denis96@gmail.com/ — the v11 series

---

## 4. The `asus_custom_fan_curve` hwmon — semantics and the 0-255 / percent question

### 4.1 Attribute list and visibility

The hwmon device is registered in `asus-wmi.c:3957`:

```c
	hwmon = devm_hwmon_device_register_with_groups(
		dev, "asus_custom_fan_curve", asus, asus_fan_curve_attr_groups);
```

The attributes (`FAN_CURVE_POINTS = 8`, three fans: CPU=pwm1, GPU=pwm2, MID=pwm3):

```c
static SENSOR_DEVICE_ATTR_RW(pwm1_enable, fan_curve_enable, FAN_CURVE_DEV_CPU);
static SENSOR_DEVICE_ATTR_2_RW(pwm1_auto_point1_temp, fan_curve, FAN_CURVE_DEV_CPU, 0);
... (point2..point8)
static SENSOR_DEVICE_ATTR_2_RW(pwm1_auto_point1_pwm, fan_curve,
				FAN_CURVE_DEV_CPU | FAN_CURVE_PWM_MASK, 0);
... (point2..point8)
/* the same for pwm2 = GPU, pwm3 = MID */
```

Visibility:

```c
static umode_t asus_fan_curve_is_visible(struct kobject *kobj,
					 struct attribute *attr, int idx)
{
	struct device *dev = kobj_to_dev(kobj);
	struct asus_wmi *asus = dev_get_drvdata(dev->parent);

	/*
	 * Check the char instead of casting attr as there are two attr types
	 * involved here (attr1 and attr2)
	 */
	if (asus->cpu_fan_curve_available && attr->name[3] == '1')
		return 0644;

	if (asus->gpu_fan_curve_available && attr->name[3] == '2')
		return 0644;

	if (asus->mid_fan_curve_available && attr->name[3] == '3')
		return 0644;

	return 0;
}
```

**Live on this machine:** `pwm3_*` (the MID fan) is **absent**. The reason is in the boot
log:

```
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
```

`0x00110032 = ASUS_WMI_DEVID_MID_FAN_CURVE`, `-19 = ENODEV`. **This machine has no middle
fan** — the user's finding that "the middle fan is dead" is confirmed, and with a source
log line at that.

The live directory listing (`hwmon7`, `name=asus_custom_fan_curve`):
```
pwm1_enable  pwm1_auto_point1..8_temp  pwm1_auto_point1..8_pwm
pwm2_enable  pwm2_auto_point1..8_temp  pwm2_auto_point1..8_pwm
name  device  power  subsystem  uevent
```
(34 curve attributes + 2 enables. No `pwm3_*`.)

### 4.2 ❌ CONTRADICTION: the `pwmN_enable` semantics are BACKWARDS in the documents

**The existing documents** (`01-donanim-gercekleri.md`, `04-sysfs-haritasi.md`,
`02-yol-haritasi.md`) all say:

> `pwmN_enable` = **2** → the custom curve is in effect. **1** → the firmware's own curve.

**The kernel code says exactly the opposite** (`asus-wmi.c:3678`):

```c
static ssize_t fan_curve_enable_show(struct device *dev,
				     struct device_attribute *attr, char *buf)
{
	struct asus_wmi *asus = dev_get_drvdata(dev);
	struct fan_curve_data *data;
	int out = 2;

	data = fan_curve_attr_select(asus, attr);

	if (data->enabled)
		out = 1;

	return sysfs_emit(buf, "%d\n", out);
}

static ssize_t fan_curve_enable_store(struct device *dev,
				      struct device_attribute *attr,
				      const char *buf, size_t count)
{
	struct asus_wmi *asus = dev_get_drvdata(dev);
	struct fan_curve_data *data;
	int value, err;

	data = fan_curve_attr_select(asus, attr);

	err = kstrtoint(buf, 10, &value);
	if (err < 0)
		return err;

	switch (value) {
	case 1:
		data->enabled = true;
		break;
	case 2:
		data->enabled = false;
		break;
	/*
	 * Auto + reset the fan curve data to defaults. Make it an explicit
	 * option so that users don't accidentally overwrite a set fan curve.
	 */
	case 3:
		err = fan_curve_get_factory_default(asus, data->device_id);
		if (err)
			return err;
		data->enabled = false;
		break;
	default:
		return -EINVAL;
	}

	if (data->enabled) {
		err = fan_curve_write(asus, data);
		if (err)
			return err;
	} else {
		/*
		 * For machines with throttle this is the only way to reset fans
		 * to default mode of operation (does not erase curve data).
		 */
		if (asus->throttle_thermal_policy_dev) {
			err = throttle_thermal_policy_write(asus);
			if (err)
				return err;
		/* Similar is true for laptops with this fan */
		} else if (asus->fan_type == FAN_TYPE_SPEC83) {
			err = asus_fan_set_auto(asus);
			if (err)
				return err;
		} else {
			/* Safeguard against fautly ACPI tables */
			err = fan_curve_get_factory_default(asus, data->device_id);
			if (err)
				return err;
			err = fan_curve_write(asus, data);
			if (err)
				return err;
		}
	}
	return count;
}
```

**The correct table:**

| value | meaning | note |
|---|---|---|
| **1** | **custom curve ON** (`enabled = true`) — the curve is written to the firmware | "manual" in the hwmon standard |
| **2** | **custom curve OFF** — the firmware uses its own curve | "automatic" in the hwmon standard |
| **3** | **re-read** the factory default from the firmware, then turn off | write only; a read never returns 3 |
| anything else | `-EINVAL` | |

This is also what the **hwmon ABI standard** says
(`Documentation/ABI/testing/sysfs-class-hwmon`, raw):

```
What:		/sys/class/hwmon/hwmonX/pwmY_enable
Description:
		Fan speed control method:

		- 0: no fan speed control (i.e. fan at full speed)
		- 1: manual fan speed control enabled (using `pwmY`)
		- 2+: automatic fan speed control enabled

		Check individual chip documentation files for automatic mode
		details.

		RW
```

**Live measurement on this machine (2026-07-31):**

```
/sys/class/hwmon/hwmon7/pwm1_enable = 2
/sys/class/hwmon/hwmon7/pwm2_enable = 2
```

→ **The custom fan curve is currently NOT in effect.** In `04-sysfs-haritasi.md` the same
values were interpreted as "pwm1_enable=2 pwm2_enable=2 → the custom curve is in effect
(profile: custom)"; that interpretation was wrong. The `custom` label had nothing to do
with the fan curve, it was about `platform_profile = custom` from §1.4 — two separate
"custom"s got conflated.

**This explains a lot of things:**
- Why the measured curve values sit **exactly** on the `floor(percent × 255/100)` lattice:
  they are **factory values** that were never edited, as the driver read them from the
  firmware.
- The "fans at 0 RPM when idle" observation is also the firmware curve's behaviour.

### 4.3 ❌ CONTRADICTION + CORRECTION: the 0-255 ↔ percent conversion and the right lattice

**The two conversions in the kernel (raw):**

Reading (firmware → driver cache), `asus-wmi.c:3509`:

```c
static void fan_curve_copy_from_buf(struct fan_curve_data *data, u8 *buf)
{
	int i;

	for (i = 0; i < FAN_CURVE_POINTS; i++) {
		data->temps[i] = buf[i];
	}

	for (i = 0; i < FAN_CURVE_POINTS; i++) {
		data->percents[i] =
			255 * buf[i + FAN_CURVE_POINTS] / 100;
	}
}
```

Writing (driver cache → firmware), `asus-wmi.c:3620`:

```c
static int fan_curve_write(struct asus_wmi *asus,
			   struct fan_curve_data *data)
{
	u32 arg1 = 0, arg2 = 0, arg3 = 0, arg4 = 0;
	u8 *percents = data->percents;
	u8 *temps = data->temps;
	int ret, i, shift = 0;

	if (!data->enabled)
		return 0;

	for (i = 0; i < FAN_CURVE_POINTS / 2; i++) {
		arg1 += (temps[i]) << shift;
		arg2 += (temps[i + 4]) << shift;
		/* Scale to percentage for device */
		arg3 += (100 * percents[i] / 255) << shift;
		arg4 += (100 * percents[i + 4] / 255) << shift;
		shift += 8;
	}

	return asus_wmi_evaluate_method5(ASUS_WMI_METHODID_DEVS,
					 data->device_id,
					 arg1, arg2, arg3, arg4, &ret);
}
```

So:
```
read:   raw  = (255 * pct) / 100      (integer division → floor)
write:  pct  = (100 * raw) / 255      (integer division → floor)
```

**The user's rule `floor(percent × 255 / 100)` is the READ lattice and it is NOT STABLE ON
WRITE.** Computed (over all 101 percent values):

```
number of percent values BROKEN on a round-trip through the floor lattice: 95 / 101
number of percent values BROKEN on a round-trip through the ceil  lattice:  0 / 101
```

So **snapping to the `floor` lattice does NOT prevent the curve from walking downward — it
is the cause of it.**

**The round-trip of the measured CPU curve (values from 04-sysfs-haritasi.md):**

```
raw   2 -> %  0 -> read back   0   (loss 2)
raw  12 -> %  4 -> read back  10   (loss 2)
raw  28 -> % 10 -> read back  25   (loss 3)
raw  45 -> % 17 -> read back  43   (loss 2)
raw  56 -> % 21 -> read back  53   (loss 3)
raw  86 -> % 33 -> read back  84   (loss 2)
raw 112 -> % 43 -> read back 109   (loss 3)
raw 130 -> % 50 -> read back 127   (loss 3)
```

**The GPU curve:**

```
raw   2 -> %  0 -> read back   0   (loss 2)
raw  12 -> %  4 -> read back  10   (loss 2)
raw  28 -> % 10 -> read back  25   (loss 3)
raw  43 -> % 16 -> read back  40   (loss 3)
raw  56 -> % 21 -> read back  53   (loss 3)
raw  81 -> % 31 -> read back  79   (loss 2)
raw 102 -> % 40 -> read back 102   (loss 0)   ← 255*40/100 == 102 divides exactly
raw 117 -> % 45 -> read back 114   (loss 3)
```

**✅ The correct rule: `raw = ceil(percent × 255 / 100)`** — that is, one step above the
floor lattice. Proof of stability (`(100*raw)/255 == percent` for every percent in
0..100):

```
%  1 -> raw   3 -> %  1     (with floor it would be raw 2 -> % 0)
%  5 -> raw  13 -> %  5     (floor: raw 12 -> % 4)
% 11 -> raw  29 -> % 11     (floor: raw 28 -> % 10)
% 18 -> raw  46 -> % 18     (floor: raw 45 -> % 17)
% 22 -> raw  57 -> % 22     (floor: raw 56 -> % 21)
% 34 -> raw  87 -> % 34     (floor: raw 86 -> % 33)
% 44 -> raw 113 -> % 44     (floor: raw 112 -> % 43)
% 51 -> raw 131 -> % 51     (floor: raw 130 -> % 50)
%  0 -> raw   0 -> %  0
% 99 -> raw 253 -> % 99
%100 -> raw 255 -> %100
```

In Rust:

```rust
/// The firmware's unit is percent; sysfs's unit is 0-255.
/// The ceil lattice is round-trip stable, the floor lattice is NOT.
#[inline]
fn percent_to_raw(pct: u8) -> u8 {
    debug_assert!(pct <= 100);
    ((255u32 * pct as u32).div_ceil(100)) as u8
}

/// Exactly the driver's read conversion (for verification).
#[inline]
fn raw_to_percent(raw: u8) -> u8 {
    ((100u32 * raw as u32) / 255) as u8
}
```

**Firm recommendation:** let `gu-core` keep the fan curve in **percent** (0-100, the single
source of truth), convert with `percent_to_raw()` when writing to sysfs and convert back
with `raw_to_percent()` when reading. It should never store the raw value. That makes
"walking downward" mathematically impossible.

### 4.4 ⚠️ The fan-curve read-back does NOT come from the firmware, it comes from the driver cache

```c
static ssize_t fan_curve_show(struct device *dev,
			      struct device_attribute *attr, char *buf)
{
	struct sensor_device_attribute_2 *dev_attr = to_sensor_dev_attr_2(attr);
	struct asus_wmi *asus = dev_get_drvdata(dev);
	struct fan_curve_data *data;
	int value, pwm, index;

	data = fan_curve_attr_2_select(asus, attr);
	pwm = dev_attr->nr & FAN_CURVE_PWM_MASK;
	index = dev_attr->index;

	if (pwm)
		value = data->percents[index];
	else
		value = data->temps[index];

	return sysfs_emit(buf, "%d\n", value);
}
```

→ `data->percents[index]` is the **copy in RAM.** The firmware is never consulted.

**Conclusion: for fan curves, "write, read back, verify" VERIFIES NOTHING.** You read back
exactly the value you wrote; you cannot see what the firmware received. In this area the
**only valid form** of the "verify the effect, not the value" rule that is central to the
user's documents is:
- watch the `fan1_input` / `fan2_input` RPM in the `asus` hwmon, or
- write `pwmN_enable=3` to trigger a **fresh read from the firmware** and compare the
  result (this **turns the curve off** and restores the factory values — beware).

The only read path that reaches the firmware:

```c
static int fan_curve_get_factory_default(struct asus_wmi *asus, u32 fan_dev)
{
	struct fan_curve_data *curves;
	u8 buf[FAN_CURVE_BUF_LEN];
	int err, fan_idx;
	u8 mode = 0;

	if (asus->throttle_thermal_policy_dev)
		mode = asus->throttle_thermal_policy_mode;
	/* DEVID_<C/G>PU_FAN_CURVE is switched for OVERBOOST vs SILENT */
	if (mode == 2)
		mode = 1;
	else if (mode == 1)
		mode = 2;

	err = asus_wmi_evaluate_method_buf(asus->dsts_id, fan_dev, mode, buf,
					   FAN_CURVE_BUF_LEN);
	...
	fan_curve_copy_from_buf(curves, buf);
	return 0;
}
```

> **A detail worth noticing:** the `mode` argument is **swapped** — a `SILENT(2)` query goes
> to the firmware as `1`, an `OVERBOOST(1)` query as `2`. The comment explains why:
> `/* DEVID_<C/G>PU_FAN_CURVE is switched for OVERBOOST vs SILENT */`.
> So in ASUS's firmware the curve indices and the profile indices are **inverted**.
> This has no direct relation to asusd's `SetCurvesToDefaults(Quiet)` → `ENOTSUP` error,
> but if you are going to write per-profile curve management you need to know about this
> swap.

### 4.5 The write protocol — the right order

`fan_curve_store()`:

```c
static ssize_t fan_curve_store(struct device *dev,
			       struct device_attribute *attr, const char *buf,
			       size_t count)
{
	...
	if (pwm)
		data->percents[index] = value;
	else
		data->temps[index] = value;

	/*
	 * Mark as disabled so the user has to explicitly enable to apply a
	 * changed fan curve. This prevents potential lockups from writing out
	 * many changes as one-write-per-change.
	 */
	data->enabled = false;

	return count;
}
```

**Writing even a single point TURNS THE CURVE OFF.** The correct order:

```
1. write the 16 values (8 temp + 8 pwm), order does not matter — they all go into the
   cache, none of them reaches the firmware, and every write sets enabled=false
2. write pwmN_enable = 1   → fan_curve_write() runs and all 8 points go to the
                             firmware in a SINGLE WMI call
3. verify the EFFECT by watching the fanN_input RPM
```

And **repeat step 2 after a profile change** (§2.3).

`fan_curve_write()` uses four 32-bit arguments, each a 4-byte pack:

```
arg1 = temps[0] | temps[1]<<8 | temps[2]<<16 | temps[3]<<24
arg2 = temps[4] | temps[5]<<8 | temps[6]<<16 | temps[7]<<24
arg3 = pct[0]   | pct[1]<<8   | pct[2]<<16   | pct[3]<<24      (pct = 100*raw/255)
arg4 = pct[4]   | pct[5]<<8   | pct[6]<<16   | pct[7]<<24
```
→ `ASUS_WMI_METHODID_DEVS(device_id, arg1, arg2, arg3, arg4)`.
`FAN_CURVE_BUF_LEN = 32` (the read buffer: 8 temp + 8 pct + padding).

### 4.6 Temperatures and safety

The kernel does **no validation at all** — apart from `kstrtou8` there is no bounds check.
A decreasing temperature sequence, an inverted curve, all of it is accepted. The finding in
`01-donanim-gercekleri.md` that "the firmware does not reject a folded curve, it reads it
as nonsense" holds on the kernel side too: **the only protection will be the one in your
application.**

G-Helper's minimum-duty rule above 70 °C (`(temperature − 70) × 1.2` percent) must be
implemented in `gu-core` — there is no equivalent in the kernel.

**Sources §4**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c (lines 3507–4002: the "Custom fan curves" section)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-hwmon
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/hwmon/sysfs-interface.rst

---

## 5. 🏗 Watching sysfs — ARCHITECTURAL DECISION (verified from the code)

This section closes the open question in §8 of `00-STRATEGY.md` ("gud's re-imposition
period: a fixed interval, or only on an inotify event?").

### 5.1 The basis: `kernfs_notify()` — poll and inotify are fed from the SAME source

`fs/kernfs/file.c:985`:

```c
void kernfs_notify(struct kernfs_node *kn)
{
	static DECLARE_WORK(kernfs_notify_work, kernfs_notify_workfn);
	unsigned long flags;
	struct kernfs_open_node *on;

	if (WARN_ON(kernfs_type(kn) != KERNFS_FILE))
		return;

	/* kick poll immediately */
	rcu_read_lock();
	on = rcu_dereference(kn->attr.open);
	if (on) {
		atomic_inc(&on->event);
		wake_up_interruptible(&on->poll);
	}
	rcu_read_unlock();

	/* schedule work to kick fsnotify */
	spin_lock_irqsave(&kernfs_notify_lock, flags);
	if (!kn->attr.notify_next) {
		kernfs_get(kn);
		kn->attr.notify_next = kernfs_notify_list;
		kernfs_notify_list = kn;
		schedule_work(&kernfs_notify_work);
	}
	spin_unlock_irqrestore(&kernfs_notify_lock, flags);
}
```

The fsnotify side (`kernfs_notify_workfn`):

```c
		/*
		 * We want fsnotify_modify() on @kn but as the
		 * modifications aren't originating from userland don't
		 * have the matching @file available.  Look up the inodes
		 * and generate the events manually.
		 */
		inode = ilookup(info->sb, kernfs_ino(kn));
		...
			fsnotify(FS_MODIFY | FS_EVENT_ON_CHILD,
				 inode, FSNOTIFY_EVENT_INODE,
				 p_inode, &name, inode, 0);
```

**The answers:**

- **Does inotify WORK on sysfs? YES** — but only `IN_MODIFY`, and only when the driver
  calls `sysfs_notify()`. It arrives because the driver announced it, not because the file
  content "changed". For an attribute that does not announce, **no inotify event arrives at
  all** even when its value changes.
- **Does poll()/select() WORK? YES** — from the same `kernfs_notify()` call, but
  **immediately** (without going through the workqueue). Therefore **poll() has lower
  latency than inotify.**
- Both depend on the same precondition: the driver calling `sysfs_notify()`.

`kernfs_generic_poll()` — the comment above it is the kernel's own usage instruction,
verbatim:

```c
/*
 * ...
 * the content and then you use 'poll' or 'select' to wait for
 * the content to change.  When the content changes (assuming the
 * manager for the kobject supports notification), poll will
 * return EPOLLERR|EPOLLPRI, and select will return the fd whether
 * it is waiting for read, write, or exceptions.
 * Once poll/select indicates that the value has changed, you
 * need to close and re-open the file, or seek to 0 and read again.
 * Reminder: this only works for attributes which actively support
 * it, and it is not possible to test an attribute from userspace
 * to see if it supports poll (Neither 'poll' nor 'select' return
 * an appropriate error code).  When in doubt, set a suitable timeout value.
 */
__poll_t kernfs_generic_poll(struct kernfs_open_file *of, poll_table *wait)
{
	struct kernfs_open_node *on = of_on(of);

	poll_wait(of->file, &on->poll, wait);

	if (of->event != atomic_read(&on->event))
		return DEFAULT_POLLMASK|EPOLLERR|EPOLLPRI;

	return DEFAULT_POLLMASK;
}
```

**Usage rules (in the kernel's own words):**
1. Wait for `EPOLLPRI` (+ `EPOLLERR`), not `EPOLLIN`.
2. After an event arrives, either close and reopen the file, or `lseek(fd, 0, SEEK_SET)` +
   read again. **If you do not read, `of->event` is not updated and poll spins forever.**
3. **You cannot tell from userspace whether an attribute supports poll** — no error is
   returned, it simply never wakes. **So put a timeout on every poll.**

**Idle poll test on this machine (2026-07-31, read-only, 0.4 s timeout):**

```
/sys/firmware/acpi/platform_profile                         deger='custom'  epoll -> []  (timeout)
/sys/class/platform-profile/platform-profile-0/profile      deger='quiet'   epoll -> []  (timeout)
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy   deger='2'       epoll -> []  (timeout)
/sys/class/hwmon/hwmon7/pwm1_enable                         deger='2'       epoll -> []  (timeout)
/sys/class/power_supply/ACAD/online                         deger='1'       epoll -> []  (timeout)
/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference  deger='power'  epoll -> []  (timeout)
```

→ No spurious wake-ups anywhere; `of->event` is synchronised correctly on open.

### 5.2 The `sysfs_notify()` call sites — ALL of the relevant ones

**`drivers/acpi/platform_profile.c`:**

| function | what it announces |
|---|---|
| `profile_store()` (write to the class node) | `sysfs_notify(acpi_kobj, NULL, "platform_profile")` **the aggregate node only** |
| `_notify_class_profile()` | `sysfs_notify(&handler->dev.kobj, NULL, "profile")` **+** `kobject_uevent(&handler->dev.kobj, KOBJ_CHANGE)` |
| `platform_profile_store()` (write to the aggregate node) | `_store_and_notify()` → `_notify_class_profile()` for every device, then `sysfs_notify(acpi_kobj, ..., "platform_profile")` |
| `platform_profile_notify(dev)` (the exported API) | `_notify_class_profile()` + `sysfs_notify(acpi_kobj, ...)` |
| `platform_profile_cycle()` | `_store_and_notify()` on every device + `sysfs_notify(acpi_kobj, ...)` |
| `platform_profile_register()` / `_remove()` | `sysfs_notify(acpi_kobj, ..., "platform_profile")` |

**`drivers/platform/x86/asus-wmi.c`** — the full list of attributes that call
`sysfs_notify` (with line numbers):

```
 824  dgpu_disable
 896  egpu_enable
 990  gpu_mux_mode
1147  ppt_pl2_sppt
1192  ppt_pl1_spl
1236  ppt_fpu_sppt
1281  ppt_apu_sppt
1326  ppt_platform_sppt
1371  nv_dynamic_boost
1416  nv_temp_target
1516  mcu_powersave
2603  panel_od
2654  boot_sound
2747  mini_led_mode
3427  (fan_boost_mode)
4031  throttle_thermal_policy      ← inside throttle_thermal_policy_write()
```
(7.2-rc5 adds `keystone` to this as well.)

**`drivers/platform/x86/asus-armoury.c`:** `sysfs_notify(kobj, NULL, attr->attr.name)` in
`armoury_attr_uint_store()` and a few special store functions — meaning
**asus-armoury attributes only announce when they are WRITTEN**, not when they change from
outside. They are useless for monitoring.

**Things that DO NOT announce, and therefore cannot be watched with poll/inotify:**

```
asus_custom_fan_curve/*        (including pwmN_enable — no sysfs_notify at all)
asus hwmon fanN_input          (RPM — periodic reading is mandatory)
cpufreq/energy_performance_preference
powercap/intel-rapl:*/constraint_*_power_limit_uw
/sys/class/platform-profile/*/choices
```

> ⚠️ **EPP cannot be watched.** There is **no** event-based solution for pitfall 3b in
> `00-STRATEGY.md` ("asusd reverts EPP"). The only way is to **read EPP back +250 ms and
> +2 s after** a profile-change notification arrives — which is exactly what the strategy
> document already anticipated. This research confirms that decision: **there is no other
> way.**

### 5.3 🔑 THE WAKE-UP MATRIX — which write path announces which node

There are four write paths. Derived by tracing the code (v7.1):

| write path | `acpi/platform_profile` | class `…/profile` | `throttle_thermal_policy` | udev `KOBJ_CHANGE` |
|---|:---:|:---:|:---:|:---:|
| **A.** write to the class node<br>`echo quiet > /sys/class/platform-profile/platform-profile-N/profile` | ✅ | **❌** | ✅ | **❌** |
| **B.** write to the aggregate node<br>`echo balanced > /sys/firmware/acpi/platform_profile` (ppd, asusd) | ✅ | ✅ | ✅ | ✅ |
| **C.** the Fn key (0xae/0x99) → `platform_profile_cycle()` | ✅ | ✅ | ✅ | ✅ |
| **D.** write to the `throttle_thermal_policy` node | ✅ | ✅ | ✅ | ✅ |

**The chains:**

```
A: profile_store()
     → _store_class_profile() → asus_wmi_platform_profile_set()
         → throttle_thermal_policy_write() → sysfs_notify(ttp)          ✅
     → sysfs_notify(acpi_kobj, "platform_profile")                      ✅
     (does not announce its own 'profile' attribute, emits no uevent)   ❌ ❌

B: platform_profile_store()
     → for every device: _store_and_notify()
         → _store_class_profile() → ... → sysfs_notify(ttp)             ✅
         → _notify_class_profile() → sysfs_notify(profile)              ✅
                                   → kobject_uevent(KOBJ_CHANGE)        ✅
     → sysfs_notify(acpi_kobj, "platform_profile")                      ✅

C: platform_profile_cycle()  → the same last two steps as B            ✅✅✅✅

D: throttle_thermal_policy_store()
     → throttle_thermal_policy_write() → sysfs_notify(ttp)              ✅
     → platform_profile_notify(asus->ppdev)
         → _notify_class_profile() → sysfs_notify(profile) + uevent     ✅ ✅
         → sysfs_notify(acpi_kobj, "platform_profile")                  ✅
```

**This is how the asymmetry on path A looks in the kernel code** (`profile_store`, lines
203–222):

```c
static ssize_t profile_store(struct device *dev,
			     struct device_attribute *attr,
			     const char *buf, size_t count)
{
	int index, ret;

	index = sysfs_match_string(profile_names, buf);
	if (index < 0)
		return -EINVAL;

	scoped_cond_guard(mutex_intr, return -ERESTARTSYS, &profile_lock) {
		ret = _store_class_profile(dev, &index);
		if (ret)
			return ret;
	}

	sysfs_notify(acpi_kobj, NULL, "platform_profile");   /* ← the AGGREGATE node only */

	return count;
}
```

The `_notify_class_profile(dev, NULL)` call is **missing.** It is probably a kernel bug (or
deliberate, on a "do not announce your own write to yourself" logic), but the consequence
is this:

> **Path A is the path used by `gud` and by `asus-profil-oto`.** So if `gud` watches the
> class node it writes to itself, it **does not see its own write** — that is good (no
> feedback loop) — but it **also does not see another process writing to the same node** —
> and that is bad.

### 5.4 📌 DECISION: how `gud` should learn about profile changes

**Primary monitoring point: `/sys/firmware/acpi/platform_profile`, `poll(POLLPRI)`.**

Rationale:
- **It is woken on all four of the four write paths** (it is the only node with this
  property, together with `throttle_thermal_policy`).
- It is **independent** of `CONFIG_ASUS_WMI_DEPRECATED_ATTRS` and there is no plan to
  remove it.
- It is independent of the number of providers and has no index-shift problem — **its path
  is fixed.**
- **Do not use its value** (it says `custom`); use it only as a trigger.

**What to do after waking:**
```
1. lseek(fd, 0, SEEK_SET); read(fd)     ← mandatory, otherwise poll never wakes again
2. RE-RESOLVE the platform-profile-* directories by name=asus-wmi (the index may have shifted)
3. read the real profile from the class node
4. if throttle_thermal_policy exists, confirm the effect (0/1/2)
5. read EPP back; read it again +250 ms and +2 s later (pitfall 3b)
6. re-impose if ownership was violated
```

**Secondary: `throttle_thermal_policy`, `poll(POLLPRI)`** — it wakes on the same four paths
**and** its value is meaningful (0/1/2, effect confirmation). But:
- if `CONFIG_ASUS_WMI_DEPRECATED_ATTRS` is turned off **the file does not exist at all**;
- `throttle_thermal_policy_write()` **ignores the firmware error** while firing the
  notification, so "I woke up" ≠ "it changed".
→ **Use it if present, give up silently if not.** Never make it your only anchor.

**Tertiary: udev, `SUBSYSTEM=="platform-profile", ACTION=="change"`.** It works — the class
device is a real udev device:

```
$ udevadm info /sys/class/platform-profile/platform-profile-0
P: /devices/platform/asus-nb-wmi/platform-profile/platform-profile-0
M: platform-profile-0
U: platform-profile
E: DEVPATH=/devices/platform/asus-nb-wmi/platform-profile/platform-profile-0
E: SUBSYSTEM=platform-profile
E: DMI_VENDOR=ASUS
E: DMI_FAMILY=ROG Zephyrus G16

$ udevadm info -a -p /sys/class/platform-profile/platform-profile-0
  looking at device '/devices/platform/asus-nb-wmi/platform-profile/platform-profile-0':
    KERNEL=="platform-profile-0"
    SUBSYSTEM=="platform-profile"
    DRIVER==""
    ATTR{choices}=="quiet balanced performance"
    ATTR{name}=="asus-wmi"
    ATTR{profile}=="quiet"
```

**But it misses path A** (❌ in the matrix) → not sufficient on its own. udev is required
anyway for AC/DC events (`SUBSYSTEM=="power_supply", KERNEL=="ACAD"`), and it can be used
as an **addition** for the profile.

**What not to use:**
- ❌ Watching the class node's own `profile` attribute — it misses path A.
- ❌ Periodic polling alone — unnecessary, there is an event mechanism.
- ❌ `inotify` — it works, but it has two disadvantages against poll: (a) workqueue latency,
  (b) the watch has to be re-established because the `platform-profile-N` path moves
  around. `asusd` does this and **that is why it races** (§5.5).

**Is periodic re-imposition needed? YES, but a small one.** Because:
- EPP never announces anything → §5.2;
- the fan curve's `enabled` flag never announces anything and **is reset on every profile
  change** → §2.3;
- `throttle_thermal_policy_write()` swallows the error → the write may have silently
  dropped.

**Recommended (`INFERENCE`, to be tuned by measurement):** an event-driven main loop + two
confirmation reads **+250 ms / +2 s** after the event (the `Reverted` design in the strategy
document) + a **low-frequency 30 s "watch" sweep** (EPP, fan `enabled`, RAPL, charge limit).
A fixed 1 s poll is unnecessary and an enemy of battery life.

### 5.5 What asusd does today — and why it races

The `asusctl` source (`rog-platform/src/macros.rs`):

```rust
concat_idents::concat_idents!(fn_name = monitor_, $attr_name {
    pub fn fn_name(&self) -> Result<inotify::Inotify> {
        ...
        let inotify = inotify::Inotify::init()?;
        inotify.watches().add(path, inotify::WatchMask::MODIFY)
        ...
        return Ok(inotify);
```

`asusd/src/lib.rs`, the `task_watch_item!` macro:

```rust
watch.into_event_stream(&mut buffer).unwrap().for_each(|_| async {
    if let Ok(value) = ctrl.$name() {          // get the new value from the zbus method
        if ctrl.config.lock().await.$name != value {
            log::debug!("{} was changed to {} externally", $name_str, value);
            ...
```

→ **`inotify` + `WatchMask::MODIFY`.** The user's finding that "asusd watches the profile
node with inotify" is **confirmed** (from the source code).

There is also this comment in `asusd/src/ctrl_platform.rs` (around line 676):
```
// platform profile watcher, otherwise the watcher races us and reads
```
→ The developer himself knows there is a race. And line 474:
```
// TODO: watch for external changes
```

**The lesson for your application:** asusd's `watch_platform_profile changed` → re-apply
EPP behaviour (pitfall 3b) comes exactly from this inotify stream. `gud` must **not
imitate** this behaviour; the decision to disable asusd with
`platform_profile_linked_epp: false` (strategy Phase 1) is right.

### 5.6 A ready-made code skeleton (Rust, for `gu-core`)

```rust
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsRawFd;

/// Watches the aggregate ACPI node as a trigger.
/// DO NOT USE ITS VALUE - on this machine it almost always returns "custom" (see §1.4).
/// It is woken on all four of the four write paths (see the matrix in §5.3).
pub struct ProfileTrigger {
    f: File,
    buffer: [u8; 64],
}

impl ProfileTrigger {
    pub fn open() -> std::io::Result<Self> {
        let mut f = File::open("/sys/firmware/acpi/platform_profile")?;
        let mut buffer = [0u8; 64];
        // the open-time read: synchronise of->event
        let _ = f.read(&mut buffer)?;
        Ok(Self { f, buffer })
    }

    /// Waits for EPOLLPRI. Returns: true = an event arrived, false = timeout.
    /// A TIMEOUT IS MANDATORY: the kernel does not tell userspace whether an
    /// attribute supports poll (see the kernfs_generic_poll comment).
    pub fn wait(&mut self, timeout_ms: i32) -> std::io::Result<bool> {
        let mut pfd = libc::pollfd {
            fd: self.f.as_raw_fd(),
            events: libc::POLLPRI | libc::POLLERR,
            revents: 0,
        };
        let n = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if n == 0 {
            return Ok(false);
        }
        // MANDATORY: rewind + read, otherwise poll never wakes again
        self.f.seek(SeekFrom::Start(0))?;
        let _ = self.f.read(&mut self.buffer)?;
        Ok(true)
    }
}
```

**Sources §5**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/fs/kernfs/file.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/acpi/platform_profile.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/macros.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/lib.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/ctrl_platform.rs

---

## 6. Userspace access to WMI — is there a `/dev/wmi-*`?

### 6.1 The conclusion first: the user's measurement is CORRECT, no such interface exists for ASUS

```
$ ls -la /dev/wmi*
zsh: no matches found: /dev/wmi*
```

And this is **not a fault, it is by design.** None of the ASUS drivers has a `miscdevice`.

### 6.2 EVERYTHING the WMI bus gives to userspace

`Documentation/ABI/testing/sysfs-bus-wmi` (v7.1) — the **entire** file:

```
What:		/sys/bus/wmi/devices/.../driver_override
Date:		February 2024
Contact:	Armin Wolf <W_Armin@gmx.de>
Description:
		This file allows the driver for a device to be specified which
		will override standard ID table matching.
		When specified, only a driver with a name matching the value
		written to driver_override will have an opportunity to bind
		to the device.
		...
		This also allows devices to opt-out of driver binding using a
		driver_override name such as "none".

What:		/sys/bus/wmi/devices/.../modalias
Description:	Format: wmi:XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX.

What:		/sys/bus/wmi/devices/.../guid
Description:	This file contains the GUID used to match WMI devices to
		compatible WMI drivers.

What:		/sys/bus/wmi/devices/.../object_id
Description:	This file contains the WMI object ID used internally to construct
		the ACPI method names used by non-event WMI devices. It contains
		two ASCII letters.

What:		/sys/bus/wmi/devices/.../notify_id
Description:	This file contains the WMI notify ID used internally to map ACPI
		events to WMI event devices. It contains two ASCII letters.

What:		/sys/bus/wmi/devices/.../instance_count
Description:	This file contains the number of WMI object instances being
		present on a given WMI device.

What:		/sys/bus/wmi/devices/.../expensive
Description:	This file contains a boolean flag signaling if interacting with
		the given WMI device will consume significant CPU resources.

What:		/sys/bus/wmi/devices/.../setable
Description:	This file contains a boolean flags signaling the data block
		associated with the given WMI device is writable.
```

**That is all of it.** There is no method-call file and no data-block read/write file.
The code side agrees — all the sysfs attributes in `drivers/platform/wmi/core.c`:

```c
static DEVICE_ATTR_RO(modalias);
static DEVICE_ATTR_RO(guid);
static DEVICE_ATTR_RO(instance_count);
static DEVICE_ATTR_RO(expensive);
static DEVICE_ATTR_RO(notify_id);
static DEVICE_ATTR_RO(object_id);
static DEVICE_ATTR_RO(setable);
```

**Every one of them is `_RO`.** All the method-invocation APIs are `EXPORT_SYMBOL_GPL` —
i.e. **in-kernel only**:

```c
EXPORT_SYMBOL_GPL(wmi_instance_count);
EXPORT_SYMBOL_GPL(wmidev_instance_count);
EXPORT_SYMBOL_GPL(wmi_evaluate_method);
EXPORT_SYMBOL_GPL(wmidev_evaluate_method);
EXPORT_SYMBOL_GPL(wmidev_invoke_method);
EXPORT_SYMBOL_GPL(wmidev_invoke_procedure);
EXPORT_SYMBOL_GPL(wmi_query_block);
EXPORT_SYMBOL_GPL(wmidev_block_query);
EXPORT_SYMBOL_GPL(wmidev_query_block);
EXPORT_SYMBOL_GPL(wmi_set_block);
EXPORT_SYMBOL_GPL(wmidev_block_set);
EXPORT_SYMBOL_GPL(wmidev_set_block);
EXPORT_SYMBOL_GPL(wmi_install_notify_handler);
EXPORT_SYMBOL_GPL(wmi_remove_notify_handler);
EXPORT_SYMBOL_GPL(wmi_has_guid);
EXPORT_SYMBOL_GPL(wmi_get_acpi_device_uid);
```

### 6.3 Comparison: how Dell does it (and why ASUS does not)

`/dev/wmi-*` char devices are **not a general property of the WMI bus**, they are a
driver-specific choice. `drivers/platform/x86/dell/dell-smbios-wmi.c`:

```c
#include <linux/miscdevice.h>

struct wmi_smbios_priv {
	...
	struct miscdevice char_dev;
	...
};

static long dell_smbios_wmi_do_ioctl(struct wmi_smbios_priv *priv, ...)
{
	...
	if (dell_smbios_call_filter(&priv->wdev->dev, &priv->buf->std)) {
	...
}

static long dell_smbios_wmi_ioctl(struct file *filp, unsigned int cmd, unsigned long arg)
{
	...
}

static const struct file_operations dell_smbios_wmi_fops = {
	...
	.unlocked_ioctl	= dell_smbios_wmi_ioctl,
	.compat_ioctl	= compat_ptr_ioctl,
};

	ret = misc_register(&priv->char_dev);
```

**The critical point is `dell_smbios_call_filter()`** — Dell does **not** give userspace
free calls, it runs them through a whitelist. So saying "let ASUS do the same" means
designing a filter for ASUS too; upstream does not accept that easily, on security grounds.

The `wmi-bmof` driver (loaded on this machine) only exposes the **BMOF binary blob** for
reading (`/sys/bus/wmi/devices/05901221-.../bmof`); it does not call methods:

```
Documentation/wmi/driver-development-guide.rst:
  The ``wmi-bmof`` driver exposes this information to userspace, see
  Documentation/wmi/devices/wmi-bmof.rst.
  In order to retrieve the decoded Binary MOF information, use the following
  command (requires root):
    ./bmf2mof /sys/bus/wmi/devices/05901221-D566-11D1-B2F0-00A0C9062910[-X]/bmof
```

> **This is an opportunity:** the BMOF blob is the **machine-readable description of the
> firmware's WMI method signatures.** The user decoded the DSDT by hand; BMOF can give more
> structured information than that (method names, parameter types, class names). It is
> decoded with the `bmfdec` / `bmf2mof` tools. **A second source for verifying/completing
> the DSDT analysis.**

### 6.4 The WMI devices on this machine (live)

```
$ ls /sys/bus/wmi/devices/
05901221-D566-11D1-B2F0-00A0C9062910-3      ← BMOF data blob
05901221-D566-11D1-B2F0-00A0C9062910-5      ← BMOF data blob
05901221-D566-11D1-B2F0-00A0C9062910-8      ← BMOF data blob
0B3CBB35-E3C2-45ED-91C2-4C5A6D195D1C-7      ← ASUS_NB_WMI_EVENT_GUID (asus-armoury alias)
1F13AB7F-6220-4210-8F8E-8BB5E71EE969-4
2BC49DEF-7B15-4F05-8BB7-EE37B9547C0B-1
603E9613-EF25-4338-A3D0-C46177516DB7-0
97845ED0-4E6D-11DE-8A39-0800200C9A66-6      ← ASUS_WMI_MGMT_GUID (DEVS/DSTS live here)
A6FEA33E-DABF-46F5-BFC8-460D961BEC9F-2

$ modinfo wmi | head -2
filename: /lib/modules/7.1.5-1-cachyos/kernel/drivers/platform/wmi/wmi.ko.zst
author:   Carlos Corbacho
```

> **A naming note:** the `-N` suffix in the device names is the **new** naming scheme.
> If `CONFIG_ACPI_WMI_LEGACY_DEVICE_NAMES` is off (as it is on this machine) the instance
> index is appended to the GUID. The Kconfig text:
> ```
> config ACPI_WMI_LEGACY_DEVICE_NAMES
> 	bool "Use legacy WMI device naming scheme"
> 	help
> 	  Say Y here to force the WMI driver core to use the old WMI device naming
> 	  scheme when creating WMI devices. Doing so might be necessary for some
> 	  userspace applications but will cause the registration of WMI devices with
> 	  the same GUID to fail in some corner cases.
> ```
> **Your application must not hard-code GUID paths** — this suffix depends on the
> distribution's configuration.

### 6.5 The only real door: `driver_override` + your own module

`driver_override` (added in February 2024) lets you bind a WMI device to **a module you
write yourself**:

```bash
echo gu-wmi > /sys/bus/wmi/devices/97845ED0-4E6D-11DE-8A39-0800200C9A66-6/driver_override
```

But you still have to write the module (out-of-tree, DKMS, secure-boot signing...). This
does not change the **"out of scope" decision in §0 of `00-STRATEGY.md`** — it only shows
where the door is.

**CONCLUSIVE RESULT:** the finding in `01-donanim-gercekleri.md`

> "The ASUS WMI Management GUID `97845ED0-...` shows up in sysfs but the node has no
> method-call file, no char device and no bound driver."

is **exactly confirmed from the code and the ABI document.** It is true that `asus-wmi` is
bound (the module is loaded, `asus_wmi` is used by `hid_asus`+`asus_armoury`+`asus_nb_wmi`)
— if what was meant is "there is no interface callable from userspace", then it is correct.

**Sources §6**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-bus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/core.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Kconfig
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Makefile
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/dell/dell-smbios-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/driver-development-guide.rst
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/devices/wmi-bmof.rst

---

## 7. The 2026 patches — those that landed and those on their way

### 7.1 `asus-wmi.c` commits in 2026 (mainline, master branch)

| commit | date | title |
|---|---|---|
| `78bf392ba77d` | 2026-07-10 | **asus-wmi: temporarily revert to setting a charge limit** |
| `711104ab5ed5` | 2026-06-10 | asus-wmi: add keystone dongle support |
| `8d95d1f4aa5c` | 2026-03-02 | asus-wmi: fix screenpad brightness range |
| `130d29c5627c` | 2026-03-02 | asus-wmi: adjust screenpad power/brightness handling |
| `186bf9031666` | 2026-03-04 | **asus-wmi: do not enforce a battery charge threshold** |
| `85cd4fbf5669` | 2026-01-31 | platform: x86: remove unnecessary module_init/exit() functions |
| `bf4afc53b77a` | 2026-02-22 | Convert 'alloc_obj' family to new default GFP_KERNEL argument |
| `69050f8d6d07` | 2026-02-21 | treewide: Replace kmalloc with kmalloc_obj |
| `7525566abd36` | 2026-01-22 | asus-wmi: add keyboard brightness event handler |
| `fac55d29581f` | 2026-01-22 | **asus-wmi: Add support for multiple kbd led handlers** |
| `f7fffd2e3f92` | 2026-01-02 | asus-wmi: fix sending OOBE at probe |

`asus-armoury.c` in 2026: only `d2d2e7c8fb37` (the mini-LED MODE2 fix, 2026-05-17) and the
two treewide alloc conversions. **There is NO difference in `asus-armoury.c` between v7.1
and 7.2-rc5.**

### 7.2 ⚠️ A REGRESSION RISK ARRIVING IN 7.2 — the charge limit

This one concerns the application **directly**.

**The behaviour in 7.1 (`asus-wmi.c` v7.1, `asus_wmi_battery_add`):**

```c
	/*
	 * ... platforms retains it, therefore signal the threshold as unknown
	 * until user explicitly sets it to a new value.
	 */
	charge_end_threshold = -1;
```
```c
static ssize_t charge_control_end_threshold_show(struct device *device,
						 struct device_attribute *attr, char *buf)
{
	if ((charge_end_threshold >= 0) && (charge_end_threshold <= 100))
		return sysfs_emit(buf, "%d\n", charge_end_threshold);

	return -ENODATA;
}
```

→ The kernel writes **nothing at all** to the EC at boot; until the user writes something,
a read gives `-ENODATA`. On this machine it reads `80` because **asusd** writes it.

The rationale of commit `186bf9031666` (2026-03-04, Denis Benato):
> "Users are complaining for the battery limit being reset at 100% during the boot
> process while the general consensus appears to not apply unsolicited hardware
> changes, therefore stop resetting the battery charge limit at boot and return
> -ENODATA on charge_end_threshold to signal for an unknown limit."

**It was REVERTED in 7.2 (master)** — commit `78bf392ba77d` (2026-07-10):

```c
	 * platforms retains it.
	 *
	 * Setting a negative value would signal the threshold as unknown
	 * until user explicitly sets it to a new value, however to avoid
	 * regressing userspace, we initialize it to a value of 100.
	 */
	charge_end_threshold = 100;
	ret = asus_wmi_set_devstate(ASUS_WMI_DEVID_RSOC, charge_end_threshold, &rv);
	if (ret) {
		pr_err("Failed to reset battery charge threshold\n");
		goto asus_wmi_battery_add_err;
	}

	if (rv != 1) {
		pr_err("Error in battery charge threshold reset\n");
		ret = -EIO;
		goto asus_wmi_battery_add_err;
	}
```

The rationale:
> "A userspace regression has been observed leaving the battery charging threshold
> unconfigured, so while the fix is being shipped revert the change keeping the
> infrastructure in place to return to the preferred behaviour as soon as it's
> appropriate to do."
> `Fixes: 186bf9031666`
> Link: https://gitlab.freedesktop.org/upower/upower/-/work_items/347

**→ Once you move to 7.2, `100` will be forcibly written to the EC on every boot.** If
`gud` is going to manage the charge limit it **must re-impose it at boot**, and reading
`charge_control_end_threshold` will now give `100` instead of `-ENODATA`. The difference
between these two can trigger `gu-core`'s `Outcome::Reverted` logic — **a version check is
mandatory.**

There is also `upower`'s work item 347, a pending fix; the behaviour may change again in
7.3. **Branch this area by version, do not assume it is fixed.**

### 7.3 Patches pending on lore/marc in 2026 (as of 2026-07-31)

A sweep of the `linux-kernel` list via `marc.info` (lore is behind Anubis):

| date | subject | author |
|---|---|---|
| 2026-07-29 | `[PATCH] platform/x86: asus-armoury: add support for FX517ZR` | AbdElRahman Soliman |
| 2026-07-28 | `[PATCH 0/2] platform/x86: asus-armoury: add Whisper Mode support` | Marco Scardovi |
| 2026-07-27 | `[PATCH v3 1/3] HID: asus: export asus_hid_fnlock_*` | (discussion: Denis Benato, Ilpo Järvinen) |
| 2026-07-18 | `[PATCH v7 1/3] firmware: Move firmware attributes ...` | Derek J. Clark |
| 2026-07-13 | `[PATCH v6 0/3] firmware: Add ...` | Derek J. Clark |
| 2026-07-10 | `[GIT PULL] platform-drivers-x86 for v7.2-2` | Ilpo Järvinen |
| 2026-07-07 | `[PATCH v4 1/2] asus-armoury: fix Use-After-Free ... in driver init` | Marco Scardovi |
| 2026-07-07 | `[PATCH v4 2/2] asus-armoury: use cleanup ...` | Marco Scardovi |
| 2026-07-07 | `[PATCH] asus-armoury: update power ... / Add power limits ...` (several) | various |
| 2026-07-05 | `[PATCH] platform/x86: asus-armoury: add support for H...` | Flávio Barroso |

**🔎 The most interesting one: Whisper Mode.** From Marco Scardovi's series of 2026-07-28
(NeuroMarshal's reverse engineering + firmware trace analysis):

```
1. ASUS_WMI_DEVID_WHISPER_MODE   (0x0012007A):
   - Controls the BIOS-level Whisper Mode acoustic profile toggle (read/write boolean).

2. ASUS_WMI_DEVID_WHISPER_ENABLE (0x00090022):
   - Enables or disables Dynamic Whisper acoustic regulation (read/write boolean).

3. ASUS_WMI_DEVID_WHISPER_STATUS (0x00090023):
   - Reports status and allows runtime control over Dynamic Whisper state (read/write boolean).
```

Hans de Goede's objection and Scardovi's reply (summarised):
> **Hans:** "I wonder how this interacts with the platform_profile stuff? ... Note the
> platform_profile API is extensible. To me it seems more logical to expose this as a
> whisper mode platform-profile?"
>
> **Scardovi:** "In ASUS laptops, where present, Whisper Mode operates as an independent
> boolean toggle/feature controlling fan acoustic target limits in firmware/EC, rather
> than acting as a global thermal profile. Setting WHISPER_MODE or WHISPER_ENABLE via
> WMI sends a direct call to the EC/BIOS, which adjusts acoustic thresholds internally
> **without altering the active platform_profile state (throttle_thermal_policy)** in
> asus-wmi. IIRC on Windows it even permits to 'hear' the ambient to make the fans run
> in a way to blend with the ambient noise."

**→ A concrete action for the user:** search the DSDT dump for the `0x0012007A`,
`0x00090022`, `0x00090023` bodies. If they are there, it means GU606AX has **an acoustic
control that is independent of the Quiet profile and, on top of that, better**, and it
becomes usable once this patch is merged. Whether the user's "25 of the 63 device IDs are
real" analysis includes these three IDs — that needs checking.

**Other:** the `firmware: Move firmware attributes ...` series (Derek J. Clark, now at v7)
moves `firmware_attributes_class` — it may affect `asus-armoury`'s sysfs path
(`/sys/class/firmware-attributes/`). **To be followed.**

### 7.4 A structural change: the WMI core moved

`drivers/platform/x86/wmi.c` **no longer exists.** Its new home:

```
drivers/platform/wmi/Makefile:
  wmi-y                 := core.o marshalling.o string.o
  obj-$(CONFIG_ACPI_WMI) += wmi.o
  obj-y                  += tests/
```

The module file: `/lib/modules/7.1.5-1-cachyos/kernel/drivers/platform/wmi/wmi.ko.zst`.
`marshalling.c` and `string.c` are new; WMI parameter serialisation and UTF-16 conversion
have been split out. The `tests/` directory contains KUnit tests.

**No impact on the application** (the userspace ABI did not change) but you need to know
the path when looking for the source.

**Sources §7**
- https://api.github.com/repos/torvalds/linux/commits?path=drivers/platform/x86/asus-wmi.c&sha=master
- https://api.github.com/repos/torvalds/linux/commits?path=drivers/platform/x86/asus-armoury.c&sha=master
- https://api.github.com/repos/torvalds/linux/commits/78bf392ba77d
- https://api.github.com/repos/torvalds/linux/commits/186bf9031666
- https://api.github.com/repos/torvalds/linux/commits/fac55d29581f
- https://marc.info/?l=linux-kernel&s=asus-armoury
- https://marc.info/?l=linux-kernel&m=178524749694028&w=2 — the Whisper Mode discussion
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 — the FX517ZR patch
- https://marc.info/?l=linux-kernel&m=178307554713762&w=2 — the asus-armoury UAF fix v3
- https://gitlab.freedesktop.org/upower/upower/-/work_items/347
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Makefile

---

## 8. Contradictions and corrections — what must change in the existing documents

| # | document | current statement | correct per the code/measurement | severity |
|---|---|---|---|---|
| **1** | `01`, `04`, `02` | `pwmN_enable` = **2** → the custom curve is in effect, **1** → firmware | **BACKWARDS.** 1 = custom curve ON, 2 = OFF, 3 = re-read the factory values + turn off. On this machine, where `pwm1_enable=2`, **the custom curve is currently OFF.** | 🔴 critical |
| **2** | `01` pitfall 4, `02` pitfall 4, `00-STRATEGY` §4 | Snap to the `floor(percent × 255 / 100)` lattice before writing | **Wrong lattice.** floor = the READ lattice; on writing, 95 of the 101 values drift downward. The correct one is **`ceil(percent × 255 / 100)`** (= floor + 1), stable for 101/101. | 🔴 critical |
| **3** | `02` pitfall 2, `00-STRATEGY` §4 rule 4 | "Read back after writing" (the general rule) | **Invalid** for the fan curve: `fan_curve_show()` reads the driver's RAM cache, not the firmware. The read-back returns exactly what you wrote and verifies nothing. | 🟠 high |
| **4** | `01`, `02`, `00-STRATEGY` §0 | "The trio that is real in firmware but not exposed by the kernel: FanHysteresis, CORES_*, **GPU_POWER 0x00120098**" | `0x00120098` = `ASUS_WMI_DEVID_DGPU_SET_TGP`, **EXPOSED in `asus-armoury` as `nv_tgp`**. The ENODEV is caused by the DMI table, not by "the kernel does not expose it". The other two are correct. | 🟠 high |
| **5** | `01` | "`0x001200A0` (PL1) in the DSDT" | `0x001200A0` = **PL2_SPPT**; PL1_SPL = `0x001200A3`. | 🟡 medium |
| **6** | `01` §Quiet | "If we removed the SoC provider ... but that cannot be done" — the only fix is to correct the outcome | **There is a third way:** the kernel's `hidden_choices` mechanism (since 6.15) is made for exactly this scenario. If `asus-wmi` (or `soc_slider`) is fixed with a ~10-line patch, the ppd/GNOME path is fixed **at its source**. | 🟢 opportunity |
| **7** | `04-sysfs-haritasi.md` | `platform-profile-0 = SoC Power Slider`, `1 = asus-wmi` | On 2026-07-31 it is **exactly the opposite**. The `name` rule is right; the sample values in the table are date-dependent and must not be taken as a reference. | 🟡 medium |
| **8** | `04` | `/sys/firmware/acpi/platform_profile = custom` (without comment) | This is **defined** behaviour (`_aggregate_profiles`, commit `494637cf5bf0`): when the two providers disagree it is `custom`. On this machine it will be `custom` **almost always**. Never make its value your profile source. | 🟡 medium |
| **9** | general | asusd "watches it with inotify" | ✔ **confirmed** (`rog-platform/src/macros.rs`, `WatchMask::MODIFY`). But for `gud` **poll(POLLPRI) is better** — inotify has workqueue latency plus the path-shift problem. | 🟢 info |
| **10** | `01` §PPT | "Cause: no GU606 entry in the driver's DMI table (`rog_tunables` NULL)" | ✔ **Exactly confirmed** — the code chain + `dmesg: No matching power limits found for this system` + the 71-board table listing. | ✅ confirmed |
| **11** | `01` §WMI | "there is no arbitrary WMI call from userspace" | ✔ **Confirmed** — the WMI bus's sysfs is entirely `_RO` metadata, there is no `miscdevice`, and all the call APIs are `EXPORT_SYMBOL_GPL`. | ✅ confirmed |
| **12** | new | — | **Every profile change turns the custom fan curve off** (`throttle_thermal_policy_write()` → `enabled = false`). Not in the documents at all. | 🔴 new |
| **13** | new | — | `charge_mode = 50` while `possible_values = 0;1;2`: the driver dumps the raw DSTS value. Do not present it as an enum in the GUI. | 🟡 new |
| **14** | new | — | In 7.2 `charge_control_end_threshold` will be forcibly written to **100** at boot (`78bf392ba77d`). A version check is mandatory. | 🟠 new |
| **15** | new | — | Fn+F5 (`platform_profile_cycle`) **does not work at all on this machine as long as it is `custom`** (`return -EINVAL`), and even when it does it can only cycle between balanced↔performance. | 🟡 new |

---

## 9. Concrete rules for the application (derived from this research)

**To be added to the `gu-core` contract:**

1. **The fan curve is stored in percent.** When writing to sysfs,
   `raw = ceil(pct * 255 / 100)`; when reading, `pct = 100 * raw / 255`. The raw value is
   never persisted. → §4.3
2. **The fan-curve write order:** write the 16 values → write `pwmN_enable = 1` → verify
   from RPM. Writing even a single point turns the curve off. → §4.5
3. **The fan curve is re-enabled after a profile change.** The kernel sets
   `enabled = false` on every profile write. → §2.3
4. **"Read back and verify" is forbidden for the fan curve** — you are reading a cache.
   Verification is done from the `fan1_input`/`fan2_input` RPM or from a fresh firmware read
   via `pwmN_enable=3` (the latter turns the curve off). → §4.4
5. **Profile monitoring: `poll(POLLPRI)` on `/sys/firmware/acpi/platform_profile`.**
   Do not use its value, it is only a trigger. After waking, `lseek(0)+read` is
   **mandatory**. A timeout is **mandatory** (support cannot be tested from userspace).
   → §5.4
6. **`throttle_thermal_policy` is secondary**: use it for effect confirmation if present,
   give up silently if it is not (`CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n`). Never make it your
   only anchor. → §2.2
7. **udev `SUBSYSTEM=="platform-profile"` is not enough** — a direct write to the class node
   (path A) emits no uevent. → §5.3
8. **A low-frequency watch sweep is required for EPP and the fan `enabled` flag** — neither
   of them announces anything. → §5.2
9. **Never cache the `platform-profile-N` index** — it is the result of `ida_alloc()` and
   depends on module load order; it was seen to swap once more during this research.
   → §1.3
10. **Do not present `charge_mode` as an enum**; raw value. → §3.5
11. **Charge-limit behaviour depends on the kernel version** — 7.1: does not touch it; 7.2:
    forces 100 at boot. Branch on `uname -r` or re-impose it on every boot. → §7.2

**To be added to the regression test suite (`00-STRATEGY.md` §7):**

```
✓ /sys/firmware/acpi/platform_profile_choices == "balanced performance"
    (no quiet — if the hidden_choices patch lands this test BREAKS, which would be good news)
✓ /sys/firmware/acpi/platform_profile == "custom" or both providers on the same value
✓ the asus-wmi class node choices == "quiet balanced performance"
✓ "asus_armoury: No matching power limits found for this system" IS in dmesg
    (if this line disappears → GU606AX made it into the table, ppt_* got enabled)
✓ ppt_pl1_spl/current_value → ENODEV (19)
✓ ppt_pl1_spl/type == "integer" and display_name is readable  (the group exists, only the limits are missing)
✓ nv_base_tgp == 95, nv_tgp → ENODEV
✓ no pwm3_* in the asus_custom_fan_curve hwmon (there is no middle fan)
✓ "fan_curve_get_factory_default (0x00110032) failed: -19" IS in dmesg
✓ CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y  → the throttle_thermal_policy file EXISTS
✓ no /dev/wmi-*
✓ no method-call file in the WMI sysfs (only guid/modalias/instance_count/...)
✓ ceil lattice round-trip test: for every percent, (100*ceil(255*p/100))/255 == p
```

**Impact on the phase plan:**

- **Phase 0/1 (CLI + daemon):** the poll architecture in §5.4 is settled, and the open
  question in §8 of `00-STRATEGY.md` is closed. The `After=dbus.service` decision stands.
- **Phase 3 (the fan-curve editor):** the scope has **grown** — the `pwmN_enable` semantics
  were documented backwards, the lattice formula was wrong, a profile change turns the curve
  off, and the read-back verifies nothing. If the editor is written without fixing these
  four, it will silently work wrong. Phase 3's exit criterion must be updated: the test
  "write and read the same curve 10 times and see zero drift" **passes no matter what,
  because it reads from the cache** — it is meaningless. It should be replaced with:
  *"after the curve is written, a fresh read from the firmware via `pwmN_enable=3` shows
  zero drift in percent terms"*.
- **A new (optional) phase: upstream contribution.** Two small patches:
  (a) a GU606AX `power_limits` entry in `asus-armoury.h` (~26 lines, enables PPT/TGP);
  (b) `hidden_choices` in `asus-wmi.c` (~10 lines, solves the Quiet/ppd problem at the
  root). Neither is a prerequisite for the application, but both would simplify it.

---

## 10. Open questions / what was left unmeasured

1. **Does Fn+F5 really not work at all?** The code says `platform_profile_cycle()` returns
   `-EINVAL` when `profile == PLATFORM_PROFILE_CUSTOM`, and this machine is permanently
   `custom`. **Not tested by actually pressing the key.** (`INFERENCE`)
2. **Would the `hidden_choices` patch really work?** The logic is certain from the
   `_aggregate_choices` code but it **was not compiled or tested.** Also, mapping ppd's
   `low-power` write onto `SILENT` in asus-wmi may be contentious upstream (semantically
   `low-power` ≠ `quiet`).
3. **What actually happens on this machine when `pwmN_enable=1` is written?** The code is
   clear but **it was not attempted in this research because it requires root.** This is the
   first thing the user needs to verify (write `1` → watch the `fan1_input` RPM → write `2`
   → did it go back).
4. **Does `fan_curve_get_factory_default()` read the factory value from the firmware, or
   the curve currently in effect?** The function name says "factory default" but what it
   does is a DSTS query. The user's observation that "the curve walks downward" implies the
   EC returns the **currently applied** curve. Test: write a curve → `pwmN_enable=3` → are
   the values the ones you wrote, or the factory ones? (`INFERENCE`, critical)
5. **Are `0x0012007A` / `0x00090022` / `0x00090023` (Whisper Mode) present in the GU606AX
   DSDT?** To be searched for in the user's DSDT dump.
6. **What does the BMOF blob say?** `/sys/bus/wmi/devices/05901221-.../bmof` exists in three
   instances. If decoded with `bmfdec`/`bmf2mof` it becomes a structured source that
   independently verifies the DSDT analysis. **Never looked at.**
7. **When will `throttle_thermal_policy` be removed?** "next Linux LTS" is what is said
   (Phoronix). Which 7.x will be LTS is not known. To be followed.
8. **Will the `firmware: Move firmware attributes ...` series (Derek J. Clark, v7) change
   the `/sys/class/firmware-attributes/` path?** The series has not been merged yet and its
   content has not been reviewed.

---

## All sources (collected)

**Kernel source code (the v7.1 tag, raw.githubusercontent.com/torvalds/linux/v7.1/):**
```
drivers/acpi/platform_profile.c
include/linux/platform_profile.h
drivers/platform/x86/asus-wmi.c
drivers/platform/x86/asus-wmi.h
drivers/platform/x86/asus-armoury.c
drivers/platform/x86/asus-armoury.h
drivers/platform/x86/asus-nb-wmi.c
drivers/platform/x86/Kconfig
drivers/platform/x86/amd/pmf/sps.c
drivers/platform/x86/dell/dell-smbios-wmi.c
drivers/platform/wmi/core.c
drivers/platform/wmi/Kconfig
drivers/platform/wmi/Makefile
drivers/thermal/intel/int340x_thermal/processor_thermal_soc_slider.c
fs/kernfs/file.c
include/linux/platform_data/x86/asus-wmi.h
```

**Kernel documentation:**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/userspace-api/sysfs-platform_profile.rst
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-platform-asus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-firmware-attributes
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-hwmon
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-bus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/hwmon/sysfs-interface.rst
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/driver-development-guide.rst
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/devices/wmi-bmof.rst
- https://mjmwired.net/kernel/Documentation/ABI/testing/sysfs-platform_profile

**Commits (api.github.com/repos/torvalds/linux/commits/<sha>):**
```
77be5cacb2c2  Create class for ACPI platform profile              (6.14)
06ec24388f1d  Only show profiles common for all handlers          (6.14)  ← INTERSECTION
494637cf5bf0  Add concept of a "custom" profile                   (6.14)
e836b7dfbaba  Make sure all profile handlers agree on profile     (6.14)
688834743d67  Allow multiple handlers                             (6.14)
778b94d7ac17  Add support for hidden choices                      (6.15)  ← THE FIX
3035a6dd2d47  Optimize _aggregate_choices()                       (6.15)
5aefbf5b6879  Add max-power profile option                        (7.0)
f99eb098090e  asus-armoury: move existing tunings to module       (7.0)
39ae6c50e599  asus-armoury: add ppt_* and nv_* tuning knobs       (7.0)
c683651b6791  asus-wmi: deprecate bios features                   (7.0)
f72c8ab57927  asus-armoury: fix only DC tunables being available   (7.0)
25fb5f47f34d  asus-wmi: Ignore return value when writing thermal policy
b0955ce55547  asus-wmi: Use platform_profile_cycle()
fac55d29581f  asus-wmi: Add support for multiple kbd led handlers  (7.2)
186bf9031666  asus-wmi: do not enforce a battery charge threshold  (7.2)
78bf392ba77d  asus-wmi: temporarily revert to setting a charge limit (7.2)
711104ab5ed5  asus-wmi: add keystone dongle support               (7.2)
d2d2e7c8fb37  asus-armoury: fix mini-LED mode on MODE2 devices
```

**Patch lists / news:**
- https://marc.info/?l=linux-kernel&s=asus-armoury
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 (FX517ZR — the model-addition template)
- https://marc.info/?l=linux-kernel&m=178524749694028&w=2 (Whisper Mode)
- https://marc.info/?l=linux-kernel&m=178307554713762&w=2 (asus-armoury UAF v3)
- https://marc.info/?l=linux-kernel&m=178292442711668&w=2 (asus-armoury UAF v2)
- https://lwn.net/Articles/995985/
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19
- https://patchew.org/linux/20241107060254.17615-1-mario.limonciello@amd.com/20241107060254.17615-21-mario.limonciello@amd.com/
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/20250813165620.1131127-3-benato.denis96@gmail.com/
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html
- https://gitlab.freedesktop.org/upower/upower/-/work_items/347

**The asusctl source (gitlab.com/asus-linux/asusctl):**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/macros.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/platform.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/lib.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/ctrl_platform.rs

**Unreachable sources (note):**
- `git.kernel.org` — Anubis bot protection, HTTP 403 / challenge page
- `lore.kernel.org` — the same protection; worked around via `marc.info`
- `kernel.googlesource.com` — HTTP 401

---

*This document was produced on 2026-07-31. Kernel 7.1.5, asusctl 6.3.10, BIOS GU606AX.304.
If the versions change, the regression tests in §9 will tell you which assumption broke.*
