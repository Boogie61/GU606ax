#!/bin/bash
# f5-charge-limit.sh — Phase -1.5: is the charge threshold really free, or on a 60/80/100 lattice?
#
# WHY: whether the GUI gets a charge-limit slider or three buttons depends on this (Phase 5).
# Also, on kernel 7.2 charge_control_end_threshold is force-written to 100 at boot
# (commit 78bf392ba77d, 2026-07-10); on 7.1 the kernel does not touch the EC. gud MUST NOT
# CONFUSE this difference with `Reverted` (§11 regression assert).
#
# The value is stored in the EC; when the test is done the OLD VALUE is written back.
# There is NO thermal/electrical risk.
set -u
cd "$(dirname "$0")"
. ./common.sh
require_root "$@"

N=/sys/class/power_supply/BAT1/charge_control_end_threshold

heading "Phase -1.5 · Charge threshold granularity"
preconditions

if [ ! -e "$N" ]; then
    log "**\`$N\` does not exist** — no charge threshold node found on this machine."
    exit 0
fi

OLD=$(cat "$N")
log "Initial value: **$OLD**"
log ""
log "Kernel $(uname -r) · commit 78bf392ba77d (7.2) forces this node to 100 at boot;"
log "7.1 does not. The table below shows what is accepted on this machine."
log ""

log '```'
{
    printf '%-8s %-10s %-10s %s\n' "written" "read_back" "result" "note"
    printf '%-8s %-10s %-10s %s\n' "--------" "----------" "----------" "---"
    for v in 60 65 70 75 80 85 90 95 100; do
        if echo "$v" > "$N" 2>/dev/null; then
            sleep 0.4
            readback=$(cat "$N")
            if [ "$readback" = "$v" ]; then
                printf '%-8s %-10s %-10s %s\n' "$v" "$readback" "APPLIED" ""
            else
                printf '%-8s %-10s %-10s %s\n' "$v" "$readback" "SHIFTED" "firmware rounded"
            fi
        else
            printf '%-8s %-10s %-10s %s\n' "$v" "-" "REJECTED" "errno: $?"
        fi
    done
} 2>&1 | log_raw
log '```'
log ""

echo "$OLD" > "$N" 2>/dev/null
sleep 0.4
log "Old value written back: **$(cat "$N")** (target $OLD)"
log ""
log "### DECISION"
log "- If every value applied → a **free slider** in the GUI (Phase 5)."
log "- If only 60/80/100 applied → **three buttons**, intermediate values are not shown."
log "- \`asusd\` stays the owner of this node (§6.1) — \`gud\` does not write, it only reads."
