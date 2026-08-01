# asusctl / rog-control-center / supergfxctl — kaynak kod incelemesi

**Arastirma tarihi:** 2026-07-31
**Bu makine:** ASUS ROG Zephyrus G16 GU606AX, CachyOS, kernel 7.1.5-1-cachyos,
asusctl 6.3.10-1 (cachyos deposu), supergfxctl 5.2.7-2 (cachyos deposu),
power-profiles-daemon 0.30-3.
**Incelenen upstream:** asusctl `main` @ 6.3.11 (2026-07-31 commit `e36a23f1`),
6.3.10 etiketi, supergfxctl `main` (son commit 2025-11-08), Linux `asus-armoury`
surucusu (mainline).

---

## Ozet

Bu belgede kanitlanan, kullanicinin mevcut belgelerini **degistiren** yedi bulgu:

1. **Proje tasindi.** `gitlab.com/asus-linux/asusctl` 2026-06-02'de 6.3.8'de
   donduruldu; gelistirme `github.com/OpenGamingCollective/asusctl`'e gecti.
   GitLab README'sinde acik migrasyon notu var. `asus-linux.org` hala eski
   GitLab'i gosteriyor — **guncel degil**. supergfxctl ise GitLab'da kaldi ve
   **2025-11-08'den beri commit yok** (fiilen bakimsiz).

2. **`PlatformProfileChoices` = `[Balanced, Performance]`, uc degil iki.**
   Kullanicinin `03-dbus-arayuzleri.md`'sinde "au 2 0 1" olarak gorunen sey
   busctl'in `<uzunluk> <deger...>` formati; yani **uzunluk 2, degerler 0 ve 1**.
   `gdbus` ile dogrulandi: `(<[uint32 0, 1]>,)`. Quiet gercekten yok.

3. **`PlatformProfile` = 4, Quiet degil `Custom`.** Kaynakta enum
   `Balanced=0, Performance=1, Quiet=2, LowPower=3, Custom=4`. asusd bu degeri
   `/sys/firmware/acpi/platform_profile`'dan **string** okuyup ceviriyor; o dosya
   su anda `custom` diyor (iki saglayici ayni profilde degil). Yani 4 = "ACPI
   toplu dugumu saglayicilarin ayristigini bildiriyor", "quiet" degil.
   Kullanicinin "okuma 4 = quiet" cikarimi yanlis.

4. **PPT `-ENODEV`'in kesin sebebi bulundu ve makinede kanitlandi.** Kernel
   gunlugu: `asus_armoury: No matching power limits found for this system`.
   Surucudeki DMI tablosunda (`drivers/platform/x86/asus-armoury.h`,
   `power_limits[]`) 75 kart adi var; **GU606 yok** (GU605CP/CR/CW/CX, GU605MU,
   GU605M var). `tunables->power_limits == NULL` → okuma `-ENODEV`.
   Bu bir asusd hatasi degil, **kernel tablosu eksigi** — ve duzeltmesi 20 satirlik
   bir kernel yamasi.

5. **Aura `NotSupported` %100 yazilim kapisi, donanim degil.** `asusd` efekt
   yazmadan once `config.support_data.basic_modes.contains(&effect.mode)`
   kontrolu yapiyor. Bu liste `/usr/share/asusd/aura_support.ron`'dan geliyor ve
   **GU606 kaydi yok** (ne yerelde ne upstream'de) → varsayilan `[Static]`.
   **Cozum kullanicinin sandiginin aksine hala mevcut:**
   `/etc/asusd/asusd_user_ledmodes.ron` dosyasi kaldirilmadi — kurulu 6.3.10
   ikilisinin icinde string olarak duruyor ve **kullanici tanimli kayitlar once
   yukleniyor**. `aura_19b6.ron` (durum dosyasi) ile karistirilmis.

6. **`quiet` fan egrisinin bos olmasinin sebebi de ayni kok.** asusd fabrika
   egrilerini `get_platform_profile_choices()` dondugu her profile **gecerek**
   okuyor. Choices = [Balanced, Performance] oldugu icin Quiet'e hic gecmiyor →
   `fan_curves.ron`'da `quiet: []`. Makinede dogrulandi.

7. **asusd 6.3.9'da supergfxctl tamamen cikarildi ve GPU modu degistirme mimarisi
   degisti.** Yeni model: `dgpu_disable`/`gpu_mux_mode` degerleri D-Bus'ta
   **kuyruga aliniyor** (`QueuedGpuValue`), `asus-shutdown` servisi kapanista
   nvidia modulleri bosaldiktan sonra yaziyor. Oturum kapatma yok, sonraki
   boot'ta etkili. supergfxd'nin `WaitLogout` + `StopDisplayManager` modeliyle
   **taban tabana zit** — ve ikisi ayni anda kurulu (bu makinedeki durum).

Ayrica: **crates.io'da isine yarayacak hicbir sey yok.** `rog_anime` disinda
(1.3.0, 2021-12-19) hicbiri yayimlanmamis. Kod odunc almanin tek yolu git/path
bagimliligi veya dosya kopyalamak; lisans MPL-2.0 (dosya bazli copyleft).

---

## 1. Crate haritasi

### 1.1 Workspace uyeleri (main, `Cargo.toml` ham)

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

> GitLab'daki `main` ayni dosyada `version = "6.3.8"` ve
> `repository = "https://gitlab.com/asus-linux/asusctl"` diyor. Fark, migrasyonun
> kaniti.

### 1.2 Her crate ne yapiyor

| crate | rol | senin icin degeri |
|---|---|---|
| **`rog-platform`** | Tum sysfs/udev/hidraw erisim katmani. `platform.rs` (platform_profile + GpuMode enum), `asus_armoury.rs` (firmware-attributes sarmalayici), `gpu_pci.rs` (dGPU tespiti + guc durumu), `hid_raw.rs`, `power.rs` (pil/AC), `cpu.rs` (governor/EPP), `keyboard_led.rs`, `backlight.rs`, `cled.rs`, `usb_raw.rs`, `macros.rs` | **En degerli parca.** Senin `gu-core`'un yapacagi isin ~%70'i burada. Yayimlanmamis ama kopyalanabilir. |
| **`rog-aura`** | Aura tip sistemi + **HID paket uretimi**. `builtin_modes.rs` (0x5d 0xb3 paketi), `usb.rs` (SET/APPLY paketleri), `keyboard/advanced.rs` (per-key 0xbc paketleri), `keyboard/power.rs` (guc bolgeleri bit haritasi), `aura_detection.rs` (destek veritabani), `effects/` | **Aura'yi hidraw'dan surmek icin aradigin sey tam olarak burada.** Bolum 7'de ham baytlar var. |
| **`rog-profiles`** | Fan egrisi tipleri. `lib.rs` (`find_fan_curve_node()`, `FanCurveProfiles`), `fan_curve_set.rs` (`CurveData`, yuzde↔pwm cevrimi, cihaza yazma) | Kucuk ama dogru. `pwm{n}_enable` semantigi burada. |
| **`rog-anime`** | AniMe Matrix goruntu/gif isleme (glam, pix, png_pong, gif) | **Bu makinede AniMe yok.** Ilgisiz. |
| **`rog-slash`** | Slash lighting (GA403/GU605 vb. yan serit) | GU606AX'te yok. Ilgisiz. |
| **`rog-scsi`** | ROG harici disk (STRIX Arion) RGB'si, SG_IO uzerinden | Ilgisiz. |
| **`rog-dbus`** | zbus **istemci proxy'leri** (`zbus_platform.rs`, `zbus_aura.rs`, `zbus_fan_curves.rs`, `asus_armoury.rs`, ...). `asusd`'ye **path bagimliligi** var. | Sadece asusd'ye konusacaksan. Devralma planinda gecici. |
| **`asusd`** | Sistem daemon'u. `ctrl_platform.rs` (44 KB — profil/EPP/AC-DC), `ctrl_fancurves.rs`, `asus_armoury.rs`, `ctrl_gpu.rs`, `ctrl_backlight.rs`, `aura_laptop/`, `aura_anime/`, `aura_slash/`, `aura_scsi/`, `aura_manager.rs`, `config.rs` | Referans davranis. Kopyalanacak degil, **anlasilacak**. |
| **`asusctl`** | CLI. `main.rs`, `cli_opts.rs`, `aura_cli.rs`, `fan_curve_cli.rs`, `anime_cli.rs`, `slash_cli.rs`, `scsi_cli.rs`, `xgm_led_cli.rs` | `gu` CLI'in icin arayuz ornegi. |
| **`asusd-user`** | Kullanici oturumu daemon'u (AniMe animasyonlari) | Ilgisiz. |
| **`asus-shutdown`** | Kapanista kuyruklanmis GPU firmware yazmalarini uygulayan servis | **Cok onemli** — bolum 5.4. |
| **`rog-control-center`** | Slint GUI + tray (`ksni`) | Senin GTK4 GUI'nin yerine gececek. `ui/setup_*.rs` iyi referans. |
| **`config-traits`** | `StdConfig`/`StdConfigLoad` — RON config yukleme/yazma trait'leri | Kucuk, kopyalanabilir. |
| **`dmi-id`** | `/sys/class/dmi/id/*` okuyucu | 1 dosya. Kopyala gec. |
| **`simulators`** | AniMe LED haritasi simulatoru + (6.3.11'de) donanim test kosumu | Ilgisiz. |

### 1.3 Ayri kutuphane olarak kullanilabilirlik — crates.io durumu

`https://crates.io/api/v1/crates/<ad>` ile sorgulandi (2026-07-31):

| crate adi | crates.io | not |
|---|---|---|
| `rog_anime` | **VAR** — max 1.3.0, son guncelleme **2021-12-19**, 6951 indirme | 4.5 yil eski, workspace'teki 6.3.11 ile alakasiz |
| `rog_aura` | **YOK** | |
| `rog_platform` | **YOK** | |
| `rog_dbus` | **YOK** | |
| `rog_profiles` | **YOK** | |
| `rog_slash` | **YOK** | |
| `rog_scsi` | **YOK** | |
| `asusctl` / `asusd` | **YOK** | |
| `supergfxctl` | **YOK** | |
| `dmi_id` / `config_traits` | **YOK** | |

Tireli varyantlar (`rog-aura`, `rog-platform` ...) da yok.

**Neden yayimlanamiyorlar:** crate manifest'leri path bagimliligi kullaniyor ve
crates.io path bagimliligi kabul etmiyor:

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

`rog-dbus` ayrica **`asusd`'nin kendisine** bagimli — yani istemci kutuphanesini
almak daemon'un tamamini derlemek demek. Bu, "sadece proxy'leri al" fikrini
oldurur.

### 1.4 Crate manifest'leri (ham)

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

### 1.5 Workspace bagimliliklari (surumler — senin de kullanacaklarin)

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
# ... (tokio, zbus 5.x, serde, slint, udev, thiserror devami)
```

Onemli: **zbus 5.x** ve **logind-zbus 5.3.x**. Senin `gud` da bunlari kullanmali,
yoksa D-Bus tip imzalarinda uyusmazlik yasarsin.

### 1.6 Kaynaklar (bolum 1)

- https://raw.githubusercontent.com/flukejones/asusctl/main/Cargo.toml
- https://gitlab.com/asus-linux/asusctl/-/raw/main/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-aura/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/Cargo.toml
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/Cargo.toml
- https://crates.io/api/v1/crates/rog_anime  (VAR, 1.3.0, 2021-12-19)
- https://crates.io/api/v1/crates/rog_platform  (404)

---

## 2. Lisans — MPL-2.0, ve kod odunc almanin sartlari

`LICENSE` dosyasi: **Mozilla Public License Version 2.0**, 373 satir, standart
metin. Ayrica `rog-anime/LICENSE`, `rog-aura/LICENSE`, `simulators/LICENSE`
kopyalari var. `Cargo.toml`: `license = "MPL-2.0"`. README:

> "Mozilla Public License 2 (MPL-2.0)"

supergfxctl `Cargo.toml`: `license = "MPL-2.0"` (ayni).

**MPL-2.0 pratikte ne demek (senin durumun icin):**

| yaptigin sey | zorunlulugun |
|---|---|
| `rog-platform`'dan bir **dosyayi** kopyalayip `gu-core`'a koymak | O **dosya** MPL-2.0 kalir. Basindaki lisans basligini koru. Kaynagini yayimlamalisin. Projenin geri kalani istedigin lisansta olabilir. |
| Bir dosyadan **fonksiyon/veri tablosu** alip kendi dosyana yapistirmak | O dosya "Modifications" sayilir → MPL kapsamina girer. Guvenli yol: **ayri dosyada tut** (`src/vendor/rog_platform_hidraw.rs` gibi) ve baslikla isaretle. |
| Sadece **protokolu** (bayt formatini, sysfs yollarini) belgeden ogrenip sifirdan yazmak | **Hicbir zorunluluk yok.** Olgular telif kapsaminda degil. |
| Git bagimliligi olarak linklemek (`rog_platform = { git = "..." }`) | Kutuphane MPL kalir, senin kodun etkilenmez. Ama surum sabitleme derdi (bkz. 1.3). |
| Ikili dagitmak | MPL kaynak kodunu erisilebilir kilmani ister; "dosya bazli" olduğu icin sadece MPL dosyalari. |

MPL-2.0 **GPL degil**: tum projeyi bulastirmaz, dosya sinirinda durur. Bu, senin
"cekirdegi Rust yaz, GUI Python" yiginin icin **en rahat** senaryo.

> **Tavsiye:** kopyaladigin her MPL dosyasini `src/vendor/` altinda topla,
> `README`'de "bu dizin asusctl'den alinmistir, MPL-2.0" yaz, dosya basliklarini
> silme. Protokol bilgisini (bayt tablolari, sysfs yollari) bu belgeden alip
> kendi kodunu yazdiginda ise hicbir yukumluluk yok.

**Kaynaklar:** https://raw.githubusercontent.com/flukejones/asusctl/main/LICENSE ·
https://raw.githubusercontent.com/flukejones/asusctl/main/README.md (bolum
"License & Trademarks") · https://gitlab.com/asus-linux/supergfxctl/-/raw/main/Cargo.toml

---

## 3. D-Bus API — tam hali ve 6.3.x'te ne degisti

### 3.1 asusd — `xyz.ljones.Asusd` (system bus)

Nesne agaci bu makinede (6.3.10):

```
/xyz/ljones                       → xyz.ljones.Platform, xyz.ljones.FanCurves, xyz.ljones.Backlight
/xyz/ljones/Gpu                   → xyz.ljones.Gpu                (SALT OKUNUR)
/xyz/ljones/asus_armoury/<attr>   → xyz.ljones.AsusArmoury        (attr basina bir nesne)
/xyz/ljones/aura/19b6_2_4         → xyz.ljones.Aura
```

`rog-dbus/src/lib.rs` bunlari **ObjectManager** ile kesfediyor — sabit yol
yazmiyor:

```rust
let f = zbus::fdo::ObjectManagerProxy::new(&conn, "xyz.ljones.Asusd", "/").await?;
let interfaces = f.get_managed_objects().await?;
// arayuz adina gore path topla, sirala, proxy kur
```

**Senin uygulaman da boyle yapmali.** `19b6_2_4` yolu urun kimligine ve USB
arayuz/endpoint numarasina gore olusuyor; sabit yazma.

### 3.2 `xyz.ljones.Platform` — bu makinedeki canli degerler (gdbus ile)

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

Dogrulama komutlari ve ciktilari (2026-07-31):

```
$ gdbus call --system --dest xyz.ljones.Asusd --object-path /xyz/ljones \
    --method org.freedesktop.DBus.Properties.Get xyz.ljones.Platform PlatformProfileChoices
(<[uint32 0, 1]>,)

$ gdbus ... PlatformProfile
(<uint32 4>,)
```

### 3.3 ⚠️ CELISKI — `PlatformProfileChoices` uc degil iki

Kullanicinin `03-dbus-arayuzleri.md`'sinde:

```
.PlatformProfileChoices  property  au  2 0 1   emits-change
```

ve `02-yol-haritasi.md`'sinde:

> `PlatformProfileChoices` = `[2, 0, 1]`. Yani asusd quiet'i **okurken 4, yazarken 2**

**Bu bir okuma hatasi.** `busctl` dizileri `<eleman_sayisi> <eleman...>` diye
basar. `au 2 0 1` = "2 elemanli u dizisi: 0, 1". `gdbus` ayni sorguya
`(<[uint32 0, 1]>,)` diyor. Ayni format belgedeki diger satirlarda da var ve
orada dogru yorumlanmis:

| busctl satiri | gercek icerik |
|---|---|
| `.SupportedBasicModes property au 1 0` | 1 elemanli: `[Static]` ✔ dogru yorumlanmis |
| `.SupportedBrightness property au 4 0 1 2 3` | 4 elemanli: `[0,1,2,3]` ✔ |
| `.PossibleValues property ai 2 0 1` | 2 elemanli: `[0,1]` ✔ |
| `.PlatformProfileChoices property au 2 0 1` | 2 elemanli: `[0,1]` ✘ 3 sanilmis |

**Sonuc:** Quiet gercekten choices'ta yok. "asusd'nin kendi enum listesi" diye
bir yorum gerekmiyor — liste dogrudan `/sys/firmware/acpi/platform_profile_choices`
dosyasindan geliyor (bolum 3.5).

### 3.4 ⚠️ CELISKI — `PlatformProfile = 4` Quiet degil, **Custom**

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

Yani **string okunup enum'a ceviriliyor.** Bu makinede:

```
$ cat /sys/firmware/acpi/platform_profile
custom
```

→ `"custom"` → `Custom = 4`. Okuma/yazma **asimetrik degil**; enum tek ve
tutarli. Sadece toplu dugumun bildirdigi deger "custom".

`LowPower = 3` ve `Custom = 4` **6.3.x serisinde eklendi** (CHANGELOG 6.3.1:
"Fix improper Quiet profile usage when only LowPower is available"). Eski
belgelerde bu iki deger yok.

### 3.5 asusd hangi dosyayi okuyor — kok sebep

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
            pp_path: PathBuf::from("/sys/firmware/acpi"),   // ← TOPLU DUGUM
        });
    }
}
```

**`pp_path` sabit olarak `/sys/firmware/acpi`.** asusd surucu dugumunu
(`/sys/class/platform-profile/platform-profile-N/profile`) **hic kullanmiyor**.
Bu makinede olculen durum:

```
$ cat /sys/firmware/acpi/platform_profile
custom
$ cat /sys/firmware/acpi/platform_profile_choices
balanced performance

$ for d in /sys/class/platform-profile/platform-profile-*; do ... done
platform-profile-0  name=asus-wmi          profile=quiet     choices=quiet balanced performance
platform-profile-1  name="SoC Power Slider" profile=balanced choices=low-power balanced performance
```

Iki saglayici var: `asus-wmi` ve **`SoC Power Slider`** (Intel Panther Lake).
Kesisim = `{balanced, performance}`. `quiet` yalnizca asus-wmi'de, `low-power`
yalnizca SoC'de → ikisi de toplu dugumden dusuyor. Profiller ayristigi icin toplu
dugum `custom` bildiriyor.

**Kullanicinin uygulamasi icin karar:** `pp_path`'i sabitleme. Once
`/sys/class/platform-profile/*/name` icinde `asus-wmi` ara, `profile`+`choices`'i
oradan oku/yaz; toplu dugumu sadece "ppd ne yapiyor" gozlemi icin kullan.
asusctl'in yapmadigi sey tam olarak bu.

### 3.6 `xyz.ljones.FanCurves`

```
FanCurveData             method  u                            → a(s(yyyyyyyy)(yyyyyyyy)b)
SetCurvesToDefaults      method  u                            → -
SetFanCurve              method  u(s(yyyyyyyy)(yyyyyyyy)b)    → -
SetFanCurvesEnabled      method  ub                           → -
SetProfileFanCurveEnabled method usb                          → -
```

Tuple sirasi: `(fan_adi: s, pwm: [u8;8], temp: [u8;8], enabled: b)`.
`fan` alani `FanCurvePU` ve **string** olarak serilesiyor
(`zvariant(signature = "s")`): `"cpu"` / `"gpu"` / `"mid"` — introspect'te `CPU`,
`GPU` gorunuyor.

Canli cikti (2026-07-31):

```
$ gdbus call --system --dest xyz.ljones.Asusd --object-path /xyz/ljones \
    --method xyz.ljones.FanCurves.FanCurveData 0        # 0 = Balanced
([('CPU', (0x02,0x0c,0x1c,0x2d,0x38,0x56,0x70,0x82),
          (0x00,0x37,0x3b,0x3f,0x43,0x47,0x4b,0x4f), false),
  ('GPU', (0x02,0x0c,0x1c,0x2b,0x38,0x51,0x66,0x75),
          (0x00,0x31,0x35,0x39,0x3d,0x41,0x44,0x47), false)],)

$ ... FanCurveData 2                                     # 2 = Quiet
(@a(s(yyyyyyyy)(yyyyyyyy)b) [],)                        ← BOS
```

Quiet bos. Sebebi bolum 6.3'te.

### 3.7 `xyz.ljones.AsusArmoury` (attr basina nesne)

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

`QueuedGpuValue` + `ApplyQueuedGpuValue` **6.3.9+ ile geldi** — GPU modu
degisiminin kapanisa ertelenmesi icin (bolum 5.4).

Bu makinedeki nesneler:
`boot_sound, charge_mode, dgpu_disable, gpu_mux_mode, nv_base_tgp,
nv_dynamic_boost, nv_temp_target, nv_tgp, ppt_pl1_spl, ppt_pl2_sppt, ppt_pl3_fppt`
(D-Bus'ta). sysfs'te ek olarak `pending_reboot` var, **`ppt_enabled` YOK** — bu
onemli, bolum 4.4.

asusd'nin bildigi tum attribute adlari (kurulu ikiliden `strings` ile):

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

`LedModeData` tuple duzeni (`AuraEffect`):
`(mode: u, zone: u, colour1: (yyy), colour2: (yyy), speed: s, direction: s)`.
`speed` ve `direction` **string** olarak serilesir (`zvariant(signature="s")`),
`"Med"` / `"Right"` gibi — bu yuzden introspect'te `ss` gorunuyor.

`LedPower` = `(a(ubbbb))` = `[(zone: u, boot: b, awake: b, sleep: b, shutdown: b)]`.

`DirectAddressingRaw(aay)` = per-key/zoned ham paket dizisi. Istemci tarafinda
`rog-dbus` her cagriyi **33 ms bloke ediyor**:

```rust
const BLOCKING_TIME: u64 = 33; // 100ms = 10 FPS, max 50ms = 20 FPS, 40ms = 25 FPS
pub fn direct_addressing_raw(&self, direct_raw: AuraLaptopUsbPackets) -> Result<()> {
    self.0.direct_addressing_raw(direct_raw)?;
    std::thread::sleep(std::time::Duration::from_millis(BLOCKING_TIME));
    Ok(())
}
```

→ **~30 FPS tavan.** Dogrudan hidraw yazarsan bu sinir yok.

### 3.9 `xyz.ljones.Gpu` — SALT OKUNUR

`asusd/src/ctrl_gpu.rs` (6.3.10 etiketi):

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

**Setter yok.** `Mode` sadece iki sysfs attribute'undan **turetiliyor**. Mod
degistirmek icin `asus_armoury/dgpu_disable` veya `.../gpu_mux_mode` nesnesine
yazilir (ve o da kuyruklanir — bolum 5.4).

`power_status` bir inotify izleyicisi ile `runtime_status` dosyasindan geliyor;
dGPU yoksa **3 saniyede bir** periyodik yeniden tespit
(`"CtrlGpu: starting periodic re-detection (every 3s)"`).

### 3.10 6.3.x'te D-Bus'ta ne degisti (CHANGELOG'dan)

| surum | D-Bus/mimari degisiklik |
|---|---|
| **6.0.0** | zbus 4.0.1'e gecis; slint UI; **tum arayuzler `/org/asuslinux/` altina**; Aura arayuzu coklu cihaz + hotplug icin yeniden yapilandirildi |
| 6.0.6 | dbus yollari sanitize edildi; **ObjectManager koke (`/`) tasindi** |
| 6.1.5 | fan-curve proxy tip imzalari duzeltildi |
| 6.1.15 | asus-armoury durumu AC fis durumuna gore guncelleniyor |
| 6.1.22 | `nv_tgp` yazilabilir; dGPU attribute'lari guc profili gibi ele aliniyor |
| **6.3.0** | TUF klavye powerstate; CLI basitlestirildi |
| 6.3.1 | **"Fix improper Quiet profile usage when only LowPower is available"** — `LowPower` enum degeri buradan |
| 6.3.4 | `ppt_pl3_sppt` PPT olarak siniflandirilmiyordu → duzeltildi |
| 6.3.5 | `dgpu_base_tgp` → `nv_base_tgp` ad duzeltmesi; `nv_tgp` slider |
| 6.3.8 | **"Prevent setting custom TDP without a custom fan curve"**; aura paket boyutu duzeltmesi; `asusd.service` 226/NAMESPACE |
| **6.3.9** | **"Remove supergfxctl completely"**; `QueuedGpuValue`/`ApplyQueuedGpuValue`; XG Mobile LED arayuzu; slash CLI degisti |
| 6.3.10 | donanim izleme bolumu (GUI); XDG kisayollar |
| 6.3.11 | GPU guc cekimi hesabi; GPU durum tespit dongusu; tray ikonu rengi |

> **`Version` property "6.3.9" diyor ama paket 6.3.10.** 6.3.10 etiketinde
> workspace `version` alani guncellenmemis. Surum tespitini `Version`'a degil,
> paket yoneticisine veya davranis testine dayandir.

### 3.11 power-profiles-daemon — degismedi ama tuzagi var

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

`Profiles` icinde `"PlatformDriver": "platform_profile"` — ppd de **ayni toplu
dugume** yaziyor. Ve olay iki kez yayiliyor:

```
/org/freedesktop/UPower/PowerProfiles : org.freedesktop.DBus.Properties.PropertiesChanged
/net/hadess/PowerProfiles            : AYNI olay eski arayuz adiyla
```

Ikisini de dinlersen cift tetikleme. (Kullanicinin belgesinde zaten var, teyit
edildi.)

### 3.12 Kaynaklar (bolum 3)

- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/src/platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/6.3.10/asusd/src/ctrl_gpu.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/src/zbus_aura.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-dbus/src/lib.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/CHANGELOG.md
- Yerel olcum: `gdbus call --system --dest xyz.ljones.Asusd ...` (2026-07-31)

---

## 4. `asus_armoury` destegi — kernel ve asusd tarafi

### 4.1 Kernel: surucu nereden geliyor

`asus-armoury` surucusu Luke D. Jones + Denis Benato tarafindan yazildi,
`fw_attributes_class` cercevesini kullaniyor, **mainline'a Linux 6.19'da girdi**.
asusctl README:

> "Support for TDP is tied to the new asus-armoury driver: available mainline
> since linux 6.19: everything older is not supported."

Bu makinede:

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

> **Not:** surucunun lisansi **GPL** (kernel modulu), asusctl'in MPL'inden ayri.

Ayrica kernel su uyariyi basiyor:

```
asus_wmi: Accessing attributes through /sys/bus/platform/asus_wmi is deprecated
          and will be removed in a future release.
          Please switch over to /sys/class/firmware_attributes.
```

### 4.2 asusd hangi yolu kullaniyor

`rog-platform/src/asus_armoury.rs`:

```rust
/// The root sysfs path. This path should never change in kernel so
/// using udev to find it *should* not be required.
const BASE_DIR: &str = "/sys/class/firmware-attributes/asus-armoury/attributes/";
```

`rog-platform/src/gpu_pci.rs` (6.3.11) ise **ikili yol** kullaniyor ve neden
oyle oldugunu aciklamis:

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

Bu makinede **her ikisi de** var (CachyOS `CONFIG_ASUS_WMI_DEPRECATED_ATTRS=y`
ile derliyor):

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

**Senin uygulaman icin kural:** `firmware-attributes` once, `asus-nb-wmi` fallback.
Sadece `asus-nb-wmi`'ye yazan kod (= supergfxctl, bkz. 5.2) ilerideki kernel
derlemelerinde sessizce olur.

### 4.3 ⚠️ `-ENODEV`'in kesin sebebi — kernel DMI tablosunda GU606 yok

Bu makinede olculen (AC takili, `online=1`):

| attribute | `current_value` | `min/max/default` | `type` |
|---|---|---|---|
| `ppt_pl1_spl` | **ENODEV** | yok | integer |
| `ppt_pl2_sppt` | **ENODEV** | yok | integer |
| `ppt_pl3_fppt` | **ENODEV** | yok | integer |
| `nv_tgp` | **ENODEV** | yok | integer |
| `nv_dynamic_boost` | **ENODEV** | yok | integer |
| `nv_temp_target` | **ENODEV** | yok | integer |
| `nv_base_tgp` | **95** | yok | integer |
| `dgpu_disable` | 0 | poss=`0;1` | enumeration |
| `gpu_mux_mode` | 1 | poss=`0;1` | enumeration |
| `charge_mode` | 50 | poss=`0;1;2` | enumeration |
| `boot_sound` | 0 | poss=`0;1` | enumeration |

Kernel gunlugu (boot, 2026-07-31 16:59:36):

```
asus_armoury: No matching power limits found for this system
asus_wmi: Initialization: 0x1
asus_wmi: SFUN value: 0x21
asus_wmi: fan_curve_get_factory_default (0x00110032) failed: -19
```

Surucudeki kod (`drivers/platform/x86/asus-armoury.c`):

```c
#define __ROG_TUNABLE_SHOW(...)  \
    ...                          \
    if (!tunables || !tunables->power_limits) \
        return -ENODEV;
```

ve attribute'un hic olusturulmamasini saglayan:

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

`drivers/platform/x86/asus-armoury.h` icindeki `power_limits[]` DMI tablosunda
**75 kart adi** var:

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

**`GU606` yok.** Bu makine `/sys/class/dmi/id/board_name` = `GU606AX`.

Struct'lar (v14/v15 yamasindan):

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

En yakin komsu — **GU605CX** kaydi (ham):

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

ve GU605MU'nun AC blogu (karsilastirma icin):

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

**Ilginc uyum:** GU605CX'in `nv_tgp_min = 95` degeri bu makinedeki
`nv_base_tgp = 95` ile ayni. GU606AX'in RTX 5090 Max-Q'su icin gercek tavan
olculmeli, ama tablo yapisi birebir kopyalanabilir.

**Bu senin icin ne demek:**
- PPT/TDP kontrolu **bu makinede su an userspace'ten mumkun degil** — sebebi
  asusd degil, kernel.
- Iki yol var: (a) kernele GU606AX kaydi ekleyip upstream'e gondermek
  (~25 satir, `asus-armoury.h`), (b) PPT'yi tamamen kapsam disi birakip Intel
  RAPL ile yetinmek.
- `requires_fan_curve: true` bayragi, asusd'nin 6.3.8'deki "Prevent setting custom
  TDP without a custom fan curve" davranisinin kernel tarafindaki karsiligi.

**Ek bulgu:** `fan_curve_get_factory_default (0x00110032) failed: -19` (-19 =
ENODEV). WMI'nin fabrika fan egrisi sorgusu **en az bir profil icin** basarisiz
oluyor. Bu, `quiet` fan egrisinin bos kalmasina ikinci bir katki olabilir
(choices eksigine ek olarak). Hangi profil icin patladigi olculmedi —
**CIKARIM**, dogrulanmadi.

### 4.4 ⚠️ asusd tarafi: `ppt_enabled` yoksa PPT yazmalari **sessizce yutuluyor**

`asusd/src/asus_armoury.rs` — `set_current_value` icinde:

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
// write config after setting value  ← config YINE DE yaziliyor
self.config.lock().await.write();
```

Yani **D-Bus cagrisi basarili doner, config'e yazilir, donanima yazilmaz.**
Upstream issue #149 (2026-07-02, acik):

> "set_current_value for a Ppt attribute only writes to sysfs when the current
> profile's `Tuning.enabled == true`" — kernel `ppt_enabled` attribute'unu
> sunmuyorsa bu bayrak hic acilmiyor.

Etkilenen: asusctl 6.3.8+, kernel 7.1.2+ (mainline asus-armoury, ≥6.19).
Ornek kart: ROG Strix SCAR 17 (G634JZ). **Bu makinede de `ppt_enabled` yok.**

Bu makinedeki `asusd.ron` bunu dogruluyor:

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

Uc profil de `enabled: false`, ve **Quiet hic yok** (choices'ta olmadigi icin).
D-Bus'ta karsiligi `EnablePptGroup = false`.

**Sonuc:** GU606AX'te PPT icin **iki bagimsiz duvar** var — kernel DMI tablosu
(ENODEV) ve asusd'nin tuning kapisi. Ikisini de asmadan tek watt degismez.

### 4.5 ⚠️ Bir attribute reddedilirse **hepsi** dusuyor (issue #132)

`asusd/src/asus_armoury.rs:587` civari — `start_attributes_zbus()` icinde reload
hatasinda `break` kullanilmis (`continue` yerine):

> "When a single firmware attribute fails to reload during boot, the entire
> asus-armoury D-Bus interface fails to register, making rog-control-center
> report 'The asus-armoury driver is not loaded' despite the kernel module being
> active."

Tetikleyen: `nv_dynamic_boost`. Pilde Balanced/Quiet ile boot edilince asusd
kaydedilmis `20` degerini geri yuklemeye calisiyor, firmware `EINVAL` doneyerek
reddediyor (pilde gercek tavan `max_value = 20`'den dusuk).

Durum: 6.3.8 `main`'de hala var. Onerilen duzeltme `break` → `continue`.

Kullanicinin belgesinde gorulen:

```
[ERROR asusd::asus_armoury] Failed to emit updated limits for attribute 'ppt_pl1_spl':
        Zbus(FDO(Failed("Could not read current value")))
```

Bu, `emit_limits()` icindeki dongu — orada `last_err` toplanip devam ediliyor
(hepsi kaybolmuyor), ama `reload` yolundaki `break` ayri bir sorun.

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

**Senin `gud` icin ders:** her attribute'u **bagimsiz** kaydet. Bir tanesi
ENODEV/EINVAL verirse digerlerini iptal etme. Bu makinede alti attribute
ENODEV — `break` mantigi burada felakete yol acar.

### 4.6 Kaynaklar (bolum 4)

- https://lwn.net/Articles/1042745/  (asus-armoury yama serisi, v15, 2025-10-20)
- https://lkml.iu.edu/hypermail/linux/kernel/2510.1/07378.html  ([PATCH v14 9/9] ppt_* ve nv_* knobs)
- https://patchew.org/linux/20250813165620.1131127-1-benato.denis96@gmail.com/
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.c
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/platform/x86/asus-armoury.h
- https://github.com/OpenGamingCollective/asusctl/issues/149  (PPT sessizce dusuyor, acik)
- https://github.com/OpenGamingCollective/asusctl/pull/150  (duzeltme PR'i, acik)
- https://github.com/OpenGamingCollective/asusctl/issues/132  (break → continue, acik)
- Yerel olcum: `journalctl -k`, `/sys/class/firmware-attributes/asus-armoury/attributes/*`

---

## 5. supergfxd — GPU modlarini TAM OLARAK nasil degistiriyor

supergfxctl 5.2.7, MPL-2.0, `gitlab.com/asus-linux/supergfxctl`.
**Son commit 2025-11-08** (`5d503b1e`, "Merge branch 'asusmuxdgpu-fix'").
AUR paketi son degisiklik **2025-06-18**. Fiilen bakimsiz.

### 5.1 Sabitler — hangi dosyalara dokunuyor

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

### 5.2 ⚠️ supergfxctl SADECE eski (deprecated) yolu kullaniyor

Yukaridaki uc yol da `/sys/devices/platform/asus-nb-wmi/` altinda.
`firmware-attributes` yolu **hic gecmiyor** (kaynak agacinda sifir kez).

Kernel bu yolu deprecate etti ve `CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n` ile derlenen
cekirdeklerde **hic olusmuyor**. asusctl 6.3.11 bunu farkedip ikili yola gecti
(bolum 4.2), supergfxctl gecmedi ve gelistirme durdu.

**Ongoru (CIKARIM):** CachyOS bir gun `CONFIG_ASUS_WMI_DEPRECATED_ATTRS=n`
yaparsa supergfxd `asus_dgpu_disable_exists()` → `false` doner,
`get_supported_modes()` sadece `[Integrated]` verir ve GPU degistirme tamamen
olur. Bu, senin uygulamanin **devralmasi icin somut bir gerekce**.

### 5.3 Mekanizma — `StagedAction` listesi ve `perform()`

supergfxd modu **atomik degil**: her gecis bir **eylem listesi** olarak
uretiliyor, sonra sirayla calistiriliyor.

Tum eylemler (`src/actions.rs`, `enum StagedAction`):

```rust
pub enum StagedAction {
    WaitLogout,                 // kullanicinin cikisini bekle (logind)
    StopDisplayManager,         // display-manager.service durdur
    StartDisplayManager,        // display-manager.service baslat
    NoLogind,                   // logind kullanilmiyor isareti
    LoadGpuDrivers,             // modprobe nvidia*
    UnloadGpuDrivers,           // rmmod nvidia*
    KillNvidia,                 // nvidia aygitini tutan her seyi oldur (lsof)
    KillAmd,                    // TODO: bos
    EnableNvidiaPersistenced,
    DisableNvidiaPersistenced,
    EnableNvidiaPowerd,
    DisableNvidiaPowerd,
    LoadVfioDrivers,
    UnloadVfioDrivers,
    DevTreeManaged,             // hotplug yok, sadece unbind/remove
    RescanPci,
    UnbindRemoveGpu,            // unbind + remove (PCI agacindan cikar)
    UnbindGpu,                  // sadece unbind
    HotplugUnplug,              // /sys/bus/pci/slots/<n>/power ← "0"
    HotplugPlug,                // ... ← "1"
    AsusDgpuDisable,            // dgpu_disable ← 1
    AsusDgpuEnable,             // dgpu_disable ← 0
    AsusEgpuDisable,
    AsusEgpuEnable,
    AsusMuxIgpu,                // gpu_mux_mode ← 1
    AsusMuxDgpu,                // gpu_mux_mode ← 0
    WriteModprobeConf,          // /etc/modprobe.d/supergfxd.conf yaz
    CheckVulkanIcd,             // nvidia_icd.json ↔ nvidia_icd.json_inactive
    NotNvidia,
    None,
}
```

`perform()` dispatch'i (ham):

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

### 5.4 Bu makine icin gecerli eylem zincirleri (`hotplug_type: "Asus"`)

`/etc/supergfxd.conf` (su an):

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

`hotplug_type: Asus` iki eylemi belirliyor:

```rust
let hotplug_rm_type = match config.hotplug_type {
    HotplugType::Std  => Self::HotplugUnplug,     // /sys/bus/pci/slots/*/power
    HotplugType::Asus => Self::AsusDgpuDisable,   // dgpu_disable = 1   ← BIZ
    HotplugType::None => Self::DevTreeManaged,
};
let hotplug_add_type = match config.hotplug_type {
    HotplugType::Std  => Self::HotplugPlug,
    HotplugType::Asus => Self::AsusDgpuEnable,    // dgpu_disable = 0   ← BIZ
    HotplugType::None => Self::DevTreeManaged,
};
```

**Hybrid → Integrated** (bu makinede `supergfxctl -m Integrated`):

```rust
Action::StagedActions(vec![
    wait_logout,                    // WaitLogout   ← OTURUM KAPATMA BURADA
    stop_display,                   // StopDisplayManager (+Inactive olana kadar bekle)
    disable_nvidia_persistenced,
    disable_nvidia_powerd,
    kill_gpu_use,                   // KillNvidia (lsof ile)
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

**Hybrid/Integrated → AsusMuxDgpu** — dikkat, **oturum kapatma YOK**:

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

Ama `UserActionRequired::mode_change_action()` `AsusMuxDgpu` icin daima
`Reboot` donduruyor — yani kullaniciya "yeniden baslat" deniyor, ama surucu
zinciri hicbir on kosul kontrolu yapmiyor.

**Boot'ta (`action_list_for_boot`)** — mod degisimi degil, kaydedilmis modu
uygulama:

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

Boot listesinde **`WaitLogout`/`StopDisplayManager` yok** — o yuzden boot'ta
oturum kapanmiyor.

### 5.5 Alt seviye — tam olarak ne yaziliyor

**`asus_dgpu_set_disabled` (ham):**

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

> "already set to true. Early return" — kullanicinin gunlugunde gordugu satir
> **tam olarak bu**. EC'ye saygi degil, sadece "zaten oyle, yazma".

**PCI islemleri (`src/pci_device.rs`):**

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

`DiscreetGpu::unbind()` / `remove()` cihazlari **ters sirada** dolasiyor
(`.iter().rev()`) — once ses fonksiyonu (`02:00.1`), sonra GPU (`02:00.0`).

**Modul yukleme/kaldirma (`src/lib.rs`)** — `modprobe`/`rmmod` **harici komut**:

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

**6 deneme, 50 ms araliklarla.** `rmmod` bagimlilik sirasi `NVIDIA_DRIVERS`
dizisiyle sabit: `nvidia_drm → nvidia_modeset → nvidia_uvm → nvidia →
nvidia_wmi_ec_backlight`.

**Vulkan ICD (`src/config.rs`) — ham:**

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

**modprobe.d icerigi (ham):**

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

Mod → icerik esleme:

```rust
let content = match mode {
    GfxMode::Hybrid | GfxMode::AsusEgpu | GfxMode::NvidiaNoModeset =>
        BASE + DRM_MODESET_ON + EC_BKLT,
    GfxMode::Vfio => create_vfio_conf(device),
    GfxMode::Integrated =>
        INTEGRATED + DRM_MODESET_ON + EC_BKLT,
    GfxMode::None | GfxMode::AsusMuxDgpu => vec![],   // ← MUX'ta DOSYA BOSALTILIYOR
};
// /etc/modprobe.d/supergfxd.conf truncate + write + sync_all
```

> ⚠️ **`AsusMuxDgpu` modunda `/etc/modprobe.d/supergfxd.conf` BOS yaziliyor.**
> Kullanicinin "MUX'ta ekran karariyor" sorununda bu bir aday: `nvidia-drm
> modeset=1` opsiyonu kalkiyor. Test edilmemis — **CIKARIM**.

**Oturum bekleme (`wait_logout`) — ham:**

```rust
async fn wait_logout(loop_exit: Arc<AtomicBool>) -> Result<(), GfxError> {
    const SLEEP_PERIOD: Duration = Duration::from_millis(100);
    let logout_timeout_s = 30;                       // ← SABIT KODLANMIS 30 sn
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

> ⚠️ **`logout_timeout_s = 30` fonksiyon icinde sabit.** `/etc/supergfxd.conf`'taki
> `"logout_timeout_s": 180` **bu kod yolunda kullanilmiyor.** Config alani okunuyor
> (`GfxConfig`) ama `wait_logout` kendi degerini kullaniyor. Gercek zaman asimi
> 30 saniye. (Ayrica yorumda "exit if 3 minutes pass" yaziyor — yorum da yanlis.)

`graphical_user_sessions_exist` kriteri: `SessionClass::User` **ve**
`SessionType::{X11, Wayland, MIR}` **ve** `SessionState::{Online, Active}`.
`Closing` sayilmiyor.

**`rescan_pci` (akilli yeniden tarama):**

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

### 5.6 `asus_boot_safety_check` — BIOS iki yonde de kazaniyor (ham)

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
                return Ok(GfxMode::AsusMuxDgpu);        // ← BIOS DAYATIYOR
            }
            AsusGpuMuxMode::Optimus => {
                if mode == GfxMode::AsusMuxDgpu {
                    warn!("... MUX is in Optimus mode but mode is set to AsusMuxDgpu. Switching to Hybrid");
                    return Ok(GfxMode::Hybrid);         // ← BIOS DAYATIYOR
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

MUX enum cevrimi (dikkat — **ters mantik**):

```rust
impl From<i8> for AsusGpuMuxMode {
    fn from(v: i8) -> Self {
        if v != 0 { return Self::Optimus; }   // 1 = Optimus
        Self::Discreet                        // 0 = Discreet (dGPU)
    }
}
```

Kullanicinin `05-gpu-modlari.md`'sindeki "hotplug_type: Asus olmadan supergfxd
`dgpu_disable=1` gorunce karti zorla aciyordu" tespiti **kaynakta birebir
dogrulandi** — yukaridaki `!asus_use_dgpu_disable && dgpu_disabled` dali.

### 5.7 D-Bus arayuzu (canli, bu makine)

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

> **Property degil, METHOD.** asusd property kullaniyor, supergfxd method. Iki
> daemon icin ayri istemci kodu gerekir.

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

`SetMode(u) → u` doner: `UserActionRequired`
(`Logout=0, Reboot=1, SwitchToIntegrated=2, AsusEgpuDisable=3, Nothing=4`).

`UserActionRequired::mode_change_action()` tam tablosu (bu makine icin gecerli
satirlar kalin):

| →↓ mevcut | Hybrid | Integrated | NvidiaNoModeset | Vfio | AsusEgpu | AsusMuxDgpu |
|---|---|---|---|---|---|---|
| **Hybrid** | Nothing | **Logout** | Nothing | SwitchToIntegrated | Logout | **Reboot** |
| **Integrated** | **Logout** | Nothing | Nothing | Nothing | Logout | **Reboot** |
| NvidiaNoModeset | Nothing | Nothing | Nothing | Nothing | Logout | Reboot |
| Vfio | Logout | Nothing | Nothing | Nothing | Logout | Reboot |
| AsusEgpu | Logout | Logout | Logout | SwitchToIntegrated | Nothing | Reboot |
| AsusMuxDgpu | Reboot | Reboot | Reboot | Reboot | Reboot | Nothing |

`config.always_reboot = true` ise her sey `Reboot`'a dusuyor ve
`wait_logout`/`stop_display` eylemleri listeye **hic girmiyor**:

```rust
if !config.no_logind & !config.always_reboot {
    wait_logout   = Self::WaitLogout;
    stop_display  = Self::StopDisplayManager;
    start_display = Self::StartDisplayManager;
};
```

> 💡 **Uygulanabilir ipucu:** `/etc/supergfxd.conf`'ta `"always_reboot": true`
> yaparsan supergfxd oturumunu kapatmaz — modu yazar, "reboot gerekli" der ve
> sen isini bitirince yeniden baslatirsin. Kullanicinin "Integrated'a gecmek
> oturumu kapatiyor" sikayetinin **config'le cozulur** kismi. (Bu makinede
> denenmedi — **CIKARIM**, ama kod yolu net.)

### 5.8 asusd'nin YENI modeli — kapanista uygula (6.3.9+)

`asusd/src/asus_armoury.rs`:

```rust
FirmwareAttributeType::Gpu => {
    debug!("Queueing GPU attribute {name} = {value} for delayed apply");
    self.queued_gpu.lock().await.insert(self.name(), value);
    return Ok(());        // ← SYSFS'E YAZILMIYOR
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

`asus-shutdown/src/main.rs` basligi:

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

Akis: `logind`'den **shutdown inhibitor** al → `PrepareForShutdown` sinyalini
bekle → dGPU bosalana kadar bekle (15 sn tavan, 500 ms poll, 2 sn kararli olmali)
→ nvidia servislerini durdur, modulleri kontrol et → `ApplyQueuedGpuValue()`
cagir → inhibitor birak.

**Iki mimarinin karsilastirmasi:**

| | supergfxd 5.2.7 | asusd 6.3.9+ |
|---|---|---|
| Ne zaman uygulanir | Aninda (oturum kapatilarak) | **Kapanista** |
| Oturum | `WaitLogout` + `StopDisplayManager` | **Dokunmuyor** |
| Modul yonetimi | `rmmod`/`modprobe` (6 deneme) | Kapanista zaten bosaliyor |
| PCI | `unbind` + `remove` + `rescan` | Yok |
| Vulkan ICD | `nvidia_icd.json` ↔ `_inactive` | Yok |
| modprobe.d | Yaziyor | Yazmiyor |
| Etki | Ayni oturumda | **Sonraki boot** |
| Risk | Yuksek (D3cold kilitlenmeleri, DM restart) | Dusuk |
| Sonuc bilinirligi | Aninda gorunur | Boot'a kadar belirsiz |

### 5.9 ⚠️ Bu makinede IKISI DE kurulu — catisma riski

`asusd` 6.3.10 GPU denetimini icinde tasiyor (`ctrl_gpu.rs`, `asus_armoury`
kuyrugu, `asus-shutdown`), ayrica `supergfxd` de calisiyor. Ikisi de ayni iki
sysfs attribute'una bakiyor.

Gozlenen catisma senaryolari (kaynak analizinden, hepsi **CIKARIM** — canli
tetiklenmedi):

1. GUI'den `asus_armoury/dgpu_disable.CurrentValue = 1` yazarsan asusd kuyruğa
   alir. Kapanista `asus-shutdown` yazar. Sonraki boot'ta supergfxd
   `asus_boot_safety_check` ile `dgpu_disable=1` gorup config'i `Integrated`'e
   **zorlar** (`dgpu_disabled && mode != Integrated` dali). Yani asusd'nin
   kuyruklanmis degeri supergfxd'nin config'ini degistirir.
2. Tersi: `supergfxctl -m Hybrid` supergfxd'yi `dgpu_disable=0` yaptirir,
   asusd'nin `current_value` inotify izleyicisi `CurrentValueChanged` yayar.
   Zararsiz ama GUI'de "beklenmedik" degisim gorunur.
3. asusd `asus-nb-wmi` yolunu kullanmiyor, supergfxd sadece onu kullaniyor.
   Ayni WMI devstate'e baktiklari icin bugun ayni sonucu veriyorlar. Kernel
   deprecated attr'lari kaldirdiginda **supergfxd korlesir, asusd calismaya
   devam eder**.

`asusctl` upstream'i supergfxctl'i **optdepends'ten cikardi** (issue #206,
kapali). Arch/AUR'da `asusctl` 6.3.8-1, `supergfxctl` 5.2.7-2 hala ayri paketler;
CachyOS deposunda `asusctl 6.3.10-1`, `supergfxctl 5.2.7-2`.

Ilgili acik sikayet — issue #129 (2026-06-20):
> "Control over [Integrated, Hybrid] lost in rog-control-center" — acilir menu
> sik sik gri; mod degistirme "%20 ihtimalle" calisiyor; tray ikonu renk
> gostermiyor. Kullanici `supergfxctl`'e geri donmus ("%90 calisiyor").
> 6.3.8'de duzgunmus, sonraki gelistirme surumlerinde bozulmus. **Acik.**

### 5.10 Kaynaklar (bolum 5)

- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/actions.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/special_asus.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/pci_device.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/config.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/lib.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/controller.rs
- https://gitlab.com/asus-linux/supergfxctl/-/raw/main/src/zbus_iface.rs
- https://gitlab.com/api/v4/projects/asus-linux%2Fsupergfxctl/repository/commits (son commit 2025-11-08)
- https://raw.githubusercontent.com/flukejones/asusctl/main/asus-shutdown/src/main.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-platform/src/gpu_pci.rs
- https://github.com/OpenGamingCollective/asusctl/issues/129
- https://github.com/OpenGamingCollective/asusctl/issues/206
- Yerel: `busctl --system introspect org.supergfxctl.Daemon /org/supergfxctl/Gfx`

---

## 6. Fan egrisi kodu — 0-255, kafes, ve gercekte olmayan quantization

### 6.1 Veri yapisi ve sysfs (ham, `rog-profiles/src/fan_curve_set.rs`)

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

Fan → pwm numarasi:

```rust
impl From<FanCurvePU> for char {
    fn from(pu: FanCurvePU) -> char {
        match pu { FanCurvePU::CPU => '1', FanCurvePU::GPU => '2', FanCurvePU::MID => '3' }
    }
}
```

Bu makinede hwmon7 = `asus_custom_fan_curve`, sadece `pwm1_*` ve `pwm2_*` var
(MID fani yok).

Dugum bulma — **isimle**, indeksle degil:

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

> Kullanicinin "dugumu `name` ile bul, indeksi onbellege alma" kurali asusctl'de
> **zaten uygulanmis**. Devral.

### 6.2 Cihaza yazma — sira kritik (ham)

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

**`pwm{n}_enable` semantigi:**

| deger | anlam |
|---|---|
| `1` | ozel egri **etkin** |
| `2` | ozel egri **kapali** (firmware otomatigi) |
| `3` | **fabrika varsayilanlarina sifirla** (`set_active_curve_to_defaults` bunu yaziyor) |

Bu makinede su an `pwm1_enable=2`, `pwm2_enable=2` (kapali).

Profil yazma sirasi (`rog-profiles/src/lib.rs`):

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

> **Kernel davranisi:** bir fan `pwm*_enable=2` yapilirsa **butun** fanlar
> otomatige donuyor. O yuzden once kapalilar, sonra aciklar yazilmali. Senin
> uygulaman bunu aynen yapmali.

Fabrika varsayilanlarini okuma — **profile gecmek zorunda**:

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

### 6.3 ⚠️ Quiet egrisinin bos olmasinin kok sebebi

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

`get_platform_profile_choices()` `/sys/firmware/acpi/platform_profile_choices`'i
okuyor → `balanced performance`. **Quiet dongude hic yok**, dolayisiyla o
profile hic gecilmiyor ve fabrika egrisi hic okunmuyor.

Bu makinedeki `/etc/asusd/fan_curves.ron` (ham) — kanit:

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
        quiet: [],      ← BOS
        custom: [],     ← BOS
    ),
)
```

**Cozum yolu (senin uygulaman icin):** fabrika egrilerini okurken toplu dugumu
degil **surucu dugumunu** (`/sys/class/platform-profile/platform-profile-N`,
`name=asus-wmi`) kullan. Orada `choices=quiet balanced performance`. `quiet`'e
gecip `pwm*_enable=3` yaz, oku, geri don.

### 6.4 ⚠️ CELISKI — "kafes/quantization mantigi" asusctl'de **YOK**

Kullanicinin `OKU-BENI.md`'sinde 4. madde:

> Duty 0-255 saklaniyor, firmware'in birimi yuzde. Yazmadan once
> `floor(yuzde × 255 / 100)` kafesine oturt.

**asusctl'de boyle bir kafes yok.** Sadece CLI'in string ayristiricisinda bir
yuzde→pwm cevrimi var, ve o da **`round`** kullaniyor, `floor` degil:

```rust
if percentages {
    if r > 100 { return Err(ProfileError::ParseFanCurvePercentOver100(r)); }
    p = (p as f32 * 2.55).round() as u8;        // ← ROUND
}
```

Geri cevrim (goruntuleme) ise tam sayi bolmesi:

```rust
(c.pwm[0] as u32) * 100 / 255
```

D-Bus yolunda (`SetFanCurve`) **hicbir cevrim yok** — `[u8;8]` ne verilirse
sysfs'e o yaziliyor.

**asusctl'in kendi birim testi kaybi belgeliyor:**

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

Girdi `1%,2%,3%,4%,31%` → cikti `1%,1%,3%,3%,30%`. **Kullanicinin gozledigi
"egri asagi yuruyor" olayinin upstream'de test edilmis hali bu.** Yorum bile
"rounding errors" diyor.

### 6.5 Firmware'in gercek kafesi — olcumle dogrulandi

Bu makinenin **fabrika** balanced CPU egrisi: `pwm = (2, 12, 28, 45, 56, 86, 112, 130)`

| pwm | `floor(p × 2.55)` esitleyen yuzde | `round(p × 2.55)` sonucu | uyum |
|---|---|---|---|
| 2 | 1% → `floor(2.55)` = 2 ✔ | `round(2.55)` = **3** ✘ | floor |
| 12 | 5% → `floor(12.75)` = 12 ✔ | `round(12.75)` = **13** ✘ | floor |
| 28 | 11% → `floor(28.05)` = 28 ✔ | `round(28.05)` = 28 ✔ | ikisi |
| 45 | 18% → `floor(45.90)` = 45 ✔ | `round(45.90)` = **46** ✘ | floor |
| 56 | 22% → `floor(56.10)` = 56 ✔ | `round(56.10)` = 56 ✔ | ikisi |
| 86 | 34% → `floor(86.70)` = 86 ✔ | `round(86.70)` = **87** ✘ | floor |
| 112 | 44% → `floor(112.20)` = 112 ✔ | 112 ✔ | ikisi |
| 130 | 51% → `floor(130.05)` = 130 ✔ | 130 ✔ | ikisi |

**Sekiz noktanin sekizi de `floor(yuzde × 255 / 100)`.** Kullanicinin olcumu
dogru; **asusctl'in `round()`'u firmware kafesiyle uyusmuyor** (8 noktada 4
sapma).

Performance CPU: `(28, 45, 56, 86, 112, 130, 160, 181)` → 11,18,22,34,44,51,63,71 %
— `floor(63×2.55)=160` ✔, `floor(71×2.55)=181` ✔. Ayni kafes.

> **Sonuc:** senin `floor(yuzde × 255 / 100)` kuralin dogru ve asusctl'den
> **daha iyi**. Kaybi onlemek icin: (a) yuzdeyi degil **ham pwm'i** kanonik
> durum olarak sakla, (b) sadece gosterimde yuzdeye cevir, (c) kullanici
> yuzdeyle girerse `floor` uygula. Asla oku→yuzde→yaz dongusu kurma.

### 6.6 Fan egrisi ↔ PPT bagi (6.3.11'de eklendi)

`asusd/src/ctrl_fancurves.rs`:

```rust
/// Re-apply PPT values after fan curve writes. Fan curve changes reset
/// the EC fan mode, and PPT values must be re-sent afterwards.
async fn reapply_ppt(&self, profile: PlatformProfile) { ... }
```

`set_fan_curve`, `set_fan_curves_enabled`, `set_profile_fan_curve_enabled`
hepsi yazmadan sonra `reapply_ppt()` cagiriyor.

Kernel tarafinda karsiligi `struct power_data { ... bool requires_fan_curve; }`
ve CHANGELOG 6.3.8 "Prevent setting custom TDP without a custom fan curve".

**Ders:** fan egrisi yazmak EC'nin fan modunu sifirliyor ve PPT degerlerini
dusuruyor. Senin uygulaman PPT + fan egrisini **birlikte** ve **bu sirada**
uygulamali: fan egrisi once, PPT sonra.

### 6.7 Ilgili acik hatalar

**#196 — "Fan curves for Quiet profile silently reverted to enabled:false"**
(2026-07-23, acik). Kok neden zinciri (issue metninden):

1. `CurveData::from_str` daima `enabled: false` ile baslatiyor
   (kaynakta dogrulandi: `Ok(Self { fan: FanCurvePU::CPU, pwm, temp, enabled: false })`).
2. Kaydederken tum nesne (enabled dahil) uzerine yaziliyor
   (`save_fan_curve`: `*this_curve = curve;`).
3. `/sys/firmware/acpi/platform_profile` izleyicisi config guncellemesi
   yarim iken tetikleniyor → tutarsiz bellek durumu uygulaniyor.
4. Once devre disi egriler yazilinca kernel **tum** fanlari otomatige
   ceviriyor, sonra sadece etkinlestirilen fan geri geliyor; digerleri kapali kaliyor.
5. Daemon `pwmX_enable` degerini **hic okumuyor** → EC ile bellek arasindaki
   ayrisimi tespit edemiyor.

Onerilen duzeltmeler: (A) enabled bayragini koru, (B) yazma sonrasi son bir
"hepsini enable et" gecisi, (C) `pwmX_enable`'i geri oku.

**#136 — "Fan curves desync from platform profile after boot"** (2026-06-25,
acik): boot'ta balanced egrisi performance profili altinda etkin kaliyor.

**#162 — "GA401QE: Custom fan curves are not reapplied after AC power events
despite remaining enabled"** (2026-07-12, acik).

> **Senin uygulaman icin cikarim:** durumu **cihazdan geri oku**
> (`pwmX_enable` + tum 16 nokta), bellekteki config'e guvenme. Kullanicinin
> "degeri degil ETKIYI dogrula" kurali burada birebir gecerli ve upstream'in
> yapmadigi tam olarak bu.

### 6.8 Kaynaklar (bolum 6)

- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/src/fan_curve_set.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/rog-profiles/src/lib.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_fancurves.rs
- https://raw.githubusercontent.com/flukejones/asusctl/main/asusctl/src/fan_curve_cli.rs
- https://github.com/OpenGamingCollective/asusctl/issues/196
- https://github.com/OpenGamingCollective/asusctl/issues/136
- https://github.com/OpenGamingCollective/asusctl/issues/162
- Yerel: `/etc/asusd/fan_curves.ron`, `/sys/class/hwmon/hwmon7/*`

---

## 7. Aura — `NotSupported`'in kok sebebi ve TAM HID protokolu

### 7.1 ⚠️ `NotSupported` %100 yazilim kapisi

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

Donanima **hicbir sorgu yok.** `support_data` bir RON dosyasindan geliyor.

### 7.2 Destek veritabani — iki dosya, kullanici dosyasi ONCE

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

Eslestirme:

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
        basic_modes: vec![AuraModeNum::Static],      // ← [Static], yani [0]
        basic_zones: vec![],
        advanced_type: AdvancedAuraType::None,
        power_zones: vec![PowerZones::Keyboard],
    }
}
```

`device_name` DMI'dan geliyor, `BOARD_NAME` ortam degiskeniyle **ezilebiliyor**:

```rust
let mut dmi = DMIID::new().unwrap_or_default();
if let Ok(board_name) = env::var("BOARD_NAME") { dmi.board_name = board_name; }
```

### 7.3 ⚠️ Bu makinede kanitlandi: GU606 kaydi yok

```
$ cat /sys/class/dmi/id/board_name
GU606AX

$ grep -c 'GU606' /usr/share/asusd/aura_support.ron
0
$ grep -c 'GU606' <upstream main rog-aura/data/aura_support.ron>   # 1225 satir
0
```

Kernel gunlugunde asusd'nin uyarisi da kurulu ikilide string olarak var:

```
$ strings /usr/bin/asusd | grep ledmodes
... the aura_support.ron file has no entry for this model: ...
... /usr/share/asusd/aura_support.ron ... BOARD_NAME ... /etc/asusd/asusd_user_ledmodes.ron ...
```

→ **`/etc/asusd/asusd_user_ledmodes.ron` yolu kurulu 6.3.10 ikilisinde MEVCUT.**

### 7.4 ⚠️ CELISKI — kullanicinin belgesindeki "ARTIK YOK" tespiti yanlis

`01-donanim-gercekleri.md`:

> `/etc/asusd/aura_19b6.ron` ← eski adi `asusd_user_ledmodes.ron` idi, **ARTIK YOK**

**Bunlar iki farkli dosya, biri digerinin yeni adi degil:**

| dosya | ne | kim yazar |
|---|---|---|
| `/etc/asusd/aura_19b6.ron` | **durum** (state): secili mod, renkler, parlaklik, guc bolgeleri. Adi `aura_<product_id>.ron` sablonundan. `AuraConfig` tipi. | asusd yazar; elle duzenlersen **uzerine yazar** |
| `/etc/asusd/asusd_user_ledmodes.ron` | **yetenek tanimi** (capability). `LedSupportFile` tipi (= `aura_support.ron` ile ayni sema). | asusd sadece **okur**, asla yazmaz |

Kullanici `aura_19b6.ron`'u duzenleyip asusd'nin uzerine yazdigini gorunce
"config elle duzenlenirse asusd ustune yaziyor" sonucuna varmis. Dogru — ama
**yanlis dosyayi** duzenlemis. Yetenek dosyasi bos ve asusd ona dokunmuyor.

### 7.5 Cozum — GU606AX icin kullanici kaydi

En yakin komsu, upstream `aura_support.ron`'daki **GU605C** kaydi (ham):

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

GU603H/GU603V/GU603Z/GU604V/GU605C/GU605M kayitlarinin **hepsi ayni**:
`layout_name: "ga401q"`, `basic_modes: [Static, Breathe, RainbowCycle,
RainbowWave, Pulse]`, `advanced_type: Zoned([SingleZone])`,
`power_zones: [Keyboard]`.

Denenecek dosya (`/etc/asusd/asusd_user_ledmodes.ron`) — **TEST EDILMEDI, oneri**:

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

Sonra `sudo systemctl restart asusd` ve:

```bash
gdbus call --system --dest xyz.ljones.Asusd \
  --object-path /xyz/ljones/aura/19b6_2_4 \
  --method org.freedesktop.DBus.Properties.Get xyz.ljones.Aura SupportedBasicModes
# beklenen: (<[uint32 0, 1, 2, 3, 10]>,)   Static, Breathe, RainbowCycle, RainbowWave, Pulse
```

> `device_name` **`contains()`** ile eslestigi icin `"GU606"` yeterli;
> `GU606AX` icerir. Format dosyanin en disinda `([ ... ])` — `LedSupportFile`
> bir newtype tuple struct (`LedSupportFile(Vec<LedSupportData>)`), RON'da
> `([...])` olarak serilesir.
>
> Not: `basic_modes` **siralanmis** olmali (`a as u8` degerine gore).
> Static=0, Breathe=1, RainbowCycle=2, RainbowWave=3, Pulse=10 → sira dogru.

**Ama yine de en saglami hidraw'a dogrudan yazmak** — asagidaki protokol tam.

### 7.6 Cihaz tipi tespiti (`rog-aura/src/lib.rs`)

```rust
pub enum AuraDeviceType {
    LaptopKeyboard2021 = 0,     // ← bu makine (19b6)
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

D-Bus'ta `DeviceType = 0` gorunmesi bunun teyidi.

### 7.7 HID paketi — yerlesik efektler (`0x5d 0xb3`)

`rog-aura/src/lib.rs`: `pub const AURA_LAPTOP_LED_MSG_LEN: usize = 17;`

`rog-aura/src/builtin_modes.rs` — **ham dokumantasyon + kod**:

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

`rog-aura/src/usb.rs` — **tam dosya**:

```rust
// Only these two packets must be 17 bytes
pub const AURA_LAPTOP_LED_APPLY: [u8; 17] = [
    0x5d, 0xb4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
pub const AURA_LAPTOP_LED_SET: [u8; 17] = [
    0x5d, 0xb5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
```

### 7.8 Enum degerleri (ham)

```rust
pub enum AuraModeNum {
    Static = 0,  Breathe = 1,  RainbowCycle = 2,  RainbowWave = 3,
    Star = 4,    Rain = 5,     Highlight = 6,     Laser = 7,
    Ripple = 8,  /* 9 yok */   Pulse = 10,        Comet = 11,   Flash = 12,
}
```

Isim eslemesi (`Star` → `"Stars"` dikkat):

```
Static "Static" | Breathe "Breathe" | RainbowCycle "RainbowCycle"
RainbowWave "RainbowWave" | Star "Stars" | Rain "Rain" | Highlight "Highlight"
Laser "Laser" | Ripple "Ripple" | Pulse "Pulse" | Comet "Comet" | Flash "Flash"
```

> CHANGELOG 6.0.11: "Strobe" → "RainbowCycle", "Rainbow" → "RainbowWave" olarak
> yeniden adlandirildi. Eski belgelerde eski adlar gecebilir.

```rust
pub enum Speed { Low = 0xe1, Med = 0xeb, High = 0xf5 }
```

⚠️ **Iki farkli Speed kodlamasi var:**

```rust
impl From<Speed> for u8 {                 // ← PAKETTE KULLANILAN
    fn from(s: Speed) -> u8 {
        match s { Speed::Low => 0, Speed::Med => 1, Speed::High => 2 }
    }
}
```

Ama paket uretiminde `msg[7] = aura.speed as u8;` — bu **enum diskriminanti**,
yani `0xe1 / 0xeb / 0xf5`. Birim testi de bunu dogruluyor (`0xeb`, `0xe1`).
`From<Speed> for u8` (0/1/2) yalnizca D-Bus/UI icin. **Karistirma.**

```rust
pub enum Direction { Right = 0, Left = 1, Up = 2, Down = 3 }

pub enum AuraZone {
    None = 0,      // tum klavye / bolgesiz
    Key1 = 1,      // en soldaki
    Key2 = 2,
    Key3 = 3,
    Key4 = 4,      // en sagdaki
    Logo = 5,      // kapak logosu
    BarLeft = 6,   // lightbar sol
    BarRight = 7,  // lightbar sag
}

pub enum LedBrightness { Off = 0, Low = 1, Med = 2, High = 3 }
```

Varsayilan renk: `Colour { r: 166, g: 0, b: 0 }` (0xa6, ASUS kirmizisi) —
bu makinedeki `aura_19b6.ron` da `r: 166` diyor.

### 7.9 Dogrulanmis paket ornekleri (asusctl birim testlerinden, ham)

```rust
// Static, zone=None, colour1 = ff11dd, speed=Med(0xeb), direction=Right(0),
// colour2 = default (a6,00,00)
let check = [
    0x5d, 0xb3, 0x0, 0x0, 0xff, 0x11, 0xdd, 0xeb, 0x0, 0x0, 0xa6, 0x0, 0x0, 0x0, 0x0, 0x0, 0x0,
];
```

Bolge testleri (ilk 9 bayt karsilastiriliyor):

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

### 7.10 ⚠️ 64 BAYT DOLGU — yeni Zephyrus'larda ZORUNLU

`asusd/src/aura_laptop/mod.rs` (ham):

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

**Uc paket, bu sirada, her biri 64 bayta sifir-dolgulu:**

```
1)  5d b3 <zone> <mode> <r1 g1 b1> <speed> <dir> 00 <r2 g2 b2> 00...00   (64 bayt)
2)  5d b5 00 00 ... 00                                                    (64 bayt)  SET
3)  5d b4 00 00 ... 00                                                    (64 bayt)  APPLY
```

> CHANGELOG 6.3.8: "Fix packet size for aura: thanks @sikuthenomad" — dolgu
> duzeltmesi buradan geldi. **Kullanicinin daha once kendi programiyla efektleri
> calistirabilmis olmasi** bu dolguyu (veya 17 baytin o donemde yetmesini)
> destekliyor; GU606AX'te once **64 baytla** dene.

### 7.11 Yazma katmani — `hidraw` dosyaya ham `write()`

`rog-platform/src/hid_raw.rs`:

```rust
pub fn new(id_product: &str) -> Result<Self> {
    // udev: subsystem=hidraw, parent usb/usb_device, idProduct eslesmesi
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

**`ioctl` yok, `hidapi` yok — duz `write()`.** Ilk bayt (`0x5d`) HID Report ID
olarak gidiyor. Bu makinede `/dev/hidraw3`, izin `root:root 0600` → daemon root
olmali veya udev kurali gerekli.

`0b05:19b6` icin birden fazla hidraw dugumu olabilir; asusd `idProduct`
eslesmesinde **ilk bulduguna** yaziyor. CHANGELOG v6.1.17: "a single HID device
is now shared across operations". Ayrica `strings /usr/bin/asusd` icinde
"Skipping duplicate hidraw for USB parent already processed" var — yani birden
fazla dugum varsa ilki secilip digerleri atlaniyor. **Hangi dugumun calistigini
deneyerek bul** (dugum sayisi ve sirasi boot'a gore degisebilir).

### 7.12 Guc bolgeleri paketi (`0x5d 0xbd`)

`asusd/src/aura_laptop/mod.rs`:

```rust
let bytes = config.enabled.to_bytes(config.led_type);
let msg = [ 0x5d, 0xbd, 0x01, bytes[0], bytes[1], bytes[2], bytes[3] ];
hid_raw.write_bytes(&msg)?;
```

Ally icin ayri: `[0x5d, 0xd1, 0x09, 0x01, <byte>, 0x0, 0x0]`.

`rog-aura/src/keyboard/power.rs` — **bit haritasi (ham dokumantasyon)**:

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

Bit hesabi (ham):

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

Bu makinede yalnizca `PowerZones::Keyboard` var (`SupportedPowerZones = [1]`).
Hepsi acikken (`boot=awake=sleep=shutdown=true`):
`(1<<1)|(1<<3)|(1<<5)|(1<<7) = 0xAA` → paket `5d bd 01 aa 00 00 00`.

`PowerZones` enum:

```rust
pub enum PowerZones {
    Logo = 0, Keyboard = 1, Lightbar = 2, Lid = 3,
    RearGlow = 4, KeyboardAndLightbar = 5, Ally = 6, None = 255,
}
```

### 7.13 Per-key / zoned dogrudan adresleme (`0x5d 0xbc`)

`rog-aura/src/keyboard/advanced.rs` (ham):

```rust
/// Set up a series of per-key packets. This includes setting all the
/// required starting bytes per packet, but does not set any colours.
pub fn new_per_key() -> Self {
    let mut set = vec![vec![0u8; 64]; 11];       // ← 11 paket × 64 bayt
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

Yazma akisi (`asusd/src/aura_laptop/mod.rs::write_effect_block`):

```rust
let pkt_type = effect[0][1];
const PER_KEY_TYPE: u8 = 0xbc;
if pkt_type != PER_KEY_TYPE {
    config.per_key_mode_active = false;
    hid_raw.write_bytes(&effect[0])?;
    hid_raw.write_bytes(&AURA_LAPTOP_LED_SET)?;
    // hid_raw.write_bytes(&LED_APPLY)?;         ← APPLY yorumlanmis
} else {
    if !config.per_key_mode_active {
        let init = LedUsbPackets::get_init_msg();
        hid_raw.write_bytes(&init)?;
        config.per_key_mode_active = true;
    }
    for row in effect.iter() { hid_raw.write_bytes(row)?; }
}
```

> **Onemli:** yerlesik moddan (`0xb3`) ozel moda (`0xbc`) her gecişte
> `get_init_msg()` (`5d bc 00...`) bir kez gonderilmeli.

`AdvancedAuraType`:

```rust
pub enum AdvancedAuraType {
    None,                   // efekt tum klavyeye basic-static ile uygulanir
    Zoned(Vec<LedCode>),
    PerKey,
}
```

GU605C ailesi `Zoned([SingleZone])` — yani per-key degil, **tek bolge**.
GU606AX icin de muhtemelen ayni (**CIKARIM**).

`LedCode` isimleri (kurulu ikiliden, tam liste):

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

Layout adlari (kurulu ikiliden): `GA401I GA401Q GA402R GA402X GA402N GU604V
G635L G835L Arion` ve `GA403_2024 GA403_2025 GA605_2024 GA605_2025 GU605_2024
GU605_2025 G614_2025`.

> `GU605_2025` diye bir layout var — GU606AX (2026) icin **ilk denenecek** bu.

### 7.14 Parlaklik — hidraw degil, sysfs

```rust
pub async fn set_brightness(&self, value: u8) -> Result<(), RogError> {
    if let Some(backlight) = &self.backlight {
        backlight.lock().await.set_brightness(value)?;
        return Ok(());
    }
    Err(RogError::MissingFunction("No LED backlight control available".to_string()))
}
```

`rog-platform/src/keyboard_led.rs` → `asus::kbd_backlight` LED sinifi
(`/sys/class/leds/asus::kbd_backlight/brightness`, 0-3).

### 7.15 Kaynaklar (bolum 7)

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
- Yerel: `/usr/share/asusd/aura_support.ron`, `strings /usr/bin/asusd`, `/etc/asusd/aura_19b6.ron`

---

## 8. EPP zincirlemesi (`PlatformProfileLinkedEpp`) ve profil hatalari

### 8.1 Kod — nerede ve nasil

`asusd/src/ctrl_platform.rs` (6.3.10 ve main, ayni):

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
        PlatformProfile::LowPower    => self.config.lock().await.profile_quiet_epp,   // ← Quiet ile ayni
        PlatformProfile::Custom      => self.config.lock().await.profile_custom_epp,
    }
}
```

**Sira iki ayri kod yolunda farkli:**

| kod yolu | sira |
|---|---|
| `update_policy_ac_or_bat()` (AC/pil gecisi) | **PROFIL once, EPP sonra** — `debug!("Setting {throttle:?} before EPP")` sonra `set_platform_profile()` sonra `check_and_set_epp()` |
| `set_platform_profile()` (D-Bus property) | **EPP once, profil sonra** |
| `next_platform_profile()` (Fn tusu) | **EPP once, profil sonra** |

Kullanicinin gunlukte gordugu `Setting Quiet before EPP` → `ThrottlePolicy setting EPP`
**AC/pil gecisi yolu**. Profil yazma patlarsa (`quiet` toplu dugumde yok →
`ENOTSUP`) fonksiyon **erken donuyor** ve EPP satiri hic gelmiyor. Kaynakta
dogrulandi (6.3.10 satir 362-368):

```rust
debug!("Setting {throttle:?} before EPP");
if let Err(err) = self.platform.set_platform_profile(throttle.into()) {
    ...
}
self.check_and_set_epp(epp, change_epp);
```

### 8.2 `main`'de eklenen normalizasyon (6.3.11)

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

⚠️ **Bu makinede bu duzeltme ISE YARAMAZ.** Toplu dugumun choices'i
`[Balanced, Performance]` — ne `Quiet` ne `LowPower` var. Fallback kosulu
(`choices.contains(&LowPower)`) saglanmiyor. `asusd.ron`'da
`platform_profile_on_battery: Quiet` yazili ve **hic uygulanamiyor**.

PR #133 ("Fix: bidirectional Quiet<->LowPower fallback in platform_profile
setters", 2026-06-22, **acik**) bunu genisletmeye calisiyor — ama yine choices
listesine bagli.

### 8.3 ⚠️ ppd catismasi — upstream'de acik ve **uyari bile yok**

**Issue #205** (2026-07-26, acik):

> "asusd: no warning when power-profiles-daemon is running — PPD contention
> silently resets EPP to amd_pstate default (was: profile_balanced_epp ignored)"

Icerik: asusd Balanced'a gecerken `profile_balanced_epp` yerine
`balance_performance` yaziyor. Gunlukte "Setting BalancePower" diyor, sysfs'e
`balance_performance` gidiyor — **niyet ile sonuc ayrisiyor**. Bildirenin gecici
cozumu:

> "Restart asusd while the profile already matches the configured one, so no
> transition is required."

**PR #217** ("feat(asusd): add PPD conflict detection warning", 2026-07-27,
acik) sadece **uyari** ekliyor, catismayi cozmuyor.

Kullanicinin `01-donanim-gercekleri.md`'sindeki tablo bunun **ayni olayin
Intel tarafi**:

| durum | `epp` sonucu |
|---|---|
| asusd durdurulmus | `power` ✔ |
| asusd calisiyor, `platform_profile_linked_epp: true` | `performance` ✘ eziliyor |
| asusd calisiyor, `platform_profile_linked_epp: false` | `power` ✔ tutuyor |

Yerel `asusd.ron` su an dogru ayarlanmis:

```ron
platform_profile_linked_epp: false,
change_platform_profile_on_battery: false,
change_platform_profile_on_ac: false,
```

D-Bus teyidi: `PlatformProfileLinkedEpp = false`.

> **Bu ayar upstream'de varsayilan DEGIL** (varsayilan `true`). Yeni kurulumda
> veya config sifirlanirsa geri gelir. Kullanicinin "2026-07-31 yedeginde
> `linked_epp: true`ydu" gozlemi bunu dogruluyor.

### 8.4 Bilinen hatalar — ozet tablo

| # | Sorun | Upstream issue | Durum | Bu makinede | Workaround |
|---|---|---|---|---|---|
| a | **quiet profili ACPI toplu dugumunde yok** | Dogrudan issue yok; #133 ve `select_power_profile_for_source` normalizasyonu ilgili | Cozulmedi (asusd hala `/sys/firmware/acpi`'ye sabit bagli) | ✔ Gecerli. Toplu dugum `custom`, choices `[balanced, performance]`. Ikinci saglayici: **SoC Power Slider** | Surucu dugumune yaz: `/sys/class/platform-profile/*/profile` (name=`asus-wmi`). asusd bunu **hic** yapmiyor. |
| b | **PlatformProfileLinkedEpp EPP'yi geri aliyor** | #205 (acik), PR #217 (acik, sadece uyari) | Cozulmedi | ✔ Gecerli. `linked_epp: false` ile susturulmus | `platform_profile_linked_epp: false` + EPP'yi kendin yaz. AC/pil yolunda profil yazma patlarsa EPP hic uygulanmiyor. |
| c | **Aura efektleri NotSupported / SupportedBasicModes=[0]** | Model ekleme issue'lari (#169, #130, #92 vb.); GU606 icin **yok** | Model bazinda cozuluyor | ✔ Gecerli. `aura_support.ron`'da GU606 yok → varsayilan `[Static]` | (1) `/etc/asusd/asusd_user_ledmodes.ron` olustur (bolum 7.5), (2) **veya** hidraw'a dogrudan yaz (bolum 7.7-7.13) |
| d | **asus_armoury attribute'lari ENODEV** | Kernel tarafi: DMI tablo eksigi. asusd tarafi: #149/#150, #132 | Kernel: model ekleme gerekli. asusd: acik | ✔ Gecerli. `No matching power limits found for this system`. `ppt_enabled` de yok | Kernel `asus-armoury.h`'ye GU606AX kaydi ekle (GU605CX sablonu). asusd tarafinda ayrica `Tuning.enabled` kapisi var. |
| e | Bir attribute reddedilirse hepsi dusuyor (`break`) | #132 | Acik, 6.3.8+ | Muhtemel (alti attribute ENODEV) | Kendi kodunda `continue` kullan |
| f | PPT yazmalari `ppt_enabled` yoksa sessizce dusuyor | #149 / PR #150 | Acik | ✔ `ppt_enabled` yok | — |
| g | Quiet fan egrileri `enabled:false`'a donuyor | #196 | Acik | Kismen (quiet egrisi hic yok) | `pwmX_enable`'i geri oku |
| h | Fan egrileri boot'ta profille senkron degil | #136 | Acik | Olculmedi | — |
| i | Fan egrileri AC olayindan sonra yeniden uygulanmiyor | #162 | Acik | Olculmedi | AC/DC sinyalinde egriyi yeniden yaz |
| j | rog-control-center GPU denetimi kayboldu | #129 | Acik | Ilgili (iki daemon) | supergfxctl'i dogrudan kullan |
| k | asusd-user Aura D-Bus yol uyusmazligi ile cokuyor | #232 | Acik | Bu makinede asusd-user kullanilmiyor | — |
| l | asusd logind'i asiri yukluyor | #235; PR #242 (logind polling → signal) | Acik | Olculmedi | logind'i **sinyalle** dinle, poll etme |

### 8.5 Kaynaklar (bolum 8)

- https://raw.githubusercontent.com/flukejones/asusctl/main/asusd/src/ctrl_platform.rs
- https://raw.githubusercontent.com/flukejones/asusctl/6.3.10/asusd/src/ctrl_platform.rs
- https://github.com/OpenGamingCollective/asusctl/issues/205
- https://github.com/OpenGamingCollective/asusctl/pull/217
- https://github.com/OpenGamingCollective/asusctl/pull/133
- https://github.com/OpenGamingCollective/asusctl/issues/232
- https://github.com/OpenGamingCollective/asusctl/issues/235
- https://github.com/OpenGamingCollective/asusctl/pull/242
- Yerel: `/etc/asusd/asusd.ron`

---

## 9. Depo / paketleme durumu

### 9.1 Migrasyon

GitLab `README.md` (ham alinti):

> # OGC Migration
>
> This project has been migrated to the [OGC](https://github.com/opengamingcollective)
> on [GitHub](https://github.com/opengamingcollective/asusctl) and future
> development will happen there.

GitLab son commit'ler:

```
2026-06-02  321b1114  Chore: note about project migration
2026-06-02  47bf9b13  Release: 6.3.8
2026-06-02  4f9ed4c1  Chore: update aura_support.ron
```

GitHub son commit'ler:

```
2026-07-31  e36a23f1  fix(rog-control-center): resolve legacy types and broken imports in mocking module
2026-07-31  5698334c  refactor: Remove rust-cache from release.yml and .spec check from cargo-husky
2026-07-29  4d8a45b3  Release: 6.3.11
```

**`asus-linux.org` hala GitLab'i gosteriyor ve migrasyondan bahsetmiyor.**
Telif notu "© 2020-2026 asus-linux.org". Site guncel degil — kaynak olarak
kullanma.

Aynalar: `github.com/flukejones/asusctl` (Luke Jones'un kisisel aynasi, `main`
ayni icerik), `github.com/OpenGamingCollective/asusctl` (kanonik),
`github.com/OpenGamingCollective/asusctl-personal`, cesitli forklar
(NeroReflex, MattJones0, eagleusb, atopx — hepsi eski).

### 9.2 Etiketler (GitHub)

```
6.3.11  6.3.10  6.3.9  6.3.8  6.3.7  6.3.6  6.3.5  6.3.4  6.3.3  6.3.2  6.3.1
6.3.0   6.2.0   6.1.22 6.1.21 6.1.20 6.1.18 6.1.17 6.1.16 6.1.15 6.1.14 6.1.13
6.1.12  6.1.11  6.1.10 6.1.9  6.1.8  6.1.7  ...   (v1.0.0 / v1.0.1 alakasiz)
```

### 9.3 Paketler

| paket | AUR | CachyOS | kurulu |
|---|---|---|---|
| `asusctl` | 6.3.8-1, **out-of-date isaretli (2026-07-19)**, son degisiklik 2026-06-06, `URL: https://asus-linux.org` | **6.3.10-1** | **6.3.10-1** (cachyos) |
| `rog-control-center` | 6.3.8-1, out-of-date | 6.3.10-1 | — |
| `supergfxctl` | 5.2.7-2, out-of-date **degil**, son degisiklik **2025-06-18**, `URL: https://gitlab.com/asus-linux/supergfxctl` | 5.2.7-2 | **5.2.7-2** (cachyos) |

Arch resmi depolarinda **hicbiri yok** (`archlinux.org/packages` sorgusu bos).

> AUR paketleri hala `asus-linux.org`'u URL gosteriyor ve GitLab'dan cekiyor
> olabilir. CachyOS 6.3.10'a guncellemis. Ikisi de 6.3.11'in gerisinde.

### 9.4 Katki politikasi (senin icin ilgili)

README:

> - X11 explicitly unsupported
> - Arch Linux is the "main supported OS"
> - "The project welcomes AI-generated contributions provided they receive human
>   review and testing before merging"

Yani GU606AX icin `aura_support.ron` kaydi ve kernel `asus-armoury.h` kaydi
gondermek makul karsilanir.

### 9.5 Kaynaklar (bolum 9)

- https://gitlab.com/asus-linux/asusctl/-/raw/main/README.md  (OGC Migration notu)
- https://gitlab.com/api/v4/projects/asus-linux%2Fasusctl/repository/commits
- https://api.github.com/repositories/359649764/commits  (asusctl, 2026-07-31)
- https://api.github.com/repositories/359649764/tags
- https://aur.archlinux.org/rpc/v5/info?arg[]=asusctl&arg[]=supergfxctl&arg[]=rog-control-center
- https://archlinux.org/packages/search/json/?q=asusctl  (bos)
- https://asus-linux.org/  (guncel degil)
- Yerel: `pacman -Si asusctl`, `pacman -Q asusctl supergfxctl`

---

## 10. Senin uygulaman icin somut cikarimlar

### 10.1 Mimari

1. **`rog-platform`'un yerini kendi kodun almali, ama tasarimini kopyala.**
   Ozellikle: `find_fan_curve_node()` (isimle bulma), `HidRaw::new()` (udev +
   idProduct), `first_existing()` (firmware-attributes → asus-nb-wmi fallback).
   crates.io'dan alamayacaksin (bolum 1.3); MPL dosyalarini `src/vendor/`'a koy
   veya protokolu bu belgeden okuyup kendin yaz.

2. **`pp_path` sabitleme — asusctl'in en buyuk tasarim hatasi.**
   `/sys/class/platform-profile/*/name` icinde `asus-wmi` ara. Toplu dugumu
   sadece **gozlem** icin oku ("ppd ne yapiyor"). Bu tek degisiklik `quiet`
   profilini, `quiet` fan egrisini ve `profile_quiet_epp`'yi ayni anda acar.

3. **Iki saglayici gercegini modelle.** Bu makinede `asus-wmi` **ve**
   `SoC Power Slider` var. Uygulaman ikisini de gostermeli ve toplu dugumun
   `custom` demesinin "ayrisik" anlamina geldigini bilmeli. G-Helper'da bu
   kavram yok — Linux'a ozgu.

4. **GPU modu icin ucuncu bir yol sec.** supergfxd'nin `WaitLogout +
   StopDisplayManager` modeli agresif, asusd'nin "kapanista uygula" modeli
   gecikmeli. Onerilebilir: kullaniciya secim sun —
   *(a)* `always_reboot: true` ile supergfxd'yi oturum kapatmadan kullan
   (bolum 5.7 ipucu), *(b)* dgpu_disable'a dogrudan yazip
   `rescan`/`unbind+remove`'u kendin yap. Ikisi de **olculmeli**.

5. **Fan egrisi + PPT birlikte uygulanmali, bu sirada.** Fan egrisi yazmak EC
   fan modunu sifirliyor ve PPT'yi dusuruyor (`reapply_ppt`).

6. **logind'i sinyalle dinle, poll etme.** PR #242 upstream'de tam bunu
   duzeltiyor (#235 "asusd seems to be overloading logind").

7. **Her attribute bagimsiz kaydedilmeli** (`continue`, `break` degil) — bu
   makinede alti attribute ENODEV donuyor.

### 10.2 Faz plani etkileri

| faz | degisiklik |
|---|---|
| **Faz 1 (okuma/telemetri)** | Degismedi — asusd zaten sifir telemetri veriyor. hwmon + RAPL + `nvml-wrapper` (asusctl da onu kullaniyor: `nvml-wrapper = "^0.12.1"`, `get_gpu_temp()`/`get_gpu_usage_pct()`). |
| **Faz 2 (profil)** | **Buyuk kazanim erken geliyor.** Surucu dugumune yazarak `quiet`'i acmak asusd'nin yapamadigi bir sey. Bu tek basina uygulamayi hakli cikarir. |
| **Faz 3 (fan egrisi)** | `quiet` fabrika egrisini surucu dugumune gecerek oku (asusd'nin okumadigini). `floor` kafesi + ham pwm kanonik durum. `pwmX_enable` geri okuma. |
| **Faz 4 (Aura)** | **Once ucuz denemeyi yap:** `asusd_user_ledmodes.ron` (5 dakika). Ise yararsa hidraw'i erteleyebilirsin. Yaramazsa protokol bolum 7'de hazir. |
| **Faz 5 (PPT)** | **Faz sirasindan cikar veya sona at.** Kernel yamasi gerekiyor. Alternatif: Intel RAPL (`intel-rapl` powercap) — asusctl'de yok, senin farkin olur. |
| **Faz N (GPU)** | supergfxd devralma **beklenenden daha degerli**: upstream bakimsiz (2025-11) ve deprecated sysfs yoluna bagli. Ama acele etme — mevcut kurulum calisiyor. |

### 10.3 Hemen yapilabilecek uc olcum

```bash
# 1) Aura yetenegini ac (5 dakika, geri alinabilir)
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

# 2) Surucu dugumune quiet yaz (asusd'nin yapamadigi)
sudo systemctl stop asusd power-profiles-daemon
for d in /sys/class/platform-profile/platform-profile-*; do
  [ "$(cat $d/name)" = "asus-wmi" ] && echo quiet | sudo tee $d/profile
done
cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy   # 2 bekleniyor

# 3) supergfxd'yi oturum kapatmadan calistir (test)
sudo sed -i 's/"always_reboot": false/"always_reboot": true/' /etc/supergfxd.conf
sudo systemctl restart supergfxd
supergfxctl -m Integrated     # "Reboot" donmeli, oturum kapanmamali
supergfxctl -P                # bekleyen eylem
```

---

## 11. Acik sorular / olculmemis

1. **`fan_curve_get_factory_default (0x00110032) failed: -19`** hangi profil
   icin patliyor? Balanced ve Performance okundu, Quiet okunmadi (ama sebebi
   choices). Bu -19 ucuncu bir sey mi? **Olculmedi.**
2. `asusd_user_ledmodes.ron` ile efektler gercekten calisiyor mu? `layout_name`
   `ga401q` mi `GU605_2025` mi? **Denenmedi.**
3. GU606AX icin dogru PPT min/max degerleri ne? GU605CX'in
   (45-85 / 56-110 AC) Panther Lake'e uyup uymadigi bilinmiyor. Intel PL1/PL2
   RAPL'den okunabilir — karsilastirma yapilmali.
4. `always_reboot: true` supergfxd'de gercekten oturum kapatmayi engelliyor mu?
   **Denenmedi.**
5. `AsusMuxDgpu` modunda `/etc/modprobe.d/supergfxd.conf`'un **bosaltilmasi**
   MUX kararmasinin sebebi mi? (`nvidia-drm modeset=1` kaybolur.) **Test
   edilmedi — guclu bir aday.**
6. asusd'nin kuyruklanmis GPU degeri ile supergfxd'nin boot kontrolu gercekte
   catisiyor mu? **Tetiklenmedi.**
7. 64 bayt dolgu GU606AX'in ITE 8910'unda gerekli mi, yoksa 17 bayt da mi
   gecer? **Olculmedi.**
8. `0b05:19b6` icin kac hidraw dugumu var ve hangisi yaziyi kabul ediyor?
   Kullanicinin notunda `/dev/hidraw3` yaziyor ama numaralandirma boot'a gore
   degisebilir; `idProduct` ile bulmak gerek. **Kalicilik olculmedi.**

