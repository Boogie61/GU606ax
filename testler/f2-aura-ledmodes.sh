#!/bin/bash
# f2-aura-ledmodes.sh — Faz -1.2: Aura'nin "tek mod" sinirini veri dosyasiyla ac.
#
# NEDEN: /usr/share/asusd/aura_support.ron icinde GU603/GU604/GU605 var, GU606 YOK.
# asusd gunlugu: "the aura_support.ron file has no entry for this model" ->
# basic_modes: [Static]'e dusuyor, SupportedBasicModes=[0].
# Ama asusd ikilisinde `/etc/asusd/asusd_user_ledmodes.ron` dizesi VAR ve bu dosya
# aura_support.ron'dan ONCE okunuyor. /etc/asusd/ icinde dosya HIC YOK -> hic denenmemis.
#
# Bu 9 satirlik dosya tutarsa Faz 3 iki saatte biter; tutmazsa is hidraw'a (Faz 8a) kalir.
#
# ⚠️ Duzenlenecek dosya `aura_19b6.ron` DEGIL — onu asusd her acilista uzerine yazar.
#
# Kullanim:  sudo ./f2-aura-ledmodes.sh          (dosyayi yaz, asusd'yi yeniden baslat, olc)
#            sudo ./f2-aura-ledmodes.sh --geri   (dosyayi kaldir, eski hale don)
set -u
cd "$(dirname "$0")"
. ./ortak.sh
kok_gerek "$@"

HEDEF=/etc/asusd/asusd_user_ledmodes.ron
AURA_YOL=/xyz/ljones/aura/19b6_2_4

durum_oku() {
    echo "SupportedBasicModes: $(busctl --system get-property xyz.ljones.Asusd "$AURA_YOL" xyz.ljones.Aura SupportedBasicModes 2>&1 | tr '\n' ' ')"
    echo "SupportedBasicZones: $(busctl --system get-property xyz.ljones.Asusd "$AURA_YOL" xyz.ljones.Aura SupportedBasicZones 2>&1 | tr '\n' ' ')"
    echo "asusd gunlugu (aura):"
    journalctl -u asusd -b --no-pager 2>/dev/null | grep -iE 'aura|led|ledmode' | tail -8
}

if [ "${1:-}" = "--geri" ]; then
    baslik "Faz -1.2 · GERİ ALMA"
    rm -fv "$HEDEF" 2>&1 | logham
    systemctl restart asusd && sleep 3
    log '```'
    durum_oku 2>&1 | logham
    log '```'
    exit 0
fi

baslik "Faz -1.2 · Aura yetenek tablosu — \`asusd_user_ledmodes.ron\`"
onkosul

BOARD=$(cat /sys/class/dmi/id/board_name)
log "DMI \`board_name\` = \`$BOARD\`"
log ""

log "### ÖNCE"
log '```'
durum_oku 2>&1 | logham
log '```'
log ""

if [ -e "$HEDEF" ]; then
    cp -a "$HEDEF" "$HEDEF.yedek.$(date +%s)"
    log "(mevcut dosya yedeklendi)"
fi

# Sema, /usr/share/asusd/aura_support.ron icindeki GU605M girdisinden birebir alindi.
# device_name esleme onek bazli gorunuyor (GU605M <- GU605MY), bu yuzden "GU606"
# hem GU606AX'i hem kardeslerini yakalamali. Tutmazsa ikinci aday: tam "GU606AX".
cat > "$HEDEF" <<'RON'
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
RON
chmod 644 "$HEDEF"

log "### YAZILAN DOSYA \`$HEDEF\`"
log '```ron'
cat "$HEDEF" | logham
log '```'
log ""

systemctl restart asusd
sleep 3

log "### SONRA"
log '```'
durum_oku 2>&1 | logham
log '```'
log ""

log "### KARAR"
log "- \`SupportedBasicModes\` artık \`[0]\` **değilse** → Faz 3 iki saatlik iş, hidraw gerekmez."
log "- Hâlâ \`[0]\` ise → ikinci aday \`device_name: \"GU606AX\"\` ve \`layout_name: \"GU605_2025\"\` denenir."
log "- İkisi de tutmazsa → Faz 3 kapatılır, iş Faz 8a'ya (hidraw) devredilir."
log ""
log "**Gözle doğrulama zorunlu** — \`SupportedBasicModes\` değişse bile LED'in gerçekten"
log "değiştiğini görmek gerekir:"
log '```bash'
log "asusctl aura effect static -c 00ff00"
log "asusctl aura effect breathe --colour ff0000 --colour2 0000ff --speed med"
log "asusctl aura effect rainbow-cycle --speed med"
log "asusctl aura effect pulse -c ff00ff"
log '```'
log "(sözdizimi asusctl 6.3.10'dan doğrulandı: efektler \`aura effect\` altında,"
log "\`breathe\` \`--colour\`/\`--colour2\`/\`--speed\` istiyor, \`-c\` kısayolu yalnız tek renkli efektlerde)"
log ""
log "Geri almak için: \`sudo ./f2-aura-ledmodes.sh --geri\`"
