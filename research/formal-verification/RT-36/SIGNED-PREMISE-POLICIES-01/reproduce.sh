#!/bin/sh
set -eu
cd "$(dirname "$0")"
sha256sum -c inputs.sha256
python3 -B audit.py native.json rows.json | cmp totals.json -
out=$(mktemp -d)
echo "Fresh evidence in $out"
timeout 600 python3 -B native.py "$out/native.json"
timeout 600 python3 -B matrix.py "$out/native.json" > "$out/rows.json"
python3 -B audit.py "$out/native.json" "$out/rows.json" > "$out/totals.json"
cmp rows.json "$out/rows.json"
cmp totals.json "$out/totals.json"
cat "$out/totals.json"
