#!/usr/bin/env bash
# Keep the interrupted rule inventory separate from the follow-up target attempt.
set -euo pipefail
unset PYTHONOPTIMIZE
export LEAN_NUM_THREADS=1
here=$(cd "$(dirname "$0")" && pwd)
logos=$(realpath "$1")
mkdir "$2"
out=$(realpath "$2")
python3 -B "$here/inventory.py" "$logos" > "$out/after-rules.json"
cd "$logos/verification"
probe() {
  local label=$1 status=0
  shift
  date +%s > "$out/$label.start"
  timeout -k 30 300 "$@" > "$out/$label.log" 2>&1 || status=$?
  date +%s > "$out/$label.end"
  echo "$status" > "$out/$label.exit"
}
probe available lake --no-build build Cpc.ApiCorrect Cpc.Proofs.TypePreservation.Nonvacuity
probe targets lake --verbose --no-ansi build Cpc.Proofs.TypePreservation.Nonvacuity Cpc.ApiCorrect
cat /sys/fs/cgroup/memory.events > "$out/targets.mem"
status=0
bash "$here/upstream.sh" "$logos" "$out/read" > "$out/read.log" 2>&1 || status=$?
echo "$status" > "$out/read.exit"
exit "$status"
