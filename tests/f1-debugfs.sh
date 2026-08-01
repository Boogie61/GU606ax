#!/bin/bash
# f1-debugfs.sh — Phase -1.1: does asus-wmi's raw WMI debugfs interface really exist?
#
# WHY: the scope sentence of 00-STRATEGY.md §2 ("DEVS/DSTS cannot be done from
# userspace") depends on this. The interface is COMPILED into the installed module
# (the strings asus_wmi_debugfs_io_ops, DEVS(%#x, %#x) = %#x are there) but the
# directory is drwx------ root, so it was never verified.
#
# DEFAULT: READ ONLY. Reading `dsts` is a query, it does not change the hardware.
# If `--write` is given, a DEVS attempt is made as well - THAT IS A WRITE (§13 open end 1).
#
# Usage:  sudo ./f1-debugfs.sh          (safe, DSTS only)
#         sudo ./f1-debugfs.sh --write  (plus a single DEVS attempt)
set -u
cd "$(dirname "$0")"
. ./common.sh
require_root "$@"

WRITE=0
[ "${1:-}" = "--write" ] && WRITE=1

D=/sys/kernel/debug/asus-nb-wmi

heading "Phase -1.1 · asus-wmi debugfs raw WMI interface"
preconditions

if [ ! -d "$D" ]; then
    log "**RESULT: NO.** \`$D\` does not exist."
    log ""
    log "Checks:"
    log '```'
    { echo "debugfs mount: $(mount | grep -c ' /sys/kernel/debug ')"
      echo "asus-wmi module: $(lsmod | awk '$1=="asus_wmi"{print $0}')"
      echo "under /sys/kernel/debug, asus* :"; ls -d /sys/kernel/debug/*asus* 2>&1
    } | log_raw
    log '```'
    log ""
    log "→ the §2 scope sentence **holds**, the debugfs item of Phase 6 is dropped."
    exit 0
fi

log "**RESULT: YES.** \`$D\` exists."
log ""
log '```'
ls -l "$D" 2>&1 | log_raw
log '```'
log ""

# --- DSTS queries (read) ----------------------------------------------------
if [ ! -e "$D/dev_id" ] || [ ! -e "$D/dsts" ]; then
    log "⚠️ no \`dev_id\` or \`dsts\` file — the interface differs from what was expected."
    exit 0
fi

log "### DSTS queries (read only)"
log ""
log '```'
{
    printf '%-12s %-16s %s\n' "dev_id" "name" "DSTS result"
    printf '%-12s %-16s %s\n' "------------" "----------------" "-----------"
    while read -r id name; do
        [ -z "$id" ] && continue
        echo "$id" > "$D/dev_id" 2>/dev/null || { printf '%-12s %-16s NOT WRITABLE\n' "$id" "$name"; continue; }
        out=$(cat "$D/dsts" 2>&1 | tr '\n' ' ')
        printf '%-12s %-16s %s\n' "$id" "$name" "$out"
    done <<'IDS'
0x00120094 Temp_CPU
0x00120097 Temp_GPU
0x00120098 GPU_POWER/nv_tgp
0x001200A0 PPT_APUA0
0x001200A3 PPT_APUA3
0x001200B0 PPT_CPUB0
0x001200B1 PPT_CPUB1
0x001200C1 PPT_APUC1
0x00110013 CPU_Fan
0x00110014 GPU_Fan
0x00110031 Mid_Fan
0x00110034 FanHysteresis
0x001200D2 CORES_CPU
0x0012006C ChargerMode
0x0012005A BatteryDischarge
0x00090016 GPUMuxROG
IDS
} 2>&1 | log_raw
log '```'
log ""
log "Reading guide: \`0xFFFFFFFF\` / \`0x00000000\` usually means **unsupported**;"
log "an ID that returns a meaningful value has a real body in this BIOS."
log ""

# --- DEVS attempt (WRITE) ---------------------------------------------------
if [ "$WRITE" -eq 1 ]; then
    log "### DEVS attempt (WRITE) — requested with \`--write\`"
    log ""
    log "⚠️ This section writes to the hardware. The only thing attempted is not a"
    log "harmless limit like \`nv_temp_target\`, but **the exact current value of PPT_APUA3**."
    log ""
    if [ ! -e "$D/ctrl_param" ] || [ ! -e "$D/devs" ]; then
        log "no \`ctrl_param\` or \`devs\` — DEVS cannot be attempted."
    else
        log '```'
        {
            echo "0x001200A3" > "$D/dev_id"
            before=$(cat "$D/dsts" 2>&1 | tr '\n' ' ')
            echo "before  DSTS(0x001200A3) = $before"
            echo "NOTE: writing the same value back first requires interpreting the"
            echo "      value read from DSTS; this script does NOT do BLIND WRITES."
            echo "      A real DEVS attempt must be done by hand:"
            echo "        echo 0x001200A3 > $D/dev_id"
            echo "        echo <value>    > $D/ctrl_param"
            echo "        cat $D/devs      # READING TRIGGERS the write"
        } 2>&1 | log_raw
        log '```'
    fi
    log ""
fi

log "→ **Effect:** the §2 scope sentence gets rewritten; every ID that returns a meaningful DSTS"
log "enters Phase 6 as an **optional \`wmi_debugfs\` backend** (the main path takes no dependency on it)."
