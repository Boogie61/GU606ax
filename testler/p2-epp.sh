#!/bin/bash
# p2-epp.sh — EPP etkisi. sudo ile calistir.
# TUM policy'lere yazar (kural 3: EPP profilden BAGIMSIZ uygulanir).
epp_yaz() { for p in /sys/devices/system/cpu/cpufreq/policy*; do
              echo "$1" > "$p/energy_performance_preference" 2>/dev/null; done; }
export -f epp_yaz

python3 gu-harness.py \
  --ad p2-epp-power-vs-performance \
  --metrik ort_mhz --esik 130 \
  --faz-sure 45 --isinma 10 --hz 5 --tavan-c 95 \
  --yuk ./gu-load --yuk-thread 16 --yuk-fazlar A1,B,A2 \
  --tekrar 3 \
  --apply-cmd   'bash -c "epp_yaz power"' \
  --restore-cmd 'bash -c "epp_yaz performance"'
