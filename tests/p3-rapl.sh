#!/bin/bash
# p3-rapl.sh — RAPL PL effect test. Run with sudo.
# TUNE FOR YOUR ADAPTER:
HIGH=35000000     # 35 W  (110000000 on the 240 W adapter)
LOW=15000000      # 15 W  ( 45000000 on the 240 W adapter)

run() {  # $1=name  $2=apply  $3=restore
  python3 gu-harness.py \
    --name "$1" --metric mean_mhz --threshold 130 \
    --phase-duration 90 --warmup 30 --hz 5 --ceiling-c 95 \
    --load ./gu-load --load-threads 16 --load-phases A1,B,A2 \
    --repeat 3 --apply-cmd "$2" --restore-cmd "$3"
}

run p3-S1-msr-pl1 \
  "./rapl-write.sh intel-rapl package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 long_term $HIGH"

run p3-S2-mmio-pl1 \
  "./rapl-write.sh intel-rapl-mmio package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl-mmio package-0 long_term $HIGH"

run p3-S3-both-pl1 \
  "./rapl-write.sh intel-rapl package-0 long_term $LOW; ./rapl-write.sh intel-rapl-mmio package-0 long_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 long_term $HIGH; ./rapl-write.sh intel-rapl-mmio package-0 long_term $HIGH"

run p3-S4-msr-pl2 \
  "./rapl-write.sh intel-rapl package-0 short_term $LOW" \
  "./rapl-write.sh intel-rapl package-0 short_term 110000000"

run p3-S5-mmio-pl2 \
  "./rapl-write.sh intel-rapl-mmio package-0 short_term $LOW" \
  "./rapl-write.sh intel-rapl-mmio package-0 short_term 110000000"
