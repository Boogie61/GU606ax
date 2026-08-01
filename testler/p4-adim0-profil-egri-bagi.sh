#!/bin/bash
# p4-adim0-profil-egri-bagi.sh — egrinin profile bagli olup olmadigini ayirir.
# sudo ile calistir. Termal risk YOK.
sudo systemctl stop asusd 2>/dev/null
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
      [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
ESKI=$(cat "$PP/profile")
egri() { for i in 1 2 3 4 5 6 7 8; do
           printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)";
         done; echo; }
for prof in quiet balanced performance; do
  grep -qw "$prof" "$PP/choices" || continue
  echo "$prof" > "$PP/profile" || continue
  sleep 1
  printf '%-12s ttp=%s  cpu-egri: ' "$prof" "$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
  egri
done
echo "$ESKI" > "$PP/profile"
sudo systemctl start asusd 2>/dev/null
