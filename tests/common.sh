# common.sh — shared helpers of the Phase -1 scripts. Used via `source`.
# Not meant to be run on its own.

RESULT_FILE="${RESULT_FILE:-/home/boogie/Projeler/gu606ax/research/20-phase-minus-1-measurements.md}"

require_root() {
    if [ "$(id -u)" -ne 0 ]; then
        echo "This script requires root:  sudo $0 $*" >&2
        exit 1
    fi
}

_ensure_result_file() {
    [ -f "$RESULT_FILE" ] || {
        printf '# Phase -1 measurements — GU606AX\n\nStrategy: `00-STRATEGY.md` §10 Phase -1.\nEach section is the output of one script; not edited by hand, only appended to.\n' \
            > "$RESULT_FILE"
    }
    # if invoked with sudo, do not leave the file owned by root
    if [ -n "${SUDO_UID:-}" ]; then
        chown "$SUDO_UID:${SUDO_GID:-$SUDO_UID}" "$RESULT_FILE" 2>/dev/null || true
    fi
}

log()     { _ensure_result_file; printf '%s\n' "$*" | tee -a "$RESULT_FILE"; }
log_raw() { _ensure_result_file; tee -a "$RESULT_FILE"; }

heading() {
    _ensure_result_file
    { echo; echo "---"; echo; echo "## $*"; echo; echo "\`$(date -Is)\` · kernel \`$(uname -r)\` · asusctl \`$(asusctl --version 2>/dev/null | head -1)\`"; echo; } \
        | tee -a "$RESULT_FILE"
}

# --- node resolution: the index is NEVER hardcoded ---------------------------
find_hwmon() {
    local name="$1" d
    for d in /sys/class/hwmon/hwmon*; do
        [ "$(cat "$d/name" 2>/dev/null)" = "$name" ] && { echo "$d"; return 0; }
    done
    return 1
}

find_pp() {
    local name="${1:-asus-wmi}" p
    for p in /sys/class/platform-profile/platform-profile-*; do
        [ "$(cat "$p/name" 2>/dev/null)" = "$name" ] && { echo "$p"; return 0; }
    done
    return 1
}

ttp() { cat /sys/devices/platform/asus-nb-wmi/throttle_thermal_policy 2>/dev/null; }

pkg_temp_c() {
    local c
    c=$(find_hwmon coretemp) || return 1
    echo $(( $(cat "$c/temp1_input") / 1000 ))
}

# --- precondition checker: mandatory in every measurement record (§8.2 rule 10)
preconditions() {
    local adapter="none" pd_w="-" u
    [ "$(cat /sys/class/power_supply/ACAD/online 2>/dev/null)" = 1 ] && adapter="ACAD(Mains)"
    for u in /sys/class/power_supply/ucsi-source-psy-*; do
        [ "$(cat "$u/online" 2>/dev/null)" = 1 ] || continue
        local v i
        v=$(cat "$u/voltage_now" 2>/dev/null || echo 0)
        i=$(cat "$u/current_max" 2>/dev/null || cat "$u/current_now" 2>/dev/null || echo 0)
        pd_w=$(awk -v v="$v" -v i="$i" 'BEGIN{printf "%.0f", v*i/1e12}')
    done
    local gpu
    gpu=$(cat /sys/bus/pci/devices/0000:02:00.0/power/runtime_status 2>/dev/null || echo "?")
    log "**Preconditions:** adapter=\`$adapter\` USB-C PD=\`${pd_w} W\` · profile=\`$(cat "$(find_pp)/profile" 2>/dev/null)\` (ttp=$(ttp)) · epp=\`$(cat /sys/devices/system/cpu/cpu0/cpufreq/energy_performance_preference 2>/dev/null)\` · dGPU=\`$gpu\` · pkg=\`$(pkg_temp_c)°C\` · load=\`$(cut -d' ' -f1-3 /proc/loadavg)\`"
    log ""
}
