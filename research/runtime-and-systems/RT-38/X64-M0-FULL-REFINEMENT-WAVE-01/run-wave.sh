#!/usr/bin/env bash
set -euo pipefail
phase_stamp() {
    printf '%s %s\n' "$(date -u --iso-8601=seconds)" "$*" | tee -a timeline.log
}
phase_stamp "prove positive and negative HOL controls"
bash controls.sh > controls-summary.log 2>&1
phase_stamp "start strict upstream launcher"
{
    printf 'epoch,available_disk_bytes,memory_current_bytes,memory_peak_bytes,cpu_usage_usec\n'
    while true; do
        printf '%s,%s,%s,%s,%s\n' \
            "$(date +%s)" "$(df -B1 --output=avail . | tail -1 | tr -d ' ')" \
            "$(cat /sys/fs/cgroup/memory.current)" "$(cat /sys/fs/cgroup/memory.peak)" \
            "$(awk '$1 == "usage_usec" { print $2 }' /sys/fs/cgroup/cpu.stat)"
        sleep 15
    done
} > resource-samples.csv &
monitor=$!
trap 'kill "$monitor" 2>/dev/null || true' EXIT
status=0
bash run-replay.sh > replay.log 2>&1 || status=$?
phase_stamp "upstream launcher wrapper exit $status"
if [[ $status = 0 ]]; then
    export USER_HOME="$PWD/replay-home" L4V_ARCH=X64
    phase_stamp "start refinement theorem inspection witness"
    timeout --signal=TERM --kill-after=30s 20m Isabelle/bin/isabelle build \
        -v -j 1 -d l4v -d refinement-witness RT38_Refinement_Witness > refinement-audit.log 2>&1 || status=$?
    if [[ $status = 0 ]]; then
        Isabelle/bin/isabelle export -n -d l4v -d refinement-witness -O refinement-exports \
            -x 'RT38_Refinement_Witness:rt38/**' RT38_Refinement_Witness \
            > refinement-export.log 2>&1 || status=$?
    fi
    phase_stamp "theorem inspection exit $status"
fi
exit "$status"
