#!/bin/bash
# f6-ppt-birim.sh — PPT değerlerinin BİRİMİNİ çöz. root gerekir.
#
# SORUN: /sys/devices/platform/asus-nb-wmi/ppt_* okunuyor ama değerler
# 5/5/5/5/75 — watt olamaz (RAPL PL1 aynı anda 110 W diyor). Birim çözülmeden
# yazma yapılamaz; yanlış birimle yazmak sessizce çok düşük bir limit koyabilir.
#
# YÖNTEM: aynı büyüklüğü üç bağımsız yoldan oku ve karşılaştır.
#   1. platform düğümü      /sys/devices/platform/asus-nb-wmi/ppt_*
#   2. debugfs ham WMI      DSTS(<device_id>)
#   3. RAPL                 constraint_*_power_limit_uw
#
# DSTS çözüm kuralı (dört sinyalde doğrulandı):
#   desteklenen = v & 0x10000 ·  değer = v & 0xFFFF
#
# ⚠️ HİÇBİR ŞEY YAZILMAZ. Yük üretilmez, fan sessiz kalır.
set -u
[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }

D=/sys/kernel/debug/asus-nb-wmi
P=/sys/devices/platform/asus-nb-wmi

dsts() {  # $1=hex id → "ham çözülen destek"
    [ -e "$D/dev_id" ] || { echo "- - -"; return; }
    echo "$1" > "$D/dev_id" 2>/dev/null || { echo "- - -"; return; }
    local out ham
    out=$(cat "$D/dsts" 2>/dev/null) || { echo "ENODEV - -"; return; }
    ham=$(echo "$out" | grep -oE '0x[0-9a-fA-F]+' | tail -1)
    [ -z "$ham" ] && { echo "? - -"; return; }
    printf '%s %d %s\n' "$ham" "$(( ham & 0xFFFF ))" \
        "$(( (ham & 0x10000) ? 1 : 0 ))"
}

echo "=== 1. Platform düğümü (asus-nb-wmi) ==="
for a in ppt_pl1_spl ppt_pl2_sppt ppt_fppt nv_dynamic_boost nv_temp_target nv_tgp nv_base_tgp; do
    [ -e "$P/$a" ] && printf '  %-20s %s\n' "$a" "$(cat "$P/$a" 2>&1)"
done

echo
echo "=== 2. debugfs ham WMI (DSTS) ==="
if [ ! -d "$D" ]; then
    echo "  $D yok — debugfs mount edilmemiş olabilir"
else
    printf '  %-12s %-20s %-12s %8s %s\n' "dev_id" "ad" "ham" "değer" "destek"
    while read -r id ad; do
        [ -z "$id" ] && continue
        read -r ham deger destek <<< "$(dsts "$id")"
        printf '  %-12s %-20s %-12s %8s %s\n' "$id" "$ad" "$ham" "$deger" \
            "$([ "$destek" = 1 ] && echo evet || echo hayır)"
    done <<'IDS'
0x001200A0 PPT_APUA0
0x001200A1 PPT_EDCA1
0x001200A2 PPT_TDCA2
0x001200A3 PPT_APUA3
0x001200B0 PPT_CPUB0
0x001200B1 PPT_CPUB1
0x001200C0 PPT_GPUC0
0x001200C1 PPT_APUC1
0x001200C2 PPT_GPUC2
0x00120098 GPU_POWER_nv_tgp
0x00120094 Temp_CPU
0x001200D2 CORES_CPU
0x001200D3 CORES_MAX
0x001200D4 CORES_MIN
IDS
fi

echo
echo "=== 3. RAPL (aynı anki gerçek limitler) ==="
for c in /sys/class/powercap/intel-rapl:*/ /sys/class/powercap/intel-rapl-mmio:*/; do
    [ -e "$c/name" ] || continue
    n=$(cat "$c/name")
    [ "$n" = package-0 ] || continue
    for i in 0 1 2; do
        [ -e "$c/constraint_${i}_name" ] || continue
        printf '  %-16s %-12s %6.1f W\n' "$(basename "$(dirname "$c/x")")" \
            "$(cat "$c/constraint_${i}_name")" \
            "$(awk -v v="$(cat "$c/constraint_${i}_power_limit_uw")" 'BEGIN{print v/1e6}')"
    done
done

echo
echo "=== YORUM ==="
echo "  Aranan eşleşme: platform düğümündeki 5 ile DSTS değeri aynı mı?"
echo "  - Aynıysa  → platform düğümü DSTS'i birebir yansıtıyor, birim hâlâ bilinmiyor"
echo "  - Farklıysa→ sürücü bir dönüşüm yapıyor, dönüşüm oranı birimi verir"
echo "  - DSTS 110 civarı bir sayı veriyorsa → birim WATT ve platform düğümü indeks"
echo
echo "  RAPL okuması: PL1=110 W ÇALIŞMA limiti (ASUS ayarı; Intel spec'i 80 W max turbo)."
echo "  peak_power=239 W bir hedef DEĞİL, koruma tavanı (PL4) — kısa süreli akım sınırı."
echo "  Dolayısıyla RAPL'de oynanacak tek anlamlı kol PL1'i DÜŞÜRMEK (sessizlik)."
echo
echo "  nv_temp_target=75 zaten °C gibi duruyor; 5'ler indeks/kademe olabilir."
echo "  CORES_MAX/MIN, CORES_CPU'nun (0x0[E]0[P]) sınırlarını verir."
echo
echo "⚠ Hiçbir şey yazılmadı."
