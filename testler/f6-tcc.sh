#!/bin/bash
# f6-tcc.sh — TCC Offset'in ETKİSİNİ A/B/A ile ölçer.
#
# TCC Offset, CPU'nun kendini kısmaya başladığı sıcaklığı Tj_max'tan kaç derece
# aşağı çektiğini söyler. Yükseltmek = tavan düşer = tepe sıcaklık ve fan devri
# düşer. Sessizlik için RAPL'den daha doğrudan bir kol olabilir.
#
# ⚠️ FAN GÜRÜLTÜLÜ OLUR — üç yük penceresi var. Sessiz ortamdaysan sonra çalıştır.
# Toplam süre ~5 dakika.
#
# Ölçülen metrikler (yük altında plato):
#   - paket sıcaklığı  → tavanın gerçekten düştüğünün kanıtı
#   - ortalama frekans → kısılmanın gerçekten olduğunun kanıtı
#   - fan RPM          → sessizlik kazancının kanıtı
#
# Güvenlik: yalnız offset YÜKSELTİLİR (soğutucu yön). Test sonunda eski değer
# geri yazılır; Ctrl-C'de de trap ile geri alınır.
set -u
cd "$(dirname "$0")/.."
[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }

# ⚠️ Taban AÇIKÇA verilir, mevcut durumdan OKUNMAZ.
# İlk sürümde taban `cur_state`'ten okunuyordu; kullanıcı testten hemen önce
# 15 yazdığı için A ve B aynı değer oldu ve test 15'i 15'le karşılaştırdı.
# (Boşa gitmedi: o null deney yük altındaki gürültü tabanını verdi —
#  ±2 °C, ±164 rpm, ±118 MHz. Aşağıdaki eşikler ondan türetildi.)
TABAN=${TABAN:-3}         # kernel varsayılanı
YUKSEK=${YUKSEK:-15}      # test edilecek offset
PENCERE=${PENCERE:-70}    # her fazın süresi (sn)
TAVAN_C=95

TCC=$(for d in /sys/class/thermal/cooling_device*; do
        grep -qi TCC "$d/type" 2>/dev/null && echo "$d"; done | head -1)
[ -n "$TCC" ] || { echo "TCC Offset düğümü yok" >&2; exit 1; }
C=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat "$d/name" 2>/dev/null)" = coretemp ] && echo "$d"; done)
F=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat "$d/name" 2>/dev/null)" = acpi_fan ] && echo "$d"; done)

ESKI=$(cat "$TCC/cur_state")   # test sonunda buraya dönülür
if [ "$TABAN" = "$YUKSEK" ]; then
    echo "TABAN ($TABAN) ile YUKSEK ($YUKSEK) aynı — bu test hiçbir şey ölçmez." >&2
    echo "Örnek: sudo TABAN=3 YUKSEK=20 $0" >&2
    exit 2
fi
geri() { echo "$ESKI" > "$TCC/cur_state" 2>/dev/null; pkill -f gu-load 2>/dev/null; }
trap 'echo; echo "!! kesildi, geri alınıyor"; geri; exit 130' INT TERM

[ -x testler/gu-load ] || { echo "önce: gcc -O2 -mavx2 -mfma -pthread -o testler/gu-load testler/gu-load.c"; exit 1; }

olc() {  # $1=etiket $2=offset
    echo "$2" > "$TCC/cur_state"
    printf '%-14s offset=%-3s ' "$1" "$(cat "$TCC/cur_state")"
    testler/gu-load "$(nproc)" $((PENCERE + 15)) >/dev/null 2>&1 &
    local yuk=$!
    sleep 25                                  # ısınma — plato oturana kadar
    local n=0 st=0 sf=0 shz=0
    local bitis=$(( $(date +%s) + PENCERE - 25 ))
    while [ "$(date +%s)" -lt "$bitis" ]; do
        local t=$(( $(cat "$C/temp1_input") / 1000 ))
        [ "$t" -gt "$TAVAN_C" ] && { kill $yuk 2>/dev/null; geri; echo "IPTAL ${t}C"; exit 2; }
        st=$((st + t)); sf=$((sf + $(cat "$F/fan1_input")))
        local hz=0 k=0
        for p in /sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq; do
            hz=$((hz + $(cat "$p"))); k=$((k + 1))
        done
        shz=$((shz + hz / k)); n=$((n + 1)); sleep 2
    done
    kill $yuk 2>/dev/null; wait $yuk 2>/dev/null
    printf 'temp=%d°C  fan=%d rpm  ort.frek=%d MHz\n' \
        $((st / n)) $((sf / n)) $((shz / n / 1000))
    echo "$((st / n)) $((sf / n)) $((shz / n / 1000))" > /tmp/f6-$1
    sleep 20   # fazlar arası soğuma
}

echo "TCC Offset A/B/A · her faz ${PENCERE} sn"
echo "taban=$TABAN  test=$YUKSEK  (test sonunda $ESKI'e dönülecek)"
echo
olc A1 "$TABAN"
olc B  "$YUKSEK"
olc A2 "$TABAN"
geri

echo
read -r ta fa ha < /tmp/f6-A1
read -r tb fb hb < /tmp/f6-B
read -r tc fc hc < /tmp/f6-A2
awk -v ta=$ta -v tb=$tb -v tc=$tc -v fa=$fa -v fb=$fb -v fc=$fc \
    -v ha=$ha -v hb=$hb -v hc=$hc -v y=$YUKSEK -v e=$ESKI 'BEGIN{
  tr=(ta+tc)/2; fr=(fa+fc)/2; hr=(ha+hc)/2;
  printf "A_ref (offset=%s):  %.0f °C  %.0f rpm  %.0f MHz\n", e, tr, fr, hr;
  printf "B     (offset=%s):  %d °C  %d rpm  %d MHz\n", y, tb, fb, hb;
  printf "fark             : %+.0f °C  %+.0f rpm  %+.0f MHz\n\n", tb-tr, fb-fr, hb-hr;
  # Esikler OLCULMUS gurultu tabanindan: yuk altinda ayni ayarla ±2 °C,
  # ±164 rpm, ±118 MHz sapma gorulduu. Esik = tabanin ~1,5 kati.
  if (tr-tb >= 3)   printf "SONUC: Uygulandi — tavan gercekten dustu (%.0f °C daha serin)\n", tr-tb;
  else              printf "SONUC: YazildiEtkiYok — sicaklik farki %.0f °C, gurultu tabaninin (3 °C) altinda\n", tr-tb;
  if (fr-fb >= 250) printf "  ve fan %.0f rpm daha sessiz (esik 250)\n", fr-fb;
  if (hr-hb >= 200) printf "  bedeli: ortalama frekans %.0f MHz dustu (esik 200)\n", hr-hb;
}'
rm -f /tmp/f6-A1 /tmp/f6-B /tmp/f6-A2
echo
echo "TCC Offset geri yazıldı: $(cat "$TCC/cur_state")"
