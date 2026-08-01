# GU606AX kontrol uygulaması — strateji, revizyon 2

**Makine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME/Wayland · fish
**Ölçüm tabanı:** `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` (donanım ölçümleri)
**Araştırma tabanı:** `~/Projeler/gu606ax/arastirma/01..09` (~31 000 satır, 2026-07-31)

Revizyon tarihi: **2026-07-31, gece.** Bu belge `00-STRATEJI.md`'nin yerini almak
üzere yazıldı; yapısı korundu, içeriği dokuz araştırma dosyası ve bu gece alınan
canlı ölçümlerle düzeltildi.

> **Öncelik kuralı (değişmedi):** ölçüm > kaynak kodu > belge > tahmin.
> Bu belgedeki her `[ÖLÇÜM]` etiketi 2026-07-31 22:45–23:05 arasında bu makinede
> alınmıştır. `CIKARIM` etiketi doğrulanmamış çıkarım demektir.

## Bağımsız doğrulama — 2026-07-31 23:20

Belgeyi yürürlüğe almadan önce, araştırma ajanlarının en pahalı yedi iddiası
ana oturumda **yeniden ölçüldü**. Yedisi de tuttu:

| iddia | doğrulama |
|---|---|
| debugfs raw WMI arayüzü derlenmiş | `asus-wmi.ko.zst` içinde `asus_wmi_debugfs_io_ops`, `asus_wmi_debugfs_open`, `debugfs_create_dir`, `dev_id`, `ctrl_param`, `DEVS`, `dsts`, `DEVS(%#x, %#x) = %#x` — hepsi var. debugfs mount edilmiş, dizin `drwx------ root` |
| özel fan eğrisi devrede değil | `asus_custom_fan_curve`: `pwm1_enable = pwm2_enable = 2` |
| makine 60 W USB-C'de turboda | `ACAD type=Mains online=1`, gerçek kaynak `ucsi-source-psy-USBC000:001` = 20 V × 3 A; `ttp=1`, `epp=performance` |
| Aura sınırı veri dosyası sınırı | `asusd` ikilisinde `/etc/asusd/asusd_user_ledmodes.ron` + `BOARD_NAME` + `"the aura_support.ron file has no entry for this model"` dizeleri var; `/etc/asusd/` içinde dosya yok; `aura_support.ron`'da GU603/GU604/**GU605** var, GU606 **yok** |
| ölçüm altyapısı yok | `turbostat`/`stress-ng`/`perf`/`evtest`/`wev` kurulu değil; `energy_uj` mod 400; `perf_event_paranoid = 2` |
| `ppt_*` çelişkisi | **İki ayrı yol, ikisi de doğru:** `/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl` **var**, mod 644, değer 5 · `/sys/class/firmware-attributes/asus-armoury/attributes/ppt_pl1_spl/current_value` → **ENODEV**. Eski belgelerin "ENODEV" ölçümü yalnız armoury yolu içindi |
| Aura D-Bus yolu | `busctl tree` → `/xyz/ljones/aura/19b6_2_4` (eski belgelerdeki `/xyz/ljones/asusd/aura/19b6` yok) |

**Ve Quiet'in kaybolmasının sebebi artık isimli:** toplu ACPI düğümü iki
sağlayıcının kesişimi ve ikinci sağlayıcı Panther Lake'in kendisi —

```
platform-profile-0 -> asus-wmi           [quiet balanced performance]
platform-profile-1 -> SoC Power Slider   [low-power balanced performance]
kesişim = /sys/firmware/acpi/platform_profile   [balanced performance]
```

`quiet` ile `low-power` aynı şeyin iki adı ama kernel onları eşleştirmiyor.
Faz 8c'deki `hidden_choices` yaması tam bu boşluğu kapatmak için var.

Ayrıca doğrulandı: GNOME özel kısayolları `@as []` (ROG tuşu boşta),
`TCC Offset` cur=3/max=127, `intel-rapl-mmio:0` mevcut,
`intel_uncore_frequency/package_00_die_00` mevcut.

## Faz -1 sonuçları — gelenler

Ham çıktı: `arastirma/20-faz-eksi-1-olcumler.md`. Aşağıdakiler belgenin geri
kalanını **geçersiz kılan** kısımdır.

### -1.1 · debugfs ham WMI · **EVET** `[ÖLÇÜM 2026-07-31 23:37]`

`/sys/kernel/debug/asus-nb-wmi/` var: `call ctrl_param dev_id devs dsts method_id`.
16 device ID sorgulandı, **12'si anlamlı değer döndürdü**.

**Çözüm kuralı doğrulandı** — dört bağımsız sinyalde hwmon ile birebir tuttu:
`desteklenen = v & 0x10000` · `değer = v & 0xFFFF`

| ID | ad | DSTS | çözülen | çapraz doğrulama |
|---|---|---|---|---|
| `0x00120094` | Temp_CPU | `0x10030` | **48 °C** | `coretemp` o an 48 °C ✔ |
| `0x00110013` | CPU_Fan | `0x1001b` | **2700 rpm** | `acpi_fan1` 2729 ✔ |
| `0x00110014` | GPU_Fan | `0x10018` | **2400 rpm** | `asus fan2` 2400 ✔ |
| `0x00090016` | GPUMuxROG | `0x10001` | **1** | `gpu_mux_mode` 1 ✔ |
| `0x001200D2` | **CORES_CPU** | `0x10804` | **8 ve 4** | 8 E-çekirdek (cap 726) + 4 P (cap 1005/1024) ✔ |
| `0x00120098` | GPU_POWER/nv_tgp | `0x10014` | 20 | birimi bilinmiyor |
| `0x001200A0/A3/C1` | PPT_* | `0x10000` | 0 | mevcut, değer sıfır |
| `0x0012006C` | ChargerMode | `0x10032` | 50 | **çözülmedi** |
| `0x00110034` | FanHysteresis | `0x0` | — | **DESTEKLENMİYOR** |
| `0x0012005A` | BatteryDischarge | `0x0` | — | desteklenmiyor |
| `0x00120097` | Temp_GPU | ENODEV | — | dGPU sıcaklığı **yok** (üçüncü bağımsız teyit) |
| `0x001200B0/B1`, `0x00110031` | PPT_CPU*, Mid_Fan | ENODEV | — | yok |

**İki düzeltme, ikisi de arşive karşı:**

1. **`FanHysteresis 0x00110034` bu BIOS'ta YOK.** r1 §0 ve `01-g-helper.md`
   onu "firmware'de gerçek, çekirdeğin açmadığı üçlü"den biri sayıyordu.
   DSTS `0x0` döndü — destek biti yok. Kernel yaması yazılsa bile çıkmaz.
2. **`CORES_* 0x001200D2` VAR ve okunabiliyor.** Aynı listede "erişilemez"
   sayılıyordu. Artık userspace'ten okunabilir bir kol — P/E çekirdek sayısı.

→ §2 kapsam cümlesi geçersiz. `wmi_debugfs` Faz 6'ya **opsiyonel arka uç**
olarak girer; ana yola bağımlılık kurulmaz (debugfs API garantisi yok,
`dev_id`/`ctrl_param` global durum → mutex şart, `devs` **okunduğunda** yazar).

### -1.2 · Aura yetenek tablosu · **ÇÖZÜLDÜ** `[ÖLÇÜM 2026-07-31 23:37]`

```
ÖNCE :  SupportedBasicModes = au 1  0                → yalnız Static
SONRA:  SupportedBasicModes = au 5  0 1 2 3 10       → Static Breathe Strobe Rainbow Pulse
```

Dokuz satırlık `/etc/asusd/asusd_user_ledmodes.ron` (`device_name: "GU606"`,
`layout_name: "ga401q"`) yetti. Ön ek eşleşmesi çalıştı — DMI `GU606AX`.

**GÖZLE DOĞRULANDI** `[2026-08-01 00:0x]` — `asusctl aura effect rainbow-cycle
--speed med` çalıştı, LED'ler gerçekten değişti. Yani sınır asusd'nin yetenek
tablosuydu, donanım değil; dokuz satırlık veri dosyası onu kaldırdı.

**Faz 3 fiilen bitti.** İki haftalık hidraw tersine mühendisliği olarak
planlanmıştı, iki saatlik zaman kutusuna alınmıştı, **bir dakika sürdü.**
Kalan iş Faz 1'e devroluyor: `gu aura <efekt>` sarmalayıcısı ve `XF86Launch4`
(Fn+F4) bağlaması. **Faz 8a (hidraw) tetikleyicisini tamamen kaybetti** —
yalnız per-key/adreslenebilir efekt istenirse geri gelir.

Kalıcılık: dosya `/etc/asusd/` altında olduğu için asusd yeniden başlatmasında ve
boot'ta yaşıyor. Regresyon testi: asusctl güncellemesi `aura_support.ron`'a GU606
eklerse bu dosya gereksizleşir ama zarar vermez (kullanıcı dosyası **önce** okunur).

CLI sözdizimi asusctl 6.3.10'da doğrulandı — efektler `aura effect` altında:
```bash
asusctl aura effect static -c 00ff00
asusctl aura effect breathe --colour ff0000 --colour2 0000ff --speed med
asusctl aura effect rainbow-cycle --speed med
```

### -1.5 · Şarj eşiği · **SERBEST** `[ÖLÇÜM 2026-07-31 23:43]`

60 · 65 · 70 · 75 · 80 · 85 · 90 · 95 · 100 → **dokuzu da tuttu**, geri okuma birebir.
60/80/100 kafesi **yok**. → Faz 5'te **serbest kaydırac**. Eski değer (80) geri yazıldı.

### -1.3 · Ölçüm altyapısı · **EŞİK TÜRETİLDİ** `[ÖLÇÜM 2026-07-31 23:50]`

```
BOŞTA   n=12  ort=10,486 W  σ=1,108 W   → 3σ = 3,323 W
YÜKTE   n=12  ort=39,297 W  σ=4,242 W
```

**`RAPL / PL1` karar eşiği = 3,323 W** (5 s pencere) — §8.4 tablosundaki
`EŞİK BELİRLENMEDİ` satırı dolduruldu.

**K1 düzeltmesi: `turbostat` gerekmedi.** Kurulum iptal edildi, ölçüm yine de
yapıldı — kritik olan parça paketti değil `kernel.perf_event_paranoid = 0`'dı
(kalıcı: `/etc/sysctl.d/99-gu-perf.conf`). `rapl-perf` perf PMU üzerinden dört
alanı da okuyor: `energy-pkg`, `energy-cores`, `energy-gpu`, `energy-ram`.
turbostat yalnız Faz 6'da C-state/throttle sebebi gerekirse opsiyonel kalır.

⚠️ **Yan bulgu — ön koşul kuralının canlı kanıtı.** Yük altındaki 12 pencere
düşen bir seri: `43,9 → 34,9 W`. PL1 sysfs'te **110 W** yazıyor ama paket
~34,5 W'ta oturuyor. Sınırlayan PL1 değil — makine **60 W USB-C PD**'de.
Yani §8.2 kural 10 (her ölçüm kaydına adaptör gücü yazılır) bir tedbir değil,
bu makinede **doğrudan ölçülmüş** bir gereklilik. Faz 6'daki RAPL testleri
gerçek adaptörle tekrarlanmadan geçerli sayılmaz.

### -1.4 · Özel fan eğrisi · **ÇALIŞIYOR** `[ÖLÇÜM 2026-07-31 23:45]`

```
A  (firmware, pwm1_enable=2)   = 2699,4 RPM
B  (agresif,  pwm1_enable=1)   = 4465,4 RPM
A2 (firmware, geri)            = 2736,8 RPM
A_ref = 2718,1     fark = +1747,3 RPM     eşik = 8 RPM
→ Sonuc::Uygulandi
```

Eşiğin **218 katı**. `pwm1_enable=1` kabul ediliyor, 16 değer iniyor, fan
gerçekten değişiyor. **Faz 4'ün tüm temeli sağlam.**

İki yan gözlem:
- Paket sıcaklığı üç fazda da ~49 °C (49,5 / 48,8 / 49,3). Agresif eğri boştayken
  sıcaklığı düşürmüyor — beklenen, boşta CPU termal sınırlı değil. **Fan eğrisinin
  etki metriği RPM'dir, sıcaklık değil** (§8.4 tablosu bunu zaten söylüyordu).
- A2'nin `max` değeri 4154 RPM — fan hâlâ yavaşlıyordu. EC gecikmesi gözle görülür;
  ≥90 s pencere kuralı doğru.

---

## Kilitlenen kararlar — 2026-07-31

Belgenin geri kalanı bu dört karara tabidir. Çelişki varsa **bu bölüm kazanır**;
ilgili bölümler §K1–K4 notlarıyla güncellenir.

**K1 · Ölçüm altyapısı kurulacak.** `turbostat` (265 KiB) kurulur,
`kernel.perf_event_paranoid` düşürülür. Faz -1.3 bu haliyle geçerli; PkgWatt
gürültü tabanı ölçülüp `Uygulandi` eşiği türetilir. Bu karar olmadan §8.4'teki
üç eşik ömür boyu `EsikBelirlenmedi` kalırdı.

**K2 · ppd devralınmayacak — köprü kalıcı.** §6.2 **Durum A kalıcı çözümdür**,
Durum B (bus adı devralma) **plandan çıkarıldı**. Gerekçe K4: devralmak ppd'yi
*taklit etmek* demek ve o zaman iki farklı masaüstü istemcisini birden
tutturmak gerekir. Belgelenmiş kırılma: `ppd.conf`'taki profil **sırası**
farklı olduğu için KDE powerdevil yanlış davranıyor
([NixOS/nixpkgs#482325](https://github.com/NixOS/nixpkgs/issues/482325),
`arastirma/05-ekosistem-rakipler.md:740`); GNOME tarafında simetrik kırılganlık
`powerProfiles.js`'in bus adı sahipsizken düğmeyi yok etmesi.
→ Faz 7'nin ppd kalemi silinir; `Sahiplik` property'si kalır.

**K3 · Upstream katkı plana dahil, paralel yürür.** §10 Faz 8c artık "ilerideki
not" değil. Öncelik sırası: (1) `asus-wmi`'ye `hidden_choices` (~10 satır) —
girerse toplu düğümde `quiet` görünür ve ppd kendiliğinden ulaşır, yani
K2'nin köprüsü bile gereksizleşir; (2) `asus-armoury.h` GU606AX DMI girdisi;
(3) asusctl `aura_support.ron` kaydı. Hiçbir fazın bitiş kriteri bunlara
bağlanmaz — upstream süreci aylar sürer.

**K4 · Hedef masaüstü: GNOME **ve** KDE Plasma.** r2 tamamen GNOME'a göre
yazılmıştı. Araştırma **tamamlandı** → `arastirma/10`–`13`, tasarım
`arastirma/14-masaustu-adaptoru.md`. Beş sonuç:

**(a) Adaptör tek katman değil, dört boyut — ve ikisinde adaptör hiç gerekmiyor.**

| boyut | KDE'ye özel satır | gerekçe |
|---|---|---|
| güç profili | **0** | iki masaüstü de aynı system-bus `org.freedesktop.UPower.PowerProfiles` yüzeyini okuyor |
| tepsi (SNI) | **0** | `ksni` tek `impl Tray`; watcher iki tarafta da `org.kde.StatusNotifierWatcher` |
| ekran (Hz) | ~150 | Mutter DisplayConfig ↔ `kscreen-doctor` — gerçek iki arka uç |
| geri bildirim | ~20 | fdo Notifications her ikisinde; KDE'de `org.kde.osdService` **opsiyonel** üstü |

**(b) KDE'ye özel kısayol kodu YAZILMAYACAK.** `KdeNativeBackend` (kglobalaccel)
dört üst üste doğrulanmamış varsayım içeriyordu — `(ai)` marshalling,
`getComponent()` yol biçimi, `doRegister` alan sırası, `.desktop` sıcak yükleme —
ve **dördü de sessiz başarısızlık** üretiyor: çağrı OK döner, tuşa basarsın,
hiçbir şey olmaz. Yerine **XDG GlobalShortcuts portalı**, alt sınır **Plasma 6.5+**
(Arch/CachyOS bugün 6.7.3 gönderiyor). Bu tek karar planlanan kör kodun **~%80'ini**
siliyor. **[ÖLÇÜM 2026-08-01]** portal bu makinede **bugün canlı**:
`org.freedesktop.portal.GlobalShortcuts version = 1` → aynı kod GNOME'da test edilebiliyor.

**(c) Kör kod bütçesi ~75 satır, üç yerde ve hepsi işaretli.** `kscreen-doctor`
komut çalıştırma (~40, gürültülü hata verir), `osdService` çağrısı (~20, **sessiz** —
en riskli), portal `configure()` v2 yolu (~15). Her arka uçta
`fn dogrulanmis(&self) -> bool`, dosya başında doğrulanmamış varsayımlar listesi,
ve `testler/kde-dogrulama.md` kör varsayım defteri.

**(d) Plasma Faz 2 sonuna kadar kurulmayacak.** Bugün kurulsa test edilecek bir
şey yok. Kurulacaksa `plasma-meta` **değil** (212 paket / 462 MB ve `drkonqi`
`systemd-coredump@.service.wants/` altına sembolik bağ koyup **sistem geneli
çökme işlemesini** GNOME oturumunda da değiştiriyor), 137 paketlik minimal küme —
ve **ayrı `kdetest` kullanıcısı şart**, çünkü `/home` ayrı subvolume ve snapper
yalnız root'u kapsıyor. Tercih edilen: QEMU VM (metal riski sıfır).
Portal çakışması **yok**: `gnome-portals.conf` `default=gnome;gtk;` kde arka ucunu
hiçbir zaman seçmiyor.

**(e) Katman kuralı yapısal.** `gud` root ve **oturum veri yoluna erişemez**
(`DBUS_SESSION_BUS_ADDRESS`/`WAYLAND_DISPLAY` yok). Ekran, kısayol, portal ve OSD
`gu ajan`'a (systemd --user) taşınıyor; `gud`'a yalnız sysfs + ppd dinleme +
opsiyonel `ksni` kalıyor. **r2 §Faz 5'in "portal istemcisi GUI'de" cümlesi yanlış** —
portal kısayolu yalnız *kayıt yapan süreç yaşarken* çalışıyor, GUI ise kapanıyor.

---

## 0. Bu gece makinenin hâli — revizyonun gerekçesi tek ekran görüntüsünde

```
profil (asus-wmi)   = performance      ttp = 1        epp = performance
profil (SoC slider) = performance      toplu düğüm = performance
güç kaynağı         = ACAD type=Mains online=1
                      AMA gerçek kaynak: ucsi-source-psy-USBC000:001
                      20 V × 3 A = 60 W USB-C PD
pil                 = %81, "Not charging", limit 80
fanlar              = acpi_fan1 2698 rpm · asus fan1 2600 · asus fan2 2300
dGPU                = suspended (D3cold)
pwm1_enable = 2, pwm2_enable = 2   →  özel fan eğrisi HİÇ devrede değil
GNOME özel kısayolları = @as []    →  ROG tuşu ve Fn+F4 boşta duruyor
```

Makine boşta, 60 W'lik bir USB-C şarj aletine takılı, **turbo profilde**, fanlar
dönüyor ve pil şarj olmuyor. Windows'ta G-Helper bu makineyi Silent'ta tutar ve
fanlar sıfır devirde olurdu. **Özlenen şey bir kontrol paneli değil, bu davranış.**

Bu tek ölçüm faz sırasını belirledi (bkz. §4 ve §10).

---

## 1. Araştırmanın değiştirdiği varsayımlar

Ağır olandan hafife. "Eski inanç" = `00-STRATEJI.md` r1 ve/veya
`~/Masaüstü/GU606AX/` belgeleri.

| # | Eski inanç | Yeni gerçek | Kaynak |
|---|---|---|---|
| 1 | **"Linux'ta serbest DEVS/DSTS yok, bu bir tavan"** (r1 §0) — kapsamın tamamı buna dayanıyordu | **YANLIŞ. Ölçüldü 2026-07-31 23:37 — arayüz var ve çalışıyor** (§Faz -1 sonuçları). Mainline `asus-wmi.c` `asus_wmi_debugfs_init()`'i koşulsuz çağırıyor: `/sys/kernel/debug/asus-nb-wmi/{dev_id,ctrl_param,method_id,devs,dsts,call}`. **[ÖLÇÜM]** kurulu modülün içinde arayüz derlenmiş: `asus_wmi_debugfs_io_ops`, `asus_wmi_debugfs_open`, `debugfs_create_dir`, `dev_id`, `ctrl_param`, `DEVS`, `dsts`, `DEVS(%#x, %#x) = %#x` dizeleri `asus-wmi.ko.zst` içinde var. `CONFIG_DEBUG_FS=y`, modül yüklü, debugfs rw mount edilmiş. Dizin listelendi: `call ctrl_param dev_id devs dsts method_id`; 16 device ID'nin **12'si anlamlı DSTS döndürdü**. Sınırı gerçek ama dar: en fazla 2 dword argüman | 01 §12–13; `strings` üzerinden `asus-wmi.ko.zst` **[ÖLÇÜM]**; `utajum/g-helper-linux` "Raw WMI Mode" |
| 2 | `pwmN_enable`: **2 = özel eğri devrede, 1 = firmware** | **TAM TERS.** `fan_curve_enable_show()`: `if (data->enabled) out = 1`. 1 = özel eğri AÇIK, 2 = firmware/otomatik, 3 = fabrikayı yeniden oku + kapat. hwmon ABI de aynı. **[ÖLÇÜM]** bu makinede `pwm1_enable = pwm2_enable = 2` → özel eğri **hiç devrede değil**; belgelerdeki tüm eğri gözlemleri bu yanlış varsayım üzerine kurulmuş | 03 §4.2; 08 §5.4; kernel `asus-wmi.c` |
| 3 | Fan duty kafesi **`floor(yüzde × 255/100)`** | **Yanlış yön.** Kernel okurken `raw = 255·pct/100` (floor), yazarken `pct = 100·raw/255` (floor). floor kafesi round-trip'te **kararsız**: 101 yüzde değerinin 95'i aşağı kayıyor (130→%50→127). Kararlı kafes **`ceil(yüzde × 255/100)`** = floor+1, 101/101 kararlı. Yani eski kural "eğrinin aşağı yürümesi"ni açıklıyor ama **önlemiyor** | 03 §4.3; 08 §5.4 |
| 4 | `HoldProfile` **kullanıcının GNOME düğmesine karşı kilit** (r1 §6 Faz 1, tuzak 7) | **Mekanizma bunu yapamaz.** (a) GNOME Shell 50.3 `powerProfiles.js` `HoldProfile`'ı hiç çağırmıyor, her zaman `ActiveProfile` yazıyor; (b) ppd kullanıcı kaynaklı set görünce `release_all_profile_holds()` çalıştırıyor → gud'un tutamacı da düşüyor; (c) yalnız `performance` ve `power-saver` tutulabiliyor. HoldProfile **diğer uygulamalara** karşı bir katmandır, kullanıcıya karşı değil | 05 §1.7, §4; `gresource` ile çıkarılan `powerProfiles.js` |
| 5 | ppd sadece kesişim yüzünden quiet'e ulaşamıyor | **Daha derin:** ppd 0.30 `ppd-driver-platform-profile.c` choices içinde `low-power`/`quiet` yoksa `has_low_power=FALSE` yapıp power-saver için ACPI'ye **`balanced` yazıyor**; zaten balanced'sa `"already there"` yolunda **hiç yazmıyor**. Kesişim düzelse bile ppd quiet'e gitmezdi | 05 §1.3–1.4 |
| 6 | `/etc/asusd/asusd_user_ledmodes.ron` **artık yok** | **Yaşıyor.** **[ÖLÇÜM]** kurulu `asusd` ikilisinde `/etc/asusd/asusd_user_ledmodes.ron` ve `BOARD_NAME` dizeleri var; kod bu dosyayı `aura_support.ron`'dan **önce** yüklüyor. Karışan şey `aura_19b6.ron` (durum dosyası, asusd üstüne yazar) ile bunun (yetenek dosyası, asusd yalnız okur) ayrımıydı. **[ÖLÇÜM]** `/etc/asusd/` içinde bu dosya **hiç yok** → bu yol **hiç denenmemiş** | 02, 04, 07 (üçü bağımsız); `strings /usr/bin/asusd` **[ÖLÇÜM]** |
| 7 | Aura tek modla sınırlı = **donanım sınırı** | **Veri dosyası sınırı — ÇÖZÜLDÜ 2026-07-31 23:37.** Dokuz satırlık `asusd_user_ledmodes.ron` ile `SupportedBasicModes` `[0]` → `[0,1,2,3,10]`. asusd günlüğü: `"the aura_support.ron file has no entry for this model"` → fallback `basic_modes: vec![Static]`. **[ÖLÇÜM]** `/usr/share/asusd/aura_support.ron` içinde GU603/GU604/GU605 var, **GU606 yok**. `SupportedBasicModes = [0]` tam olarak budur | 04 §1; 07 §3 |
| 8 | Aura D-Bus nesnesi `/xyz/ljones/asusd/aura/19b6` | **[ÖLÇÜM]** gerçek yol **`/xyz/ljones/aura/19b6_2_4`**. Eski yolla yapılan sorgular "Unknown object" döndürüyor — "asusd cevap vermiyor" sanılan ölçümlerin bir kısmı bu olabilir | `busctl --system tree xyz.ljones.Asusd` **[ÖLÇÜM]** |
| 9 | `DirectAddressingRaw` ölü = donanım yeteneği yok | **asusd hatası.** asusd `write_effect_block()` yolunda paketleri **doldurmuyor** ve init'i `5d bc 00` gönderiyor; G-Helper modern cihazlarda `5d bc 01` + 50 ms kullanıyor. Ayrıca G-Helper GU606'yı `IsNoDirectRGB()` listesine koymuş → `0xBC` bu donanımda zaten **yok**. Doğru yol `0xB3` static + `0xB5` | 04 §7; 01 §7 |
| 10 | `ppt_pl1_spl` ve kardeşleri **ENODEV, ölü** | Yalnız **asus-armoury yolu** için doğru; sebep DMI whitelist eksikliği (`dmesg`: `"No matching power limits found for this system"`). **[ÖLÇÜM]** `/sys/devices/platform/asus-nb-wmi/` altında `ppt_pl1_spl`, `ppt_pl2_sppt`, `ppt_fppt`, `nv_dynamic_boost`, `nv_temp_target` **mevcut ve mod 644** (root yazabilir). Değerlerinin birimi bilinmiyor (5, 5, 5, 5, 75 — watt olamaz) | 03 §3; 07 §2; 08 §2 **[ÖLÇÜM]** |
| 11 | `GPU_POWER 0x00120098` çekirdeğin açmadığı ID | **Yanlış.** `0x00120098 = ASUS_WMI_DEVID_DGPU_SET_TGP`, mainline'da tanımlı ve `nv_tgp` özniteliğine bağlı. ENODEV sebebi yine DMI tablosu. Gerçekten mainline'da olmayanlar: `FanHysteresis 0x00110034`, `CORES_* 0x001200D2/D3/D4` | 07 §2; kernel `asus-wmi.h` |
| 12 | dGPU **sıcaklık sensörü yok** | hwmon'da yok (doğru), **NVML var**: sıcaklık, anlık güç, enforced/default/max limit, throttle sayaçları. Ama okuma kartı **uyandırır**. Doğru ifade: "hwmon yok, NVML var, NVML kartı uyandırır" | 07 §5 |
| 13 | RAPL = tek düğüm (`intel-rapl:0`) | **[ÖLÇÜM]** altı powercap bölgesi var: `intel-rapl:0`, `:0:0`, `:0:1`, `:0:2`, **`intel-rapl-mmio:0`**, `intel-rapl-mmio:0:0`. MMIO ağacı kernel'e tam olarak "BIOS MMIO üzerinden düşük limit koyuyor" senaryosu için eklendi — "yazma tuttu ama etki yok"un en olası açıklaması | 08 §2.1–2.2 **[ÖLÇÜM]** |
| 14 | `asus` hwmon'u fan okumak için doğru yer | **`acpi_fan` 100 kat daha iyi.** **[ÖLÇÜM]** bu gece: `acpi_fan/fan1_input = 2698`, `asus/fan1_input = 2600` — aynı fan. asus-wmi WMI değerini 0xffff maskeleyip 100 ile çarpıyor; 375/375 örnekte `asus = floor(acpi/100)·100`. Gürültü tabanı: acpi 6,7 RPM, asus ≥ 28,9 RPM | 08 §2.5 |
| 15 | Toplu düğüm **daima `custom`** okur (03 §10) | **Zamana bağlı.** **[ÖLÇÜM]** bu gece toplu düğüm `performance` okuyor, çünkü iki sağlayıcı da performance'ta. `custom` yalnız sağlayıcılar **ayrıştığında** dönüyor. Kural: toplu düğümün **değerine asla güvenme**, yalnız olay kaynağı olarak kullan | 03 §2; **[ÖLÇÜM]** |
| 16 | Fn+F5 profil döngüsü çalışır | Fn+F5 evdev'e **hiç çıkmıyor**, iki katmanda kesiliyor: `hid-asus` `asus_raw_event()` 0xAE'yi HID seviyesinde yakalıyor (`return -1`), `asus-wmi` `handle_event_code()` `platform_profile_cycle()`'a çeviriyor. Yakalanamaz; yalnız **sonucu** izlenebilir. Buna karşılık **ROG tuşu, Fn+F4, Fn+←/→ compositor'a ulaşıyor ve hiç kimse tüketmiyor** | 09 §A.9, §B.2–B.3 |
| 17 | Fan eğrisi geri okuması firmware'i doğrular | **Sürücü RAM cache'inden geliyor** (`fan_curve_show → data->percents[]`). Firmware'e giden tek okuma `fan_curve_get_factory_default()` ve yalnız `pwmN_enable=3` / boot / modül yüklemede tetikleniyor. "10 kez yaz-oku sapma sıfır" testi **her hâlükârda geçer** | 03 §4.2 |
| 18 | Profil değişimi fan eğrisine dokunmaz | **Her** profil değişimi `custom_fan_curves[CPU/GPU/MID].enabled = false` yapıyor; tek bir eğri noktasına yazmak bile aynısını yapıyor. Eğri her profil değişiminden sonra **yeniden etkinleştirilmeli** | 03 §4.2 |
| 19 | asusd PPT'yi yazabilir | **Hiçbir zaman yazamayacak.** asusd'nin `Tuning.enabled` bayrağını açan tek şey `ppt_enabled` firmware özniteliği ve o mainline asus-armoury'de **hiç yok**. D-Bus başarılı döner, sysfs'e inmez | 07 §3; asusctl issue #149 |
| 20 | asusctl deposu GitLab'da | **2026-06-02'de GitHub'a taşındı**: `github.com/OpenGamingCollective/asusctl` (6.3.11, 2026-07-29). GitLab HEAD 6.3.8'de donduruldu. Kurulu paket 6.3.10-1 ama ikili kendini **v6.3.9** diyor | 02 §1.1; 09 §D.1 |
| 21 | Ölçüm altyapısı hazır | **[ÖLÇÜM]** `turbostat`, `stress-ng`, `perf`, `evtest`, `wev` **hiçbiri kurulu değil**; `energy_uj` mod 0400; `kernel.perf_event_paranoid = 2`. Yani bugün **hiçbir CPU güç kolu dürüstçe `Uygulandi` diyemez**. Ayrıca "linux-tools" bir paket değil **grup**; gereken tek paket `turbostat` (265 KiB) | 08 §2.9–2.10, §3.5 **[ÖLÇÜM]** |

---

## 2. Hedef ve hedef olmayan (r1 §0'ın düzeltilmiş hâli)

**Hedef:** bu makinedeki her gerçek kolu — doğru, çakışmasız ve **etkisi
ölçülmüş** biçimde kullanan tek bir sahip; ve **günlük hayatta hissedilen**
G-Helper davranışı.

**Hedef değil:**
- G-Helper'ın kod paritesi (menü menü aynısı).
- Kernel yaması gerektiren kollar (PPT/TGP DMI tablosu) — **ana yolda değil**,
  ama artık "kapsam dışı" da değil: §10 Faz 7 upstream kalemi.
- MUX / Ultimate modu. Riski gerçek (kör ekran), faydası kurgusal.

**§0'daki eski tavan cümlesi geri çekildi.** "Userspace'ten DEVS/DSTS yapılamaz"
iddiası `/sys/bus/wmi` açısından doğru, ama **arama yeri yanlıştı**: debugfs
arayüzü kurulu modülde derlenmiş hâlde duruyor. Doğrulama **tek root komutu**:

```bash
sudo ls -l /sys/kernel/debug/asus-nb-wmi/
```

Bu komut çalıştırılmadan §2'nin kapsam cümlesi **yeniden yazılamaz**. Faz -1'in
1. maddesi budur.

---

## 3. Ana tez: sahiplik — düzeltilmiş

Bugün aynı düğümlere yazan **altı** şey var (r1 beş diyordu; `gsd-power` eksikti):

```
asusd · power-profiles-daemon · supergfxd · nvidia-powerd
asus-ppd-izle · asus-profil-oto(udev) · gsd-power (pil kritikte HoldProfile)
```

**[ÖLÇÜM]** bus sahipleri bu gece:
`org.freedesktop.UPower.PowerProfiles` + `net.hadess.PowerProfiles` → ppd (pid 2421);
`xyz.ljones.Asusd` → asusd (1011); `org.supergfxctl.Daemon` → supergfxd (836);
ve `asus-ppd-izle.service` içinde bir `gdbus` (2544) canlı.

Tez aynı kalıyor — **sahip yok, son yazan kazanıyor** — ama iki düzeltmeyle:

1. **"Tek sahip" hedefi, "hemen sahip ol" demek değil.** Sahiplik alan alan
   devralınır ve devralınmamış alana `gud` **yazmaz** (`Sahiplik` property'si).
2. **ppd'nin yerine geçmek zorunlu değil, ama HoldProfile ile idare etmek
   imkânsız.** İki tutarlı seçenek var, ortası kullanıcıya zarar veriyor (§6).

---

## 4. Seçilen mercek — ve reddedilen alternatifler

Üç bağımsız strateji önerisi geldi. Hepsi teknik olarak sağlam, **sıralamada**
ayrışıyorlar. Kazanan ve gerekçesi:

### Kazanan: **"kullanıcının günlük hayatı" merceği** (3. öneri)

Tez: *G-Helper'ı özleten şey bir kontrol paneli değil; tek tuşla mod değiştirip
geri bildirim almak, doğru güç kaynağı modeli, ve pilde ekranın 240 Hz'de
kalmaması. Üçü de kullanıcı oturumunda, sıfır yeni root koduyla, ilk hafta
sonunda teslim edilebilir.*

**Neden kazandı:** §0'daki canlı ölçüm onu doğruluyor. Makine şu anda 60 W'lık
bir USB-C kaynağında turbo profilde ve fanlar dönüyor — bu, hiçbir daemon
mimarisinin çözemeyeceği, ama üç satırlık bir güç-kaynağı kuralının çözeceği bir
sorun. Ve **[ÖLÇÜM]** kök köprüsü (`asus-ppd-izle`) bu gece **çalışıyor**, yani
quiet'e giden yol bugün açık.

### Aşılanan fikirler

**2. öneriden (şeytanın avukatı) — teknik düzeltmelerin tamamı alındı.**
Her teknik çelişkide 2. öneri kazandı çünkü iddialarının kaynağı kernel kodu +
ölçüm: `pwmN_enable` semantiği, `ceil` kafesi, `poll(POLLPRI)` olay kaynağı,
yazılabilir D-Bus property'lerinin kaldırılması, 5. enum durumu, regresyon
assert'lerinin düzeltilmesi. Ayrıca **Faz -1 (beş ucuz ölçüm) en öne alındı** —
bu, tüm planın en yüksek getiri/maliyet oranlı parçası.

**1. öneriden (hiçbir şeyi yeniden yazma) — yeniden kullanım ve lisans
mimarisinin tamamı alındı.** Ölçülmüş crate maliyetleri ve lisans duvarı §5'te.

### Açık çelişkiler ve nasıl karara bağlandı

| # | Çelişki | Karar | Gerekçe |
|---|---|---|---|
| Ç1 | **`gud` ne zaman doğar?** 1. ve 2. öneri: Faz 1, ilk iş. 3. öneri: Faz 4 | **3. öneri kazandı.** `gud` Faz 4'te doğar | `asus-ppd-izle` **[ÖLÇÜM]** bugün çalışıyor ve quiet'i veriyor; `gud`'un yerine konamaz tek işi (profil değişiminden sonra fan eğrisini yeniden etkinleştirmek) **fan eğrisi var olmadan yok**. Daha erken daemon yazmak mimari üretmektir, teslimat değil |
| Ç2 | **ppd: devral mı, birlikte yaşa mı?** 1. ve 2. öneri: devral (mask + bus adı). 3. öneri: köprüyle yaşa | **İkisi de yapılır, ama devralma VARSAYILAN KAPALI ve geç faz** | GNOME Shell 50.3: `this.visible = this._proxy.g_name_owner !== null`. Devralma yarım kalırsa güç kipi düğmesi **bozuk görünmez, yok olur** — kullanıcının elindeki tek çalışan arayüz. Devralma bir yetenek olur, bir önkoşul değil |
| Ç3 | **Aura: RON dosyası mı, `rog_aura` crate'i mi, hidraw mı?** | **Sırayla üçü de.** Faz 3'te RON (2 saat, kati zaman kutusu) → başarısızsa `rog_aura` git bağımlılığı → yetmezse hidraw | Çelişki değil, maliyet sıralaması. RON denemesi 9 satır; **[ÖLÇÜM]** dosya hiç yok, yani hiç denenmemiş |
| Ç4 | **Faz sırası: telemetri mi fan eğrisi mi önce?** r1: Faz 2 telemetri, Faz 3 eğri. 2. öneri: telemetri **önce** olmak zorunda | **2. öneri kazandı** | Eğrinin etkisini doğrulamak telemetrinin ta kendisi (`acpi_fan`, ≥90 s pencere, 23,2 s EC gecikmesi). Telemetrisiz yazılan editör kendi çıktısını göremez |
| Ç5 | **`rog_platform` / `rog_profiles` ödünç alınsın mı?** | **Hayır** (1. öneri) | Ölçülen maliyet **+26 crate** (rusb, libusb1-sys, nvml-wrapper, tokio, darling, cc) ve `RogPlatform::new()` `pp_path`i `/sys/firmware/acpi` olarak **sabitliyor** — projenin varlık sebebi olan quiet yazımı bu crate ile **imkânsız** |
| Ç6 | **Tepsi ikonu** r1 Faz 2'de var | ~~Kaldırıldı~~ → **KOŞULLU KABUL** (§K4 sonrası) | Eski gerekçe (libayatana GTK3) yalnız **Python/GTK4 yolu** için geçerliydi; `ksni` 0.3.6 saf Rust, zbus 5, GTK bağımlılığı **yok**. **[ÖLÇÜM 2026-08-01]** `org.kde.StatusNotifierWatcher` bu makinede sahipli — ve sahibi **gnome-shell** (`:1.117`) → SNI kodu KDE kurmadan, GNOME'da **bugün** test edilebiliyor. Karar: `gud` içinde, yapılandırmayla açılır, **varsayılan kapalı**, asla birincil arayüz değil |

---

## 5. Yığın ve **yeniden kullanım kararı**

### 5.1 Yığın (r1'den değişmedi)

| katman | seçim | sebep |
|---|---|---|
| çekirdek + daemon | **Rust** (`gu-core`, `gud`) | hidraw/ioctl, zamanlama, tek binary |
| D-Bus (sunucu) | **`zbus` 5.18** | zbus 5'te `SignalContext→SignalEmitter`, `ConnectionBuilder→connection::Builder` — internetteki zbus 3/4 örnekleri **derlenmez** |
| polkit | **`zbus_polkit` 5.0** | bağımlılığı `zbus ^5.0`, 5.18 ile uyumlu. Subject **`Subject::new_for_message_header`** (`new_for_owner` TOCTOU'ya açık) |
| CLI | **Rust** (`gu`) | Faz 1–3'te daemon'suz çalışır |
| GUI | **Python + PyGObject** (GTK4 4.22 + libadwaita 1.9) | kurulu; D-Bus istemcisi **`Gio.DBusProxy`** (dbus-python değil): GTK ile aynı `GMainContext`, property cache hazır, `gi.events.GLibEventLoopPolicy` ile Gio async doğrudan `await` edilebiliyor |

### 5.2 Ödünç alınacaklar — ölçülmüş maliyetlerle

| ne | karar | ölçülen maliyet / gerekçe |
|---|---|---|
| **`rog_aura`** (git dep, `tag = "6.3.11"`) | **AL** | `+9 crate` (103→112). Karşılığında ~3170 satır tip + protokol. Doğrulandı: `<[u8;17]>::from(&AuraEffect)` Breathe kırmızı→mavi = `5d b3 00 01 ff 00 00 eb 01 00 00 00 ff 00 00 00 00`. ⚠️ `default-features = false` **üstakımda bozuk** (`error.rs` `ron::Error`'u koşulsuz kullanıyor) — varsayılan özelliklerle bırak |
| `rog_platform`, `rog_profiles` | **ALMA** | `+26 crate` (112→138): rusb, libusb1-sys (sistem libusb bağımlılığı), nvml-wrapper, tokio, darling, cc. `pp_path` sabit, alanlar private. Ayrıca `CurveData::write_to_device()` son adımı `.ok()` ile **yutuyor** ve yine `Ok(())` dönüyor — tam olarak `Sonuc`'un yakalamak için var olduğu hata |
| `rog-dbus` | **ALMA** | `Cargo.toml`'unda `asusd = { path = "../asusd" }` — istemci proxy'lerini almak **daemon'un tamamını** derlemek demek |
| **`nvml-wrapper` 0.12** | AL (dlopen ile) | dGPU telemetrisi; hwmon'da nvidia yok ve olmayacak |
| **`notify-rust` 4.18** | AL | `org.gnome.Shell.ShowOSD` üç isimlik allow-list ile kapalı; `libmutter-18`'de layer-shell yok |
| `udev` 0.9, `nix` 0.31, `inotify` 0.11 | AL | düğüm çözme, hidraw ioctl, izleme |
| `powercap` crate'i (0.3.5) | **ALMA** | docs: "Library for **READING** powercap files", son güncelleme 2022-01-01, **yazma yok**, `intel-rapl-mmio` yok. 60 satır kendi kodun daha doğru |
| `hidapi` | ALMA | `Sonuc::Reddedildi(errno)` ham errno istiyor, hidapi yutuyor. `nix` + doğrudan ioctl |

### 5.3 Lisans duvarı — mimariye yazılıyor (r1'de hiç yoktu)

| proje | lisans | ne alınabilir |
|---|---|---|
| asusctl, supergfxctl | **MPL-2.0** (dosya bazlı) | **Kod alınabilir**: linklenebilir, dosya kopyalanabilir (başlık korunarak, `src/vendor/` altında). `cargo vendor` MPL kaynak-erişilebilirlik yükümlülüğünü kendiliğinden karşılıyor |
| OpenRGB | **GPL-2.0** | ⛔ **yalnız OLGU** |
| seerge/g-helper, utajum/g-helper-linux, Traciges/Ayuz | **GPL-3.0** | ⛔ **yalnız OLGU** |

"Olgu" = bayt tabloları, device ID listeleri, `MSC_SCAN` kodları, protokol
dizileri, mimari fikirler. **Tek satır kod alınmaz** — GPL projelerinden
kopyalanan bir fonksiyon tüm projeyi GPL'e çeker.

---

## 6. Sahiplik ve çakışma mimarisi

### 6.1 Alan alan sahiplik tablosu (hedef durum, faz faz)

| alan | bugün | Faz 1–3 | Faz 4–6 | Faz 7 (opsiyonel) |
|---|---|---|---|---|
| platform profili | ppd + asus-ppd-izle | ppd + köprü, `gu` sarmalar | **gud** (köprü emekli) | gud ppd adını devralır |
| EPP | ppd + asus-profil-oto | ppd + `gu` | **gud** | gud |
| fan eğrisi | hiç kimse (kapalı) | — | **gud** | gud |
| Aura | asusd | asusd, `gu` sarmalar | asusd ya da gud | gud |
| şarj limiti | asusd | asusd | asusd | asusd |
| GPU modu | supergfxd | supergfxd | supergfxd | **supergfxd (kalıcı)** |
| ekran Hz | hiç kimse | **`gu`/GUI (oturum)** | oturum | oturum |
| tuşlar | hiç kimse | **gsettings + `gu`** | + portal | + portal |

`Sahiplik` D-Bus property'si bu tabloyu çalışma zamanında yayınlar.
**Devralınmamış alana `gud` yazmaz.**

### 6.2 ppd ile nasıl yaşanır — üç durum, ikisi meşru

**Durum A (Faz 1–3, varsayılan):** ppd yaşar, `asus-ppd-izle` köprüsü quiet'i
verir, `gu` ppd'ye `ActiveProfile` yazar. GNOME düğmesi çalışır.
⚠️ **Köprü kırılgan:** bir kabuk betiği + `gdbus monitor` borusu; ppd yeniden
başlarsa boru kopar ve servis **sessizce işlevsiz kalır** (`is-active` yeşil
kalır). Bu yüzden `gu durum`'da **sağlık kontrolü zorunlu**: ppd'ye power-saver
yaz, `throttle_thermal_policy == 2` mi diye bak — servisin ayakta olmasına bakma.

**Durum B (Faz 7, varsayılan KAPALI):** `systemctl mask power-profiles-daemon`,
`gud` `org.freedesktop.UPower.PowerProfiles` **ve** `net.hadess.PowerProfiles`
adlarını `ReplaceExisting|AllowReplacement` ile alır ve ppd sözleşmesini birebir
uygular (2 metot, 1 sinyal, 7 property, 101 satır XML). power-saver → asus-wmi
sınıf düğümüne **`quiet`**.
- **GNOME üç profil kafesine uy:** `Profiles` property'sinde tam olarak
  power-saver/balanced/performance yayınla. GNOME `PROFILE_PARAMS`'ta olmayan
  profili **sessizce atlıyor** ve `menuEnabled = size > 2`. ASUS'a özel Quiet,
  "power-saver"ın **altına** maplenir, dördüncü profil olarak değil.
- **`ActiveProfileHolds` gerçekten uygulanır** ve gud'un kendi otomasyonu bir
  hold gibi yayınlanır (`ApplicationId`, `Reason`) — gnome-control-center bunu
  gösteriyor, "sessiz otomasyon" şikâyeti baştan çözülür.
- **`gsd-power` altıncı yazar:** pil kritiğe inince `HoldProfile('power-saver')`
  çağırıyor ve bu makinede `power-saver-profile-on-low-battery = true`.

**Durum C (yasak):** ppd'yi bus adını almadan mask etmek. Güç kipi düğmesi
**tamamen kaybolur**. Bu, kullanıcıya zarar veren tek seçenek.

### 6.3 Değişmez çakışma kuralları

1. **`Conflicts=asusd.service` YAZILMAZ.** systemd asusd'yi durdurur; Aura
   durumu, klavye güç bölgeleri, şarj eşiği ve asus_armoury D-Bus nesneleri
   gider. Kademeli devralma tezi bir satırda iptal olur. `Conflicts=` yalnız
   ppd/tuned/tlp gibi **gerçek** rakipler için (ve o da Faz 7'de).
2. **`gud`'un kendi adı** `DO_NOT_QUEUE` ile alınır ve `ALLOW_REPLACEMENT`
   **verilmez** — ikinci bir gud örneğini engelleyen bedava mutex.
3. **`After=dbus.service`.** `After=power-profiles-daemon.service` **yazılmaz**:
   ppd'nin unit'inde `After=multi-user.target display-manager.target` var ve
   `WantedBy=multi-user.target` ile birleşince sıralama döngüsü kapanıp servisi
   **sessizce siliyor** (2026-07-30'da ölçülen hatanın kök sebebi).
4. **Kavgayı kazanmaya değil, raporlamaya çalış.** Dışarıdan gelen değişim
   `GeriAlindi { fail }` olarak raporlanır; üstel geri çekilme, 3 denemede
   düzelmezse dondur ve GUI'de kırmızı göster.
5. **supergfxd'ye dokunulmaz** — kalıcı olarak. GPU modu alanının sahibi odur.

### 6.4 `gud.service` — sessizce kıran dört satır

```ini
PrivateDevices=false          # yoksa /dev/hidraw* ve /dev/input kaybolur
ProtectKernelTunables=false   # yoksa /sys salt okunur
ReadWritePaths=/sys
RestrictAddressFamilies=AF_UNIX AF_NETLINK   # yoksa udev monitor EAFNOSUPPORT
DevicePolicy=closed
DeviceAllow=char-input r      # evdev okuyucu eklenirse
```

`asusd.service`'te ilk ikisi **bilerek** konulmuş. Sertleştirme şablonunu körü
körüne kopyalayan biri onları "düzeltip" daemon'u işlevsiz bırakır.
**Faz 4 bitiş kriterine "sertleştirme açıkken testler geçiyor" maddesi zorunlu.**

⚠️ **Paketleme tuzağı:** `/etc/makepkg.conf.d/rust.conf`'ta
`RUSTFLAGS="-C target-cpu=native"` var (paket yalnız Panther Lake'te çalışır) ve
`OPTIONS`'ta `check` açık → donanıma dokunan testler `#[ignore]` +
`--test-threads=1` ile ayrılmazsa **paket derlerken makinenin profili değişir**.

---

## 7. Depo düzeni

```
~/Projeler/gu606ax/            (git, dal: ana)
  00-STRATEJI.md               bu belge (r2)
  arastirma/                   01..09, arşiv — kısaltılmaz
  Cargo.toml                   workspace
  crates/
    gu-core/                   düğüm çözme, yaz-doğrula, sensör, eşik, hidraw
    gu-cli/                    `gu` — Faz 1'in tek çıktısı
    gud/                       system daemon + D-Bus              (Faz 4)
  gui/                         Python + PyGObject                 (Faz 5)
  paket/                       systemd unit, polkit policy, udev, .desktop
  testler/                     regresyon paketi + ölçüm harness'i
    gu-load.c                  AVX2-FMA yük üreteci (make ile, Cargo görmüyor)
    gu-harness.py              A/B/A koşucu
    p1..p6                     protokol betikleri
  vendor/                      MPL-2.0 dosya kopyaları (başlık korunur)
```

---

## 8. Çekirdek sözleşme — `gu-core`

### 8.1 `Sonuc` — beş durumlu (r1'de dört idi)

```rust
enum Sonuc {
    /// yazıldı, geri okundu, ETKİ eşiği aşan bir farkla ölçüldü
    Uygulandi { etki: Etki },
    /// yazıldı, geri okundu, etki ölçüldü ve eşiğin ALTINDA kaldı
    YazildiEtkiYok { etki: Etki },
    /// yazıldı, geri okundu, ama etki ÖLÇÜLEMEDİ
    YazildiEtkiOlculemedi { sebep: OlcumEngeli },
    Reddedildi(i32),                    // errno: ENODEV 19, EACCES 13, ENOTSUP 95
    GeriAlindi { fail: String },        // yazıldı, sonra başkası ezdi
}

struct Etki {
    metrik: &'static str,   // "acpi_fan1_rpm" | "pkg_watt" | "ort_mhz" | "ttp"
    a_ortalama: f64,        // A fazlarının ortalaması (sürüklenme giderilmiş)
    b_ortalama: f64,
    fark: f64,
    esik: f64,              // §8.4 tablosundan
    n_tekrar: u32,
}

enum OlcumEngeli {
    EnstrumanYok,           // dGPU sıcaklık sensörü yok
    IzinYok,                // energy_uj 0400, perf_event_paranoid=2
    OnKosulYok(String),     // "60 W adaptör", "dGPU suspended", "turbostat yok"
    EsikBelirlenmedi,       // gürültü tabanı bu kol için ölçülmedi
}
```

**Beşinci durum neden şart:** bugünkü dörtlü, gud'un *"root değilim / adaptör
60 W / dGPU uykuda, o yüzden etki göremedim"*i `YazildiEtkiYok` diye
raporlamasına yol açar. Bu, belgelerin uyardığı `asus-profil-oto` hatasının
(niyeti günlüğe basmak) **bir seviye yukarısıdır**.
**[ÖLÇÜM]** bugün hiçbir CPU güç kolu `Uygulandi` diyemez — `EsikBelirlenmedi`.

### 8.2 Değişmez kurallar (r1'in dördü + altı yeni)

1. **Düğümü her erişimde `name`/kimlikle çöz.** `platform-profile-N`, `hwmonN`,
   `hidrawN`, `cooling_deviceN`, `constraint_N` — hepsi oynuyor.
   **[ÖLÇÜM]** bu gece `platform-profile-0 = asus-wmi` (belgedeki örneğin tersi);
   `hidraw3 = 0b05:19b6` ama `hidraw0/1/2` Logitech alıcısı — alıcı çıkarılırsa
   Aura kayar. **İndeks önbelleğe alınmaz. Hiçbir sabit yol yok.**
2. ppd/asusd önce, sen sonra yaz.
3. EPP profilden **bağımsız** uygulanır.
4. **Değeri değil ETKİYİ doğrula** — ve etkinin ölçüsü kola göre değişir (§8.4).
5. 🆕 **Fan duty kafesi `ceil(yüzde × 255/100)`**, kanonik durum **yüzde**
   olarak saklanır, ham pwm asla kalıcılaştırılmaz. Bu, "eğrinin aşağı
   yürümesi"ni matematiksel olarak imkânsız kılar.
6. 🆕 **Toplu ACPI düğümünden geri yazma yok.** Değeri okuma-değiştir-yaz
   yapan her kod, sağlayıcılar ayrışıp `custom` döndüğünde kırılır (`custom`
   yazılamaz, -EINVAL). Toplu düğüm **yalnız olay kaynağıdır**.
7. 🆕 **RAPL yazımı `intel-rapl:*` VE `intel-rapl-mmio:*` ağaçlarının ikisine
   birden**, kısıt indeksi `constraint_N_name` ile çözülerek; sonra ikisi de
   geri okunur.
8. 🆕 **Fanı `acpi_fan` hwmon'undan oku**, `asus`'a yalnız düş (GPU fanı için
   `asus` zorunlu, orada eşik üç kat yüksek).
9. 🆕 **dGPU uyandırma yasağı.** Her NVML çağrısından önce
   `/sys/bus/pci/devices/0000:02:00.0/power/runtime_status` okunur;
   `suspended` ise çağrılmaz → `YazildiEtkiOlculemedi(OnKosulYok("dGPU suspended"))`.
10. 🆕 **Ön koşul denetçisi.** Her ölçüm kaydına **adaptör gücü**, aktif profil,
    dGPU `runtime_status`, `loadavg` zorunlu alan olarak yazılır; yoksa ölçüm
    geçersiz. Sebep: **[ÖLÇÜM]** makine "AC"de ama 60 W USB-C PD'de — 110 W'lık
    bir PL testi bu adaptörle **anlamsız**.

11. 🆕 **Masaüstü tespiti `XDG_CURRENT_DESKTOP` ile DEĞİL, D-Bus adı
    yoklamasıyla.** Soru "kim olduğun" değil "ne var": `org.gnome.Mutter.DisplayConfig`
    var mı, `org.kde.KWin` var mı, portal hangi sürümü bildiriyor.
    `NameOwnerChanged` dinlenip yeniden seçilir. Desteklenmeyen özellik hata
    vermez, **sessizce gizlenir** — tek istisna kullanıcı açıkça istediğinde
    sebep + tek satırlık çözüm gösterilir.
12. 🆕 **Kısayol tetikleyicisi olarak yalnız `XF86Launch1..4`.** `_EVDEVK`
    keysym'leri KDE'de sessizce boş kısayola dönüşüyor.
13. 🆕 **Tazeleme hızı her yerde mHz (`u32`).** Mod kimlikleri arka uç sınırını
    geçmez ve kalıcı yapılandırmaya yazılmaz — saklanan şey `(w, h, mHz)` üçlüsü.
    Sebep: GNOME mod kimliği birebir dize, KDE'ninki sayısal ve `qRound`'lu.

Ek (r1'den korunan): AC durumu `type=Mains` ile filtrelenir — **ama yetersiz**,
§8.3'e bakınız. GPU yoklaması `nvidia-smi` kullanmaz, PCI vendor `0x10de` taranır.

### 8.3 🆕 Güç kaynağı — **üç durumlu** (r1'de iki idi)

```
AC_GUCLU  : ACAD Mains online=1  VE  (USB-C PD yok  VEYA  PD >= 100 W)
AC_ZAYIF  : ACAD Mains online=1  AMA  USB-C PD < 100 W        ← bu gece: 60 W
PIL       : ACAD online=0
```

Güç, `ucsi-source-psy-*/voltage_max × current_max` çarpımından hesaplanır.
Her duruma **ayrı hatırlanan profil** (`performance_<kaynak>` deseni,
G-Helper 9.7). Kullanıcı ayrı bir "AC profili" ekranı görmez, seçimi öğrenilir.

Bu tek kural §0'daki canlı hatayı (60 W'ta turbo) kapatıyor.

### 8.4 🆕 Etki teyidi — kola göre enstrüman ve eşik

| kol | enstrüman | karar eşiği (30 s pencere) | not |
|---|---|---|---|
| profil | `throttle_thermal_policy` 0/1/2 | anlık, eşiksiz | maliyetsiz, yük gerektirmez |
| EPP | 16 policy geri okuması | anlık, eşiksiz | |
| fan eğrisi | `acpi_fan/fan1_input` | **8 RPM** (σ=6,7 → 3σ@5s=20, √6 ile) | pencere **≥ 90 s** (EC gecikmesi 23,2 s) |
| GPU fan | `asus/fan2_input` | **36 RPM** | 100 RPM kuantizasyon |
| paket sıcaklığı | `coretemp/temp1_input` | 0,4 °C (oturmuş) / 2,5 °C (yük) | |
| ortalama frekans | 16× `scaling_cur_freq` | **130 MHz** | |
| RAPL / PL1 | perf PMU `power/energy-pkg` | **3,323 W** (3σ, boşta σ=1,108 W) `[ÖLÇÜM]` | pencere ≥ 60 s (τ=27,98 s); adaptör kaydı **zorunlu** |
| uncore | `current_freq_khz` | EŞİK BELİRLENMEDİ | 0400 |
| dGPU gücü | NVML | EŞİK BELİRLENMEDİ | kart uykuda |

**A/B/A istatistiği:** `A_ref = (A1+A2)/2` (doğrusal sürüklenme iptali),
`fark = B − A_ref`, en az 3 tekrar, medyan. Tek bir A/B/A'nın ölçülen `|max|`
hatası: throughput için %5,40.

⚠️ **Üç eşik belirlenmedi** çünkü `energy_uj` 0400, `/dev/cpu/*/msr` 0600,
`perf_event_paranoid=2` ve `turbostat` kurulu değil. Bu, Faz -1'in 3. maddesi.
Üçüncü bir enerji yolu var ve külliyatta hiç geçmiyordu: **RAPL perf PMU**
(`/sys/bus/event_source/devices/power/`, `energy-pkg`, scale 2⁻³² J) —
**`CAP_PERFMON` ile root'suz** okunabiliyor. Bu, `gud`'un ayrıcalık modelini
doğrudan etkiliyor.

---

## 9. D-Bus arayüzü (Faz 4 taslağı)

Ad `org.gu606ax.Gud` (system bus, `/org/gu606ax/Gud`).

```
org.gu606ax.Platform
  property  Profile            s   salt okuma      ← r1'de yazılabilirdi
  property  Epp                s   salt okuma      ← r1'de yazılabilirdi
  property  EffectiveProfile   s   ttp'den teyitli
  property  GucKaynagi         (sud)  durum, watt, pd_mi
  property  Sahiplik           a{ss}
  method    ProfilUygula(s)    → (s sonuc, s ayrinti)
  method    EppUygula(s)       → (s sonuc, s ayrinti)
  signal    DurumDegisti(a{sv})
  signal    DisaridanDegisti(s alan, s fail)

org.gu606ax.Telemetri   property Sensorler a{sd}         (Faz 5)
org.gu606ax.FanEgrisi   method   EgriUygula(...) → Sonuc (Faz 4)
org.gu606ax.Aura        method   EfektUygula(...)         (Faz 3/6)
org.gu606ax.Ekran       method   HzUygula(u)              (oturum tarafında)
```

### 🆕 Yazılabilir property'ler kaldırıldı — üç gerekçe

1. **`Properties.Set` hiçbir şey döndürmez.** Beş durumlu `Sonuc`'un dört hâli
   (özellikle `YazildiEtkiYok` ve `YazildiEtkiOlculemedi`) property setter ile
   **ifade edilemez** — ki §8 onları projenin varlık sebebi ilan ediyor.
2. **polkit etkileşimli diyaloğu** D-Bus'ın 25 sn varsayılan metot zaman aşımını
   aşabiliyor.
3. `#[zbus(header)]`'ın property setter'da çalıştığı **dokümante değil**.

**Yetki gerektiren her şey metot olur ve `(s sonuc, s ayrinti)` döner.**

polkit modeli **ppd'dir, asusd değil**: **[ÖLÇÜM]** `pacman -Ql asusctl | grep
polkit` boş — asusd hiç polkit politikası kurmuyor, yetkiyi D-Bus grup
politikasına bırakmış. ppd hem `.policy` hem `context="default"` bus politikası
koyuyor. `auth_admin` = `wheel` grubu (`50-default.rules`).

---

## 10. Faz planı

Her fazın **ölçülebilir** bitiş kriteri var. Kriter geçmeden sonraki faza
geçilmez. Kritere ulaşılamıyorsa faz **kapatılır**, ara durumda bırakılmaz.

---

### Faz -1 — Beş ucuz ölçüm · **kod yok** · yarım gün · zorluk: DÜŞÜK

Sonraki her fazın **kapsamını değiştirebilecek** beş soru. Hiçbiri 15 dakikadan
uzun sürmüyor ve hiçbiri yapılmamış.

| # | Ölçüm | Neyi değiştirir |
|---|---|---|
| 1 | `sudo ls -l /sys/kernel/debug/asus-nb-wmi/` — varsa `DSTS(0x00120097)` (dGPU sıcaklığı), `DEVS(0x001200A3, 80)` (PL1) dene | §2 kapsam cümlesi + Faz 6'nın büyüklüğü |
| 2 | `/etc/asusd/asusd_user_ledmodes.ron`'a GU606/19b6 girdisi (ya da önce `BOARD_NAME=GU605M` ortam değişkeniyle asusd) → `busctl get-property xyz.ljones.Asusd /xyz/ljones/aura/19b6_2_4 xyz.ljones.Aura SupportedBasicModes` | Faz 3'ün süresi: 2 saat mi, 2 hafta mı |
| 3 | `sudo pacman -S turbostat` (265 KiB, tek paket — "linux-tools" bir **grup**), `sysctl kernel.perf_event_paranoid=0`, 12×5 s boş + 12×5 s yük penceresiyle **PkgWatt gürültü tabanı**, eşik = 3σ | Faz 6'nın `Uygulandi` deme hakkı |
| 4 | `pwm1_enable=1` + 16 nokta agresif eğri → `acpi_fan/fan1_input` 90 s izle → `2` geri yaz | Faz 4'ün temeli; **hiç denenmedi** (bugün `=2`) |
| 5 | `charge_control_end_threshold`'a **70** yaz, geri oku | GU606 gerçekten 60/80/100 kafesinde mi |

**Betikler yazıldı ve sözdizimi denetimden geçti** (2026-07-31):
`testler/f1-debugfs.sh` … `testler/f5-sarj-limiti.sh`, ortak yardımcılar
`testler/ortak.sh`, çalıştırma sırası ve risk tablosu `testler/OKU-BENI.md`.
Ayrıca `arastirma/08-olcum-harness.md` içindeki 17 protokol dosyası (`gu-load.c`,
`rapl-perf.c`, `gu-harness.py`, `p1`–`p6`) `testler/` altına çıkarıldı; iki C
dosyası derlendi, `rapl-perf` beklendiği gibi **EACCES** verdi (`paranoid=2`) —
K1'in gerekçesinin canlı doğrulaması.

**Bitiş kriteri:** beş sorunun beşi de tarihli olarak `arastirma/20-faz-eksi-1-olcumler.md`
dosyasına yazılmış; her biri için "evet / hayır / bilinmiyor" net.
**Güvenlik:** 1 salt okuma; 2 ve 5 geri alınır; 4'te orijinal 16 eğri değeri +
`pwmN_enable` başta kaydedilip sonda aynen geri yazılıyor, `trap` ile Ctrl-C'de
de geri alınıyor, paket sıcaklığı 90 °C'yi aşarsa test kesiliyor. Yazılan eğri
**agresif** (soğutmayı artırır) — tehlikeli yön hiç denenmiyor.

---

### Faz 1 — **ROG tuşu çalışıyor** · bir akşam · zorluk: DÜŞÜK

*r1'de bu faz yoktu; 13 belgede tuş kelimesi geçmiyordu.*

Tek dosyalık `gu` (prototip fish/python olabilir, Rust'a sonra taşınır):
`gu durum`, `gu profil quiet|balanced|performance|dongu`.

- **Yazma yolu:** ppd `ActiveProfile`, power-saver'a giderken **iki adımlı**
  (önce balanced, sonra power-saver) — yol bağımlılığı ölçüldü.
- **Etki teyidi:** `throttle_thermal_policy` geri okunur. Dönüş değeri **değil**.
- **Bildirim:** `notify-send`/`notify-rust`, `replaces_id` + `transient` +
  `urgency=low`. Metin: *"Sessiz — 60 W USB-C, pil %81"*.
  `replaces_id` olmadan ROG tuşuna üç kez basınca üç bildirim birikir.
- **Kısayol:** `gsettings` ile iki custom-keybinding: **`XF86Launch1` VE
  `XF86Launch3`** → `gu profil dongu` (ROG tuşunun WMI'den mi HID'den mi geldiği
  fiziksel olarak doğrulanmadı; ikisini bağlamanın maliyeti bir satır).
  `XF86Launch4` (Fn+F4) Faz 3'te Aura'ya ayrılır.
- **Kök kodu yok.** `asus-ppd-izle` yerinde kalır ve `gu durum` onun **gerçekten
  işlediğini** test eder (§6.2 sağlık kontrolü).
- Fn+F5 ve Fn+F2/F3 **yakalanamaz** — kernel iki katmanda yutuyor. Sonuçları
  izlenir, tuşlar değil.

**Bitiş kriteri:** ROG tuşuna üç kez basınca quiet → balanced → performance
dönüyor ve `ttp` sırasıyla **2 / 0 / 1** okunuyor; her basışta **tek** bildirim;
kilit ekranından ve suspend/resume'dan sonra hâlâ çalışıyor; `gu profil quiet`
hem 60 W USB-C'de hem pilde `ttp=2` ile teyitli.

#### ✅ **FAZ 1 BİTTİ** `[2026-08-01]`

`gu kisayol kur` → ROG (`XF86Launch1`) profil döngüsü, Fn+F4 (`XF86Launch3`)
Aura döngüsü. Kullanıcı tarafından **fiziksel olarak doğrulandı: tuşlar çalışıyor.**

Kalan iki alt kriter kullanıcı testi bekliyor: suspend/resume sonrası ve **pilde**
`ttp=2` teyidi (60 W USB-C'de doğrulandı).

Yan düzeltme: `gu durum | head` EPIPE'ta **panic ediyordu** (Rust `println!`
broken pipe'ta panikliyor). `SIGPIPE` varsayılana döndürülerek düzeltildi.

#### Faz 1 geliştirme notları

`crates/gu-core` (sysfs · sonuc · guc · ppd · profil · sensor) + `crates/gu-cli`.
Tek dış bağımlılık `zbus 5.18`. `cargo test` **13/13** — içinde §11'in regresyon
assert'leri (toplu düğümde quiet yok, `intel-rapl-mmio` var, nvidia hwmon'u yok).

Ölçülen: `performance → quiet` **6/6**, ortalama ~700 ms, hepsi `ttp=2` teyitli.
Döngü turu 2 → 0 → 1 sırasıyla doğru.

> **🆕 Ölçülmüş yarış koşulu — tek örnekleme yetmiyor.**
> İlk uygulamada teyit sabit 150 ms uykudan sonra **bir kez** örnekleniyordu.
> Aynı geçiş (`performance → quiet`) bir denemede `✘ ETKİ YOK` (ttp=0), bir
> sonrakinde `✔` verdi. Sebep yolun asenkron olması: ppd `power-saver`ı hemen
> kabul ediyor, ama `quiet`i asus-wmi düğümüne yazan **`asus-ppd-izle` köprüsü**
> D-Bus sinyalini bekliyor ve ~400–500 ms sonra yazıyor.
>
> **Kural (§8.2'ye ek):** etki teyidi **yoklamadır**, tek örnekleme değil.
> Hedefe ulaşıldığı anda çık, ulaşılmazsa azami süre sonunda son değeri raporla.
> `bekle_ttp(hedef, 1500)` bunu yapıyor.
>
> Bu bulgu `gud`'un (Faz 4) gerekçesini de güçlendiriyor: quiet'e giden yol bugün
> **üç süreçten** geçiyor (`gu` → ppd → köprü → sysfs). `gud` devraldığında tek
> süreç kalacak ve yarış ortadan kalkacak.

#### Kalan iş — KDE araştırması **tamamlandı**, liste kesinleşti

**Önce iki ölçüm (bugün, Plasma gerekmiyor):**
1. **ROG tuşunun keysym'i.** `xkbcli` bu makinede kurulu (`/usr/bin/xkbcli`).
   `xkbcli interactive-wayland` → tuşa bas → `XF86Launch1` mi `XF86Launch3` mü.
   Şu an ikisi de bağlanacak, ama hangisinin geldiğini bilmek teşhisi kolaylaştırır.
2. **Portal `app_id`.** `.desktop` kurulup GNOME menüsünden başlatıldığında
   `CreateSession` kabul ediliyor mu. Terminalden başlatılan süreçte `app_id` boş
   kalıp reddediliyor → **`dev.gu606ax.Gu.desktop` Faz 3'ten Faz 1'e çekildi.**

**Sonra kod:**
- `ShortcutBackend` trait + **iki** uygulama: `GnomeNativeBackend` (gsettings,
  GNOME'da birincil, `XF86Launch1` **ve** `XF86Launch3` için iki ayrı girdi) ve
  `XdgPortalBackend` (KDE'de birincil, GNOME'da yedek ve geliştirme ortamı).
  `KdeNativeBackend` **yazılmayacak** (§K4b).
  KDE'de profil-döngü kısayolu **kurulmaz** — PowerDevil zaten `Meta+B` sunuyor.
- `Feedback` trait; Faz 1'de yalnız `FdoNotifyFeedback`. Üç ölçülmüş davranış
  farkı koda yazılıyor: `expire_timeout` **GNOME'da tamamen yok sayılıyor**;
  KDE'nin `ExcessNotificationGeneration` kısıtını `replaces_id` **atlatmıyor**;
  KDE'de `urgency=2` bildirimi hiç söndürmüyor → profil değişiminde **asla critical**.
- **İkon adları düzeltildi.** Tasarımda önerilen `battery-profile-powersave-symbolic`
  ve `speedometer-symbolic` **[ÖLÇÜM]** hiçbir temada çözülmüyor; Adwaita'daki
  gerçek adlar `power-profile-{power-saver,balanced,performance}-symbolic` —
  üçü de mevcut. Yedek zincir: kendi ikonumuz → masaüstü adı → metin.
- `gu aura` sarmalayıcısı (`XF86Launch4`).

**Açık:** hızlı ardışık basışta `dongu` güncel `ttp`'yi okuyor — uçuştaki bir
geçiş varken ikinci basış çift ilerletebilir. Kısayol adımında niyet kilidi gerekecek.

---

### Faz 2 — **Güç kaynağı modeli + 60 Hz** · bir gün · zorluk: DÜŞÜK-ORTA

*r1'de ekran hiç yoktu; G-Helper'ın dört otomasyonundan biri bu.*

- Üç durumlu kaynak algılama (§8.3), her kaynağa **hatırlanan** profil.
- `gu ekran 60|max|oto`: **`Ekran` trait + iki arka uç**, seçim D-Bus adı
  yoklamasıyla (§8.2 kural 11), katman **`gu ajan`** (oturum veri yolu; `gud`
  erişemez).
  - **GNOME** — `org.gnome.Mutter.DisplayConfig`, `GetCurrentState` → serial +
    mod kimliği (**birebir dize**), `ApplyMonitorsConfig`.
    ⚠️ **r2'nin "geçici yöntem seçilir ki HDR bozulmasın" cümlesi YARI YANLIŞTI:**
    `method=1` `monitors.xml`'i korur ama **canlı HDR'ı korumaz** —
    `color-mode` ve `rgb-range` **her çağrıda geri gönderilmezse HDR kapanıyor**
    [ÖLÇÜM]. `method=2` kullanılmaz (20 sn modal onay). `MonitorsChanged` dinlenir.
  - **KDE** — `kscreen-doctor -j`, **sayısal** mod kimliği (`WxH@Hz` belirsiz,
    `qRound`'lu). ⚠️ **Çıkış kodu yalancı:** `doctor.cpp` başarısızlıkta bile
    `qApp->exit(0)` çağırıyor — teyit yalnız geri okumadır. Geçici mod **yok**.
  - `Kalicilik` bir çağrı parametresi **değil**, yetenek sorgusu:
    `kalicilik_destegi()` → GNOME `YalnizGecici`, KDE `YalnizKalici`. Eksik olan
    taklit edilmez; geri dönüş açık bir `geri_al()` metodudur.
- Kurallar: PIL → 60 Hz + hatırlanan (varsayılan quiet); AC_ZAYIF → 60/120 Hz +
  balanced (**asla performance**); AC_GUCLU → 240 Hz + hatırlanan.
- Tetikleyici: `systemd --user` servisi, UPower `OnBattery` + `ucsi-source-psy-*`
  değişimi, **2 sn oturma gecikmesi** (G-Helper debounce deseni).

#### Durum `[2026-08-01]` — ekran katmanı **yazıldı, HDR testi geçti**

`gu-core/src/ekran.rs`: `Ekran` trait'i + `MutterEkran` (canlı, doğrulanmış) +
`KScreenEkran` (**kör**, `dogrulanmis() → false` ile işaretli).
`gu ekran durum|60|max` çalışıyor. 20/20 test.

**En kritik regresyon geçti** — 240 → 60 → 240 turunda:
```
ÖNCE   color-mode=1 rgb-range=1 kip=2560x1600@240.000
60 Hz  color-mode=1 rgb-range=1 kip=2560x1600@60.000
SONRA  color-mode=1 rgb-range=1 kip=2560x1600@240.000
```
HDR ve rgb-range korundu. Kod ikisini de `GetCurrentState`'ten okuyup
`ApplyMonitorsConfig`'in monitör `a{sv}`'sine geri yazıyor; yazılmasaydı kapanacaktı.

Panelde aynı çözünürlükte **9 kip** var: 240 · 164,965 · 143,956 · 119,963 ·
119,935 · 89,950 · 60 · 59,987 · 59,972 Hz. Son üçü `qRound`'lu bir uygulamada
aynı sayıya çöker — mHz tamsayı taşımanın sebebi bu.

**VRR kullanıcının bilinçli ayarı** `[kullanıcı teyidi 2026-08-01]` — panelde
`+vrr` varyantı elle seçilmiş, GNOME'un geri dönüşü değil. `en_yakin()` seçerken
`vrr` durumunu eşleştiriyor, yani 60 Hz'e inerken `@60.000+vrr` seçiliyor.
Doğrulandı: 240+vrr → 60+vrr → 240+vrr, `color-mode=1` ve `rgb-range=1` sabit.

#### ✅ Faz 2 kalanı yazıldı — **kurallar yapılandırılabilir**

`gu-core/src/kural.rs` + `gu-cli/src/ajan.rs`. Ajan `systemd --user` altında
(`gu-ajan.service`, `WantedBy=graphical-session.target`), 1 sn yoklama + **2 sn
oturma gecikmesi**. Yoklama seçildi çünkü USB-C güç sözleşmesi yeniden pazarlık
edilince `ucsi-source-psy-*` watt'ı **UPower'a sinyal üretmeden** değişiyor.

> **🆕 Kullanıcı kararı — kurallar koda gömülmez.** İlk uygulamada
> "AC zayıf → 60 Hz + balanced" sabit kuraldı. Kullanıcı bunu reddetti:
> *"AC zayıf 240 Hz kalsın, sadece pilde ekstra güç tasarrufunda 60'a düşsün,
> o da kural olarak değil, arayüzden ben ayarlayayım."*
>
> Sonuç: `~/.config/gu/kurallar` dosyası. Her kaynak için üç alan —
> `hz` (`azami`|`dokunma`|mHz), `hz_sessiz` (etkin profil **Sessiz** iken
> `hz` yerine geçer), `profil` (`hatirla`|`dokunma`|sabit).
> **Faz 5'teki GUI bu dosyayı düzenler, ayrı kopya tutmaz.**
>
> Yeni varsayılanlar hiçbir şey dayatmıyor: üç kaynakta da `hz=azami`,
> `profil=hatirla`; tek istisna `pil.hz_sessiz=60000`.
> `gu kural` listeler, `gu kural pil.hz_sessiz=60000` yazar,
> `gu kural --sifirla` sıfırlar.

⚠️ **Öğrenme kirlenebiliyor.** Ajan, profil değişimini kullanıcı tercihi sayıp
hatırlıyor; geliştirme sırasında koşulan `gu profil performance` testleri
`ac_zayif → performance` diye öğrenildi. Kendi yazımını 6 sn'lik pencereyle
ayırıyor ama **dışarıdan gelen betikleri ayıramıyor**. Faz 5'te GUI'den
"bu kaynağı unut" düğmesi gerekecek.

**Bitiş kriteri:** fiş tak/çek 10/10'da hem Hz hem profil doğru; 60 W USB-C
takılıyken profil `performance` **olmuyor** (§0'daki canlı hata kapanıyor);
`gu durum` kaynağı **watt** olarak yazıyor; HDR geçişi hayatta kalıyor
(`monitors.xml` içinde `colormode` hâlâ `bt2100`); 240→60 Hz geçişinde ekran
kararmıyor.
⚠️ **İlk denemeden önce `~/.config/monitors.xml` yedeklenir.**

---

### Faz 3 — **Aura'yı veri dosyasıyla geri aç** · 2 saat, KATI ZAMAN KUTUSU · zorluk: DÜŞÜK

1. Dosyasız ön test: `BOARD_NAME=GU605M` ile asusd → `SupportedBasicModes`
   değişiyor mu.
2. Tutuyorsa `/etc/asusd/asusd_user_ledmodes.ron`:
   `device_name: "GU606", product_id: "19b6", basic_modes: [Static, Breathe,
   RainbowCycle, RainbowWave, Pulse], advanced_type: Zoned([SingleZone])`.
   `layout_name` için iki aday: `ga401q` ve ikilide görünen `GU605_2025`.
3. `systemctl restart asusd`, dokuz efekti tek tek dene, **gözle** doğrula.

⚠️ Düzenlenecek dosya **`aura_19b6.ron` DEĞİL** — onu asusd her açılışta üstüne
yazıyor (`config_loaded.builtins = config_init.builtins`). Daha önce yanlış dosya
düzenlenip "çalışmıyor" sonucuna varılmıştı.

Sonuç ne olursa olsun `gu aura <efekt>` / `gu aura dongu` asusd D-Bus'ını
(`/xyz/ljones/aura/19b6_2_4`) sarmalar ve `XF86Launch4`'e bağlanır.

**Bitiş kriteri:** en az üç efekt LED'lerde **gözle** değişiyor ve
`SupportedBasicModes` artık `[0]` değil.
**İki saatte olmazsa faz KAPATILIR**, `asusctl aura effect static -c RENK`
yeterli kabul edilir, iş Faz 6'ya devredilir. Ara durumda bırakılmaz.

---

### Faz 4 — **Yük altında sessizlik: fan eğrisi + `gud`'un doğuşu** · 2–3 gün · zorluk: ORTA-YÜKSEK

İlk kez kalıcı root gerekiyor ve **gerekçesi somut**: kernel
`throttle_thermal_policy_write()` sonunda `custom_fan_curves[*].enabled = false`
yapıyor — eğri her profil değişiminde sessizce düşüyor ve bunu ancak **sürekli
nöbet tutan** bir şey düzeltebilir.

`gud` (system daemon, zbus 5.18) üç iş yapar:

**(a) Fan eğrisi.** Profil başına **doğrulanmış hazır eğri** (editör değil,
bkz. §12). Protokol:
```
16 değer yaz (ceil kafesi)  →  EN SONDA pwmN_enable=1  →  acpi_fan1'den ETKİ doğrula
```
Hata **yutulmaz** (asusctl'in `write_to_device()` hatası). Her profil
değişiminden sonra `pwmN_enable=1` **tekrar yazılır**. asusctl 6.3.11'in
`reapply_ppt()` dersi: **önce fan eğrisi, sonra güç değerleri**.
Güvenlik kuralı `(T−70)×1,2` asgari duty **UI'a değil YAZMA YOLUNA** konur —
G-Helper'ın hatası tam burada (kural yalnız grafik sürüklemede, `Fans.cs:1456/1554`;
CLI/D-Bus'tan gelen eğri korumasız).

**(b) Nöbet.** `/sys/firmware/acpi/platform_profile` üzerinde `poll(POLLPRI)`.
- Bu, dört yazma yolunun (sınıf düğümü, toplu düğüm, Fn tuşu, `ttp`) dördünde de
  uyandırılan **tek** düğüm. **Sınıf düğümünün kendi `profile` attribute'unu
  izleme:** `profile_store()` kendi attribute'unu `sysfs_notify` **etmiyor** —
  yani quiet yazan her yolu kaçırırsın.
- ⚠️ **Taze fd'de OKUMADAN poll edilirse `POLLPRI|POLLERR` anında ve sürekli
  dönüyor** ([ÖLÇÜM]: 6 attribute × 3 poll) → %100 CPU busy-loop. **EOF'a kadar
  oku, sonra poll.** `POLLIN` izlenmez (sysfs `DEFAULT_POLLMASK` ile daima hazır).
- Toplu düğümün **değeri kullanılmaz** (§8.2 kural 6), yalnız tetikleyici.
- **EPP hiç notify etmiyor** (CIKARIM) → ayrıca 10 sn periyodik geri okuma.

**(c) EPP** profilden bağımsız, geri okumalı.

**Devralma:** `asus-ppd-izle` + `asus-profil-oto` + udev kuralı emekliye ayrılır;
Faz 1–2'nin oturum tarafı `gud`'a D-Bus ile bağlanır. `asusd` ve `supergfxd`
**yaşamaya devam eder**.

**Bitiş kriteri:**
1. **Reboot sonrası** `systemctl is-active gud` yeşil (elle başlatma sayılmaz —
   2026-07-30 tuzağı).
2. ROG tuşuyla profil değiştirildikten sonra `pwm1_enable` **hâlâ 1**.
3. Sessiz ile agresif eğri arasında `acpi_fan/fan1_input` farkı **≥ 8 RPM**,
   **≥ 90 s** pencerede, 3 tekrarın medyanı.
4. `gu izle` 10 dakika **%0 CPU** (busy-loop tuzağının tek gözlemlenebilir kanıtı).
5. **Sertleştirme açıkken** profil yazımı + udev olayı + hidraw açma testi geçiyor.
6. ⛔ **"Aynı eğri 10 kez yazılıp okunduğunda sapma sıfır" kriteri SİLİNDİ** —
   geri okuma sürücü cache'inden geliyor, koşulsuz geçer, hiçbir şey test etmez.

---

### ✅ Faz 5 — GUI · **yazıldı** `[2026-08-01]`

`gui/gu-gui.py` (GTK4 4.22 + libadwaita 1.9). Altı bölüm: Durum · Güç profili ·
Ekran · **Klavye aydınlatma** (efekt, renk, ikinci renk, hız, parlaklık) ·
**Otomasyon kuralları** · Donanım tuşları. `dev.gu606ax.Gu.desktop` ile
uygulama menüsünde. Kurulum tek komut: `./kur.sh`.

**Katman sözleşmesi:** GUI donanıma dokunmaz. Tüm okuma `gu json`'dan (16 ms),
tüm yazma `gu <komut>`'tan. Faz 4'te `gud` gelip CLI D-Bus istemcisine
dönüştüğünde Python tarafında tek satır değişmez.

**Aura genişletildi** — `LedModeData` (`(uu(yyy)(yyy)ss)`) üzerinden renk, ikinci
renk, hız, yön; `Brightness` 0–3. İki ölçülmüş tuzak koda yazıldı:
1. **Yazarken mod alanı da gidiyor** → rengi değiştirmek için önce oku, sonra
   geri yaz; yoksa efekt sıfırlanır.
2. **Geri okuma asenkron.** `set_property` hemen dönüyor ama `LedModeData` bir
   süre eski değeri veriyor. Tek örnekleme `✘ ETKİ YOK` yanılgısı üretti —
   oysa klavye çoktan değişmişti. `efekt_ayarla_dogrula()` hedefe ulaşana kadar
   yokluyor. Profil tarafındaki yarışın Aura hâli; **üçüncü kez** aynı desen.

⚠️ **Teşhis dersi.** "Sabit'ten Nefes'e geçince donuyor" hatasını akıl yürüterek
`set_model` → gecikmeli `notify::selected` → sonsuz döngü diye teşhis ettim ve
düzeltme yazdım. Sonra mekanizmayı **ölçtüm**: sinyal gecikmiyor, teşhis yanlıştı.
Gerçek sebep, kurulum betiğinin eskisini öldürüp yenisini 1 sn sonra başlatması
ve yeni örneğin `Failed to register: NoReply` ile yarı ölü kalmasıydı.
Yazılan guard'lar zararsız ve faydalı ama **hatayı onlar çözmedi**.
§8'in "değeri değil etkiyi doğrula" kuralı burada da geçerliymiş: bir teşhis de
doğrulanmadan uygulanmamalı.

### Faz 5 — özgün plan (referans)

Tek pencere, altı bölüm: kaynak durumu (**watt dahil**), profil + hatırlanan
eşleme, tazeleme hızı, şarj sınırı (Faz -1.5'in cevabına göre 60/80/100 ya da
serbest), Aura, hazır fan eğrisi seçimi.

Telemetri: CPU sıcaklığı (`coretemp`), iki fan RPM (**`acpi_fan`**'dan),
pil watt = `current_now × voltage_now / 1e12`, pil sağlığı
`charge_full / charge_full_design`.

**dGPU:** yalnız `runtime_status` + kartı tutan süreç adları. **Sıcaklık YOK**
(NVML kartı uyandırır; kart bu gece `suspended` ve toplam sürenin ~%92'si askıda).
Kullanıcı açıkça isterse "uyandır ve oku" düğmesi — sessiz yoklama asla.

**Tepsi ikonu:** `ksni` ile, **varsayılan kapalı** (§4 Ç6 — karar §K4'te tersine
döndü). Watcher yoksa GUI tek satırlık `pacman` önerisi gösterir, sessizce
kırılmaz.

**Portal istemcisi `gu ajan`'da** — GUI'de değil, `gud`'da da değil. Üç katmanlı
gerekçe: portal **oturum** veri yolunda yaşıyor (root daemon erişemez), kısayol
kaydı **yalnız kaydı yapan süreç yaşarken** çalışıyor (GUI kapanıyor), ve ajan
zaten Faz 2'nin Hz otomasyonu için sürekli açık. **`.desktop` zorunlu ve Faz 1'e
çekildi** (`Registry.Register` app_id'nin `.desktop` basename'iyle eşleşmesini
şart koşuyor; her yerde `dev.gu606ax.Gu`).

Renk şeması `org.freedesktop.portal.Settings`'ten okunur, `gsettings`'ten **değil** —
tek kod iki masaüstünde çalışsın diye.

**Bitiş kriteri:** ekranda görünen her sayı geri okunmuş (niyet değil);
GUI **kapalıyken** tüm otomasyon çalışmaya devam ediyor; telemetri paneli
10 dakika açık kalınca `runtime_suspended_time` **artmaya devam ediyor**
(yani kartı uyandırmıyor).

---

### Faz 6 — **Güç kolları: RAPL + TCC + uncore** (+ debugfs PPT) · zorluk: YÜKSEK

**Faz -1.3 yapılmadan başlanamaz** — eşik yoksa hiçbir kol `Uygulandi` diyemez.

- **RAPL üç senaryo:** yalnız `intel-rapl:*`, yalnız `intel-rapl-mmio:*`, ikisi
  birden. Kısıt indeksi `constraint_N_name` ile. Pencere **≥ 60 s** (τ=27,98 s).
- **Adaptör kaydedilir** — 60 W'ta 110 W'lık PL testi anlamsız.
- **Yeni kollar** (külliyatta hiç geçmiyordu): `intel_uncore_frequency`
  (`package_00_die_00`, 400 MHz–4,3 GHz, yazılabilir) ve **TCC Offset**
  (`cooling_device{type='TCC Offset'}/cur_state`, şu an 3, max 127) — gerçek bir
  "sessizlik" kolu olabilir.
- **Faz -1.1 debugfs'i doğruladıysa** buraya PPT (`0x001200A3` PL1_SPL,
  `0x001200A0` PL2_SPPT), `nv_tgp` (`0x00120098`), `nv_dynamic_boost`,
  `nv_temp_target` eklenir — hepsi tek dword, debugfs'in 2 dword sınırına sığar.
  ⚠️ `wmi_debugfs` **ayrı ve opsiyonel** bir arka uç katmanı olur; açılışta
  yeteneği probe edilir, yoksa özellikler sessizce gizlenir. Ana yola bağımlılık
  **kurulmaz** (debugfs API garantisi yok, `dev_id`/`ctrl_param` global durum →
  mutex şart, `devs` dosyası **okunduğunda** yazma gerçekleşiyor).
- **asusd'nin PPT yolu denenmez** (varsayım 19).
- Faz -1.1'de eski `asus-nb-wmi/ppt_*` düğümlerinin birimi de taranır
  (değerler 5/5/5/5/75 — watt olamaz).

**Bitiş kriteri:** her kol için A/B/A koşulmuş ve karar **ölçülmüş** bir eşiğe
dayanıyor. Etkisiz çıkan kol kalıcı "bu makinede etkisiz" işaretlenir ve UI'da
**gösterilmez**.

---

### Faz 7 — **Sahiplik / ppd devralma** · varsayılan KAPALI · zorluk: ORTA

`Sahiplik` property'si + isteğe bağlı ppd bus adı devralma (§6.2 Durum B).
GNOME davranışına bağımlı olduğu için **regresyon testli**: her GNOME
yükseltmesinde `gresource extract /usr/lib/gnome-shell/libshell-*.so
/org/gnome/shell/ui/status/powerProfiles.js` ile yeniden çıkarıp karşılaştır.

**Bitiş kriteri:** `gu sahiplik` her alan için doğru sahibi raporluyor; devralma
açılıp kapatılabiliyor ve GNOME güç kipi düğmesi **iki durumda da görünür
kalıyor**; kurtarma komutu (`systemctl unmask --now power-profiles-daemon`)
hem README'de hem `gu kurtarma` alt komutunda.

---

### Faz 8 — **Yalnız gerekirse** · zorluk: YÜKSEK, süre belirsiz

**(a) Aura hidraw** — Faz 3 başarısızsa. `rog_aura` git bağımlılığı (§5.2) +
kendi yazacağın küçük kısım: 64 bayt sıfır dolgu (asusd'de, crate'te değil),
**rapor kimliğine göre dallanma** — `0x5A` için `HIDIOCSFEATURE` **zorunlu**
(bu cihazda interrupt OUT endpoint **yok**, yalnız `ep_81` IN; `0x5A`'nın OUTPUT
karşılığı hiç tanımlı değil), `0x5D` için `write()` de geçer. Rapor boyları
(`0x5A`=62, `0x5D`=127) **sabit kodlanmaz**, `report_descriptor`'dan çıkarılır.
Önce **AuraProbe** (`5d b9` → `5d 'ASUS Tech.Inc.'` → `5d 05 20 31 00 20` →
GET_FEATURE) ile donanımın **kendi** yetenek tablosunu oku. `0xBC` **hiç
denenmez**. `0xB4` (APPLY) flash yazımı → animasyonda asla her karede; GUI'de
"Uygula" ve "Kalıcı yap" iki ayrı eylem.
udev: **`TAG+="uaccess"`**, ⛔ asla `MODE=0666` (`0x5D` INPUT klavye raporlarını
da okunabilir yapar = keylogger yüzeyi; `g-helper-linux`'un `90-ghelper.rules`'ı
tam bunu yapıyor).
asusd cihazı **exclusive açmıyor** — kavga yalnız boot/reload/resume anlarında;
logind `PrepareForSleep(false)` dinlenip ~1 sn sonra yeniden uygulanır.

**(b) GPU kurtarma** — MUX'a **girilmez**; yalnız boot-time emniyet ağı
(`gpu_mux_mode==0` + `/dev/nvidia*` yok → 30 sn sonra hibride dön + reboot) ve
kalıcı bir GRUB kurtarma girdisi. G-Helper'ın "M4'e 3 sn bas" kısayolundan daha
güvenilir, çünkü ekran gerektirmez.

**(c) Upstream yamalar** — kod yazmadan kod siliyorlar, paralel yürütülür:
1. **`asus-wmi`'ye `hidden_choices`** (~10 satır). Kernel 6.15'ten beri var
   (commit `778b94d7ac17`), gerekçesi aynen *"one driver uses low-power but
   another uses quiet ... neither is exported"*; `amd-pmf` kullanıyor, `asus-wmi`
   kullanmıyor. **Girerse Faz 7'nin devralması zorunlu olmaktan çıkar.**
2. `asus-armoury.h` `power_limits[]` tablosuna GU606AX DMI girdisi (~26 satır;
   FX517ZR yaması birebir şablon) → `ppt_*` + `nv_tgp` + `nv_dynamic_boost` +
   `nv_temp_target` ENODEV'den çıkar.
3. asusctl'e GU606AX `aura_support.ron` kaydı.
4. `rog-platform`'da `pp_path`i `/sys/class/platform-profile/<name=asus-wmi>`'ye
   çevirmek → asusd de quiet'e ulaşır.

**(d) Gerçek GNOME OSD'si** — isteğe bağlı Shell uzantısı.

---

## 11. Regresyon: donanım gerçekleri test paketi

r1 §7'nin assert'lerinin **üçü kusurluydu** ve bugün bilinen yanlışları kalıcı
test hâline getirecekti. Düzeltilmiş liste:

**Korunanlar**
- `asus-wmi` sınıf düğümünde `quiet` **var** *(toplu düğümdeki yokluğu artık
  ayrı bir assert — `hidden_choices` yaması girerse **patlaması gereken** test)*
- `ACAD` `type=Mains`; **ve** `ucsi-source-psy-*` watt'ı ayrıca kaydedilir

**Düzeltilenler**
- ~~`ppt_pl1_spl` ENODEV~~ → **`asus-armoury` yolunda ENODEV, `asus-nb-wmi`
  platform düğümünde mevcut ve mod 644**
- ~~dGPU sıcaklık sensörü yok~~ → **hwmon'da yok, NVML'de var**
- ~~`gpu_mux_mode` yazması etkisiz~~ → **platform düğümü için ölçüldü;
  `asus-armoury` yolu (+ `pending_reboot`) hiç test edilmedi** → assert değil,
  açık soru

**Yeni assert'ler**
- `intel-rapl-mmio:0` bölgesi **var** (altı powercap bölgesi)
- PL1 `time_window_us` ≈ 28 s (`constraint_0`)
- `acpi_fan/fan1_input` ile `asus/fan1_input` arasındaki `floor(·/100)·100` ilişkisi
- `journalctl -k` içinde `"locked by BIOS"` satırı **yok** (RAPL kilitli değil)
- TCC offset iki yolun (`cooling_device`, `tcc_offset_degree_celsius`) değeri **eşit**
- `pwmN_enable` semantiği: 1=özel, 2=firmware (hwmon ABI ile uyumlu)
- ppd sürümü (0.30) — Faz 1'in iki adımlı hilesi bu sürümün iç davranışına bağlı
- kernel sürümü — **7.2'de `charge_control_end_threshold` boot'ta zorla 100'e
  yazılıyor** (commit `78bf392ba77d`, 2026-07-10); 7.1'de kernel EC'ye dokunmuyor.
  gud şarj limitini yönetecekse her boot'ta yeniden dayatmalı ve bu farkı
  `GeriAlindi` ile **karıştırmamalı**

**Kural:** kernel/asusctl güncellemesi bir varsayımı bozduğunda uygulama değil
**test** patlar. Her boot'ta ve her güncellemeden sonra çalıştırılır.

---

## 12. Reddedilenler — yapılmayacaklar ve neden

| ne | neden |
|---|---|
| **PPT/TDP'yi asusd üzerinden ayarlamak** | asusd'nin `Tuning.enabled`'ını açan `ppt_enabled` özniteliği mainline'da **hiç yok**. D-Bus başarılı döner, sysfs'e inmez. Kernel yaması yapılsa bile bu yol çalışmaz |
| **MUX / Ultimate modu** | İki bağımsız engelden ikincisi çözülmedi (EDID kaldırıldı, mod listesi geri geldi, ekran yine karanlık). Fayda kurgusal, risk gerçek. Yapılacak tek şey **kurtarma** (Faz 8b) |
| **Kendi GPU mod değiştirme kodum** | supergfxd'nin `StagedAction` zinciri çalışıyor ve MPL-2.0; asusd 6.3.9 entegrasyonu tamamen çıkarıp GPU yazımlarını kapanışa kuyruğa aldı. Yılda iki kez değişen bir mod için ekosistemin en riskli kodunu yeniden yazmak kötü takas |
| **`rog_platform` / `rog_profiles` bağımlılığı** | +26 crate, `pp_path` sabit, `write_to_device()` hatayı yutuyor (§4 Ç5) |
| **GPL projelerden kod kopyalamak** | Tek fonksiyon bile projeyi GPL'e çeker (§5.3) |
| **`powercap` crate'i** | Yalnız okuma, MMIO yok, 2022'den beri güncellenmemiş |
| ~~Tepsi (SNI) ikonu~~ → **yalnız** Python/libayatana yolu ve `tray-icon` crate'i | `ksni` reddedilmedi (§4 Ç6). Reddedilen: GTK4 uygulamasına ikinci toolkit sokan libayatana yolu |
| **`KdeNativeBackend` (kglobalaccel)** | Dört doğrulanmamış varsayım, dördü de **sessiz** başarısızlık üretiyor. Portal aynı işi iki masaüstünde tek kodla yapıyor (§K4b) |
| **Ekran soyutlamasında `Kalicilik` taklidi** | GNOME yalnız geçici, KDE yalnız kalıcı mod sunuyor. Eksik olanı taklit etmek yerine `kalicilik_destegi()` yetenek sorgusu + açık `geri_al()` |
| **`XDG_CURRENT_DESKTOP` ile masaüstü tespiti** | Ortam değişkeni yalan söyleyebilir. Tespit **D-Bus adı yoklamasıyla** yapılır (§8.2 kural 11) |
| **Kendi OSD penceresi** | `ShowOSD` allow-list ile kapalı; `libmutter-18`'de layer-shell yok; `gtk4-layer-shell` kurulu değil |
| **`HoldProfile` ile kullanıcıya kilit** | Mekanizma bunu yapamaz (§1 varsayım 4) |
| **ppd'yi bus adını almadan mask etmek** | GNOME güç kipi düğmesi **yok olur** (§6.2 Durum C) |
| **`Conflicts=asusd.service`** | Kademeli devralma tezini bir satırda iptal eder |
| **Parlaklık / ses / mikrofon / klavye ışığı parlaklığı için UI** | Hepsi zaten çalışıyor ve GNOME tarafından tüketiliyor; mutter zaten `Backlight` property'si sunuyor. İkinci bir kaydırac iki doğruluk kaynağı yaratır |
| **dGPU sıcaklığını sessizce yoklamak** | NVML kartı uyandırır; kart sürenin %92'si askıda. Panel, göstermeye çalıştığı sorunun kendisi olur |
| **Fan eğrisi GUI editörü (ilk sürümde)** | Alanda dört ölçülmüş mayın var (ters `pwmN_enable`, profil değişiminde sessiz kapanma, cache'ten geri okuma, yanlış kafes yönü). Yerine profil başına 2–3 **hazır, bir kez doğrulanmış** eğri. Editör ancak kullanıcı hazır eğrilerden şikâyet ederse |
| **`EVIOCGRAB`** | Grab yapan süreç çökerse kullanıcı klavyesiz kalır. Kod incelemesinde "hayır" kriteri |
| **`gud` içinde evdev okuyucu (şimdilik)** | Üç somut tetikleyiciden biri olmadan eklenmez: uzun basma gerekirse, oturum dışında tuş gerekirse, GNOME dışına taşınırsa |
| **`gud`'un sistem `sysctl`'ini değiştirmesi** | `perf_event_paranoid` yalnız test harness'inde, kullanıcının kendi komutuyla |
| **`gud`'un başka daemon'ı durdurması** | Kademeli devralma stratejisi bunu yasaklıyor |

---

## 13. Açık uçlar ve nasıl kapatılacağı

| # | Açık uç | Kapatma yöntemi | Ne zaman |
|---|---|---|---|
| 1 | **debugfs raw WMI var mı?** §2'nin kapsam cümlesi buna bağlı | `sudo ls -l /sys/kernel/debug/asus-nb-wmi/` | **Faz -1.1** |
| 2 | **`asusd_user_ledmodes.ron` işe yarıyor mu?** `layout_name` `ga401q` mi `GU605_2025` mi | Dosyayı yaz, asusd restart, `SupportedBasicModes` oku, gözle bak | **Faz -1.2** |
| 3 | **PkgWatt gürültü tabanı** — üç eşik belirlenmedi | turbostat kur + `perf_event_paranoid=0` + 12×5 s pencere | **Faz -1.3** |
| 4 | **`pwmN_enable=1` bu makinede ne yapıyor?** Hiç denenmedi | Faz -1.4 protokolü, geri dönüş komutu hazırda | **Faz -1.4** |
| 5 | **Şarj limiti granülaritesi** — 70 tutuyor mu | 70 yaz, geri oku | **Faz -1.5** |
| 6 | **Fn+F5 bugün ne yapıyor?** Toplu düğüm `custom` değilse `platform_profile_cycle()` çalışabilir | Tuşa bas, `ttp` izle | Faz 1 |
| 7 | **ROG tuşu WMI'den mi HID'den mi?** | Faz 1'de ikisi de bağlanıyor → risk sıfır; `showkey`/`xkbcli` ile kesinleşir | Faz 1 |
| 8 | **`asus-nb-wmi/ppt_*` düğümlerinin birimi** (5, 5, 5, 5, 75) | Kabul edilen değer kümesi taraması + RAPL/turbostat ile karşılaştırma | Faz 6 |
| 9 | **MSR ve MMIO RAPL nasıl hakem ediliyor?** Hiçbir kaynak belgelemiyor | Altı senaryolu ampirik protokol | Faz 6 |
| 10 | **`hwmon6/pwm2_enable = 0`** — iki hwmon'un `pwmN_enable`'ları farklı şeyler, 0'ın anlamı bilinmiyor | Kernel kaynağı + ölçüm | Faz 4 |
| 11 | **D-Bus ad alanı** `org.gu606ax` geçici | Alan adı alınırsa değişir | Faz 4'ten önce |
| 12 | **`gud` root kalmalı mı?** RAPL için `CAP_PERFMON` yetiyor (perf PMU); `energy_uj` ve `msr` gerekmiyor | Faz 6'da capability seti ölçülür | Faz 6 |
| 13 | **D3cold arızası kalktı mı?** Belgeler "kural taşıyıcı" diyordu; bugün kural **yok** ve kart D3cold'a iniyor | Uzun süreli izleme: `journalctl -k \| grep "not ready.*giving up"`, kapak, suspend döngüleri, Electron uygulamaları açıkken | sürekli |
| 14 | **GNOME 51'de `powerProfiles.js` değişiyor mu?** | Her yükseltmede `gresource extract` + karşılaştır (regresyon testi) | Faz 7 |
| 15 | **`turbostat` kalıcı olarak kurulacak mı, `perf_event_paranoid` düşürülecek mi?** | **Kullanıcı kararı** — reddedilirse hiçbir CPU güç kolu ömür boyu `Uygulandi` diyemez ve Faz 6 kalıcı `YazildiEtkiOlculemedi` üretir | Faz -1 |

---

## 14. Bir sayfada: ne değişti

1. **Faz sırası tersine döndü.** Eskiden Faz 0 = CLI (mevcut betiklerin Rust'a
   çevrilmesi, sıfır yeni yetenek). Şimdi Faz -1 = beş ölçüm, Faz 1 = **ROG tuşu
   çalışıyor**, Faz 2 = güç kaynağı + 60 Hz. Daemon Faz 4'te doğuyor.
2. **`gud` ertelendi, gerekçesi somutlaştı.** Doğum tetikleyicisi: profil
   değişiminden sonra fan eğrisini yeniden etkinleştirme ihtiyacı.
3. **Üç yeni alan girdi:** donanım tuşları, ekran tazeleme hızı, ölçüm harness'i.
   Üçü de 13 belgede sıfır satırdı.
4. **Beş teknik varsayım tersine döndü:** `pwmN_enable`, fan kafesi (`ceil`),
   `HoldProfile`, Aura'nın "donanım sınırı", debugfs tavanı.
5. **`Sonuc` beş durumlu oldu.** `YazildiEtkiOlculemedi` olmadan uygulama kendi
   sözleşmesini yalan söyler.
6. **Lisans ve yeniden kullanım bölümü eklendi** — r1'de hiç yoktu, ödünç alma
   stratejisinin tek gerçek duvarı.

---

*Bu taslak `00-STRATEJI.md` r1'in yerine geçmek üzere yazıldı. Onaylanırsa
`00-STRATEJI.md` olarak taşınır ve r1 `arastirma/00-STRATEJI-r1.md` olarak
arşivlenir.*
