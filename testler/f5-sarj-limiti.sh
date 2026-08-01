#!/bin/bash
# f5-sarj-limiti.sh — Faz -1.5: sarj esigi gercekten serbest mi, 60/80/100 kafesinde mi?
#
# NEDEN: GUI'de sarj siniri kaydiragi mi olacak yoksa uc dugme mi — buna bagli (Faz 5).
# Ayrica kernel 7.2'de charge_control_end_threshold boot'ta zorla 100'e yaziliyor
# (commit 78bf392ba77d, 2026-07-10); 7.1'de kernel EC'ye dokunmuyor. gud bu farki
# `GeriAlindi` ile KARISTIRMAMALI (§11 regresyon assert'i).
#
# Deger EC'de saklaniyor; test bittiginde ESKI DEGER geri yazilir.
# Termal/elektriksel risk YOK.
set -u
cd "$(dirname "$0")"
. ./ortak.sh
kok_gerek "$@"

N=/sys/class/power_supply/BAT1/charge_control_end_threshold

baslik "Faz -1.5 · Şarj eşiği granülaritesi"
onkosul

if [ ! -e "$N" ]; then
    log "**\`$N\` yok** — bu makinede şarj eşiği düğümü bulunamadı."
    exit 0
fi

ESKI=$(cat "$N")
log "Başlangıç değeri: **$ESKI**"
log ""
log "Kernel $(uname -r) · commit 78bf392ba77d (7.2) bu düğümü boot'ta 100'e zorluyor;"
log "7.1'de zorlamıyor. Aşağıdaki tablo bu makinede neyin kabul edildiğini gösterir."
log ""

log '```'
{
    printf '%-8s %-10s %-10s %s\n' "yazilan" "geri_okuma" "sonuc" "not"
    printf '%-8s %-10s %-10s %s\n' "--------" "----------" "----------" "---"
    for v in 60 65 70 75 80 85 90 95 100; do
        if echo "$v" > "$N" 2>/dev/null; then
            sleep 0.4
            geri=$(cat "$N")
            if [ "$geri" = "$v" ]; then
                printf '%-8s %-10s %-10s %s\n' "$v" "$geri" "TUTTU" ""
            else
                printf '%-8s %-10s %-10s %s\n' "$v" "$geri" "KAYDI" "firmware yuvarladi"
            fi
        else
            printf '%-8s %-10s %-10s %s\n' "$v" "-" "REDDEDILDI" "errno: $?"
        fi
    done
} 2>&1 | logham
log '```'
log ""

echo "$ESKI" > "$N" 2>/dev/null
sleep 0.4
log "Eski değer geri yazıldı: **$(cat "$N")** (hedef $ESKI)"
log ""
log "### KARAR"
log "- Tüm değerler tuttuysa → GUI'de **serbest kaydırac** (Faz 5)."
log "- Yalnız 60/80/100 tuttuysa → **üç düğme**, ara değer gösterilmez."
log "- \`asusd\` bu düğümün sahibi olarak kalıyor (§6.1) — \`gud\` yazmaz, yalnız okur."
