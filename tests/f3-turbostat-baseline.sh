#!/bin/bash
# f3-turbostat-baseline.sh — Phase -1.3: set up the power measurement stack and measure the NOISE FLOOR.
#
# WHY: [MEASUREMENT] turbostat/stress-ng/perf/evtest are not installed, energy_uj is
# mode 0400, kernel.perf_event_paranoid=2 -> `rapl-perf` gives EACCES. So today NO CPU
# power lever can honestly say `Applied`; the three thresholds in §8.4 are
# `ThresholdUndetermined`. Decision K1: the measurement stack will be installed.
#
# This script:
#   1. installs turbostat (265 KiB — "linux-tools" is not a PACKAGE, it is a GROUP)
#   2. sets kernel.perf_event_paranoid = 0 (persistent with --persistent)
#   3. verifies that rapl-perf now works
#   4. measures the PkgWatt noise floor with a 12x5 s IDLE + 12x5 s LOAD window
#   5. derives the decision threshold as 3-sigma
#
# Load: ./gu-load (AVX2-FMA, deterministic). Thermal risk LOW — 60 s of load in total.
#
# Usage:  sudo ./f3-turbostat-baseline.sh [--persistent]
set -u
cd "$(dirname "$0")"
. ./common.sh
require_root "$@"

PERSISTENT=0
[ "${1:-}" = "--persistent" ] && PERSISTENT=1
N=${N:-12}
WINDOW=${WINDOW:-5}

heading "Phase -1.3 · Measurement stack + PkgWatt noise floor"
preconditions

# --- 1. turbostat -----------------------------------------------------------
log "### 1. turbostat"
if command -v turbostat >/dev/null; then
    log "Already installed: \`$(turbostat --version 2>&1 | head -1)\`"
else
    log "Installing (\`pacman -S --needed turbostat\`)…"
    log '```'
    pacman -S --needed turbostat 2>&1 | tail -20 | log_raw
    log '```'
fi
log ""

# --- 2. perf_event_paranoid -------------------------------------------------
log "### 2. \`kernel.perf_event_paranoid\`"
BEFORE=$(cat /proc/sys/kernel/perf_event_paranoid)
sysctl -w kernel.perf_event_paranoid=0 >/dev/null
log "\`$BEFORE\` → \`$(cat /proc/sys/kernel/perf_event_paranoid)\`"
if [ "$PERSISTENT" = 1 ]; then
    printf '# gu606ax measurement harness — let the RAPL perf PMU be readable unprivileged\nkernel.perf_event_paranoid = 0\n' \
        > /etc/sysctl.d/99-gu-perf.conf
    log "Made persistent: \`/etc/sysctl.d/99-gu-perf.conf\`"
    log "To revert: \`sudo rm /etc/sysctl.d/99-gu-perf.conf && sudo sysctl -w kernel.perf_event_paranoid=$BEFORE\`"
else
    log "**Temporary** — goes back to \`$BEFORE\` on reboot. For persistence: \`--persistent\`"
fi
log ""

# --- 3. rapl-perf verification ----------------------------------------------
log "### 3. \`rapl-perf\` verification"
[ -x ./rapl-perf ] || gcc -O2 -o rapl-perf rapl-perf.c
log '```'
./rapl-perf 2 2>&1 | log_raw
log '```'
if ! ./rapl-perf 1 2>&1 | grep -q 'energy-pkg.*W'; then
    log ""
    log "⚠️ \`energy-pkg\` still cannot be read — the noise floor cannot be measured."
    log "→ the three thresholds in §8.4 stay \`ThresholdUndetermined\`, Phase 6 produces \`WrittenEffectUnmeasurable\`."
    exit 1
fi
log ""

# --- 4. noise floor ---------------------------------------------------------
[ -x ./gu-load ] || gcc -O2 -mavx2 -mfma -pthread -o gu-load gu-load.c

measure() {  # $1=label  -> N PkgWatt samples of WINDOW seconds each
    local i
    for i in $(seq 1 "$N"); do
        ./rapl-perf "$WINDOW" 2>/dev/null | awk '/energy-pkg/ && /W$/ {print $(NF-1)}'
    done
}

log "### 4. Noise floor — ${N} × ${WINDOW} s"
log ""
log "**IDLE** (no load):"
IDLE=$(measure idle)
log '```'
echo "$IDLE" | tr '\n' ' ' | log_raw
echo | log_raw
log '```'

log ""
log "**UNDER LOAD** (\`gu-load\` $(nproc) threads):"
./gu-load "$(nproc)" $(( N * WINDOW + 15 )) >/dev/null 2>&1 &
LOAD_PID=$!
sleep 10   # warm-up
LOADED=$(measure load)
kill "$LOAD_PID" 2>/dev/null || true
wait "$LOAD_PID" 2>/dev/null || true
log '```'
echo "$LOADED" | tr '\n' ' ' | log_raw
echo | log_raw
log '```'
log ""

# --- 5. threshold derivation ------------------------------------------------
log "### 5. Derived decision threshold"
log '```'
{ echo "$IDLE"; echo "---"; echo "$LOADED"; } | awk '
    /^---$/ { phase=1; next }
    { if (phase==0) { b[++nb]=$1 } else { y[++ny]=$1 } }
    function stats(a, n, label,   i,s,m,v,sd) {
        s=0; for(i=1;i<=n;i++) s+=a[i]; m=s/n;
        v=0; for(i=1;i<=n;i++) v+=(a[i]-m)^2; sd=(n>1)?sqrt(v/(n-1)):0;
        printf "%-10s n=%-3d mean=%7.3f W  sigma=%6.3f W  3sigma=%6.3f W\n", label, n, m, sd, 3*sd;
        return m;
    }
    END {
        mb=stats(b, nb, "IDLE");
        my=stats(y, ny, "LOADED");
        printf "\nidle->load delta = %+.3f W\n", my-mb;
        sb=0; for(i=1;i<=nb;i++) sb+=(b[i]-mb)^2; sdb=(nb>1)?sqrt(sb/(nb-1)):0;
        printf "\nDECISION THRESHOLD (PkgWatt, %d s window) = 3*sigma_idle = %.3f W\n", '"$WINDOW"', 3*sdb;
        printf "A delta larger than this threshold -> Outcome::Applied\n";
        printf "A smaller delta                    -> Outcome::WrittenNoEffect\n";
    }' 2>&1 | log_raw
log '```'
log ""
log "⚠️ PL1 τ = 27,98 s measured — **in RAPL lever tests the window must be ≥ 60 s.**"
log "The ${WINDOW} s here is only for the noise floor, not for a PL test."
log ""
log "→ This threshold goes into the \`RAPL / PL1\` row of the §8.4 table in \`00-STRATEGY.md\`."
