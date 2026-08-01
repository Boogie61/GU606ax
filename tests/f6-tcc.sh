#!/bin/bash
# f6-tcc.sh — measures the EFFECT of the TCC Offset with A/B/A.
#
# The TCC Offset tells how many degrees below Tj_max the CPU starts throttling
# itself. Raising it = the ceiling drops = peak temperature and fan speed drop.
# For quietness it may be a more direct lever than RAPL.
#
# ⚠️ THE FAN WILL BE LOUD — there are three load windows. If you are in a quiet room,
# run this later. Total duration ~5 minutes.
#
# Measured metrics (plateau under load):
#   - package temperature → proof that the ceiling really dropped
#   - mean frequency      → proof that throttling really happened
#   - fan RPM             → proof of the quietness gain
#
# Safety: the offset is only RAISED (the cooling direction). At the end of the test the
# old value is written back; on Ctrl-C the trap reverts it too.
set -u
cd "$(dirname "$0")/.."
[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }

# ⚠️ The base is given EXPLICITLY, it is NOT read from the current state.
# In the first version the base was read from `cur_state`; the user had written 15
# right before the test, so A and B became the same value and the test compared 15
# against 15.
# (Not wasted: that null experiment gave the noise floor under load —
#  ±2 °C, ±164 rpm, ±118 MHz. The thresholds below were derived from it.)
BASE=${BASE:-3}           # kernel default
HIGH=${HIGH:-15}          # the offset under test
WINDOW=${WINDOW:-70}      # duration of each phase (s)
CEILING_C=95

TCC=$(for d in /sys/class/thermal/cooling_device*; do
        grep -qi TCC "$d/type" 2>/dev/null && echo "$d"; done | head -1)
[ -n "$TCC" ] || { echo "no TCC Offset node" >&2; exit 1; }
C=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat "$d/name" 2>/dev/null)" = coretemp ] && echo "$d"; done)
F=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat "$d/name" 2>/dev/null)" = acpi_fan ] && echo "$d"; done)

OLD=$(cat "$TCC/cur_state")   # the test returns here at the end
if [ "$BASE" = "$HIGH" ]; then
    echo "BASE ($BASE) and HIGH ($HIGH) are the same — this test measures nothing." >&2
    echo "Example: sudo BASE=3 HIGH=20 $0" >&2
    exit 2
fi
restore() { echo "$OLD" > "$TCC/cur_state" 2>/dev/null; pkill -f gu-load 2>/dev/null; }
trap 'echo; echo "!! interrupted, reverting"; restore; exit 130' INT TERM

[ -x tests/gu-load ] || { echo "first: gcc -O2 -mavx2 -mfma -pthread -o tests/gu-load tests/gu-load.c"; exit 1; }

measure() {  # $1=label $2=offset
    echo "$2" > "$TCC/cur_state"
    printf '%-14s offset=%-3s ' "$1" "$(cat "$TCC/cur_state")"
    tests/gu-load "$(nproc)" $((WINDOW + 15)) >/dev/null 2>&1 &
    local load=$!
    sleep 25                                  # warm-up — until the plateau settles
    local n=0 st=0 sf=0 shz=0
    local end=$(( $(date +%s) + WINDOW - 25 ))
    while [ "$(date +%s)" -lt "$end" ]; do
        local t=$(( $(cat "$C/temp1_input") / 1000 ))
        [ "$t" -gt "$CEILING_C" ] && { kill $load 2>/dev/null; restore; echo "ABORT ${t}C"; exit 2; }
        st=$((st + t)); sf=$((sf + $(cat "$F/fan1_input")))
        local hz=0 k=0
        for p in /sys/devices/system/cpu/cpufreq/policy*/scaling_cur_freq; do
            hz=$((hz + $(cat "$p"))); k=$((k + 1))
        done
        shz=$((shz + hz / k)); n=$((n + 1)); sleep 2
    done
    kill $load 2>/dev/null; wait $load 2>/dev/null
    printf 'temp=%d°C  fan=%d rpm  mean.freq=%d MHz\n' \
        $((st / n)) $((sf / n)) $((shz / n / 1000))
    echo "$((st / n)) $((sf / n)) $((shz / n / 1000))" > /tmp/f6-$1
    sleep 20   # cool-down between phases
}

echo "TCC Offset A/B/A · each phase ${WINDOW} s"
echo "base=$BASE  test=$HIGH  (returns to $OLD at the end of the test)"
echo
measure A1 "$BASE"
measure B  "$HIGH"
measure A2 "$BASE"
restore

echo
read -r ta fa ha < /tmp/f6-A1
read -r tb fb hb < /tmp/f6-B
read -r tc fc hc < /tmp/f6-A2
awk -v ta=$ta -v tb=$tb -v tc=$tc -v fa=$fa -v fb=$fb -v fc=$fc \
    -v ha=$ha -v hb=$hb -v hc=$hc -v y=$HIGH -v e=$OLD 'BEGIN{
  tr=(ta+tc)/2; fr=(fa+fc)/2; hr=(ha+hc)/2;
  printf "A_ref (offset=%s):  %.0f °C  %.0f rpm  %.0f MHz\n", e, tr, fr, hr;
  printf "B     (offset=%s):  %d °C  %d rpm  %d MHz\n", y, tb, fb, hb;
  printf "delta            : %+.0f °C  %+.0f rpm  %+.0f MHz\n\n", tb-tr, fb-fr, hb-hr;
  # Thresholds from the MEASURED noise floor: under load with the same setting a spread
  # of ±2 °C, ±164 rpm, ±118 MHz was seen. Threshold = ~1,5 times the floor.
  if (tr-tb >= 3)   printf "OUTCOME: Applied — the ceiling really dropped (%.0f °C cooler)\n", tr-tb;
  else              printf "OUTCOME: WrittenNoEffect — temperature delta %.0f °C, below the noise floor (3 °C)\n", tr-tb;
  if (fr-fb >= 250) printf "  and the fan is %.0f rpm quieter (threshold 250)\n", fr-fb;
  if (hr-hb >= 200) printf "  the cost: mean frequency dropped %.0f MHz (threshold 200)\n", hr-hb;
}'
rm -f /tmp/f6-A1 /tmp/f6-B /tmp/f6-A2
echo
echo "TCC Offset written back: $(cat "$TCC/cur_state")"
