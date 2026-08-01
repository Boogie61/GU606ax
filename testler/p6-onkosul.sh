#!/bin/bash
# p6-onkosul.sh — dGPU protokolu ON KOSULU. sudo GEREKMEZ, kartI UYANDIRMAZ.
DGPU=""
for d in /sys/bus/pci/devices/*; do
  [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] || continue
  case "$(cat $d/class 2>/dev/null)" in 0x0300*) DGPU="$d";; esac
done
[ -n "$DGPU" ] || { echo "dGPU bulunamadi"; exit 2; }
ST=$(cat "$DGPU/power/runtime_status")
echo "dGPU = $(basename $DGPU)  runtime_status = $ST  power_state = $(cat $DGPU/power_state)"
cat /proc/driver/nvidia/gpus/$(basename $DGPU)/power 2>/dev/null
if [ "$ST" = suspended ]; then
  echo
  echo ">>> KART UYKUDA. nvidia-smi / NVML CAGRILMAYACAK."
  echo ">>> Sonuc: YazildiEtkiOlculemedi(OnKosulYok(\"dGPU suspended\"))"
  exit 3
fi
echo ">>> Kart uyanik, NVML sorgusu guvenli."
