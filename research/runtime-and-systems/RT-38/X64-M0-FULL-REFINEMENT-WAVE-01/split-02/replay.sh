#!/usr/bin/env bash
# Run from the directory containing pristine l4v and seL4 with generated inputs.
set -euo pipefail
study=$(cd "$(dirname "$0")" && pwd -P)
test ! -e overlay
test ! -e build.log
python3 -B "$study/verify.py" > pins.log
RT38_PROBE_L4V_ROOT=$PWD/l4v isabelle/bin/isabelle scala "$study/parser.scala" > alias.log
python3 -B "$study/overlay.py" "$PWD/l4v" "$PWD/overlay"
isabelle/bin/isabelle scala "$study/graph.scala" "$PWD/l4v" "$PWD/overlay" > graph.tsv
python3 -B "$study/check.py" graph.tsv | tee checks.log
build=(isabelle/bin/isabelle build -b -v -j 1 -d "$PWD/overlay")
rc=0
"${build[@]}" -n CRefine > dry.log 2>&1 || rc=$?
test "$rc" = 1
grep '^Unfinished session(s): ' dry.log | grep -w CRefine
for name in RT38_PC99_{Cut,Schedule,Levity,Design} CBaseRefine CRefine; do
    grep -Fx "Skipping $name ..." dry.log
done
python3 -B "$study/build.py" "${build[@]}" CRefine
python3 -B "$study/sessions.py" build.log > build.json
if grep -E 'Missing session sources entry|Consumer thread failure' build.log; then
    exit 1
fi
