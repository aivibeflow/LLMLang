#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
timeout 600 python3 -B audit.py native.gz combined.gz
if [[ $# -eq 1 ]]; then
    out=$(realpath "$1")
    mkdir -p "$out"
    exe=${SERVER:-"$out/target/debug/llmlang-server"}
    if [[ -z "${SERVER:-}" ]]; then
        CARGO_PROFILE_DEV_DEBUG=0 CARGO_TARGET_DIR="$out/target" timeout 300 cargo build --offline --locked \
            --manifest-path ../../../../draft/build/server/Cargo.toml --bin llmlang-server
    fi
    z3=$(command -v "${Z3:-z3}")
    timeout 300 python3 -B ordinary.py "$exe" "$z3" "$out/native.gz"
    timeout 600 python3 -B collect.py "$z3" "$out/native.gz" "$out/combined.gz"
    timeout 600 python3 -B audit.py "$out/native.gz" "$out/combined.gz" "$out/checked.json"
    python3 -B - "$out" <<'PY'
from pathlib import Path
import json,sys,gzip
out=Path(sys.argv[1])
def rows(p):
    return list(map(json.loads,gzip.open(p)))
first=rows('native.gz')
second=rows(out/'native.gz')
for a,b in zip(first[1:],second[1:],strict=True):
    assert a['applied'].get('identities')==b['applied'].get('identities')
for a,b in zip(rows('combined.gz')[1:-1],rows(out/'combined.gz')[1:-1],strict=True):
    for k in ('covers','status','model','excluded','wire'):
        assert a[k]==b[k],k
old=json.load(open('checked.json'))
new=json.load(open(out/'checked.json'))
for k in ('counts','outcomes'):
    assert old[k]==new[k],k
print('Same declaration identities, both full covers, all models, exclusions, wires and counts')
PY
fi
