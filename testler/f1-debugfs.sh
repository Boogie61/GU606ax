#!/bin/bash
# f1-debugfs.sh — Faz -1.1: asus-wmi'nin ham WMI debugfs arayuzu gercekten var mi?
#
# NEDEN: 00-STRATEJI.md §2'nin kapsam cumlesi ("userspace'ten DEVS/DSTS yapilamaz")
# buna bagli. Kurulu modulun icinde arayuz DERLENMIS halde (asus_wmi_debugfs_io_ops,
# DEVS(%#x, %#x) = %#x dizeleri var) ama dizin drwx------ root oldugu icin
# hic dogrulanmadi.
#
# VARSAYILAN: YALNIZ OKUMA. `dsts` okumak bir sorgudur, donanimi degistirmez.
# `--yaz` verilirse ayrica DEVS denemesi yapilir - O BIR YAZMADIR (§13 acik uc 1).
#
# Kullanim:  sudo ./f1-debugfs.sh          (guvenli, yalniz DSTS)
#            sudo ./f1-debugfs.sh --yaz    (ek olarak tek bir DEVS denemesi)
set -u
cd "$(dirname "$0")"
. ./ortak.sh
kok_gerek "$@"

YAZ=0
[ "${1:-}" = "--yaz" ] && YAZ=1

D=/sys/kernel/debug/asus-nb-wmi

baslik "Faz -1.1 · asus-wmi debugfs ham WMI arayuzu"
onkosul

if [ ! -d "$D" ]; then
    log "**SONUÇ: HAYIR.** \`$D\` yok."
    log ""
    log "Kontroller:"
    log '```'
    { echo "debugfs mount: $(mount | grep -c ' /sys/kernel/debug ')"
      echo "asus-wmi modul: $(lsmod | awk '$1=="asus_wmi"{print $0}')"
      echo "/sys/kernel/debug altinda asus* :"; ls -d /sys/kernel/debug/*asus* 2>&1
    } | logham
    log '```'
    log ""
    log "→ §2 kapsam cümlesi **korunur**, Faz 6'nın debugfs kalemi düşer."
    exit 0
fi

log "**SONUÇ: EVET.** \`$D\` var."
log ""
log '```'
ls -l "$D" 2>&1 | logham
log '```'
log ""

# --- DSTS sorgulari (okuma) -------------------------------------------------
if [ ! -e "$D/dev_id" ] || [ ! -e "$D/dsts" ]; then
    log "⚠️ \`dev_id\` ya da \`dsts\` dosyasi yok — arayuz beklenenden farkli."
    exit 0
fi

log "### DSTS sorgulari (salt okuma)"
log ""
log '```'
{
    printf '%-12s %-16s %s\n' "dev_id" "ad" "DSTS sonucu"
    printf '%-12s %-16s %s\n' "------------" "----------------" "-----------"
    while read -r id ad; do
        [ -z "$id" ] && continue
        echo "$id" > "$D/dev_id" 2>/dev/null || { printf '%-12s %-16s YAZILAMADI\n' "$id" "$ad"; continue; }
        out=$(cat "$D/dsts" 2>&1 | tr '\n' ' ')
        printf '%-12s %-16s %s\n' "$id" "$ad" "$out"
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
} 2>&1 | logham
log '```'
log ""
log "Okuma kılavuzu: \`0xFFFFFFFF\` / \`0x00000000\` genelde **desteklenmiyor**;"
log "anlamlı bir değer dönen ID bu BIOS'ta gerçek gövdeye sahip demektir."
log ""

# --- DEVS denemesi (YAZMA) --------------------------------------------------
if [ "$YAZ" -eq 1 ]; then
    log "### DEVS denemesi (YAZMA) — \`--yaz\` ile istendi"
    log ""
    log "⚠️ Bu bölüm donanıma yazar. Denenen tek şey: \`nv_temp_target\` benzeri"
    log "zararsız bir sınır değil, **PPT_APUA3'e mevcut değerinin aynısı**."
    log ""
    if [ ! -e "$D/ctrl_param" ] || [ ! -e "$D/devs" ]; then
        log "\`ctrl_param\` ya da \`devs\` yok — DEVS denenemez."
    else
        log '```'
        {
            echo "0x001200A3" > "$D/dev_id"
            once=$(cat "$D/dsts" 2>&1 | tr '\n' ' ')
            echo "once  DSTS(0x001200A3) = $once"
            echo "NOT: ayni degeri geri yazmak icin once DSTS'ten okunan degeri"
            echo "     yorumlamak gerekir; bu betik KOR YAZMA yapmaz."
            echo "     Gercek DEVS denemesi elle yapilmalidir:"
            echo "       echo 0x001200A3 > $D/dev_id"
            echo "       echo <deger>    > $D/ctrl_param"
            echo "       cat $D/devs      # OKUMAK yazmayi TETIKLER"
        } 2>&1 | logham
        log '```'
    fi
    log ""
fi

log "→ **Etkisi:** §2 kapsam cümlesi yeniden yazılır; anlamlı DSTS dönen her ID"
log "Faz 6'ya \`wmi_debugfs\` **opsiyonel arka ucu** olarak girer (ana yola bağımlılık kurulmaz)."
