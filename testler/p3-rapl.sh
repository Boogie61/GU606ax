#!/bin/bash
# p3-rapl.sh — RAPL PL etki testi. sudo ile calistir.
# ADAPTORE GORE AYARLA:
YUKSEK=35000000     # 35 W  (240 W adaptorde 110000000)
DUSUK=15000000      # 15 W  (240 W adaptorde  45000000)

kos() {  # $1=ad  $2=apply  $3=restore
  python3 gu-harness.py \
    --ad "$1" --metrik ort_mhz --esik 130 \
    --faz-sure 90 --isinma 30 --hz 5 --tavan-c 95 \
    --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
    --tekrar 3 --apply-cmd "$2" --restore-cmd "$3"
}

kos p3-S1-msr-pl1 \
  "./rapl-yaz.sh intel-rapl package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 long_term $YUKSEK"

kos p3-S2-mmio-pl1 \
  "./rapl-yaz.sh intel-rapl-mmio package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl-mmio package-0 long_term $YUKSEK"

kos p3-S3-ikisi-pl1 \
  "./rapl-yaz.sh intel-rapl package-0 long_term $DUSUK; ./rapl-yaz.sh intel-rapl-mmio package-0 long_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 long_term $YUKSEK; ./rapl-yaz.sh intel-rapl-mmio package-0 long_term $YUKSEK"

kos p3-S4-msr-pl2 \
  "./rapl-yaz.sh intel-rapl package-0 short_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl package-0 short_term 110000000"

kos p3-S5-mmio-pl2 \
  "./rapl-yaz.sh intel-rapl-mmio package-0 short_term $DUSUK" \
  "./rapl-yaz.sh intel-rapl-mmio package-0 short_term 110000000"
