#!/bin/bash
# p2-profil-fan.sh — profil degisiminin FAN etkisi. sudo ile calistir.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
python3 gu-harness.py \
  --ad p1-profil-quiet-vs-performance \
  --metrik acpi_fan1 --esik 8 \
  --faz-sure 90 --isinma 45 --hz 5 --tavan-c 90 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   "echo quiet       > $PP/profile" \
  --restore-cmd "echo performance > $PP/profile"
