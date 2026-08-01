#!/bin/bash
# p2-epp.sh — EPP effect. Run with sudo.
# Writes to ALL policies (rule 3: EPP is applied INDEPENDENTLY of the profile).
epp_write() { for p in /sys/devices/system/cpu/cpufreq/policy*; do
              echo "$1" > "$p/energy_performance_preference" 2>/dev/null; done; }
export -f epp_write

python3 gu-harness.py \
  --name p2-epp-power-vs-performance \
  --metric mean_mhz --threshold 130 \
  --phase-duration 45 --warmup 10 --hz 5 --ceiling-c 95 \
  --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
  --repeat 3 \
  --apply-cmd   'bash -c "epp_write power"' \
  --restore-cmd 'bash -c "epp_write performance"'
