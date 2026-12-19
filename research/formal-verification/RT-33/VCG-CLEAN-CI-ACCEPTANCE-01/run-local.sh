#!/usr/bin/env bash
# Reproduce the bounded local pilots using the prepared server and tool binaries.
set -eu

if [ "$#" -ne 1 ]; then
    printf 'Usage: bash %s NEW_CAPTURE_DIRECTORY\n' "$0" >&2
    exit 2
fi

study="$(cd -- "$(dirname -- "$0")" && pwd)"
cd "$study/../../../.."
stage="$(realpath -m -- "$1")"
mkdir "$stage"
mkdir "$stage/path" "$stage/timings" "$stage/timings-retry"
df -B1 --output=avail . > "$stage/workspace-free.txt"
findmnt -no OPTIONS /dev/shm > "$stage/dev-shm-options.txt"
python_exe="$(command -v python3)"
rust_exe="$(command -v rustc)"
strace_exe="$(command -v strace)"
: "${LLMLANG_SERVER_RESEARCH:?set the prepared LLMLang server path}"
: "${Z3:?set the pinned Z3 path}"
: "${BOOGIE:?set the pinned Boogie shim path}"
: "${DOTNET_ROOT:?set the pinned .NET directory}"

for name in sh bash mkdir rm cp chmod tee cat git cc gcc as ld ar readelf objdump nm strip ln objcopy file gcc-ar ranlib
do
    ln -s "$(command -v "$name")" "$stage/path/$name"
done

capture() {
    local label="$1"
    shift
    local rc=0
    "$@" > "$stage/$label.out" 2> "$stage/$label.err" || rc="$?"
    printf '%s\n' "$rc" > "$stage/$label.exit"
}

capture policy env -i "PATH=$stage/path" LC_ALL=C "$python_exe" -B tools/check_required_ci.py
capture catalog env -i "PATH=$stage/path" LC_ALL=C "$python_exe" -B draft/build/server/tests/syscall_coverage.py

pilot_env=(env -i "PATH=$stage/path" LC_ALL=C "Z3=$Z3" "LD_LIBRARY_PATH=${LD_LIBRARY_PATH-}" "RUSTC=$rust_exe")
capture native-retry "${pilot_env[@]}" "LLMLANG_CI_CACHE_JOURNAL=$stage/native-retry.jsonl" \
    "LLMLANG_TIMING_DIR=$stage/timings-retry" "$strace_exe" -f -s 400 -e trace=execve \
    -o "$stage/exec-native-retry.log" "$python_exe" -B draft/build/server/tests/native_build_e2e.py \
    "$LLMLANG_SERVER_RESEARCH" --suite concurrency
capture authoring "${pilot_env[@]}" "LLMLANG_TIMING_DIR=$stage/timings" \
    "$strace_exe" -f -s 400 -e trace=execve -o "$stage/exec-authoring.log" \
    "$python_exe" -B draft/build/server/tests/mcp_e2e.py "$LLMLANG_SERVER_RESEARCH" --suite authoring
capture authoring-matched "${pilot_env[@]}" "BOOGIE=$BOOGIE" "DOTNET_ROOT=$DOTNET_ROOT" \
    "PYTHONPATH=$PWD/draft/build/server/tests" "LLMLANG_SERVER_RESEARCH=$LLMLANG_SERVER_RESEARCH" \
    "LLMLANG_CI_CACHE_JOURNAL=$stage/authoring-matched.jsonl" "$strace_exe" -f -s 400 -e trace=execve \
    -o "$stage/exec-authoring-matched.log" "$python_exe" -B - <<'PY'
import os
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import shutdown_suite_daemons
from verification_reuse_target import check_scalar_verification_reuse

with TemporaryDirectory() as directory:
    try:
        check_scalar_verification_reuse(Path(os.environ["LLMLANG_SERVER_RESEARCH"]), Path(directory))
    finally:
        shutdown_suite_daemons()
PY

"$python_exe" -B "$study/check.py" --local-captures "$stage" --server "$LLMLANG_SERVER_RESEARCH" --output "$stage/local.json"
