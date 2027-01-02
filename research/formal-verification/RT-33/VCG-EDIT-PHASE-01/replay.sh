#!/bin/sh
# Usage from this directory with a new absolute OUT and provisioned tools
# OUT=/tmp/new-study WHY3_BUNDLE=/tmp/vw WHY3CONFIG=/tmp/vw/w.conf sh replay.sh
# CPython 3.12.14, Rust 1.85.1, Z3 4.13.3, Boogie 3.5.5.0 on PATH.
# Debian trixie packages, archives SHA-256 below. Extract why3 with dpkg-deb -x
# into $WHY3_BUNDLE/root and the other two into $WHY3_BUNDLE/proot.
# why3_1.8.0-2+b1_amd64.deb
# 71089b84b3fdc7f6b83b6f5f43498aa921900ba23374be46f0ffefd2617d30da
# proot_5.1.0-1.3+b1_amd64.deb
# 7ca9260edf1ca6666f9b33e1da551638055934d673117acd135ff5367f420744
# libtalloc2_2.4.3+samba4.22.11+dfsg-0+deb13u2_amd64.deb
# 38f65f4fa59d65979d4471be698d3dc6487ee7fb78e0df1be1b119c03e132da5
set -eu
mkdir "${OUT:?provide a new absolute output directory}"
export CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR
cargo build --offline --locked --manifest-path ../../../../draft/build/server/Cargo.toml --bin llmlang-server --target-dir "$OUT/stock-build"
python3 -B build.py "$OUT/probe"
observer="$OUT/probe/draft/build/server/target/debug/llmlang-server"
for name in stock observer
do
    if [ "$name" = stock ]
    then
        exe="$OUT/stock-build/debug/llmlang-server"
        cpu=1
    else
        exe="$observer"
        cpu=2
    fi
    taskset -c "$cpu" python3 -B run.py "$exe" "$OUT/$name.gz"
    taskset -c "$cpu" python3 -B extra.py "$exe" "$OUT/supplement-$name.gz"
    for route in run extra
    do
        taskset -c "$cpu" python3 -B memory.py "$route" "$exe" "$OUT/pp-$route-$name.gz"
    done
    taskset -c "$cpu" python3 -B split.py "$exe" "$OUT/split-$name.gz"
done
python3 -B spans.py "$OUT/probe"
taskset -c 2 python3 -B split.py "$observer" "$OUT/split-spans.gz"
../WHY3-BOOGIE-ADAPTER-01/why3-debian config detect
taskset -c 3 python3 -B detached.py "$OUT/detached.gz"
taskset -c 3 python3 -B reflect.py "$OUT/reflect.json"
# Keep the archive intact. Read the fresh output through the same checker.
python3 -B - "$OUT" <<'PY'
from pathlib import Path
import audit_edit, audit_loop, sys, contextlib
root = Path(sys.argv[1])
audit_edit.HERE = root
with (root/'phases.csv').open('w') as out, contextlib.redirect_stdout(out):
    audit_edit.main()
for mode in ('stock','observer','spans'):
    audit_loop.audit(audit_edit.load('split-'+mode),mode)
PY
