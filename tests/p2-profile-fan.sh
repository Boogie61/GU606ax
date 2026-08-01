#!/bin/bash
# p2-profile-fan.sh — FAN effect of a profile change. Run with sudo.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
python3 gu-harness.py \
  --name p1-profile-quiet-vs-performance \
  --metric acpi_fan1 --threshold 8 \
  --phase-duration 90 --warmup 45 --hz 5 --ceiling-c 90 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   "echo quiet       > $PP/profile" \
  --restore-cmd "echo performance > $PP/profile"
