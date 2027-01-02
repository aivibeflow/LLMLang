#!/bin/bash
set -eu
cd "$(dirname "$0")"
out=$(mktemp -d)
for level in 0 3; do
    rustc --edition=2021 --test --cfg llmlang_managed_read_fixture -C opt-level="$level" probe.rs -o "$out/test"
    echo "OPT $level"
    timeout 30 "$out/test" --exact resumed --nocapture --test-threads=1 --quiet
done
