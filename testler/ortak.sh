# ortak.sh — Faz -1 betiklerinin ortak yardimcilari. `source` ile kullanilir.
# Tek basina calistirilmaz.

SONUC_DOSYA="${SONUC_DOSYA:-/home/boogie/Projeler/gu606ax/arastirma/20-faz-eksi-1-olcumler.md}"

kok_gerek() {
    if [ "$(id -u)" -ne 0 ]; then
        echo "Bu betik root gerektiriyor:  sudo $0 $*" >&2
        exit 1
    fi
}

_sonuc_hazirla() {
    [ -f "$SONUC_DOSYA" ] || {
        printf '# Faz -1 olcumleri — GU606AX\n\nStrateji: `00-STRATEJI.md` §10 Faz -1.\nHer bolum bir betigin ciktisidir; elle duzenlenmez, uzerine eklenir.\n' \
            > "$SONUC_DOSYA"
    }
    # sudo ile calistirildiysa dosya root'a ait kalmasin
    if [ -n "${SUDO_UID:-}" ]; then
        chown "$SUDO_UID:${SUDO_GID:-$SUDO_UID}" "$SONUC_DOSYA" 2>/dev/null || true
    fi
}

log()     { _sonuc_hazirla; printf '%s\n' "$*" | tee -a "$SONUC_DOSYA"; }
logham()  { _sonuc_hazirla; tee -a "$SONUC_DOSYA"; }

baslik() {
    _sonuc_hazirla
    { echo; echo "---"; echo; echo "## $*"; echo; echo "\`$(date -Is)\` · kernel \`$(uname -r)\` · asusctl \`$(asusctl --version 2>/dev/null | head -1)\`"; echo; } \
        | tee -a "$SONUC_DOSYA"
}

# --- dugum cozme: indeks ASLA sabitlenmez -----------------------------------
hwmon_bul() {
    local ad="$1" d
    for d in /sys/class/hwmon/hwmon*; do
        [ "$(cat "$d/name" 2>/dev/null)" = "$ad" ] && { echo "$d"; return 0; }
    done
    return 1
}

pp_bul() {
    local ad="${1:-asus-wmi}" p
    for p in /sys/class/platform-profile/platform-profile-*; do
        [ "$(cat "$p/name" 2>/dev/null)" = "$ad" ] && { echo "$p"; return 0; }
    done
    return 1
}

ttp() { cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy 2>/dev/null; }

pkg_temp_c() {
    local c
    c=$(hwmon_bul coretemp) || return 1
    echo $(( $(cat "$c/temp1_input") / 1000 ))
}

# --- on kosul denetcisi: her olcum kaydinda zorunlu (§8.2 kural 10) ---------
onkosul() {
    local adaptor="yok" pd_w="-" u
    [ "$(cat /sys/class/power_supply/ACAD/online 2>/dev/null)" = 1 ] && adaptor="ACAD(Mains)"
    for u in /sys/class/power_supply/ucsi-source-psy-*; do
        [ "$(cat "$u/online" 2>/dev/null)" = 1 ] || continue
        local v i
        v=$(cat "$u/voltage_now" 2>/dev/null || echo 0)
        i=$(cat "$u/current_max" 2>/dev/null || cat "$u/current_now" 2>/dev/null || echo 0)
        pd_w=$(awk -v v="$v" -v i="$i" 'BEGIN{printf "%.0f", v*i/1e12}')
    done
    local gpu
    gpu=$(cat /sys/bus/pci/devices/0000:02:00.0/power/runtime_status 2>/dev/null || echo "?")
    log "**Ön koşullar:** adaptör=\`$adaptor\` USB-C PD=\`${pd_w} W\` · profil=\`$(cat "$(pp_bul)/profile" 2>/dev/null)\` (ttp=$(ttp)) · epp=\`$(cat /sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference 2>/dev/null)\` · dGPU=\`$gpu\` · pkg=\`$(pkg_temp_c)°C\` · yük=\`$(cut -d' ' -f1-3 /proc/loadavg)\`"
    log ""
}
