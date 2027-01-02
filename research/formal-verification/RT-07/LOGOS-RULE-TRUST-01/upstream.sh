#!/usr/bin/env bash
# This strict experimental policy never admits an upstream axiom on the
# strength of a detached recomputation. A matching historical run still fails.
set -euo pipefail
unset PYTHONOPTIMIZE
export LEAN_NUM_THREADS=1
here=$(cd "$(dirname "$0")" && pwd)
prior="$here/../LOGOS-VERDICT-PROOF-01"
logos=$(realpath "$1")
mkdir "$2"
out=$(realpath "$2")
python3 -B "$here/inventory.py" "$logos" > "$out/before.json"
if [[ ${3:-} == --complete-build ]]; then
  (cd "$logos" && bash scripts/build-all-cpc-rules.sh --batch-size 1 -j1) > "$out/rules.log" 2>&1
  (cd "$logos/verification" && lake build Cpc.ApiCorrect Cpc.Proofs.TypePreservation.Nonvacuity) > "$out/api.log" 2>&1
else
  [[ $# == 2 ]]
fi
status=0
python3 -B "$here/imported.py" "$logos" > "$out/imported.json" || status=$?
python3 -B "$prior/replay.py" --checkout "$logos" > "$out/roots.jsonl"
python3 -B "$prior/audit.py" "$out/roots.jsonl" > "$out/audit.json"
cmp "$prior/evidence.json" "$out/audit.json"
[[ $status == 0 ]]
python3 -B "$here/strict.py" "$out/roots.jsonl"
