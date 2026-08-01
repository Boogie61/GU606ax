#!/bin/bash
# gu-cleanup.sh — run after every test. With sudo.
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
H=$(for d in /sys/class/hwmon/hwmon*; do
      [ "$(cat $d/name 2>/dev/null)" = asus_custom_fan_curve ] && echo "$d"; done)
CD=$(for d in /sys/class/thermal/cooling_device*; do
       [ "$(cat $d/type 2>/dev/null)" = "TCC Offset" ] && echo "$d"; done)

echo 3 > "$CD/cur_state"                                   # restore the TCC offset
echo 3 > "$H/pwm1_enable"; echo 3 > "$H/pwm2_enable"       # RE-READ the factory curve + disable
./rapl-write.sh intel-rapl      package-0 long_term  110000000
./rapl-write.sh intel-rapl      package-0 short_term 110000000
./rapl-write.sh intel-rapl-mmio package-0 long_term  110000000
./rapl-write.sh intel-rapl-mmio package-0 short_term 110000000
for p in /sys/devices/system/cpu/cpufreq/policy*; do
  echo performance > "$p/energy_performance_preference"
done
echo performance > "$PP/profile"
sysctl -w kernel.perf_event_paranoid=2
systemctl start asusd power-profiles-daemon nvidia-powerd 2>/dev/null
echo "--- final state"
echo "profile=$(cat $PP/profile) ttp=$(cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy)"
echo "tcc=$(cat $CD/cur_state) pwm1_en=$(cat $H/pwm1_enable)"
echo "pl1=$(cat /sys/class/powercap/intel-rapl:0/constraint_0_power_limit_uw)"
