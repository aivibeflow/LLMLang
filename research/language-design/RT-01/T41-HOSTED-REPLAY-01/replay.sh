#!/usr/bin/env bash
set -euo pipefail

lean=$(realpath "$1")
out=$(realpath -m "$2")
repo=$(git rev-parse --show-toplevel)
study="$repo/research/language-design/RT-01/T41-BINARY-ARITHMETIC-PATHS-01"
mkdir -p "$out"
git -C "$repo" rev-parse HEAD > "$out/checkout.txt"
"$lean" --version > "$out/lean-version.txt"
python3 --version > "$out/python-version.txt"

for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$repo" "$out/Captured-$seed.lean" \
        > "$out/replay-$seed.json"
    cmp "$study/Captured.lean" "$out/Captured-$seed.lean"
    PYTHONHASHSEED=$seed python3 -B "$study/replay_lean.py" "$repo" "$lean" \
        "$out/Captured-$seed.lean" "$out/replay-$seed.json" > "$out/lean-$seed.json"
    python3 -B "$study/../T41-HOSTED-REPLAY-01/verify_hosted.py" --compare "$out/replay-$seed.json" "$out/lean-$seed.json"
done

scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
printf '%s\n' '-- deliberately changed byte-derived input' > "$scratch/changed.lean"
printf '%s\n' '#!/bin/sh' 'exit 87' > "$scratch/changed-checker"
chmod 700 "$scratch/changed-checker"

check_rejection() {
    local checker=$1 input=$2 predicate=$3
    if PYTHONHASHSEED=37 python3 -B "$study/replay_lean.py" "$repo" "$checker" \
        "$input" "$out/replay-37.json" > "$scratch/stdout" 2> "$scratch/stderr"; then
        echo "Changed proof input was accepted" >&2
        return 1
    fi
    test ! -s "$scratch/stdout"
    grep -Fq "$predicate" "$scratch/stderr"
    grep -Fxq 'AssertionError' "$scratch/stderr"
}

check_rejection "$lean" "$scratch/changed.lean" 'assert digest(generated) == expected["lean_fixture_sha256"]'
check_rejection "$scratch/changed-checker" "$out/Captured-37.lean" 'assert digest(args.lean.read_bytes()) == LEAN_FINGERPRINT'
printf '%s\n' 'changed Lean input: refused identity mismatch' 'changed checker: refused identity mismatch' \
    > "$out/identity-controls.txt"
