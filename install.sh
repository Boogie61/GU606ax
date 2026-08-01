#!/bin/bash
# install.sh — build and install. The single entry point during development.
#
# Why it exists: `~/.local/bin/gu` went stale three times when it was copied by
# hand, and the GUI called the old binary and said "unknown command". Let the
# installation happen from one place only.
set -euo pipefail
cd "$(dirname "$0")"

echo "▶ building"
cargo build --release

# If the agent holds the binary, copying gives "Text file busy".
AGENT_WAS_RUNNING=0
systemctl --user is-active --quiet gu-agent && { AGENT_WAS_RUNNING=1; systemctl --user stop gu-agent; }

install -Dm755 target/release/gu     ~/.local/bin/gu
install -Dm755 gui/gu-gui.py         ~/.local/bin/gu-gui
echo "✔ ~/.local/bin/gu  ~/.local/bin/gu-gui"

[ "$AGENT_WAS_RUNNING" = 1 ] && systemctl --user start gu-agent && echo "✔ gu-agent restarted"

# Refresh the GUI if one is open.
for p in $(pgrep -x python3 2>/dev/null || true); do
    if grep -qa gu-gui "/proc/$p/cmdline" 2>/dev/null; then
        kill "$p" 2>/dev/null || true
        # Wait for the old instance to release its D-Bus name — 1 s was not enough
        sleep 2
        setsid ~/.local/bin/gu-gui >/tmp/gu-gui.log 2>&1 </dev/null &
        echo "✔ interface reopened"
        break
    fi
done

echo
gu --help | sed -n '3,12p'
