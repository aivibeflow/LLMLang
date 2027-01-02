#!/usr/bin/env bash
set -eu
deps=$(dirname "$SERVER")/deps
args=()
for crate in serde serde_json sha2 llmlang_spg tempfile; do
    matches=("$deps/lib$crate-"*.rlib)
    args+=(--extern "$crate=${matches[0]}")
done
rustc --edition 2021 -A dead_code -L "dependency=$deps" "${args[@]}" "$(dirname "$0")/replay.rs" -o "$REPLAY"
