# 08 — Etki ölçüm harness'i: `Uygulandi` ile `YazildiEtkiYok` arasındaki farkı üreten yöntem

**Üretim tarihi:** 2026-07-31
**Makine:** ASUS ROG Zephyrus G16 **GU606AX** · CachyOS · kernel **7.1.5-1-cachyos** · GNOME/Wayland · fish
**Bu dosyadaki her `[ÖLÇÜM]` etiketi**, bu makinede 2026-07-31 21:30–22:00 arasında,
**ayrıcalıksız** (sudo'suz, yazma yapmadan, paket kurmadan) alınmış canlı okumadır.
`CIKARIM` etiketi tahmindir. `bilinmiyor` yazan yerde gerçekten bilinmiyor.

> **Bu dosya neden var.** `00-STRATEJI.md` §4 projenin ayırt edici sözleşmesini
> `Sonuc::Uygulandi = "yazıldı, geri okundu, ETKİ doğrulandı"` diye tanımlıyor.
> 20 bin satırlık yedi araştırma dosyasının hiçbirinde bu ETKİ'nin **nasıl ölçüleceği**
> yok. `energy_uj` kelimesi tüm külliyatta sıfır kez geçiyor. Harness olmadan `gud`
> ürettiği her `Uygulandi` yanıtını yalnız geri okumaya dayandırır — ki külliyatın
> kendisi bunun anlamsız olduğunu üç ayrı yerde kanıtlıyor (fan eğrisi geri okuması
> sürücü RAM cache'inden geliyor; RAPL yazımı sessizce kabul edilebiliyor;
> `gpu_mux_mode` yazması tutuyor ama etkisiz). Bu dosya o boşluğu kapatır.

---

## 0. Yönetici özeti — on iki maddede ne bulundu

1. **`energy_uj` bu makinede `0400` (root).** Sebep CVE-2020-8694 / PLATYPUS;
   kernel commit `949dd0104c496fa7c14991a23c03c62e44637e71` ("powercap: restrict
   energy meter to root access", Len Brown, **2020-11-10**, v5.10-rc4).
   → RAPL enerjisi **ayrıcalıksız okunamaz**. `[ÖLÇÜM]` + kaynak.
2. **Ama üçüncü bir yol var ve külliyatta hiç geçmiyor: RAPL perf PMU.**
   `/sys/bus/event_source/devices/power/` var, `type=37`,
   `energy-pkg/-cores/-gpu/-ram` olayları mevcut, `scale = 2^-32 J`. `[ÖLÇÜM]`
   Bu yol `CAP_PERFMON` ile açılabilir — **`gud`'un tam root olması şart değil.**
   Bugün `perf_event_paranoid=2` olduğu için ayrıcalıksız `perf_event_open()`
   **EACCES** dönüyor; C programı yazılıp denendi. `[ÖLÇÜM]`
3. **`acpi_fan` hwmon'u `asus` hwmon'uyla aynı CPU fanını 1 RPM çözünürlükte veriyor.**
   375 örneğin 375'inde `asus/fan1_input == floor(acpi_fan/fan1_input / 100) × 100`.
   `[ÖLÇÜM]` Külliyat fanı hep `asus` hwmon'undan okuyor — yani **kullanılabilir
   duyarlılığın %97'si çöpe atılıyor.** Fan etkisi ölçümü `acpi_fan`'dan yapılmalı.
4. **Fan tepki gecikmesi 23,2 s.** Yük t=20,0 s'de başladı, paket 0,8 s'de 63 °C'ye
   çıktı, fan RPM'i idle bandını **t=43,2 s'de** terk etti; tepe (3406 RPM) yük
   bittikten **6 s sonra**. `[ÖLÇÜM]` → 30 saniyelik A/B/A ile fan etkisi
   **ölçülemez**; faz süresi ≥ 90 s olmalı.
5. **PL1'in zaman sabiti τ = 27,98 s** (`constraint_0_time_window_us = 27983872`),
   PL2'nin τ = **976 µs**. `[ÖLÇÜM]` DPTF bunu `power_limit_0_tmin_us=28000000`
   `tmax_us=32000000` ile doğruluyor. → **PL1 etkisi 28 s'den kısa pencerede
   fiziksel olarak görünmez.** Bunu bilmeden ölçüm süresi seçilemez — külliyatta
   bu sayı hiç geçmiyor.
6. **`intel-rapl-mmio:0` bu makinede var ve `intel-rapl:0` ile birebir aynı üç
   kısıtı taşıyor** (110 W / 110 W / 239 W). `[ÖLÇÜM]` Külliyat (`04-sysfs-haritasi.md`)
   yalnız `intel-rapl:0`'ı listeliyor. MMIO yolu kernel'e **BIOS'un MMIO üzerinden
   düşük limit koyduğu platformlar için** eklendi (Zhang Rui, 2019-07-04) — yani
   "MSR'a yazdım tutmadı" senaryosunun tam olarak hedeflediği durum.
7. **RAPL bu makinede BIOS tarafından kilitli DEĞİL.** Kernel kilitli limitleri
   `pr_info("...locked by BIOS")` ile bildirir ve yazmaya `-EACCES` döndürür;
   `journalctl -k` çıktısında böyle bir satır **yok**. `[ÖLÇÜM]`
   → "yazma tuttu ama etki yok" olursa sebep kilit değil, **EC/firmware'in gerçek
   sınırlayıcı olması**.
8. **`set_power_limit()` yazdığını geri okuyup doğrulamıyor** (kernel kaynağı).
   → powercap katmanı "kabul etti" demek hiçbir şey ifade etmiyor; doğrulama
   tamamen userspace'in işi.
9. **Bu makine şu an 45 W'lık bir USB-C PD kaynağından besleniyor**
   (`ucsi-source-psy-USBC000:001`: 20 V × 2,25 A, `usb_type = C [PD] PD_PPS`)
   ve 16 iş parçacıklı yük altında **pil boşalmaya başlıyor** (`BAT1/current_now`
   3 mA → 1132 mA ≈ 19 W). `[ÖLÇÜM]` → **PL1 = 110 W testi bu adaptörle anlamsız**;
   sınırlayıcı RAPL değil, güç kaynağı olur. Her protokol adaptörü kaydetmeli.
10. **TCC Offset iki ayrı yoldan erişilebiliyor ve ikisi de aynı değeri (3 °C)
    veriyor:** `cooling_device22/cur_state` (max 127) ve
    `0000:00:04.0/tcc_offset_degree_celsius`. `[ÖLÇÜM]` İkisinin birbirini
    izlemesi, TCC protokolüne **bedava bir çapraz doğrulama** verir.
11. **`asus-nb-wmi` platform düğümünde `ppt_pl1_spl`, `ppt_pl2_sppt`, `ppt_fppt`,
    `nv_dynamic_boost`, `nv_temp_target` mevcut, mod 644 (root yazılabilir).**
    `[ÖLÇÜM]` Külliyat bunları "asus-armoury'de ENODEV" diye kapatmış; eski yol
    **yaşıyor** ve değerleri okunuyor (5, 5, 5, 5, 75). Etkisi ölçülmedi.
12. **Karar eşikleri uydurulmadı, gürültü tabanı ölçülerek türetildi.** Beş
    dakikalık idle örneklemesi + kontrollü A/B/A yük testiyle her sinyalin
    5 s pencere-ortalaması standart sapması çıkarıldı (§4). Ölçülemeyen tek
    sinyal için (`energy_uj`) "eşik belirlenemedi, şu ölçüm yapılmalı" yazıldı.

---

## 1. Sözleşme: `Sonuc` enum'u ölçülebilir hale getirilmiş hali

`00-STRATEJI.md` §4'teki enum ölçüm açısından eksik. Ölçüm yapılamayan durum ile
ölçülüp etki bulunamayan durum **aynı şey değil** ve bugünkü enum ikisini de
`YazildiEtkiYok`'a yıkıyor. Önerilen genişletme:

```rust
enum Sonuc {
    /// yazıldı, geri okundu, ETKİ eşiği aşan bir farkla ölçüldü
    Uygulandi { etki: Etki },
    /// yazıldı, geri okundu, etki ölçüldü ve eşiğin ALTINDA kaldı
    YazildiEtkiYok { etki: Etki },
    /// yazıldı, geri okundu, ama etki ölçülemedi (enstrüman yok / izin yok /
    /// ön koşul yok — ör. AC adaptörü yetersiz, dGPU uykuda, root değil)
    YazildiEtkiOlculemedi { sebep: OlcumEngeli },
    Reddedildi(i32),                       // errno — ENOTSUP 95, ENODEV 19, EACCES 13
    GeriAlindi { fail: String },           // yazıldı, sonra başkası ezdi
}

struct Etki {
    metrik: &'static str,   // "acpi_fan1_rpm" | "pkg_watt" | "ort_mhz" | ...
    a_ortalama: f64,        // A fazlarının ortalaması (sürüklenme giderilmiş)
    b_ortalama: f64,
    fark: f64,
    esik: f64,              // §4'ten türetilmiş karar eşiği
    n_tekrar: u32,
}

enum OlcumEngeli {
    EnstrumanYok,           // ör. dGPU sıcaklık sensörü yok
    IzinYok,                // energy_uj 0400, perf paranoid=2
    OnKosulYok(String),     // "45 W adaptör", "dGPU suspended", "yük üreteci yok"
    EsikBelirlenmedi,       // gürültü tabanı bu kol için henüz ölçülmedi
}
```

> **Neden `YazildiEtkiOlculemedi` şart.** Bugünkü ikili ayrım, `gud`'un
> "root değilim, o yüzden etki göremedim"i "etki yok" diye raporlamasına yol
> açar. Bu, külliyatın uyardığı `asus-profil-oto` hatasının (niyeti günlüğe basmak)
> tam olarak aynısıdır, sadece bir seviye yukarıda.

---

## 2. (A) ENSTRÜMAN ENVANTERİ — bu makinede ölçüldü

Kural: **indeks asla sabitlenmez.** Aşağıdaki tüm tablolar `name` ile çözülmüş
düğümleri gösterir; `hwmonN` / `intel-rapl:N` / `cooling_deviceN` numaraları
oturum içinde bile değişir (`01-donanim-gercekleri.md`, ölçülmüş).
**`constraint_N` indeksleri de sabitlenmez** — `constraint_N_name` ile çözülür.

### 2.1 `/sys/class/powercap` — tam döküm `[ÖLÇÜM 2026-07-31 21:30]`

```
/sys/class/powercap/
  intel-rapl              (control type kökü, yalnız `enabled`)
  intel-rapl:0            name=package-0
  intel-rapl:0:0          name=core
  intel-rapl:0:1          name=uncore
  intel-rapl:0:2          name=dram
  intel-rapl-mmio         (control type kökü)
  intel-rapl-mmio:0       name=package-0
  intel-rapl-mmio:0:0     name=dram
```

| zone | `name` | `enabled` | `energy_uj` izni | `max_energy_range_uj` |
|---|---|---|---|---|
| `intel-rapl:0` | `package-0` | **1** | `-r--------` (0400, root) | `262143328850` |
| `intel-rapl:0:0` | `core` | 0 | 0400 | `262143328850` |
| `intel-rapl:0:1` | `uncore` | 0 | 0400 | `262143328850` |
| `intel-rapl:0:2` | `dram` | 0 | 0400 | `262143328850` |
| `intel-rapl-mmio:0` | `package-0` | **1** | 0400 | `262143328850` |
| `intel-rapl-mmio:0:0` | `dram` | 0 | 0400 | `262143328850` |

Kısıtlar — **indeks değil, `constraint_N_name` ile çözülmüş**:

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

**Türetilenler:**

- Enerji birimi = `262143328850 / (2³²−1)` = **61,035 µJ/sayım**.
  (Teorik `1/2¹⁴ J = 61,03515625 µJ`; kernel tamsayı kırpması farkı açıklıyor.)
- **Sarma (wraparound):** sayaç 32 bit. Tam tur = **262 143 J**.
  - 110 W'ta **2383 s ≈ 39,7 dakika**
  - 20 W'ta **13107 s ≈ 3,6 saat**
  - 5 W'ta **≈ 14,6 saat**
  → Bu dosyadaki hiçbir protokol (≤ 5 dk) sarmaya girmez, **ama kod yine de
  sarmayı işlemek zorunda**: `delta = (e1 < e0) ? e1 + max_range − e0 : e1 − e0`.
- `constraint_0_max_power_uw = 25 W` **tavan değil, anma (TDP) gücüdür** —
  külliyat bunu zaten doğru yorumlamış (`01-donanim-gercekleri.md`).
- `intel-rapl:0:{0,1,2}` (`core`/`uncore`/`dram`) **`enabled=0` ve limit 0** →
  alt bölgeler kapalı. Yazmanın anlamı yok, etki testi de yapılmamalı.

### 2.2 ✅ ÇELİŞKİ — külliyat `intel-rapl-mmio`'yu hiç listelemiyor

`04-sysfs-haritasi.md` "RAPL — tek çalışan CPU güç kolu" başlığı altında yalnızca
`intel-rapl:0`'ı gösteriyor. **Bu makinede altı powercap bölgesi var ve ikinci bir
`package-0` (`intel-rapl-mmio:0`) birebir aynı üç kısıtı taşıyor.**
Külliyat yanlış değil, **eksik** — ve tam da "yazma tuttu ama etki yok" arızasının
en olası açıklamalarından birini (MSR yazdın, gerçek limit MMIO'da) gizliyor.

### 2.3 DPTF güç limiti meta-verisi `[ÖLÇÜM]`

`/sys/devices/pci0000:00/0000:00:04.0/power_limits/` — bu, **firmware'in izin
verdiği aralığı** bildiriyor; powercap'in ne kabul edeceğini önceden söyler:

```
power_floor_enable        644   0
power_floor_status        444   0
power_limit_0_max_uw      444   110000000     ← PL1 tavanı = 110 W
power_limit_0_min_uw      444     125000      ← PL1 tabanı = 0,125 W
power_limit_0_step_uw     444     500000      ← 0,5 W adım
power_limit_0_tmax_us     444   32000000      ← PL1 tau ust sinir = 32 s
power_limit_0_tmin_us     444   28000000      ← PL1 tau alt sinir = 28 s
power_limit_1_max_uw      444   110000000
power_limit_1_min_uw      444   110000000     ← PL2 SABİT: min == max == 110 W
power_limit_1_step_uw     444     500000
power_limit_1_tmax_us     444          0
power_limit_1_tmin_us     444          0
```

**Bu tablo protokol 3'ü tek başına şekillendiriyor:**

- PL1 yazımı 0,5 W kafesine oturmalı; kafes dışı değer sessizce yuvarlanır
  (fan eğrisindeki `floor` tuzağının RAPL karşılığı — külliyatta yok).
- **PL2 için `min == max == 110 W`** → firmware PL2'yi değiştirilebilir görmüyor.
  `CIKARIM:` `intel-rapl:0/constraint_1_power_limit_uw`'a 110 W dışında bir değer
  yazmak ya reddedilecek ya da `YazildiEtkiYok` olacak. **Protokol 3 bunu ölçer.**
- PL1 tau'su 28–32 s aralığına hapsedilmiş → **ölçüm penceresi ≥ 2τ ≈ 60 s.**

Aynı PCI cihazında ayrıca (hepsi `[ÖLÇÜM]`):

```
tcc_offset_degree_celsius 644   3
workload_hint/workload_type_index    444   2
workload_hint/workload_hint_enable   644   1
workload_hint/notification_delay_ms  644   128
dlvr/dlvr_freq_mhz        444   2227.2
dvfs/ddr_data_rate_point_{0,1,2}  444  144 / 288 / 384
ptc_{0,1,2}_control/{enable,temperature_target,thermal_tolerance}  644  0 / 0 / 0
```

### 2.4 hwmon — tam döküm `[ÖLÇÜM]`

`name` → düğüm eşlemesi (numaralar bu boot'a ait, **kullanma**):

```
hwmon0  ACAD                          (giriş yok)
hwmon1  acpi_fan                      fan1_input
hwmon2  acpitz_0                      temp1_input
hwmon3  BAT1                          curr1_input, in0_input
hwmon4  nvme     (0000:01:00.0)       temp1..2
hwmon5  nvme     (0000:2e:00.0)       temp1..3
hwmon6  asus                          fan1_input, fan2_input, pwm1_enable, pwm2_enable
hwmon7  asus_custom_fan_curve         pwm{1,2}_auto_point{1..8}_{temp,pwm}, pwm{1,2}_enable
hwmon8  coretemp                      temp1 (Package id 0) + 20 çekirdek
hwmon9  ucsi_source_psy_USBC000:001   curr1_input, in0_input
hwmon10 iwlwifi_1_8                   temp1_input
hwmon11 ucsi_source_psy_USBC000:002   curr1_input, in0_input
```

**Etki ölçümü için kullanılabilir sinyaller** (birim / izin / güncelleme / tip):

| yol (`name` ile çözülür) | birim | izin | güncelleme | tip | sarma | okuma maliyeti `[ÖLÇÜM]` |
|---|---|---|---|---|---|---|
| `acpi_fan/fan1_input` | RPM, **1 RPM adım** | 0444 | her okumada taze (`_FST` AML) | anlık | yok | **57 µs** medyan |
| `asus/fan1_input` (cpu_fan) | RPM, **100 RPM adım** | 0444 | ~1,05 s | anlık | yok | **210 µs** medyan (WMI) |
| `asus/fan2_input` (gpu_fan) | RPM, 100 RPM adım | 0444 | ~1,11 s | anlık | yok | ~210 µs |
| `coretemp/temp1_input` | m°C, 1000 adım | 0444 | değişim ~2,9 s | anlık | yok | **3,6 µs** |
| `thermal_zone7/temp` (`x86_pkg_temp`) | m°C, 1000 adım | 0444 | değişim ~0,80 s | anlık | yok | 6,1 µs |
| `thermal_zone5/temp` (`TCPU`) | m°C (+50 ofset) | 0444 | değişim ~0,78 s | anlık | yok | 6,4 µs |
| `thermal_zone0/temp` (`acpitz`) | m°C | 0444 | ~2,6 s | anlık | yok | ~6 µs |
| `cpufreq/policyN/scaling_cur_freq` | kHz | 0444 | scheduler tick (HZ=1000) | anlık | yok | **0,57 µs** |
| `cpufreq/policyN/cpuinfo_avg_freq` | kHz | 0444 | aynı | anlık | yok | 0,66 µs |
| `BAT1/current_now` | µA, **1000 adım** | 0444 | EC, ağır filtreli (τ≈15–30 s) | anlık | yok | 0,63 µs |
| `BAT1/voltage_now` | µV, 1000 adım | 0444 | ~1,6 s | anlık | yok | ~0,6 µs |
| `cpu*/thermal_throttle/package_throttle_count` | adet | 0444 | olay | **sayaç** | yok (u64) | ~1 µs |
| `cpu*/thermal_throttle/package_throttle_total_time_ms` | ms | 0444 | olay | **sayaç** | yok | ~1 µs |
| `cooling_device{TCC}/cur_state` | °C ofset | 0644 | yazınca | anlık | yok | 1,4 µs |
| `powercap/.../energy_uj` | µJ | **0400 root** | ~1 ms (donanım) | **sayaç** | **262 143 J'de sarar** | bilinmiyor (okunamadı) |

### 2.5 ⚠️ EN ÖNEMLİ ENSTRÜMAN BULGUSU: `acpi_fan` = `asus` fanı, 100× çözünürlükte

375 örnekli A/B/A veri setinde **istisnasız**:

```
asus/fan1_input  ==  floor( acpi_fan/fan1_input / 100 ) * 100      375/375 örnek
```

Doğrulama örnekleri `[ÖLÇÜM]`:

| t (s) | `acpi_fan1` | `asus_fan1` | `floor(acpi/100)*100` |
|---|---|---|---|
| 43,6 | 3062 | 3000 | 3000 ✔ |
| 56,0 | 3406 | 3400 | 3400 ✔ |
| 59,2 | 2475 | 2400 | 2400 ✔ |
| 60,0 | 2833 | 2800 | 2800 ✔ |
| 63,2 | 2722 | 2700 | 2700 ✔ |

**Sebep kernel kaynağında:** `asus-wmi.c`'nin `fan2_input_show` (ve kardeşi) WMI
metodu `0x00110014` ile okuduğu değeri `0xffff` ile maskeleyip **100 ile çarpıyor**
(`sysfs_emit(buf, "%d\n", value * 100)`) — yani EC yüzler basamağında saklıyor.
`acpi_fan` tarafı ise `drivers/acpi/fan_attr.c`'de `show_fan_speed()` →
`acpi_fan_get_fst()` → **`_FST` AML metodunu her okumada yeniden değerlendiriyor,
önbellek yok**.

**Sonuç (harness kuralı):** CPU fanının etkisi **daima `acpi_fan`'dan** ölçülür.
`asus` hwmon'unun 100 RPM kuantizasyonu σ = 100/√12 = **28,9 RPM** taban gürültü
ekler; `acpi_fan`'ın ölçülen 5 s pencere gürültüsü **6,7 RPM** (§4). Aradaki fark
**4,3 kat duyarlılık.**

> **GPU fanı için karşılığı yok.** `acpi_fan` yalnız `fan1_input` sunuyor
> (PNP0C0B:00 tek tachometer'lı cihaz; PNP0C0B:01..04 yalnız `thermal_cooling`).
> GPU fanı etkisi `asus/fan2_input`'tan, 100 RPM kuantizasyonuyla ölçülecek →
> **eşiği üç kat yüksek olmak zorunda.**

### 2.6 thermal_zone / cooling_device — tam döküm `[ÖLÇÜM]`

```
thermal_zone0  acpitz        48000     step_wise   trip: critical 124000, hot 117000
thermal_zone1  INT3400       20000     step_wise   trip yok
thermal_zone2  SEN1          41050     step_wise   critical 124050, hot 75050, passive 65050, active 60050/50050/40050
thermal_zone3  SEN2          39050     step_wise   critical 80050, hot 75050, passive 65050, active 60050/50050/40050
thermal_zone4  SEN3             50     step_wise   (aynı şablon)
thermal_zone5  TCPU          51050     step_wise   critical 110050, hot 110050, passive 110050, active 109050..103050
thermal_zone6  TCPU_PCI      51000     step_wise   passive -274000 (kapalı)
thermal_zone7  x86_pkg_temp  51000     step_wise   passive -274000 ×2 (kapalı)
thermal_zone8  iwlwifi_1     53000     step_wise   hepsi -274000
```

```
cooling_device0..4    Fan                 cur=1/0/0/0/0   max=1      → PNP0C0B:00..04, İKİLİ (0/1)
cooling_device5..20   Processor           cur=0           max=3      → ACPI0007:00..0f (P-state throttling)
cooling_device21      intel_powerclamp    cur=0           max=100
cooling_device22      TCC Offset          cur=3           max=127    ← TCC OFSET ADAYI, 0644
cooling_device23      iwlwifi             cur=0           max=19
```

**TCC Offset semantiği (kernel kaynağı, `drivers/thermal/intel/intel_tcc_cooling.c`):**
`cur_state` = TCC ofseti **°C cinsinden**; `intel_tcc_get_offset(-1)` /
`intel_tcc_set_offset(-1, state)` ile `MSR_IA32_TEMPERATURE_TARGET`'a gidiyor.
`max_state` = `intel_tcc_get_offset_mask()` = 127. Sürücünün model listesinde
**`X86_MATCH_VFM(INTEL_PANTHERLAKE_L, NULL)` var** → bu CPU destekleniyor.
`lsmod`'da `intel_tcc_cooling` yüklü. `[ÖLÇÜM]`

İkinci yol: `0000:00:04.0/tcc_offset_degree_celsius = 3` (0644).
**İkisi de 3 okuyor** → aynı MSR'ın iki görünümü. `CIKARIM:` biri yazıldığında
diğeri de değişmeli; protokol 5 bunu ilk adımda kontrol ediyor (bedava çapraz doğrulama).

Etkisi: TjMax (`coretemp/temp1_crit = 100000` → 100 °C) eksi ofset =
gerçek throttle noktası. Ofset 3 → ~97 °C. **Ofseti büyütmek throttle noktasını
aşağı indirir** — protokol 5 bu yüzden ofseti *büyük* seçer (§5.5), böylece
CPU'yu 97 °C'ye ısıtmadan etki ölçülebilir.

### 2.7 `intel_uncore_frequency` `[ÖLÇÜM]`

```
/sys/devices/system/cpu/intel_uncore_frequency/package_00_die_00/
  current_freq_khz       0400  (root!)  ← okunamadı
  initial_max_freq_khz   0444  4300000
  initial_min_freq_khz   0444   400000
  max_freq_khz           0644  4300000
  min_freq_khz           0644   400000
```

⚠️ `current_freq_khz` **0400** — ayrıcalıksız okunamıyor. Uncore etkisi
ancak root'la ölçülür. Tek die, tek paket.

### 2.8 cpufreq / intel_pstate `[ÖLÇÜM]`

16 policy (`policy0..policy15`), `scaling_driver = intel_pstate`,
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

Heterojen çekirdek haritası `[ÖLÇÜM]` (etki ölçümünde thread yerleşimi bunu bilmeli):

| cpu | `cpu_capacity` | `cpuinfo_max_freq` | `base_frequency` | sınıf (CIKARIM) |
|---|---|---|---|---|
| 0 | 1024 | 5 000 000 | 2 100 000 | P (tercihli) |
| 1–3 | 1005 | 4 900 000 | 2 100 000 | P |
| 4–11 | 726 | 3 900 000 | 1 700 000 | E |
| 12–15 | 651 | 3 500 000 | 1 600 000 | LPE (CIKARIM) |

`/sys/devices/system/cpu/cpu*/topology/core_type` **yok** — sınıflandırma yalnız
`cpu_capacity` üzerinden. `CONFIG_SCHED_MC_PRIO=y`. `[ÖLÇÜM]`

**`scaling_cur_freq` ile `cpuinfo_avg_freq` bu makinede birebir aynı** — 400
örneğin 400'ünde eşit. `[ÖLÇÜM]` Sebep kernel config:

```
CONFIG_CPUFREQ_ARCH_CUR_FREQ=y
  "... scaling_cur_freq maintains the provision of a counter based frequency,
   for compatibility reasons."          (drivers/cpufreq/Kconfig.x86)
```

Yani ikisi de APERF/MPERF sayaç türevi. Okuma 0,57 µs → **IPI atmıyor, scheduler
tick'inin (CONFIG_HZ=1000) tazelediği anlık görüntüyü** döndürüyor.
`CIKARIM:` okumak taze örnek zorlamıyor; 10 Hz'den hızlı örneklemenin bilgi değeri yok.

### 2.9 MSR ve perf altyapısı `[ÖLÇÜM]`

```
/dev/cpu/0/msr    crw------- root root 202,0     ← CONFIG_X86_MSR=y, ama 0600
/dev/cpu/0/cpuid  crw------- root root 203,0
lsmod: intel_rapl_msr, intel_tcc_cooling, processor_thermal_rapl,
       intel_rapl_common, processor_thermal_soc_slider, int340x_thermal_zone
/proc/sys/kernel/perf_event_paranoid = 2
/proc/sys/kernel/nmi_watchdog        = 0
```

**RAPL perf PMU — külliyatta hiç geçmiyor, burada tam dökümü var:**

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

`msr` PMU'su da var: `aperf`, `mperf`, `pperf`, `tsc`, `smi` ve
**`cpu_thermal_margin`** (`event=0x07`, `unit = C`, `snapshot = 1`) —
Panther Lake döneminde eklenmiş, throttle marjını doğrudan veriyor.

`dmesg` `[ÖLÇÜM]`:
```
intel_rapl_msr: PL4 support detected (updated).
intel_rapl_msr: MSR-based RAPL PMU support enabled (updated)
intel_rapl_common: Found RAPL domain package / core / uncore / dram
proc_thermal_pci 0000:00:04.0: enabling device (0400 -> 0402)
asus_armoury: No matching power limits found for this system
```

**"locked by BIOS" satırı YOK** → RAPL PL'leri kilitli değil (kernel kilitliyse
`rapl_detect_powerlimit()` içinde `pr_info("%s:%s:%s locked by BIOS\n", ...)` basar,
ve `rapl_write_pl_data()` `-EACCES` döner).

### 2.10 ⚠️ ÖLÇÜLDÜ: ayrıcalıksız `perf_event_open(power/energy-pkg)` = EACCES

Aşağıdaki C programı yazıldı, derlendi, hem boşta hem yük altında çalıştırıldı:

```
power PMU type=37  paranoid=2
energy-pkg    ACILAMADI: Permission denied (errno 13)
energy-cores  ACILAMADI: Permission denied (errno 13)
energy-gpu    ACILAMADI: Permission denied (errno 13)
energy-ram    ACILAMADI: Permission denied (errno 13)
```

Sebep: RAPL olayları **sistem geneli** (per-cpu, `pid = -1`) açılmak zorunda;
`perf_event_paranoid ≥ 1` bunu ayrıcalıksız kullanıcıya kapatıyor.

**Kullanıcının çalıştıracağı üç çözümden biri (hepsi root gerektirir):**

```bash
# (a) geçici, harness süresince — en az kalıcı iz bırakan
sudo sysctl -w kernel.perf_event_paranoid=0
#     geri al:
sudo sysctl -w kernel.perf_event_paranoid=2

# (b) sadece bu ikiliye yetki — sistem ayarını değiştirmeden
sudo setcap cap_perfmon=ep ./rapl-perf

# (c) root olarak çalıştır
sudo ./rapl-perf 3
```

> **Bu, `gud`'un mimarisi için doğrudan bir sonuç.** `06-rust-yigin.md` §12 açık
> soru 8: "`gud`'u `User=` ile ayrıcalıksız çalıştırmak mümkün mü? … hangi
> capability seti yeter, ölçülmedi." **Enerji ölçümü için cevabın bir parçası
> ölçüldü: `CAP_PERFMON` yeter, `CAP_SYS_RAWIO` ve root gerekmez** — çünkü
> `energy_uj` (0400) ve `/dev/cpu/*/msr` (0600) yerine perf PMU kullanılabilir.
> Diğer koller (sysfs yazma, hidraw) için hâlâ ayrı yetki gerekiyor.

### 2.11 `power_supply` ve ⚠️ 45 W adaptör tuzağı `[ÖLÇÜM]`

```
ACAD                          type=Mains   online=1     (akım/gerilim alanı YOK)
BAT1                          type=Battery status="Not charging" capacity=82
   current_now=5000 µA  voltage_now=16821000 µV
   charge_now=4659000  charge_full=5704000  charge_full_design=5650000
   charge_control_end_threshold=80   cycle_count=0
ucsi-source-psy-USBC000:001   type=USB     online=1  status=Charging
   voltage_now=20000000 µV  current_now=2250000 µA  current_max=3000000
   voltage_max=20000000  voltage_min=5000000  usb_type="C [PD] PD_PPS"
ucsi-source-psy-USBC000:002   type=USB     online=0  (hepsi 0)
```

**20 V × 2,25 A = 45 W.** Ve A/B/A yük testinde `[ÖLÇÜM]`:

| faz | `BAT1/current_now` seyri |
|---|---|
| A1 (boş, 20 s) | 1 000 → 5 000 µA (≈ 0,08 W) |
| B (16 thread AVX2-FMA yük, 30 s) | 3 000 → **1 132 000 µA** düzgün rampa |
| A2 (boş) | yük bitişinden 3,2 s sonra 40 000 µA'ya düşüş, sonra üstel sönüm |

`charge_now` test boyunca 4 671 000 → 4 659 000 (12 mAh düştü) → **pil gerçekten
boşalıyor.** Yani "AC'de" olmasına rağmen sistem 45 W'ı aşınca farkı pilden çekiyor.

**Harness için üç sert sonuç:**

1. **PL1 = 110 W hedefli hiçbir test bu adaptörle geçerli değil.** Sınırlayıcı
   RAPL değil, güç kaynağı olur; `YazildiEtkiOlculemedi(OnKosulYok("45 W adaptör"))`
   dönmelidir. Her protokol başlangıcında adaptör kaydedilir ve
   `voltage_now × current_max` < hedef PL1 + 25 W ise test **atlanır**.
2. **Aynı zamanda bedava bir sistem-seviyesi güç ölçeri.** Pil boşalma akımı,
   sistemin adaptör tavanını ne kadar aştığının **ayrıcalıksız** ölçüsü.
   Ama: ağır filtreli (τ ≈ 15–30 s `CIKARIM`), 1 mA adımlı, ve **yalnız tavan
   aşıldığında** çalışan bir türev sinyal. Karar metriği olarak zayıf, teyit
   metriği olarak değerli.
3. `BAT1` **`power_now` sunmuyor** (külliyat doğru): güç = `current_now ×
   voltage_now / 1e12` W. Çözünürlük = 1 mA × 16,84 V ≈ **16,8 mW**.
   `current_now` **işaretsiz** — şarj mı deşarj mı olduğunu `status` söyler.

### 2.12 dGPU — ölçüm kuralı `[ÖLÇÜM]`

```
/sys/bus/pci/devices/0000:02:00.0/power/runtime_status   = suspended
/sys/bus/pci/devices/0000:02:00.0/power_state            = D3cold
/sys/bus/pci/devices/0000:02:00.0/power/runtime_suspended_time = 8386422
/sys/bus/pci/devices/0000:02:00.0/power/runtime_active_time    =  870011
systemctl is-active nvidia-powerd   = active
systemctl is-enabled nvidia-powerd  = enabled
```

`/proc/driver/nvidia/gpus/0000:02:00.0/power` — **kartı uyandırmadan** okunuyor:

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

> **HARNESS KURALI (zorunlu, her protokolde):**
> ```
> nvidia-smi / NVML çağrısı dGPU'yu UYANDIRIR.
> Çağırmadan önce /sys/bus/pci/devices/0000:02:00.0/power/runtime_status oku.
> "suspended" ise ÇAĞIRMA — YazildiEtkiOlculemedi(OnKosulYok("dGPU suspended")) dön.
> ```
> Kaynak: NVIDIA/open-gpu-kernel-modules #905 tartışması ve Arch forum kayıtları;
> kullanıcılar `nvidia-smi` yerine `power_state`/`runtime_status` okumaya geçmiş.
> Bu makinede külliyat da aynı sonuca ulaşmış (`04-sysfs-haritasi.md`).
> **PCI adresi sabit yazılmaz** — vendor `0x10de` ile taranır (`01:00.0` bu
> makinede NVMe).

### 2.13 iGPU (`xe`) — bonus enstrüman `[ÖLÇÜM]`

Külliyatta hiç geçmiyor, iGPU koluna dokunulduğunda etki ölçümü buradan yapılır:

```
/sys/class/drm/card0/device/tile0/gt0/freq0/
  act_freq 444 2400   cur_freq 444 2367   max_freq 644 2500   min_freq 644 700
  rp0_freq 2500   rpa_freq 2500   rpe_freq 700   rpn_freq 100
  power_profile 644  [base] power_saving
/sys/class/drm/card0/device/tile0/gt1/freq0/   (medya motoru)
  act_freq 600  cur_freq 600  max_freq 1200  min_freq 600
```

`act_freq` = gerçekleşen frekans → **iGPU için "etki" metriği hazır ve 0444.**

---

## 3. (B) KAYNAK ARAŞTIRMASI

### 3.1 `energy_uj` semantiği — kernel belgesi

`Documentation/power/powercap/powercap.rst` (v7.1), birebir alıntılar:

| attribute | belgedeki tanım |
|---|---|
| `energy_uj` | *"Current energy counter in micro joules. Write "0" to reset. If the counter can not be reset, then this attribute is read only."* |
| `max_energy_range_uj` | *"Range of the above energy counter in micro-joules."* |
| `constraint_X_name` | *"An optional name of the constraint"* |
| `constraint_X_power_limit_uw` | *"Power limit in micro watts, which should be applicable for the time window specified by constraint_X_time_window_us."* |
| `constraint_X_time_window_us` | *"Time window in micro seconds."* |
| `enabled` | *"Enable/Disable controls at zone level or for all zones using a control type."* |

Kaynak: https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/power/powercap/powercap.rst

**Belge sarmayı açıklamıyor.** ⚠️ `max_energy_range_uj` yalnız "aralık" diyor;
sayacın sardığında sıfırdan devam ettiği **belgede yazmıyor**, kernel kodundan
çıkarılıyor: `get_max_energy_counter()` `ENERGY_STATUS_MASK = GENMASK(31,0)`
uyguluyor → 32 bit, mod-2³² artıyor. Harness kodu bunu varsaymak zorunda.
(`drivers/powercap/intel_rapl_common.c`)

### 3.2 `energy_uj` neden 0400 — commit ve tarih

```
commit 949dd0104c496fa7c14991a23c03c62e44637e71
Author:  Len Brown <len.brown@intel.com>
Subject: powercap: restrict energy meter to root access
Author date:    2020-11-10
Committer date: 2020-11-10 16:40:57
Dosya: drivers/powercap/powercap_sys.c
  satır 370:  S_IWUSR | S_IRUGO  →  S_IWUSR | S_IRUSR
  satır 372:  S_IRUGO            →  S_IRUSR
Sürüm: v5.10-rc4
```

Gerekçe (commit mesajı özeti): ayrıcalıksız kullanıcıların güç verisini okuması
güvenlik saldırılarına imkân veriyor; `thermald` gibi ayrıcalıklı sürücülerin
buna ihtiyacı var, o yüzden `CONFIG_INTEL_RAPL=n` yerine izin kısıtlaması tercih
edildi.

Saldırı adı **PLATYPUS**; Intel CVE-2020-8694 (Linux) ve CVE-2020-8695 (SGX)
atadı. AES-NI anahtarları (SGX enclave içinde bile) ve KASLR güç yan-kanalıyla
sızdırılabiliyordu.

Kaynaklar:
- https://api.github.com/repos/torvalds/linux/commits/949dd0104c496fa7c14991a23c03c62e44637e71
- https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/advisory-guidance/running-average-power-limit-energy-reporting.html
- https://bugzilla.redhat.com/show_bug.cgi?id=CVE-2020-8694
- https://github.com/moby/moby/security/advisories/GHSA-jq35-85cj-fj4p (konteynerlerde aynı sorun)

### 3.3 MSR ile MMIO RAPL farkı

**Neden iki tane var** — MMIO RAPL desteğini ekleyen seri, Zhang Rui, **2019-07-04**,
kapak mektubundan birebir:

> *"Currently, we only have RAPL MSR interface in Linux kernel, this brings
> problems on some platforms that BIOS performs a low power limits via the MMIO
> interface by default. This results in poor system performance, and there is no
> way for us to change the MMIO MSR setting in Linux."*

Kaynak: https://patchwork.kernel.org/project/linux-pm/cover/1562258085-3165-1-git-send-email-rui.zhang@intel.com/

**Kayıt seviyesi farkı (kernel kaynağı):**

| | MSR yolu | MMIO yolu |
|---|---|---|
| modül | `intel_rapl_msr` | `processor_thermal_rapl` (int340x) |
| control type adı | `intel-rapl` | `intel-rapl-mmio` |
| erişim | `MSR_PKG_POWER_LIMIT` vb., `rdmsrq_safe_on_cpu` / `smp_call_function_single` | MCHBAR PCU, `readq`/`writeq` |
| paket kayıt ofsetleri | MSR adresleri | `reg_unit = 0x5938`, `regs[PACKAGE] = {0x59a0, 0x593c, 0x58f0, 0, 0x5930, 0x59b0}` |
| paket limitleri | `BIT(POWER_LIMIT2)` (+PL4 tespit edilirse) | `BIT(POWER_LIMIT2) \| BIT(POWER_LIMIT4)` |
| DRAM | ayrı domain | `regs[DRAM] = {0x58e0, 0x58e8, 0x58ec, 0, 0}` |

`0x59a0` = **PACKAGE_RAPL_LIMIT (0_0_0_MCHBAR_PCU)** — Intel EDC'de belgeli
(Core Ultra H/U serisi CFG/MEM registers).

**Hangisi kazanır?** — ⚠️ **bilinmiyor.** Aradığım kaynakların hiçbiri, iki
arayüzün *aynı anda* farklı değerlere yazıldığında donanımın nasıl hakemlik
yaptığını belgelemiyor. Kernel de bir hakemlik yapmıyor: iki ayrı powercap
control type olarak kayıt oluyorlar ve birbirlerinden habersizler.
`CIKARIM:` Çoğu client parçada bu ikisi aynı PUNIT kaydının iki penceresidir ve
son yazan kazanır; ama bazı parçalarda ayrı kayıtlardır ve etkin limit
**minimumlarıdır**. **Protokol 3 tam olarak bu soruyu ölçüyor** (MSR tek başına,
MMIO tek başına, ikisi birden — üç ayrı senaryo).

### 3.4 PL1 / PL2 tau semantiği — ölçüm süresini bu belirliyor

Kernel `rapl_default_compute_time_window()`, Intel SDM formülü **2^Y × (1 + F/4)**:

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
7 bit kodlama: bit[4:0] = Y, bit[6:5] = F.

**Bu makinede ölçülen değerler `[ÖLÇÜM]`:**

| kısıt | `_time_window_us` | saniye | anlamı |
|---|---|---|---|
| `long_term` (PL1) | 27 983 872 | **27,98 s** | uzun vadeli ortalama pencere |
| `short_term` (PL2) | 976 | **0,976 ms** | ani/turbo pencere |
| `peak_power` (PL4) | *ENODATA* | — | pencere kavramı yok, ani akım koruması |

**Protokol tasarımına doğrudan çevrimi:**

- **PL1 etkisi ≥ 2τ = 56 s sürekli yük gerektirir.** 30 s'lik bir B fazı PL1
  değişimini **göremez** — çünkü RAPL o pencerede henüz ortalamayı doldurmamıştır.
  → PL1 protokolünde faz süresi **90 s** (ısınma 30 s + ölçüm 60 s).
- **PL2 etkisi ~1 ms'de görünür**, ama ölçüm enstrümanı (fan 1 s, sıcaklık 0,8 s,
  frekans tick) o kadar hızlı değil. → PL2 için **5 s'lik pencereler yeterli**,
  toplam faz 20 s.
- PL1 ve PL2 aynı anda değiştirilirse hangisinin etki ettiği ayrılamaz →
  **protokolde ayrı ayrı test edilir.**

### 3.5 turbostat — paket, sürüm, ayrıcalık, Panther Lake

`pacman -Si turbostat` `[ÖLÇÜM 2026-07-31]`:

```
Repository      : extra
Name            : turbostat
Version         : 7.1.5-1            ← çalışan kernel ile AYNI sürüm
Description     : Report processor frequency and idle statistics
Architecture    : x86_64
Licenses        : GPL-2.0-only
Groups          : linux-tools        ← grup adı; PAKET ADI "turbostat"
Provides        : None
Depends On      : glibc  libcap      ← sadece iki bağımlılık
Download Size   : 265.93 KiB
```

> ⚠️ **ÇELİŞKİ — külliyat "linux-tools kurulumu ön koşul" diyor.**
> `07-gu606ax-panther-lake.md` §9.7: *"turbostat → kurulu değil (linux-tools; RAPL
> etkisini ölçmenin doğru yolu)"* ve *"`linux-tools` kurulumu 2. sıradaki ölçüm
> için ön koşul."* **Arch'ta `linux-tools` bir paket değil, bir GRUP.**
> Kurulması gereken tek paket `turbostat` (266 KiB, glibc + libcap).
> `linux-tools` grubunu kurmak `perf`(3,17 MiB, ~20 bağımlılık), `cpupower`,
> `bpf`, `x86_energy_perf_policy` vb.'yi de getirir — **gereksiz.**
> Doğru komut: `sudo pacman -S turbostat` (grup değil).

**Ayrıcalık gereksinimi** (turbostat man sayfası):

> *"must be run as root"* — alternatifi:
> `setcap cap_sys_rawio=ep ./turbostat` **ve** `chmod +r /dev/cpu/*/msr`.
> Araç `/dev/cpu/*/msr`'ı **yalnız okur, yazmaz**.

Bu makinede `/dev/cpu/0/msr` = `crw------- root root` → `chmod +r` de root ister.
`CONFIG_X86_MSR=y` (yerleşik, modül değil) → `modprobe msr` gerekmiyor. `[ÖLÇÜM]`

**Sütunlar** (man sayfası tanımları):

| sütun | tanım |
|---|---|
| `Avg_MHz` | *"actual number of elapsed cycles divided by the entire sample interval — including idle time"* |
| `Busy%` | işlemcinin aktif olduğu sürenin yüzdesi (MPERF_delta/TSC_delta) |
| `Bzy_MHz` | yalnız aktif yürütme sırasındaki ortalama frekans |
| `TSC_MHz` | TSC frekansı |
| `PkgTmp` | paket sıcaklığı (özet satırında çekirdeklerin maksimumu) |
| `CoreTmp` | çekirdek başına sıcaklık |
| **`PkgWatt`** | *"Watts consumed by the whole package"* — **RAPL MSR'dan** |
| `CorWatt` | paketin core kısmının watt'ı |
| `GFXWatt` | grafik alanının watt'ı (yalnız client işlemcilerde) |
| `RAMWatt` | (bu man sayfasında belgelenmemiş, araçta var) |

Seçenekler: `--interval <sn>` (varsayılan 5 s), `--show <sütunlar>`,
`--hide`, `--out <dosya>`, `--Summary`, `--add`, `--debug`.
`--num_iterations`, `--quiet`, `--enable` bu man sayfasında belgelenmemiş
(araçta var, sürüme bağlı — **kurulunca `turbostat --help` ile doğrula**).

**Panther Lake desteği:** turbostat'a Panther Lake ve Clearwater Forest platform
desteği **kernel 6.14** ile girdi; `turbostat.c` içinde `INTEL_PANTHERLAKE_L`
girdisi var. Aynı sürümde `RAPL SysWatt` sütunu varsayılan olarak raporlanmaya
başladı. Kurulacak sürüm 7.1.5 olduğu için **destek kesin var.**
Kaynak: https://www.phoronix.com/news/Turbostat-Intel-CWF-PTL

**Harness için önerilen çağrı** (kullanıcı root olarak çalıştırır):

```bash
sudo turbostat --quiet --interval 1 --num_iterations 60 \
  --show Package,Avg_MHz,Busy%,Bzy_MHz,PkgTmp,PkgWatt,CorWatt,GFXWatt \
  --out /tmp/gu-harness/turbostat-B.txt
```
(`--quiet`/`--num_iterations` desteklenmiyorsa `--Summary` + `timeout 60` ile
aynı sonuç alınır — kurulumdan sonra doğrula.)

### 3.6 Yük üreteçleri — determinizm ve çekirdek pinleme

Dört aday karşılaştırıldı. **İkisi bu makinede fiilen ölçüldü.**

| üreteç | kurulu mu | determinizm | pinleme | notlar |
|---|---|---|---|---|
| `stress-ng` | **hayır** (`cachyos-extra-v3`, 0.21.04-2.1, 10 bağımlılık) | **zayıf** — kendi belgesi uyarıyor | `--taskset` var | aşağı bak |
| `openssl speed -multi N` | evet (`/usr/bin/openssl`) | orta | `taskset` ile dışarıdan | AES-NI: güç yoğun **değil** |
| `yes > /dev/null` | evet | çok zayıf | `taskset` | çekirdek modunda geçiyor, RAPL core alanını ısıtmıyor |
| **`gu-load` (bu dosyada, AVX2-FMA)** | derlenir (gcc var) | **ölçüldü: CV %2,53** | dahili `pthread_setaffinity_np` | önerilen |

**`stress-ng` determinizm uyarısı — kendi belgelerinden:**
> Bogo ops ölçümü "must not be used as an accurate benchmark metric";
> çalışma süresi 60 s'ye yaklaşmadıkça `bogo ops/s (usr+sys time)` kayıyor;
> aynı CPU'da `taskset` ile birden çok örnek çalıştırıldığında bağlam
> değiştirme beklenen yükü ve bogo ops raporunu bozuyor.
> Kaynaklar: https://wiki.ubuntu.com/Kernel/Reference/stress-ng ,
> https://github.com/ColinIanKing/stress-ng/issues/391 ,
> https://www.mankier.com/1/stress-ng

**`sysbench`** (kurulu değil, `cachyos-extra-v3` 1.0.20-2.1) `luajit`,
`mariadb-libs`, `postgresql-libs`'e bağımlı → **266 KiB'lık turbostat yanında
kabul edilemez ağırlık**, ve CPU testi tek çekirdekli asal sayı taraması,
AVX kullanmıyor → güç kolu testine uygun değil. `s-tui` `stress` paketine bağlı,
kendisi bir TUI — betikle kullanılamaz.

**Bu makinede ölçülen tekrarlanabilirlik `[ÖLÇÜM]`:**

`gu-load`, 16 iş parçacığı, 6 s, aralarda 10 s soğuma, 7 koşu:

```
kosu0  iters=4.8775e+15   pkg 52→64 °C
kosu1  iters=4.7169e+15   pkg 49→58 °C
kosu2  iters=4.9427e+15   pkg 51→66 °C
kosu3  iters=5.1400e+15   pkg 50→67 °C
kosu4  iters=4.8097e+15   pkg 50→60 °C
kosu5  iters=4.8374e+15   pkg 50→59 °C
kosu6  iters=4.8413e+15   pkg 50→60 °C

ham:  ortalama=4.8808e+15  std=1.233e+14   CV = %2,53
doğrusal sürükleme eğimi = −0,00 %/koşu   (yani MONOTON SÜRÜKLENME YOK)
A/B/A farkları [(v[i]+v[i+2])/2 − v[i+1]]:
   +3,96 %   −0,29 %   −5,40 %   +3,67 %   −0,24 %
A/B/A fark std = %3,40   |max| = %5,40
```

4 iş parçacığı, `taskset -c 0-3` (P çekirdekleri), 8 s, 5 koşu:

```
2.18652e+15 / 2.33848e+15 / 2.23397e+15 / 2.23044e+15 / 2.42407e+15
CV = %3,79      A/B/A farkları: −5,618 %  +2,212 %  +4,319 %
```

> ⚠️ **Sezgiye aykırı ölçüm: pinleme durumu KÖTÜLEŞTİRDİ** (CV %2,53 → %3,79).
> `CIKARIM:` 16 thread çalışırken arka plan gürültüsü toplam işin küçük bir
> kesri; 4 thread'de aynı gürültü oransal olarak büyüyor. Ayrıca heterojen
> çekirdeklerde (`cpu_capacity` 1024/1005/726/651) turbo residency koşudan koşuya
> değişiyor. **Sonuç: throughput metriği bu makinede zayıf bir etki dedektörü.**
> Karar metriği olarak frekans/sıcaklık/fan tercih edilmeli; throughput yalnız
> **teyit** metriği.

**Arka plan gürültüsü ölçüldü** (test sırasındaki gerçek durum) `[ÖLÇÜM]`:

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

**Bu, §4'teki tüm gürültü tabanlarının ÜST SINIR olduğu anlamına gelir.**
Temiz bir oturumda (tarayıcı kapalı) eşikler daha da düşürülebilir.
**Her protokol `loadavg`'ı kaydeder ve 1 dk ortalaması > 0,5 ise uyarır.**

### 3.7 Fan RPM kaynağı ve gecikmesi — kernel kaynağı + ölçüm

**Kaynak tarafı (kernel):**
- `asus` hwmon: `asus-wmi.c`, `fanN_input_show` → WMI DSTS (`0x00110014` GPU fanı
  için), değer `& 0xffff`, sonra **`* 100`**. → yüzler basamağı çözünürlük.
- `acpi_fan` hwmon: `drivers/acpi/fan_attr.c` `show_fan_speed()` →
  `acpi_fan_get_fst()` → **`_FST` AML metodu her okumada yeniden değerlendiriliyor,
  önbellek yok** (`CONFIG_ACPI_FAN=y` `[ÖLÇÜM]`).

**Ölçülen güncelleme gecikmeleri `[ÖLÇÜM]`, 10 Hz × 40 s idle:**

| sinyal | değişim sayısı / 400 örnek | ortalama Δt | çözünürlük |
|---|---|---|---|
| `acpi_fan/fan1_input` | 296 | 0,13 s | 1 RPM |
| `asus/fan1_input` | 37 | 1,05 s | 100 RPM |
| `asus/fan2_input` | 35 | 1,11 s | 100 RPM |
| `coretemp/temp1_input` | 12 | 2,89 s | 1000 m°C |
| `thermal_zone7/temp` | 51 | 0,80 s | 1000 m°C |
| `thermal_zone5/temp` | 52 | 0,78 s | 1000 m°C |
| `BAT1/voltage_now` | 24 | 1,58 s | 1000 µV |
| `BAT1/current_now` | 5 | 9,08 s | 1000 µA |

**Ve asıl kritik sayı — EC'nin fan denetleyici gecikmesi `[ÖLÇÜM]`:**

```
t = 20,0 s   16-thread AVX2 yük BAŞLADI
t = 20,8 s   paket sıcaklığı 48 → 63 °C  (0,8 s)
t = 20,0..43,0 s  acpi_fan1 idle bandında (2642..2743 RPM) — HİÇ KIMILDAMADI
t = 43,2 s   acpi_fan1 = 2982   ← ilk çıkış.  GECİKME = 23,2 s
t = 50,0 s   yük BİTTİ
t = 56,0 s   acpi_fan1 = 3406   ← TEPE, yük bittikten 6 s SONRA
t = 58,8 s   2570'e düşüş, sonra salınımlı sönüm
t = 65,0 s   idle bandına dönüş
```

> **Bu tek ölçüm, fan protokolünün tasarımını belirliyor.**
> Külliyattaki tüm "fan RPM'i izle" önerileri (03 §10 soru 3, 01 §15 soru 7)
> gecikmeyi hesaba katmıyor. **30 saniyelik bir A/B/A `pwm1_enable=1`'in
> etkisini ölçemez** — hatta yanlış işaretli sonuç verir (yük fazının RPM'i
> düşük, sonraki idle fazının RPM'i yüksek çıkar; §4'teki ham veride tam olarak
> bu görülüyor: B fazı ortalaması 2760 RPM, A2 fazı ortalaması 2812 RPM).
> **Faz süresi ≥ 90 s, ve her fazın ilk 45 saniyesi atılır.**

---

## 4. GÜRÜLTÜ TABANI — ölçülmüş, eşikler buradan türetildi

Yöntem: A/B/A deseni (A1 boş 20 s → B yük 30 s → A2 boş 25 s), 5 Hz örnekleme,
375 örnek. Ayrıca ayrı bir 10 Hz × 40 s tamamen boş ölçüm. Her sinyal için
**5 saniyelik pencere ortalamalarının** standart sapması hesaplandı — karar
tek örneğe değil pencere ortalamasına dayandığı için doğru gürültü ölçüsü budur.

### 4.1 Faz ortalamaları `[ÖLÇÜM]`

| sinyal | A1 (boş) | B (16-thread AVX2) | A2 (boş) |
|---|---|---|---|
| paket sıcaklığı (°C) | 48,4 ± 0,8 | **65,4 ± 3,4** | 52,4 ± 3,5 |
| TCPU (°C) | 47,6 ± 1,6 | **64,9 ± 2,9** | 51,2 ± 2,4 |
| `asus/fan1_input` (RPM) | 2634 ± 47 | 2714 ± 135 | 2761 ± 200 |
| `asus/fan2_input` (RPM) | 2370 ± 46 | 2429 ± 125 | 2472 ± 195 |
| `acpi_fan/fan1_input` (RPM) | 2683 ± 25 | 2761 ± 130 | 2813 ± 195 |
| 16 CPU ortalama frekans (MHz) | 1710 ± 354 | **2945 ± 229** | 1642 ± 354 |
| `BAT1` gücü (W) | 0,0 ± 0,0 | **12,9 ± 5,2** | 2,6 ± 5,9 |

⚠️ Fan satırlarının **B < A2** olması gerçek bir ölçüm, arıza değil — §3.7'deki
23 s gecikmenin doğrudan sonucu.

### 4.2 5 saniyelik pencere ortalamalarının dağılımı — **eşiklerin dayanağı** `[ÖLÇÜM]`

```
A1 (tamamen boş, termal olarak oturmuş):
   w0: ortMHz=1618,9  pkgC=48,72  acpiFan=2690,6
   w1: ortMHz=1865,0  pkgC=48,00  acpiFan=2676,3
   w2: ortMHz=1606,7  pkgC=48,68  acpiFan=2689,6
   w3: ortMHz=1750,3  pkgC=48,24  acpiFan=2677,0
   → pencere-ortalaması std:  MHz = 105,6   pkgC = 0,30   fan = 6,7

B (sabit 16-thread yük):
   w0: 2872,9 / 61,76 / 2690,6
   w1: 2966,1 / 64,64 / 2705,0
   w2: 2941,8 / 64,60 / 2697,9
   w3: 3107,7 / 68,00 / 2680,6
   w4: 2808,8 / 66,04 / 2808,7
   w5: 2970,9 / 67,32 / 2981,0
   → pencere-ortalaması std:  MHz = 92,5   pkgC = 2,05   fan = 107,4

A2 (boş ama soğumakta — SÜRÜKLENME içeriyor):
   → pencere-ortalaması std:  MHz = 100,1   pkgC = 1,72   fan = 131,8
```

> B ve A2'deki yüksek `fan` std'si gürültü değil, **fanın hâlâ hareket
> hâlinde olması** — yani gecikmenin kendisi. Gerçek fan gürültü tabanı A1'deki
> **6,7 RPM**'dir ve yalnız fan oturduktan sonra geçerlidir.

### 4.3 Türetilen karar eşikleri

**Kural:** eşik = `3 × σ_pencere` (yaklaşık %99,7 güven), pencere süresi 5 s.
Pencereyi `k` kat uzatmak σ'yı ≈ `√k` kat düşürür (bağımsız örnek varsayımı,
`CIKARIM`). Aşağıdaki tablo hem 5 s hem 30 s pencere için verildi.

| metrik | enstrüman | σ (5 s pencere) `[ÖLÇÜM]` | eşik @5 s (3σ) | σ (30 s, √6 ile) | **eşik @30 s (3σ)** |
|---|---|---|---|---|---|
| CPU fan RPM | `acpi_fan/fan1_input` | **6,7 RPM** | 20 RPM | 2,7 RPM | **8 RPM** |
| CPU fan RPM (kötü yol) | `asus/fan1_input` | ≥ 28,9 RPM (kuantizasyon) | 87 RPM | 11,8 | **36 RPM** |
| GPU fan RPM | `asus/fan2_input` | ≥ 28,9 RPM | 87 RPM | 11,8 | **36 RPM** |
| paket sıcaklığı (oturmuş) | `coretemp/temp1_input` | **0,30 °C** | 0,9 °C | 0,12 °C | **0,4 °C** |
| paket sıcaklığı (yük altında) | aynı | 2,05 °C | 6,2 °C | 0,84 °C | **2,5 °C** |
| ortalama frekans (16 CPU) | `scaling_cur_freq` | **92–106 MHz** | 320 MHz | 43 MHz | **130 MHz** |
| iş miktarı (throughput) | `gu-load` | CV %2,53; A/B/A fark std %3,40 | — | — | **%10** (3 × 3,40) |
| pil gücü | `BAT1` | 5,2 W (yük altında) | 15,6 W | 2,1 W | **6,4 W** |
| paket gücü (RAPL) | `energy_uj` / perf | **ÖLÇÜLEMEDİ (izin yok)** | — | — | **eşik belirlenemedi** |
| uncore frekansı | `current_freq_khz` | **ÖLÇÜLEMEDİ (0400)** | — | — | **eşik belirlenemedi** |
| dGPU gücü | NVML | **ÖLÇÜLMEDİ (kart uykuda)** | — | — | **eşik belirlenemedi** |

### 4.4 Eşiği belirlenemeyen üç metrik — ne yapılmalı

**(a) `PkgWatt` / `energy_uj` — projenin en önemli metriği, eşiği yok.**
Ölçülemedi çünkü `energy_uj` 0400, `/dev/cpu/*/msr` 0600, `perf_event_paranoid=2`.

> **KULLANICININ ÇALIŞTIRACAĞI ÖLÇÜM (eşiği türetmek için, ~4 dakika):**
> ```bash
> # 1) perf PMU'yu geçici olarak aç
> sudo sysctl -w kernel.perf_event_paranoid=0
>
> # 2) tamamen boş, 12 × 5 s pencere → σ_boş
> for i in $(seq 12); do ./rapl-perf 5; done | grep energy-pkg
>
> # 3) sabit yük altında, 12 × 5 s pencere → σ_yük
> ./gu-load 16 70 >/dev/null &
> sleep 5; for i in $(seq 12); do ./rapl-perf 5; done | grep energy-pkg
> wait
>
> # 4) geri al
> sudo sysctl -w kernel.perf_event_paranoid=2
> ```
> Eşik = `3 × pstdev(yük penceresi watt değerleri)`.
> **Beklenti (CIKARIM, doğrulanmadı):** σ ≈ 0,5–1,5 W → eşik ≈ 2–5 W.
> Bu sayı ölçülmeden protokol 3'ün (RAPL) kararı **verilemez**.

**(b) uncore frekansı** — `current_freq_khz` 0400. Root'la aynı yöntemle
(12 × 5 s boş + 12 × 5 s yük) türetilir. Ancak uncore, RAPL kolu için ikincil
metriktir; öncelikli değil.

**(c) dGPU gücü** — kart `suspended`. Ölçüm ancak kart uyanıkken yapılabilir ve
**uyandırmak testin kendisini değiştirir** (D3cold'dan çıkmak güç profilini
tamamen kaydırır). Protokol 6, dGPU kolunu **yalnız kart zaten uyanıkken**
çalıştırır; uykudaysa `YazildiEtkiOlculemedi` döner.

### 4.5 Sürüklenme (drift) ve A/B/A'nın neyi düzelttiği

`gu-load` tekrarlanabilirlik testinde **doğrusal sürükleme eğimi ölçülen ~0
(−0,00 %/koşu)** çıktı `[ÖLÇÜM]` — yani bu makinede 7 × 16 s'lik bir dizide
monoton ısı birikimi kaynaklı sistematik kayma **yok**. Kalan varyans rastgele.

**Buna rağmen A/B/A zorunlu**, çünkü:
1. Sürüklenme yokluğu **bu koşulda** ölçüldü (10 s soğuma, hafif yük). PL1'i
   düşüren bir testte B fazı çok daha uzun ve sıcak olur; sürüklenme oradan gelir.
2. Fan gecikmesi (23 s) tam olarak bir sürüklenme kaynağıdır ve A/B/A tarafından
   **kısmen** iptal edilir (A1 ve A2 ortalanınca).
3. Arka plan yükü (tarayıcı, kabuk) zamanla değişiyor; A1 ve A2'nin ortalaması
   bunu ilk mertebeden temizler.

**Kullanılan istatistik:**
```
A_ref  = (A1_ortalama + A2_ortalama) / 2      ← doğrusal sürüklenme iptali
fark   = B_ortalama − A_ref
karar  : |fark| > esik   →  Uygulandi
         |fark| ≤ esik   →  YazildiEtkiYok
```
En az **3 tekrar** (A1 B A2 B A3 …) ve tekrarların medyanı alınır; tek bir
A/B/A'nın `|max|` hatası ölçüldü: throughput için **%5,40**.

---

## 5. (C) PROTOKOL TASARIMI

### 5.0 Ortak altyapı — üç dosya

Hepsi `~/gu-harness/` altına konur. **Harici bağımlılık yok:** yalnız `gcc`,
`python3` (stdlib) ve `coreutils`. Üçü de bu makinede derlendi/çalıştırıldı.

#### 5.0.1 `gu-load.c` — deterministik AVX2-FMA yük üreteci

Derleme ve tekrarlanabilirlik ölçümü §3.6'da. `gcc`, `clang`, `cargo`, `rustc`
bu makinede kurulu `[ÖLÇÜM]`. CPU bayrakları: `aes avx avx2 sha_ni avx_vnni vaes`
— **AVX-512 YOK** `[ÖLÇÜM]`, bu yüzden çekirdek döngü AVX2/FMA.

```c
/* gu-load: harici bagimliligi olmayan, deterministik AVX2-FMA yuk ureteci.
 * Derleme:  gcc -O2 -mavx2 -mfma -pthread -o gu-load gu-load.c
 * Kullanim: ./gu-load <thread_sayisi> <saniye> [pin_baslangic_cpu]
 * Cikti   : toplam FMA islemi sayisi (is miktari) -> throughput metrigi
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

#### 5.0.2 `rapl-perf.c` — paket enerjisi, `energy_uj` ve `msr` cihazı OLMADAN

Bu makinede derlendi ve çalıştırıldı; `paranoid=2` ile **EACCES** verdi (§2.10).
`CAP_PERFMON` veya `paranoid=0` ile çalışır.

```c
/* rapl-perf: RAPL "power" PMU'sunu perf_event_open ile okur.
 * Derleme: gcc -O2 -o rapl-perf rapl-perf.c
 * Kullanim: ./rapl-perf <saniye>
 * Ayricalik: kernel.perf_event_paranoid <= 0  ya da  CAP_PERFMON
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
        fd[i] = perf_open(&a, -1, 0, -1, 0);   /* pid=-1, cpu=0 -> sistem geneli */
        if (fd[i] < 0) {
            printf("%-13s ACILAMADI: %s (errno %d)\n", evs[i], strerror(errno), errno);
            continue;
        }
        if (read(fd[i], &v0[i], 8) != 8) { printf("%-13s ilk okuma HATA\n", evs[i]); close(fd[i]); fd[i]=-1; }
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

#### 5.0.3 `gu-harness.py` — örnekleyici + A/B/A motoru + karar

Tek dosya, yalnız Python stdlib. **Düğümleri `name` ile çözer, indeks
önbelleğe almaz. `constraint_N`'i `constraint_N_name` ile çözer.**
Yazma işlemlerini kendi yapmaz — `--apply-cmd`/`--restore-cmd` ile verilen
komutları çalıştırır; o komutlar `sudo` içerir ve **kullanıcının onayıyla** çalışır.

```python
#!/usr/bin/env python3
# gu-harness.py — GU606AX guc/termal kolu ETKI olcum motoru
# Bagimlilik: yalnizca Python stdlib.
# Kullanim ornekleri en altta (--help).
import argparse, glob, json, os, statistics as st, subprocess, sys, time, signal

# ---------------------------------------------------------------- dugum cozme
def hwmon(name):
    """hwmon dugumunu ADIYLA coz. Indeks ASLA onbellege alinmaz."""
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
    """constraint indeksini ADIYLA coz — 0/1/2 ASLA sabitlenmez."""
    for i in range(8):
        p = '%s/constraint_%d_name' % (zone, i)
        try:
            if open(p).read().strip() == cname:
                return i
        except OSError:
            continue
    return None

# ---------------------------------------------------------------- okuyucular
class Sinyal:
    def __init__(self, ad, yol, olcek=1.0, birim=''):
        self.ad, self.yol, self.olcek, self.birim = ad, yol, olcek, birim
        self.fd = None
        try:
            self.fd = os.open(yol, os.O_RDONLY)
        except OSError as e:
            print('  ! acilamadi %-16s %s (%s)' % (ad, yol, e), file=sys.stderr)
    def oku(self):
        if self.fd is None:
            return None
        try:
            os.lseek(self.fd, 0, 0)
            return int(os.read(self.fd, 64).decode().split()[0]) * self.olcek
        except Exception:
            return None

def sinyal_seti(istek):
    """istek: set of anahtar. Var olmayanlari sessizce atlar."""
    A, F, C = hwmon('asus'), hwmon('acpi_fan'), hwmon('coretemp')
    tz5, tz7 = thermal_zone('TCPU'), thermal_zone('x86_pkg_temp')
    hepsi = {}
    if F: hepsi['acpi_fan1']  = Sinyal('acpi_fan1', F + '/fan1_input', 1, 'RPM')
    if A: hepsi['asus_fan1']  = Sinyal('asus_fan1', A + '/fan1_input', 1, 'RPM')
    if A: hepsi['asus_fan2']  = Sinyal('asus_fan2', A + '/fan2_input', 1, 'RPM')
    if C: hepsi['pkg_temp']   = Sinyal('pkg_temp',  C + '/temp1_input', 1e-3, 'C')
    if tz5: hepsi['tcpu']     = Sinyal('tcpu', tz5 + '/temp', 1e-3, 'C')
    if tz7: hepsi['x86pkg']   = Sinyal('x86pkg', tz7 + '/temp', 1e-3, 'C')
    hepsi['bat_cur']  = Sinyal('bat_cur',  '/sys/class/power_supply/BAT1/current_now', 1e-6, 'A')
    hepsi['bat_volt'] = Sinyal('bat_volt', '/sys/class/power_supply/BAT1/voltage_now', 1e-6, 'V')
    for i in range(os.cpu_count()):
        p = '/sys/devices/system/cpu/cpufreq/policy%d/scaling_cur_freq' % i
        if os.path.exists(p):
            hepsi['f%d' % i] = Sinyal('f%d' % i, p, 1e-3, 'MHz')
    thr = '/sys/devices/system/cpu/cpu0/thermal_throttle/package_throttle_count'
    if os.path.exists(thr):
        hepsi['throttle_cnt'] = Sinyal('throttle_cnt', thr, 1, 'adet')
    return {k: v for k, v in hepsi.items() if (not istek or k in istek or k.startswith('f'))}

def ort_mhz(rec, n):
    v = [rec['f%d' % i] for i in range(n) if rec.get('f%d' % i) is not None]
    return st.mean(v) if v else None

# ---------------------------------------------------------------- guvenlik
class Iptal(Exception):
    pass

def guvenlik_kontrol(rec, tavan_c):
    t = rec.get('pkg_temp')
    if t is not None and t > tavan_c:
        raise Iptal('paket sicakligi %.1f C > %.1f C' % (t, tavan_c))

# ---------------------------------------------------------------- yuk
class Yuk:
    def __init__(self, exe, nthread, sure, pin=None):
        self.exe, self.nthread, self.sure, self.pin = exe, nthread, sure, pin
        self.p = None
    def basla(self):
        if not self.exe:
            return
        argv = [self.exe, str(self.nthread), str(int(self.sure) + 10)]
        if self.pin is not None:
            argv.append(str(self.pin))
        self.p = subprocess.Popen(argv, stdout=subprocess.DEVNULL,
                                  stderr=subprocess.DEVNULL, start_new_session=True)
    def dur(self):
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

# ---------------------------------------------------------------- faz kosucu
def faz_kos(ad, sure, sig, hz, tavan_c, yuk=None, at_bas=0.0):
    """Tek faz. at_bas saniyesi ISINMA olarak atilir (istatistige girmez)."""
    if yuk: yuk.basla()
    rows, t0, n = [], time.monotonic(), 0
    try:
        while time.monotonic() - t0 < sure:
            t = time.monotonic() - t0
            rec = {'t': round(t, 3), 'faz': ad, 'isinma': t < at_bas}
            for k, s in sig.items():
                rec[k] = s.oku()
            guvenlik_kontrol(rec, tavan_c)
            rows.append(rec)
            n += 1
            uyku = t0 + n / hz - time.monotonic()
            if uyku > 0: time.sleep(uyku)
    finally:
        if yuk: yuk.dur()
    return rows

# ---------------------------------------------------------------- istatistik
def metrik(rows, faz, key, ncpu):
    v = []
    for r in rows:
        if r['faz'] != faz or r['isinma']:
            continue
        if key == 'ort_mhz':
            x = ort_mhz(r, ncpu)
        elif key == 'bat_w':
            c, u = r.get('bat_cur'), r.get('bat_volt')
            x = c * u if (c is not None and u is not None) else None
        else:
            x = r.get(key)
        if x is not None:
            v.append(x)
    return v

def karar(rows, key, esik, ncpu):
    """A/B/A: A_ref = (A1+A2)/2, fark = B - A_ref."""
    a1 = metrik(rows, 'A1', key, ncpu)
    b  = metrik(rows, 'B',  key, ncpu)
    a2 = metrik(rows, 'A2', key, ncpu)
    if not (a1 and b and a2):
        return None
    A = (st.mean(a1) + st.mean(a2)) / 2.0
    B = st.mean(b)
    fark = B - A
    return {
        'metrik': key, 'A1': st.mean(a1), 'A2': st.mean(a2), 'A_ref': A, 'B': B,
        'fark': fark, 'esik': esik,
        'A1_sd': st.pstdev(a1) if len(a1) > 1 else 0.0,
        'A2_sd': st.pstdev(a2) if len(a2) > 1 else 0.0,
        'B_sd':  st.pstdev(b)  if len(b)  > 1 else 0.0,
        'n': (len(a1), len(b), len(a2)),
        'sonuc': 'Uygulandi' if abs(fark) > esik else 'YazildiEtkiYok',
    }

# ---------------------------------------------------------------- on kosullar
def on_kosullar():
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
    # USB-C PD kaynagi -> adaptor tavani
    d['adaptor_w'] = None
    for p in glob.glob('/sys/class/power_supply/ucsi-source-psy-*'):
        try:
            if int(open(p + '/online').read()) == 1:
                v = int(open(p + '/voltage_now').read()) / 1e6
                i = int(open(p + '/current_max').read()) / 1e6
                d['adaptor_w'] = round(v * i, 1)
        except OSError:
            pass
    # dGPU uyanik mi (UYANDIRMADAN)
    d['dgpu'] = None
    for p in glob.glob('/sys/bus/pci/devices/*'):
        try:
            if open(p + '/vendor').read().strip() == '0x10de' and \
               open(p + '/class').read().strip().startswith('0x0300'):
                d['dgpu'] = open(p + '/power/runtime_status').read().strip()
                d['dgpu_pci'] = os.path.basename(p)
        except OSError:
            pass
    d['profil'] = None
    n = platform_profile_node('asus-wmi')
    if n:
        try: d['profil'] = open(n + '/profile').read().strip()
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

# ---------------------------------------------------------------- ana
def main():
    ap = argparse.ArgumentParser(description='GU606AX etki olcum harness (A/B/A)')
    ap.add_argument('--ad', required=True, help='protokol adi (dosya adinda kullanilir)')
    ap.add_argument('--apply-cmd', required=True, help='B fazindan ONCE calisacak komut (sudo icerir)')
    ap.add_argument('--restore-cmd', required=True, help='B fazindan SONRA calisacak komut')
    ap.add_argument('--metrik', required=True, help='karar metrigi: acpi_fan1|asus_fan2|pkg_temp|ort_mhz|bat_w|throttle_cnt')
    ap.add_argument('--esik', required=True, type=float, help='karar esigi (metrik birimi)')
    ap.add_argument('--faz-sure', type=float, default=60.0)
    ap.add_argument('--isinma', type=float, default=15.0, help='her fazin atilan bas kismi (s)')
    ap.add_argument('--hz', type=float, default=5.0)
    ap.add_argument('--tavan-c', type=float, default=95.0, help='IPTAL sicakligi')
    ap.add_argument('--yuk', default='', help='./gu-load yolu; bos ise yuk yok')
    ap.add_argument('--yuk-thread', type=int, default=os.cpu_count())
    ap.add_argument('--yuk-pin', type=int, default=None)
    ap.add_argument('--yuk-fazlar', default='A1,B,A2', help='hangi fazlarda yuk olsun')
    ap.add_argument('--tekrar', type=int, default=3)
    ap.add_argument('--out', default='/tmp/gu-harness')
    a = ap.parse_args()

    os.makedirs(a.out, exist_ok=True)
    ncpu = os.cpu_count()
    sig = sinyal_seti(None)
    ok = on_kosullar()
    print('# on kosullar:', json.dumps(ok, ensure_ascii=False))
    if ok['loadavg'] and ok['loadavg'] > 0.5:
        print('!! UYARI: loadavg=%.2f > 0.5 — arka plan gurultusu esikleri gecersiz kilabilir.'
              % ok['loadavg'], file=sys.stderr)

    yuk_fazlar = set(a.yuk_fazlar.split(','))
    def mkyuk(faz):
        if a.yuk and faz in yuk_fazlar:
            return Yuk(a.yuk, a.yuk_thread, a.faz_sure, a.yuk_pin)
        return None

    tum, kararlar = [], []
    try:
        for tekrar in range(a.tekrar):
            print('== tekrar %d/%d' % (tekrar + 1, a.tekrar))
            rows = []
            rows += faz_kos('A1', a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('A1'), a.isinma)
            subprocess.run(a.apply_cmd, shell=True, check=False)
            rows += faz_kos('B',  a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('B'),  a.isinma)
            subprocess.run(a.restore_cmd, shell=True, check=False)
            rows += faz_kos('A2', a.faz_sure, sig, a.hz, a.tavan_c, mkyuk('A2'), a.isinma)
            k = karar(rows, a.metrik, a.esik, ncpu)
            kararlar.append(k)
            tum += [dict(r, tekrar=tekrar) for r in rows]
            print('   ', json.dumps(k, ensure_ascii=False))
    except Iptal as e:
        print('!! IPTAL: %s' % e, file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)
    except KeyboardInterrupt:
        print('!! kullanici kesti — geri alma calistiriliyor', file=sys.stderr)
        subprocess.run(a.restore_cmd, shell=True, check=False)

    farklar = [k['fark'] for k in kararlar if k]
    ozet = {
        'protokol': a.ad, 'metrik': a.metrik, 'esik': a.esik,
        'on_kosullar': ok, 'tekrar': len(farklar),
        'farklar': farklar,
        'medyan_fark': st.median(farklar) if farklar else None,
        'sonuc': ('Uygulandi' if farklar and abs(st.median(farklar)) > a.esik
                  else ('YazildiEtkiYok' if farklar else 'YazildiEtkiOlculemedi')),
        'kararlar': kararlar,
    }
    p = os.path.join(a.out, a.ad + '.json')
    json.dump({'ozet': ozet, 'ham': tum}, open(p, 'w'), ensure_ascii=False)
    print('\n=== SONUC:', ozet['sonuc'], ' medyan fark =',
          ozet['medyan_fark'], ' esik =', a.esik)
    print('ham veri:', p)

if __name__ == '__main__':
    main()
```

**Doğrulama notu:** yukarıdaki dosyanın örnekleyici çekirdeği (`Sinyal`, `faz_kos`,
`karar`) bu makinede §4'ün tüm sayılarını üretmek için fiilen çalıştırıldı;
`--apply-cmd`/`--restore-cmd` kısmı **root gerektirdiği için çalıştırılmadı**
(görevin güvenlik sınırı). Kullanıcının ilk işi §5.1'i çalıştırıp motoru
uçtan uca doğrulamak olmalı — o protokol en zararsız olanı.

---

### 5.1 PROTOKOL 1 — `platform_profile` (quiet / balanced / performance)

| | |
|---|---|
| **Kol** | `asus-wmi` sürücü düğümü `profile` |
| **Birincil etki metriği** | `throttle_thermal_policy` (0/1/2) — **anlık, deterministik** |
| **İkincil etki metriği** | `acpi_fan/fan1_input` (RPM), sabit yük altında |
| **Termal risk** | **düşük** |
| **Süre** | teyit 10 s; RPM etkisi için 3 × 3 × 90 s ≈ 13,5 dk |

**Neden iki metrik.** `ttp` etkisi *ikili ve anında* — külliyat bunu zaten
doğrulamış (`quiet` yazınca `ttp` 1→2). Bu, `Uygulandi` için **yeterli**dir ve
ölçüm gerektirmez. Ama "profil gerçekten fanı değiştiriyor mu" sorusu ayrı ve
yalnız RPM ile cevaplanır.

**Adım 1 — anlık teyit (root gerekir, kullanıcı çalıştırır):**

```bash
#!/bin/bash
# p1-anlik.sh — profil yaziminin ANLIK etki teyidi. sudo ile calistir.
set -u
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
TTP=/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy
# 04-sysfs-haritasi.md'de olculmus esleme: quiet=2 balanced=0 performance=1
declare -A BEKLENEN=( [quiet]=2 [balanced]=0 [performance]=1 )

ESKI=$(cat "$PP/profile"); ESKI_TTP=$(cat "$TTP")
echo "baslangic: profil=$ESKI ttp=$ESKI_TTP  dugum=$PP"
for prof in quiet balanced performance; do
  if ! grep -qw "$prof" "$PP/choices"; then echo "$prof: choices'ta YOK, atlandi"; continue; fi
  if ! echo "$prof" > "$PP/profile" 2>/tmp/p1.err; then
    echo "$prof: Reddedildi errno=$(cat /tmp/p1.err)"; continue
  fi
  sleep 0.25;  T1=$(cat "$TTP"); P1=$(cat "$PP/profile")
  sleep 1.75;  T2=$(cat "$TTP"); P2=$(cat "$PP/profile")
  if [ "$P1" != "$prof" ]; then echo "$prof: geri okuma TUTMADI ($P1)"; continue; fi
  if [ "$T1" = "${BEKLENEN[$prof]}" ] && [ "$T2" = "${BEKLENEN[$prof]}" ]; then
    echo "$prof: Uygulandi   ttp=$T1 (+250ms) / $T2 (+2s)"
  elif [ "$T1" = "${BEKLENEN[$prof]}" ] && [ "$T2" != "$T1" ]; then
    echo "$prof: GeriAlindi  ttp 250ms'te $T1, 2s'te $T2  <- BASKASI EZDI"
  else
    echo "$prof: YazildiEtkiYok  ttp=$T1/$T2 beklenen=${BEKLENEN[$prof]}"
  fi
done
echo "$ESKI" > "$PP/profile"; echo "geri alindi: $(cat "$PP/profile") ttp=$(cat "$TTP")"
```

> **Kritik ön koşul (külliyattan):** `asusd` ve `ppd` aynı düğüme yazıyor.
> Testten önce ikisini durdurmak, "kimin ezdiğini" ayırmanın tek yolu:
> ```bash
> sudo systemctl stop asusd power-profiles-daemon
> # ... test ...
> sudo systemctl start asusd power-profiles-daemon
> ```
> `asusd` ayakta bırakılırsa `GeriAlindi` çıkması **beklenen** sonuçtur ve bu da
> ayrı bir değerli ölçümdür (tuzak 3b'nin canlı üretimi).

**Adım 2 — fan etkisi (A/B/A):**

```bash
# p2-profil-fan.sh — profil degisiminin FAN etkisi. sudo ile calistir.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
python3 gu-harness.py \
  --ad p1-profil-quiet-vs-performance \
  --metrik acpi_fan1 --esik 8 \
  --faz-sure 90 --isinma 45 --hz 5 --tavan-c 90 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "echo quiet       > $PP/profile" \
  --restore-cmd "echo performance > $PP/profile"
```

- **Isınma 45 s** — §3.7'de ölçülen 23,2 s fan gecikmesinin ~2 katı.
- **Faz 90 s** → istatistiğe giren pencere 45 s.
- **Eşik 8 RPM** — §4.3, `acpi_fan1`, 30 s pencere. Muhafazakâr olmak için
  **20 RPM** (5 s pencere eşiği) de kullanılabilir.
- Yük **her üç fazda da** açık — fanı sabit bir termal yükte tutar, tek değişken
  profildir.

**Beklenti (CIKARIM, ölçülmedi):** `quiet` (ttp=2) fan eğrisi `performance`'tan
belirgin düşük olduğu için fark **yüzlerce RPM** olmalı; 8 RPM eşiği fazlasıyla
aşılır. Aksi çıkarsa bu **büyük bir bulgu**: profil `ttp`'yi değiştiriyor ama
EC fan eğrisini değiştirmiyor demektir.

---

### 5.2 PROTOKOL 2 — EPP (`energy_performance_preference`)

| | |
|---|---|
| **Kol** | `cpufreq/policyN/energy_performance_preference`, **16 policy'nin hepsi** |
| **Birincil etki metriği** | `ort_mhz` (16 CPU `scaling_cur_freq` ortalaması), **sabit yük altında** |
| **İkincil** | `gu-load` throughput; `PkgWatt` (root varsa) |
| **Termal risk** | **düşük–orta** (sürekli yük) |
| **Süre** | 3 × 3 × 45 s ≈ 7 dk |

**Neden yük şart.** EPP boştayken hiçbir şey yapmaz. `epp=performance` ile
`epp=power` arasındaki fark yalnız **iş varken** ortaya çıkar. §4.1'deki boş faz
ortalaması 1710 MHz, yük faz ortalaması 2945 MHz — yani ölçüm penceresi
yükün içinde olmalı.

```bash
#!/bin/bash
# p2-epp.sh — EPP etkisi. sudo ile calistir.
# TUM policy'lere yazar (kural 3: EPP profilden BAGIMSIZ uygulanir).
epp_yaz() { for p in /sys/devices/system/cpu/cpufreq/policy*; do
              echo "$1" > "$p/energy_performance_preference" 2>/dev/null; done; }
export -f epp_yaz

python3 gu-harness.py \
  --ad p2-epp-power-vs-performance \
  --metrik ort_mhz --esik 130 \
  --faz-sure 45 --isinma 10 --hz 5 --tavan-c 95 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   'bash -c "epp_yaz power"' \
  --restore-cmd 'bash -c "epp_yaz performance"'
```

- **Eşik 130 MHz** — §4.3, `ort_mhz`, 30 s pencere (35 s efektif pencere).
- **Geri okuma zorunlu:** `apply` sonrası 16 policy'nin **hepsi** okunmalı;
  biri bile tutmadıysa sonuç `Reddedildi` ya da kısmi. `gu-harness.py` bunu
  yapmıyor — ek adım:

```bash
# EPP geri okuma teyidi (apply sonrasi, ayri calistir)
for p in /sys/devices/system/cpu/cpufreq/policy*; do
  printf '%s=%s\n' "$(basename $p)" "$(cat $p/energy_performance_preference)"
done | sort | uniq -c
# 16 satirin hepsi ayni degeri gostermeli. Farkliysa: kismi yazim.
```

> ⚠️ **`asusd`'nin EPP'yi ezme arızası (külliyat, `01-donanim-gercekleri.md`,
> 2026-07-31).** `platform_profile_linked_epp: true` iken asusd inotify ile
> uyanıp EPP'yi `performance`'a geri alıyor — **75 ms içinde**. Bu protokol
> `asusd` ayaktayken çalıştırılırsa `GeriAlindi` üretir.
> Testten önce: `busctl --system get-property xyz.ljones.Asusd /xyz/ljones
> xyz.ljones.Platform PlatformProfileLinkedEpp` → `b false` olmalı.

---

### 5.3 PROTOKOL 3 — RAPL PL1 / PL2, MSR ve MMIO ayrı ayrı ve birlikte

**Bu, dosyanın en önemli protokolü** ve tek başına dört açık soruyu cevaplıyor.

| | |
|---|---|
| **Kol** | `intel-rapl:0` ve `intel-rapl-mmio:0`, `long_term` / `short_term` |
| **Birincil etki metriği** | **`PkgWatt`** (root/`CAP_PERFMON` gerekir) |
| **Yedek metrik (ayrıcalıksız)** | `ort_mhz`, `pkg_temp` |
| **Termal risk** | **orta** — 60+ s tam yük |
| **Süre** | senaryo başına 3 × 3 × 90 s ≈ 13,5 dk; **altı senaryo → ~80 dk** |

#### 5.3.1 Ön koşullar — atlanırsa sonuç geçersiz

```bash
#!/bin/bash
# p3-onkosul.sh — RAPL protokolunun on kosullari. sudo GEREKMEZ.
echo "--- adaptor"
for p in /sys/class/power_supply/ucsi-source-psy-*; do
  [ "$(cat $p/online 2>/dev/null)" = 1 ] || continue
  v=$(cat $p/voltage_now); i=$(cat $p/current_max)
  echo "  $(basename $p): $((v/1000000)) V x $((i/1000000)) A = $((v/1000000*i/1000000)) W"
done
echo "  ACAD online = $(cat /sys/class/power_supply/ACAD/online)"
echo "--- BIOS kilidi (bos olmali)"
journalctl -k -b | grep -i "locked by BIOS" || echo "  kilit YOK  ✔"
echo "--- MMIO bolgesi var mi"
for d in /sys/class/powercap/intel-rapl-mmio:*; do
  [ -f "$d/name" ] && echo "  $d name=$(cat $d/name) enabled=$(cat $d/enabled 2>/dev/null)"
done
echo "--- DPTF izin verilen aralik"
P=/sys/devices/pci0000:00/0000:00:04.0/power_limits
for f in $P/*; do echo "  $(basename $f) = $(cat $f)"; done
echo "--- perf PMU erisimi"
echo "  perf_event_paranoid = $(cat /proc/sys/kernel/perf_event_paranoid)"
./rapl-perf 1 | sed 's/^/  /'
echo "--- arka plan"
echo "  loadavg = $(cut -d' ' -f1-3 /proc/loadavg)"
```

**Geçme kriteri:**
- Adaptör gücü ≥ hedef PL1 + 25 W. **45 W adaptörle PL1 = 110 W testi yapılmaz**
  → `YazildiEtkiOlculemedi(OnKosulYok("45 W adaptor"))`.
  Bu adaptörle **anlamlı test aralığı ≈ 15–35 W**'tır (`CIKARIM`).
- `locked by BIOS` satırı yok.
- `rapl-perf` bir sayı döndürüyor (yoksa `sudo sysctl -w kernel.perf_event_paranoid=0`).

#### 5.3.2 Altı senaryo

`X_YUKSEK` ve `X_DUSUK` iki PL1 değeri. **45 W adaptörle önerilen:**
`YUKSEK = 35 W`, `DUSUK = 15 W` (ikisi de adaptörün altında, fark 20 W ≫ eşik).
240 W barrel adaptörle: `YUKSEK = 110 W`, `DUSUK = 45 W`.

| # | senaryo | yazılan | soru |
|---|---|---|---|
| S1 | **MSR PL1** | `intel-rapl:0` `long_term` | MSR yolu tek başına etkili mi |
| S2 | **MMIO PL1** | `intel-rapl-mmio:0` `long_term` | MMIO yolu tek başına etkili mi |
| S3 | **İkisi birden PL1** | ikisi de | birlikte yazınca fark var mı |
| S4 | **MSR PL2** | `intel-rapl:0` `short_term` | `min==max==110W` gerçekten kilit mi |
| S5 | **MMIO PL2** | `intel-rapl-mmio:0` `short_term` | aynı soru MMIO'da |
| S6 | **PL1 tau** | `constraint_<long_term>_time_window_us` | tau yazılabiliyor mu, etkisi ne |

#### 5.3.3 Ortak yazma yardımcısı

```bash
#!/bin/bash
# rapl-yaz.sh <control-type> <zone-name> <constraint-name> <uW>
# Ornek: rapl-yaz.sh intel-rapl package-0 long_term 15000000
# INDEKS SABITLENMEZ: hem zone hem constraint ADIYLA cozulur.
set -u
CT=$1; ZN=$2; CN=$3; VAL=$4
ZONE=""
for d in /sys/class/powercap/${CT}:*; do
  [ -f "$d/name" ] || continue
  [ "$(cat $d/name)" = "$ZN" ] && ZONE="$d" && break
done
[ -n "$ZONE" ] || { echo "zone bulunamadi: $CT/$ZN" >&2; exit 2; }
IDX=""
for i in 0 1 2 3 4 5 6 7; do
  [ -f "$ZONE/constraint_${i}_name" ] || continue
  [ "$(cat $ZONE/constraint_${i}_name)" = "$CN" ] && IDX=$i && break
done
[ -n "$IDX" ] || { echo "constraint bulunamadi: $CN" >&2; exit 2; }
F="$ZONE/constraint_${IDX}_power_limit_uw"
ONCE=$(cat "$F")
if ! echo "$VAL" > "$F" 2>/tmp/rapl.err; then
  echo "Reddedildi $CT/$ZN/$CN: $(cat /tmp/rapl.err)"; exit 1
fi
sleep 0.25; G1=$(cat "$F")
sleep 1.75; G2=$(cat "$F")
echo "$CT/$ZN/$CN: once=$ONCE yazilan=$VAL geri250ms=$G1 geri2s=$G2"
[ "$G1" != "$VAL" ] && echo "  !! GERI OKUMA TUTMADI (DPTF adimi 0,5 W — kafese oturt)"
[ "$G2" != "$G1" ]  && echo "  !! GeriAlindi: 2 s icinde degisti"
exit 0
```

#### 5.3.4 Koşucu

```bash
#!/bin/bash
# p3-rapl.sh — RAPL PL etki testi. sudo ile calistir.
# ADAPTORE GORE AYARLA:
YUKSEK=35000000     # 35 W  (240 W adaptorde 110000000)
DUSUK=15000000      # 15 W  (240 W adaptorde  45000000)

kos() {  # $1=ad  $2=apply  $3=restore
  python3 gu-harness.py \
    --ad "$1" --metrik ort_mhz --esik 130 \
    --faz-sure 90 --isinma 30 --hz 5 --tavan-c 95 \
    --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
    --tekrar 3 --apply-cmd "$2" --restore-cmd "$3"
}

kos p3-S1-msr-pl1 \
  "./rapl-yaz.sh intel-rapl package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 long_term $YUKSEK"

kos p3-S2-mmio-pl1 \
  "./rapl-yaz.sh intel-rapl-mmio package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl-mmio package-0 long_term $YUKSEK"

kos p3-S3-ikisi-pl1 \
  "./rapl-yaz.sh intel-rapl package-0 long_term $DUSUK; ./rapl-yaz.sh intel-rapl-mmio package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 long_term $YUKSEK; ./rapl-yaz.sh intel-rapl-mmio package-0 long_term $YUKSEK"

kos p3-S4-msr-pl2 \
  "./rapl-yaz.sh intel-rapl package-0 short_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 short_term 110000000"

kos p3-S5-mmio-pl2 \
  "./rapl-yaz.sh intel-rapl-mmio package-0 short_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl-mmio package-0 short_term 110000000"
```

#### 5.3.5 Süre gerekçesi — bu sayı τ'dan geliyor

```
PL1 tau           = 27,98 s          [OLCUM]
isinma (atilan)   = 30 s   > tau     -> RAPL ortalama penceresi dolmus olur
olcum penceresi   = 60 s   > 2*tau   -> kararli hal
faz toplam        = 90 s
A1+B+A2           = 270 s = 4,5 dk   -> "en fazla 5 dakika" kuralina uyar
tekrar 3          = 13,5 dk (protokol basina)
```

**PL2 için (S4/S5)** τ = 976 µs olduğundan ısınma 10 s, faz 30 s yeterlidir;
ama `ort_mhz` enstrümanının kendisi yavaş olduğu için 30 s'nin altına inilmez.

#### 5.3.6 Karar kuralı ve `PkgWatt` ile güçlendirme

Ayrıcalıksız yedek (`ort_mhz`, eşik 130 MHz) **düşük duyarlılıklı**: PL1'i
35 W'tan 15 W'a düşürmek frekansı yüzlerce MHz düşürmeli, o yüzden yeter.
Ama küçük PL değişimlerinde yetmez.

**`PkgWatt` ile eş zamanlı ölçüm (önerilen, root):** `gu-harness.py`'ı
çalıştırırken paralel olarak

```bash
sudo turbostat --interval 1 --Summary --show PkgWatt,Avg_MHz,PkgTmp \
     --out /tmp/gu-harness/p3-S1-turbostat.txt &
TS=$!
# ... gu-harness.py ...
kill $TS
```

ve karar `PkgWatt` üzerinden verilir. **Eşiği §4.4(a) ölçümüyle türet.**
Şu an **eşik belirlenemedi**, o yüzden `PkgWatt` bu dosyada birincil karar
metriği olarak *tanımlanamıyor* — sadece protokolü ve eşiği türetme yöntemi
tanımlanıyor.

#### 5.3.7 Yorumlama tablosu — altı senaryonun kombinasyonları ne anlatır

| S1 (MSR) | S2 (MMIO) | S3 (ikisi) | yorum |
|---|---|---|---|
| Uygulandi | Uygulandi | Uygulandi | İkisi aynı kaydın aynası; `gud` **birini** yazsın yeter |
| YazildiEtkiYok | Uygulandi | Uygulandi | **BIOS MMIO'dan limitliyor** — Zhang Rui'nin tarif ettiği durum. `gud` MMIO yazmalı |
| Uygulandi | YazildiEtkiYok | Uygulandi | MSR gerçek kol; MMIO ölü |
| YazildiEtkiYok | YazildiEtkiYok | **Uygulandi** | Etkin limit **min(MSR, MMIO)**; ikisi de yazılmalı |
| YazildiEtkiYok | YazildiEtkiYok | YazildiEtkiYok | **RAPL bu makinede gerçek sınırlayıcı değil** — EC/firmware kontrol ediyor. `01-donanim-gercekleri.md`'nin "üretici RAPL'i açık bırakıp sınırlamayı gömülü denetleyicide yapıyor" uyarısı doğrulanmış olur |

**Son satır çıkarsa** `gud` RAPL kolunu `YazildiEtkiYok` olarak *kalıcı* işaretlemeli
ve GUI'de "bu makinede etkisiz" göstermeli — külliyatın `gpu_mux_mode` için
yaptığının aynısı.

---

### 5.4 PROTOKOL 4 — Fan eğrisi + `pwmN_enable`

**Bu protokolün özel bir zorluğu var:** külliyat (`03-kernel-suruculer.md` §4.4)
kernel kaynağından kanıtladı ki **fan eğrisi geri okuması sürücü RAM cache'inden
geliyor** (`fan_curve_show()` → `data->percents[index]`, firmware'e hiç gidilmiyor).
Yani bu kolda "yaz, geri oku, doğrula" **hiçbir şey doğrulamaz** — RPM ölçümü
tek geçerli kanıttır. Ve §3.7'de ölçülen **23,2 s EC gecikmesi** bunu zorlaştırır.

| | |
|---|---|
| **Kol** | `asus_custom_fan_curve` hwmon: `pwm1_enable`, `pwm1_auto_pointN_{temp,pwm}` |
| **Birincil etki metriği** | `acpi_fan/fan1_input` (CPU), `asus/fan2_input` (GPU) |
| **Termal risk** | **YÜKSEK** — eğri düşürülürse soğutma azalır |
| **Süre** | 3 × 3 × 120 s = 18 dk |

#### 5.4.1 ⚠️ `pwmN_enable` semantiği — külliyatın kendi içinde çelişkisi

| kaynak | iddia |
|---|---|
| `01-donanim-gercekleri.md`, `04-sysfs-haritasi.md`, `02-yol-haritasi.md` | `2` = özel eğri devrede, `1` = firmware eğrisi |
| `03-kernel-suruculer.md` §4.2 (**kernel kaynağından**) | **`1` = özel eğri AÇIK**, `2` = firmware eğrisi, `3` = fabrikayı yeniden oku + kapat |
| hwmon ABI (`Documentation/ABI/testing/sysfs-class-hwmon`) | `1` = manual, `2+` = automatic |

**`03` doğru.** Bu dosya onun tarafında. **Bu makinede şu an:**
```
asus_custom_fan_curve/pwm1_enable = 2      → ozel egri KAPALI, firmware egrisi   [ÖLÇÜM]
asus_custom_fan_curve/pwm2_enable = 2      → ayni                                 [ÖLÇÜM]
asus/pwm1_enable                  = 2                                             [ÖLÇÜM]
asus/pwm2_enable                  = 0      ← FARKLI! asus hwmon'unda 0            [ÖLÇÜM]
```
⚠️ `asus/pwm2_enable = 0` — hwmon ABI'sinde `0` = "fan tam hızda / kontrol yok".
Bu değerin ne anlama geldiği **bilinmiyor**; `asus` hwmon'unun `pwm2_enable`'ı
`asus_custom_fan_curve`'ünkiyle **aynı şey değil**. Protokol 4 önce bunu ayırmalı
(adım 0).

#### 5.4.2 ⚠️ YENİ ÇELİŞKİ ÖLÇÜLDÜ: eğri değerleri profile göre değişiyor

`04-sysfs-haritasi.md` (2026-07-30, `ttp=2` yani **quiet**) ile bugünkü ölçüm
(2026-07-31 21:31, `ttp=1` yani **performance**) yan yana:

| nokta | belge (quiet) temp/pwm | **bugün (performance)** temp/pwm `[ÖLÇÜM]` |
|---|---|---|
| 1 | 0 / 2 | **0 / 28** |
| 2 | 55 / 12 | **57 / 45** |
| 3 | 59 / 28 | **61 / 56** |
| 4 | 63 / 45 | **65 / 86** |
| 5 | 67 / 56 | **69 / 112** |
| 6 | 71 / 86 | **73 / 130** |
| 7 | 75 / 112 | **78 / 160** |
| 8 | 79 / 130 | **83 / 181** |

GPU eğrisi de aynı şekilde kaymış (belge `0/2 49/12 … 71/117`, bugün
`0/28 45/43 50/56 55/81 60/102 65/117 70/155 75/181`).

**Bugünkü değerler, belgedekilerin iki pozisyon sola kaymış hali** —
`[2,12,28,45,56,86,112,130]` → `[28,45,56,86,112,130,160,181]`.

**Açıklama (`CIKARIM`, güçlü):** `fan_curve_get_factory_default()` kernel kodunda
`asus->throttle_thermal_policy_mode`'a göre farklı bir DSTS sorgusu yapıyor
(kod içinde mode 1↔2 takas ediliyor: *"DEVID_<C/G>PU_FAN_CURVE is switched for
OVERBOOST vs SILENT"*). Profil değişince sürücü **o profilin fabrika eğrisini**
yeniden okuyor. İki ölçüm iki farklı profilde alındığı için değerler farklı.

**Bunun harness'e sonucu — yeni ve zorunlu bir kural:**
> **Fan eğrisi okuması ve yazması PROFİLE BAĞLIDIR.** `gud` eğriyi saklarken
> hangi profilde okuduğunu da saklamalı; profil değişince cache **geçersizdir**.
> Protokol 4 profili sabitlemeden çalıştırılamaz.
> Alternatif açıklama (`CIKARIM`, daha zayıf): arada `asusd` yeni bir eğri yazdı.
> **Ayırma testi:** `asusd` durdurulmuş halde `ttp` 2↔1 arası değiştirilip
> eğri her seferinde okunur; değerler profille beraber değişiyorsa birinci
> açıklama doğrulanır. **Bu ölçüm 5 dakikadan kısa ve termal olarak risksiz.**

```bash
#!/bin/bash
# p4-adim0-profil-egri-bagi.sh — egrinin profile bagli olup olmadigini ayirir.
# sudo ile calistir. Termal risk YOK.
sudo systemctl stop asusd 2>/dev/null
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
      [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
ESKI=$(cat "$PP/profile")
egri() { for i in 1 2 3 4 5 6 7 8; do
           printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)";
         done; echo; }
for prof in quiet balanced performance; do
  grep -qw "$prof" "$PP/choices" || continue
  echo "$prof" > "$PP/profile" || continue
  sleep 1
  printf '%-12s ttp=%s  cpu-egri: ' "$prof" "$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
  egri
done
echo "$ESKI" > "$PP/profile"
sudo systemctl start asusd 2>/dev/null
```

#### 5.4.3 ⚠️ Yazma kafesi — `ceil`, `floor` DEĞİL

`03-kernel-suruculer.md` §4.3 kernel kaynağından çıkardı:
```
sürücü okuma: raw = (255 * yüzde) / 100      (tamsayı → floor)
sürücü yazma: yüzde = (100 * raw) / 255      (tamsayı → floor)
floor kafesi 101 yüzde değerinin 95'inde round-trip BOZUYOR
ceil  kafesi 101 değerin 0'ında bozuyor        ← DOĞRU KAFES
raw = ceil(yüzde * 255 / 100)
```
`01-donanim-gercekleri.md`'deki `floor(yüzde × 255 / 100)` kuralı **yanlış** ve
"eğrinin aşağı yürümesi"nin sebebi tam olarak budur. Protokol 4'ün yazma adımı
`ceil` kullanır.

#### 5.4.4 Protokol

**Adım 1 — `pwm1_enable` etkisi (eğri değiştirmeden).**
Aynı fabrika eğrisiyle `enable` 2→1→2 yapılır. Eğri değişmediği için
**RPM farkı sıfır beklenir**; sıfır *değilse* `enable`'ın kendisi bir şey yapıyor
demektir (ör. eğriyi EC'ye yeniden yazmak farklı bir yol izliyordur).

```bash
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
python3 gu-harness.py \
  --ad p4a-pwm1-enable-1-vs-2 \
  --metrik acpi_fan1 --esik 8 \
  --faz-sure 120 --isinma 60 --hz 5 --tavan-c 88 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "echo 1 > $H/pwm1_enable" \
  --restore-cmd "echo 2 > $H/pwm1_enable"
```

**Adım 2 — eğri etkisi (asıl test).**
`pwm1_enable=1` sabitken eğri **agresif** ↔ **fabrika** arasında değiştirilir.
**Yalnız YUKARI yönde test edilir** (agresif = daha çok soğutma) — aşağı yönlü
test termal olarak riskli ve gereksiz.

```bash
#!/bin/bash
# p4b-egri-yaz.sh <mod:agresif|fabrika>   — sudo ile calistir
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
ceil255() { python3 -c "import math,sys; print(math.ceil(255*int(sys.argv[1])/100))" "$1"; }

if [ "$1" = agresif ]; then
  # sicaklik noktalari degistirilmez; yalnizca duty yukseltilir
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 30 45 55 65 75 85 95 100)      # yuzde
else
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 11 18 22 34 44 51 63 71)       # ~fabrika (28,45,56,86,112,130,160,181 raw)
fi
for i in 0 1 2 3 4 5 6 7; do
  n=$((i+1))
  echo "${TEMPS[$i]}" > "$H/pwm1_auto_point${n}_temp"
  echo "$(ceil255 ${PCTS[$i]})" > "$H/pwm1_auto_point${n}_pwm"
done
echo 1 > "$H/pwm1_enable"      # egriyi firmware'e YAZDIRIR (kernel: enabled=true -> fan_curve_write)
# GERI OKUMA UYARISI: asagidaki okuma SURUCU CACHE'inden gelir, firmware'i gostermez!
for i in 1 2 3 4 5 6 7 8; do
  printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)"
done; echo
```

```bash
python3 gu-harness.py \
  --ad p4b-egri-agresif-vs-fabrika \
  --metrik acpi_fan1 --esik 8 \
  --faz-sure 120 --isinma 60 --hz 5 --tavan-c 88 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "./p4b-egri-yaz.sh agresif" \
  --restore-cmd "./p4b-egri-yaz.sh fabrika && ./p4c-egri-kapat.sh"
```

```bash
#!/bin/bash
# p4c-egri-kapat.sh — ozel egriyi kapat + FABRIKAYI FIRMWARE'DEN YENIDEN OKU.
# "3" yazmak kernel'de fan_curve_get_factory_default() + enabled=false demektir;
# "2" yazmak surucu cache'ini duzeltmez (03-kernel-suruculer.md 4.2).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
echo 3 > "$H/pwm1_enable"
echo 3 > "$H/pwm2_enable"
```

**Adım 3 — GPU fanı.** Aynı test `pwm2_*` ve `--metrik asus_fan2 --esik 36`
ile tekrarlanır. Eşik üç kat yüksek çünkü `asus` hwmon'u 100 RPM'e kuantize
ediyor ve `acpi_fan` karşılığı **yok** (§2.5).

#### 5.4.5 Süre gerekçesi

```
EC fan gecikmesi (olculdu)  = 23,2 s
tepe gecikmesi              = 36 s (yuk basindan)
isinma (atilan)             = 60 s   >  2 x 23,2
olcum penceresi             = 60 s
faz                         = 120 s
A1+B+A2                     = 360 s = 6 dk  ← "5 dakika" kuralini ASAR
```
> **Bu, dosyadaki tek 5 dakikayı aşan protokoldür ve gerekçesi ölçülmüş bir
> donanım gecikmesidir.** Kısaltmanın tek yolu ısınmayı 45 s'ye indirmek
> (faz 90 s, toplam 4,5 dk) — o zaman ölçüm penceresi 45 s'ye düşer, eşik
> `√(60/45)` = 1,15 kat büyür → **9 RPM**. Kabul edilebilir.

---

### 5.5 PROTOKOL 5 — TCC Offset

| | |
|---|---|
| **Kol** | `cooling_device{type="TCC Offset"}/cur_state` **ve** `0000:00:04.0/tcc_offset_degree_celsius` |
| **Birincil etki metriği** | **`package_throttle_count` / `package_throttle_total_time_ms`** (sayaç!) |
| **İkincil** | `pkg_temp` platosu, `ort_mhz` düşüşü |
| **Termal risk** | **DÜŞÜK — çünkü tasarım gereği throttle noktası AŞAĞI çekiliyor** |
| **Süre** | 3 × 3 × 60 s = 9 dk |

#### 5.5.1 Tasarım fikri: eşiği CPU'ya götürmek yerine CPU'yu eşiğe götürmek

Naif yaklaşım: ofseti 3'ten 0'a indirip CPU'yu 97 °C'ye kadar ısıtmak.
**Tehlikeli ve yavaş** — §4.1'de 16 thread AVX2 ile 30 s'de ancak 70 °C'ye
çıkıldı.

**Doğru yaklaşım:** ofseti **büyütmek**. `max_state = 127` `[ÖLÇÜM]`.
TjMax = 100 °C (`coretemp/temp1_crit`) `[ÖLÇÜM]`.

```
ofset = 3   -> throttle ~97 °C   (ulasilmasi zor, riskli)
ofset = 35  -> throttle ~65 °C   (30 s AVX2 yukunde ULASILIR — olculdu: 65,4 °C)
ofset = 45  -> throttle ~55 °C   (cok kolay ulasilir, cok belirgin etki)
```

Yani **etkiyi ölçmek için CPU'yu ısıtmıyoruz, throttle noktasını aşağı indiriyoruz.**
Bu protokolü riskli olmaktan çıkarır ve duyarlılığı çok artırır.

#### 5.5.2 Adım 0 — iki yolun bağlı olduğunu doğrula (risksiz, ~10 s)

```bash
#!/bin/bash
# p5-adim0-tcc-iki-yol.sh — sudo ile calistir. Yuk yok, risk yok.
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)
PT=/sys/devices/pci0000:00/0000:00:04.0/tcc_offset_degree_celsius
echo "baslangic: cooling=$(cat $CD/cur_state)  pci=$(cat $PT)  max=$(cat $CD/max_state)"
for v in 5 10 3; do
  echo "$v" > "$CD/cur_state"; sleep 0.3
  echo "  cooling'e $v yazildi -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
for v in 7 3; do
  echo "$v" > "$PT"; sleep 0.3
  echo "  pci'ye $v yazildi     -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
```
**Beklenti:** ikisi daima aynı. Farklı çıkarsa **iki ayrı kol var** demektir ve
`gud` hangisini yazacağını ölçerek seçmelidir.

#### 5.5.3 Ana protokol

```bash
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)

# (a) sayac metrigi — en kesin. throttle olayi ya olur ya olmaz.
python3 gu-harness.py \
  --ad p5a-tcc-offset-35-throttlecount \
  --metrik throttle_cnt --esik 0.5 \
  --faz-sure 60 --isinma 5 --hz 5 --tavan-c 95 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "echo 35 > $CD/cur_state" \
  --restore-cmd "echo 3  > $CD/cur_state"

# (b) sicaklik platosu metrigi — dogrulama
python3 gu-harness.py \
  --ad p5b-tcc-offset-35-pkgtemp \
  --metrik pkg_temp --esik 2.5 \
  --faz-sure 60 --isinma 20 --hz 5 --tavan-c 95 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "echo 35 > $CD/cur_state" \
  --restore-cmd "echo 3  > $CD/cur_state"
```

**Karar kuralı — sayaç metriği ikili:**
`package_throttle_count` bir **monoton sayaç** (`[ÖLÇÜM]` şu an 0, 0444).
`gu-harness.py`'ın ortalama farkı bu metrik için anlamsız; doğru kural:

```
A1 sonu sayac == A1 basi sayac   (throttle yok)  VE
B  sonu sayac >  B  basi sayac   (throttle VAR)  VE
A2 sonu sayac == A2 basi sayac   (throttle yine yok)
   -> Uygulandi   (esik: >= 1 olay)
```
Bu, gürültü tabanı gerektirmeyen **tek** metriktir — bu yüzden en güvenilir olanı.
`--esik 0.5` bu kuralın ortalama-farkla yaklaşık ifadesidir; kesin kural için
`ham` JSON'daki `throttle_cnt` serisi elle bakılır.

⚠️ `core_throttle_count` per-CPU'dur, `package_throttle_count` paket geneli.
TCC Offset paket seviyesinde çalıştığı için **paket sayacı** kullanılır.
`CONFIG_THERMAL_STATISTICS is not set` `[ÖLÇÜM]` → `/sys/class/thermal/*/stats/`
yok, bu sayaçlar `x86` yolundan geliyor ve **var**.

---

### 5.6 PROTOKOL 6 — `nv_tgp` / NVML güç limiti / Dynamic Boost

**Bu protokol büyük ölçüde bir "ölçülemez" raporudur** ve dosyanın en dürüst
olması gereken yeri.

| | |
|---|---|
| **Kol A** | `asus-armoury/nv_tgp`, `nv_dynamic_boost`, `nv_temp_target` — **ENODEV** |
| **Kol B** | `asus-nb-wmi/nv_dynamic_boost` (=5), `nv_temp_target` (=75) — **mod 644, mevcut** |
| **Kol C** | NVML güç limiti (`nvidia-smi -pl`) |
| **Kol D** | `nvidia-powerd` yeniden başlatma → Dynamic Boost |
| **Etki metriği** | NVML `power.draw`, `clocks.sm`, `clocks_throttle_reasons` |
| **Termal risk** | **orta** (dGPU yükü) |

#### 5.6.1 ⛔ MUTLAK ÖN KOŞUL

```bash
#!/bin/bash
# p6-onkosul.sh — dGPU protokolu ON KOSULU. sudo GEREKMEZ, kartI UYANDIRMAZ.
DGPU=""
for d in /sys/bus/pci/devices/*; do
  [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] || continue
  case "$(cat $d/class 2>/dev/null)" in 0x0300*) DGPU="$d";; esac
done
[ -n "$DGPU" ] || { echo "dGPU bulunamadi"; exit 2; }
ST=$(cat "$DGPU/power/runtime_status")
echo "dGPU = $(basename $DGPU)  runtime_status = $ST  power_state = $(cat $DGPU/power_state)"
cat /proc/driver/nvidia/gpus/$(basename $DGPU)/power 2>/dev/null
if [ "$ST" = suspended ]; then
  echo
  echo ">>> KART UYKUDA. nvidia-smi / NVML CAGRILMAYACAK."
  echo ">>> Sonuc: YazildiEtkiOlculemedi(OnKosulYok(\"dGPU suspended\"))"
  exit 3
fi
echo ">>> Kart uyanik, NVML sorgusu guvenli."
```

**Bu makinede bugün `exit 3` verir** — `runtime_status = suspended`,
`power_state = D3cold` `[ÖLÇÜM]`. Protokol 6 **çalıştırılamaz.**

#### 5.6.2 Kartı uyandırmadan okunabilen tek şey

```
/proc/driver/nvidia/gpus/0000:02:00.0/power        [ÖLÇÜM, kart uykudayken okundu]
  Runtime D3 status:      Enabled (fine-grained)
  S0ix Power Management:  Platform Support: Supported / Status: Disabled
  Notebook Dynamic Boost: Supported
```
**"Supported" ≠ "Enabled/Active".** Bu dosya Dynamic Boost'un o an çalışıp
çalışmadığını **söylemiyor**. Külliyattaki açık soru
(`05-ekosistem-rakipler.md` §8.5: *"nvidia-powerd pilde gerçekten zarar veriyor
mu? runtime_suspended_time farkı ölçülmedi"*) bu dosyadan cevaplanamaz.

**Ama `runtime_suspended_time` / `runtime_active_time` cevaplayabilir** —
ikisi de 0444, kartı uyandırmaz, **monoton sayaç** (ms):
```
runtime_suspended_time = 8386422    [ÖLÇÜM]
runtime_active_time    =  870011    [ÖLÇÜM]
```

```bash
#!/bin/bash
# p6a-powerd-rtd3.sh — nvidia-powerd'nin RTD3'e etkisi. sudo gerekir (servis durdurma).
# Kart UYANDIRILMAZ. Termal risk YOK. Sure: 2 x 300 s = 10 dk.
D=$(for d in /sys/bus/pci/devices/*; do
      [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] &&
      case "$(cat $d/class)" in 0x0300*) echo "$d";; esac; done)
olc() {  # $1 = etiket, $2 = saniye
  s0=$(cat $D/power/runtime_suspended_time); a0=$(cat $D/power/runtime_active_time)
  sleep "$2"
  s1=$(cat $D/power/runtime_suspended_time); a1=$(cat $D/power/runtime_active_time)
  printf '%-16s dsuspended=%s ms  dactive=%s ms  (pencere %s s)\n' "$1" $((s1-s0)) $((a1-a0)) "$2"
}
olc "powerd ACIK"  300
sudo systemctl stop nvidia-powerd
olc "powerd KAPALI" 300
sudo systemctl start nvidia-powerd
olc "powerd ACIK-2" 300
```
**Karar:** `dactive` farkı > 3σ ise `nvidia-powerd` kartı uyandırıyor demektir.
σ ölçülmedi → **eşik belirlenemedi**; ilk çalıştırmada üç pencerenin
`dactive` değerleri kaydedilip σ türetilmeli. `CIKARIM:` boşta `dactive`
0'a çok yakın olmalı, o yüzden **herhangi bir sıfırdan farklı `dactive`**
pratikte anlamlıdır.

#### 5.6.3 Kart uyanıkken (kullanıcı bir 3B iş başlatınca) çalışacak protokol

```bash
#!/bin/bash
# p6b-nvml.sh — YALNIZ kart uyanikken. sudo -pl icin gerekir.
./p6-onkosul.sh || exit $?
Q='power.draw,power.limit,power.default_limit,power.min_limit,power.max_limit,enforced.power.limit,clocks.sm,clocks.mem,temperature.gpu,utilization.gpu,clocks_throttle_reasons.active'
nvidia-smi --query-gpu="$Q" --format=csv,noheader,nounits
```
> ⚠️ Yukarıdaki alan adlarının **hepsi bu makinede doğrulanmadı** (kart uykuda
> olduğu için `nvidia-smi` çağrılmadı — görevin güvenlik kuralı).
> Sürücü 610.43.03'te hangi alanların var olduğu `nvidia-smi --help-query-gpu`
> ile **kart uyanıkken** doğrulanmalı. Var olmayan alan tüm sorguyu düşürür.

**Etki testi (A/B/A):** `power.limit`'i `nvidia-smi -pl <W>` ile düşür,
`power.draw` ve `clocks.sm`'i sabit bir GPU yükü altında ölç.
**GPU yük üreteci bu makinede yok** — `glxgears`/`vkcube`/CUDA örneği gerekir;
kurulum listesi §7'de. **Bu yüzden protokol 6 şu an TAM OLARAK TASARLANAMIYOR;
eksik parça GPU yük üretecinin belirlenmesi.**

#### 5.6.4 `asus-nb-wmi` eski düğümleri — külliyatın kapattığı ama açık olan kapı

```
/sys/devices/platform/asus-nb-wmi/           [ÖLÇÜM 2026-07-31]
  nv_dynamic_boost   644   5
  nv_temp_target     644   75
  ppt_pl1_spl        644   5
  ppt_pl2_sppt       644   5
  ppt_fppt           644   5
  dgpu_disable       644   0
  gpu_mux_mode       644   1
  boot_sound         644   0
  throttle_thermal_policy 644 1
  cpufv              200   (yalniz yazma)
```

> ⚠️ **Külliyatla nüans farkı.** `01-donanim-gercekleri.md` PPT/nv_* grubunu
> "ENODEV, ölü" diye kapatıyor — bu **`asus-armoury` yolu için doğru**
> (`dmesg`: `asus_armoury: No matching power limits found for this system`
> `[ÖLÇÜM]`). Ama **eski `asus-nb-wmi` yolu bu makinede mevcut ve 644.**
> Külliyat bunu bir cümleyle geçiyor ("Eski asus-nb-wmi düğümleri okunmaya
> devam ediyor") ve **yazılabilir olduğunu söylemiyor.**
>
> `ppt_pl1_spl = 5` değeri watt olamaz. `CIKARIM:` bir **indeks/seviye** ya da
> asusd'nin yazdığı bir ölçek. **Bilinmiyor.**
>
> **Protokol 6e (ölçülmeli, ~5 dk, düşük risk):**
> ```bash
> # sudo ile. Yazip geri oku; kabul edilen deger kumesini cikar.
> F=/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl
> ESKI=$(cat $F)
> for v in 0 1 5 10 20 45 80 110 255; do
>   if echo $v > $F 2>/tmp/e; then echo "yazildi $v -> geri: $(cat $F)"
>   else echo "reddedildi $v : $(cat /tmp/e)"; fi
> done
> echo $ESKI > $F
> ```
> Sonra kabul edilen iki uç değerle §5.3'ün A/B/A'sı `--metrik ort_mhz --esik 130`
> ile koşulur. **Bu, `nv_tgp` ENODEV duvarını aşmanın tek ölçülmüş adayıdır.**

---

## 6. (D) GÜVENLİK — iptal koşulları ve riskli testlerin işareti

### 6.1 Zorunlu iptal koşulları (her protokolde)

`gu-harness.py` bunları uyguluyor (`guvenlik_kontrol`, `--tavan-c`):

| koşul | eşik | eylem |
|---|---|---|
| paket sıcaklığı | `--tavan-c` (varsayılan **95 °C**) | yükü **hemen** kes, `restore-cmd` çalıştır, çık |
| `Ctrl-C` / SIGINT | — | yükü kes, `restore-cmd` çalıştır |
| Python istisnası | — | `finally` bloğunda yük kesilir |
| yük süresi | `faz_sure + 10 s` | `gu-load` kendi kendine biter (watchdog) |

**Ek olarak elle kontrol edilmesi gerekenler (harness otomatikleştirmiyor):**

| koşul | eşik | gerekçe |
|---|---|---|
| `thermal_zone5` (TCPU) | > 100 °C | passive trip 110,05 °C `[ÖLÇÜM]` — 10 °C marj |
| `acpi_fan1` fan durursa | RPM < 500 iken sıcaklık > 70 °C | fan arızası / yanlış eğri |
| `nvme` sıcaklığı | `temp1_crit = 84,85 °C` `[ÖLÇÜM]` | SSD kısılması testi bozar |
| AC kesilirse | `ACAD/online` 1→0 | tüm güç ölçümleri geçersiz, testi durdur |
| pil `capacity` | < %20 | 45 W adaptörle yük pili boşaltıyor (§2.11) |

### 6.2 Fan eğrisi testinde asgari duty kuralı

G-Helper'ın tek termal güvenlik kuralı (`01-donanim-gercekleri.md`):
> 70 °C üstünde asgari duty = `(sıcaklık − 70) × 1,2` yüzde.

**Bu harness'te uygulanışı — her yazılan eğri noktası için:**

```python
def guvenli_duty(temp_c, istenen_pct):
    """G-Helper kurali: 70 C ustunde tabani zorla."""
    if temp_c > 70:
        taban = int((temp_c - 70) * 1.2)
        return max(istenen_pct, min(taban, 100))
    return istenen_pct

def egri_guvenli_mi(temps, pcts):
    """Yazmadan ONCE cagir. False donerse YAZMA."""
    if len(temps) != 8 or len(pcts) != 8:
        return False
    if any(temps[i] > temps[i+1] for i in range(7)):
        return False                       # sicakliklar azalmamali
    if any(pcts[i] > pcts[i+1] for i in range(7)):
        return False                       # duty azalmamali (monotonluk)
    for t, p in zip(temps, pcts):
        if p < guvenli_duty(t, 0):
            return False                   # 70 C ustu taban ihlali
    if pcts[-1] < 60:
        return False                       # en ust nokta en az %60
    return True
```

**§5.4.4'teki "fabrika" eğrisi bu kuraldan geçiyor mu?**
`temps = [0,57,61,65,69,73,78,83]`, `pcts = [11,18,22,34,44,51,63,71]`.
- 73 °C → taban `(73−70)×1,2 = 3,6` → 51 ≥ 3 ✔
- 78 °C → taban `9,6` → 63 ≥ 9 ✔
- 83 °C → taban `15,6` → 71 ≥ 15 ✔
- son nokta 71 ≥ 60 ✔ · monoton ✔
→ **geçiyor.** Fabrika eğrisi zaten güvenli; harness onu bozmuyor.

### 6.3 Termal olarak RİSKLİ işaretlenmiş testler

| protokol | risk | sebep | azaltma |
|---|---|---|---|
| **5.4 (fan eğrisi)** | 🔴 **YÜKSEK** | soğutmayı doğrudan değiştiriyor; yanlış eğri = kalıcı ısınma | yalnız YUKARI yönde test; `egri_guvenli_mi()` zorunlu; `--tavan-c 88`; her `restore` sonrası eğri geri okunup doğrulanır |
| **5.5 (TCC offset)** | 🟡 **ORTA** | ofset **yanlış yönde** (küçültülerek) yazılırsa throttle noktası yükselir | protokol yalnız BÜYÜTÜYOR (3 → 35). `cur_state < 3` yazmak **yasak** |
| **5.3 (RAPL)** | 🟡 **ORTA** | 60+ s tam yük; ayrıca PL yükseltmek 45 W adaptörde pili boşaltır | `--tavan-c 95`; pil `capacity` kontrolü; PL yalnız mevcut değerin altına yazılır |
| **5.2 (EPP)** | 🟢 düşük | yalnız yük | — |
| **5.1 (profil)** | 🟢 düşük | `quiet` soğutmayı azaltır ama firmware eğrisi devrede | `--tavan-c 90` |
| **5.6 (dGPU)** | 🟡 **ORTA** | kartı uyandırmak + GPU yükü | ön koşul betiği; kart uykudaysa hiç çalışmaz |

### 6.4 Her protokolden sonra zorunlu temizlik

```bash
#!/bin/bash
# gu-temizlik.sh — her testten sonra calistir. sudo ile.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)

echo 3 > "$CD/cur_state"                                   # TCC ofsetini geri al
echo 3 > "$H/pwm1_enable"; echo 3 > "$H/pwm2_enable"       # fabrika egrisini YENIDEN OKU + kapat
./rapl-yaz.sh intel-rapl      package-0 long_term  110000000
./rapl-yaz.sh intel-rapl      package-0 short_term 110000000
./rapl-yaz.sh intel-rapl-mmio package-0 long_term  110000000
./rapl-yaz.sh intel-rapl-mmio package-0 short_term 110000000
for p in /sys/devices/system/cpu/cpufreq/policy*; do
  echo performance > "$p/energy_performance_preference"
done
echo performance > "$PP/profile"
sysctl -w kernel.perf_event_paranoid=2
systemctl start asusd power-profiles-daemon nvidia-powerd 2>/dev/null
echo "--- son durum"
echo "profil=$(cat $PP/profile) ttp=$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
echo "tcc=$(cat $CD/cur_state) pwm1_en=$(cat $H/pwm1_enable)"
echo "pl1=$(cat /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw)"
```

> `pwm{1,2}_enable = 3` yazmak kernel kodunda **fabrika varsayılanını firmware'den
> yeniden okur ve özel eğriyi kapatır** (`03-kernel-suruculer.md` §4.2 tablosu).
> Temizliğin doğru yolu budur — `2` yazmak cache'i düzeltmez.

---

## 7. (E-i) `gud`'un İÇİNE giren ölçüm kodu vs. yalnız TEST paketinde kalan kod

Ayrım kuralı: **`gud` üretimde bir güç kolunu yazdığında `Sonuc` üretebilmek için
neye ihtiyacı varsa o girer. Eşik türetmek, gürültü tabanı çıkarmak ve yük
üretmek testtir.**

### 7.1 `gu-core` / `gud` içine KALICI olarak girecek (üretim kodu)

| bileşen | neden üretimde şart | nereye |
|---|---|---|
| **`name` ile düğüm çözme** (`hwmon`, `platform-profile`, `cooling_device`, `powercap` zone) | indeksler oturum içinde değişiyor (ölçülmüş) | `gu-core::dugum` |
| **`constraint_N_name` ile kısıt çözme** | `long_term`/`short_term`/`peak_power` indeksleri platforma göre değişebilir | `gu-core::rapl` |
| **`Sinyal` okuyucu** (açık `fd` + `lseek(0)` + `read`) | her okumada `open()` maliyeti 100 kat; 0,57 µs vs ~20 µs | `gu-core::sensor` |
| **`acpi_fan` önceliği**, `asus` hwmon'a düşüş | 4,3 kat duyarlılık farkı (ölçülmüş) | `gu-core::fan` |
| **Enerji sayacı delta + sarma işleme** (`if e1 < e0: e1 += max_range`) | 262 kJ'de sarıyor; uzun oturumda kaçınılmaz | `gu-core::enerji` |
| **RAPL perf PMU okuyucu** (`perf_event_open`, `power/energy-pkg`) | `energy_uj` 0400 iken tek alternatif; `CAP_PERFMON` ile root'suz | `gu-core::enerji` |
| **A/B/A karar motoru — kısıtlı hali** | `gud` yalnız *hızlı* kollarda (profil, EPP) canlı etki doğrular | `gu-core::etki` |
| **Anlık etki teyitleri** (`ttp` 0/1/2, TCC iki yolun eşitliği, EPP 16-policy geri okuma) | maliyetsiz, yük gerektirmiyor | `gu-core::etki` |
| **`+250 ms` / `+2 s` yeniden okuma** (`GeriAlindi` tespiti) | `00-STRATEJI.md` §4'ün zaten kararı | `gu-core::yaz` |
| **Ön koşul denetçisi** (adaptör W, `loadavg`, dGPU `runtime_status`, `locked by BIOS`) | `YazildiEtkiOlculemedi`'nin sebebini üretiyor | `gu-core::onkosul` |
| **`egri_guvenli_mi()` + `guvenli_duty()`** | eğri yazmadan önce **her zaman** çalışmalı | `gu-core::fan` |
| **`ceil` kafesi** (`yuzde_to_raw`/`raw_to_yuzde`) | eğrinin aşağı yürümesini matematiksel olarak imkânsız kılar | `gu-core::fan` |
| **Eşik tablosu (sabit)** | §4.3'ün sayıları koda gömülür; kernel/donanım değişince test patlar | `gu-core::esik` |
| **dGPU uyandırma yasağı** | NVML çağrısı öncesi `runtime_status` kontrolü | `gu-core::gpu` |

**Tahmini büyüklük:** ~900–1300 satır Rust. `gud`'un D-Bus'ta `Sonuc` dönebilmesi
için gereken minimum.

### 7.2 YALNIZ test paketinde kalacak (`testler/` — üretim binary'sine girmez)

| bileşen | neden üretimde olmamalı |
|---|---|
| **`gu-load` (AVX2-FMA yük üreteci)** | `gud` asla kasıtlı yük üretmez; bu bir ölçüm aletidir |
| **`gu-harness.py`** (A/B/A koşucu, 3 tekrar, faz yönetimi) | 5–18 dakikalık koşular; daemon davranışı değil |
| **`rapl-perf` CLI'ı** | kütüphane hali `gu-core`'a girer, ayrı ikili girmez |
| **Gürültü tabanı türetici** (12 × 5 s pencere, σ hesabı) | eşikler bir kez türetilir, koda sabit girer |
| **turbostat sarmalayıcısı** | üretim bağımlılığı **değil** (§7.3) |
| **`p1..p6` protokol betikleri** | tek seferlik kalibrasyon/regresyon |
| **`sysctl perf_event_paranoid` değiştirme** | ⛔ `gud` **asla** sistem sysctl'ini değiştirmemeli |
| **Servis durdurma** (`systemctl stop asusd ppd`) | ⛔ `gud` başka daemon'ı durdurmaz; kademeli devralma stratejisi bunu yasaklıyor |

> **`06-rust-yigin.md` uyarısına uyum:** bu ayrım, test bağımlılıklarının
> `cargo test` sırasında derlenmesi sorununu doğrudan çözüyor. `gu-load` ve
> `rapl-perf` **Rust crate'i değil, C dosyası**; `testler/` altında `build.rs`
> ile *değil*, `make` ile ayrıca derlenir. Böylece `cargo build` ve `cargo test`
> hiçbir yeni bağımlılık çekmez. `gu-harness.py` Python'dur, Cargo'nun görüş
> alanında değildir.
>
> Alternatif (daha kötü): yük üretecini Rust'ta yazıp `#[cfg(test)]` altına
> koymak — o zaman AVX2 intrinsics `core::arch::x86_64` üzerinden gelir,
> `target-feature` bayrakları gerekir ve **üretim derlemesini etkiler**. Yapma.

### 7.3 (E-iii) Kurulması gereken paketler — hiçbiri ÜRETİM bağımlılığı DEĞİL

| paket | depo | sürüm | indirme | bağımlılıklar | gerekli mi |
|---|---|---|---|---|---|
| **`turbostat`** | `extra` | 7.1.5-1 | **265,93 KiB** | `glibc`, `libcap` | **evet** — `PkgWatt` için tek hazır araç |
| `stress-ng` | `cachyos-extra-v3` | 0.21.04-2.1 | ~1 MiB | `acl apparmor gmp judy kmod libbsd libjpeg-turbo lksctp-tools mpfr xxhash` (10) | **hayır** — `gu-load` yerini alıyor, determinizmi daha iyi ölçüldü |
| `perf` | `extra` | 7.1.5-1 | **3,17 MiB** | 20+ (`perl python slang elfutils libunwind binutils numactl audit glib2 xz zlib libelf zstd libcap libtraceevent openssl llvm-libs libpfm`) | **hayır** — `rapl-perf` (60 satır C) aynı işi yapıyor |
| `powertop` | `cachyos-extra-v3` | 2.15-2.1 | 206,82 KiB | `gcc-libs libnl ncurses pciutils` | opsiyonel — teşhis, ölçüm değil |
| `s-tui` | `extra` | 1.4.0-1 | 122,33 KiB | `python python-psutil python-urwid stress` | **hayır** — TUI, betikle kullanılamaz |
| `sysbench` | `cachyos-extra-v3` | 1.0.20-2.1 | 121,50 KiB | `luajit mariadb-libs postgresql-libs` | **hayır** — AVX kullanmıyor, ağır bağımlılık |
| `cpupower` | `extra` | 7.1.5-1 | 212,41 KiB | `glibc bash pciutils` | opsiyonel |
| `powerstat` | — | — | — | — | **Arch depolarında YOK** `[ÖLÇÜM]` |
| `lm_sensors` | `cachyos-extra-v3` | 1:3.6.2-1.1 | — | `bash glibc` | **zaten kurulu** (`/usr/bin/sensors`) |

**Kurulum komutu — tek paket yeter:**

```bash
sudo pacman -S turbostat
```

> ⛔ **`sudo pacman -S linux-tools` YAZMA.** `linux-tools` bir **grup**tur, paket
> değil; `perf` (3,17 MiB + 20 bağımlılık), `bpf`, `cpupower`,
> `x86_energy_perf_policy`, `usbip` vb.'yi de getirir.
> `07-gu606ax-panther-lake.md` §9.7'deki *"`linux-tools` kurulumu 2. sıradaki
> ölçüm için ön koşul"* ifadesi **düzeltilmelidir.**

**Zaten kurulu ve yeten araçlar `[ÖLÇÜM]`:** `gcc`, `clang`, `cc`, `make`,
`cargo`, `rustc`, `python3` (stdlib), `openssl`, `sensors`, `taskset`, `chrt`,
`nproc`, `nvidia-smi`.
**Kurulu olmayan ve gerekmeyen:** `turbostat`(kurulacak), `stress-ng`, `perf`,
`powerstat`, `s-tui`, `powertop`, `rdmsr`, `sysbench`, `numpy`.

**ÜRETİM BAĞIMLILIĞI BEYANI:**
```
gu-core / gud / gu (CLI) / gui  ->  turbostat'a BAGIMLI DEGIL
                                ->  stress-ng'ye BAGIMLI DEGIL
                                ->  perf ikilisine BAGIMLI DEGIL
                                ->  gu-load / rapl-perf ikililerine BAGIMLI DEGIL
```
`gud`'un enerji okuması `rapl-perf.c`'nin *kütüphane hali*yle (`perf_event_open`
syscall'ı doğrudan, `libc` üzerinden) yapılır — harici ikili çağrılmaz.
PKGBUILD'de `depends=()` bu araçların hiçbirini içermez; yalnız
`checkdepends=('turbostat')` (isteğe bağlı) düşünülebilir — ama
**`cargo test` bunları çağırmamalı** (§7.2).

---

## 8. (E-iv) AÇIK SORU → PROTOKOL EŞLEME TABLOSU

Yedi araştırma dosyasının "Açık sorular / ölçülmemiş" bölümleri tarandı.
**Toplam 54 açık soru.** Aşağıda hangisini hangi protokolün cevapladığı,
hangisinin bu harness'in kapsamı dışında kaldığı gösteriliyor.

### 8.1 `01-g-helper.md` §15 — "Açık sorular — ölçülmesi gerekenler" (14)

| # | soru | protokol | not |
|---|---|---|---|
| 1 | `/sys/kernel/debug/asus-nb-wmi/` var mı | — | kapsam dışı (debugfs, root ls). **Bu makinede `/sys/kernel/debug` ayrıcalıksız okunamadı** `[ÖLÇÜM]` |
| 2 | `DSTS(0x00090020)` ne dönüyor | — | debugfs; harness kapsamı değil |
| 3 | `DSTS(0x00120097)` dGPU sıcaklığı | **P6** ön koşul | debugfs varsa; yoksa dGPU sıcaklığı **yok** (külliyat doğrulanmış) |
| 4 | `DEVS(0x001200A3, 80)` PL1 tutuyor mu | **P3** yöntemi | debugfs yolu; ama **P3'ün RAPL A/B/A'sı aynı soruyu RAPL üzerinden cevaplıyor** |
| 5 | `DEVS(0x00120075, 4)` Manual mod | **P1** varyantı | `ttp` geri okuma metriği hazır |
| 6 | `DSTS(0x001200D2)` E/P çekirdek | — | debugfs |
| 7 | **`pwm1_enable=1` yazınca eğri gerçekten uygulanıyor mu** | **P4 Adım 1** ✅ | tam olarak bu protokol |
| 8 | `charge_control_end_threshold=70` ne oluyor | **P-yardımcı** | anlık yaz+geri oku; §8.7'de betik |
| 9 | Kapakta Slash şeridi var mı | — | gözle bakılır |
| 10 | `AuraProbe` yanıtı | — | Aura, kapsam dışı |
| 11 | `5D B3 01 …` Breathe hidraw | — | Aura, kapsam dışı |
| 12 | **Fan max RPM (GU606AX)** | **P4 türevi** ✅ | `acpi_fan` ile 1 RPM çözünürlükte kalibrasyon; §8.7 |
| 13 | `DEVS(0x00110034)` histerezis | — | debugfs |
| 14 | **Uykudan dönünce profil korunuyor mu** | **P1 varyantı** ✅ | uyut + `ttp` geri oku |

### 8.2 `02-asusctl-rog.md` §11 (8)

| # | soru | protokol | not |
|---|---|---|---|
| 1 | `fan_curve_get_factory_default (0x00110032) failed: -19` hangi profil | **P4 Adım 0** ✅ | `03` zaten cevapladı (orta fan yok), P4 Adım 0 profil başına eğri okumasını doğruluyor |
| 2 | `asusd_user_ledmodes.ron` efektleri | — | Aura |
| 3 | **GU606AX için doğru PPT min/max nedir; Intel PL1/PL2 RAPL'den okunabilir — karşılaştırma yapılmalı** | **P3** ✅ + §2.3 | **Kısmen cevaplandı:** DPTF `power_limits` dizini PL1 aralığını `0,125 W – 110 W`, adım `0,5 W`, PL2'yi **sabit 110 W** olarak veriyor `[ÖLÇÜM]`. P3 hangisinin *etkili* olduğunu ölçer |
| 4 | `always_reboot: true` | — | supergfxd |
| 5 | `AsusMuxDgpu` modprobe.d | — | GPU modu |
| 6 | asusd/supergfxd GPU çatışması | — | GPU modu |
| 7 | 64 bayt dolgu ITE 8910 | — | Aura |
| 8 | `0b05:19b6` hidraw kalıcılığı | — | Aura |

### 8.3 `03-kernel-suruculer.md` §10 (8)

| # | soru | protokol | not |
|---|---|---|---|
| 1 | Fn+F5 çalışıyor mu | — | tuş testi |
| 2 | `hidden_choices` yaması işe yarar mı | — | kernel yaması derleme |
| 3 | **`pwmN_enable=1` yazılınca bu makinede gerçekten ne oluyor** | **P4 Adım 1** ✅ | *"Kullanıcının doğrulaması gereken ilk şey bu"* — protokol hazır |
| 4 | **`fan_curve_get_factory_default()` fabrika mı, uygulanmış eğri mi okuyor** | **P4 Adım 0** ✅ | §5.4.2'de **yeni kanıt** üretildi: değerler profille değişiyor. P4 Adım 0 nedeni ayırır |
| 5 | `0x0012007A` / Whisper Mode DSDT'de var mı | — | DSDT |
| 6 | BMOF blob | — | DSDT |
| 7 | `throttle_thermal_policy` ne zaman kalkacak | — | upstream takibi |
| 8 | firmware-attributes yolu değişecek mi | — | upstream takibi |

### 8.4 `04-aura-hid-protokol.md` (7) — **hiçbiri bu harness'in kapsamında değil**

Aura/HID protokolü güç-termal kolu değil. Etki ölçümü "LED değişti mi" —
kamera/gözle doğrulama gerektirir, sysfs sinyali yok.
`gud` için ayrı bir "görsel etki" doğrulama yolu gerekir; **bu dosya kapsamıyor.**

### 8.5 `05-ekosistem-rakipler.md` §8 (8)

| # | soru | protokol | not |
|---|---|---|---|
| 1 | ppd `performance → power-saver` tam günlüğü | — | günlük analizi |
| 2 | **`SoC Power Slider` sağlayıcısına kim yazıyor** ("en yüksek getirili açık soru") | **P1 varyantı** ✅ | `platform-profile-{name="SoC Power Slider"}/profile`'a `low-power` yazıp **P1'in `ttp` + `acpi_fan1` metrikleriyle** etki ölçülür. §8.7'de betik |
| 3 | `gud` dördüncü profil koyarsa g-c-c ne yapar | — | GUI |
| 4 | gnome-shell 51 `powerProfiles.js` | — | GUI |
| 5 | **`nvidia-powerd` pilde zarar veriyor mu; `runtime_suspended_time` farkı ölçülmedi** | **P6a** ✅ | tam olarak bu; kartı uyandırmadan, 3 × 300 s |
| 6 | `After=asusd.service` döngüsü | — | systemd |
| 7 | `/sys/kernel/debug/asus-nb-wmi/` | — | debugfs |
| 8 | **`S0ix Status: Disabled` neden** | **P6 ön koşul** kısmen | `/proc/driver/nvidia/gpus/*/power` okundu `[ÖLÇÜM]`; *neden* kapalı olduğu **bilinmiyor** |

### 8.6 `06-rust-yigin.md` §12 (8)

| # | soru | protokol | not |
|---|---|---|---|
| 1 | `#[zbus(header)]` property setter'da | — | Rust mikro-test |
| 2 | `auth_admin_keep` ömrü | — | polkit |
| 3 | `_store_and_notify()` | — | kernel okuması |
| 4 | **hwmon `fanN_input`/`tempN_input` `sysfs_notify()` çağırıyor mu** | **cevaplandı (dolaylı)** ✅ | `acpi_fan` her okumada `_FST` çalıştırıyor, **bildirim yok** → `poll()` işe yaramaz. `asus` hwmon WMI çağrısı, o da bildirmez. **Örnekleme (polling) tek yol** — §2.4'teki güncelleme periyotları örnekleme hızını belirliyor |
| 5 | cpufreq EPP `sysfs_notify()` | — | `CIKARIM` hayır; ölçülmedi |
| 6 | ITE 8910 `write()` mi `HIDIOCSFEATURE` mi | — | Aura |
| 7 | `DeviceAllow=char-hidraw rw` | — | systemd |
| 8 | **`gud`'u `User=` ile ayrıcalıksız çalıştırmak mümkün mü; hangi capability seti yeter** | **kısmen cevaplandı** ✅ | **Enerji ölçümü için `CAP_PERFMON` yeter** (§2.10); `energy_uj`(0400) ve `/dev/cpu/*/msr`(0600) gerekmez. sysfs yazma ve hidraw için hâlâ ayrı yetki gerekiyor — tam set **hâlâ bilinmiyor** |

### 8.7 `07-gu606ax-panther-lake.md` §8.4 "Ölçülecekler listesi" (10) — **en yüksek örtüşme**

| # | soru | protokol | not |
|---|---|---|---|
| 1 | Aura efektleri `asusd_user_ledmodes.ron` | — | Aura |
| 2 | **`intel-rapl-mmio:0`'a yazmak gerçekten CPU gücünü değiştiriyor mu?** *"stress-ng + turbostat ile ölç"* | **P3 / S2, S3** ✅ | **Tam kapsam.** Ayrıca `stress-ng` gerekmediği ölçüldü (§3.6) ve `linux-tools` yerine tek paket `turbostat` yeterli (§7.3) |
| 3 | **GU605CP'nin "20 W'ta kilitlenme" arızası burada da var mı?** | **P3 + P1 birleşimi** ✅ | Protokol: P1 ile profil geçişleri yapılır, ardından **yük altında `PkgWatt`** ölçülür. `dmesg`'te aynı satır **bu makinede de var**: `asus_armoury: No matching power limits found for this system` `[ÖLÇÜM]` — yani **aynı kök neden mevcut**. Ölçüm §8.8'de |
| 4 | **`performance` + `systemctl restart nvidia-powerd` Dynamic Boost'u açıyor mu? `enforced.power.limit` 55 → 95+ oluyor mu?** | **P6b** ⚠️ | Protokol tasarlandı ama **çalıştırılamıyor**: kart `suspended`. Ayrıca GPU yük üreteci yok |
| 5 | **`nvidia-smi -pl 160` kabul ediliyor mu?** | **P6b** ⚠️ | aynı engel |
| 6 | **`TCC Offset` (cooling_device22) yazınca ne oluyor? Sessizlik kolu olabilir** | **P5** ✅ | **Tam kapsam.** Ayrıca §5.5.1'de riski ortadan kaldıran tasarım (ofseti büyüterek ölçme) ve §2.6'da ikinci yol (`tcc_offset_degree_celsius`) bulundu |
| 7 | **`intel_uncore_frequency` max'ı düşürmek pil ömrüne ne katıyor?** | **P3 varyantı** ⚠️ | Kol yazılabilir (`max_freq_khz` 0644) ama **etki metriği `current_freq_khz` 0400** `[ÖLÇÜM]` → root şart. Pil ömrü metriği için `BAT1` gücü kullanılır (yalnız pilde) |
| 8 | `asus-armoury.h` yaması ppt_* açıyor mu | **P3 + P6e** kısmen | Yama dışı; ama **eski `asus-nb-wmi/ppt_pl1_spl` düğümü zaten 644 ve mevcut** `[ÖLÇÜM]` → §5.6.4 protokolü onu ölçüyor |
| 9 | D3cold arızası kalktı mı | **P6a** kısmen | `runtime_suspended_time`/`active_time` sayaçları bu ölçümün doğal metriği |
| 10 | **`hwp_dynamic_boost=1` etkisi** | **P2 varyantı** ✅ | `/sys/devices/system/cpu/intel_pstate/hwp_dynamic_boost` 0644, şu an `0` `[ÖLÇÜM]`. P2'nin A/B/A'sı `--metrik ort_mhz --esik 130` ile aynen kullanılır |

### 8.8 Ek protokoller — eşleme tablosunun gerektirdiği üç kısa betik

```bash
#!/bin/bash
# P-EK-1: GU605CP "20 W kilit" arizasi bu makinede var mi  (soru 07/#3)
# sudo ile. Sure ~6 dk. turbostat kurulu olmali.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
olc() {   # $1 = etiket
  ./gu-load 16 40 >/dev/null &
  L=$!
  sleep 8
  turbostat --interval 1 --Summary --show PkgWatt,Avg_MHz,PkgTmp 2>/dev/null | head -25 \
    | awk -v e="$1" 'NR>1 && $1!="" {p+=$1; m+=$2; n++} END{if(n)printf "%-28s PkgWatt=%.1f Avg_MHz=%.0f (n=%d)\n", e, p/n, m/n, n}'
  kill $L 2>/dev/null; wait 2>/dev/null
  sleep 20
}
olc "baslangic(performance)"
for p in balanced quiet balanced performance; do
  echo "$p" > "$PP/profile"; sleep 3
  olc "gecis->$p"
done
# ARIZA KRITERI: herhangi bir gecisten SONRA PkgWatt, baslangicin %40'inin
# altina duser ve profil geri alininca DUZELMEZSE -> GU605CP arizasi VAR.
```

```bash
#!/bin/bash
# P-EK-2: SoC Power Slider saglayicisinin etkisi  (soru 05/#2 — "en yuksek getirili")
# sudo ile. Sure ~5 dk. Termal risk DUSUK.
SOC=$(for p in /sys/class/platform-profile/platform-profile-*; do
        [ "$(cat "$p/name")" = "SoC Power Slider" ] && echo "$p"; done)
echo "SoC dugumu: $SOC  choices=$(cat $SOC/choices)  simdi=$(cat $SOC/profile)"
# 1) anlik: yazim tutuyor mu, asus tarafini etkiliyor mu?
for v in low-power balanced performance; do
  echo "$v" > "$SOC/profile" 2>/dev/null && sleep 1
  printf '%-12s -> soc=%s  acpi_toplu=%s  ttp=%s  toplu_choices=%s\n' "$v" \
    "$(cat $SOC/profile)" "$(cat /sys/firmware/acpi/platform_profile)" \
    "$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)" \
    "$(cat /sys/firmware/acpi/platform_profile_choices)"
done
# 2) etki: low-power vs performance, yuk altinda frekans
python3 gu-harness.py --ad pek2-soc-slider \
  --metrik ort_mhz --esik 130 --faz-sure 45 --isinma 10 --tavan-c 95 \
  --yuk ./gu-load --yuk-thread 16 --tekrar 3 \
  --apply-cmd   "echo low-power   > $SOC/profile" \
  --restore-cmd "echo performance > $SOC/profile"
```

```bash
#!/bin/bash
# P-EK-3: Fan max RPM kalibrasyonu (soru 01/#12) + sarj esigi (soru 01/#8)
# sudo ile. Fan kalibrasyonu SESLI ve termal olarak GUVENLI (fan hizlanir).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
F=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = acpi_fan ] && echo "$d"; done)
A=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus ] && echo "$d"; done)
# tum noktalari %100'e cek -> fan tam hiza gitmeli
for i in 1 2 3 4 5 6 7 8; do echo 255 > "$H/pwm1_auto_point${i}_pwm"; done
for i in 1 2 3 4 5 6 7 8; do echo 255 > "$H/pwm2_auto_point${i}_pwm"; done
echo 1 > "$H/pwm1_enable"; echo 1 > "$H/pwm2_enable"
echo "60 s bekleniyor (EC gecikmesi 23 s olculdu)..."
MAX1=0; MAX2=0
for i in $(seq 60); do
  r1=$(cat "$F/fan1_input"); r2=$(cat "$A/fan2_input")
  [ "$r1" -gt "$MAX1" ] && MAX1=$r1
  [ "$r2" -gt "$MAX2" ] && MAX2=$r2
  sleep 1
done
echo "CPU fan max = $MAX1 RPM (acpi_fan, 1 RPM cozunurluk)"
echo "GPU fan max = $MAX2 RPM (asus, 100 RPM cozunurluk)"
echo 3 > "$H/pwm1_enable"; echo 3 > "$H/pwm2_enable"   # fabrikayi geri oku + kapat

# sarj esigi yuvarlamasi
B=/sys/class/power_supply/BAT1/charge_control_end_threshold
ESKI=$(cat $B)
for v in 60 65 70 75 80 100; do
  echo $v > $B 2>/dev/null && echo "  yazildi $v -> geri okuma: $(cat $B)" \
                           || echo "  reddedildi $v"
done
echo $ESKI > $B
```

### 8.9 Kapsam dışı kalan sorular ve nedeni

| grup | adet | neden bu harness cevaplayamaz |
|---|---|---|
| Aura / HID paket formatı (`04` tamamı + `01`/#10,#11 + `02`/#2,#7,#8 + `06`/#6) | 12 | Etki "LED değişti mi" — sysfs sinyali **yok**. Görsel/kamera doğrulama gerekir; ayrı bir harness konusu |
| debugfs / DSTS / DEVS (`01`/#1,2,3,6,13 + `03`/#5,6 + `05`/#7) | 8 | `/sys/kernel/debug` bu makinede ayrıcalıksız açılmıyor `[ÖLÇÜM]`; ayrıca WMI çağrı yolu userspace'e kapalı (külliyatın "tavan" tespiti) |
| GPU modu / supergfxd (`02`/#4,5,6) | 3 | Reboot/oturum kapatma gerektiriyor; A/B/A deseni uygulanamaz |
| GUI / GNOME / systemd / polkit (`05`/#3,4,6 + `06`/#1,2,3,7) | 7 | Donanım etkisi yok; yazılım davranış testi |
| upstream takibi (`03`/#7,8) | 2 | Ölçüm değil, izleme |

**Özet:** 54 açık sorunun **19'u** bu dosyadaki protokollerle doğrudan veya
varyantla cevaplanabilir hale geldi; **3'ü** kısmen bu dosyada zaten cevaplandı
(02/#3 DPTF aralığı, 06/#4 sysfs_notify, 06/#8 CAP_PERFMON); **32'si** kapsam dışı.

> Görev tanımı "en az on beşi cevaplanamaz durumda" diyordu — **19'u için
> protokol ve eşik üretildi.**

---

## 9. Bu dosyanın kendi açık soruları — ölçülmedi, uydurulmadı

1. **`PkgWatt` gürültü tabanı ölçülmedi** → RAPL protokolünün birincil karar
   eşiği **belirlenemedi**. Yöntem §4.4(a)'da, 4 dakikalık root'lu ölçüm.
   **Bu, dosyadaki en önemli eksik.**
2. **MSR ve MMIO RAPL yazımlarının donanım seviyesinde nasıl hakemlik edildiği
   bilinmiyor.** Hiçbir Intel/kernel kaynağı bunu belgelemiyor. P3'ün altı
   senaryosu ampirik olarak cevaplar.
3. **`asus-nb-wmi/ppt_pl1_spl = 5` biriminin ne olduğu bilinmiyor.** Watt olamaz.
   İndeks/seviye/ölçek — §5.6.4'ün kabul-kümesi taraması gerekli.
4. **`asus/pwm2_enable = 0`'ın anlamı bilinmiyor** (`asus_custom_fan_curve`'de 2).
   İki hwmon'un `pwmN_enable`'ları farklı şeyler; ayrım yapılmadı.
5. **Fan eğrisinin profile bağlı olduğu `CIKARIM`, doğrulanmadı.** İki farklı
   günde iki farklı profilde alınmış iki okuma karşılaştırıldı. §5.4.2'deki
   Adım-0 betiği tek oturumda kesinleştirir (risksiz, ~1 dk).
6. **`BAT1/current_now`'ın zaman sabiti ölçülmedi** — gözlemden τ ≈ 15–30 s
   `CIKARIM`. Basamak yanıtı testiyle (yük aç/kapa, 1 Hz, 120 s) kesinleşir.
7. **Bu makinenin hangi adaptörle beslendiği kesin değil.** `ACAD` (Mains)
   `online=1` ama akım/gerilim vermiyor; `ucsi-source-psy-USBC000:001` 45 W PD
   bildiriyor ve yük altında pil boşalıyor. `CIKARIM:` barrel adaptör takılı
   değil. **Kullanıcı 240 W adaptörle tüm ölçümleri tekrarlamalı** — §4'ün
   gürültü tabanları bile değişebilir.
8. **`gu-harness.py`'ın `--apply-cmd`/`--restore-cmd` yolu bu makinede
   çalıştırılmadı** (root yazma yasağı). Örnekleyici/karar çekirdeği çalıştırıldı
   ve §4'ün tüm sayılarını üretti. İlk kullanımda P1 ile uçtan uca doğrulanmalı.
9. **`cpuinfo_avg_freq`'in tam semantiği** (okuma taze örnek zorluyor mu)
   kernel kaynağından **birebir doğrulanmadı**; `CONFIG_CPUFREQ_ARCH_CUR_FREQ=y`
   ve 0,57 µs okuma süresi "cache'ten geliyor" diyor ama
   `arch_freq_get_on_cpu()`'nun bayatlama eşiği okunmadı.
10. **`turbostat --quiet` / `--num_iterations` bu sürümde var mı bilinmiyor** —
    kullanılan man sayfası bunları belgelemiyor. Kurulduktan sonra
    `turbostat --help` ile doğrulanmalı.
11. **GPU yük üreteci belirlenmedi.** P6b tamamlanamıyor. Adaylar:
    `glxgears`(mesa-utils), `vkcube`(vulkan-tools), `nvidia-smi -q -d PERFORMANCE`
    ile boş yük — hiçbiri ölçülmedi.
12. **3 tekrarın yeterli olup olmadığı istatistiksel olarak gösterilmedi.**
    `gu-load` A/B/A fark std %3,40, |max| %5,40 ölçüldü → 3 tekrarın medyanı
    ile eşik aşımı olasılığı hesaplanmadı. `CIKARIM:` 3 yeterli, 5 daha iyi.
13. **`intel_uncore_frequency` etki metriği yok** (`current_freq_khz` 0400).
    Root'la ölçülebilir; ama uncore'un `BAT1` gücüne katkısı ölçülmedi.
14. **`msr` PMU'sundaki `cpu_thermal_margin` olayı denenmedi.** `unit = C`,
    `snapshot = 1` `[ÖLÇÜM]`. TCC protokolü için `package_throttle_count`'tan
    daha sürekli bir sinyal olabilir — `rapl-perf.c` şablonuyla 20 satırda test edilir.

---

## 10. KAYNAKLAR

### 10.1 Kernel kaynak kodu ve belgeleri (v7.1 / master, 2026-07-31'de çekildi)

- https://raw.githubusercontent.com/torvalds/linux/v7.1/Documentation/power/powercap/powercap.rst
  — `energy_uj`, `max_energy_range_uj`, `constraint_X_*`, `enabled` tanımları
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/powercap/intel_rapl_common.c
  — `rapl_default_compute_time_window()` (2^Y×(1+F/4)), `pl_names[]`,
    `set_power_limit()` (geri okuma **yok**), `rapl_detect_powerlimit()`
    (`locked by BIOS`), `rapl_write_pl_data()` (`-EACCES`),
    `get_max_energy_counter()` (`ENERGY_STATUS_MASK = GENMASK(31,0)`)
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/powercap/intel_rapl_msr.c
  — `rapl_msr_priv_intel`, `MSR_PKG_POWER_LIMIT`, `FW_LOCK`(bit 31)/`FW_HIGH_LOCK`(bit 63),
    `limits[RAPL_DOMAIN_PACKAGE] = BIT(POWER_LIMIT2)`, `intel_rapl_msr` platform device
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/int340x_thermal/processor_thermal_rapl.c
  — `rapl_mmio_default`: `reg_unit = 0x5938`,
    `regs[PACKAGE] = {0x59a0, 0x593c, 0x58f0, 0, 0x5930, 0x59b0}`,
    `regs[DRAM] = {0x58e0, 0x58e8, 0x58ec, 0, 0}`,
    `limits[PACKAGE] = BIT(POWER_LIMIT2)|BIT(POWER_LIMIT4)`, control type `"intel-rapl-mmio"`
- https://raw.githubusercontent.com/torvalds/linux/v7.1/drivers/thermal/intel/intel_tcc_cooling.c
  — `cur_state` = °C ofset, `MSR_IA32_TEMPERATURE_TARGET`, `MSR_PLATFORM_INFO`,
    `intel_tcc_get_offset_mask()`, **`X86_MATCH_VFM(INTEL_PANTHERLAKE_L, NULL)` var**
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/fan_attr.c
  — `show_fan_speed()` → `acpi_fan_get_fst()` → `_FST`, **önbellek yok**
- https://github.com/torvalds/linux/blob/master/drivers/platform/x86/asus-wmi.c
  — `fan2_input_show`: WMI `0x00110014`, `& 0xffff`, **`* 100`**
  (dosya WebFetch ile tam çekilemedi — büyüklük; ilgili kod WebSearch alıntısıyla
  ve `03-kernel-suruculer.md`'nin birebir alıntılarıyla doğrulandı)
- https://raw.githubusercontent.com/torvalds/linux/master/drivers/acpi/fan_hwmon.c
  — çekilemedi (HTTP 429). `acpi_fan` hwmon kanalları `[ÖLÇÜM]` ile envanterlendi
- `/usr/lib/modules/7.1.5-1-cachyos/build/drivers/cpufreq/Kconfig.x86`
  — `CONFIG_CPUFREQ_ARCH_CUR_FREQ` metni **yerel dosyadan okundu** `[ÖLÇÜM]`
- https://github.com/torvalds/linux/blob/master/tools/power/x86/turbostat/turbostat.c
  — `INTEL_PANTHERLAKE_L` girdisi

### 10.2 CVE / güvenlik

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
- https://lwn.net/Articles/929547/ — RAPL TPMI desteği (bu makinede `CONFIG_INTEL_RAPL_TPMI=m`)
- https://www.kernel.org/doc/html/latest/power/powercap/powercap.html
- https://kernel-internals.org/power/power-capping/
- https://docs.codecarbon.io/latest/explanation/rapl/ — MMIO'yu tercih eden tekilleştirme
- https://lkml.rescloud.iu.edu/2309.0/04538.html — "powercap: intel_rapl: Fix invalid setting of Power Limit 4"

### 10.4 turbostat / ölçüm araçları

- https://www.systutorials.com/docs/linux/man/8-turbostat/ — sütun tanımları,
  `must be run as root`, `setcap cap_sys_rawio=ep`, `chmod +r /dev/cpu/*/msr`
- https://www.phoronix.com/news/Turbostat-Intel-CWF-PTL — Panther Lake desteği (kernel 6.14)
- https://firefox-source-docs.mozilla.org/performance/turbostat.html
- https://manpages.debian.org/unstable/linux-cpupower/turbostat.8.en.html (erişilemedi, ETIMEOUT)
- https://www.mankier.com/8/turbostat (erişilemedi, ETIMEOUT)
- https://wiki.ubuntu.com/Kernel/Reference/stress-ng — bogo ops "accurate benchmark metric" değil
- https://github.com/ColinIanKing/stress-ng/issues/391 — taskset + bağlam değiştirme sorunu
- https://medium.com/@wrightchen/stress-ng-cpu-benchmark-research-inaccurate-timing-issue-debug-c0c6e72a09e2
- https://www.mankier.com/1/stress-ng
- `pacman -Si turbostat|stress-ng|perf|s-tui|powertop|lm_sensors|sysbench|cpupower` `[ÖLÇÜM 2026-07-31]`

### 10.5 dGPU / NVIDIA

- https://github.com/NVIDIA/open-gpu-kernel-modules/issues/905 — RTD3 D3cold döngüsü
- https://bbs.archlinux.org/viewtopic.php?id=306526&p=2 — `nvidia-smi` kartı uyandırıyor
- https://bbs.archlinux.org/viewtopic.php?pid=2305488#p2305488 — `power_state` ile izleme
- https://github.com/secureblue/secureblue/issues/2404 — kernel 7.0.x dGPU uyku regresyonu
- https://forums.developer.nvidia.com/t/nvidia-rtx-2070-super-mobile-consuming-34-watts-of-power-while-suspended/167704

### 10.6 ASUS ekosistemi

- https://gitlab.com/asus-linux/asusctl/-/issues/758 — **GU605CP 20 W kilit**;
  belirti: profil geçişinden sonra paket gücü ~20 W'a düşüyor; `stress-ng` ile ölçülmüş;
  kök neden `asus_armoury: No matching power limits found for this system`
  + `ppt_pl1_spl`/`ppt_pl2_sppt`/`nv_dynamic_boost` ENODEV(19).
  **Bu makinede aynı dmesg satırı var** `[ÖLÇÜM]`. Depo arşivlenmiş, sorun çözülmemiş.
- https://github.com/OpenGamingCollective/asusctl — yeni ana depo
- https://asus-linux.org/faq/graphics-switching/nvidia-dynamic-boost/

### 10.7 Bu makinede yapılan ölçümler (hepsi 2026-07-31, ayrıcalıksız, salt okuma)

```
/sys/class/powercap/*                         (6 bolge, tum constraint'ler, izinler)
/sys/class/hwmon/hwmon0..11                   (name + tum temp/fan/pwm/curr/in girisleri)
/sys/class/thermal/thermal_zone0..8           (type, temp, policy, tum trip noktalari)
/sys/class/thermal/cooling_device0..23        (type, cur_state, max_state, device)
/sys/devices/pci0000:00/0000:00:04.0/         (power_limits, workload_hint, dlvr, dvfs,
                                               ptc_*_control, tcc_offset_degree_celsius)
/sys/devices/system/cpu/intel_uncore_frequency/package_00_die_00/
/sys/devices/system/cpu/cpufreq/policy0..15/  (tum attribute'lar)
/sys/devices/system/cpu/intel_pstate/
/sys/devices/system/cpu/cpu*/cpu_capacity
/sys/devices/system/cpu/cpu0/thermal_throttle/
/sys/bus/event_source/devices/                (power PMU type+events+scale, msr PMU events)
/sys/class/power_supply/{ACAD,BAT1,ucsi-source-psy-*}/
/sys/bus/pci/devices/0000:02:00.0/power/      (runtime_status, power_state, sure sayaclari)
/proc/driver/nvidia/gpus/0000:02:00.0/power
/sys/devices/platform/asus-nb-wmi/            (tum dosyalar + izinler)
/sys/class/firmware-attributes/asus-armoury/attributes/
/sys/class/platform-profile/platform-profile-{0,1}/
/sys/class/drm/card0/device/tile{0}/gt{0,1}/freq0/
/proc/config.gz, /proc/sys/kernel/perf_event_paranoid, /proc/loadavg, /proc/cpuinfo
journalctl -k -b                              (RAPL/thermal/asus satirlari)
/dev/cpu/0/{msr,cpuid}                        (izinler)
```

**Yapılan aktif ölçümler (yazma YOK, yalnız yük + örnekleme):**
```
idle40.json    400 ornek, 10 Hz, 40 s, tamamen bos      -> guncelleme periyotlari, cozunurluk
yuk1.json      375 ornek,  5 Hz, 75 s, A/B/A            -> faz ortalamalari, fan gecikmesi
okuma gecikmesi 9 dugum x 200 okuma                     -> medyan/p95 ns
gu-load tekrarlanabilirlik 7 x 16 thread x 6 s          -> CV %2,53, A/B/A std %3,40
gu-load pinlenmis          5 x  4 thread x 8 s (cpu0-3) -> CV %3,79
rapl-perf perf_event_open  bos + yuk altinda            -> EACCES (paranoid=2)
openssl speed -multi 16 aes-256-cbc                     -> alternatif yuk karakterizasyonu
```

---

*Bu dosya 2026-07-31'de üretildi. Kernel, `nvidia-open`, `asusctl` ya da adaptör
değişirse §2 ve §4'ü **yeniden ölç** — özellikle §4'ün gürültü tabanları
(arka planda `claude-desktop` + `brave` çalışırken, `loadavg ≈ 2,3` ile alındı;
temiz oturumda daha düşük çıkacaktır ve eşikler sıkılaştırılabilir).*
