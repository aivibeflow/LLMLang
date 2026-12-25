#!/bin/sh
set -eu
cd "$(dirname "$0")"
for seed in 37 91; do
    export PYTHONHASHSEED="$seed"
    result=$(timeout 120 python3 -B explore.py)
    printf '%s\n' "$result" | cmp - evidence.json
    timeout 120 python3 -B audit.py
done
