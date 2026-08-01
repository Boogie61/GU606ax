#!/bin/bash
# p4b-curve-write.sh <mode:aggressive|factory>   — run with sudo
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
ceil255() { python3 -c "import math,sys; print(math.ceil(255*int(sys.argv[1])/100))" "$1"; }

if [ "$1" = aggressive ]; then
  # the temperature points are not changed; only the duty is raised
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 30 45 55 65 75 85 95 100)      # percent
else
  TEMPS=(0 57 61 65 69 73 78 83)
  PCTS=( 11 18 22 34 44 51 63 71)       # ~factory (28,45,56,86,112,130,160,181 raw)
fi
for i in 0 1 2 3 4 5 6 7; do
  n=$((i+1))
  echo "${TEMPS[$i]}" > "$H/pwm1_auto_point${n}_temp"
  echo "$(ceil255 ${PCTS[$i]})" > "$H/pwm1_auto_point${n}_pwm"
done
echo 1 > "$H/pwm1_enable"      # WRITES the curve to the firmware (kernel: enabled=true -> fan_curve_write)
# READ-BACK WARNING: the read below comes from the DRIVER CACHE, it does not show the firmware!
for i in 1 2 3 4 5 6 7 8; do
  printf '%s/%s ' "$(cat $H/pwm1_auto_point${i}_temp)" "$(cat $H/pwm1_auto_point${i}_pwm)"
done; echo
