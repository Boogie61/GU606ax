#!/bin/bash
# p1-instant.sh — INSTANT effect confirmation of the profile write. Run with sudo.
set -u
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
TTP=/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy
# mapping measured in 04-sysfs-haritasi.md: quiet=2 balanced=0 performance=1
declare -A EXPECTED=( [quiet]=2 [balanced]=0 [performance]=1 )

OLD=$(cat "$PP/profile"); OLD_TTP=$(cat "$TTP")
echo "start: profile=$OLD ttp=$OLD_TTP  node=$PP"
for prof in quiet balanced performance; do
  if ! grep -qw "$prof" "$PP/choices"; then echo "$prof: NOT in choices, skipped"; continue; fi
  if ! echo "$prof" > "$PP/profile" 2>/tmp/p1.err; then
    echo "$prof: Rejected errno=$(cat /tmp/p1.err)"; continue
  fi
  sleep 0.25;  T1=$(cat "$TTP"); P1=$(cat "$PP/profile")
  sleep 1.75;  T2=$(cat "$TTP"); P2=$(cat "$PP/profile")
  if [ "$P1" != "$prof" ]; then echo "$prof: read-back DID NOT STICK ($P1)"; continue; fi
  if [ "$T1" = "${EXPECTED[$prof]}" ] && [ "$T2" = "${EXPECTED[$prof]}" ]; then
    echo "$prof: Applied   ttp=$T1 (+250ms) / $T2 (+2s)"
  elif [ "$T1" = "${EXPECTED[$prof]}" ] && [ "$T2" != "$T1" ]; then
    echo "$prof: Reverted  ttp $T1 at 250ms, $T2 at 2s  <- SOMETHING ELSE OVERWROTE IT"
  else
    echo "$prof: WrittenNoEffect  ttp=$T1/$T2 expected=${EXPECTED[$prof]}"
  fi
done
echo "$OLD" > "$PP/profile"; echo "restored: $(cat "$PP/profile") ttp=$(cat "$TTP")"
