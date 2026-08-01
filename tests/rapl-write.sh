#!/bin/bash
# rapl-write.sh <control-type> <zone-name> <constraint-name> <uW>
# Example: rapl-write.sh intel-rapl package-0 long_term 15000000
# THE INDEX IS NEVER HARDCODED: both the zone and the constraint are resolved BY NAME.
set -u
CT=$1; ZN=$2; CN=$3; VAL=$4
ZONE=""
for d in /sys/class/powercap/${CT}:*; do
  [ -f "$d/name" ] || continue
  [ "$(cat $d/name)" = "$ZN" ] && ZONE="$d" && break
done
[ -n "$ZONE" ] || { echo "zone not found: $CT/$ZN" >&2; exit 2; }
IDX=""
for i in 0 1 2 3 4 5 6 7; do
  [ -f "$ZONE/constraint_${i}_name" ] || continue
  [ "$(cat $ZONE/constraint_${i}_name)" = "$CN" ] && IDX=$i && break
done
[ -n "$IDX" ] || { echo "constraint not found: $CN" >&2; exit 2; }
F="$ZONE/constraint_${IDX}_power_limit_uw"
BEFORE=$(cat "$F")
if ! echo "$VAL" > "$F" 2>/tmp/rapl.err; then
  echo "Rejected $CT/$ZN/$CN: $(cat /tmp/rapl.err)"; exit 1
fi
sleep 0.25; G1=$(cat "$F")
sleep 1.75; G2=$(cat "$F")
echo "$CT/$ZN/$CN: before=$BEFORE written=$VAL readback250ms=$G1 readback2s=$G2"
[ "$G1" != "$VAL" ] && echo "  !! READ-BACK DID NOT STICK (DPTF step is 0.5 W — snap to the lattice)"
[ "$G2" != "$G1" ]  && echo "  !! Reverted: changed within 2 s"
exit 0
