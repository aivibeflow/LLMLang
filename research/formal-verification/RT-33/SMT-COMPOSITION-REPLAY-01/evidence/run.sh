set -euo pipefail
out=/workspace/c4-out
cd /workspace/c4-pin
export RUSTUP_HOME=/workspace/tooling/rust CARGO_HOME=/workspace/tooling/cargo PATH=/workspace/tooling/cargo/bin:/workspace/tooling/py/bin:$PATH CARGO_TARGET_DIR="$out/target" CARGO_PROFILE_DEV_DEBUG=0 PYTHONDONTWRITEBYTECODE=1
unset Z3 PYTHONOPTIMIZE PYTHONPATH
study=research/formal-verification/RT-33/SMT-COMPOSITION-REPLAY-01
date -u
git log -1 --format='%H %T %P'
git status -sb
test "$(git rev-parse HEAD)" = 2fc57ba82fcdae85c15de49a04a18c64f70fc4a2
test "$(git rev-parse HEAD^{tree})" = 2a271dc326121083c63fdfa373bb5a9e7250f3d0
test -z "$(git status --porcelain)"
test -z "$(git branch --show-current)"
test ! -e "$CARGO_TARGET_DIR"
uname -sm
rustc -Vv
cargo -V
python3 -V
z3 -version
test "$(uname -sm)" = "Linux x86_64"
[[ "$(rustc -V)" == "rustc 1.85.1 "* ]]
[[ "$(cargo -V)" == "cargo 1.85.1 "* ]]
[[ "$(z3 -version)" == "Z3 version 4.13.3 "* ]]
sha256sum "$(rustup which rustc)" "$(rustup which cargo)" "$(which python3)" "$(which z3)" draft/build/server/{Cargo.toml,Cargo.lock} draft/src/server/{state_solver.rs,state_solver/composition_model.rs} "$study"/{audit.py,exercise.py,protocol.md} "$study"/../SMT-SHARED-STATE-COMBINATION-01/{check.py,protocol.json,bodies.json} draft/build/server/tests/{mcp_e2e.py,associated_operations_target.py}
grep -A2 'cases =\|for relation in' "$study/exercise.py"
function record_step() {
    label=$1
    shift
    echo "$label $*"
    start=$(date +%s%N)
    status=0
    "$@" >"$out/$label.log" 2>&1 || status=$?
    echo "$label exit=$status elapsed_ns=$(($(date +%s%N)-start))"
    return "$status"
}
record_step build timeout 600 cargo build --locked --offline -j 3 --manifest-path draft/build/server/Cargo.toml --features checked-state-composition --bin llmlang-server
exe="$CARGO_TARGET_DIR/debug/llmlang-server"
sha256sum "$exe" | tee "$out/binary.sha256"
record_step collect timeout 180 python3 "$study/exercise.py" "$exe" "$out/raw" --prospective
sha256sum "$exe"
sha256sum -c "$out/binary.sha256"
record_step audit timeout 30 python3 "$study/audit.py" "$out/raw"
git status -sb
date -u
