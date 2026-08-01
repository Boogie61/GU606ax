#!/bin/bash
# f2-aura-ledmodes.sh — Phase -1.2: lift Aura's "single mode" limit with a data file.
#
# WHY: /usr/share/asusd/aura_support.ron has GU603/GU604/GU605, but NOT GU606.
# asusd journal: "the aura_support.ron file has no entry for this model" ->
# it falls back to basic_modes: [Static], SupportedBasicModes=[0].
# But the string `/etc/asusd/asusd_user_ledmodes.ron` IS in the asusd binary and that
# file is read BEFORE aura_support.ron. There is NO file at all in /etc/asusd/ -> never tried.
#
# If this 9-line file works, Phase 3 is over in two hours; if not, the job falls to hidraw (Phase 8a).
#
# ⚠️ The file to edit is NOT `aura_19b6.ron` — asusd overwrites that one on every start.
#
# Usage:  sudo ./f2-aura-ledmodes.sh           (write the file, restart asusd, measure)
#         sudo ./f2-aura-ledmodes.sh --revert  (remove the file, go back to the old state)
set -u
cd "$(dirname "$0")"
. ./common.sh
require_root "$@"

TARGET=/etc/asusd/asusd_user_ledmodes.ron
AURA_PATH=/xyz/ljones/aura/19b6_2_4

read_status() {
    echo "SupportedBasicModes: $(busctl --system get-property xyz.ljones.Asusd "$AURA_PATH" xyz.ljones.Aura SupportedBasicModes 2>&1 | tr '\n' ' ')"
    echo "SupportedBasicZones: $(busctl --system get-property xyz.ljones.Asusd "$AURA_PATH" xyz.ljones.Aura SupportedBasicZones 2>&1 | tr '\n' ' ')"
    echo "asusd journal (aura):"
    journalctl -u asusd -b --no-pager 2>/dev/null | grep -iE 'aura|led|ledmode' | tail -8
}

if [ "${1:-}" = "--revert" ]; then
    heading "Phase -1.2 · REVERT"
    rm -fv "$TARGET" 2>&1 | log_raw
    systemctl restart asusd && sleep 3
    log '```'
    read_status 2>&1 | log_raw
    log '```'
    exit 0
fi

heading "Phase -1.2 · Aura capability table — \`asusd_user_ledmodes.ron\`"
preconditions

BOARD=$(cat /sys/class/dmi/id/board_name)
log "DMI \`board_name\` = \`$BOARD\`"
log ""

log "### BEFORE"
log '```'
read_status 2>&1 | log_raw
log '```'
log ""

if [ -e "$TARGET" ]; then
    cp -a "$TARGET" "$TARGET.backup.$(date +%s)"
    log "(existing file backed up)"
fi

# The schema was taken verbatim from the GU605M entry in /usr/share/asusd/aura_support.ron.
# device_name matching looks prefix-based (GU605M <- GU605MY), so "GU606" should catch
# both the GU606AX and its siblings. If that does not work, the second candidate is the
# exact "GU606AX".
cat > "$TARGET" <<'RON'
// asusd_user_ledmodes.ron — user-defined LED capability table for the GU606AX.
// asusd reads this file BEFORE /usr/share/asusd/aura_support.ron.
// Schema source: the GU605M entry in aura_support.ron (verbatim).
([
    (
        device_name: "GU606",
        product_id: "",
        layout_name: "ga401q",
        basic_modes: [Static, Breathe, RainbowCycle, RainbowWave, Pulse],
        basic_zones: [],
        advanced_type: Zoned([SingleZone]),
        power_zones: [Keyboard],
    ),
])
RON
chmod 644 "$TARGET"

log "### WRITTEN FILE \`$TARGET\`"
log '```ron'
cat "$TARGET" | log_raw
log '```'
log ""

systemctl restart asusd
sleep 3

log "### AFTER"
log '```'
read_status 2>&1 | log_raw
log '```'
log ""

log "### DECISION"
log "- If \`SupportedBasicModes\` is **no longer** \`[0]\` → Phase 3 is a two-hour job, no hidraw needed."
log "- If it is still \`[0]\` → the second candidates \`device_name: \"GU606AX\"\` and \`layout_name: \"GU605_2025\"\` are tried."
log "- If neither works → Phase 3 is closed, the job is handed over to Phase 8a (hidraw)."
log ""
log "**Visual verification is mandatory** — even if \`SupportedBasicModes\` changes, one still has to"
log "see that the LED really changed:"
log '```bash'
log "asusctl aura effect static -c 00ff00"
log "asusctl aura effect breathe --colour ff0000 --colour2 0000ff --speed med"
log "asusctl aura effect rainbow-cycle --speed med"
log "asusctl aura effect pulse -c ff00ff"
log '```'
log "(syntax verified against asusctl 6.3.10: effects live under \`aura effect\`,"
log "\`breathe\` wants \`--colour\`/\`--colour2\`/\`--speed\`, the \`-c\` shorthand only on single-color effects)"
log ""
log "To revert: \`sudo ./f2-aura-ledmodes.sh --revert\`"
