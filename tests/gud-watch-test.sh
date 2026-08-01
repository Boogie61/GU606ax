#!/bin/bash
# gud-watch-test.sh — verifies gud's watch loop. Requires root.
#
# It answers two questions:
#   1. Does `poll(POLLPRI)` busy-loop? (documented pitfall: polling a fresh fd
#      without reading it first gives 100% CPU) — criterion: idle CPU < 1%
#   2. Does it really catch profile changes?
#
# Fan curve management is DISABLED in this test (no /etc/gu/fan-curve) → fans
# are not touched, thermal risk is zero.
set -u
cd "$(dirname "$0")/.."

[ "$(id -u)" -eq 0 ] || { echo "sudo $0" >&2; exit 1; }
[ -x target/release/gud ] || { echo "first: cargo build --release" >&2; exit 1; }

USER_NAME="${SUDO_USER:-boogie}"
GU="target/release/gu"
LOG=$(mktemp)

# Establish a known start state — otherwise the first transition is a no-op and
# the counter misleads. (That is exactly what happened on the first run: the
# machine was already balanced, so it said "expected 3, saw 2", when in reality
# there were 2 transitions and both had been caught.)
INITIAL=performance
echo "▶ start state: $INITIAL"
sudo -u "${SUDO_USER:-boogie}" target/release/gu profile "$INITIAL" -q >/dev/null 2>&1
sleep 2

echo "▶ starting gud (fan management off)"
./target/release/gud > "$LOG" 2>&1 &
GUD=$!
sleep 3

if ! kill -0 "$GUD" 2>/dev/null; then
    echo "✘ gud did not start:"; cat "$LOG"; exit 1
fi

cpu() { awk '{print $14+$15}' "/proc/$GUD/stat" 2>/dev/null || echo 0; }
prof() { sudo -u "$USER_NAME" "$GU" profile "$1" -q >/dev/null 2>&1; }

a=$(cpu)
echo "▶ profile changes: $INITIAL → balanced → quiet → performance"
prof balanced; sleep 3
prof quiet;    sleep 3
prof performance; sleep 4
b=$(cpu)

echo "▶ 10 s idle measurement"
sleep 10
c=$(cpu)

kill "$GUD" 2>/dev/null; wait "$GUD" 2>/dev/null

echo
awk -v a="$a" -v b="$b" -v c="$c" 'BEGIN{
  act=(b-a)/100; idle=(c-b)/100;
  printf "CPU  active 10 s : %.2f s\n", act;
  printf "CPU  idle   10 s : %.2f s  (%%%.2f)\n", idle, idle/10*100;
  print "";
  if (idle/10*100 < 1.0) print "✔ NO BUSY-LOOP — idle CPU is below the threshold (1%)";
  else                  print "✘ BUSY-LOOP — poll may be called on an unread fd";
}'

echo
caught=$(grep -c 'profile .* →' "$LOG")
echo "profile changes caught: $caught / 3"
if [ "$caught" -ge 3 ]; then
    echo "✔ the watch loop catches profile changes"
else
    echo "✘ some changes were missed — check the log below to see which"
    echo "  transitions show up; if the start state differs from the expected"
    echo "  one, the counter misleads."
fi
echo
echo "--- gud log ---"
cat "$LOG"
rm -f "$LOG"
