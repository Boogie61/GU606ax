#!/bin/bash
# kur.sh — derle ve kur. Geliştirme sırasında tek giriş noktası.
#
# Neden var: `~/.local/bin/gu` elle kopyalanınca üç kez bayatladı ve GUI eski
# ikiliyi çağırıp "bilinmeyen komut" verdi. Kurulum tek yerden yapılsın.
set -euo pipefail
cd "$(dirname "$0")"

echo "▶ derleniyor"
cargo build --release

# Ajan ikiliyi tutuyorsa kopyalama "Text file busy" verir.
AJAN_VARDI=0
systemctl --user is-active --quiet gu-ajan && { AJAN_VARDI=1; systemctl --user stop gu-ajan; }

install -Dm755 target/release/gu     ~/.local/bin/gu
install -Dm755 gui/gu-gui.py         ~/.local/bin/gu-gui
echo "✔ ~/.local/bin/gu  ~/.local/bin/gu-gui"

[ "$AJAN_VARDI" = 1 ] && systemctl --user start gu-ajan && echo "✔ gu-ajan yeniden başlatıldı"

# Açık GUI varsa yenile.
for p in $(pgrep -x python3 2>/dev/null || true); do
    if grep -qa gu-gui "/proc/$p/cmdline" 2>/dev/null; then
        kill "$p" 2>/dev/null || true
        # Eski örneğin D-Bus adını bırakması için bekle — 1 sn yetmiyordu
        sleep 2
        setsid ~/.local/bin/gu-gui >/tmp/gu-gui.log 2>&1 </dev/null &
        echo "✔ arayüz yeniden açıldı"
        break
    fi
done

echo
gu --yardim | sed -n '3,12p'
