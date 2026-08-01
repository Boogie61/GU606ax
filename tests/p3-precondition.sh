#!/bin/bash
# p3-precondition.sh — preconditions of the RAPL protocol. sudo NOT required.
echo "--- adapter"
for p in /sys/class/power_supply/ucsi-source-psy-*; do
  [ "$(cat $p/online 2>/dev/null)" = 1 ] || continue
  v=$(cat $p/voltage_now); i=$(cat $p/current_max)
  echo "  $(basename $p): $((v/1000000)) V x $((i/1000000)) A = $((v/1000000*i/1000000)) W"
done
echo "  ACAD online = $(cat /sys/class/power_supply/ACAD/online)"
echo "--- BIOS lock (should be empty)"
journalctl -k -b | grep -i "locked by BIOS" || echo "  NO lock  ✔"
echo "--- is there an MMIO zone"
for d in /sys/class/powercap/intel-rapl-mmio:*; do
  [ -f "$d/name" ] && echo "  $d name=$(cat $d/name) enabled=$(cat $d/enabled 2>/dev/null)"
done
echo "--- DPTF allowed range"
P=/sys/devices/pci0000:00/0000:00:04.0/power_limits
for f in $P/*; do echo "  $(basename $f) = $(cat $f)"; done
echo "--- perf PMU access"
echo "  perf_event_paranoid = $(cat /proc/sys/kernel/perf_event_paranoid)"
./rapl-perf 1 | sed 's/^/  /'
echo "--- background"
echo "  loadavg = $(cut -d' ' -f1-3 /proc/loadavg)"
