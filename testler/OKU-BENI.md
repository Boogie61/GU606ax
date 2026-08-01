# `testler/` — ölçüm harness'i

İki tür dosya var:

- **`f1`–`f5`** — `00-STRATEJI.md` §10 **Faz -1**'in beş ölçümü. Sırayla çalıştırılır,
  hepsi sonucu `arastirma/20-faz-eksi-1-olcumler.md` dosyasına ekler.
- **`p1`–`p6`, `gu-*`, `rapl-*`** — `arastirma/08-olcum-harness.md`'den birebir
  çıkarılan protokol betikleri. Faz 4 ve Faz 6'da kullanılacak; Faz -1 için gerekli değil.

Hiçbiri harici bağımlılık istemiyor: `gcc`, `python3` (stdlib), `coreutils`.

---

## Faz -1 — çalıştırma sırası

| # | betik | root | süre | risk | ne değiştirir |
|---|---|---|---|---|---|
| 1 | `f1-debugfs.sh` | evet | 10 sn | **yok** (salt okuma) | §2 kapsam cümlesi + Faz 6'nın büyüklüğü |
| 2 | `f2-aura-ledmodes.sh` | evet | 1 dk | düşük, geri alınır | Faz 3: iki saat mi, iki hafta mı |
| 5 | `f5-sarj-limiti.sh` | evet | 30 sn | **yok** (eski değer geri yazılır) | Faz 5'te kaydırac mı üç düğme mi |
| 3 | `f3-turbostat-taban.sh` | evet | 4 dk | düşük (60 sn CPU yükü) | Faz 6'nın `Uygulandi` deme hakkı |
| 4 | `f4-fan-egrisi.sh` | evet | 5 dk | düşük — eğri **agresif**, soğutmayı artırır | Faz 4'ün tüm temeli |

```bash
cd ~/Projeler/gu606ax/testler
sudo ./f1-debugfs.sh
```

```bash
sudo ./f2-aura-ledmodes.sh
```

```bash
sudo ./f5-sarj-limiti.sh
```

```bash
sudo ./f3-turbostat-taban.sh --kalici
```

```bash
sudo ./f4-fan-egrisi.sh
```

Beşi de bittiğinde `arastirma/20-faz-eksi-1-olcumler.md` Faz -1'in bitiş
kriterini karşılar: **beş sorunun beşi de tarihli, her biri evet/hayır/bilinmiyor.**

---

## Tasarım kuralları (hepsi `00-STRATEJI.md` §8.2'den)

1. **Düğüm `name` ile çözülür** — `hwmon_bul`, `pp_bul`. Hiçbir betikte
   `hwmon7` gibi sabit indeks yok; indeksler aynı oturum içinde yer değiştiriyor.
2. **Her ölçüm kaydına ön koşullar yazılır** — adaptör gücü, profil, EPP,
   dGPU `runtime_status`, paket sıcaklığı, yük. `onkosul` bunu yapıyor.
   Sebebi: makine "AC"de görünürken 60 W USB-C PD'de olabiliyor ve o adaptörle
   110 W'lık bir PL testi anlamsız.
3. **Geri alma zorunlu.** `f4` orijinal 16 eğri değerini + `pwm1_enable`'ı
   başta kaydedip sonda aynen geri yazar; `trap` ile Ctrl-C'de de geri alır.
   `f5` eski eşiği geri yazar. `f2`'nin `--geri` seçeneği var.
4. **İptal koşulu.** `f4` paket sıcaklığı 90 °C'yi aşarsa testi keser ve geri alır.
5. **Fan `acpi_fan`'dan okunur**, `asus`'tan değil — 100 kat çözünürlük farkı
   (`asus = floor(acpi/100)·100`), gürültü tabanı 6,7 RPM'e karşı ≥28,9 RPM.
6. **Duty kafesi `ceil(yüzde × 255 / 100)`** — `floor` round-trip'te 101 değerin
   95'ini aşağı kaydırıyor ve "eğrinin aşağı yürümesi"nin sebebi tam olarak bu.

## `f4` neden termal olarak güvenli

Yazılan eğri **agresif** (duty %30→%100), yani fan daha erken ve daha hızlı
dönüyor — soğutma azalmıyor, artıyor. Yük üretilmiyor; eğrinin ilk noktası
(`temp 0`) boştayken de geçerli olduğu için fark yüksüz görülebiliyor.
Tehlikeli yön (eğriyi **düşürmek**) hiç denenmiyor.

## Bilinen sınır

`f4` tek bir A/B/A turu koşuyor. Faz 4'ün bitiş kriteri **3 tekrarın medyanını**
istiyor. Bu betik Faz -1 için **yön tayini**, Faz 4'ün kabul testi değil.
