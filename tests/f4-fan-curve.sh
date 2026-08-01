#!/bin/bash
# f4-fan-curve.sh — Phase -1.4: what does `pwm1_enable=1` do on this machine?
#
# WHY: [MEASUREMENT] right now pwm1_enable = pwm2_enable = 2, i.e. the custom fan
# curve is NOT in effect at all. Every curve observation in the docs rested on that
# wrong assumption. The whole foundation of Phase 4 (fan curve + gud) rests on this
# measurement.
#
# DESIGN — so that the thermal risk is ZERO:
#   * The written curve is AGGRESSIVE (higher duty) — it INCREASES cooling, never reduces it.
#   * No load is generated; since the first curve point (temp 0) also applies at idle,
#     the difference must be visible at idle.
#   * If the package temperature exceeds 90 C the test is aborted at once and the curve reverted.
#   * The original 16 values and pwm1_enable are saved up front and written back VERBATIM at the end.
#   * The EC delay was measured at 23,2 s -> each phase is sampled for 90 s.
#
# Lattice: raw = ceil(percent * 255 / 100)   (NOT floor — §5.4.3)
#
# Usage:  sudo ./f4-fan-curve.sh
set -u
cd "$(dirname "$0")"
. ./common.sh
require_root "$@"

WINDOW=${WINDOW:-90}
CEILING_C=90

H=$(find_hwmon asus_custom_fan_curve) || { echo "no asus_custom_fan_curve hwmon" >&2; exit 1; }
F=$(find_hwmon acpi_fan)              || { echo "no acpi_fan hwmon" >&2; exit 1; }
A=$(find_hwmon asus)                  || true
PP=$(find_pp asus-wmi)                || { echo "no asus-wmi platform-profile" >&2; exit 1; }

# --- save the state ---------------------------------------------------------
OLD_ENABLE=$(cat "$H/pwm1_enable")
OLD_PROFILE=$(cat "$PP/profile")
OLD_TEMP=(); OLD_PWM=()
for i in 1 2 3 4 5 6 7 8; do
    OLD_TEMP+=("$(cat "$H/pwm1_auto_point${i}_temp")")
    OLD_PWM+=("$(cat "$H/pwm1_auto_point${i}_pwm")")
done

ASUSD_WAS_ACTIVE=0
systemctl is-active --quiet asusd && ASUSD_WAS_ACTIVE=1

restore() {
    for i in 1 2 3 4 5 6 7 8; do
        echo "${OLD_TEMP[$((i-1))]}" > "$H/pwm1_auto_point${i}_temp" 2>/dev/null || true
        echo "${OLD_PWM[$((i-1))]}"  > "$H/pwm1_auto_point${i}_pwm"  2>/dev/null || true
    done
    echo "$OLD_ENABLE" > "$H/pwm1_enable" 2>/dev/null || true
    [ "$ASUSD_WAS_ACTIVE" = 1 ] && systemctl start asusd 2>/dev/null
    return 0
}
trap 'echo; echo "!! interrupted — reverting"; restore; exit 130' INT TERM

# --- sampler ----------------------------------------------------------------
sample() {  # $1=label  $2=seconds
    local label="$1" duration="$2" end=$(( $(date +%s) + $2 )) file
    file=$(mktemp)
    while [ "$(date +%s)" -lt "$end" ]; do
        local t; t=$(pkg_temp_c)
        if [ -n "$t" ] && [ "$t" -gt "$CEILING_C" ]; then
            echo "ABORT: package temperature ${t}C > ${CEILING_C}C" >&2
            rm -f "$file"; restore; exit 2
        fi
        printf '%s %s %s\n' "$(cat "$F/fan1_input")" "${A:+$(cat "$A/fan1_input" 2>/dev/null)}" "$t" >> "$file"
        sleep 2
    done
    awk -v e="$label" '{n++; s+=$1; if(min==""||$1<min)min=$1; if($1>max)max=$1; ts+=$3}
        END{printf "%-22s n=%-3d acpi_fan1: mean=%.1f min=%d max=%d   pkg_mean=%.1fC\n",
                   e, n, s/n, min, max, ts/n}' "$file"
    awk '{s+=$1; n++} END{printf "%.2f", s/n}' "$file"  > "${file}.mean"
    echo "$file"
}

heading "Phase -1.4 · \`pwm1_enable=1\` and the custom fan curve"
preconditions

log "The profile was pinned to **\`$OLD_PROFILE\`** for the whole test (the curve is profile-bound — §5.4.2)."
log "asusd was stopped for the duration of the test (so it does not overwrite)."
log ""
log "**Saved original state:** \`pwm1_enable=$OLD_ENABLE\`"
log '```'
{ printf 'temp: '; printf '%s ' "${OLD_TEMP[@]}"; echo
  printf 'pwm : '; printf '%s ' "${OLD_PWM[@]}";  echo; } | log_raw
log '```'
log ""

systemctl stop asusd 2>/dev/null
sleep 1

# --- A: firmware curve (current state) --------------------------------------
log "### A — firmware curve (\`pwm1_enable=$OLD_ENABLE\`), ${WINDOW} s"
log '```'
DA=$(sample "A firmware" "$WINDOW" | tee /dev/stderr | tail -1)
log '```'
MEAN_A=$(cat "${DA}.mean" 2>/dev/null || echo 0)

# --- B: aggressive custom curve ---------------------------------------------
# percent -> raw, ceil lattice
PERCENT=(30 50 60 70 80 90 95 100)
RAW=()
for p in "${PERCENT[@]}"; do RAW+=("$(( (p * 255 + 99) / 100 ))"); done

log ""
log "### B — aggressive custom curve, \`pwm1_enable=1\`, ${WINDOW} s"
log ""
log "The temperature points were **left unchanged** (identical to the original); only the duty was raised."
log "Lattice: \`raw = ceil(percent × 255 / 100)\` → percents \`${PERCENT[*]}\` = raw \`${RAW[*]}\`"
log ""

for i in 1 2 3 4 5 6 7 8; do
    echo "${OLD_TEMP[$((i-1))]}" > "$H/pwm1_auto_point${i}_temp"
    echo "${RAW[$((i-1))]}"      > "$H/pwm1_auto_point${i}_pwm"
done
# enable LAST — the §Phase 4 protocol
if ! echo 1 > "$H/pwm1_enable" 2>/dev/null; then
    log "⚠️ \`pwm1_enable=1\` was **REJECTED** (errno $?) — the custom curve cannot be turned on on this machine."
    restore
    exit 1
fi
sleep 1
log "Read-back: \`pwm1_enable=$(cat "$H/pwm1_enable")\`  (1 expected)"
log '```'
{ printf 'temp: '; for i in 1 2 3 4 5 6 7 8; do printf '%s ' "$(cat "$H/pwm1_auto_point${i}_temp")"; done; echo
  printf 'pwm : '; for i in 1 2 3 4 5 6 7 8; do printf '%s ' "$(cat "$H/pwm1_auto_point${i}_pwm")";  done; echo; } | log_raw
log '```'
log ""
log '```'
DB=$(sample "B aggressive" "$WINDOW" | tee /dev/stderr | tail -1)
log '```'
MEAN_B=$(cat "${DB}.mean" 2>/dev/null || echo 0)

# --- A2: back to the original, drift cancellation ---------------------------
log ""
log "### A2 — original curve restored, ${WINDOW} s (A/B/A drift cancellation)"
restore
sleep 1
log "Read-back: \`pwm1_enable=$(cat "$H/pwm1_enable")\`  (\`$OLD_ENABLE\` expected)"
log '```'
DA2=$(sample "A2 firmware" "$WINDOW" | tee /dev/stderr | tail -1)
log '```'
MEAN_A2=$(cat "${DA2}.mean" 2>/dev/null || echo 0)

# --- decision ---------------------------------------------------------------
log ""
log "### DECISION"
log '```'
awk -v a="$MEAN_A" -v b="$MEAN_B" -v a2="$MEAN_A2" 'BEGIN{
    aref=(a+a2)/2; delta=b-aref;
    printf "A  = %.1f RPM\nB  = %.1f RPM\nA2 = %.1f RPM\nA_ref = (A+A2)/2 = %.1f\ndelta = B - A_ref = %+.1f RPM\nthreshold = 8 RPM (acpi_fan sigma=6,7)\n\n", a,b,a2,aref,delta;
    if (delta > 8)       print "OUTCOME: Applied — the custom curve REALLY takes effect.";
    else if (delta < -8) print "OUTCOME: INVERSE EFFECT — unexpected, must be investigated.";
    else                 print "OUTCOME: WrittenNoEffect — pwm1_enable=1 was accepted but the fan did not change.";
}' 2>&1 | log_raw
log '```'
log ""
log "Note: a single A/B/A round. The strategy wants the median of ≥3 repetitions (§Phase 4 exit criterion 3);"
log "this measurement is a **direction finder** for Phase -1, not the acceptance test of Phase 4."
log ""
log "**Final state:** \`pwm1_enable=$(cat "$H/pwm1_enable")\` · asusd: $(systemctl is-active asusd)"
rm -f "$DA" "$DB" "$DA2" "${DA}.mean" "${DB}.mean" "${DA2}.mean" 2>/dev/null || true
