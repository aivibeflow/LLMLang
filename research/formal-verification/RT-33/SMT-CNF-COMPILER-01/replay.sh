#!/bin/sh
set -eu
cd "$(dirname "$0")"
export LEAN="${LEAN:-/workspace/.llmlang-tools/elan/toolchains/leanprover--lean4---v4.36.0/bin/lean}"
out=$(mktemp -d)
for seed in 37 91; do
  export PYTHONHASHSEED=$seed
  /usr/bin/python3 -B check.py > "$out/$seed.json"
  /usr/bin/python3 -B audit.py "$out/$seed.json"
  cmp raw.json "$out/$seed.json"
done
