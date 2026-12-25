#!/usr/bin/env bash
# Local 4.34 experiment only. Full verdict validation requires upstream.sh.
set -euo pipefail
unset PYTHONOPTIMIZE
export LEAN_NUM_THREADS=1
here=$(cd "$(dirname "$0")" && pwd)
logos=$(realpath "$1")
mkdir "$2"
out=$(realpath "$2")
git -C "$here" diff --exit-code 5d2fe19c1433871d7af561740d404745362a355d -- ../../../PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding
python3 -B "$here/bind.py" "$logos" "$out/bind"
cp "$out/bind/trace.json" "$out/trace.json"
python3 -B "$here/observed.py" "$logos" "$out/bind" > "$out/observed.json"
LEAN_PATH="$out/bind:$logos/.lake/build/lib/lean" lean -j1 -DwarningAsError=true "$here/Roots.lean" > "$out/roots.jsonl"
cmp "$out/roots.jsonl" "$here/roots.jsonl"
python3 -B "$here/local.py" "$out/bind" "$logos" > "$out/local.json"
python3 -B "$here/families.py" "$logos" > "$out/families.json"
python3 -B "$here/reduce.py" "$out" "$logos"
python3 -B "$here/refuse.py" "$out" "$logos" > "$out/refuse.json"
for name in trace observed local families kernel refuse; do
  gzip -n -c "$out/$name.json" > "$out/$name.json.gz"
  gzip -cd "$here/$name.json.gz" | cmp "$out/$name.json" -
done
python3 -B "$here/audit.py" "$logos" "$out" > "$out/summary.json"
cmp "$here/summary.json" "$out/summary.json"
python3 -B "$here/check_observed.py" "$out"
python3 -B "$here/project.py" "$logos" "$out/family"
python3 -B "$here/check_project.py" "$logos" "$out/family" > "$out/family/controls.json"
for name in native kernel controls; do
  gzip -cd "$here/project-$name.json.gz" | cmp "$out/family/$name.json" -
done
echo "Local 4.34 checks matched. Upstream rule trust requires a separate audit."
