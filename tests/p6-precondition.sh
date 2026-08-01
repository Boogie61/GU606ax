#!/bin/bash
# p6-precondition.sh — PRECONDITION of the dGPU protocol. sudo NOT required, does NOT wake the card.
DGPU=""
for d in /sys/bus/pci/devices/*; do
  [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] || continue
  case "$(cat $d/class 2>/dev/null)" in 0x0300*) DGPU="$d";; esac
done
[ -n "$DGPU" ] || { echo "dGPU not found"; exit 2; }
ST=$(cat "$DGPU/power/runtime_status")
echo "dGPU = $(basename $DGPU)  runtime_status = $ST  power_state = $(cat $DGPU/power_state)"
cat /proc/driver/nvidia/gpus/$(basename $DGPU)/power 2>/dev/null
if [ "$ST" = suspended ]; then
  echo
  echo ">>> THE CARD IS ASLEEP. nvidia-smi / NVML WILL NOT BE CALLED."
  echo ">>> Outcome: WrittenEffectUnmeasurable(PreconditionUnmet(\"dGPU suspended\"))"
  exit 3
fi
echo ">>> Card is awake, NVML query is safe."
