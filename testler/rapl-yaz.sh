#!/bin/bash
# rapl-yaz.sh <control-type> <zone-name> <constraint-name> <uW>
# Ornek: rapl-yaz.sh intel-rapl package-0 long_term 15000000
# INDEKS SABITLENMEZ: hem zone hem constraint ADIYLA cozulur.
set -u
CT=$1; ZN=$2; CN=$3; VAL=$4
ZONE=""
for d in /sys/class/powercap/${CT}:*; do
  [ -f "$d/name" ] || continue
  [ "$(cat $d/name)" = "$ZN" ] && ZONE="$d" && break
done
[ -n "$ZONE" ] || { echo "zone bulunamadi: $CT/$ZN" >&2; exit 2; }
IDX=""
for i in 0 1 2 3 4 5 6 7; do
  [ -f "$ZONE/constraint_${i}_name" ] || continue
  [ "$(cat $ZONE/constraint_${i}_name)" = "$CN" ] && IDX=$i && break
done
[ -n "$IDX" ] || { echo "constraint bulunamadi: $CN" >&2; exit 2; }
F="$ZONE/constraint_${IDX}_power_limit_uw"
ONCE=$(cat "$F")
if ! echo "$VAL" > "$F" 2>/tmp/rapl.err; then
  echo "Reddedildi $CT/$ZN/$CN: $(cat /tmp/rapl.err)"; exit 1
fi
sleep 0.25; G1=$(cat "$F")
sleep 1.75; G2=$(cat "$F")
echo "$CT/$ZN/$CN: once=$ONCE yazilan=$VAL geri250ms=$G1 geri2s=$G2"
[ "$G1" != "$VAL" ] && echo "  !! GERI OKUMA TUTMADI (DPTF adimi 0,5 W — kafese oturt)"
[ "$G2" != "$G1" ]  && echo "  !! GeriAlindi: 2 s icinde degisti"
exit 0
