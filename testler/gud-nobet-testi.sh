#!/bin/bash
# gud-nobet-testi.sh — gud'un nöbet döngüsünü doğrular. root gerekir.
#
# İki soruyu cevaplar:
#   1. `poll(POLLPRI)` busy-loop yapıyor mu? (belgelenmiş tuzak: taze fd'de
#      okumadan poll edilirse %100 CPU) — kriter: boşta CPU < %1
#   2. Profil değişimini gerçekten yakalıyor mu?
#
# Fan eğrisi yönetimi bu testte KAPALI (/etc/gu/fan-egrisi yok) → fanlara
# dokunulmaz, termal risk sıfır.
set -u
cd "$(dirname "$0")/.."

[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }
[ -x target/release/gud ] || { echo "önce: cargo build --release" >&2; exit 1; }

KULLANICI="${SUDO_USER:-boogie}"
GU="target/release/gu"
LOG=$(mktemp)

# Bilinen başlangıç durumu kur — yoksa ilk geçiş no-op olur ve sayaç yanıltır.
# (İlk turda tam bu oldu: makine zaten balanced'dı, "3 bekledim 2 gördüm" dedim,
#  oysa gerçekte 2 geçiş vardı ve ikisi de yakalanmıştı.)
BASLANGIC=performance
echo "▶ başlangıç durumu: $BASLANGIC"
sudo -u "${SUDO_USER:-boogie}" target/release/gu profil "$BASLANGIC" -q >/dev/null 2>&1
sleep 2

echo "▶ gud başlatılıyor (fan yönetimi kapalı)"
./target/release/gud > "$LOG" 2>&1 &
GUD=$!
sleep 3

if ! kill -0 "$GUD" 2>/dev/null; then
    echo "✘ gud başlamadı:"; cat "$LOG"; exit 1
fi

cpu() { awk '{print $14+$15}' "/proc/$GUD/stat" 2>/dev/null || echo 0; }
prof() { sudo -u "$KULLANICI" "$GU" profil "$1" -q >/dev/null 2>&1; }

a=$(cpu)
echo "▶ profil değişimleri: $BASLANGIC → balanced → quiet → performance"
prof balanced; sleep 3
prof quiet;    sleep 3
prof performance; sleep 4
b=$(cpu)

echo "▶ 10 sn boşta ölçüm"
sleep 10
c=$(cpu)

kill "$GUD" 2>/dev/null; wait "$GUD" 2>/dev/null

echo
awk -v a="$a" -v b="$b" -v c="$c" 'BEGIN{
  akt=(b-a)/100; bos=(c-b)/100;
  printf "CPU  aktif 10 sn : %.2f sn\n", akt;
  printf "CPU  boşta 10 sn : %.2f sn  (%%%.2f)\n", bos, bos/10*100;
  print "";
  if (bos/10*100 < 1.0) print "✔ BUSY-LOOP YOK — boşta CPU eşiğin (%1) altında";
  else                  print "✘ BUSY-LOOP VAR — poll fd okunmadan çağrılıyor olabilir";
}'

echo
yakalanan=$(grep -c 'profil .* →' "$LOG")
echo "yakalanan profil değişimi: $yakalanan / 3"
if [ "$yakalanan" -ge 3 ]; then
    echo "✔ nöbet profil değişimlerini yakalıyor"
else
    echo "✘ bazı değişimler kaçtı — aşağıdaki günlükte hangi geçişlerin"
    echo "  göründüğüne bak; başlangıç durumu beklenenden farklıysa sayaç yanıltır."
fi
echo
echo "--- gud günlüğü ---"
cat "$LOG"
rm -f "$LOG"
