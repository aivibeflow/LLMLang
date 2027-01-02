#!/usr/bin/env bash
# Build against a read-only source snapshot. Never check out or patch the owner branch.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
pin=4a8412d75a43851af5bbcf26f53114dfe1159cf2
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
git -C "$root" archive "$pin" draft/build/library draft/src/library \
    draft/src/server/primitive_contracts.json | tar -x -C "$tmp"
lib=$tmp/draft/build/library
export CARGO_TARGET_DIR="$tmp/target"
cargo build --locked --offline --manifest-path "$lib/Cargo.toml"
debug=$CARGO_TARGET_DIR/debug
deps=$debug/deps
json=("$deps"/libserde_json-*.rlib)
sha=("$deps"/libsha2-*.rlib)
[[ ${#json[@]} == 1 && ${#sha[@]} == 1 ]]
rustc --edition=2021 --test "$here/test.rs" -L "dependency=$deps" \
    --extern "llmlang_spg=$debug/libllmlang_spg.rlib" \
    --extern "serde_json=${json[0]}" --extern "sha2=${sha[0]}" -o "$tmp/check"
"$tmp/check"
