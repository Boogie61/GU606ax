#!/bin/bash
# p5-adim0-tcc-iki-yol.sh — sudo ile calistir. Yuk yok, risk yok.
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)
PT=/sys/devices/pci0000:00/0000:00:04.0/tcc_offset_degree_celsius
echo "baslangic: cooling=$(cat $CD/cur_state)  pci=$(cat $PT)  max=$(cat $CD/max_state)"
for v in 5 10 3; do
  echo "$v" > "$CD/cur_state"; sleep 0.3
  echo "  cooling'e $v yazildi -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
for v in 7 3; do
  echo "$v" > "$PT"; sleep 0.3
  echo "  pci'ye $v yazildi     -> cooling=$(cat $CD/cur_state)  pci=$(cat $PT)"
done
