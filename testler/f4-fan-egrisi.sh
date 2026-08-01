#!/bin/bash
# f4-fan-egrisi.sh — Faz -1.4: `pwm1_enable=1` bu makinede ne yapiyor?
#
# NEDEN: [OLCUM] su an pwm1_enable = pwm2_enable = 2, yani ozel fan egrisi HIC
# devrede degil. Belgelerdeki tum egri gozlemleri bu yanlis varsayim uzerineydi.
# Faz 4'un (fan egrisi + gud) tum temeli bu olcume dayaniyor.
#
# TASARIM — termal risk SIFIR olacak sekilde:
#   * Yazilan egri AGRESIF (daha yuksek duty) — sogutmayi ARTIRIR, azaltmaz.
#   * Yuk uretilmez; ilk egri noktasi (temp 0) bostayken de gecerli oldugu icin
#     fark boslukta gorulmeli.
#   * Paket sicakligi 90 C'yi asarsa test derhal iptal edilir ve egri geri alinir.
#   * Orijinal 16 deger ve pwm1_enable basta kaydedilir, sonda AYNEN geri yazilir.
#   * EC gecikmesi 23,2 s olculdu -> her faz 90 s ornekleniyor.
#
# Kafes: raw = ceil(yuzde * 255 / 100)   (floor DEGIL — §5.4.3)
#
# Kullanim:  sudo ./f4-fan-egrisi.sh
set -u
cd "$(dirname "$0")"
. ./ortak.sh
kok_gerek "$@"

PENCERE=${PENCERE:-90}
TAVAN_C=90

H=$(hwmon_bul asus_custom_fan_curve) || { echo "asus_custom_fan_curve hwmon yok" >&2; exit 1; }
F=$(hwmon_bul acpi_fan)              || { echo "acpi_fan hwmon yok" >&2; exit 1; }
A=$(hwmon_bul asus)                  || true
PP=$(pp_bul asus-wmi)                || { echo "asus-wmi platform-profile yok" >&2; exit 1; }

# --- durumu kaydet ----------------------------------------------------------
ESKI_ENABLE=$(cat "$H/pwm1_enable")
ESKI_PROFIL=$(cat "$PP/profile")
ESKI_TEMP=(); ESKI_PWM=()
for i in 1 2 3 4 5 6 7 8; do
    ESKI_TEMP+=("$(cat "$H/pwm1_auto_point${i}_temp")")
    ESKI_PWM+=("$(cat "$H/pwm1_auto_point${i}_pwm")")
done

ASUSD_AKTIFTI=0
systemctl is-active --quiet asusd && ASUSD_AKTIFTI=1

geri_al() {
    for i in 1 2 3 4 5 6 7 8; do
        echo "${ESKI_TEMP[$((i-1))]}" > "$H/pwm1_auto_point${i}_temp" 2>/dev/null || true
        echo "${ESKI_PWM[$((i-1))]}"  > "$H/pwm1_auto_point${i}_pwm"  2>/dev/null || true
    done
    echo "$ESKI_ENABLE" > "$H/pwm1_enable" 2>/dev/null || true
    [ "$ASUSD_AKTIFTI" = 1 ] && systemctl start asusd 2>/dev/null
    return 0
}
trap 'echo; echo "!! kesildi — geri aliniyor"; geri_al; exit 130' INT TERM

# --- ornekleyici ------------------------------------------------------------
ornekle() {  # $1=etiket  $2=saniye
    local etiket="$1" sure="$2" bitis=$(( $(date +%s) + $2 )) dosya
    dosya=$(mktemp)
    while [ "$(date +%s)" -lt "$bitis" ]; do
        local t; t=$(pkg_temp_c)
        if [ -n "$t" ] && [ "$t" -gt "$TAVAN_C" ]; then
            echo "IPTAL: paket sicakligi ${t}C > ${TAVAN_C}C" >&2
            rm -f "$dosya"; geri_al; exit 2
        fi
        printf '%s %s %s\n' "$(cat "$F/fan1_input")" "${A:+$(cat "$A/fan1_input" 2>/dev/null)}" "$t" >> "$dosya"
        sleep 2
    done
    awk -v e="$etiket" '{n++; s+=$1; if(min==""||$1<min)min=$1; if($1>max)max=$1; ts+=$3}
        END{printf "%-22s n=%-3d acpi_fan1: ort=%.1f min=%d max=%d   pkg_ort=%.1fC\n",
                   e, n, s/n, min, max, ts/n}' "$dosya"
    awk '{s+=$1; n++} END{printf "%.2f", s/n}' "$dosya"  > "${dosya}.ort"
    echo "$dosya"
}

baslik "Faz -1.4 · \`pwm1_enable=1\` ve özel fan eğrisi"
onkosul

log "Profil test boyunca **\`$ESKI_PROFIL\`** olarak sabitlendi (eğri profile bağlı — §5.4.2)."
log "asusd test süresince durduruldu (üstüne yazmasın diye)."
log ""
log "**Kaydedilen orijinal durum:** \`pwm1_enable=$ESKI_ENABLE\`"
log '```'
{ printf 'temp: '; printf '%s ' "${ESKI_TEMP[@]}"; echo
  printf 'pwm : '; printf '%s ' "${ESKI_PWM[@]}";  echo; } | logham
log '```'
log ""

systemctl stop asusd 2>/dev/null
sleep 1

# --- A: firmware egrisi (mevcut hal) ---------------------------------------
log "### A — firmware eğrisi (\`pwm1_enable=$ESKI_ENABLE\`), ${PENCERE} s"
log '```'
DA=$(ornekle "A firmware" "$PENCERE" | tee /dev/stderr | tail -1)
log '```'
ORT_A=$(cat "${DA}.ort" 2>/dev/null || echo 0)

# --- B: agresif ozel egri ---------------------------------------------------
# yuzde -> raw, ceil kafesi
YUZDE=(30 50 60 70 80 90 95 100)
RAW=()
for p in "${YUZDE[@]}"; do RAW+=("$(( (p * 255 + 99) / 100 ))"); done

log ""
log "### B — agresif özel eğri, \`pwm1_enable=1\`, ${PENCERE} s"
log ""
log "Sıcaklık noktaları **değiştirilmedi** (orijinaliyle aynı); yalnız duty yükseltildi."
log "Kafes: \`raw = ceil(yüzde × 255 / 100)\` → yüzdeler \`${YUZDE[*]}\` = raw \`${RAW[*]}\`"
log ""

for i in 1 2 3 4 5 6 7 8; do
    echo "${ESKI_TEMP[$((i-1))]}" > "$H/pwm1_auto_point${i}_temp"
    echo "${RAW[$((i-1))]}"       > "$H/pwm1_auto_point${i}_pwm"
done
# EN SONDA enable — §Faz 4 protokolu
if ! echo 1 > "$H/pwm1_enable" 2>/dev/null; then
    log "⚠️ \`pwm1_enable=1\` **REDDEDİLDİ** (errno $?) — özel eğri bu makinede açılamıyor."
    geri_al
    exit 1
fi
sleep 1
log "Geri okuma: \`pwm1_enable=$(cat "$H/pwm1_enable")\`  (1 bekleniyor)"
log '```'
{ printf 'temp: '; for i in 1 2 3 4 5 6 7 8; do printf '%s ' "$(cat "$H/pwm1_auto_point${i}_temp")"; done; echo
  printf 'pwm : '; for i in 1 2 3 4 5 6 7 8; do printf '%s ' "$(cat "$H/pwm1_auto_point${i}_pwm")";  done; echo; } | logham
log '```'
log ""
log '```'
DB=$(ornekle "B agresif" "$PENCERE" | tee /dev/stderr | tail -1)
log '```'
ORT_B=$(cat "${DB}.ort" 2>/dev/null || echo 0)

# --- A2: geri don, surukleme iptali ----------------------------------------
log ""
log "### A2 — orijinal eğri geri, ${PENCERE} s (A/B/A sürüklenme iptali)"
geri_al
sleep 1
log "Geri okuma: \`pwm1_enable=$(cat "$H/pwm1_enable")\`  (\`$ESKI_ENABLE\` bekleniyor)"
log '```'
DA2=$(ornekle "A2 firmware" "$PENCERE" | tee /dev/stderr | tail -1)
log '```'
ORT_A2=$(cat "${DA2}.ort" 2>/dev/null || echo 0)

# --- karar ------------------------------------------------------------------
log ""
log "### KARAR"
log '```'
awk -v a="$ORT_A" -v b="$ORT_B" -v a2="$ORT_A2" 'BEGIN{
    aref=(a+a2)/2; fark=b-aref;
    printf "A  = %.1f RPM\nB  = %.1f RPM\nA2 = %.1f RPM\nA_ref = (A+A2)/2 = %.1f\nfark = B - A_ref = %+.1f RPM\nesik = 8 RPM (acpi_fan sigma=6,7)\n\n", a,b,a2,aref,fark;
    if (fark > 8)       print "SONUC: Uygulandi — ozel egri GERCEKTEN etki ediyor.";
    else if (fark < -8) print "SONUC: TERS ETKI — beklenmedik, incelenmeli.";
    else                print "SONUC: YazildiEtkiYok — pwm1_enable=1 kabul edildi ama fan degismedi.";
}' 2>&1 | logham
log '```'
log ""
log "Not: tek A/B/A turu. Strateji ≥3 tekrarın medyanını istiyor (§Faz 4 bitiş kriteri 3);"
log "bu ölçüm Faz -1 için **yön tayini**, Faz 4'ün kabul testi değil."
log ""
log "**Son durum:** \`pwm1_enable=$(cat "$H/pwm1_enable")\` · asusd: $(systemctl is-active asusd)"
rm -f "$DA" "$DB" "$DA2" "${DA}.ort" "${DB}.ort" "${DA2}.ort" 2>/dev/null || true
