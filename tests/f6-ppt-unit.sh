#!/bin/bash
# f6-ppt-unit.sh — resolve the UNIT of the PPT values. Requires root.
#
# PROBLEM: /sys/devices/platform/asus-nb-wmi/ppt_* can be read but the values are
# 5/5/5/5/75 — they cannot be watts (RAPL PL1 says 110 W at the same moment). No write
# can be made before the unit is resolved; writing with the wrong unit could silently
# set a far too low limit.
#
# METHOD: read the same quantity along three independent paths and compare.
#   1. platform node        /sys/devices/platform/asus-nb-wmi/ppt_*
#   2. debugfs raw WMI      DSTS(<device_id>)
#   3. RAPL                 constraint_*_power_limit_uw
#
# DSTS decoding rule (verified on four signals):
#   supported = v & 0x10000 ·  value = v & 0xFFFF
#
# ⚠️ NOTHING IS WRITTEN. No load is generated, the fan stays quiet.
set -u
[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }

D=/sys/kernel/debug/asus-nb-wmi
P=/sys/devices/platform/asus-nb-wmi

dsts() {  # $1=hex id → "raw decoded supported"
    [ -e "$D/dev_id" ] || { echo "- - -"; return; }
    echo "$1" > "$D/dev_id" 2>/dev/null || { echo "- - -"; return; }
    local out raw
    out=$(cat "$D/dsts" 2>/dev/null) || { echo "ENODEV - -"; return; }
    raw=$(echo "$out" | grep -oE '0x[0-9a-fA-F]+' | tail -1)
    [ -z "$raw" ] && { echo "? - -"; return; }
    printf '%s %d %s\n' "$raw" "$(( raw & 0xFFFF ))" \
        "$(( (raw & 0x10000) ? 1 : 0 ))"
}

echo "=== 1. Platform node (asus-nb-wmi) ==="
for a in ppt_pl1_spl ppt_pl2_sppt ppt_fppt nv_dynamic_boost nv_temp_target nv_tgp nv_base_tgp; do
    [ -e "$P/$a" ] && printf '  %-20s %s\n' "$a" "$(cat "$P/$a" 2>&1)"
done

echo
echo "=== 2. debugfs raw WMI (DSTS) ==="
if [ ! -d "$D" ]; then
    echo "  $D does not exist — debugfs may not be mounted"
else
    printf '  %-12s %-20s %-12s %8s %s\n' "dev_id" "name" "raw" "value" "supported"
    while read -r id name; do
        [ -z "$id" ] && continue
        read -r raw value supported <<< "$(dsts "$id")"
        printf '  %-12s %-20s %-12s %8s %s\n' "$id" "$name" "$raw" "$value" \
            "$([ "$supported" = 1 ] && echo yes || echo no)"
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
echo "=== 3. RAPL (the real limits at this same moment) ==="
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
echo "=== INTERPRETATION ==="
echo "  The match to look for: is the 5 on the platform node the same as the DSTS value?"
echo "  - If the same  → the platform node mirrors DSTS verbatim, the unit is still unknown"
echo "  - If different → the driver applies a conversion, the conversion ratio gives the unit"
echo "  - If DSTS gives a number around 110 → the unit is WATT and the platform node is an index"
echo
echo "  RAPL reading: PL1=110 W is the OPERATING limit (an ASUS setting; the Intel spec says 80 W max turbo)."
echo "  peak_power=239 W is NOT a target, it is the protection ceiling (PL4) — a short-term current limit."
echo "  So the only meaningful lever to play with in RAPL is LOWERING PL1 (quietness)."
echo
echo "  nv_temp_target=75 already looks like °C; the 5s may be an index/step."
echo "  CORES_MAX/MIN give the bounds of CORES_CPU (0x0[E]0[P])."
echo
echo "⚠ Nothing was written."
