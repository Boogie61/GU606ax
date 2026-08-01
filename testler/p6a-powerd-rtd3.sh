#!/bin/bash
# p6a-powerd-rtd3.sh — nvidia-powerd'nin RTD3'e etkisi. sudo gerekir (servis durdurma).
# Kart UYANDIRILMAZ. Termal risk YOK. Sure: 2 x 300 s = 10 dk.
D=$(for d in /sys/bus/pci/devices/*; do
      [ "$(cat $d/vendor 2>/dev/null)" = 0x10de ] &&
      case "$(cat $d/class)" in 0x0300*) echo "$d";; esac; done)
olc() {  # $1 = etiket, $2 = saniye
  s0=$(cat $D/power/runtime_suspended_time); a0=$(cat $D/power/runtime_active_time)
  sleep "$2"
  s1=$(cat $D/power/runtime_suspended_time); a1=$(cat $D/power/runtime_active_time)
  printf '%-16s dsuspended=%s ms  dactive=%s ms  (pencere %s s)\n' "$1" $((s1-s0)) $((a1-a0)) "$2"
}
olc "powerd ACIK"  300
sudo systemctl stop nvidia-powerd
olc "powerd KAPALI" 300
sudo systemctl start nvidia-powerd
olc "powerd ACIK-2" 300
