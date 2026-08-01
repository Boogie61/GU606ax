# Kernel tarafı — asus-wmi, asus-armoury, platform_profile, fan eğrisi, sysfs izleme

**Araştırma tarihi:** 2026-07-31
**Doğrulama tabanı:** Linux **v7.1** etiketinin gerçek kaynak kodu (indirildi, satır satır
okundu) + bu makinede canlı ölçüm + mainline commit geçmişi + lore/marc yama arşivi.
**Makine:** ASUS ROG Zephyrus G16 **GU606AX**, board_name=`GU606AX`, BIOS `GU606AX.304`
(05/29/2026), kernel `7.1.5-1-cachyos`.

> Bu belge **arşivdir.** Ham kod parçaları, tam tablolar ve ID listeleri kısaltılmadan
> konuldu. Her bölümün sonunda kaynak URL'leri var.

---

## Özet

**En önemli beş bulgu:**

1. **Quiet'in toplu düğümden düşmesinin sebebi koddan bire bir doğrulandı** — ve
   çekirdekte bunun **hazır çözümü var, asus-wmi kullanmıyor.** `hidden_choices`
   mekanizması (commit `778b94d7ac17`, 6.15) tam olarak "bir sürücü low-power, diğeri
   quiet diyor, ikisi de düşüyor" durumu için yazılmış. `amd-pmf` kullanıyor, `asus-wmi`
   kullanmıyor. **~10 satırlık upstream yamayla sorun kaynağında çözülür.** → §1.5

2. **`pwmN_enable` semantiği mevcut belgelerde TERS yazılmış.** Çekirdek kodu ve hwmon
   ABI standardı: **1 = özel eğri AÇIK (manuel), 2 = KAPALI (firmware), 3 = fabrika
   varsayılanını yeniden oku + kapat.** Bu makinede şu an `pwm1_enable=2` `pwm2_enable=2`
   → yani **özel eğri şu an DEVREDE DEĞİL**, firmware'in kendi eğrisi çalışıyor. → §4.2

3. **Fan eğrisi kafes kuralı da ters.** Belgelerdeki `floor(yüzde × 255 / 100)` kuralı
   **okuma** kafesi; yazma yolunda kararlı DEĞİL. 101 yüzde değerinin **95'i** bu kafeste
   round-trip'te aşağı kayıyor. Kararlı kafes **`ceil(yüzde × 255 / 100)`** = floor + 1
   (101/101 kararlı). → §4.3

4. **`ppt_pl1_spl` ENODEV'inin sebebi doğrulandı ve tam olarak düzeltilebilir:**
   `asus-armoury`'nin `power_limits[]` DMI tablosunda 71 kart var, **`GU606` yok**
   (7.2-rc5'te de yok). Canlı kanıt: `dmesg` → `asus_armoury: No matching power limits
   found for this system`. Firmware hazır, sürücü whitelist'i eksik. → §3.2, §3.4

5. **Profil değişimini izlemenin doğru yolu `/sys/firmware/acpi/platform_profile`'ı
   `poll(POLLPRI)` ile izlemek** — değeri işe yaramaz (`custom` diyor) ama **dört yazma
   yolunun dördünde de uyandırılıyor.** Sınıf düğümünün kendi `profile` attribute'u
   **kendi üzerine yazıldığında uyandırılmıyor** (çekirdekte asimetri). → §5.3

**Diğer önemli bulgular:**

- `throttle_thermal_policy` **yazılabilir** (`DEVICE_ATTR_RW`) ama artık
  `CONFIG_ASUS_WMI_DEPRECATED_ATTRS` ile korunuyor; ASUS ABI belgesinin 17 attribute'u
  "DEPRECATED, WILL BE REMOVED SOON" damgalı ve çekirdek boot'ta uyarı basıyor. → §2.2
- **Her profil değişimi özel fan eğrisini sessizce kapatıyor**
  (`throttle_thermal_policy_write()` → `custom_fan_curves[*].enabled = false`). → §2.5
- **Fan eğrisi geri okuması firmware'den değil sürücünün RAM cache'inden geliyor** —
  "geri oku ve doğrula" kuralı fan eğrisinde **hiçbir şey doğrulamıyor.** → §4.4
- **Userspace'ten keyfi WMI çağrısı gerçekten YOK** — kullanıcının ölçümü doğrulandı.
  WMI veri yolu sysfs'te yalnız metadata veriyor; `dell-smbios-wmi`'deki gibi bir
  `miscdevice`/ioctl ASUS'ta yok. → §6
- **7.2'de gelen regresyon riski:** `charge_control_end_threshold` boot'ta **zorla 100'e
  yazılacak** (commit `78bf392ba77d`, 2026-07-10). 7.1'de böyle değil. → §7.2
- WMI çekirdeği `drivers/platform/x86/wmi.c`'den **`drivers/platform/wmi/`**'ye taşındı
  (core.c + marshalling.c + string.c). → §7.4
- lore'da bekleyen: **Whisper Mode** WMI ID'leri (`0x0012007A`, `0x00090022`,
  `0x00090023`) — kullanıcının DSDT dökümünde aranabilir. → §7.3

---

## 0. Yöntem — bu belgedeki iddialar nasıl doğrulandı

Kaynak kodu tahmin edilmedi, **indirildi ve okundu**:

```
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/acpi/platform_profile.c        (717 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c        (5406 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.c    (1167 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.h    (2280 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-nb-wmi.c     ( 719 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/core.c            (1605 satır)
https://raw.githubusercontent.com/torvalds/linux/v7.1/fs/kernfs/file.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/int340x_thermal/processor_thermal_soc_slider.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/amd/pmf/sps.c
https://raw.githubusercontent.com/torvalds/linux/v7.1/include/linux/platform_data/x86/asus-wmi.h
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-platform-asus-wmi
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-hwmon
https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/userspace-api/sysfs-platform_profile.rst
```

> **Not:** `git.kernel.org` ve `lore.kernel.org` şu anda Anubis bot korumasının arkasında
> (HTTP 403 / "Making sure you're not a bot"). `raw.githubusercontent.com` (torvalds/linux
> aynası), GitHub commit API'si ve `marc.info` çalışıyor; bu belge onları kullandı.

**Yerel kaynak yok:** `linux-cachyos-headers` paketi yalnız başlık ağacı kuruyor,
`/usr/src/linux-cachyos` içinde **0 adet `.c` dosyası** var. Kaynak okumak isteyen
yukarıdaki gibi indirmeli.

**Canlı doğrulama tabanı (2026-07-31, bu makine):**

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

**Kernel yapılandırması (`/proc/config.gz`):**

```
CONFIG_ACPI_PLATFORM_PROFILE=y
CONFIG_ASUS_WMI=m
CONFIG_ASUS_NB_WMI=m
CONFIG_ASUS_ARMOURY=m
CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y      ← throttle_thermal_policy bu yüzden var
CONFIG_SENSORS_ASUS_WMI=m
CONFIG_SENSORS_ASUS_EC=m
CONFIG_HID_ASUS=m
CONFIG_SURFACE_PLATFORM_PROFILE=m
CONFIG_INSPUR_PLATFORM_PROFILE=m
```

**Yüklü modüller:**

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

**Kaynaklar §0**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Makefile (v7.1 etiketi mevcut; `master` = 7.2-rc5)
- https://marc.info/?l=linux-kernel&m=178490620407110&w=2 (Greg KH, "Linux 7.1.5", 2026-07-24)

---

## 1. `platform_profile` alt sistemi — sınıf API'si ve kesişim

### 1.1 Tarihçe — hangi commit ne yaptı

`drivers/acpi/platform_profile.c` dosyasının **tam commit geçmişi** (GitHub API,
`sha=v7.1`, yeniden eskiye):

| commit | tarih | başlık |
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
| **`06ec24388f1d`** | **2024-12-06** | **Only show profiles common for all handlers** ← KESİŞİM |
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
| `a2ff95e018f1` | 2020-12-30 | ACPI: platform: Add platform profile support (ilk) |

**2024-12-06 tarihli 20 commit'lik blok Mario Limonciello'nun (AMD) serisi ve 6.14
çekirdeğine girdi.** Kullanıcının belgelerindeki "kernel 6.14'ten beri" tespiti doğru.

**Serinin özgün gerekçesi tam olarak ASUS'muş** — LWN'nin seriyi tanıtan yazısında:
piyasada `amd-pmf`'in bağlanabileceği ACPI nesnelerine sahip **ve** `asus-wmi`'nin
platform profili sağladığı ASUS ürünleri var; ikisi de kaydolabilsin diye çekirdek
değiştirildi ve karışıklığı önlemek için eski düğüme yalnız **ortak** olanlar veriliyor.

### 1.2 Kesişim mantığı — koddan doğrulama

Kullanıcının varsayımı **birebir doğru**. `drivers/acpi/platform_profile.c` (v7.1):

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

`aggregate` başlangıçta **tüm bitler 1**, sonra her sağlayıcı için `AND`'leniyor →
matematiksel olarak **kesişim**:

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

Profil adlarının **sabit** listesi ve indeksleri (ABI'nin tamamı):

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

> `max-power` **yeni** (commit `5aefbf5b6879`, 2025-11-27, 7.0 döngüsü). `cool` ve
> `balanced-performance` bu makinede hiçbir sağlayıcıda yok.

### 1.3 Bu makinedeki iki sağlayıcı — kod tarafı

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

→ `.hidden_choices` **YOK.**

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

→ Burada da `.hidden_choices` **YOK.**

**Sonuç (hesaplanmış):**

```
asus-wmi           : { quiet,     balanced, performance }
SoC Power Slider   : { low-power, balanced, performance }
────────────────────────────────────────────────────────  AND
/sys/firmware/acpi : {            balanced, performance }
```

**Canlı doğrulama (2026-07-31, saat ~20:10):**

```
/sys/class/platform-profile/platform-profile-0  name=asus-wmi          profile=quiet    choices=quiet balanced performance
/sys/class/platform-profile/platform-profile-1  name=SoC Power Slider  profile=balanced choices=low-power balanced performance
/sys/firmware/acpi/platform_profile             = custom
/sys/firmware/acpi/platform_profile_choices     = balanced performance
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy = 2
```

> ⚠️ **İndeksler yine yer değiştirmiş.** `04-sysfs-haritasi.md` 2026-07-30'da
> `profile-0 = SoC Power Slider`, `profile-1 = asus-wmi` diyordu. Bugün **tam tersi.**
> `name` ile çözme kuralı bir kez daha doğrulandı. Sebep koddan belli:
> `dev_set_name(&pprof->dev, "platform-profile-%d", pprof->minor)` ve `minor` bir
> `ida_alloc()` sonucu — **modül yükleme sırasına bağlı**, kalıcı bir kimlik değil.

### 1.4 `custom` nereden geliyor — koddan

Toplu düğümün `custom` demesi arıza değil, **tanımlı davranış**:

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

asus-wmi `quiet` derken SoC slider `balanced` diyor → uyuşmuyor → `custom`.
Commit `494637cf5bf0` gerekçesi birebir bunu anlatıyor:

> "When two profile handlers don't agree on the current profile it's ambiguous
> what to show to the legacy sysfs interface. Add a "custom" profile string that
> userspace will be able to use the legacy sysfs interface to distinguish this
> situation."

**Uygulama sonucu:** `/sys/firmware/acpi/platform_profile`'ın **değerini asla profil
kaynağı olarak kullanma.** Bu makinede iki sağlayıcı asla senkron olmayacağı için
neredeyse her zaman `custom` okuyacak. (Yalnız ikisi de `balanced` ya da ikisi de
`performance` olduğunda gerçek bir ad döner.)

### 1.5 ENOTSUP(95) nereden geliyor — ve asusd neden alıyor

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

`EOPNOTSUPP == ENOTSUP == 95` (Linux/x86). Kullanıcının günlüğündeki

```
[WARN asusd::ctrl_platform] Failed to set platform profile Quiet on AC/BAT change:
        platform_profile Operation not supported (os error 95)
```

**tam olarak bu satırdan** geliyor. Ayrıca sınıf düğümüne yazarken de aynı kontrol var
ama sağlayıcı bazında:

```c
static int _store_class_profile(struct device *dev, void *data)
{
	...
	if (!test_bit(*bit, handler->choices) && !test_bit(*bit, handler->hidden_choices))
		return -EOPNOTSUPP;

	return handler->ops->profile_set(dev, *bit);
}
```

→ Sınıf düğümüne `quiet` yazmak asus-wmi için `choices`'ta olduğundan **geçiyor**;
toplu düğüme yazmak kesişimde olmadığından **95 veriyor.** Kullanıcının
"elle yazma ÇALIŞIYOR" ölçümü koddan tam olarak açıklandı.

### 1.6 ✅ ÇÖZÜM ÇEKİRDEKTE ZATEN VAR: `hidden_choices` — ama asus-wmi kullanmıyor

Bu, bu araştırmanın **en değerli bulgusu.** Commit `778b94d7ac17` (2025-02-28, 6.15),
gerekçesi kelimesi kelimesine kullanıcının durumu:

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

**`amd-pmf` bunu kullanıyor** (`drivers/platform/x86/amd/pmf/sps.c:396`):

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

**asus-wmi kullanmıyor.** Eklenirse (`ÇIKARIM` — test edilmedi, ama mantık `_aggregate_choices`
kodundan kesin):

```c
static int asus_wmi_platform_profile_hidden_choices(void *drvdata, unsigned long *choices)
{
	set_bit(PLATFORM_PROFILE_LOW_POWER, choices);   /* SoC slider ile uyum */
	return 0;
}
```
+ `asus_wmi_platform_profile_set()`'e `case PLATFORM_PROFILE_LOW_POWER: tp = ASUS_THROTTLE_THERMAL_POLICY_SILENT; break;`

Yeni kesişim:

```
asus-wmi  choices|hidden = { low-power, quiet, balanced, performance }
SoC slider choices|hidden = { low-power,        balanced, performance }
──────────────────────────────────────────────────────────────────────  AND
/sys/firmware/acpi        = { low-power,        balanced, performance }
```

Sonuçlar:
- `power-profiles-daemon`'ın `power-saver`'ı (toplu düğüme `low-power` yazar) **çalışır**,
  hem de asus-wmi tarafında `ttp=2` (sessiz) uygular.
- GNOME'un güç kipi düğmesindeki "yol bağımlılığı" tuzağı (belgelerin tuzak 7'si)
  **tamamen ortadan kalkar.**
- `asusd`'nin `platform_profile_on_battery: Quiet` ayarı da... **hayır**, o hâlâ patlar
  çünkü asusd `quiet` yazmayı deniyor, kesişimde `quiet` yine yok. Ama ppd yolu düzelir.

> **Alternatif ve daha temiz olan:** `processor_thermal_soc_slider`'a
> `hidden_choices = { quiet }` eklemek. O zaman kesişim `{quiet, balanced, performance}`
> olur ve **asusd de düzelir.** Hangi sürücünün yamalanacağı upstream tartışması;
> `Fixes:` etiketinin ruhu "ikisinden biri uyum bildirsin" diyor.

**Bu, uygulamanın kapsamı dışında bir çözüm ama kalıcı olanı.** Kısa vadede `gud`
sysfs sürücü düğümüne yazmaya devam etmeli; uzun vadede bu yama gönderilirse tüm
mekanizma (ppd, GNOME, asusd) kendiliğinden düzelir.

### 1.7 Fn tuşu: `platform_profile_cycle()` — ve neden Quiet'e ulaşamıyor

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

`platform_profile_cycle()` de **kesişim** üzerinden dönüyor:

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

**Sonuç (ÇIKARIM, koddan kesin ama tuşa basılarak test edilmedi):** Bu makinede Fn+F5
(fan modu tuşu) yalnız **balanced ↔ performance** arasında dönebilir; `quiet`'e asla
uğramaz. Üstelik ilk şart `profile == PLATFORM_PROFILE_CUSTOM` ise
`return -EINVAL` — yani **iki sağlayıcı uyuşmadığı sürece tuş hiç çalışmaz.**
Şu an makine tam bu durumda (`platform_profile = custom`).

> **Uygulaman için:** Fn tuşunu kendi kısayolun için ele geçirmek istersen bu bir sebep.
> `asus-nb-wmi` bu kodu input olayı olarak **raporlamıyor** (`return` ile çıkıyor), yani
> `evdev`'den yakalayamazsın; tek yol `throttle_thermal_policy` / toplu düğümü izleyip
> "biri dışarıdan değiştirdi" diye tepki vermek (→ §5).

**Kaynaklar §1**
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

## 2. `asus-wmi` / `asus-nb-wmi` — profil, throttle_thermal_policy, deprecation

### 2.1 Profil ↔ `throttle_thermal_policy` eşlemesi (ham kod)

```c
/* asus-wmi.c */
#define PLATFORM_PROFILE_MAX 2

/* include/linux/platform_data/x86/asus-wmi.h dışında, asus-wmi.c içinde: */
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

| `platform_profile` | `throttle_thermal_policy` | ASUS adı |
|---|---|---|
| `balanced` | **0** | DEFAULT |
| `performance` | **1** | OVERBOOST |
| `quiet` | **2** | SILENT |

Kullanıcının ölçtüğü `0=balanced 1=turbo 2=quiet` tablosu **doğru**.

> ⚠️ **`profile_get` firmware'i okumuyor** — sürücünün RAM'deki
> `asus->throttle_thermal_policy_mode` alanını okuyor. Yani sınıf düğümünden okunan
> profil de aslında **cache**. Firmware'in gerçekten ne yaptığını sysfs'ten okumanın
> hiçbir yolu yok. "Etkiyi doğrula" kuralı burada **fan RPM'i** (`asus` hwmon
> `fan1_input`/`fan2_input`) üzerinden yapılmalı, `ttp` üzerinden değil.

### 2.2 `throttle_thermal_policy` — deprecated mi? Yazılabilir mi?

**Yazılabilir: EVET.** `asus-wmi.c:4102`:

```c
/*
 * Throttle thermal policy: 0 - default, 1 - overboost, 2 - silent
 */
static DEVICE_ATTR_RW(throttle_thermal_policy);
```

**Deprecated mi: EVET, ama iki farklı biçimde ve ikisi çelişiyor.**

Kod tarafı — `#if IS_ENABLED(CONFIG_ASUS_WMI_DEPRECATED_ATTRS)` bloğunun **içinde**
(satır 4059–4103):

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

**ÇELİŞKİ (küçük ama kayda değer):** `Documentation/ABI/testing/sysfs-platform-asus-wmi`
içinde **17 attribute** açıkça `DEPRECATED, WILL BE REMOVED SOON: please use asus-armoury`
damgası taşıyor, ama **`throttle_thermal_policy` bu damgayı taşımıyor** — buna rağmen
kodda deprecated bloğun içinde. Yani ABI belgesi ile kod uyuşmuyor.

**ABI belgesindeki `throttle_thermal_policy` girdisi (ham, damgasız):**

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

**DEPRECATED damgalı 17 attribute (tam liste, ABI belgesinden):**

```
gpu_mux_mode  dgpu_disable  egpu_enable  panel_od  charge_mode  egpu_connected
mini_led_mode  available_mini_led_mode  ppt_pl1_spl  ppt_pl2_sppt  ppt_fppt
ppt_apu_sppt  ppt_platform_sppt  nv_dynamic_boost  nv_temp_target  boot_sound
mcu_powersave
```

**Çalışma zamanı uyarısı (`asus-wmi.c:347`) — bu makinede boot'ta basılıyor:**

```c
pr_notice_once("Accessing attributes through /sys/bus/platform/asus_wmi is deprecated "
               "and will be removed in a future release. Please switch over to "
               "/sys/class/firmware_attributes.\n");
```

**Kaldırma planı:** Phoronix'in 2025-11-21 tarihli haberi:
> "The ASUS Armoury driver provides new BIOS attributes using the fw_attributes_class
> while **deprecating all the existing attributes from the ASUS-WMI driver with plans
> to then remove them in the next Linux LTS kernel version.**"

**Uygulama için karar:**
`throttle_thermal_policy` bugün **en güvenilir izleme noktası** (§5'te gösteriliyor) ama
**dağıtım yapılandırmasına bağımlı** (`CONFIG_ASUS_WMI_DEPRECATED_ATTRS`, `default y`)
ve **kaldırılacağı ilan edilmiş.** `gud` bunu:
- **okuma/izleme** için kullanabilir, ama **var olmayabilir** diye kod yazmalı;
- **yazma** için birincil yol yapmamalı — birincil yol
  `/sys/class/platform-profile/<name=asus-wmi>/profile`.

### 2.3 ⚠️ Her profil yazımı özel fan eğrisini KAPATIYOR

`throttle_thermal_policy_write()` (asus-wmi.c:4005), **her** profil değişiminde çalışan
tek fonksiyon:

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

**Üç kritik detay:**

1. `/* Some machines do not return an error code as a result, so we ignore it */`
   → Yazma başarısı **umursanmıyor**; `err` sonra kontrol ediliyor ama `sysfs_notify`
   **hatadan önce** atılıyor. Yani "bildirim geldi" ≠ "firmware kabul etti".
   Kullanıcının "yazma tuttu ≠ bir şey oldu" kuralının **çekirdek içi kaynağı burası.**
   (Commit `25fb5f47f34d`, 2024-11-24, "asus-wmi: Ignore return value when writing
   thermal policy" — bu davranış bilinçli.)

2. **Her profil değişimi CPU + GPU özel fan eğrisini kapatıyor.** Faz 3'te fan eğrisi
   editörü yazarken: profil değiştikten sonra eğri **yeniden etkinleştirilmeli**,
   yoksa sessizce firmware eğrisine düşer.

3. `sysfs_notify(..., "throttle_thermal_policy")` — bu düğüm **her** yazma yolunda
   uyandırılıyor (§5.3 matrisi).

### 2.4 Profil kaydı ve boot davranışı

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

> **Her boot'ta profil zorla `balanced`(0)'a çekiliyor** ve fan eğrileri kapatılıyor.
> Bu makinede `dmesg`'de görülen `Using throttle_thermal_policy for platform_profile
> support` satırı tam bu fonksiyondan. **`gud` boot'ta profili yeniden dayatmalı**;
> "kernel benim ayarımı hatırlar" varsayımı yanlış.

### 2.5 `asus-nb-wmi` DMI quirk tablosu — GU606 için ne var?

`asus-nb-wmi.c` içinde `asus_quirks[]` tablosu var ama **hepsi eski modeller**
(Q500A, X55U, X200CA, X550LB, U32U, X302UA, X401U, X401A, X45U, X456UA, X456UF,
X501U, X501A, X550CA/CC/CL/VB, X551CA, X55A, X55C, X55VD, X75A, ...) ve birkaç yeni
özel durum (`quirk_asus_zenbook_duo_kbd`, `quirk_asus_z13`, `quirk_asus_tablet_mode`,
`quirk_asus_use_lid_flip_devid`, ...).

**GU605/GU606/GA605 gibi yeni ROG kartları için `asus-nb-wmi` tarafında quirk YOK ve
GEREKMİYOR** — bu makine varsayılan `quirk_asus_unknown` ile çalışıyor. Bu **doğru**;
yeni ROG modellerinin ihtiyacı olan şey `asus-armoury`'nin `power_limits[]` tablosu
(→ §3), `asus-nb-wmi` quirk'ü değil.

Boot'taki tespit satırı:
```
asus-nb-wmi asus-nb-wmi: Detected ATK, not ASUSWMI, use DSTS
```
Bu **iyi haber**: `asus-armoury` yalnız DSTS makinelerinde yükleniyor
(`asus_fw_init()` → `if (!strcmp(wmi_uid, ASUS_ACPI_UID_ASUSWMI)) return -ENODEV;`).

### 2.6 ASUS WMI device ID tablosu (v7.1, ham — arşiv için)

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

/* Fan / termal */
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

/* Güç limitleri (asus-armoury) */
#define ASUS_WMI_DEVID_PPT_PL2_SPPT     0x001200A0
#define ASUS_WMI_DEVID_PPT_PL1_SPL      0x001200A3
#define ASUS_WMI_DEVID_PPT_APU_SPPT     0x001200B0
#define ASUS_WMI_DEVID_PPT_PLAT_SPPT    0x001200B1
#define ASUS_WMI_DEVID_PPT_PL3_FPPT     0x001200C1
#define ASUS_WMI_DEVID_NV_DYN_BOOST     0x001200C0
#define ASUS_WMI_DEVID_NV_THERM_TARGET  0x001200C2
#define ASUS_WMI_DEVID_DGPU_BASE_TGP    0x00120099
#define ASUS_WMI_DEVID_DGPU_SET_TGP     0x00120098   /* ← "GPU_POWER" */

/* Diğer */
#define ASUS_WMI_DEVID_PROCESSOR_STATE  0x00120012
#define ASUS_WMI_DEVID_LID_RESUME       0x00120031
#define ASUS_WMI_DEVID_RSOC             0x00120057   /* şarj eşiği */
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

/* DSTS dönüş bitleri */
#define ASUS_WMI_DSTS_STATUS_BIT        0x00000001
#define ASUS_WMI_DSTS_UNKNOWN_BIT       0x00000002
#define ASUS_WMI_DSTS_PRESENCE_BIT      0x00010000
#define ASUS_WMI_DSTS_USER_BIT          0x00020000
#define ASUS_WMI_DSTS_BIOS_BIT          0x00040000
#define ASUS_WMI_DSTS_BRIGHTNESS_MASK   0x000000FF
#define ASUS_WMI_DSTS_MAX_BRIGTH_MASK   0x0000FF00
#define ASUS_WMI_DSTS_LIGHTBAR_MASK     0x0000000F
```

**7.2-rc5'te eklenen tek yeni ID:**

```c
/* Keystone dongle insert/remove state.
 * PRESENCE_BIT (0x00010000) encodes insert state:
 * 0x00010000 = inserted, 0x00000000 = absent. STATUS_BIT is never set.
 * 0xFFFFFFFE means no keystone slot on this machine.
 */
#define ASUS_WMI_DEVID_KEYSTONE		0x00120091
```

### 2.7 ✏️ DÜZELTME — kullanıcının "çekirdeğin açmadığı üçlü" listesi

`01-donanim-gercekleri.md` ve `02-yol-haritasi.md` şunu diyor:

> Firmware'de gerçek olup çekirdeğin açmadığı üçlü:
> `FanHysteresis 0x00110034`, `CORES_* 0x001200D2/D3/D4`, `GPU_POWER 0x00120098`.

**Üçünden biri yanlış:**

| ID | mainline durumu | not |
|---|---|---|
| `0x00110034` FanHysteresis | v7.1'de **YOK**, 7.2-rc5'te de **YOK** | ✔ liste doğru |
| `0x001200D2/D3/D4` CORES_* | v7.1'de **YOK**, 7.2-rc5'te de **YOK** | ✔ liste doğru (Phoronix "P/E core count control" diyordu ama mainline'a girmemiş; `asus-armoury.c`'de yalnız bir yorum satırında geçiyor) |
| **`0x00120098` GPU_POWER** | **VAR** — `ASUS_WMI_DEVID_DGPU_SET_TGP`, `asus-armoury`'de **`nv_tgp`** attribute'u olarak açık | ✘ **liste yanlış** |

Yani `GPU_POWER 0x00120098` çekirdek tarafından **açılmış durumda**; bu makinede
`ENODEV` dönmesinin sebebi "çekirdek açmıyor" değil, §3.2'deki **DMI tablosu eksikliği.**
GU606AX girdisi eklenirse `nv_tgp` **kendiliğinden çalışır hale gelir.**

Aynı şekilde `01-donanim-gercekleri.md`'deki

> DSDT'de `0x001200A0` (PL1) DEVS gövdesi gerçek

satırındaki etiket de ters: çekirdek başlığında `0x001200A0 = PPT_PL2_SPPT`,
`0x001200A3 = PPT_PL1_SPL`.

**Kaynaklar §2**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-nb-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/Kconfig
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-platform-asus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/include/linux/platform_data/x86/asus-wmi.h
- https://raw.githubusercontent.com/torvalds/linux/master/include/linux/platform_data/x86/asus-wmi.h
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19

---

## 3. `asus-armoury` — ENODEV'in gerçek sebebi ve düzeltmesi

### 3.1 Hangi sürümde mainline'a girdi

**Etiket testi (kesin):**

```
v6.18  drivers/platform/x86/asus-armoury.c → HTTP 404   (YOK)
v7.0   drivers/platform/x86/asus-armoury.c → HTTP 200   (VAR)
v7.1   drivers/platform/x86/asus-armoury.c → HTTP 200   (VAR)
```

→ **`asus-armoury` Linux 7.0 ile mainline'a girdi.**

> ⚠️ **Kaynak çelişkisi — çözüldü.** Phoronix'in 2025-11-21 tarihli haberi
> "Expected to be introduced in the upcoming **Linux 6.19** kernel cycle" diyor.
> Ama 6.18'den sonraki sürüm **6.19 değil 7.0 oldu** (Linus sürüm numarasını atladı).
> Etiket testi bunu doğruluyor: `v6.18`, `v7.0`, `v7.1` etiketleri var, `v6.19` yok ve
> `master` = `VERSION=7 PATCHLEVEL=2 EXTRAVERSION=-rc5`. Yani Phoronix yanlış değil,
> **haber yazıldığında sürümün adı henüz 6.19'du.**

**İlk giriş commit'leri (hepsi 2025-11-02, Denis Benato / Luke D. Jones):**

| commit | başlık |
|---|---|
| `f99eb098090e` | platform/x86: asus-armoury: move existing tunings to asus-armoury module |
| `628cb03b15f2` | platform/x86: asus-armoury: add panel_hd_mode attribute |
| `9c7dacf5d519` | platform/x86: asus-armoury: add apu-mem control support |
| `7725a2dc5863` | platform/x86: asus-armoury: add screen auto-brightness toggle |
| `39ae6c50e599` | platform/x86: asus-armoury: **add ppt_\* and nv_\* tuning knobs** |
| `d849a9f2380d` | platform/x86: asus-wmi: rename ASUS_WMI_DEVID_PPT_FPPT |
| `c683651b6791` | platform/x86: asus-wmi: **deprecate bios features** |
| `22ea7b9d96e2` | platform/x86: asus-wmi: export symbols used for read/write WMI |

**Sonraki düzeltmeler:**

| commit | tarih | başlık |
|---|---|---|
| `6b87f7ea7417` | 2025-11-20 | fix mini-led mode show |
| `0a69fe8f097f` | 2025-11-21 | Fix error code in `mini_led_mode_current_value_store()` |
| `f72c8ab57927` | 2025-11-23 | **fix only DC tunables being available** |
| `69050f8d6d07` | 2026-02-21 | treewide kmalloc_obj |
| `32a92f8c8932` | 2026-02-22 | alloc_obj GFP_KERNEL |
| `d2d2e7c8fb37` | 2026-05-17 | fix mini-LED mode get/set on MODE2 devices |

`f72c8ab57927` gerekçesi:
> "Module asus-armoury must use AC tunables to check availability of power-related
> firmware attributes: fix missing attributes by using AC attributes instead of DC."

> **Not:** `v7.1` ve `master` (7.2-rc5) `asus-armoury.c` dosyaları **birebir aynı**
> (diff boş). Yani 7.2'ye geçmek bu modülde hiçbir şeyi değiştirmiyor.

### 3.2 🔬 `ppt_pl1_spl` neden ENODEV — tam kod zinciri

Kullanıcının hipotezi (`Sebep: sürücünün DMI tablosunda GU606 girdisi yok
(rog_tunables NULL)`) **TAM OLARAK DOĞRU.** Zincir adım adım:

**Adım 1 — DMI eşleşmesi başarısız oluyor** (`asus-armoury.c:992`):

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
		return;                       /* ← rog_tunables[] NULL kalıyor */
	}
	...
```

**Canlı kanıt — bu makinenin boot günlüğü:**
```
Tem 31 16:59:36 boogie kernel: asus_armoury: No matching power limits found for this system
```

**Adım 2 — attribute grupları YİNE DE oluşturuluyor** (`asus-armoury.c:937`):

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

`ac_rog_tunables == NULL` olduğu için **`if` bloğuna hiç girilmiyor** →
`should_create` `true` kalıyor → **grup oluşturuluyor.** Bu yüzden dizinler var.

Grubun oluşması için tek şart firmware'in cihazı bildirmesi:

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

→ **`ppt_pl1_spl` dizininin var olması, firmware'in `0x001200A3` için PRESENCE bitini
set ettiğinin KANITIDIR.** Kullanıcının "Firmware hazır — DSDT'de DEVS gövdesi gerçek
ve DSTS presence biti set" tespiti bağımsız olarak doğrulandı.

**Adım 3 — okuma ENODEV veriyor** (`asus-armoury.h:254`, makro gövdesi):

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

**Adım 4 — canlı doğrulama, tam olarak beklenen desen:**

```
$ for f in /sys/class/firmware-attributes/asus-armoury/attributes/ppt_pl1_spl/*; do
      printf "%s = " "$(basename $f)"; cat "$f" 2>&1 | head -1; done

current_value    = cat: ...: Böyle bir aygıt yok        ← ENODEV, get_current_tunables()==NULL
default_value    = cat: ...: Böyle bir aygıt yok        ← ENODEV
max_value        = cat: ...: Böyle bir aygıt yok        ← ENODEV
min_value        = cat: ...: Böyle bir aygıt yok        ← ENODEV
display_name     = Set the CPU slow package limit       ← statik string, ÇALIŞIYOR
scalar_increment = 1                                    ← statik, ÇALIŞIYOR
type             = integer                              ← statik, ÇALIŞIYOR
```

**`display_name`/`type`/`scalar_increment`'ın çalışıp diğerlerinin ENODEV vermesi,
teşhisin imzasıdır** — bunlar `__ATTR_SHOW_FMT` ile derlenmiş sabit stringler,
`tunables`'a hiç bakmıyorlar.

**KESİN SONUÇ:** Sebep firmware desteği DEĞİL, model kimliği DEĞİL (DMI okunuyor),
**sürücünün `power_limits[]` whitelist tablosunda GU606 girdisi olmaması.**

### 3.3 `power_limits[]` DMI tablosu — TAM LİSTE (v7.1, 71 kart)

`asus-armoury.h` içindeki `static const struct dmi_system_id power_limits[]` tablosunun
tüm `DMI_BOARD_NAME` eşleşmeleri, dosya sırasıyla:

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

**`GU606` YOK.** `GU605*` altı varyantla var, `GA605W` var, ama 2026 modeli `GU606AX`
yok.

**7.2-rc5 (master) ile fark — 4 kart eklenmiş, hâlâ GU606 yok:**

```
+ FX608JPR
+ GA402NJ
+ GA403UM
+ G614PR
```

> **`dmi_first_match()` + `DMI_MATCH()` alt dize (substring) eşleşmesi yapar**
> (`DMI_EXACT_MATCH` tam eşleşme). Bu yüzden `"GU605M"` girdisi `GU605MU` kartını da
> yakalar. Ama `"GU606AX"` içinde hiçbir tablo girdisi geçmiyor → eşleşme yok.
> Tablo sıralaması da önemli: `GU605MU` girdisi `GU605M`'den **önce** geliyor, yoksa
> `GU605M` `GU605MU`'yu çalardı. Yeni girdi eklerken bu sıra korunmalı.

**Kullanılan yapılar (ham):**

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

> **`requires_fan_curve` ölü bir alan.** `asus-armoury.h` içinde 35 kez set ediliyor ama
> `asus-armoury.c` içinde **0 kez okunuyor** (`grep -c` → 0). Yeni girdi yazarken
> uyum için `true` konmalı ama hiçbir şey yapmıyor.

### 3.4 🛠 GU606AX için gereken yama — somut taslak

**En yakın kardeş kart `GU605CX`** (2025 Zephyrus G16, Core Ultra 9 285H + RTX 50 serisi).
v7.1'deki girdisi (ham):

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
				.nv_temp_target_min = 7,      /* ← muhtemelen yazım hatası, 75 olmalı */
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

> **`nv_tgp_min = 95` ilginç:** bu makinede `nv_base_tgp = 95` okunuyor. RTX 5090 Max-Q
> baz TGP 95 W + dinamik boost ⇒ 110 W tavan. GU605CX'in tablosuyla birebir tutarlı.
> **`nv_temp_target_min = 7`** ise mainline'da duran bir yazım hatası gibi görünüyor
> (kardeş girdilerin hepsinde 75). `ÇIKARIM`.

**GU606AX yaması iskeleti** (değerler **ÖLÇÜLMELİ**, aşağıdakiler yer tutucu):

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
				.ppt_pl3_fppt_min = /* ? */,   /* bu makinede dizin VAR → gerekli */
				.ppt_pl3_fppt_max = /* ? */,
				.nv_dynamic_boost_min = 5,
				.nv_dynamic_boost_max = /* ? */,
				.nv_temp_target_min = 75,
				.nv_temp_target_max = 87,
				.nv_tgp_min = 95,              /* nv_base_tgp ölçümü */
				.nv_tgp_max = /* ? */,
			},
			.dc_data = &(struct power_limits) { /* ... */ },
			.requires_fan_curve = true,
		},
	},
```

**⚠️ Kritik uyarı:** `has_valid_limit()` bir `*_max` değeri 0 ise grubu **hiç
oluşturmuyor**:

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

Yani **GU605CX girdisini olduğu gibi kopyalarsan `ppt_pl3_fppt` dizini KAYBOLUR**
(GU605CX'te `ppt_pl3_fppt_max` yok). Bu makinede `ppt_pl3_fppt` dizini var, yani
firmware destekliyor — girdide mutlaka olmalı.

Ayrıca `_min == _max` ise yazma `-EINVAL` veriyor (`__ROG_TUNABLE_RW`).

**Değerler nereden alınır — kabul edilmiş yöntem.** 2026-07-29 tarihli
`FX517ZR` yaması (AbdElRahman Soliman) gerekçesi aynen bunu tarif ediyor:

> "AC and DC min/max values for ppt_pl1_spl, ppt_pl2_sppt, nv_dynamic_boost and
> nv_temp_target were read from the **sliders in ASUS Armoury Crate's manual
> performance-tuning mode on Windows** for this exact model, since ASUS does not
> publish these limits on the Web.
>
> Tested locally: values now report correctly via 'asusctl armoury list' instead of
> unavailable, and Dynamic Boost via nvidia-powerd measurably raises GPU power limit
> under load, consistent with the 80W base + 25W boost = 105W max TGP in ASUS's own
> spec sheet for this configuration."

Yamanın tamamı 26 satır, yalnız `asus-armoury.h`'ye dokunuyor. **Bu, kullanıcının
"upstream yama" seçeneğinin ne kadar küçük olduğunu gösteriyor.**

> **Uygulama açısından:** bu Faz planına **yeni bir faz** olarak eklenmeli, ama
> `gud`'un bağımlılığı olmamalı. `gu-core` `ppt_*` yollarını "yoksa gizle" mantığıyla
> ele almalı (mevcut plan zaten öyle diyor). Yama kabul edilirse Faz 2 GUI'sinde
> PPT kaydırıcıları kendiliğinden belirir.

### 3.5 Bu makinede `asus-armoury` — tam canlı döküm

```
/sys/class/firmware-attributes/asus-armoury/attributes/
  boot_sound        current_value=0   possible_values=0;1   type=enumeration  ✔
  charge_mode       current_value=50  possible_values=0;1;2 type=enumeration  ⚠ (aşağı bak)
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

**Neden tam bu beşi çalışıyor:** ikisi `ASUS_ATTR_GROUP_BOOL_RW`, ikisi enum, biri
`ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO` — **hiçbiri `rog_tunables`'a bakmıyor**, doğrudan
WMI DSTS okuyorlar:

```c
ASUS_ATTR_GROUP_ENUM_INT_RO(charge_mode, "charge_mode", ASUS_WMI_DEVID_CHARGE_MODE, "0;1;2\n",
			    "Show the current mode of charging");
ASUS_ATTR_GROUP_BOOL_RW(boot_sound, "boot_sound", ASUS_WMI_DEVID_BOOT_SOUND,
			"Set the boot POST sound");
ASUS_ATTR_GROUP_INT_VALUE_ONLY_RO(nv_base_tgp, ATTR_NV_BASE_TGP, ASUS_WMI_DEVID_DGPU_BASE_TGP,
				  "Read the base TGP value");
/* ↓ bunlar rog_tunables'a bağlı, ENODEV verenler: */
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl1_spl,   ATTR_PPT_PL1_SPL,   ASUS_WMI_DEVID_PPT_PL1_SPL,   "Set the CPU slow package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl2_sppt,  ATTR_PPT_PL2_SPPT,  ASUS_WMI_DEVID_PPT_PL2_SPPT,  "Set the CPU fast package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(ppt_pl3_fppt,  ATTR_PPT_PL3_FPPT,  ASUS_WMI_DEVID_PPT_PL3_FPPT,  "Set the CPU fastest package limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_dynamic_boost, ATTR_NV_DYNAMIC_BOOST, ASUS_WMI_DEVID_NV_DYN_BOOST,   "Set the Nvidia dynamic boost limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_temp_target,   ATTR_NV_TEMP_TARGET,   ASUS_WMI_DEVID_NV_THERM_TARGET,"Set the Nvidia max thermal limit");
ASUS_ATTR_GROUP_ROG_TUNABLE(nv_tgp,           "nv_tgp",              ASUS_WMI_DEVID_DGPU_SET_TGP,   "Set the additional TGP on top of the base TGP");
```

**Hiç görünmeyen attribute'lar** — `armoury_has_devstate()` firmware'de PRESENCE biti
bulamadığı için oluşturulmamışlar (**bu makinede o özellik yok** demektir):

```
egpu_connected  egpu_enable  apu_mem  ppt_apu_sppt  ppt_platform_sppt
mcu_powersave   panel_overdrive  panel_hd_mode  screen_auto_brightness  mini_led_mode
```

**⚠️ `charge_mode = 50` — sürücü hatası/eksiği (yeni bulgu).**
`type=enumeration`, `possible_values=0;1;2`, ama `current_value=50` (0x32). Sebep:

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

Yalnız PRESENCE biti maskeleniyor; **ham DSTS değeri olduğu gibi sysfs'e basılıyor.**
ASUS ABI belgesi `charge_mode` için `1=barrel, 2=USB-C, 3=her ikisi` diyor; 50 bu
kümede yok. **`gud`/GUI `charge_mode`'u enum olarak göstermemeli** — ham sayı olarak
gösterip yorumsuz bırakmalı, ya da hiç göstermemeli.

**Kaynaklar §3**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-armoury.h
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h (7.2-rc5 DMI listesi)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-firmware-attributes
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 — AbdElRahman Soliman, "[PATCH] platform/x86: asus-armoury: add support for FX517ZR", 2026-07-29
- https://api.github.com/repos/torvalds/linux/commits/f72c8ab57927 — "fix only DC tunables being available"
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/20250813165620.1131127-3-benato.denis96@gmail.com/ — v11 serisi

---

## 4. `asus_custom_fan_curve` hwmon — semantik ve 0-255 / yüzde meselesi

### 4.1 Attribute listesi ve görünürlük

hwmon cihazı `asus-wmi.c:3957` içinde kaydediliyor:

```c
	hwmon = devm_hwmon_device_register_with_groups(
		dev, "asus_custom_fan_curve", asus, asus_fan_curve_attr_groups);
```

Attribute'lar (`FAN_CURVE_POINTS = 8`, üç fan: CPU=pwm1, GPU=pwm2, MID=pwm3):

```c
static SENSOR_DEVICE_ATTR_RW(pwm1_enable, fan_curve_enable, FAN_CURVE_DEV_CPU);
static SENSOR_DEVICE_ATTR_2_RW(pwm1_auto_point1_temp, fan_curve, FAN_CURVE_DEV_CPU, 0);
... (point2..point8)
static SENSOR_DEVICE_ATTR_2_RW(pwm1_auto_point1_pwm, fan_curve,
				FAN_CURVE_DEV_CPU | FAN_CURVE_PWM_MASK, 0);
... (point2..point8)
/* aynısı pwm2 = GPU, pwm3 = MID için */
```

Görünürlük:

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

**Bu makinede canlı:** `pwm3_*` (MID fan) **yok**. Sebep boot günlüğünde:

```
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
```

`0x00110032 = ASUS_WMI_DEVID_MID_FAN_CURVE`, `-19 = ENODEV`. **Bu makinede orta fan
yok** — kullanıcının "orta fan ölü" tespiti doğrulandı, hem de kaynak günlük satırıyla.

Canlı dizin listesi (`hwmon7`, `name=asus_custom_fan_curve`):
```
pwm1_enable  pwm1_auto_point1..8_temp  pwm1_auto_point1..8_pwm
pwm2_enable  pwm2_auto_point1..8_temp  pwm2_auto_point1..8_pwm
name  device  power  subsystem  uevent
```
(34 eğri attribute'u + 2 enable. `pwm3_*` yok.)

### 4.2 ❌ ÇELİŞKİ: `pwmN_enable` semantiği belgelerde TERS

**Mevcut belgeler** (`01-donanim-gercekleri.md`, `04-sysfs-haritasi.md`,
`02-yol-haritasi.md`) hep şunu diyor:

> `pwmN_enable` = **2** → özel eğri devrede. **1** → firmware'in kendi eğrisi.

**Çekirdek kodu bunun tam tersini söylüyor** (`asus-wmi.c:3678`):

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

**Doğru tablo:**

| değer | anlam | not |
|---|---|---|
| **1** | **özel eğri AÇIK** (`enabled = true`) — eğri firmware'e yazılıyor | hwmon standardında "manual" |
| **2** | **özel eğri KAPALI** — firmware kendi eğrisini kullanıyor | hwmon standardında "automatic" |
| **3** | fabrika varsayılanını firmware'den **yeniden oku**, sonra kapat | yalnız yazma; okuma asla 3 dönmez |
| başka | `-EINVAL` | |

Bu, **hwmon ABI standardının** da söylediği şey
(`Documentation/ABI/testing/sysfs-class-hwmon`, ham):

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

**Bu makinede canlı ölçüm (2026-07-31):**

```
/sys/class/hwmon/hwmon7/pwm1_enable = 2
/sys/class/hwmon/hwmon7/pwm2_enable = 2
```

→ **Şu anda özel fan eğrisi DEVREDE DEĞİL.** `04-sysfs-haritasi.md`'de aynı değerler
"pwm1_enable=2 pwm2_enable=2 → özel eğri devrede (profil: custom)" diye yorumlanmış;
o yorum yanlıştı. `custom` etiketi fan eğrisiyle değil, §1.4'teki
`platform_profile = custom` ile ilgiliydi — iki ayrı "custom" karıştırılmış.

**Bu, bir sürü şeyi açıklıyor:**
- Ölçülen eğri değerlerinin **tam olarak** `floor(yüzde × 255/100)` kafesinde olması:
  bunlar hiç düzenlenmemiş **fabrika değerleri**, sürücünün firmware'den okuduğu hâli.
- "Boştayken fanlar 0 RPM" gözlemi de firmware eğrisinin davranışı.

### 4.3 ❌ ÇELİŞKİ + DÜZELTME: 0-255 ↔ yüzde dönüşümü ve doğru kafes

**Çekirdekteki iki dönüşüm (ham):**

Okuma (firmware → sürücü cache'i), `asus-wmi.c:3509`:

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

Yazma (sürücü cache'i → firmware), `asus-wmi.c:3620`:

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

Yani:
```
okuma:  raw  = (255 * pct) / 100      (tam sayı bölmesi → floor)
yazma:  pct  = (100 * raw) / 255      (tam sayı bölmesi → floor)
```

**Kullanıcının kuralı `floor(yüzde × 255 / 100)` OKUMA kafesidir ve YAZMADA KARARLI
DEĞİLDİR.** Hesaplandı (101 yüzde değerinin tamamı için):

```
floor kafesi round-trip BOZAN yüzde sayısı: 95 / 101
ceil  kafesi round-trip BOZAN yüzde sayısı:  0 / 101
```

Yani **`floor` kafesine oturtmak eğrinin aşağı yürümesini ENGELLEMİYOR — sebebi.**

**Ölçülmüş CPU eğrisinin round-trip'i (04-sysfs-haritasi.md değerleri):**

```
raw   2 -> %  0 -> geri okuma   0   (kayıp 2)
raw  12 -> %  4 -> geri okuma  10   (kayıp 2)
raw  28 -> % 10 -> geri okuma  25   (kayıp 3)
raw  45 -> % 17 -> geri okuma  43   (kayıp 2)
raw  56 -> % 21 -> geri okuma  53   (kayıp 3)
raw  86 -> % 33 -> geri okuma  84   (kayıp 2)
raw 112 -> % 43 -> geri okuma 109   (kayıp 3)
raw 130 -> % 50 -> geri okuma 127   (kayıp 3)
```

**GPU eğrisi:**

```
raw   2 -> %  0 -> geri okuma   0   (kayıp 2)
raw  12 -> %  4 -> geri okuma  10   (kayıp 2)
raw  28 -> % 10 -> geri okuma  25   (kayıp 3)
raw  43 -> % 16 -> geri okuma  40   (kayıp 3)
raw  56 -> % 21 -> geri okuma  53   (kayıp 3)
raw  81 -> % 31 -> geri okuma  79   (kayıp 2)
raw 102 -> % 40 -> geri okuma 102   (kayıp 0)   ← 255*40/100 == 102 tam bölünüyor
raw 117 -> % 45 -> geri okuma 114   (kayıp 3)
```

**✅ Doğru kural: `raw = ceil(yüzde × 255 / 100)`** — yani floor kafesinin bir üstü.
Kararlılık kanıtı (0..100 arası tüm yüzdelerde `(100*raw)/255 == yüzde`):

```
%  1 -> raw   3 -> %  1     (floor olsaydı raw 2 -> % 0)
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

Rust'ta:

```rust
/// Firmware'in birimi yüzde; sysfs'in birimi 0-255.
/// ceil kafesi round-trip kararlı, floor kafesi DEĞİL.
#[inline]
fn yuzde_to_raw(pct: u8) -> u8 {
    debug_assert!(pct <= 100);
    ((255u32 * pct as u32).div_ceil(100)) as u8
}

/// Sürücünün okuma dönüşümünün aynısı (dogrulama icin).
#[inline]
fn raw_to_yuzde(raw: u8) -> u8 {
    ((100u32 * raw as u32) / 255) as u8
}
```

**Kesin öneri:** `gu-core` fan eğrisini **yüzde** olarak tutsun (0-100, tek doğruluk
kaynağı), sysfs'e yazarken `yuzde_to_raw()` ile çevirsin, okurken `raw_to_yuzde()` ile
geri çevirsin. Raw değeri hiç saklamasın. Böylece "aşağı yürüme" matematiksel olarak
imkânsız hale gelir.

### 4.4 ⚠️ Fan eğrisi geri okuması firmware'den DEĞİL, sürücü cache'inden geliyor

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

→ `data->percents[index]` **RAM'deki kopya.** Firmware'e hiç gidilmiyor.

**Sonuç: fan eğrisinde "yaz, geri oku, doğrula" HİÇBİR ŞEY DOĞRULAMAZ.** Yazdığın
değeri aynen geri okursun; firmware'in ne aldığını göremezsin. Kullanıcının belgelerinde
merkezi olan "değeri değil etkiyi doğrula" kuralının bu alanda **tek geçerli biçimi**:
- `asus` hwmon'daki `fan1_input` / `fan2_input` RPM'ini izle, ya da
- `pwmN_enable=3` yazıp **firmware'den taze okuma** tetikle ve sonucu karşılaştır
  (bu **eğriyi kapatır** ve fabrika değerlerini geri getirir — dikkat).

Firmware'e giden tek okuma yolu:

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

> **Dikkat çeken detay:** `mode` argümanı **takas ediliyor** — `SILENT(2)` sorgusu
> firmware'e `1`, `OVERBOOST(1)` sorgusu `2` olarak gidiyor. Yorum satırı sebebi
> açıklıyor: `/* DEVID_<C/G>PU_FAN_CURVE is switched for OVERBOOST vs SILENT */`.
> Yani ASUS firmware'inde eğri indeksleri ile profil indeksleri **ters**.
> asusd'nin `SetCurvesToDefaults(Quiet)` → `ENOTSUP` hatasıyla doğrudan ilgisi yok
> ama profil başına eğri yönetimi yazacaksan bu takası bilmen gerekiyor.

### 4.5 Yazma protokolü — doğru sıra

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

**Tek bir noktaya yazmak bile eğriyi KAPATIYOR.** Doğru sıra:

```
1. 16 değeri yaz (8 temp + 8 pwm), sırası önemsiz — hepsi cache'e gidiyor,
   firmware'e hiçbiri gitmiyor, her yazma enabled=false yapıyor
2. pwmN_enable = 1 yaz   → fan_curve_write() çalışır, TEK WMI çağrısıyla
                            8 noktanın hepsi firmware'e gider
3. fanN_input RPM'ini izleyerek ETKİYİ doğrula
```

Ve **profil değiştikten sonra 2. adımı tekrarla** (§2.3).

`fan_curve_write()` dört 32-bit argüman kullanıyor, her biri 4 baytlık paket:

```
arg1 = temps[0] | temps[1]<<8 | temps[2]<<16 | temps[3]<<24
arg2 = temps[4] | temps[5]<<8 | temps[6]<<16 | temps[7]<<24
arg3 = pct[0]   | pct[1]<<8   | pct[2]<<16   | pct[3]<<24      (pct = 100*raw/255)
arg4 = pct[4]   | pct[5]<<8   | pct[6]<<16   | pct[7]<<24
```
→ `ASUS_WMI_METHODID_DEVS(device_id, arg1, arg2, arg3, arg4)`.
`FAN_CURVE_BUF_LEN = 32` (okuma tamponu: 8 temp + 8 pct + dolgu).

### 4.6 Sıcaklıklar ve güvenlik

Çekirdek **hiçbir doğrulama yapmıyor** — `kstrtou8` dışında sınır kontrolü yok.
Azalan sıcaklık dizisi, ters eğri, hepsi kabul ediliyor. `01-donanim-gercekleri.md`'deki
"firmware katlanmış eğriyi reddetmiyor, saçmalık olarak okuyor" tespiti çekirdek
tarafında da geçerli: **tek koruma senin uygulamanda olacak.**

G-Helper'ın 70 °C üstü asgari duty kuralı (`(sıcaklık − 70) × 1,2` yüzde)
`gu-core`'da uygulanmalı — çekirdekte karşılığı yok.

**Kaynaklar §4**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c (satır 3507–4002: "Custom fan curves" bölümü)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-class-hwmon
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/hwmon/sysfs-interface.rst

---

## 5. 🏗 sysfs'i izleme — MİMARİ KARAR (koddan doğrulanmış)

Bu bölüm `00-STRATEJI.md` §8'deki açık ucu ("gud'un yeniden dayatma periyodu: sabit
aralık mı, yoksa yalnız inotify olayında mı?") kapatıyor.

### 5.1 Temel: `kernfs_notify()` — poll ve inotify AYNI kaynaktan besleniyor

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

fsnotify tarafı (`kernfs_notify_workfn`):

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

**Cevaplar:**

- **inotify sysfs'te ÇALIŞIR MI? EVET** — ama yalnız `IN_MODIFY` ve yalnız sürücü
  `sysfs_notify()` çağırdığında. Dosya içeriği "değiştiği" için değil, sürücü
  bildirdiği için gelir. Bildirmeyen bir attribute'un değeri değişse bile **hiçbir
  inotify olayı gelmez.**
- **poll()/select() ÇALIŞIR MI? EVET** — aynı `kernfs_notify()` çağrısından, ama
  **anında** (workqueue'ya uğramadan). Dolayısıyla **poll(), inotify'dan düşük
  gecikmelidir.**
- İkisi de aynı ön koşula bağlı: sürücünün `sysfs_notify()` çağırması.

`kernfs_generic_poll()` — üstündeki yorum çekirdeğin kendi kullanım talimatı, aynen:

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

**Kullanım kuralları (çekirdeğin kendi ifadesiyle):**
1. `EPOLLPRI` (+ `EPOLLERR`) bekle, `EPOLLIN` değil.
2. Olay geldikten sonra ya dosyayı kapat-aç, ya `lseek(fd, 0, SEEK_SET)` + yeniden oku.
   **Okumazsan `of->event` güncellenmez ve poll sonsuz döngüye girer.**
3. **Bir attribute'un poll'u destekleyip desteklemediği userspace'ten anlaşılamaz** —
   hata dönmez, sadece hiç uyanmaz. **Bu yüzden her poll'a zaman aşımı koy.**

**Bu makinede boş poll testi (2026-07-31, salt okuma, 0.4 s zaman aşımı):**

```
/sys/firmware/acpi/platform_profile                         deger='custom'  epoll -> []  (timeout)
/sys/class/platform-profile/platform-profile-0/profile      deger='quiet'   epoll -> []  (timeout)
/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy   deger='2'       epoll -> []  (timeout)
/sys/class/hwmon/hwmon7/pwm1_enable                         deger='2'       epoll -> []  (timeout)
/sys/class/power_supply/ACAD/online                         deger='1'       epoll -> []  (timeout)
/sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference  deger='power'  epoll -> []  (timeout)
```

→ Hiçbirinde sahte uyanma yok; açılışta `of->event` doğru senkronize ediliyor.

### 5.2 `sysfs_notify()` çağrı yerleri — ilgili olanların TAMAMI

**`drivers/acpi/platform_profile.c`:**

| fonksiyon | ne bildiriyor |
|---|---|
| `profile_store()` (sınıf düğümüne yazma) | `sysfs_notify(acpi_kobj, NULL, "platform_profile")` **yalnız toplu düğüm** |
| `_notify_class_profile()` | `sysfs_notify(&handler->dev.kobj, NULL, "profile")` **+** `kobject_uevent(&handler->dev.kobj, KOBJ_CHANGE)` |
| `platform_profile_store()` (toplu düğüme yazma) | her cihaz için `_store_and_notify()` → `_notify_class_profile()`, sonra `sysfs_notify(acpi_kobj, ..., "platform_profile")` |
| `platform_profile_notify(dev)` (dışa açık API) | `_notify_class_profile()` + `sysfs_notify(acpi_kobj, ...)` |
| `platform_profile_cycle()` | `_store_and_notify()` her cihaza + `sysfs_notify(acpi_kobj, ...)` |
| `platform_profile_register()` / `_remove()` | `sysfs_notify(acpi_kobj, ..., "platform_profile")` |

**`drivers/platform/x86/asus-wmi.c`** — `sysfs_notify` çağıran attribute'ların tam
listesi (satır numaralarıyla):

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
4031  throttle_thermal_policy      ← throttle_thermal_policy_write() içinde
```
(7.2-rc5'te bir de `keystone` ekleniyor.)

**`drivers/platform/x86/asus-armoury.c`:** `sysfs_notify(kobj, NULL, attr->attr.name)`
`armoury_attr_uint_store()` ve birkaç özel store fonksiyonunda — yani
**asus-armoury attribute'ları yalnız YAZILDIKLARINDA bildiriyor**, dışarıdan değişimde
değil. İzleme için işe yaramazlar.

**Bildirim YAPMAYAN, dolayısıyla poll/inotify ile izlenemeyen şeyler:**

```
asus_custom_fan_curve/*        (pwmN_enable dahil — hiç sysfs_notify yok)
asus hwmon fanN_input          (RPM — periyodik okuma şart)
cpufreq/energy_performance_preference
powercap/intel-rapl:*/constraint_*_power_limit_uw
/sys/class/platform-profile/*/choices
```

> ⚠️ **EPP izlenemez.** `00-STRATEJI.md`'deki tuzak 3b ("asusd EPP'yi geri alıyor")
> için olay tabanlı çözüm **yok**. Tek yol: profil değişimi bildirimi geldiğinde
> **+250 ms ve +2 s sonra EPP'yi geri okumak** — ki strateji belgesi zaten bunu
> öngörmüş. Bu araştırma o kararı doğruluyor: **başka yolu yok.**

### 5.3 🔑 UYANDIRMA MATRİSİ — hangi yazma yolu hangi düğümü bildiriyor

Dört yazma yolu var. Kod izlenerek çıkarıldı (v7.1):

| yazma yolu | `acpi/platform_profile` | sınıf `…/profile` | `throttle_thermal_policy` | udev `KOBJ_CHANGE` |
|---|:---:|:---:|:---:|:---:|
| **A.** sınıf düğümüne yazma<br>`echo quiet > /sys/class/platform-profile/platform-profile-N/profile` | ✅ | **❌** | ✅ | **❌** |
| **B.** toplu düğüme yazma<br>`echo balanced > /sys/firmware/acpi/platform_profile` (ppd, asusd) | ✅ | ✅ | ✅ | ✅ |
| **C.** Fn tuşu (0xae/0x99) → `platform_profile_cycle()` | ✅ | ✅ | ✅ | ✅ |
| **D.** `throttle_thermal_policy` düğümüne yazma | ✅ | ✅ | ✅ | ✅ |

**Zincirler:**

```
A: profile_store()
     → _store_class_profile() → asus_wmi_platform_profile_set()
         → throttle_thermal_policy_write() → sysfs_notify(ttp)          ✅
     → sysfs_notify(acpi_kobj, "platform_profile")                      ✅
     (kendi 'profile' attribute'unu bildirmiyor, uevent atmıyor)        ❌ ❌

B: platform_profile_store()
     → her cihaz: _store_and_notify()
         → _store_class_profile() → ... → sysfs_notify(ttp)             ✅
         → _notify_class_profile() → sysfs_notify(profile)              ✅
                                   → kobject_uevent(KOBJ_CHANGE)        ✅
     → sysfs_notify(acpi_kobj, "platform_profile")                      ✅

C: platform_profile_cycle()  → B ile aynı son iki adım                  ✅✅✅✅

D: throttle_thermal_policy_store()
     → throttle_thermal_policy_write() → sysfs_notify(ttp)              ✅
     → platform_profile_notify(asus->ppdev)
         → _notify_class_profile() → sysfs_notify(profile) + uevent     ✅ ✅
         → sysfs_notify(acpi_kobj, "platform_profile")                  ✅
```

**A yolundaki asimetri çekirdek kodunda böyle** (`profile_store`, satır 203–222):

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

	sysfs_notify(acpi_kobj, NULL, "platform_profile");   /* ← yalnız TOPLU düğüm */

	return count;
}
```

`_notify_class_profile(dev, NULL)` çağrısı **eksik.** Muhtemelen bir çekirdek hatası
(ya da bilinçli, "kendi yazdığını kendine bildirme" mantığı) ama sonuç şu:

> **A yolu, `gud`'un ve `asus-profil-oto`'nun kullandığı yoldur.** Yani `gud` kendi
> yazdığı sınıf düğümünü izliyorsa **kendi yazımını görmez** — bu iyi (geri besleme
> döngüsü yok) ama **başka bir işlem aynı düğüme yazarsa onu da görmez** — bu kötü.

### 5.4 📌 KARAR: `gud` profil değişimini nasıl öğrenmeli

**Birincil izleme noktası: `/sys/firmware/acpi/platform_profile`, `poll(POLLPRI)`.**

Gerekçe:
- **Dört yazma yolunun dördünde de uyandırılıyor** (tek düğüm bu özelliği taşıyor,
  `throttle_thermal_policy` ile birlikte).
- `CONFIG_ASUS_WMI_DEPRECATED_ATTRS`'ten **bağımsız**, kaldırılma planı yok.
- Sağlayıcı sayısından bağımsız, indeks kayması sorunu yok — **yolu sabit.**
- **Değerini kullanma** (`custom` diyor); sadece tetikleyici olarak kullan.

**Uyandıktan sonra yapılacaklar:**
```
1. lseek(fd, 0, SEEK_SET); read(fd)     ← zorunlu, yoksa poll bir daha uyanmaz
2. platform-profile-* dizinlerini name=asus-wmi ile YENİDEN çöz (indeks kaymış olabilir)
3. sınıf düğümünden gerçek profili oku
4. throttle_thermal_policy varsa etkiyi teyit et (0/1/2)
5. EPP'yi geri oku; +250 ms ve +2 s sonra tekrar oku (tuzak 3b)
6. sahiplik ihlali varsa yeniden dayat
```

**İkincil: `throttle_thermal_policy`, `poll(POLLPRI)`** — aynı dört yolda uyanıyor **ve**
değeri anlamlı (0/1/2, etki teyidi). Ama:
- `CONFIG_ASUS_WMI_DEPRECATED_ATTRS` kapatılırsa **dosya hiç olmaz**;
- `throttle_thermal_policy_write()` bildirim atarken **firmware hatasını yok sayıyor**,
  yani "uyandım" ≠ "değişti".
→ **Varsa kullan, yoksa sessizce vazgeç.** Asla tek dayanak yapma.

**Üçüncül: udev, `SUBSYSTEM=="platform-profile", ACTION=="change"`.** Çalışıyor —
sınıf cihazı gerçek bir udev cihazı:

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

**Ama A yolunu kaçırıyor** (matriste ❌) → tek başına yetersiz. AC/DC olayları için
udev zaten şart (`SUBSYSTEM=="power_supply", KERNEL=="ACAD"`), profil için **ek**
olarak kullanılabilir.

**Kullanılmaması gerekenler:**
- ❌ Sınıf düğümünün kendi `profile` attribute'unu izlemek — A yolunu kaçırıyor.
- ❌ Yalnız periyodik yoklama — gereksiz, olay mekanizması var.
- ❌ `inotify` — çalışır ama poll'a göre iki dezavantajı var: (a) workqueue gecikmesi,
  (b) `platform-profile-N` yolu oynadığı için watch'ın yeniden kurulması gerekiyor.
  `asusd` bunu yapıyor ve **bu yüzden yarış yaşıyor** (§5.5).

**Periyodik yeniden dayatma gerekli mi? EVET, ama küçük.** Çünkü:
- EPP hiç bildirim atmıyor → §5.2;
- fan eğrisi `enabled` bayrağı hiç bildirim atmıyor ve **her profil değişiminde
  sıfırlanıyor** → §2.3;
- `throttle_thermal_policy_write()` hatayı yutuyor → yazım sessizce düşmüş olabilir.

**Önerilen (`ÇIKARIM`, ölçülerek ayarlanmalı):** olay tabanlı ana döngü + olaydan
**+250 ms / +2 s** sonra iki teyit okuması (strateji belgesindeki `GeriAlindi` tasarımı)
+ **30 s'lik düşük frekanslı "nöbet" taraması** (EPP, fan `enabled`, RAPL, şarj eşiği).
Sabit 1 s yoklama gereksiz ve pil düşmanı.

### 5.5 asusd bugün ne yapıyor — ve neden yarış yaşıyor

`asusctl` kaynağı (`rog-platform/src/macros.rs`):

```rust
concat_idents::concat_idents!(fn_name = monitor_, $attr_name {
    pub fn fn_name(&self) -> Result<inotify::Inotify> {
        ...
        let inotify = inotify::Inotify::init()?;
        inotify.watches().add(path, inotify::WatchMask::MODIFY)
        ...
        return Ok(inotify);
```

`asusd/src/lib.rs`, `task_watch_item!` makrosu:

```rust
watch.into_event_stream(&mut buffer).unwrap().for_each(|_| async {
    if let Ok(value) = ctrl.$name() {          // yeni değeri zbus metodundan al
        if ctrl.config.lock().await.$name != value {
            log::debug!("{} was changed to {} externally", $name_str, value);
            ...
```

→ **`inotify` + `WatchMask::MODIFY`.** Kullanıcının "asusd profil düğümünü inotify ile
izliyor" tespiti **doğrulandı** (kaynak koddan).

`asusd/src/ctrl_platform.rs` içinde bir de şu yorum var (satır ~676):
```
// platform profile watcher, otherwise the watcher races us and reads
```
→ Geliştiricinin kendisi yarış olduğunu biliyor. Ayrıca satır 474:
```
// TODO: watch for external changes
```

**Uygulaman için ders:** asusd'nin `watch_platform_profile changed` → EPP yeniden
uygulama davranışı (tuzak 3b) tam olarak bu inotify akışından geliyor. `gud` bu
davranışı **taklit etmemeli**; `platform_profile_linked_epp: false` ile asusd'yi
devre dışı bırakma kararı (strateji Faz 1) doğru.

### 5.6 Hazır kod iskeleti (Rust, `gu-core` için)

```rust
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::os::fd::AsRawFd;

/// Toplu ACPI dugumunu tetikleyici olarak izler.
/// DEGERINI KULLANMA - bu makinede neredeyse hep "custom" doner (bkz. §1.4).
/// Dort yazma yolunun dordunde de uyandirilir (bkz. §5.3 matrisi).
pub struct ProfilTetikleyici {
    f: File,
    tampon: [u8; 64],
}

impl ProfilTetikleyici {
    pub fn ac() -> std::io::Result<Self> {
        let mut f = File::open("/sys/firmware/acpi/platform_profile")?;
        let mut tampon = [0u8; 64];
        // acilis okumasi: of->event'i senkronla
        let _ = f.read(&mut tampon)?;
        Ok(Self { f, tampon })
    }

    /// EPOLLPRI bekler. Donus: true = olay geldi, false = zaman asimi.
    /// ZAMAN ASIMI ZORUNLU: cekirdek, bir attribute'un poll destekleyip
    /// desteklemedigini userspace'e bildirmiyor (kernfs_generic_poll yorumu).
    pub fn bekle(&mut self, zaman_asimi_ms: i32) -> std::io::Result<bool> {
        let mut pfd = libc::pollfd {
            fd: self.f.as_raw_fd(),
            events: libc::POLLPRI | libc::POLLERR,
            revents: 0,
        };
        let n = unsafe { libc::poll(&mut pfd, 1, zaman_asimi_ms) };
        if n < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if n == 0 {
            return Ok(false);
        }
        // ZORUNLU: basa sar + oku, yoksa poll bir daha asla uyanmaz
        self.f.seek(SeekFrom::Start(0))?;
        let _ = self.f.read(&mut self.tampon)?;
        Ok(true)
    }
}
```

**Kaynaklar §5**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/fs/kernfs/file.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/acpi/platform_profile.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/asus-wmi.c
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/macros.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/lib.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/ctrl_platform.rs

---

## 6. WMI'ye userspace erişimi — `/dev/wmi-*` var mı?

### 6.1 Sonuç önce: kullanıcının ölçümü DOĞRU, ASUS için böyle bir arayüz YOK

```
$ ls -la /dev/wmi*
zsh: no matches found: /dev/wmi*
```

Ve bu **arıza değil, tasarım.** ASUS sürücülerinin hiçbirinde `miscdevice` yok.

### 6.2 WMI veri yolunun userspace'e verdiği HER ŞEY

`Documentation/ABI/testing/sysfs-bus-wmi` (v7.1) — dosyanın **tamamı**:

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

**Hepsi bu.** Metot çağırma dosyası yok, veri bloğu okuma/yazma dosyası yok.
Kod tarafında da öyle — `drivers/platform/wmi/core.c` içindeki tüm sysfs attribute'ları:

```c
static DEVICE_ATTR_RO(modalias);
static DEVICE_ATTR_RO(guid);
static DEVICE_ATTR_RO(instance_count);
static DEVICE_ATTR_RO(expensive);
static DEVICE_ATTR_RO(notify_id);
static DEVICE_ATTR_RO(object_id);
static DEVICE_ATTR_RO(setable);
```

**Tamamı `_RO`.** Metot çağırma API'lerinin hepsi `EXPORT_SYMBOL_GPL` — yani
**yalnız çekirdek içi**:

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

### 6.3 Karşılaştırma: Dell nasıl yapıyor (ve ASUS neden yapmıyor)

`/dev/wmi-*` char device'ları **WMI veri yolunun genel özelliği değil**, sürücüye özel
bir tercih. `drivers/platform/x86/dell/dell-smbios-wmi.c`:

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

**Kritik nokta `dell_smbios_call_filter()`** — Dell userspace'e serbest çağrı **vermiyor**,
beyaz listeden geçiriyor. Yani "ASUS da böyle yapsın" demek, ASUS'ta da bir filtre
tasarlamak demek; upstream bunu güvenlik gerekçesiyle kolay kabul etmiyor.

`wmi-bmof` sürücüsü (bu makinede yüklü) yalnız **BMOF ikili blobunu** okutuyor
(`/sys/bus/wmi/devices/05901221-.../bmof`), metot çağırmıyor:

```
Documentation/wmi/driver-development-guide.rst:
  The ``wmi-bmof`` driver exposes this information to userspace, see
  Documentation/wmi/devices/wmi-bmof.rst.
  In order to retrieve the decoded Binary MOF information, use the following
  command (requires root):
    ./bmf2mof /sys/bus/wmi/devices/05901221-D566-11D1-B2F0-00A0C9062910[-X]/bmof
```

> **Bu bir fırsat:** BMOF blob'u, firmware'in WMI metot imzalarının **makine tarafından
> okunabilir tanımıdır.** Kullanıcı DSDT'yi elle çözdü; BMOF ondan daha yapılandırılmış
> bilgi verebilir (metot adları, parametre tipleri, sınıf adları). `bmfdec` / `bmf2mof`
> araçlarıyla çözülür. **DSDT analizini doğrulamak/tamamlamak için ikinci bir kaynak.**

### 6.4 Bu makinedeki WMI cihazları (canlı)

```
$ ls /sys/bus/wmi/devices/
05901221-D566-11D1-B2F0-00A0C9062910-3      ← BMOF veri blobu
05901221-D566-11D1-B2F0-00A0C9062910-5      ← BMOF veri blobu
05901221-D566-11D1-B2F0-00A0C9062910-8      ← BMOF veri blobu
0B3CBB35-E3C2-45ED-91C2-4C5A6D195D1C-7      ← ASUS_NB_WMI_EVENT_GUID (asus-armoury alias)
1F13AB7F-6220-4210-8F8E-8BB5E71EE969-4
2BC49DEF-7B15-4F05-8BB7-EE37B9547C0B-1
603E9613-EF25-4338-A3D0-C46177516DB7-0
97845ED0-4E6D-11DE-8A39-0800200C9A66-6      ← ASUS_WMI_MGMT_GUID (DEVS/DSTS burada)
A6FEA33E-DABF-46F5-BFC8-460D961BEC9F-2

$ modinfo wmi | head -2
filename: /lib/modules/7.1.5-1-cachyos/kernel/drivers/platform/wmi/wmi.ko.zst
author:   Carlos Corbacho
```

> **İsimlendirme notu:** cihaz adlarındaki `-N` soneki **yeni** adlandırma şeması.
> `CONFIG_ACPI_WMI_LEGACY_DEVICE_NAMES` kapalıysa (bu makinede öyle) GUID'e örnek
> indeksi ekleniyor. Kconfig metni:
> ```
> config ACPI_WMI_LEGACY_DEVICE_NAMES
> 	bool "Use legacy WMI device naming scheme"
> 	help
> 	  Say Y here to force the WMI driver core to use the old WMI device naming
> 	  scheme when creating WMI devices. Doing so might be necessary for some
> 	  userspace applications but will cause the registration of WMI devices with
> 	  the same GUID to fail in some corner cases.
> ```
> **Uygulaman GUID yollarını sabit yazmasın** — bu sonek dağıtım yapılandırmasına bağlı.

### 6.5 Tek gerçek kapı: `driver_override` + kendi modülün

`driver_override` (Şubat 2024'te eklendi) bir WMI cihazını **kendi yazdığın modüle**
bağlamanı sağlıyor:

```bash
echo gu-wmi > /sys/bus/wmi/devices/97845ED0-4E6D-11DE-8A39-0800200C9A66-6/driver_override
```

Ama modülü yine sen yazacaksın (out-of-tree, DKMS, secure boot imzası...). Bu
**`00-STRATEJI.md` §0'daki "kapsam dışı"** kararını değiştirmiyor — sadece kapının
nerede olduğunu gösteriyor.

**KESİN SONUÇ:** `01-donanim-gercekleri.md`'deki

> "ASUS WMI Management GUID `97845ED0-...` sysfs'te görünüyor ama düğümde metot çağırma
> dosyası, char device veya bağlı sürücü yok."

tespiti **koddan ve ABI belgesinden tam olarak doğrulandı.** `asus-wmi`'nin bağlı
olduğu doğru (modül yüklü, `asus_wmi` `hid_asus`+`asus_armoury`+`asus_nb_wmi`
tarafından kullanılıyor) — kastedilen "userspace'ten çağrılabilir arayüz yok" ise
doğru.

**Kaynaklar §6**
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/ABI/testing/sysfs-bus-wmi
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/core.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Kconfig
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Makefile
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/x86/dell/dell-smbios-wmi.c
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/driver-development-guide.rst
- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/wmi/devices/wmi-bmof.rst

---

## 7. 2026 yamaları — birleşenler ve gelmekte olanlar

### 7.1 `asus-wmi.c` 2026 commit'leri (mainline, master dalı)

| commit | tarih | başlık |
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

`asus-armoury.c` 2026: yalnız `d2d2e7c8fb37` (mini-LED MODE2 düzeltmesi, 2026-05-17)
ve iki treewide alloc dönüşümü. **v7.1 ile 7.2-rc5 arasında `asus-armoury.c` farkı YOK.**

### 7.2 ⚠️ 7.2'DE GELEN REGRESYON RİSKİ — şarj eşiği

Bu, uygulamayı **doğrudan** ilgilendiriyor.

**7.1'deki davranış (`asus-wmi.c` v7.1, `asus_wmi_battery_add`):**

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

→ Çekirdek boot'ta EC'ye **hiçbir şey yazmıyor**; kullanıcı yazana kadar okuma
`-ENODATA` veriyor. Bu makinede `80` okunuyor çünkü **asusd** yazıyor.

Commit `186bf9031666` (2026-03-04, Denis Benato) gerekçesi:
> "Users are complaining for the battery limit being reset at 100% during the boot
> process while the general consensus appears to not apply unsolicited hardware
> changes, therefore stop resetting the battery charge limit at boot and return
> -ENODATA on charge_end_threshold to signal for an unknown limit."

**7.2'de (master) GERİ ALINDI** — commit `78bf392ba77d` (2026-07-10):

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

Gerekçe:
> "A userspace regression has been observed leaving the battery charging threshold
> unconfigured, so while the fix is being shipped revert the change keeping the
> infrastructure in place to return to the preferred behaviour as soon as it's
> appropriate to do."
> `Fixes: 186bf9031666`
> Link: https://gitlab.freedesktop.org/upower/upower/-/work_items/347

**→ 7.2'ye geçtiğinde her boot'ta EC'ye zorla `100` yazılacak.** `gud` şarj limitini
yönetecekse **boot'ta yeniden dayatmak zorunda**, ve `charge_control_end_threshold`
okuması artık `-ENODATA` yerine `100` verecek. Bu ikisi arasındaki fark
`gu-core`'un `Sonuc::GeriAlindi` mantığını tetikleyebilir — **sürüm kontrolü şart.**

Ayrıca `upower`'ın 347 numaralı iş kalemi bekleyen düzeltme; 7.3'te davranış tekrar
değişebilir. **Bu alanı sürüme göre dallandır, sabit varsayma.**

### 7.3 lore/marc'ta bekleyen 2026 yamaları (2026-07-31 itibarıyla)

`marc.info` üzerinden `linux-kernel` listesi taraması (lore Anubis arkasında):

| tarih | konu | yazar |
|---|---|---|
| 2026-07-29 | `[PATCH] platform/x86: asus-armoury: add support for FX517ZR` | AbdElRahman Soliman |
| 2026-07-28 | `[PATCH 0/2] platform/x86: asus-armoury: add Whisper Mode support` | Marco Scardovi |
| 2026-07-27 | `[PATCH v3 1/3] HID: asus: export asus_hid_fnlock_*` | (tartışma: Denis Benato, Ilpo Järvinen) |
| 2026-07-18 | `[PATCH v7 1/3] firmware: Move firmware attributes ...` | Derek J. Clark |
| 2026-07-13 | `[PATCH v6 0/3] firmware: Add ...` | Derek J. Clark |
| 2026-07-10 | `[GIT PULL] platform-drivers-x86 for v7.2-2` | Ilpo Järvinen |
| 2026-07-07 | `[PATCH v4 1/2] asus-armoury: fix Use-After-Free ... in driver init` | Marco Scardovi |
| 2026-07-07 | `[PATCH v4 2/2] asus-armoury: use cleanup ...` | Marco Scardovi |
| 2026-07-07 | `[PATCH] asus-armoury: update power ... / Add power limits ...` (çoklu) | çeşitli |
| 2026-07-05 | `[PATCH] platform/x86: asus-armoury: add support for H...` | Flávio Barroso |

**🔎 En ilginç: Whisper Mode.** Marco Scardovi'nin 2026-07-28 tarihli serisinden
(NeuroMarshal'ın tersine mühendisliği + firmware izleme analizi):

```
1. ASUS_WMI_DEVID_WHISPER_MODE   (0x0012007A):
   - Controls the BIOS-level Whisper Mode acoustic profile toggle (read/write boolean).

2. ASUS_WMI_DEVID_WHISPER_ENABLE (0x00090022):
   - Enables or disables Dynamic Whisper acoustic regulation (read/write boolean).

3. ASUS_WMI_DEVID_WHISPER_STATUS (0x00090023):
   - Reports status and allows runtime control over Dynamic Whisper state (read/write boolean).
```

Hans de Goede'nin itirazı ve Scardovi'nin cevabı (özet):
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

**→ Kullanıcı için somut eylem:** DSDT dökümünde `0x0012007A`, `0x00090022`, `0x00090023`
gövdelerini ara. Varsa **GU606AX'te Quiet profilinden bağımsız, üstelik daha iyi bir
akustik kontrol** var demektir ve bu yama birleştiğinde kullanılabilir olur. Kullanıcının
"63 device ID'nin 25'i gerçek" analizi bu üç ID'yi içeriyor mu — kontrol edilmeli.

**Diğer:** `firmware: Move firmware attributes ...` serisi (Derek J. Clark, v7'ye kadar
gelmiş) `firmware_attributes_class`'ı taşıyor — `asus-armoury`'nin sysfs yolunu
(`/sys/class/firmware-attributes/`) etkileyebilir. **Takip edilmeli.**

### 7.4 Yapısal değişiklik: WMI çekirdeği taşındı

`drivers/platform/x86/wmi.c` **artık yok.** Yeni yer:

```
drivers/platform/wmi/Makefile:
  wmi-y                 := core.o marshalling.o string.o
  obj-$(CONFIG_ACPI_WMI) += wmi.o
  obj-y                  += tests/
```

Modül dosyası: `/lib/modules/7.1.5-1-cachyos/kernel/drivers/platform/wmi/wmi.ko.zst`.
`marshalling.c` ve `string.c` yeni; WMI parametre serileştirmesi ve UTF-16 dönüşümü
ayrılmış. `tests/` dizini KUnit testleri içeriyor.

**Uygulama etkisi yok** (userspace ABI değişmedi) ama kaynak ararken yolu bilmek gerek.

**Kaynaklar §7**
- https://api.github.com/repos/torvalds/linux/commits?path=drivers/platform/x86/asus-wmi.c&sha=master
- https://api.github.com/repos/torvalds/linux/commits?path=drivers/platform/x86/asus-armoury.c&sha=master
- https://api.github.com/repos/torvalds/linux/commits/78bf392ba77d
- https://api.github.com/repos/torvalds/linux/commits/186bf9031666
- https://api.github.com/repos/torvalds/linux/commits/fac55d29581f
- https://marc.info/?l=linux-kernel&s=asus-armoury
- https://marc.info/?l=linux-kernel&m=178524749694028&w=2 — Whisper Mode tartışması
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 — FX517ZR yaması
- https://marc.info/?l=linux-kernel&m=178307554713762&w=2 — asus-armoury UAF düzeltmesi v3
- https://gitlab.freedesktop.org/upower/upower/-/work_items/347
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/platform/wmi/Makefile

---

## 8. Çelişkiler ve düzeltmeler — mevcut belgelerde değişmesi gerekenler

| # | belge | mevcut ifade | koddan/ölçümden doğru | önem |
|---|---|---|---|---|
| **1** | `01`, `04`, `02` | `pwmN_enable` = **2** → özel eğri devrede, **1** → firmware | **TERS.** 1 = özel eğri AÇIK, 2 = KAPALI, 3 = fabrikayı yeniden oku + kapat. `pwm1_enable=2` olan bu makinede **özel eğri şu an KAPALI.** | 🔴 kritik |
| **2** | `01` tuzak 4, `02` tuzak 4, `00-STRATEJI` §4 | Yazmadan önce `floor(yüzde × 255 / 100)` kafesine oturt | **Yanlış kafes.** floor = OKUMA kafesi; yazmada 101 değerin 95'i aşağı kayıyor. Doğrusu **`ceil(yüzde × 255 / 100)`** (= floor + 1), 101/101 kararlı. | 🔴 kritik |
| **3** | `02` tuzak 2, `00-STRATEJI` §4 kural 4 | "Yazdıktan sonra geri oku" (genel kural) | Fan eğrisi için **geçersiz**: `fan_curve_show()` firmware'i değil sürücü RAM cache'ini okuyor. Geri okuma yazdığını aynen verir, hiçbir şey doğrulamaz. | 🟠 yüksek |
| **4** | `01`, `02`, `00-STRATEJI` §0 | "Firmware'de gerçek olup çekirdeğin açmadığı üçlü: FanHysteresis, CORES_*, **GPU_POWER 0x00120098**" | `0x00120098` = `ASUS_WMI_DEVID_DGPU_SET_TGP`, `asus-armoury`'de **`nv_tgp` olarak AÇIK**. ENODEV sebebi DMI tablosu, "çekirdek açmıyor" değil. Diğer ikisi doğru. | 🟠 yüksek |
| **5** | `01` | "DSDT'de `0x001200A0` (PL1)" | `0x001200A0` = **PL2_SPPT**; PL1_SPL = `0x001200A3`. | 🟡 orta |
| **6** | `01` §Quiet | "SoC sağlayıcısını kaldırırsak ... ama yapılamaz" — tek çözüm sonucu düzeltmek | **Üçüncü bir yol var:** çekirdekteki `hidden_choices` mekanizması (6.15'ten beri) tam bu senaryo için. `asus-wmi` (ya da `soc_slider`) ~10 satırlık yamayla düzeltilirse ppd/GNOME yolu **kaynağında** düzelir. | 🟢 fırsat |
| **7** | `04-sysfs-haritasi.md` | `platform-profile-0 = SoC Power Slider`, `1 = asus-wmi` | 2026-07-31'de **tam tersi**. `name` kuralı doğru; tablodaki örnek değerler tarihe bağlı, referans alınmamalı. | 🟡 orta |
| **8** | `04` | `/sys/firmware/acpi/platform_profile = custom` (yorumsuz) | Bu **tanımlı** davranış (`_aggregate_profiles`, commit `494637cf5bf0`): iki sağlayıcı uyuşmayınca `custom`. Bu makinede neredeyse **daima** `custom` olacak. Değeri asla profil kaynağı yapma. | 🟡 orta |
| **9** | genel | asusd "inotify ile izliyor" | ✔ **doğrulandı** (`rog-platform/src/macros.rs`, `WatchMask::MODIFY`). Ama `gud` için **poll(POLLPRI) daha iyi** — inotify workqueue gecikmesi + yol kayması sorunu var. | 🟢 bilgi |
| **10** | `01` §PPT | "Sebep: sürücünün DMI tablosunda GU606 girdisi yok (`rog_tunables` NULL)" | ✔ **Tam olarak doğrulandı** — kod zinciri + `dmesg: No matching power limits found for this system` + 71 kartlık tablo listesi. | ✅ teyit |
| **11** | `01` §WMI | "userspace'ten keyfi WMI çağrısı yok" | ✔ **Doğrulandı** — WMI veri yolu sysfs'i tamamen `_RO` metadata, `miscdevice` yok, tüm çağrı API'leri `EXPORT_SYMBOL_GPL`. | ✅ teyit |
| **12** | yeni | — | **Her profil değişimi özel fan eğrisini kapatıyor** (`throttle_thermal_policy_write()` → `enabled = false`). Belgelerde hiç yok. | 🔴 yeni |
| **13** | yeni | — | `charge_mode = 50` ama `possible_values = 0;1;2`: sürücü ham DSTS değerini basıyor. GUI'de enum gibi gösterme. | 🟡 yeni |
| **14** | yeni | — | 7.2'de `charge_control_end_threshold` boot'ta zorla **100**'e yazılacak (`78bf392ba77d`). Sürüm kontrolü şart. | 🟠 yeni |
| **15** | yeni | — | Fn+F5 (`platform_profile_cycle`) bu makinede **`custom` olduğu sürece hiç çalışmıyor** (`return -EINVAL`), çalışsa bile yalnız balanced↔performance arasında dönebilir. | 🟡 yeni |

---

## 9. Uygulama için somut kurallar (bu araştırmadan çıkan)

**`gu-core` sözleşmesine eklenecekler:**

1. **Fan eğrisi yüzde cinsinden saklanır.** sysfs'e yazarken
   `raw = ceil(pct * 255 / 100)`, okurken `pct = 100 * raw / 255`. Raw değer asla
   kalıcı hale getirilmez. → §4.3
2. **Fan eğrisi yazma sırası:** 16 değeri yaz → `pwmN_enable = 1` yaz → RPM'den doğrula.
   Tek nokta yazımı bile eğriyi kapatır. → §4.5
3. **Profil değiştikten sonra fan eğrisi yeniden etkinleştirilir.** Çekirdek her profil
   yazımında `enabled = false` yapıyor. → §2.3
4. **Fan eğrisinde "geri oku ve doğrula" yasak** — cache okuyorsun. Doğrulama
   `fan1_input`/`fan2_input` RPM'inden ya da `pwmN_enable=3` ile taze firmware
   okumasından yapılır (ikincisi eğriyi kapatır). → §4.4
5. **Profil izleme: `/sys/firmware/acpi/platform_profile` üzerinde `poll(POLLPRI)`.**
   Değerini kullanma, sadece tetikleyici. Uyandıktan sonra `lseek(0)+read` **zorunlu**.
   Zaman aşımı **zorunlu** (destek userspace'ten test edilemiyor). → §5.4
6. **`throttle_thermal_policy` ikincil**: varsa etki teyidi için kullan, yoksa
   (`CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n`) sessizce vazgeç. Asla tek dayanak yapma. → §2.2
7. **udev `SUBSYSTEM=="platform-profile"` yeterli değil** — sınıf düğümüne doğrudan
   yazma (A yolu) uevent atmıyor. → §5.3
8. **EPP ve fan `enabled` için düşük frekanslı nöbet taraması gerekli** — bu ikisi
   hiçbir bildirim atmıyor. → §5.2
9. **`platform-profile-N` indeksini asla önbelleğe alma** — `ida_alloc()` sonucu, modül
   yükleme sırasına bağlı; bu araştırma sırasında bir kez daha yer değiştirdiği görüldü.
   → §1.3
10. **`charge_mode`'u enum olarak gösterme**; ham değer. → §3.5
11. **Şarj eşiği davranışı çekirdek sürümüne bağlı** — 7.1: dokunmuyor; 7.2: boot'ta
    100'e zorluyor. `uname -r`'ye göre dallandır ya da her boot'ta yeniden dayat. → §7.2

**Regresyon testi paketine eklenecekler (`00-STRATEJI.md` §7):**

```
✓ /sys/firmware/acpi/platform_profile_choices == "balanced performance"
    (quiet YOK — hidden_choices yaması girerse bu test PATLAR, ki iyi haber olur)
✓ /sys/firmware/acpi/platform_profile == "custom" veya iki sağlayıcı da aynı değerde
✓ asus-wmi sınıf düğümü choices == "quiet balanced performance"
✓ dmesg'de "asus_armoury: No matching power limits found for this system" VAR
    (bu satır kaybolursa → GU606AX tabloya girdi, ppt_* açıldı)
✓ ppt_pl1_spl/current_value → ENODEV (19)
✓ ppt_pl1_spl/type == "integer" ve display_name okunuyor  (grup var, sadece limit yok)
✓ nv_base_tgp == 95, nv_tgp → ENODEV
✓ asus_custom_fan_curve hwmon'da pwm3_* YOK (orta fan yok)
✓ dmesg'de "fan_curve_get_factory_default (0x00110032) failed: -19" VAR
✓ CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y  → throttle_thermal_policy dosyası VAR
✓ /dev/wmi-* YOK
✓ WMI sysfs'inde metot çağırma dosyası YOK (yalnız guid/modalias/instance_count/...)
✓ ceil kafesi round-trip testi: her yüzde için (100*ceil(255*p/100))/255 == p
```

**Faz planına etki:**

- **Faz 0/1 (CLI + daemon):** §5.4'teki poll mimarisi kararlaştı, `00-STRATEJI.md` §8'deki
  açık uç kapandı. `After=dbus.service` kararı geçerli.
- **Faz 3 (fan eğrisi editörü):** kapsam **büyüdü** — `pwmN_enable` semantiği ters
  belgelenmişti, kafes formülü yanlıştı, profil değişimi eğriyi kapatıyor, geri okuma
  doğrulamıyor. Bu dördü düzeltilmeden editör yazılırsa sessizce yanlış çalışır.
  Faz 3'ün bitiş kriteri güncellenmeli: "aynı eğri 10 kez yazılıp okunduğunda sapma
  sıfır" testi **cache'ten okuduğu için her hâlükârda geçer** — anlamsız. Yerine:
  *"eğri yazıldıktan sonra `pwmN_enable=3` ile firmware'den taze okunduğunda yüzde
  cinsinden sapma sıfır"* konmalı.
- **Yeni (isteğe bağlı) Faz: upstream katkı.** İki küçük yama:
  (a) `asus-armoury.h`'ye GU606AX `power_limits` girdisi (~26 satır, PPT/TGP açılır);
  (b) `asus-wmi.c`'ye `hidden_choices` (~10 satır, Quiet/ppd sorunu kökten çözülür).
  İkisi de uygulamanın önkoşulu değil ama ikisi de uygulamayı basitleştirir.

---

## 10. Açık sorular / ölçülmemiş kalanlar

1. **Fn+F5 gerçekten hiç çalışmıyor mu?** Kod `platform_profile_cycle()`'ın
   `profile == PLATFORM_PROFILE_CUSTOM` iken `-EINVAL` döndüğünü söylüyor ve bu makine
   sürekli `custom`. **Tuşa basılarak test edilmedi.** (`ÇIKARIM`)
2. **`hidden_choices` yaması gerçekten işe yarar mı?** Mantık `_aggregate_choices`
   kodundan kesin ama **derlenip test edilmedi.** Ayrıca ppd'nin `low-power` yazımının
   asus-wmi'de `SILENT`'a eşlenmesi upstream'de tartışmalı olabilir (semantik olarak
   `low-power` ≠ `quiet`).
3. **`pwmN_enable=1` yazıldığında bu makinede gerçekten ne oluyor?** Kod net ama
   **root gerektiği için bu araştırmada denenmedi.** Kullanıcının doğrulaması gereken
   ilk şey bu (`1` yaz → `fan1_input` RPM'i izle → `2` yaz → geri döndü mü).
4. **`fan_curve_get_factory_default()` firmware'den fabrika değerini mi, yoksa o an
   uygulanmış eğriyi mi okuyor?** Fonksiyon adı "factory default" diyor ama yaptığı bir
   DSTS sorgusu. Kullanıcının "eğri aşağı yürüyor" gözlemi, EC'nin **o an uygulanmış**
   eğriyi döndürdüğünü ima ediyor. Test: eğri yaz → `pwmN_enable=3` → değerler yazdığın
   mı yoksa fabrika mı? (`ÇIKARIM`, kritik)
5. **`0x0012007A` / `0x00090022` / `0x00090023` (Whisper Mode) GU606AX DSDT'sinde var mı?**
   Kullanıcının DSDT dökümünde aranmalı.
6. **BMOF blob'u ne söylüyor?** `/sys/bus/wmi/devices/05901221-.../bmof` üç örnek halinde
   var. `bmfdec`/`bmf2mof` ile çözülürse DSDT analizini bağımsız doğrulayan yapılandırılmış
   bir kaynak olur. **Hiç bakılmadı.**
7. **`throttle_thermal_policy` ne zaman kaldırılacak?** "next Linux LTS" deniyor
   (Phoronix). 7.x LTS hangisi olacak belli değil. Takip edilmeli.
8. **`firmware: Move firmware attributes ...` serisi (Derek J. Clark, v7)
   `/sys/class/firmware-attributes/` yolunu değiştirecek mi?** Seri henüz birleşmedi,
   içeriği incelenmedi.

---

## Tüm kaynaklar (toplu)

**Çekirdek kaynak kodu (v7.1 etiketi, raw.githubusercontent.com/torvalds/linux/v7.1/):**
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

**Çekirdek belgeleri:**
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

**Commit'ler (api.github.com/repos/torvalds/linux/commits/<sha>):**
```
77be5cacb2c2  Create class for ACPI platform profile              (6.14)
06ec24388f1d  Only show profiles common for all handlers          (6.14)  ← KESİŞİM
494637cf5bf0  Add concept of a "custom" profile                   (6.14)
e836b7dfbaba  Make sure all profile handlers agree on profile     (6.14)
688834743d67  Allow multiple handlers                             (6.14)
778b94d7ac17  Add support for hidden choices                      (6.15)  ← ÇÖZÜM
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

**Yama listeleri / haber:**
- https://marc.info/?l=linux-kernel&s=asus-armoury
- https://marc.info/?l=linux-kernel&m=178533403466131&w=2 (FX517ZR — model ekleme şablonu)
- https://marc.info/?l=linux-kernel&m=178524749694028&w=2 (Whisper Mode)
- https://marc.info/?l=linux-kernel&m=178307554713762&w=2 (asus-armoury UAF v3)
- https://marc.info/?l=linux-kernel&m=178292442711668&w=2 (asus-armoury UAF v2)
- https://lwn.net/Articles/995985/
- https://www.phoronix.com/news/ASUS-Armoury-Driver-Linux-6.19
- https://patchew.org/linux/20241107060254.17615-1-mario.limonciello@amd.com/20241107060254.17615-21-mario.limonciello@amd.com/
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/20250813165620.1131127-3-benato.denis96@gmail.com/
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html
- https://gitlab.freedesktop.org/upower/upower/-/work_items/347

**asusctl kaynağı (gitlab.com/asus-linux/asusctl):**
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/macros.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/rog-platform/src/platform.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/lib.rs
- https://gitlab.com/asus-linux/asusctl/-/raw/main/asusd/src/ctrl_platform.rs

**Erişilemeyen kaynaklar (not):**
- `git.kernel.org` — Anubis bot koruması, HTTP 403 / challenge sayfası
- `lore.kernel.org` — aynı koruma; `marc.info` üzerinden dolaşıldı
- `kernel.googlesource.com` — HTTP 401

---

*Bu belge 2026-07-31'de üretildi. Kernel 7.1.5, asusctl 6.3.10, BIOS GU606AX.304.
Sürümler değişirse §9'daki regresyon testleri hangi varsayımın bozulduğunu söyler.*
