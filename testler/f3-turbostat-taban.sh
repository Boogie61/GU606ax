#!/bin/bash
# f3-turbostat-taban.sh — Faz -1.3: guc olcum altyapisini kur ve GURULTU TABANINI olc.
#
# NEDEN: [OLCUM] turbostat/stress-ng/perf/evtest kurulu degil, energy_uj mod 0400,
# kernel.perf_event_paranoid=2 -> `rapl-perf` EACCES veriyor. Yani bugun HICBIR CPU
# guc kolu durustce `Uygulandi` diyemez; §8.4'teki uc esik `EsikBelirlenmedi`.
# Karar K1: olcum altyapisi kurulacak.
#
# Bu betik:
#   1. turbostat kurar (265 KiB — "linux-tools" bir PAKET DEGIL, GRUP'tur)
#   2. kernel.perf_event_paranoid = 0 yapar (--kalici ile kalici)
#   3. rapl-perf'in artik calistigini dogrular
#   4. 12x5 s BOS + 12x5 s YUK penceresiyle PkgWatt gurultu tabanini olcer
#   5. karar esigini 3-sigma olarak turetir
#
# Yuk: ./gu-load (AVX2-FMA, deterministik). Termal risk DUSUK — 60 s toplam yuk.
#
# Kullanim:  sudo ./f3-turbostat-taban.sh [--kalici]
set -u
cd "$(dirname "$0")"
. ./ortak.sh
kok_gerek "$@"

KALICI=0
[ "${1:-}" = "--kalici" ] && KALICI=1
N=${N:-12}
PENCERE=${PENCERE:-5}

baslik "Faz -1.3 · Ölçüm altyapısı + PkgWatt gürültü tabanı"
onkosul

# --- 1. turbostat -----------------------------------------------------------
log "### 1. turbostat"
if command -v turbostat >/dev/null; then
    log "Zaten kurulu: \`$(turbostat --version 2>&1 | head -1)\`"
else
    log "Kuruluyor (\`pacman -S --needed turbostat\`)…"
    log '```'
    pacman -S --needed turbostat 2>&1 | tail -20 | logham
    log '```'
fi
log ""

# --- 2. perf_event_paranoid -------------------------------------------------
log "### 2. \`kernel.perf_event_paranoid\`"
ONCE=$(cat /proc/sys/kernel/perf_event_paranoid)
sysctl -w kernel.perf_event_paranoid=0 >/dev/null
log "\`$ONCE\` → \`$(cat /proc/sys/kernel/perf_event_paranoid)\`"
if [ "$KALICI" = 1 ]; then
    printf '# gu606ax olcum harness i — RAPL perf PMU ayricaliksiz okunabilsin\nkernel.perf_event_paranoid = 0\n' \
        > /etc/sysctl.d/99-gu-perf.conf
    log "Kalıcı yapıldı: \`/etc/sysctl.d/99-gu-perf.conf\`"
    log "Geri almak için: \`sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=$ONCE\`"
else
    log "**Geçici** — reboot'ta \`$ONCE\`'e döner. Kalıcı için: \`--kalici\`"
fi
log ""

# --- 3. rapl-perf dogrulamasi ----------------------------------------------
log "### 3. \`rapl-perf\` doğrulaması"
[ -x ./rapl-perf ] || gcc -O2 -o rapl-perf rapl-perf.c
log '```'
./rapl-perf 2 2>&1 | logham
log '```'
if ! ./rapl-perf 1 2>&1 | grep -q 'energy-pkg.*W'; then
    log ""
    log "⚠️ \`energy-pkg\` hâlâ okunamıyor — gürültü tabanı ölçülemez."
    log "→ §8.4'teki üç eşik \`EsikBelirlenmedi\` kalır, Faz 6 \`YazildiEtkiOlculemedi\` üretir."
    exit 1
fi
log ""

# --- 4. gurultu tabani ------------------------------------------------------
[ -x ./gu-load ] || gcc -O2 -mavx2 -mfma -pthread -o gu-load gu-load.c

olc() {  # $1=etiket  -> N adet PENCERE saniyelik PkgWatt
    local i
    for i in $(seq 1 "$N"); do
        ./rapl-perf "$PENCERE" 2>/dev/null | awk '/energy-pkg/ && /W$/ {print $(NF-1)}'
    done
}

log "### 4. Gürültü tabanı — ${N} × ${PENCERE} s"
log ""
log "**BOŞTA** (yük yok):"
BOS=$(olc bos)
log '```'
echo "$BOS" | tr '\n' ' ' | logham
echo | logham
log '```'

log ""
log "**YÜK ALTINDA** (\`gu-load\` $(nproc) iş parçacığı):"
./gu-load "$(nproc)" $(( N * PENCERE + 15 )) >/dev/null 2>&1 &
YUK_PID=$!
sleep 10   # isinma
YUKLU=$(olc yuk)
kill "$YUK_PID" 2>/dev/null || true
wait "$YUK_PID" 2>/dev/null || true
log '```'
echo "$YUKLU" | tr '\n' ' ' | logham
echo | logham
log '```'
log ""

# --- 5. esik turetimi -------------------------------------------------------
log "### 5. Türetilen karar eşiği"
log '```'
{ echo "$BOS"; echo "---"; echo "$YUKLU"; } | awk '
    /^---$/ { faz=1; next }
    { if (faz==0) { b[++nb]=$1 } else { y[++ny]=$1 } }
    function ist(a, n, etiket,   i,s,m,v,sd) {
        s=0; for(i=1;i<=n;i++) s+=a[i]; m=s/n;
        v=0; for(i=1;i<=n;i++) v+=(a[i]-m)^2; sd=(n>1)?sqrt(v/(n-1)):0;
        printf "%-10s n=%-3d ort=%7.3f W  sigma=%6.3f W  3sigma=%6.3f W\n", etiket, n, m, sd, 3*sd;
        return m;
    }
    END {
        mb=ist(b, nb, "BOSTA");
        my=ist(y, ny, "YUKTE");
        printf "\nbos->yuk farki = %+.3f W\n", my-mb;
        sb=0; for(i=1;i<=nb;i++) sb+=(b[i]-mb)^2; sdb=(nb>1)?sqrt(sb/(nb-1)):0;
        printf "\nKARAR ESIGI (PkgWatt, %d s pencere) = 3*sigma_bosta = %.3f W\n", '"$PENCERE"', 3*sdb;
        printf "Bu esikten buyuk fark -> Sonuc::Uygulandi\n";
        printf "Kucuk fark            -> Sonuc::YazildiEtkiYok\n";
    }' 2>&1 | logham
log '```'
log ""
log "⚠️ PL1 τ = 27,98 s ölçüldü — **RAPL kolu testlerinde pencere ≥ 60 s olmalı.**"
log "Buradaki ${PENCERE} s yalnız gürültü tabanı içindir, PL testi için değil."
log ""
log "→ Bu eşik \`00-STRATEJI.md\` §8.4 tablosundaki \`RAPL / PL1\` satırına yazılır."
