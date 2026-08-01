#!/bin/bash
# p4c-curve-off.sh — disable the custom curve + RE-READ THE FACTORY ONE FROM FIRMWARE.
# Writing "3" means fan_curve_get_factory_default() + enabled=false in the kernel;
# writing "2" does not fix the driver cache (03-kernel-drivers.md 4.2).
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
echo 3 > "$H/pwm1_enable"
echo 3 > "$H/pwm2_enable"
