#!/bin/bash
# p1-anlik.sh — profil yaziminin ANLIK etki teyidi. sudo ile calistir.
set -u
PP=$(for p in /sys/class/platform-profile/platform-profile-*; do
       [ "$(cat "$p/name")" = asus-wmi ] && echo "$p"; done)
TTP=/sys/devices/platform/asus-nb-wmi/throttle_thermal_policy
# 04-sysfs-haritasi.md'de olculmus esleme: quiet=2 balanced=0 performance=1
declare -A BEKLENEN=( [quiet]=2 [balanced]=0 [performance]=1 )

ESKI=$(cat "$PP/profile"); ESKI_TTP=$(cat "$TTP")
echo "baslangic: profil=$ESKI ttp=$ESKI_TTP  dugum=$PP"
for prof in quiet balanced performance; do
  if ! grep -qw "$prof" "$PP/choices"; then echo "$prof: choices'ta YOK, atlandi"; continue; fi
  if ! echo "$prof" > "$PP/profile" 2>/tmp/p1.err; then
    echo "$prof: Reddedildi errno=$(cat /tmp/p1.err)"; continue
  fi
  sleep 0.25;  T1=$(cat "$TTP"); P1=$(cat "$PP/profile")
  sleep 1.75;  T2=$(cat "$TTP"); P2=$(cat "$PP/profile")
  if [ "$P1" != "$prof" ]; then echo "$prof: geri okuma TUTMADI ($P1)"; continue; fi
  if [ "$T1" = "${BEKLENEN[$prof]}" ] && [ "$T2" = "${BEKLENEN[$prof]}" ]; then
    echo "$prof: Uygulandi   ttp=$T1 (+250ms) / $T2 (+2s)"
  elif [ "$T1" = "${BEKLENEN[$prof]}" ] && [ "$T2" != "$T1" ]; then
    echo "$prof: GeriAlindi  ttp 250ms'te $T1, 2s'te $T2  <- BASKASI EZDI"
  else
    echo "$prof: YazildiEtkiYok  ttp=$T1/$T2 beklenen=${BEKLENEN[$prof]}"
  fi
done
echo "$ESKI" > "$PP/profile"; echo "geri alindi: $(cat "$PP/profile") ttp=$(cat "$TTP")"
