# GU606AX kontrol uygulaması — strateji

**Makine:** ASUS ROG Zephyrus G16 GU606AX · CachyOS · GNOME/Wayland · fish
**Ölçüm tabanı:** `~/Masaüstü/GU606AX/GU606AX-UYGULAMA/` — bu belgenin dayandığı
her donanım iddiası orada ölçülmüş halde duruyor. **Buraya gerçek kopyalama;
oraya referans ver.** İkisi çatışırsa ölçüm haklıdır.

Karar tarihi: 2026-07-31.

---

## 0. Hedef ve hedef olmayan

**Hedef:** çekirdeğin açtığı her kolu doğru, çakışmasız ve doğrulanmış biçimde
kullanan tek bir sahip.

**Hedef değil:** G-Helper paritesi. Windows'taki serbest DEVS/DSTS çağrısının
Linux'ta karşılığı yok; G-Helper'ın 63 device ID'sinin 25'i bu BIOS'ta gerçek
ama userspace'ten ulaşılamıyor (`FanHysteresis`, `CORES_*`, `GPU_POWER`).
Bunlar ancak out-of-tree modül ya da upstream yamayla açılır — kapsam dışı.

---

## 1. Ana tez: sahiplik

Bugün aynı düğümlere yazan beş şey var:

```
asusd · power-profiles-daemon · supergfxd · asus-ppd-izle · asus-profil-oto(udev)
```

Belgelenmiş tuzakların çoğu (2, 3b, 7) tek kök sebebin belirtisi: **sahip yok,
son yazan kazanıyor, son yazanın kim olduğu asenkron.**

Üç ölçülmüş gerçek mimariyi tek başına belirliyor:

| Ölçülen gerçek | Zorladığı tasarım |
|---|---|
| Quiet yalnız sysfs'ten; EPP ve RAPL asusd'de yok; Aura yalnız hidraw | root yetkisi zaten şart → **kendi ayrıcalıklı süreci** |
| ppd `HoldProfile` yalnız uzun ömürlü D-Bus bağlantısında yaşıyor | **arka planda duran daemon** şart, tek seferlik CLI yetmez |
| "Yazma tuttu, sonra bozuldu" (tuzak 3b) | yaz-unut yasak → **geri oku + yeniden dayat** döngüsü |

### Şekil

```
  GUI (Python/GTK4)  ─┐
  gu (CLI)           ─┼─→ D-Bus + polkit ─→ gud (system daemon, root)
  otomasyon kuralları─┘                        ├─ sysfs / hwmon   (name ile çöz)
                                               ├─ hidraw          (Aura)
                                               └─ ppd/asusd izle + HoldProfile
```

Tüm karar, doğrulama ve nöbet `gud`'da. GUI ince istemci — kapalıyken de profil
doğru kalır. Bugün `asus-profil-oto`'nun yaptığı iş daemon'un içine girer.

---

## 2. Yığın

| katman | seçim | sebep |
|---|---|---|
| çekirdek + daemon | **Rust** (`gu-core`, `gud`) | hidraw/ioctl, zamanlama, tek binary dağıtım; `rog-aura` crate'i Faz 4 için birebir referans |
| D-Bus | `zbus` | daemon tarafı sunucu, istemci tarafı kod üretimi |
| CLI | **Rust** (`gu`) | Faz 0'da daemon'suz da çalışır |
| GUI | **Python + PyGObject** (GTK4 + libadwaita) | ikisi de kurulu, hızlı iterasyon; D-Bus sınırı iki dili zaten ayırıyor |

GJS yerine Python: ekosistem geniş, `dbus-python` kurulu, GUI dışı yardımcı
betikler de aynı dilde kalır.

---

## 3. Depo düzeni

```
~/Projeler/gu606ax/            (git, dal: ana)
  00-STRATEJI.md               bu belge
  Cargo.toml                   workspace
  crates/
    gu-core/                   düğüm çözme, yaz-doğrula, hwmon, pil, hidraw
    gu-cli/                    `gu` — Faz 0'ın tek çıktısı
    gud/                       system daemon + D-Bus arayüzü
  gui/                         Python + PyGObject            (Faz 2)
  paket/                       systemd unit, polkit policy, udev kuralları
  testler/                     donanım gerçekleri regresyon paketi
```

Belgeler `~/Masaüstü/GU606AX/` altında kalır, buraya taşınmaz.

---

## 4. Çekirdek sözleşme — `gu-core`

Bu makinede yazmanın dört ayrı sonucu var. Tip sistemi bunu görmezden gelmemeli:

```rust
enum Sonuc {
    Uygulandi,                    // yazıldı, geri okundu, ETKİ doğrulandı
    YazildiEtkiYok,               // değer tuttu ama etki yok (gpu_mux_mode, RAPL)
    Reddedildi(i32),              // errno — ENOTSUP 95, ENODEV 19
    GeriAlindi { fail: String },  // yazıldı, sonra başkası ezdi (tuzak 3b)
}
```

`GeriAlindi` bu projenin ayırt edici parçası: her yazımdan sonra +250 ms ve
+2 s'de yeniden okunur; değiştiyse **kimin ezdiği** raporlanır. `asus-profil-oto`
aylarca yanlış çalıştı çünkü niyeti günlüğe basıyordu, geri okumayı değil.

Değişmez dört kural (belgelerden, kod da uymak zorunda):

1. Düğümü her erişimde `name` ile çöz — `platform-profile-N` ve `hwmonN` aynı
   oturumda yer değiştiriyor. **Index önbelleğe alınmaz.**
2. ppd/asusd önce, sen sonra yaz.
3. EPP profilden **bağımsız** uygulanır — biri patlarsa diğeri yine geçer.
4. Değeri değil **etkiyi** doğrula (profil için: `throttle_thermal_policy` 0/1/2).

Ek: fan duty'si yazmadan önce `floor(yüzde × 255 / 100)` kafesine oturtulur;
AC durumu `type=Mains` ile filtrelenir (USB-C kaynakları da `online=1` diyor);
GPU yoklaması `nvidia-smi` kullanmaz, PCI adresi vendor `0x10de` ile taranır.

---

## 5. D-Bus arayüzü (Faz 1 taslağı)

Ad `org.gu606ax.Gud` (system bus, `/org/gu606ax/Gud`) — alan adı alınırsa değişir.

```
org.gu606ax.Platform
  property  Profile            s   quiet|balanced|performance   yazılabilir
  property  Epp                s                                yazılabilir
  property  EffectiveProfile   s   ttp'den teyitli, salt okuma
  property  AcOnline           b
  property  Sahiplik           a{ss}  alan → sahip (profile=gud, gpu=supergfxd)
  method    Uygula(s profil) → (s sonuc, s ayrinti)
  signal    DurumDegisti(a{sv})

org.gu606ax.Telemetri     (Faz 2)   property Sensorler a{sd}
org.gu606ax.FanEgrisi     (Faz 3)
org.gu606ax.Aura          (Faz 4)
```

`Sahiplik` özelliği kademeli devralmanın görünür yüzü: hangi alanı kimin yönettiği
her an sorgulanabilir. Devralınmamış alana `gud` **yazmaz**.

---

## 6. Faz planı

Her fazın bitiş kriteri var. Kriter geçmeden sonraki faza geçilmez.

### Faz 0 — çekirdek + `gu` CLI (GUI yok, daemon yok)
`gu durum`, `gu profil quiet|balanced|performance`, `gu epp <deger>`, `gu pil`.
`Sonuc` enum'u tam çalışır — `GeriAlindi` dahil.
**Bitti kriteri:** `gu durum` çıktısı `durum.sh` ile birebir tutuyor; `gu profil
quiet` hem pilde hem AC'de `ttp=2` ile teyitli; 100 ardışık profil değişiminde
sıfır yanlış düğüm yazımı (index karışması testi).
**Emekliye ayrılan:** `profil.fish`, `durum.sh`.

### Faz 1 — `gud` daemon + polkit + AC/DC otomasyonu
ppd'yi dinler, `HoldProfile` ile GNOME düğmesine karşı kilitler, EPP'yi bağımsız
uygular, tuzak 3b'ye karşı periyodik yeniden dayatır.
`After=dbus.service` — `After=power-profiles-daemon.service` **yazılmaz** (sıralama
döngüsü servisi sessizce siliyor).
**Devralma:** `asus-ppd-izle` + `asus-profil-oto` + udev kuralı kaldırılır,
`platform_profile_linked_epp: false` yapılır.
**Bitti kriteri:** **reboot sonrası** `systemctl is-active` yeşil; fiş tak/çek
testi 10/10; GNOME güç kipi düğmesi ayarı bozamıyor.

### Faz 2 — telemetri + GUI
hwmon'dan sıcaklık/RPM, `current_now × voltage_now / 1e12` ile watt, pil sağlığı
`charge_full / charge_full_design`. Panel + tepsi göstergesi.
**Kural:** ekranda görünen her değer geri okunmuş olacak, niyet değil.
**Bitti kriteri:** dGPU sıcaklığı **yok** olarak gösteriliyor (uydurulmuyor);
asusd'den sıfır telemetri beklentisi.

### Faz 3 — fan eğrisi editörü
Kafes + 70 °C üstü asgari duty güvenlik kuralı (`(sıcaklık − 70) × 1,2` %).
**Bitti kriteri:** aynı eğri 10 kez yazılıp okunduğunda sapma sıfır (eğrinin
aşağı yürümesi testi).

### Faz 4 — Aura / hidraw
Tek gerçek tersine mühendislik işi. `/dev/hidraw3`, `0b05:19b6` (ITE 8910), izin
root → udev kuralıyla `gud`'a açılır. Referans: `rog-aura`, OpenRGB ASUS ITE
sürücüsü, `rogauracore`. asusd'nin `DirectAddressingRaw` yolu **ölü** (test
edildi, hata dönmüyor ama LED değişmiyor) — hidraw tek seçenek.
**Devralma:** asusd'nin Aura tarafı kapatılır (config'i üstüne yazıyor).

### Faz 5 — GPU modları
En riskli, en son. Faz 4 bitene kadar `supergfxd`'ye dokunulmaz.

---

## 7. Regresyon: donanım gerçekleri test paketi

`durum.sh` assert'e çevrilir. `01-donanim-gercekleri.md`'deki her ölçülmüş gerçek
bir test olur:

- ACPI toplu düğümünde `quiet` **yok**, `asus-wmi` düğümünde **var**
- `ppt_pl1_spl` ve kardeşleri **ENODEV**
- dGPU sıcaklık sensörü **yok**
- `gpu_mux_mode` yazması **etkisiz**
- `ACAD` `type=Mains`, `ucsi-source-psy-*` değil

Kernel/asusctl güncellemesi bir varsayımı bozduğunda uygulama değil **test**
patlar. Her boot'ta ve her güncellemeden sonra çalıştırılır.

---

## 8. Açık uçlar

- D-Bus ad alanı (`org.gu606ax` geçici).
- Aura HID paket formatı — Faz 4'ün tamamı buna bağlı, süresi kestirilemez.
- `gud`'un yeniden dayatma periyodu: sabit aralık mı, yoksa yalnız inotify
  olayında mı? Faz 1'de ölçülerek karara bağlanacak.
