#!/bin/bash
set -eu
cd "$(dirname "$0")"
deps=../../../../../draft/build/server/target/debug/deps
rustc --edition 2021 retention.rs -L dependency="$deps" \
    --extern llmlang_spg="$(echo "$deps"/libllmlang_spg-*.rlib)" \
    --extern serde_json="$(echo "$deps"/libserde_json-*.rlib)" -o "$1"
