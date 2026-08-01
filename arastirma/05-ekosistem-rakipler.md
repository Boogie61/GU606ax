# Ekosistem ve rakipler — GU606AX kontrol uygulaması

Araştırma tarihi: **2026-07-31** · Makine: ASUS ROG Zephyrus G16 GU606AX · CachyOS ·
kernel 7.1.5-1-cachyos · GNOME Shell **50.3** / Wayland · ppd **0.30-3** ·
asusctl **6.3.10-1** · supergfxctl **5.2.7-2** · nvidia-utils **610.43.03-1**

Bu dosya **arşivdir.** Ham çıktılar (systemd unit, D-Bus policy, kaynak kod parçaları,
sysfs değerleri) kısaltılmadan konmuştur. İddiaların yanında kaynak URL vardır.
Bu makinede o an ölçülen şeyler **[ÖLÇÜM 2026-07-31]** ile,
kanıtlanmamış çıkarımlar **CIKARIM** ile işaretlidir.

---

## Özet

**En önemli altı bulgu:**

1. **ppd 0.30 hâlâ `/sys/firmware/acpi/platform_profile` toplu düğümüne yazıyor.**
   `/sys/class/platform-profile/` sınıf arayüzüne **geçmedi.** 0.30'un kernel 6.14
   için yaptığı tek şey, toplu düğümün `custom` değerini **tanıyıp yok saymak**.
   Bu makinedeki ikili doğrulama: ppd binary'sinin string tablosunda
   `/sys/class/platform-profile` **hiç geçmiyor**, yalnız
   `/sys/firmware/acpi/platform_profile` ve `..._choices` geçiyor.

2. **ppd bu makinede power-saver'ı EMÜLE ediyor — quiet'e hiç ulaşmaya çalışmıyor.**
   Kaynak koddan çıkan kural: `platform_profile_choices` içinde ne `low-power`
   ne `quiet` varsa `has_low_power = FALSE` olur ve **power-saver için ACPI'ye
   `"balanced"` yazılır.** Bu makinede toplu düğümün seçenekleri tam olarak
   `balanced performance`. Yani "GNOME'dan tasarrufa alınca fanlar durmuyor"
   davranışının kökü kesişim değil, **ppd'nin kasıtlı emülasyonu.**
   Belge 02'deki tuzak 7'nin gerçek mekanizması budur.

3. **GNOME Shell 50.3, `HoldProfile` KULLANMIYOR** — güç kipi düğmesi doğrudan
   `ActiveProfile` özelliğini yazıyor. ppd'de `ActiveProfile` yazımı
   **tüm tutamaçları serbest bırakıyor** (`release_all_profile_holds()`).
   Yani `HoldProfile` ile korunma, kullanıcı GNOME düğmesine bastığı anda çöker.
   Ayrıca düğme yalnız `g_name_owner !== null` iken görünür → **bus adının sahibi
   kimse, GNOME onu gösterir.**

4. **ppd adını `ALLOW_REPLACEMENT` bayrağıyla alıyor ve `--replace` destekliyor.**
   Yani `gud`, root olarak `org.freedesktop.UPower.PowerProfiles` adını
   `ReplaceExisting` ile **devralabilir**; ppd `name_lost_handler`'da temiz çıkar.
   Bu, "kademeli devralma" stratejisinin tam olarak aradığı mekanizma.

5. **EPP düğümünde şu an dört ayrı yazar var:** ppd (intel_pstate sürücüsü),
   asusd (`platform_profile_linked_epp`, bu makinede kapalı), `asus-profil-oto`
   (udev), ve dolaylı olarak nvidia-powerd (`scaling_max_freq`'e yazıyor).
   `gud` beşinci olacak.

6. **nvidia-powerd bu makinede çalışıyor ama Dynamic Boost DC denetleyicisi
   SBIOS tarafından kapatılmış** — `ERROR! Client (presumably SBIOS) has
   requested to disable Dynamic Boost DC controller`. Aynı hata RTX 5090
   dizüstülerde kernel 7.0 regresyonu olarak raporlandı ve "düzeldi" dendi;
   bu makinede kernel 7.1.5'te **hâlâ var.** → çelişki bölümüne bak.

**Uygulama açısından kısa sonuç:** ppd'yi kopyalama, **devral.** tuned'a geçme.
Rakiplerden kod değil **desen** ödünç al (LACT'ın daemon+soket ayrımı,
rog-control-center'ın D-Bus istemci modeli). Tepsi ikonu bu makinede çalışır
çünkü `appindicatorsupport@rgcjonas.gmail.com` eklentisi kurulu ve açık —
ama buna bağımlı olma, birincil arayüz GNOME'un kendi Quick Settings'i olsun.

---

## 0. Bu makinede şu an çalışan yazarlar — [ÖLÇÜM 2026-07-31]

```
$ systemctl list-units --type=service --state=running | grep -E 'asus|power|supergfx|nvidia|upower|switcheroo'
asus-ppd-izle.service          ← KULLANICININ kendi betiği (gdbus monitor)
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
:1.1925                              51388  gsd-power        boogie user@1000.service   ← HoldProfile çağırabilir
:1.75                                 2544  gdbus            root  asus-ppd-izle.service
```

```
$ systemctl list-unit-files --state=enabled | grep -E 'asus|power|supergfx|nvidia'
asus-ppd-izle.service     enabled
nvidia-powerd.service     enabled
supergfxd.service         enabled
```
> `asusd.service` ve `power-profiles-daemon.service` listede yok çünkü ikisi de
> **D-Bus etkinleştirmeli** (`Type=dbus` + `system-services/*.service`), `enabled`
> değil ama çalışıyorlar. Bunları "kapatmak" için `systemctl mask` gerekir,
> `disable` yetmez.

### Canlı profil durumu — indeksler YİNE yer değiştirmiş

```
$ ls -d /sys/class/platform-profile/*/
/sys/class/platform-profile/platform-profile-0/  name=asus-wmi          profile=quiet     choices=quiet balanced performance
/sys/class/platform-profile/platform-profile-1/  name=SoC Power Slider  profile=balanced  choices=low-power balanced performance

$ cat /sys/firmware/acpi/platform_profile
custom
$ cat /sys/firmware/acpi/platform_profile_choices
balanced performance
```

**Belge 04'te (2026-07-30) `asus-wmi = platform-profile-1` idi. Bugün `-0`.**
Tuzak 1 canlı doğrulandı: numara oturumlar arasında da değişiyor.
Dizin adı **`platform-profile`** (tire), `platform_profile` (alt çizgi) değil —
çekirdek belgelerinde bazen alt çizgiyle yazılıyor, bu makinede tiredir.

```
$ busctl --system get-property org.freedesktop.UPower.PowerProfiles \
    /org/freedesktop/UPower/PowerProfiles org.freedesktop.UPower.PowerProfiles \
    ActiveProfileHolds BatteryAware ActiveProfile PerformanceDegraded
aa{sv} 0
b true
s "power-saver"
s ""
```

Yani şu an: ppd `power-saver` diyor, `asus-wmi` `quiet` (kullanıcının betiği yazdı),
`SoC Power Slider` `balanced`, toplu düğüm ikisi çeliştiği için `custom`.
**Dört farklı "gerçek" aynı anda var.**

### Kaynaklar (bölüm 0)
- Yerel ölçüm, `systemctl`, `busctl`, `sysfs` — 2026-07-31

---

## 1. power-profiles-daemon 0.30 iç mimarisi

### 1.1 Sürüm durumu

0.30 **hâlâ en güncel sürüm** (2026-07 itibarıyla). Debian tracker'da son yükleme
0.30-2 (2026-03-27), Arch'ta 0.30-3. 0.31/0.32 diye bir şey yok.
Depo `gitlab.freedesktop.org/upower/power-profiles-daemon` (0.20'de
`hadess/` altından `upower/` altına taşındı).

> ⚠ `gitlab.freedesktop.org` şu an **Anubis** bot koruması arkasında, WebFetch ile
> ham dosya çekilemiyor. Kaynak kodu okumak için `sources.debian.org` kullanıldı:
> `https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/<yol>`

### 1.2 Sürücü mimarisi ve probe sırası

ppd iki eksende sürücü tutar: **CPU sürücüsü** ve **platform sürücüsü**.
Probe sırası (kaynak: `src/power-profiles-daemon.c`):

```
fake → platform-profile → intel-pstate → amd-pstate → placeholder
```

Aynı anda **yalnız bir CPU sürücüsü ve bir platform sürücüsü** aktif kalır.
`PPD_PROBE_RESULT_DEFER` dönen sürücüler `probed_drivers` listesinde kalır ve
`driver_probe_request_cb()` ile tekrar denenir (örn. `platform_profile_choices`
sonradan değişirse).

Bu makinede sonuç — [ÖLÇÜM]:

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

Yani **iki sürücü birden aktif**: her profil hem ACPI toplu düğümüne hem EPP'ye
yazıyor. Uygulamanın "profil yazımı patlarsa EPP'ye hiç gelinmiyor" tuzağı
(belge 02 §4.3) asusd'nin sorunu; ppd'de iki sürücü **bağımsız** çalışıyor.

### 1.3 platform_profile sürücüsü — HANGİ DÜĞÜME YAZIYOR

**Kesin cevap: `/sys/firmware/acpi/platform_profile` (toplu/ACPI düğümü).**
`/sys/class/platform-profile/*` sınıf arayüzüne **geçmedi.**

Kurulu binary'nin string tablosu — [ÖLÇÜM 2026-07-31]:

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

**`/sys/class/platform-profile` hiç yok.** Kanıt tamam.

İzleme: iki `GFileMonitor` kurulur (`platform_profile` ve `platform_profile_choices`),
`G_FILE_MONITOR_EVENT_CHANGES_DONE_HINT` olayında tepki verir. `choices` değişirse
yeniden probe eder, `profile` değişirse durumunu günceller.

### 1.4 `probe()` mantığı ve **low-power emülasyonu** — bu makinenin kök sebebi

`src/ppd-driver-platform-profile.c` probe akışı:

1. `/sys/firmware/acpi/platform_profile` dosyası yoksa → **FAIL**
2. `platform_profile_choices` okunamıyorsa → **FAIL**
3. Seçenekler kontrolü:
   - `balanced` **ve** `performance` var **ve** (`low-power` **veya** `quiet`) var
     → `has_low_power = TRUE`, **SUCCESS**
   - `balanced` ve `performance` var, low-power varyantı **yok**
     → günlüğe `No "low-power" profile for device, will be emulated` basar,
       `has_low_power = FALSE`, **SUCCESS**
   - Aksi halde → **DEFER** (seçenekler değişirse tekrar dener)
4. Dosya monitörlerini kurar; Lenovo `thinkpad_acpi` + `dytc_lapmode` aygıtını arar

Profil → ACPI değeri eşlemesi (`profile_to_acpi_platform_profile_value`):

| ppd profili | ACPI'ye yazılan değer |
|---|---|
| `power-saver` | `low-power` (varsa) → yoksa `quiet` (varsa) → **yoksa `balanced`** |
| `balanced` | `balanced` |
| `performance` | `performance` |

Ters eşleme (`acpi_platform_profile_value_to_profile`):

| ACPI string | ppd profili |
|---|---|
| `low-power`, `quiet` | `PPD_PROFILE_POWER_SAVER` |
| `balanced`, `balanced_performance`, `cool` | `PPD_PROFILE_BALANCED` |
| `performance` | `PPD_PROFILE_PERFORMANCE` |
| **`custom`** | `PPD_PROFILE_UNSET` (0.30'un yeni davranışı) |
| `NULL` | `PPD_PROFILE_UNSET` |

**Bu makinede `platform_profile_choices = "balanced performance"`.**
Ne `low-power` var ne `quiet`. Dolayısıyla **kesin olarak `has_low_power = FALSE`**
ve **`power-saver` seçildiğinde ppd toplu düğüme `"balanced"` yazar.**

`activate_profile()` mantığı:

```
Eğer mevcut acpi_platform_profile == hedef profil
   → zaten orada, yazma
Değilse, hedefi ACPI değerine çevirince mevcut değer çıkıyorsa
   → "Not switching to platform_profile %s, emulating for %s, already there"
     (yazma; ACPI katmanı aynı davranışa başka isim veriyor)
Değilse → sysfs'e yaz ve durumu güncelle
Yazma sırasında sinyal işleyicileri bloke edilir (özyinelemeli güncelleme olmasın)
```

**Belge 02 tuzak 7 ile eşleşme:**

> "ppd'nin `power-saver`'ı yola bağlı: `performance`'tan istersen ppd geçişi iptal
> edip `balanced`'a düşüyor, `balanced`'tan istersen tutuyor (o zaman da yalnız
> `epp=power` uyguluyor, fan profili `ttp=0`'da kalıyor)."

- **`balanced` → `power-saver` durumu KANITLANDI:** hedef ACPI değeri `balanced`,
  mevcut değer zaten `balanced` → "emulating for power-saver, already there" →
  **sysfs'e hiç yazılmaz** → `throttle_thermal_policy` 0'da kalır → fanlar dönmeye
  devam eder. Sadece intel_pstate sürücüsü `EPP=power` uygular. Ölçümle birebir.
- **`performance` → `power-saver` durumu:** hedef ACPI değeri yine `balanced`,
  mevcut `performance` → yazma yapılmalı ve başarılı olmalı. Ölçümde ise geçişin
  iptal edildiği gözlenmiş. **CIKARIM:** ya toplu düğüme yazma `ENOTSUP` dönüyor
  (iki sağlayıcının kesişimi + asusd'nin araya girmesi), ya da yazmadan sonra
  monitör tetiklenip asusd'nin geri yazdığı değer okunuyor.
  **Kesin testi: `sudo systemctl stop power-profiles-daemon && sudo /usr/lib/power-profiles-daemon --replace -vv`
  ile çalıştırıp geçişi tekrarlamak.** Ayrıntılı günlük tam satırı verir.

> **Sonuç, uygulaman için:** ppd'yi *yaşatıp* onun üstünden quiet'e ulaşmayı
> denemenin **mimari olarak imkânı yok** — kod yolu quiet'i hiç aramıyor.
> Belge 02'nin "ppd'ye yazarak quiet'e ulaşmaya çalışma" kuralı burada
> kaynak kodla teyit edilmiştir.

### 1.5 "custom" desteği — 0.30'un tek platform_profile değişikliği

Kernel 6.14, birden çok sürücünün aynı anda platform profile kaydolmasına izin
verdi. Toplu `/sys/firmware/acpi/platform_profile` düğümü **tüm sağlayıcıların
kesişimini** sunar; sağlayıcılar farklı konumlardaysa okuma `custom` döner.
0.2x'te bu `Unhandled ACPI platform profile 'custom'` uyarısına düşüyordu;
0.30 `custom` → `PPD_PROFILE_UNSET` eşlemesini ekledi.

**Pratik etkisi bu makinede:** toplu düğüm şu an `custom` okuyor
(asus-wmi=quiet, SoC Power Slider=balanced). ppd bunu `UNSET` sayıp
**kendi `ActiveProfile`'ını donanımdan yeniden senkronlamıyor.** Yani ppd
"power-saver" demeye devam ediyor. Bu bir hata değil, kasıtlı — ama
**ppd'nin gösterdiği durum ile donanımın gerçek durumu birbirinden bağımsız
sürüklenebiliyor.** GUI'de bunu göstermek gerekir.

### 1.6 intel_pstate sürücüsü — EPP/EPB tabloları (ham)

`src/ppd-driver-intel-pstate.c`, yazdığı yollar:

```
/sys/devices/system/cpu/cpufreq/policy*/energy_performance_preference
/sys/devices/system/cpu/cpu*/power/energy_perf_bias
/sys/devices/system/cpu/cpufreq/policy*/scaling_governor      → "powersave"
/sys/devices/system/cpu/intel_pstate/no_turbo                 → yalnız İZLİYOR
```

`profile_to_epp_pref()`:

| ppd profili | AC'de EPP | Pilde EPP |
|---|---|---|
| `power-saver` | `power` | `power` |
| `balanced` | `balance_performance` | `balance_power` |
| `performance` | `performance` | `performance` |

`profile_to_epb_pref()`:

| ppd profili | AC'de EPB | Pilde EPB |
|---|---|---|
| `power-saver` | `15` | `15` |
| `balanced` | `6` | `8` |
| `performance` | `0` | `0` |

`no_turbo == 1` görürse `performance-degraded = "high-operating-temperature"` set eder.

> **ÇAKIŞMA UYARISI:** belge 02/04 EPP için
> `/sys/devices/system/cpu/cpu*/cpufreq/energy_performance_preference` yolunu
> kullanıyor; ppd `.../cpufreq/policy*/...` yolunu kullanıyor.
> **İkisi aynı çekirdek nesnesinin iki görünümü** (`cpuN/cpufreq` bir symlink'tir,
> `policyN`'e işaret eder). Yani **aynı düğüm.** Farklı yol yazmak seni korumaz.

Pil/AC değişiminde `ppd_driver_intel_pstate_power_changed()` mevcut profili
yeniden uygular → **EPP'yi fişi taktığın anda ppd yeniden yazar.** Belge 02
tuzak 3b'nin ppd ayağı budur (asusd'ninkine ek olarak).

### 1.7 `HoldProfile` semantiği — kesin kurallar

Kaynak: `src/power-profiles-daemon.c` + kurulu binary'nin gömülü D-Bus XML'i.

```c
typedef struct {
  PpdProfile profile;
  char *reason;
  char *application_id;
  char *requester;          /* çağıranın benzersiz D-Bus adı, örn. ":1.75" */
  char *requester_iface;
} ProfileHold;
```

**Tutamacın ömrü çağıranın D-Bus bağlantısına bağlı:**

```c
watch_id = g_bus_watch_name_on_connection (data->connection,
                                           hold->requester,
                                           G_BUS_NAME_WATCHER_FLAGS_NONE,
                                           NULL,
                                           holder_disappeared,
                                           data, NULL);
```

`watch_id` **doğrudan cookie olarak döndürülür.** Çağıran kapanınca
`holder_disappeared()` o ada ait bütün tutamaçları `release_profile_hold()` ile siler.
Belge 02 §7'deki ölçüm (`busctl call` ile alınan cookie anında ölüyor) bunun
tam açıklamasıdır — `busctl` işini yapıp bağlantıyı kapatıyor.

**Öncelik:** `effective_hold_profile()` tüm tutamaçları tarar, **`power-saver`
varsa o kazanır:**

```c
if (hold->profile == PPD_PROFILE_POWER_SAVER) { profile = PPD_PROFILE_POWER_SAVER; break; }
```

**Kullanıcı elle profil seçerse:** `ActiveProfile` yazımı
`release_all_profile_holds()` çağırır → **tüm tutamaçlar iptal** →
her sahibe **yalnız kendisine** `ProfileReleased(cookie)` sinyali gider →
seçilen profil `selected_profile` olarak saklanır.

**Son tutamaç bırakılınca:** eğer aktif profil `selected_profile`'dan farklıysa,
`activate_target_profile(data, data->selected_profile,
PPD_PROFILE_ACTIVATION_REASON_PROGRAM_HOLD, NULL)` ile **kullanıcının elle
seçtiği profile geri dönülür.** Günlükte:
`No profile holds anymore going back to last manually activated profile`

**Kısıtlar (binary string'lerinden):**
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

**Polkit eylemi:** `org.freedesktop.UPower.PowerProfiles.hold-profile`
(aktif oturuma `yes`, uzak/etkin olmayan oturuma `no`).

**Bu makinede halihazırda tutamaç isteyen biri var:**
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
→ **Pil kritiğe inince `gsd-power` `HoldProfile('power-saver')` çağıracak** ve
senin ayarını ezecek (ppd katmanında). Bu davranış kapatılabilir:
`gsettings set org.gnome.settings-daemon.plugins.power power-saver-profile-on-low-battery false`
— ama kapatma, çünkü mantıklı bir davranış; onun yerine `gud` bunu **algılasın**
(`ActiveProfileHolds` özelliğini izle) ve kullanıcıya söylesin.

### 1.8 `PerformanceDegraded` / "degraded" durumu

Değerler (GNOME Shell 50.3'ün gömülü XML'inden, birebir):

```
- "lap-detected" (the computer is sitting on the user's lap)
- "high-operating-temperature" (the computer is close to overheating)
- "" (the empty string, if not performance is not degraded)
```

Kim set ediyor:
- `platform_profile` sürücüsü → yalnız Lenovo `thinkpad_acpi`'nin `dytc_lapmode`
  attribute'ünden → `"lap-detected"`. **ASUS'ta bu yol ölü.**
- `intel_pstate` sürücüsü → `/sys/devices/system/cpu/intel_pstate/no_turbo == 1`
  görürse → `"high-operating-temperature"`. **Bu makinede geçerli olabilecek tek yol.**
- ppd, performance olmayan bir sürücüden gelen değişikliği yok sayar:
  `Ignored 'performance-degraded' change on non-performance driver '%s'`

Bu makinede şu an `PerformanceDegraded = ""`, `powerprofilesctl` → `Degraded: no`.
`PerformanceInhibited` **0.9'dan beri kullanılmıyor**, sadece geriye dönük uyum için var.

Kim gösteriyor: `gnome-control-center` (string tablosunda `PerformanceDegraded`,
`lap-detected`, `high-operating-temperature`, `ActiveProfileHolds` var).
**`gnome-shell` Quick Settings bunu GÖSTERMİYOR** (aşağıda kaynak var).

### 1.9 Actions ve BatteryAware (0.30 yenilikleri)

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

`Actions` (as) / `ActionsInfo` (aa{sv}) / `SetActionEnabled(sb)` — 0.30'da eklendi.
`BatteryAware` (b, readwrite) — 0.22'de gelen davranışı çalışma anında
açıp kapatma. Bu makinede `true`.

Polkit eylemleri (ham dosya, `/usr/share/polkit-1/actions/power-profiles-daemon.policy`):

```xml
org.freedesktop.UPower.PowerProfiles.switch-profile            allow_active=yes
org.freedesktop.UPower.PowerProfiles.hold-profile              allow_active=yes
org.freedesktop.UPower.PowerProfiles.configure-action          allow_active=yes
org.freedesktop.UPower.PowerProfiles.configure-battery-aware   allow_active=yes
```
Üçü de `allow_any=no`, `allow_inactive=no`.

### 1.10 Ham: systemd unit, D-Bus policy, aktivasyon dosyası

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

**Not:** `Conflicts=` satırı `asusd.service`'i **içermiyor** — ppd ve asusd
aynı düğüme yazdıkları hâlde systemd düzeyinde birbirini dışlamıyorlar.
Bu bilinçli: asus-linux projesi asusd'yi ppd ile *birlikte* çalışacak şekilde
tasarlamış. Sonuç, belgelenmiş kavga.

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
(`net.hadess.PowerProfiles.conf` aynısının eski adla kopyası.)

`/usr/share/dbus-1/system-services/org.freedesktop.UPower.PowerProfiles.service`:

```ini
[D-BUS Service]
Name=org.freedesktop.UPower.PowerProfiles
Exec=/bin/false
User=root
SystemdService=power-profiles-daemon.service
```

**Devralma için kritik:** adı sahiplenmek **root** gerektirir (policy),
ve isim boşsa D-Bus `power-profiles-daemon.service`'i **otomatik başlatır**.
`gud` adı devralacaksa **`systemctl mask power-profiles-daemon.service` şart**,
`disable` yetmez.

### 1.11 Bus adı sahipliği — **devralma mekanizması burada**

`src/power-profiles-daemon.c`:

```c
own_data->flags = G_BUS_NAME_OWNER_FLAGS_ALLOW_REPLACEMENT;
/* --replace verilmişse: */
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

`name_lost_handler` uyarı basıp main loop'u sonlandırır
(`power-profiles-daemon is already running, or it cannot own its D-Bus name`).

**Yani ppd, `ALLOW_REPLACEMENT` ile adı alır → root olan başka bir süreç
`REPLACE_EXISTING` ile adı elinden alabilir ve ppd temiz çıkar.**
Bu, `gud`'un "kademeli devralma" stratejisinin doğrudan mekanizmasıdır.
(zbus tarafında: `RequestNameFlags::ReplaceExisting | AllowReplacement`.)

> Dikkat: `Restart=on-failure` — temiz çıkışta systemd ppd'yi geri getirmez.
> Ama `Type=dbus` + aktivasyon dosyası yüzünden, biri o ada mesaj gönderdiğinde
> D-Bus tekrar başlatmayı deneyebilir. **`mask` en güvenlisi.**

### 1.12 0.2x → 0.30 değişim günlüğü (NEWS özeti)

| sürüm | başlıca değişiklikler |
|---|---|
| **0.30** | Actions'ı D-Bus üzerinden yapılandırma (`powerprofilesctl list-actions` / `configure-action`); pil/AC farkındalığını çalışma anında açma-kapama (`BatteryAware`); **kernel 6.14 ile daha iyi uyum** (= `custom` string'ini tanıma) |
| **0.23** | AMD dGPU ayarlarını başka yazılımla elle değiştiren kullanıcılarda performans regresyonu düzeltmesi |
| **0.22** | Pil seviyesi farkındalığı; AMD panel power kademeli; amd-pstate core performance boost; amdgpu DPM clock; CLI'ye logind/upower entegrasyonunu kapatma seçenekleri |
| **0.21** | Pil durumu farkındalığı (AMD ve Intel P-State); `powerprofilesctl` man sayfası + shell completion |
| **0.20** | Proje freedesktop **UPower** grubuna taşındı; **aynı anda birden çok sürücü** desteği; amdgpu panel power savings. **Bus adı `net.hadess.PowerProfiles` → `org.freedesktop.UPower.PowerProfiles` değişti** (eski ad hâlâ yayınlanıyor) |
| **0.13** | AMD P-State sürücüsü; HP dizüstülerde profil uyuşmazlığı düzeltmesi |

### 1.13 ppd'nin kendi tasarım duruşu (README'den)

- Var oluş sebebi iki tane: (a) iOS/Android'deki gibi **Low Power Mode**,
  (b) üreticinin UEFI'ye kilitlediği **Performance Mode**'u masaüstüne açmak.
- **Tam bir güç yöneticisi olmayı kasten reddediyor.** Ölçüme göre otomatik
  optimizasyon yapmıyor, **kullanıcı niyetini** temel alıyor.
- TLP/tuned karşısında: "onlar çok çeşitli iş yükleri için ayar sunuyor, çoğu ya
  yıkıcı ya da zaten varsayılan olmalı".
- auto-cpufreq karşısında: "kullanıcı niyetini hesaba katmıyor, D-Bus entegrasyonu yok".
- system76-power karşısında: "benzer proje, daha ince ayrıntılı; farklı özelliklerin
  çoğu ya çekirdeğe girdi ya zaten ppd'de var".
- Geliştirme modu: `--replace` + `-vv`; donanımsız test için
  `POWER_PROFILE_DAEMON_FAKE_DRIVER=1`.

### Kaynaklar (bölüm 1)
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/ppd-driver-platform-profile.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/ppd-driver-intel-pstate.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/power-profiles-daemon.c
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/NEWS
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/README.md
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/gdbus-org.freedesktop.UPower.PowerProfiles.html
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/power-profiles-daemon-Platform-Profile-Drivers.html
- https://www.omgubuntu.co.uk/2025/02/power-profiles-daemon-0-30-preps-support-for-linux-6-14 (2025-02-19)
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://patchew.org/linux/20241031040952.109057-1-mario.limonciello@amd.com/ (çoklu sürücü + `custom` yama seti)
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html (platform profile class device kaydı)
- https://tracker.debian.org/pkg/power-profiles-daemon
- https://archlinux.org/packages/extra/x86_64/power-profiles-daemon/
- https://dbus.freedesktop.org/doc/api/html/group__DBusBus.html (REPLACE_EXISTING / ALLOW_REPLACEMENT)
- Yerel ölçüm: `strings /usr/lib/power-profiles-daemon`, unit/policy dosyaları, `busctl`

---

## 2. tuned-ppd alternatifi

### 2.1 Ne olduğu

`tuned-ppd`, TuneD'in içinde gelen bir **çeviri katmanı**: `org.freedesktop.UPower.PowerProfiles`
D-Bus API'sini taklit eder, arkada TuneD profillerini uygular. Amaç, GNOME/KDE
gibi ppd API'sine kodlanmış istemcilerin değişmeden çalışması.

Fedora 41 için iki değişiklik önerisi yapıldı:
- `Changes/TunedReplacesPower-profiles-daemon` → **REDDEDİLDİ**
- `Changes/TunedAsTheDefaultPowerProfileManagementDaemon` → **KABUL EDİLDİ**
  (FESCo #3222, `ChangeAcceptedF41`, son güncelleme 2024-10-02)

### 2.2 Varsayılan eşleme — `/etc/tuned/ppd.conf` (ham, birebir)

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

### 2.3 API kapsamı

| API parçası | ppd 0.30 | tuned-ppd |
|---|---|---|
| `ActiveProfile` (rw) | ✔ | ✔ |
| `Profiles` | ✔ | ✔ |
| `HoldProfile` / `ReleaseProfile` / `ProfileReleased` | ✔ | ✔ (aynı desen: gönderenin D-Bus adı izleniyor, çıkınca tutamaç düşüyor) |
| `ActiveProfileHolds` | ✔ | ✔ |
| `PerformanceDegraded` | ✔ (`no_turbo`, `dytc_lapmode`) | ✔ (aynı iki kaynak) |
| `Actions` / `ActionsInfo` / `SetActionEnabled` | ✔ (0.30) | ✘ (belgelenmemiş) |
| `BatteryAware` | ✔ (0.22+) | ✘ (özellik olarak yok; davranış `[battery]` bölümüyle var) |
| `Version` | ✔ | ? |

tuned-ppd **de** `/sys/firmware/acpi/platform_profile` dosyasını izliyor
(`sysfs_acpi_monitor=true`) ve `low-power → power-saver`, `balanced → balanced`,
`performance → performance` eşlemesi yapıyor.

### 2.4 CachyOS / bu makine açısından

- **Bu makinede tuned kurulu DEĞİL** — [ÖLÇÜM]: `pacman -Q tuned tuned-ppd` →
  `hata: 'tuned' paketi bulunamadı`.
- ppd'nin systemd unit'i `Conflicts=tuned.service` içeriyor → ikisi aynı anda
  çalışamaz, systemd birini durdurur.

### 2.5 Avantaj / dezavantaj — ASUS bağlamında

| | tuned-ppd |
|---|---|
| **Artı** | Çok daha fazla profil ve ince ayar; profiller `.conf` dosyası, kod değil → `gud` kendi profilini tanımlayıp `ppd.conf`'a bağlayabilirdi; `sysfs`/`bootloader`/`scheduler` eklentileri hazır |
| **Eksi** | Python + 40'tan fazla bağımlılık; ppd API'sinin **yeni** kısımları (Actions, BatteryAware) yok; ASUS'a özel hiçbir şeyi bilmiyor; **quiet/`throttle_thermal_policy` problemini çözmüyor** (o da toplu ACPI düğümüne bakıyor); CachyOS/Arch'ta ppd varsayılan, tuned'a geçmek ekstra kırılganlık |
| **NixOS'ta bilinen tuzak** | `ppd.conf`'taki profil sırası ppd'ninkinden farklı olduğu için KDE powerdevil yanlış davranıyor (NixOS/nixpkgs#482325). Sıralamaya bağımlı istemciler var. |

**Öneri: tuned'a geçme.** Yığına Python bir daemon daha eklemenin getirisi yok;
senin problemin (quiet yalnız `asus-wmi` düğümünde) tuned'da da aynen duruyor.
Ama **fikri ödünç al:** tuned'ın "profil = veri dosyası, daemon = yorumlayıcı"
ayrımı `gud` için iyi bir desen.

### Kaynaklar (bölüm 2)
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://fedoraproject.org/wiki/Changes/TunedReplacesPower-profiles-daemon
- https://raw.githubusercontent.com/redhat-performance/tuned/master/tuned/ppd/ppd.conf
- https://deepwiki.com/redhat-performance/tuned/3.4-power-profile-daemon
- https://www.phoronix.com/news/Fedora-41-Goes-Tuned-PPD
- https://github.com/nixos/nixpkgs/issues/482325
- https://man.archlinux.org/man/tuned-profiles.7.en

---

## 3. Rakip / benzer uygulamalar

### 3.0 Karşılaştırma tablosu

| proje | dil / yığın | yol | daemon | ASUS profil düğümüne yazar mı | `gud` ile kavga eder mi |
|---|---|---|---|---|---|
| **rog-control-center** | Rust + **Slint** | asusd D-Bus | hayır (asusd var) | dolaylı (asusd üzerinden) | **EVET** — aynı asusd'yi sürer, iki GUI çelişir |
| **asusctl (asusd)** | Rust + zbus | sysfs (`ReadWritePaths=/sys/`) | **asusd** | **EVET** | **EVET** — ana rakip |
| **supergfxd** | Rust | sysfs + modprobe + PCI | **supergfxd** | hayır (GPU modu) | kısmen — `dgpu_disable`/`gpu_mux_mode` |
| **g-helper-linux** (utajum) | **C# / .NET AOT + Avalonia** | **doğrudan `/sys/devices/platform/asus-nb-wmi/`** | hayır | **EVET, doğrudan** | **EVET, en sert** |
| **ghelper-for-linux** (Ichihiroy) | TUI | sysfs (pil şarj sınırı odaklı) | hayır | kısmen | kısmen |
| **asusctltray** | Python + AppIndicator3 | asusd D-Bus | hayır | dolaylı | hafif (yalnız profil/GPU modu) |
| **AsusLinuxTray** | tepsi widget'ı | asusd D-Bus | hayır | dolaylı | hafif |
| **LACT** | Rust + **GTK4/libadwaita** | sysfs + NVML, **Unix soket** | **lactd** | hayır (GPU) | hayır (farklı alan) — ama **ppd ile bilinen çakışması var** |
| **CoreCtrl** | C++/Qt | sysfs | **daemon YOK** (setuid/polkit helper) | hayır (AMD GPU/CPU) | hayır (AMD odaklı) |
| **auto-cpufreq** | Python | cpufreq sysfs | **evet** | hayır ama **EPP/governor'a yazar** | **EVET** — EPP |
| **system76-power** | Rust | sysfs/procfs/PCI/port IO | **evet** | hayır | **EVET** — ppd'nin yerine geçer |
| **TLP** | shell | çok geniş sysfs | hayır (udev+systemd) | hayır ama EPP/governor'a yazar | **EVET** — EPP |
| **tuned / tuned-ppd** | Python | çok geniş | **evet** | evet (ACPI toplu) | **EVET** |

---

### 3.1 rog-control-center (asus-linux resmî GUI)

- **Yığın: Rust + Slint** (GTK/Qt değil). asusd ile **yalnız D-Bus** üzerinden konuşur;
  her donanım özelliğinin kendi D-Bus arayüzü var.
- Fan eğrileri: CPU ve GPU için, **her güç profili başına ayrı** eğri; bazı
  modellerde "mid fan" eğrisi de var.
- Aura sayfası asusd'nin Aura D-Bus arayüzünü sürer.
- Sistem tepsisi bir **uygulama ayarı** olarak var; hangi teknolojiyi kullandığı
  (SNI mi appindicator mı) belgelenmemiş — **CIKARIM:** Slint'in kendi tepsi
  desteği olmadığı için muhtemelen `ksni` benzeri bir SNI kütüphanesi.
- **X11 desteklenmiyor ve desteklenmeyecek** (asusctl projesinin açık politikası).
- Bildirim sistemi var: GPU modu değişimi, yeniden başlatma gerektiğinde eylem butonu.

**Ödünç alınabilecek:** D-Bus arayüz bölümlemesi (özellik başına nesne yolu),
"her profil için ayrı fan eğrisi" veri modeli, GPU modu değişiminde
"reboot gerekiyor" bildirim akışı.

**Kavga:** aynı asusd'yi sürdüğü için `gud` ile aynı anda açık olmamalı.
`gud` asusd'yi devraldığında rog-control-center **kaldırılmalı** (kurulu ise
kullanıcı yanlışlıkla açıp durumu bozar).

**Bu makinede kurulu değil** — [ÖLÇÜM]: `pacman -Q` listesinde yok, yalnız
`asusctl 6.3.10-1` var.

### 3.2 asusd (asusctl) — asıl rakip

Zaten belge 02/03'te ölçüldü. Buraya ekosistem tarafını ekliyorum.

`/usr/lib/systemd/system/asusd.service` (ham, kritik satırlar):

```ini
[Unit]
After=nvidia-powerd.service systemd-udevd.service
Before=asus-shutdown.service

[Service]
Type=dbus
BusName=xyz.ljones.Asusd
ExecStartPre=/bin/sleep 1     # hid_asus ve MCU init sorunlarını önlemek için
ExecStart=/usr/bin/asusd
Restart=on-failure

ProtectKernelTunables=false
ReadOnlyPaths=/
ReadWritePaths=/etc/asusd/
ReadWritePaths=/sys/          ← TÜM SYSFS'E YAZMA YETKİSİ
ConfigurationDirectory=asusd
```

**`Conflicts=` satırı YOK.** asusd, ppd ile birlikte yaşamak üzere tasarlanmış.

`/usr/share/dbus-1/system.d/asusd.conf` (ham):

```xml
<busconfig>
    <policy group="adm">   <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="sudo">  <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="users"> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy group="wheel"> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
    <policy user="root">   <allow own="xyz.ljones.Asusd"/> <allow send_destination="xyz.ljones.Asusd"/> <allow receive_sender="xyz.ljones.Asusd"/> </policy>
</busconfig>
```
→ asusd **polkit kullanmıyor**, grup tabanlı D-Bus policy kullanıyor.
`users`/`wheel`/`adm`/`sudo` gruplarındaki herkes her şeyi yapabiliyor.
`gud` bunu **taklit etme**, polkit kullan (ppd gibi) — aktif oturum ayrımı önemli.

`/etc/asusd/asusd.ron` mevcut hali — [ÖLÇÜM 2026-07-31]:

```ron
(
    charge_control_end_threshold: 80,
    base_charge_control_end_threshold: 80,
    disable_nvidia_powerd_on_battery: true,
    ac_command: "",
    bat_command: "",
    platform_profile_linked_epp: false,          ← belge 02'nin önerisi UYGULANMIŞ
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

**asusd'nin yazdığı yerler** (upstream kaynak `asusd/src/ctrl_platform.rs`):
- `/sys/firmware/acpi/platform_profile` (birincil)
- `/sys/class/firmware-attributes/asus-armoury/attributes/` (PPT vb.)
- cpufreq EPP düğümleri (`platform_profile_linked_epp` açıksa)
- pil `charge_control_end_threshold`

asusd 6.1.0-rc6'dan itibaren **`throttle_thermal_policy`'yi bırakıp yalnız
`platform_profile` API'sini kullanıyor.** Bu makinede `throttle_thermal_policy`
hâlâ **okunabiliyor** ve etki doğrulaması için kullanılabiliyor — ama asusd
oraya artık **yazmıyor**. (Belge 02'nin "etki teyidi olarak `ttp` oku" kuralı
tam da bu yüzden çalışıyor: bağımsız bir gözlem noktası.)

**Bilinen ppd ↔ asusd kavgası** (Arch forum + asusctl issue #117):
`powerprofilesctl set performance` → asusctl quiet'e geçiyor;
asusctl performance'a alınınca ppd power-saver'a düşüyor. Upstream'in
uzun vadeli planı `throttle_thermal_policy` sysfs'ini kaldırıp tek yol bırakmak.

### 3.3 supergfxd

- Rust daemon, bus adı `org.supergfxctl.Daemon`.
- `dgpu_disable`, `egpu_enable`, `gpu_mux_mode` durumlarını **okuyup** işletim
  sistemini doğru moda sokuyor; modprobe ile modül yükleme/boşaltma yapıyor.
- ASUS MUX geçişi **her zaman reboot** gerektiriyor (ACPI'nin çalışma biçimi).
- Unit'i `Before=nvidia-powerd.service` — yani nvidia-powerd'den önce başlıyor.
- **Çakıştığı bilinen projeler:** optimus-manager, suse-prime, ubuntu-prime,
  system76-power, bbswitch.
- asusctl de MUX/G-Sync ayarlayabiliyor → **asusd ile supergfxd aynı bitlere
  dokunuyor.** Upstream tavsiyesi: yalnız Hybrid kullanacaksan asusctl yeterli.

[ÖLÇÜM 2026-07-31]:
```
$ supergfxctl -g   → Hybrid
$ supergfxctl -S   → suspended
```
(Belge 03'teki `xyz.ljones.Gpu → Mode="Integrated"` ölçümüyle **farklı**;
o gün Integrated'daydı, bugün Hybrid. Durum değişken, sabit varsayma.)

### 3.4 g-helper-linux (utajum) — **en tehlikeli komşu**

- **C# / .NET Native AOT + Avalonia UI.** Tek binary, `/opt/ghelper/`'a kuruluyor.
- Kurulum: `curl -sL .../install/install.sh | sudo bash` (udev kuralları,
  .desktop dosyası, XDG autostart).
- Kontrol ettikleri: 8 noktalı fan eğrileri, AURA RGB, GPU MUX
  (Eco/Standard/Optimized/Ultimate), pil şarj sınırı 40-100, **PL1/PL2/Dynamic Boost**,
  performans profilleri (Silent/Balanced/Turbo), ekran (parlaklık, tazeleme hızı,
  gamma, MiniLED), AMD Ryzen Curve Optimizer undervolt.
- **Yol: doğrudan `/sys/devices/platform/asus-nb-wmi/` sysfs attribute'leri.**
  README'nin ifadesi: bunların Windows'ta Armoury Crate'in kullandığı arayüzlerin
  aynısı olduğu. **Kendi daemon'u yok** — GUI root yetkisiyle doğrudan yazıyor.
- Eski modeller için isteğe bağlı olarak **debugfs üzerinden ham ACPI/WMI çağrısı**.
- Desteklediği: ROG, TUF, Flow, Z13, Ally, Zenbook, Vivobook, ProArt
  (+ deneysel Lenovo IdeaPad/Legion).
- Son güncelleme: master'da 271 commit, arama sonuçlarına göre **2026-06**.

**Neden tehlikeli:** asusd'nin varlığını hiç hesaba katmıyor. `asusd` çalışırken
g-helper-linux sysfs'e yazarsa asusd inotify ile uyanıp üstüne yazıyor
(belge 02 tuzak 3b'nin aynısı). **Kurma.** Ama kaynak kodu **çok değerli
referans:** hangi `asus-nb-wmi` attribute'ünün ne yaptığı orada listelenmiş.

> **CIKARIM:** g-helper-linux "debugfs üzerinden ham ACPI/WMI" yolunu iddia
> ediyor. Belge 01/02'de bu makinede WMI metot çağırma dosyası **bulunamadı**.
> İkisi çelişiyor olabilir — ya g-helper-linux'un yolu eski modellere özgü,
> ya da bu makinede `asus-nb-wmi` debugfs'i açmıyor. **Doğrulanmalı:**
> `ls /sys/kernel/debug/asus-nb-wmi/` (root gerekli).

### 3.5 ghelper-for-linux (Ichihiroy)

Terminal UI (TUI). Odak noktası **pil şarj sınırı** (uzun ömür).
Kapsam dar, `gud`'un CLI'si için ilham dışında değeri az.

### 3.6 asusctltray (Baldomo) ve AsusLinuxTray

- `asusctltray`: **Python + AppIndicator3**. Güç profili ve grafik modu
  değiştirme + turbo boost toggle. Her şey **D-Bus metot çağrısıyla**.
- README'sinin kendi uyarısı: **GNOME appindicator/tray desteğini bıraktı**,
  dolayısıyla GNOME'da eklentisiz çalışmaz. KDE gibi AppIndicator3 destekleyen
  masaüstlerinde çalışır.
- `AsusLinuxTray` (LionelSalesses): aynı işin başka bir tepsi widget'ı.
- `asusctl-argos` (vijay-prema): GNOME için Argos betiği — eklenti bağımlı.

**Ders:** GNOME'da tepsi ikonu **birinci sınıf yol değil.** Aşağıda §4.3.

### 3.7 LACT (GPU)

- **Rust. GTK4 + libadwaita GUI** (`lact`), **`lactd` sistem daemon'u**, `lact-cli`.
- İletişim **D-Bus DEĞİL, Unix soket** (isteğe bağlı TCP ile uzaktan yönetim).
  Soket izinleri `wheel`/`sudo` grubuna veriliyor.
- Config: `/etc/lact/config.yaml`.
- Daemon grafik oturumdan bağımsız → başsız sistemlerde de çalışır.
- **NVIDIA desteği:** NVIDIA tescilli sürücü + CUDA kütüphaneleri gerekiyor.
  0.9.1 (2026-06) ile **Nvidia VF (voltaj/frekans) eğrisi editörü Turing'e**
  genişledi, AMD RDNA3 düzeltmeleri geldi.
- **ppd ile bilinen çakışma:** ppd, amdgpu performance level ayarını ezebiliyor.
  LACT 0.7.5+ bunu otomatik çözmeye çalışıyor; eski sürümlerde elle systemd
  override gerekiyordu.

**Ödünç alınabilecek desen (önemli):**
`lactd` + Unix soket + `wheel` grubu izni, D-Bus + polkit'e göre daha basit
ve daha az bağımlılık. Ama **GNOME entegrasyonu istiyorsan D-Bus şart**
(ppd adını devralmak için). **Öneri: D-Bus'ta kal.**

> **UYARI:** LACT'ı NVIDIA için kurarsan NVML kullanır, NVML **kartı uyandırır**.
> Belge 02 tuzak 6 ("`nvidia-smi` kullanma") LACT için de geçerli.
> Bu makinede dGPU'yu uykuda tutmak istiyorsan LACT'ı **kurma** ya da
> yalnız oyun oynarken çalıştır.

### 3.8 CoreCtrl

- C++/Qt. **Daemon yok** — polkit ile ayrıcalıklı helper.
- AMD GPU + CPU odaklı; Intel/NVIDIA kapsamı çok sınırlı.
- **Bu makine için ilgisiz** (Intel CPU + NVIDIA dGPU).

### 3.9 auto-cpufreq

- Python, kendi systemd servisi. cpufreq governor + EPP'ye **otomatik**, yük
  ölçümüne göre yazar.
- Kurulumu **GNOME Power Profiles servisini algılayıp otomatik kapatıyor**
  (kendi belgesinde yazıyor).
- ppd unit'inde `Conflicts=auto-cpufreq.service` var.
- ppd README'sinin eleştirisi: "kullanıcı niyetini hesaba katmıyor, D-Bus yok".

**`gud` ile ilişkisi: doğrudan rakip, aynı EPP düğümü. Aynı anda çalıştırma.**

### 3.10 system76-power

- Rust. Root daemon; sysfs, procfs, PCI bus, gerektiğinde doğrudan donanım I/O.
- **Kurulunca ppd'yi devre dışı bırakıp yerine geçiyor** — yani "ppd'nin yerine
  geçen üçüncü parti daemon" senaryosunun **çalışan bir örneği.**
- ppd unit'inde `Conflicts=system76-power.service` var.

**En yakın mimari örnek `gud` için budur.** Nasıl devraldığına bak.

### 3.11 TLP

- Shell + udev. Çok geniş sysfs kapsamı.
- ppd unit'inde `Conflicts=tlp.service`.
- TLP'nin kendi "Conflicts" belgesi ppd, tuned, auto-cpufreq, gnome-settings-daemon
  ile çakışmaları listeliyor.

### Kaynaklar (bölüm 3)
- https://gitlab.com/asus-linux/asusctl · https://gitlab.com/asus-linux/asusctl/-/blob/main/CHANGELOG.md
- https://gitlab.com/asus-linux/asusctl/-/issues/117 (ppd entegrasyonu)
- https://bbs.archlinux.org/viewtopic.php?id=301200 (asusctl ↔ ppd kavgası)
- https://deepwiki.com/flukejones/asusctl/3.2-rog-control-center-gui
- https://deepwiki.com/flukejones/asusctl/4.3-platform-and-power-profiles
- https://asus-linux.org/manual/asusctl-manual/ · https://wiki.archlinux.org/title/Asusctl
- https://gitlab.com/asus-linux/supergfxctl · https://asus-linux.org/manual/supergfxctl-manual/
- https://wiki.archlinux.org/title/Supergfxctl
- https://github.com/utajum/g-helper-linux · https://g-helper-linux.elevatech.xyz/
- https://github.com/Ichihiroy/ghelper-for-linux
- https://github.com/seerge/g-helper/discussions/1723 (upstream: "Linux'ta asusctl doğru araç")
- https://github.com/Baldomo/asusctltray · https://github.com/LionelSalesses/AsusLinuxTray
- https://github.com/ilya-zlobintsev/LACT · https://github.com/ilya-zlobintsev/LACT/blob/master/README.md
- https://www.linuxcompatible.org/story/lact-091-released-amd-rdna3-fixes-nvidia-vf-curve-and-faster-linux-gpu-monitoring/ (2026-06)
- https://github.com/AdnanHodzic/auto-cpufreq
- https://github.com/pop-os/system76-power/ · https://deepwiki.com/pop-os/system76-power
- https://linrunner.de/tlp/faq/conflicts.html
- https://www.gamingonlinux.com/2024/09/corectrl-adds-power-profiles-support-for-amd-rx-7600/

---

## 4. GNOME entegrasyonu

### 4.1 GNOME'un güç kipi düğmesi hangi API'yi çağırıyor — **tam kaynak**

Bu makinede kurulu **GNOME Shell 50.3**'ün gerçek kodu.
Çıkarma komutu (arşiv için):

```bash
gresource extract /usr/lib/gnome-shell/libshell-18.so \
  /org/gnome/shell/ui/status/powerProfiles.js
```

Tam dosya (152 satır, birebir):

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

**Bu koddan çıkan sekiz somut kural:**

1. **`HoldProfile` HİÇ KULLANILMIYOR.** Düğme her zaman `ActiveProfile` yazıyor.
   → ppd'de bu **tüm tutamaçları serbest bırakır.** `HoldProfile` ile kendini
   korumak istiyorsan, kullanıcının tek tıkı korumayı öldürür.
2. **`this.visible = this._proxy.g_name_owner !== null;`** — bus adı sahipsizse
   düğme **tamamen kaybolur**. ppd'yi mask edip yerine bir şey koymazsan
   GNOME'un güç kipi düğmesi yok olur.
3. **Menüyü `Profiles` özelliğinden kuruyor**, `.reverse()` ile
   (ppd sıralı `power-saver, balanced, performance` verir → menüde
   performance üstte). **`PROFILE_PARAMS`'ta olmayan profil adı SESSİZCE atlanır.**
   → `gud` adı devralıp `Profiles`'a `"quiet"` diye dördüncü bir profil koyarsa
   **GNOME onu göstermez.** Üç isimden fazlasını sunmanın GNOME'da karşılığı yok.
4. `menuEnabled = this._profileItems.size > 2` → **iki profil sunarsan menü açılmaz**,
   sadece toggle olur. Üç profil sunmak zorundasın.
5. `FALLBACK_PARAMS` → `ActiveProfile` bilinen üçten biri değilse GNOME
   **"Custom"** yazıp `gnome-power-manager-symbolic` ikonunu gösterir.
   Bu, `gud`'un ekstra bir profil adı yayınlaması için **kabul edilebilir** bir
   düşüş yolu (menüde görünmez ama üstte "Custom" yazar).
6. `checked = activeProfile !== 'balanced'` → üst çubuktaki gösterge yalnız
   balanced dışındayken görünür (`bind_property('checked', indicator, 'visible')`).
7. Toggle'a basmak: checked ise `balanced`, değilse `last-selected-power-profile`
   GSetting'i. Yani "son seçilen" GNOME'un kendi hafızasında,
   ppd'nin `selected_profile`'ından **ayrı**.
8. **`PerformanceDegraded` Quick Settings'te GÖSTERİLMİYOR.**
   Ama `gnome-control-center` gösteriyor — [ÖLÇÜM]:
   `strings /usr/bin/gnome-control-center` içinde `PerformanceDegraded`,
   `lap-detected`, `high-operating-temperature`, `ActiveProfileHolds`,
   `No 'ActiveProfileHolds' property on power-profiles-daemon service` var.

### 4.2 GNOME'un gördüğü D-Bus arayüzü — GNOME'un kendi kopyası ppd'den ESKİ

```bash
gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource \
  /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml
```

Bu XML'de bulunanlar: `HoldProfile`, `ReleaseProfile`, `ProfileReleased`,
`ActiveProfile`, `PerformanceInhibited`, `PerformanceDegraded`, `Profiles`,
`Actions`, `ActiveProfileHolds`, `Version`.

**Bulunmayanlar: `BatteryAware`, `SetActionEnabled`, `ActionsInfo`.**
→ GNOME Shell 50.3, ppd 0.30'un tüm API'sini bilmiyor. `gud` bu üçünü
uygulamak zorunda **değil** ama `powerprofilesctl` uyumu istiyorsan uygula.

### 4.3 Üçüncü parti daemon GNOME'un gösterdiği durumu nasıl doğru tutar

Üç seçenek, artan sağlamlık sırasıyla:

**A. Ayna (mirror) — ppd yaşar, `gud` onu izler**
- `gud`, `org.freedesktop.UPower.PowerProfiles` üzerinde
  `PropertiesChanged` dinler, kendi durumunu senkronlar.
- **Sorun:** GNOME'un gösterdiği `ActiveProfile` = ppd'nin fikri; `gud`'un
  gerçekten uyguladığı profil (`quiet`) GNOME'da **hiç görünmez**. Kullanıcı
  "Power Saver" görür, makine quiet'tedir — yalan değil ama eksik.
- **Ek sorun:** `net.hadess.PowerProfiles` **aynı olayı ikinci kez yayınlıyor**
  (belge 03'te ölçüldü). Çift tetiklemeye dikkat.
- Bugün `asus-ppd-izle` betiğinin yaptığı bu.

**B. Devralma (takeover) — `gud` ppd'nin yerine geçer** ⭐ **ÖNERİLEN**
- `systemctl mask power-profiles-daemon.service`
- `gud` root olarak `org.freedesktop.UPower.PowerProfiles` **ve**
  `net.hadess.PowerProfiles` adlarını sahiplenir
  (`ReplaceExisting | AllowReplacement`), ppd'nin D-Bus API'sini **birebir** uygular.
- GNOME düğmesi hiç değişmeden çalışır, ama artık **arkasında `gud` var**:
  `power-saver` → `gud` gerçekten `asus-wmi` düğümüne `quiet` yazar.
- `Profiles` özelliğinde `Driver`/`CpuDriver`/`PlatformDriver` alanlarını
  `"gu606ax"` gibi kendi adınla doldur — `powerprofilesctl` bunu gösterir,
  kullanıcı kimin sürdüğünü görür.
- **Kanıt bu mümkün:** ppd `ALLOW_REPLACEMENT` ile alıyor ve `--replace`
  destekliyor; `system76-power` zaten aynı şeyi yapıyor.
- **Bedeli:** ppd'nin sözleşmesini eksiksiz taşımak zorundasın
  (holds, `ProfileReleased` yalnız çağırana, `PerformanceDegraded`, `Actions`).
  Sözleşmeyi bozarsan `gnome-control-center` ve `powerprofilesctl` kırılır.

**C. Melez — devral ama ppd'nin sürücülerini taklit etme**
- `gud` adı devralır, ama içeride ppd'nin `intel_pstate` sürücüsünün EPP/EPB
  tablolarını (§1.6) **birebir uygular** ki davranış tanıdık kalsın,
  platform profili tarafında ppd'nin emülasyonunu **yapmaz**:
  `power-saver` → `asus-wmi` düğümüne gerçekten `quiet`.
- **Bu, B'nin uygulanış detayı. Fiilen önerilen budur.**

**Ek: `gnome-control-center`'ı memnun etmek**
`ActiveProfileHolds` özelliğini yayınla ve `gud` kendi otomasyonunu bir "hold"
gibi göster (`ApplicationId="org.gu606ax.gud"`, `Reason="pilde otomatik quiet"`).
Kullanıcı Ayarlar > Güç'te kimin tuttuğunu görür. Bu, "sessiz otomasyon"
şikâyetini baştan keser.

### 4.4 Tepsi ikonu — **Wayland + GNOME 50'de gerçekte ne çalışıyor**

**Gerçek: GNOME Shell'in kendisinde StatusNotifierItem/AppIndicator desteği YOK.**
GNOME uzun süre önce eski XEmbed tepsisini kaldırdı ve SNI'yi hiç uygulamadı.
Wayland altında XEmbed zaten teknik olarak imkânsız.

Çalışan tek yol **gnome-shell eklentisi**:
- `appindicatorsupport@rgcjonas.gmail.com` (ubuntu/gnome-shell-extension-appindicator)
  — AppIndicator + KStatusNotifierItem + eski tray ikonlarını Shell'e ekler.
  Wayland'da kurduktan sonra **oturumu kapatıp açmak gerekiyor.**
- `status-tray` (keithvassallomt) — modern GNOME API'leriyle aynı iş,
  temaya göre yeniden renklendirme ve sıralama.

**Bu makinede — [ÖLÇÜM 2026-07-31]:**
```
$ gnome-shell --version
GNOME Shell 50.3

$ gsettings get org.gnome.shell enabled-extensions
['dash-to-dock@micxgx.gmail.com', 'blur-my-shell@aunetx',
 'batt-watt-power-monitor@DarkPhilosophy', 'ding@rastersoft.com',
 'appindicatorsupport@rgcjonas.gmail.com']     ← KURULU VE AÇIK
```

→ **Bu makinede SNI tepsi ikonu çalışır.** Ama:

> **Karar önerisi: tepsiyi BİRİNCİL arayüz yapma.**
> Sebep: kullanıcı eklentiyi kaldırırsa/eklenti GNOME 51'de kırılırsa
> uygulaman görünmez olur. Tepsi **isteğe bağlı ek** olsun.
> **Birincil yol: GNOME'un kendi Quick Settings güç kipi düğmesi** (§4.3-B ile
> zaten senin daemon'una bağlanıyor) + normal bir GTK4/libadwaita penceresi.
> Ek olarak `batt-watt-power-monitor` gibi bir gösterge istersen
> kendi küçük gnome-shell eklentini yazmak, tepsiden **daha sağlam**:
> eklenti doğrudan `gud`'un D-Bus'ıyla konuşur, SNI köprüsüne bağımlı değildir.

**Uygulama kütüphaneleri:**
- Rust: **`ksni`** crate (iovxw/ksni) — KDE/freedesktop SNI spesifikasyonunun saf
  Rust uygulaması. Tokio varsayılan; `tokio` özelliğini kapatıp `async-io`
  açarak runtime-agnostik olur; **bloklayan API'si de var.**
- `tray-icon` crate — Linux'ta `gtk` + `libxdo` + `libappindicator`/
  `libayatana-appindicator` istiyor. **Daha ağır bağımlılık, `ksni` tercih et.**
- Python/GTK4 tarafı: `libayatana-appindicator` GI bağlaması ya da doğrudan
  D-Bus'tan SNI uygulamak. GTK4'te AppIndicator menüleri GTK3 menü nesnesi
  istediği için sürtünme var → **CIKARIM:** Rust tarafında `ksni` ile
  `gud`'un içinden yayınlamak, Python GUI'ye tepsi eklemekten temiz.

### Kaynaklar (bölüm 4)
- Yerel: `gresource extract /usr/lib/gnome-shell/libshell-18.so /org/gnome/shell/ui/status/powerProfiles.js`
- Yerel: `gresource extract /usr/share/gnome-shell/gnome-shell-dbus-interfaces.gresource /org/gnome/shell/dbus-interfaces/org.freedesktop.UPower.PowerProfiles.xml`
- Yerel: `strings /usr/bin/gnome-control-center`, `strings /usr/lib/gsd-power`
- https://extensions.gnome.org/extension/615/appindicator-support/
- https://github.com/ubuntu/gnome-shell-extension-appindicator
- https://github.com/keithvassallomt/status-tray
- https://github.com/iovxw/ksni · https://docs.rs/ksni/latest/ksni/ · https://lib.rs/crates/ksni
- https://lib.rs/crates/tray-icon
- https://github.com/Baldomo/asusctltray/blob/master/README.md (GNOME'da appindicator sorunu)
- https://github.com/dmy3k/auto-power-profile · https://github.com/eliapasquali/power-profile-switcher

---

## 5. Tek yazar (single writer) sorunu

### 5.1 Bu makinedeki yazar envanteri — kim hangi düğüme yazıyor

| düğüm | yazanlar (bugün) | `gud` sonrası olması gereken |
|---|---|---|
| `/sys/firmware/acpi/platform_profile` | ppd, asusd | **hiç kimse** (kesişim düğümü, quiet yok) |
| `/sys/class/platform-profile/<asus-wmi>/profile` | `asus-profil-oto`, `profil.fish` | **yalnız `gud`** |
| `/sys/class/platform-profile/<SoC Power Slider>/profile` | (bilinmiyor — muhtemelen firmware/Intel sürücüsü) | **açık soru** |
| cpufreq `energy_performance_preference` | ppd (intel_pstate), asusd (linked_epp — kapalı), `asus-profil-oto` | **yalnız `gud`** |
| cpufreq `scaling_governor` | ppd (`powersave`) | `gud` |
| cpufreq **`scaling_max_freq`** | **nvidia-powerd** | nvidia-powerd (dokunma, ama bil) |
| `/sys/devices/system/cpu/cpu*/power/energy_perf_bias` | ppd | `gud` |
| `intel-rapl:0/constraint_*` | (kimse) | `gud` |
| `asus_custom_fan_curve/pwm*` | asusd | `gud` ya da asusd (biri) |
| `charge_control_end_threshold` | asusd | `gud` ya da asusd |
| `/dev/hidraw3` (Aura) | asusd | **`gud`** (asusd'nin yolu ölü) |
| `dgpu_disable` / `gpu_mux_mode` | asusd, supergfxd | supergfxd (dokunma) |
| `nvidia-powerd.service` (enable/disable) | **asusd** (`disable_nvidia_powerd_on_battery: true`) | asusd ya da `gud` (biri) |

### 5.2 Mevcut mekanizmalar ve **hangisi işe yarar hangisi yaramaz**

**(a) ppd `HoldProfile` — kısmen işe yarar, tek başına YETMEZ**
- ✔ Uzun ömürlü D-Bus bağlantısı olduğu sürece yaşar (`g_bus_watch_name_on_connection`).
- ✔ `power-saver` `performance`'a karşı öncelikli.
- ✘ **Kullanıcı GNOME'dan profil değiştirirse hepsi düşer** (`release_all_profile_holds`).
- ✘ Yalnız `performance` ve `power-saver` tutulabiliyor; `balanced` tutulamıyor.
- ✘ Yalnız ppd'nin bildiği profillerde çalışır — `quiet` diye bir şey yok.
- **Sonuç:** `gud` ppd'yi *yaşatacaksa* HoldProfile bir savunma katmanıdır,
  ama sağlam kilit değildir.

**(b) systemd-logind inhibitor'ları — BU İŞ İÇİN UYGUN DEĞİL**
`logind` inhibitor kilitleri **sabit bir listeyle sınırlı**:
`shutdown`, `sleep`, `idle`, `handle-power-key`, `handle-suspend-key`,
`handle-hibernate-key`, `handle-lid-switch`, `handle-reboot-key`.
**Rastgele bir kaynağı (sysfs düğümünü) kilitlemek için kullanılamaz.**
`gud` için tek meşru kullanımı: uyku/uyanma çevrimlerinde ayarları yeniden
dayatmak üzere `sleep` inhibitor'ı almak (`delay` modu) —
`systemd-inhibit --what=sleep --mode=delay`. Bu **gerçekten faydalı**:
S3/s2idle sonrası profilin sıfırlandığı ölçülmüşse burada yeniden uygula.

**(c) D-Bus name ownership ile kilit — EN GÜÇLÜ, ÖNERİLEN**
D-Bus'ın kendisi bir mutex'tir: bir well-known adın **tek bir birincil sahibi**
olabilir. Bayraklar:

| bayrak | anlam |
|---|---|
| `DBUS_NAME_FLAG_ALLOW_REPLACEMENT` | "başkası beni devirebilir" |
| `DBUS_NAME_FLAG_REPLACE_EXISTING` | "mevcut sahibi devirmek istiyorum" |
| `DBUS_NAME_FLAG_DO_NOT_QUEUE` | "sıraya girme, alamıyorsam başarısız ol" |

Devirme **yalnız** mevcut sahip `ALLOW_REPLACEMENT` vermişse olur.
ppd veriyor. **`gud` KENDİ adı için (`org.gu606ax.Daemon` gibi) `ALLOW_REPLACEMENT`
VERMESİN** → o zaman ikinci bir `gud` örneği başlayamaz, kendi kendine kilit olur.

**(d) systemd `Conflicts=` — kaba ama gerekli**
`gud.service` içine:
```ini
Conflicts=power-profiles-daemon.service tuned.service tlp.service auto-cpufreq.service system76-power.service
```
systemd `gud` başlarken ötekileri **durdurur**. `mask` edilmişlerse zaten gelmezler.

**(e) `flock`/`O_EXCL` dosya kilidi — sysfs'te işe YARAMAZ**
sysfs attribute'leri normal dosya değil; kooperatif kilit ancak **her iki taraf da
kilidi kontrol ederse** işe yarar. asusd kontrol etmiyor. **Kullanma.**

**(f) inotify ile nöbet (watchdog) — TEK GERÇEKÇİ SAVUNMA**
Belge 02 tuzak 3b'nin gösterdiği gibi, üstüne yazan asenkron.
`gud` ilgili düğümlerde `inotify` (ya da `GFileMonitor` eşdeğeri) tutup,
**beklemediği bir değişiklik görünce kimin yaptığını raporlasın ve
kendi değerini geri dayatsın.** Strateji belgesindeki `GeriAlindi { fail }`
tipi tam olarak bunun için var.

> **Kaç kez dayatmalı?** Sonsuz döngü riski var: asusd yazar → `gud` geri yazar →
> asusd inotify ile uyanır → yazar... **Öneri: üstel geri çekilme + tavan.**
> 3 denemede düzelmezse durumu `GeriAlindi` olarak dondur ve GUI'de kırmızı göster.
> Kavgayı kazanmaya çalışmak yerine **kavgayı raporla ve kaynağı kapat.**

### 5.3 Önerilen desen — "Devral, sahiplen, nöbet tut"

```
Faz A (bugün, kurulum betiği):
  systemctl mask power-profiles-daemon.service
  systemctl mask asusd.service           ← Faz 3'te, Aura/fan devralınınca
  systemctl disable --now asus-ppd-izle.service
  rm /etc/udev/rules.d/99-asus-profil-oto.rules ...
  supergfxd KALSIN (GPU modu alanı ayrı, iyi çalışıyor)
  nvidia-powerd KALSIN (ama §6'ya bak)

Faz B (gud çalışma anı):
  1. Kendi adını al:  org.gu606ax.Daemon
       flags = DO_NOT_QUEUE          (ALLOW_REPLACEMENT VERME)
       alamazsan → hata ver, çık (ikinci örnek engellendi)
  2. ppd adlarını devral:
       org.freedesktop.UPower.PowerProfiles
       net.hadess.PowerProfiles
       flags = ReplaceExisting | AllowReplacement
       (AllowReplacement ver ki kullanıcı gerçek ppd'yi geri getirebilsin)
  3. ppd sözleşmesini birebir uygula (§1.7 semantiği dahil)
  4. sleep inhibitor al (mode=delay), uyanışta yeniden dayat
  5. Sahip olduğun her düğümde inotify nöbeti
```

**Neden `AllowReplacement` VER (ppd adları için):** kullanıcı `gud`'u kaldırıp
`sudo systemctl unmask --now power-profiles-daemon` derse, ppd `--replace`
olmadan adı alamaz ama systemd `gud`'u `Conflicts=` ile durdurur → sorun yok.
Yine de vermek geri dönüşü kolaylaştırır. **Kendi adın için verme.**

### 5.4 Kim ne yapıyor — benzer projelerin çözümü (referans)

| proje | çözümü |
|---|---|
| **system76-power** | ppd'yi devre dışı bırakıp yerine geçiyor — "devralma" deseninin çalışan örneği |
| **auto-cpufreq** | kurulumda GNOME power profiles servisini **otomatik kapatıyor** |
| **TLP** | belgeleriyle çakışmaları listeliyor, kullanıcıya "birini seç" diyor; paket düzeyinde `Conflicts` |
| **ppd** | systemd `Conflicts=` + D-Bus adı tekliği; başka daemon'la konuşmaya çalışmıyor |
| **LACT** | 0.7.5+ ppd'nin amdgpu ayarını ezmesini **otomatik algılayıp** systemd override yazıyor |
| **asusd** | hiçbir şey yapmıyor → sonuç: belgelenmiş kavga |

### Kaynaklar (bölüm 5)
- https://dbus.freedesktop.org/doc/api/html/group__DBusBus.html
- https://dbus.freedesktop.org/doc/dbus-specification.html (RequestName semantiği)
- https://www.freedesktop.org/software/systemd/man/latest/systemd-inhibit.html
- https://www.freedesktop.org/wiki/Software/systemd/inhibit/
- https://sources.debian.org/data/main/p/power-profiles-daemon/0.30-2/src/power-profiles-daemon.c
- https://github.com/pop-os/system76-power/
- https://github.com/AdnanHodzic/auto-cpufreq
- https://linrunner.de/tlp/faq/conflicts.html

---

## 6. nvidia-open 610 + Panther Lake — dinamik güç yönetimi

### 6.1 Bu makinenin ölçülmüş durumu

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

**Yorum:**
- `Runtime D3 status: Enabled (fine-grained)` → RTD3 açık ve ince taneli
  (yani sürücü modül seviyesinde güç kesebiliyor).
- `Video Memory: Off` + `Video Memory Self Refresh: Supported` → VRAM kapalı,
  kart gerçekten derin uykuda.
- **`S0ix Power Management: Status: Disabled`** → S0ix (modern standby) yolu
  kapalı. **CIKARIM:** bu, s2idle sırasında GPU'nun tam kapanmasını engelliyor
  olabilir; belge 05'teki D3cold sorunlarıyla ilişkili olabilir. **Ölçülmedi.**
- `Notebook Dynamic Boost: Supported` → **donanım/SBIOS Dynamic Boost'u
  destekliyor.** Ama `nvidia-powerd` **DC (pil) denetleyicisinin** kapatıldığını
  söylüyor.

### 6.2 nvidia-powerd ne yapıyor

NVIDIA'nın kendi belgesi (`README/dynamicboost.html`):
- Dynamic Boost = **sistem çapında güç denetleyicisi.** İş yüküne göre gücü
  GPU ile CPU arasında kaydırır; toplam termal/elektrik bütçesini aşmaz.
- **CPU tarafını nasıl kısıyor:**
  `/sys/devices/system/cpu/cpu*/cpufreq/**scaling_max_freq**` düğümlerini yazarak
  CPUFreq governor'dan frekans isteğinde bulunuyor.
  → **Bu, `gud`'un cpufreq alanına giren üçüncü bir yazar.**
- Donanım şartı: Ampere veya daha yeni GPU + Intel CometLake veya daha yeni
  (Panther Lake bunu fazlasıyla karşılıyor) / AMD Renoir+.
- Yazılım şartı: systemd, D-Bus, cpufreq altyapısı,
  `nvidia-dbus.conf`'un `/etc/dbus-1/system.d`'ye kopyalanmış olması.
- **AC/DC:** 525 dönemi belgesi "pilde devreye girmez" diyordu;
  **580+ belgesi "AC ve pilde de aktif olur, ama DC'de toplam güç sınırı
  uygulanır" diyor.** İki belge çelişiyor → sürüm farkı. 610'da 580 metni geçerli.
  Zaten bu makinede DC denetleyicisi SBIOS tarafından kapatılmış.

D-Bus policy (`/usr/share/dbus-1/system.d/nvidia-dbus.conf`, ham):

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

systemd unit (`/usr/lib/systemd/system/nvidia-powerd.service`, ham):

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

### 6.3 `DisableNvidiaPowerdOnBattery` ne işe yarıyor

asusd'nin D-Bus özelliği `xyz.ljones.Platform.DisableNvidiaPowerdOnBattery`
(bu makinede `true`), config karşılığı `disable_nvidia_powerd_on_battery: true`.

**Ne yapıyor:** asusd, AC/pil geçişinde ve resume/boot'ta
`nvidia-powerd.service`'i **enable/disable ediyor** (systemd üzerinden).

**Neden:** asusctl CHANGELOG'unun kendi gerekçesi —
*"It has been proven that this nvidia daemon can be problematic when on battery,
not allowing the dgpu to suspend within decent time and sometimes blocking it
completely."* Yani nvidia-powerd pilde dGPU'nun uykuya inmesini geciktiriyor
veya tamamen engelliyor.

**Bilinen yan etki (asusctl issue #290):** asusd, `nvidia-powerd.service`
boot'ta `disable` edilmiş olsa bile **zorla başlatmaya çalışıyor.**
Yani kullanıcının `systemctl disable nvidia-powerd` kararı asusd tarafından
geçersiz kılınabiliyor.

**`gud` için sonuç:**
- Bu davranışı **devralmalısın** (asusd'yi mask edeceksen).
- Uygulaması basit: `AC → systemctl start nvidia-powerd`,
  `pil → systemctl stop nvidia-powerd` (enable/disable yerine start/stop kullan —
  kalıcı durum bozmaz, issue #290'daki tuzağa düşmezsin).
- **Ama önce ölç:** bu makinede DC denetleyicisi zaten SBIOS'ta kapalı olduğu için
  pilde nvidia-powerd'nin ne kadar zarar verdiği **bilinmiyor**.
  Ölçüm: pilde nvidia-powerd açık/kapalı, `/sys/bus/pci/devices/0000:02:00.0/power/runtime_suspended_time`
  farkı.

### 6.4 Runtime PM / D3cold — belge 05 ile ilişki

Belge 05'te ayrıntılı ölçülmüş. Ekosistem tarafından eklenecekler:

- `supergfxd` **`Before=nvidia-powerd.service`** ile başlıyor → GPU modu
  belirlendikten sonra nvidia-powerd geliyor. `asusd` ise
  **`After=nvidia-powerd.service`**. Yani sıralama: `supergfxd → nvidia-powerd → asusd`.
  `gud` bu zincire girecekse `After=dbus.service` yeterli (belge 02 tuzak 8:
  `After=power-profiles-daemon.service` YAZMA — sıralama döngüsü kuruyor).
  **CIKARIM:** aynı tuzak `After=asusd.service` için de geçerli olabilir
  (asusd de `Type=dbus`). **Test edilmedi.**
- supergfxctl'in `Integrated` moda geçişte nvidia-powerd'yi devre dışı bırakması
  ayrı bir upstream issue (supergfxctl #35) — yani **üç ayrı proje**
  (asusd, supergfxd, nvidia'nın kendisi) aynı servisi yönetmeye çalışıyor.
- `/proc/driver/nvidia/gpus/*/power` okuması **kartı uyandırmıyor** ve
  `Notebook Dynamic Boost: Supported` satırı SBIOS desteğini doğrulamanın
  resmî yolu (NVIDIA belgesi bunu tavsiye ediyor).
  Alternatif `nvidia-settings -q DynamicBoostSupport` → **kartı uyandırır, kullanma.**

### Kaynaklar (bölüm 6)
- https://download.nvidia.com/XFree86/Linux-x86_64/580.126.18/README/dynamicboost.html
- https://download.nvidia.com/XFree86/Linux-x86_64/525.60.13/README/dynamicboost.html (eski, AC-only diyor)
- https://forums.developer.nvidia.com/t/dynamic-power-boost-using-nvidia-powerd-on-rtx-5090-laptop-disabled-after-updating-to-linux-kernel-7-0/368706 (2026-05-01 / 2026-06-18)
- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/966 ("Dynamic Boost feature is unreliable")
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/
- https://gitlab.com/asus-linux/asusctl/-/blob/main/CHANGELOG.md
- https://gitlab.com/asus-linux/asusctl/-/issues/290
- https://gitlab.com/asus-linux/supergfxctl/-/work_items/35
- https://www.phoronix.com/news/Ubuntu-25.04-NV-Dynamic-Boost
- Yerel ölçüm: `journalctl -u nvidia-powerd`, `/proc/driver/nvidia/gpus/0000:02:00.0/power`

---

## 7. Çelişkiler — kaynak X diyor, bu makinede Y ölçüldü

### 7.1 nvidia-powerd "kernel 7.0 regresyonu düzeldi" vs. bu makinede hâlâ var

| | |
|---|---|
| **Kaynak** | NVIDIA Developer Forums #368706: RTX 5090 dizüstüde kernel 7.0'a geçince Dynamic Boost bozuldu, GPU 175 W yerine 95 W'ta kaldı, hata `ERROR! Client (presumably SBIOS) has requested to disable Dynamic Boost DC controller`. **2026-06-18: "bir kernel güncellemesiyle düzelmiş görünüyor."** |
| **Bu makinede** | kernel **7.1.5**-1-cachyos, nvidia **610.43.03**, 2026-07-31: **aynı hata hâlâ basılıyor.** |

**Olası açıklamalar:**
1. **Hata mesajı aslında normal olabilir.** Mesaj "Dynamic Boost **DC** controller"
   diyor — DC = pil. SBIOS'un pil tarafı denetleyicisini kapatması **kasıtlı bir
   tasarım kararı** olabilir; AC tarafı etkilenmemiş olabilir.
   Forum kullanıcısının şikâyeti AC'de 175 W alamamaktı, o başka bir belirti.
   `Notebook Dynamic Boost: Supported` satırının varlığı bu yorumu destekliyor.
2. **Model farkı.** Forum kullanıcısının makinesi belirtilmemiş; GU606AX'ın SBIOS'u
   farklı davranıyor olabilir.
3. **Mod farkı.** Bu makinede GPU şu an `Hybrid` + `suspended`. Kart uykudayken
   nvidia-powerd anlamlı bir şey yapamaz. Forum ölçümü yük altındaydı.
4. **CachyOS kernel farkı.** 7.1.5-1-cachyos, upstream 7.1.5 değil; yamalı.

**Ayrım testi (yapılmadı):** AC'de, dGPU'yu uyandıran bir yük altında
`nvidia-smi -q -d POWER` ile fiili TGP'yi okumak.
`nv_base_tgp = 95` (belge 04) ile forum kullanıcısının şikâyet ettiği 95 W'ın
**aynı sayı olması dikkat çekici** — ama `nv_tgp` bu makinede `ENODEV`, yani
dinamik TGP zaten okunamıyor. **Açık soru.**

### 7.2 ppd belgesi "platform_profile kernel API'si yeterli" diyor — bu makinede DEĞİL

| | |
|---|---|
| **Kaynak** | ppd geliştirici belgesi: *"There should not be a need to implement system-specific drivers, as the platform_profile kernel API offers a way to implement system-specific profiles which power-profiles-daemon can consume."* |
| **Bu makinede** | Toplu düğüm `balanced performance` veriyor, `quiet` **kesişimde düşüyor**. ppd `power-saver`'ı `balanced` olarak emüle ediyor. **Kernel API'si yetmiyor.** |

**Neden:** ppd, kernel 6.14'ün getirdiği **per-driver class arayüzünü
(`/sys/class/platform-profile/*`) kullanmıyor.** Bu makinede iki sağlayıcı var
(`asus-wmi` + `SoC Power Slider`) ve doğru cevap sınıf arayüzünde duruyor.
**ppd bir sürüm geride.** → `gud`'un var oluş gerekçelerinden biri tam olarak budur.

### 7.3 "ppd 0.30 kernel 6.14 desteği getirdi" — ne kadar getirdi

| | |
|---|---|
| **Kaynak** | OMG!Ubuntu (2025-02-19) ve NEWS: "better compatibility with kernel 6.14", "can parse the custom ACPI platform profile" |
| **Gerçek** | Tek somut değişiklik: `custom` string'inin `PPD_PROFILE_UNSET`'e eşlenmesi. **Sınıf arayüzüne geçiş YOK.** Binary'nin string tablosu bunu doğruluyor. |

Yani "kernel 6.14 desteği" = "6.14'ün ürettiği yeni string'e çakılmıyor",
"6.14'ün getirdiği yeni yeteneği kullanıyor" değil.

### 7.4 asusctltray README'si "GNOME appindicator'ı bıraktı" — doğru ama eksik

GNOME Shell'in **kendisi** desteklemiyor, doğru. Ama
`appindicatorsupport@rgcjonas.gmail.com` eklentisi bu makinede **kurulu ve açık**,
GNOME 50.3'te çalışıyor. → "GNOME'da tepsi imkânsız" ifadesi bugün yanlış,
"GNOME'da tepsi eklenti gerektirir" doğru.

### 7.5 g-helper-linux "debugfs üzerinden ham ACPI/WMI" — bu makinede doğrulanmadı

Belge 01/02: bu makinede WMI metot çağırma dosyası, char device veya bağlı
sürücü **bulunamadı**; G-Helper'ın 63 device ID'sinin 25'i firmware'de gerçek
ama userspace'ten ulaşılamıyor.
g-helper-linux README'si ise debugfs yolunu (eski modeller için, isteğe bağlı)
iddia ediyor. **Çelişki çözülmedi.** Test: `sudo ls /sys/kernel/debug/asus-nb-wmi/`.

### 7.6 asusd `throttle_thermal_policy`'yi bıraktı — belge 04 hâlâ okuyor

asusctl 6.1.0-rc6'dan itibaren yalnız `platform_profile` API'sini kullanıyor,
`throttle_thermal_policy`'ye **yazmıyor**.
Belge 02/04 bu düğümü **etki doğrulaması** için okuyor — **bu doğru ve
sürdürülebilir**, çünkü artık bağımsız bir gözlem noktası.
Çelişki değil, ama üstünde durulmalı: gelecekte upstream'in planı bu sysfs'i
**tamamen kaldırmak.** O gün geldiğinde etki doğrulaması için yeni bir kanal gerekir.
**Yedek plan: `/sys/class/platform-profile/<asus-wmi>/profile`'ı geri okumak.**

---

## 8. Açık sorular / ölçülmemiş

1. **ppd `performance → power-saver` geçişinin tam günlüğü.**
   `sudo systemctl stop power-profiles-daemon; sudo /usr/lib/power-profiles-daemon --replace -vv`
   çalıştırıp `powerprofilesctl set power-saver` yap, "emulating" / "Failed to write"
   satırlarını yakala. §1.4'teki CIKARIM'ı kesinleştirir.
2. **`SoC Power Slider` sağlayıcısına kim yazıyor?**
   `choices = low-power balanced performance`, şu an `balanced`.
   Bu Intel'in Panther Lake sürücüsü (`intel_pmc`/`intel-hid`?) olabilir.
   Eğer `gud` oraya da `low-power` yazabilirse, toplu düğüm kesişimi ve
   quiet problemi bambaşka bir yerden çözülebilir. **En yüksek getirili açık soru.**
3. **`gud` `Profiles` özelliğine dördüncü bir profil koyarsa**
   `gnome-control-center` ne yapıyor? (gnome-shell atlıyor, biliyoruz.)
4. **`gnome-shell` 51'de `powerProfiles.js` değişiyor mu?** Devralma stratejisi
   bu dosyanın davranışına bağlı; her GNOME yükseltmesinde yeniden çıkar ve karşılaştır.
5. **nvidia-powerd pilde gerçekten zarar veriyor mu (bu makinede)?**
   `runtime_suspended_time` farkı ölçülmedi.
6. **`After=asusd.service` sıralama döngüsü kuruyor mu?** (Tuzak 8'in asusd hali.)
7. **`/sys/kernel/debug/asus-nb-wmi/` var mı?** (g-helper-linux iddiası.)
8. **`S0ix Power Management: Status: Disabled`** neden kapalı, açılabilir mi,
   D3cold davranışıyla ilişkisi ne?

---

## 9. Toplu kaynak listesi

**power-profiles-daemon**
- https://gitlab.freedesktop.org/upower/power-profiles-daemon (Anubis arkasında, WebFetch başarısız)
- https://sources.debian.org/src/power-profiles-daemon/0.30-2/ (kaynak okuma için kullanılan ayna)
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/gdbus-org.freedesktop.UPower.PowerProfiles.html
- https://freedesktop-team.pages.debian.net/power-profiles-daemon/power-profiles-daemon-Platform-Profile-Drivers.html
- https://www.omgubuntu.co.uk/2025/02/power-profiles-daemon-0-30-preps-support-for-linux-6-14
- https://www.linuxfromscratch.org/blfs/view/svn/general/power-profiles-daemon.html
- https://tracker.debian.org/pkg/power-profiles-daemon
- https://archlinux.org/packages/extra/x86_64/power-profiles-daemon/
- https://launchpad.net/ubuntu/+source/power-profiles-daemon/+changelog
- https://bugs.launchpad.net/ubuntu/+source/power-profiles-daemon/+bug/2115041 ("Can't recognize custom ACPI platform profile")
- https://github.com/Rongronggg9/power-profiles-daemon (TLP sürücülü fork, referans)

**Çekirdek / platform profile**
- https://docs.kernel.org/userspace-api/sysfs-platform_profile.html
- https://patchew.org/linux/20241031040952.109057-1-mario.limonciello@amd.com/
- https://lkml.iu.edu/2411.0/05686.html
- https://lkml.iu.edu/hypermail/linux/kernel/2410.3/10796.html
- https://lkml.rescloud.iu.edu/2502.3/03556.html (asus-wmi: quiet → low-power yeniden adlandırma tartışması)
- https://lkml.iu.edu/hypermail/linux/kernel/2108.1/06978.html (asus-wmi platform_profile ilk yama)
- https://www.phoronix.com/news/Linux-ACPI-Platform-Profile

**tuned**
- https://fedoraproject.org/wiki/Changes/TunedAsTheDefaultPowerProfileManagementDaemon
- https://fedoraproject.org/wiki/Changes/TunedReplacesPower-profiles-daemon
- https://github.com/redhat-performance/tuned/blob/master/tuned/ppd/ppd.conf
- https://deepwiki.com/redhat-performance/tuned/3.4-power-profile-daemon
- https://www.phoronix.com/news/Fedora-41-Goes-Tuned-PPD
- https://github.com/nixos/nixpkgs/issues/482325
- https://man.archlinux.org/man/tuned-profiles.7.en

**ASUS ekosistemi**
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
- https://anarchaeopteryx.bearblog.dev/2026-02-03-asus-bios-nvidia-driver-cachyos/ (G14 + CachyOS + NVIDIA teşhisi, 2026-02)

**GPU / güç araçları**
- https://github.com/ilya-zlobintsev/LACT · .../blob/master/README.md
- https://www.linuxcompatible.org/story/lact-091-released-amd-rdna3-fixes-nvidia-vf-curve-and-faster-linux-gpu-monitoring/
- https://github.com/pop-os/system76-power/ · https://deepwiki.com/pop-os/system76-power
- https://github.com/AdnanHodzic/auto-cpufreq
- https://linrunner.de/tlp/faq/conflicts.html
- https://www.gamingonlinux.com/2024/09/corectrl-adds-power-profiles-support-for-amd-rx-7600/
- https://wiki.archlinux.org/title/CPU_frequency_scaling

**GNOME / tepsi**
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

**Yerel ölçüm komutları (tekrar üretmek için)**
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
