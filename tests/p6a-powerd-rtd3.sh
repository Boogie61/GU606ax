#!/bin/bash
# p6a-powerd-rtd3.sh — effect of nvidia-powerd on RTD3. Requires sudo (stopping the service).
# The card is NOT woken. NO thermal risk. Duration: 2 x 300 s = 10 min.
D=$(for d in /sys/bus/pci/devices/*; do
      [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] &&
      case "$(cat $d/class)" in 0x0300*) echo "$d";; esac; done)
measure() {  # $1 = label, $2 = seconds
  s0=$(cat $D/power/runtime_suspended_time); a0=$(cat $D/power/runtime_active_time)
  sleep "$2"
  s1=$(cat $D/power/runtime_suspended_time); a1=$(cat $D/power/runtime_active_time)
  printf '%-16s dsuspended=%s ms  dactive=%s ms  (window %s s)\n' "$1" $((s1-s0)) $((a1-a0)) "$2"
}
measure "powerd ON"  300
sudo systemctl stop nvidia-powerd
measure "powerd OFF" 300
sudo systemctl start nvidia-powerd
measure "powerd ON-2" 300
