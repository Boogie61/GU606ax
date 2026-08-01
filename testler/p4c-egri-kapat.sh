#!/bin/bash
# p4c-egri-kapat.sh — ozel egriyi kapat + FABRIKAYI FIRMWARE'DEN YENIDEN OKU.
# "3" yazmak kernel'de fan_curve_get_factory_default() + enabled=false demektir;
# "2" yazmak surucu cache'ini duzeltmez (03-kernel-suruculer.md 4.2).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
echo 3 > "$H/pwm1_enable"
echo 3 > "$H/pwm2_enable"
