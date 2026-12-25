#!/usr/bin/env bash
set -euo pipefail
study=$(cd "$(dirname "$0")/.." && pwd -P)
extra="$study/followup"
python3 -B "$extra/extend.py" > prefix.sha256
python3 -B "$study/verify.py" > pins.log
mapfile -t names < <(python3 -c 'import sys,json;print(*json.load(open(sys.argv[1])),sep="\n")' "$extra/cuts.json")
isabelle/bin/isabelle scala "$study/graph.scala" "$PWD/l4v" "$PWD/overlay" "${names[@]}" >graph.tsv
python3 -B "$study/check.py" graph.tsv "$extra/cuts.json" | tee checks.log
build=(isabelle/bin/isabelle build -b -v -j 1 -d "$PWD/overlay")
rc=0
"${build[@]}" -n CRefine >dry.log 2>&1 || rc=$?
test "$rc" = 1
python3 - "${names[@]}" <<'PY'
from pathlib import Path
import re
import sys
trace = Path("dry.log").read_text()
expected = ["RT38_PC99_" + x for x in sys.argv[1:] + ["Design"]] + ["CBaseRefine", "CRefine"]
if (re.findall(r"^Skipping (\S+) \.\.\.$", trace, re.M) != expected or
    re.findall(r"^Unfinished session\(s\): (.+)$", trace, re.M) != [", ".join(sorted(expected))] or
    "***" in trace):
    raise ValueError("unexpected cold dependency or diagnostic")
PY
RT38_BUILD_SECONDS=7500 python3 -B "$study/build.py" "${build[@]}" CRefine
