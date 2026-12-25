#!/bin/sh
# Run from this directory with an empty, absolute OUT and detached IMPL.
set -eu
: "${IMPL:?path of implementation checkout}" "${OUT:?absolute fresh directory}"
mkdir "$OUT"
test "$(git -C "$IMPL" rev-parse HEAD)" = 847e5623efc607f5dd52b983de9e5094a5a744e1
test -z "$(git -C "$IMPL" status --porcelain -- draft)"
export CARGO_PROFILE_DEV_DEBUG=0
if test -z "${EXE:-}"
then
    export CARGO_TARGET_DIR="$OUT/build"
    cargo build --locked --offline --manifest-path ../../../../draft/build/server/Cargo.toml --bin llmlang-server
    cp "$OUT/build/debug/llmlang-server" "$OUT/research"
    cargo build --locked --offline --manifest-path "$IMPL/draft/build/server/Cargo.toml" --bin llmlang-server
    cp "$OUT/build/debug/llmlang-server" "$OUT/default"
    cargo build --locked --offline --manifest-path "$IMPL/draft/build/server/Cargo.toml" --bin llmlang-server --features unified-conformance
    EXE="$OUT/build/debug/llmlang-server"
    DEFAULT="$OUT/default"
    BASE="$OUT/research"
fi
python3 -B gates.py "$IMPL" "$EXE" "$OUT/gates.gz" "$BASE" "$DEFAULT"
python3 -B run.py "$IMPL" "$EXE" "$OUT/primary.gz"
python3 -B paired.py "$IMPL" "$EXE" "$OUT/paired.gz"
for file in boundary repeated
do
    python3 -B boundary.py "$IMPL" "$EXE" "$OUT/$file.gz"
done
python3 -B audit.py "$OUT" >"$OUT/edges.txt"
cmp edges.txt "$OUT/edges.txt"
