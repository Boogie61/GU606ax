# Faz -1 olcumleri — GU606AX

Strateji: `00-STRATEJI.md` §10 Faz -1.
Her bolum bir betigin ciktisidir; elle duzenlenmez, uzerine eklenir.

---

## Faz -1.1 · asus-wmi debugfs ham WMI arayuzu

`2026-07-31T23:37:28+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`48°C` · yük=`2.44 2.43 2.07`

**SONUÇ: EVET.** `/sys/kernel/debug/asus-nb-wmi` var.

```
toplam 0
-r--r--r-- 1 root root 0 Tem 31 16:59 call
-rw-r--r-- 1 root root 0 Tem 31 16:59 ctrl_param
-rw-r--r-- 1 root root 0 Tem 31 16:59 dev_id
-r--r--r-- 1 root root 0 Tem 31 16:59 devs
-r--r--r-- 1 root root 0 Tem 31 16:59 dsts
-rw-r--r-- 1 root root 0 Tem 31 16:59 method_id
```

### DSTS sorgulari (salt okuma)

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

Okuma kılavuzu: `0xFFFFFFFF` / `0x00000000` genelde **desteklenmiyor**;
anlamlı bir değer dönen ID bu BIOS'ta gerçek gövdeye sahip demektir.

→ **Etkisi:** §2 kapsam cümlesi yeniden yazılır; anlamlı DSTS dönen her ID
Faz 6'ya `wmi_debugfs` **opsiyonel arka ucu** olarak girer (ana yola bağımlılık kurulmaz).

---

## Faz -1.2 · Aura yetenek tablosu — `asusd_user_ledmodes.ron`

`2026-07-31T23:37:33+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`49°C` · yük=`2.41 2.42 2.07`

DMI `board_name` = `GU606AX`

### ÖNCE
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

### YAZILAN DOSYA `/etc/asusd/asusd_user_ledmodes.ron`
```ron
// asusd_user_ledmodes.ron — GU606AX icin kullanici tanimli LED yetenek tablosu.
// asusd bu dosyayi /usr/share/asusd/aura_support.ron'dan ONCE okur.
// Sema kaynagi: aura_support.ron icindeki GU605M girdisi (birebir).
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

### SONRA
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

### KARAR
- `SupportedBasicModes` artık `[0]` **değilse** → Faz 3 iki saatlik iş, hidraw gerekmez.
- Hâlâ `[0]` ise → ikinci aday `device_name: "GU606AX"` ve `layout_name: "GU605_2025"` denenir.
- İkisi de tutmazsa → Faz 3 kapatılır, iş Faz 8a'ya (hidraw) devredilir.

**Gözle doğrulama zorunlu** — `SupportedBasicModes` değişse bile LED'in gerçekten
değiştiğini görmek gerekir:
```bash
asusctl aura breathe -c ff0000
asusctl aura rainbow-cycle
asusctl aura static -c 00ff00
```

Geri almak için: `sudo ./f2-aura-ledmodes.sh --geri`

---

## Faz -1.5 · Şarj eşiği granülaritesi

`2026-07-31T23:43:35+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`51°C` · yük=`2.68 2.51 2.21`

Başlangıç değeri: **80**

Kernel 7.1.5-1-cachyos · commit 78bf392ba77d (7.2) bu düğümü boot'ta 100'e zorluyor;
7.1'de zorlamıyor. Aşağıdaki tablo bu makinede neyin kabul edildiğini gösterir.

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

Eski değer geri yazıldı: **80** (hedef 80)

### KARAR
- Tüm değerler tuttuysa → GUI'de **serbest kaydırac** (Faz 5).
- Yalnız 60/80/100 tuttuysa → **üç düğme**, ara değer gösterilmez.
- `asusd` bu düğümün sahibi olarak kalıyor (§6.1) — `gud` yazmaz, yalnız okur.

---

## Faz -1.3 · Ölçüm altyapısı + PkgWatt gürültü tabanı

`2026-07-31T23:43:43+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`active` · pkg=`54°C` · yük=`2.80 2.55 2.23`

### 1. turbostat
Kuruluyor (`pacman -S --needed turbostat`)…
```
```

### 2. `kernel.perf_event_paranoid`
`2` → `0`
Kalıcı yapıldı: `/etc/sysctl.d/99-gu-perf.conf`
Geri almak için: `sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=2`

### 3. `rapl-perf` doğrulaması
```
power PMU type=37  paranoid=0
energy-pkg    delta=113238960282 raw  -> 26.366 J  -> 13.183 W
energy-cores  delta=48021976170 raw  -> 11.181 J  -> 5.590 W
energy-gpu    delta=41181616728 raw  -> 9.588 J  -> 4.794 W
energy-ram    delta=8305214526 raw  -> 1.934 J  -> 0.967 W
```

### 4. Gürültü tabanı — 12 × 5 s

**BOŞTA** (yük yok):

---

## Faz -1.4 · `pwm1_enable=1` ve özel fan eğrisi

`2026-07-31T23:45:40+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`suspended` · pkg=`63°C` · yük=`2.26 2.44 2.22`

Profil test boyunca **`performance`** olarak sabitlendi (eğri profile bağlı — §5.4.2).
asusd test süresince durduruldu (üstüne yazmasın diye).

**Kaydedilen orijinal durum:** `pwm1_enable=2`
```
temp: 0 57 61 65 69 73 78 83 
pwm : 28 45 56 86 112 130 160 181 
```

### A — firmware eğrisi (`pwm1_enable=2`), 90 s
```
```

### B — agresif özel eğri, `pwm1_enable=1`, 90 s

Sıcaklık noktaları **değiştirilmedi** (orijinaliyle aynı); yalnız duty yükseltildi.
Kafes: `raw = ceil(yüzde × 255 / 100)` → yüzdeler `30 50 60 70 80 90 95 100` = raw `77 128 153 179 204 230 243 255`

Geri okuma: `pwm1_enable=1`  (1 bekleniyor)
```
temp: 0 57 61 65 69 73 78 83 
pwm : 77 128 153 179 204 230 243 255 
```

```
```

### A2 — orijinal eğri geri, 90 s (A/B/A sürüklenme iptali)
Geri okuma: `pwm1_enable=2`  (`2` bekleniyor)
```
```

### KARAR
```
A  = 2699.4 RPM
B  = 4465.4 RPM
A2 = 2736.8 RPM
A_ref = (A+A2)/2 = 2718.1
fark = B - A_ref = +1747.3 RPM
esik = 8 RPM (acpi_fan sigma=6,7)

SONUC: Uygulandi — ozel egri GERCEKTEN etki ediyor.
```

Not: tek A/B/A turu. Strateji ≥3 tekrarın medyanını istiyor (§Faz 4 bitiş kriteri 3);
bu ölçüm Faz -1 için **yön tayini**, Faz 4'ün kabul testi değil.

**Son durum:** `pwm1_enable=2` · asusd: active

---

## Faz -1.3 · Ölçüm altyapısı + PkgWatt gürültü tabanı

`2026-07-31T23:50:28+03:00` · kernel `7.1.5-1-cachyos` · asusctl ``

**Ön koşullar:** adaptör=`ACAD(Mains)` USB-C PD=`60 W` · profil=`performance` (ttp=1) · epp=`performance` · dGPU=`suspended` · pkg=`49°C` · yük=`2.12 2.28 2.21`

### 1. turbostat
Kuruluyor (`pacman -S --needed turbostat`)…
```
```

### 2. `kernel.perf_event_paranoid`
`0` → `0`
Kalıcı yapıldı: `/etc/sysctl.d/99-gu-perf.conf`
Geri almak için: `sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=0`

### 3. `rapl-perf` doğrulaması
```
power PMU type=37  paranoid=0
energy-pkg    delta=87100157466 raw  -> 20.280 J  -> 10.140 W
energy-cores  delta=49494433401 raw  -> 11.524 J  -> 5.762 W
energy-gpu    delta=19317055527 raw  -> 4.498 J  -> 2.249 W
energy-ram    delta=6459465663 raw  -> 1.504 J  -> 0.752 W
```

### 4. Gürültü tabanı — 12 × 5 s

**BOŞTA** (yük yok):
```
11.881 9.855 9.198 10.172 10.784 11.679 10.756 12.567 10.168 9.806 8.811 10.153 
```

**YÜK ALTINDA** (`gu-load` 16 iş parçacığı):
```
43.857 43.281 41.950 43.282 42.830 44.092 38.315 34.484 34.826 34.489 35.232 34.927 
```

### 5. Türetilen karar eşiği
```
BOSTA      n=12  ort= 10.486 W  sigma= 1.108 W  3sigma= 3.323 W
YUKTE      n=12  ort= 39.297 W  sigma= 4.242 W  3sigma=12.725 W

bos->yuk farki = +28.811 W

KARAR ESIGI (PkgWatt, 5 s pencere) = 3*sigma_bosta = 3.323 W
Bu esikten buyuk fark -> Sonuc::Uygulandi
Kucuk fark            -> Sonuc::YazildiEtkiYok
```

⚠️ PL1 τ = 27,98 s ölçüldü — **RAPL kolu testlerinde pencere ≥ 60 s olmalı.**
Buradaki 5 s yalnız gürültü tabanı içindir, PL testi için değil.

→ Bu eşik `00-STRATEJI.md` §8.4 tablosundaki `RAPL / PL1` satırına yazılır.
