#!/usr/bin/env bash
set -euo pipefail
study_dir=$(pwd -P)
export PATH="$study_dir/python-venv/bin:$study_dir/native-tools/usr/bin:$study_dir/mlton-bin/bin:$PATH"
export LD_LIBRARY_PATH="$study_dir/native-tools/usr/lib/x86_64-linux-gnu"
export USER_HOME="$study_dir/replay-home"
export L4V_ARCH=X64 LC_ALL=C.UTF-8 PYTHONUNBUFFERED=1
unset QUICK_AND_DIRTY AINVS_QUICK_AND_DIRTY CREFINE_QUICK_AND_DIRTY REFINE_QUICK_AND_DIRTY
unset SKIP_AINVS_PROOFS SKIP_DUPLICATED_PROOFS SKIP_REFINE_PROOFS SORRY_BITFIELD_PROOFS SORRY_MODIFIES_PROOFS
unset L4V_FEATURES L4V_PLAT INPUT_NUM_DOMAINS CONFIG TOOLPREFIX CROSS_COMPILER_PREFIX
isabelle="$study_dir/Isabelle/bin/isabelle"
mkdir "$USER_HOME"
user_settings=$("$isabelle" getenv -b ISABELLE_HOME_USER)
user_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS)
system_heaps=$("$isabelle" getenv -b ISABELLE_HEAPS_SYSTEM)
printf 'user_settings=%s\nuser_heaps=%s\nsystem_heaps=%s\n' "$user_settings" "$user_heaps" "$system_heaps"
[[ "$user_settings" = "$USER_HOME/"* && "$user_heaps" = "$user_settings/"* ]]
test -z "$(find "$user_heaps" -type f -print -quit 2>/dev/null)"
mkdir -p "$user_settings/etc"
cat > "$user_settings/etc/preferences" <<'PREFERENCES'
skip_proofs = false
quick_and_dirty = false
document_variants = ""
threads = 2
system_heaps = false
PREFERENCES
for option in skip_proofs quick_and_dirty document_variants threads system_heaps; do
    value=$("$isabelle" options -b -g "$option")
    printf 'effective_%s=<%s>\n' "$option" "$value"
    case "$option" in
        skip_proofs|quick_and_dirty|system_heaps) test "$value" = false;;
        document_variants) test -z "$value";;
        threads) test "$value" = 2;;
    esac
done
sha256sum "$user_settings/etc/preferences"
cd "$study_dir/l4v"
test "$(git rev-parse HEAD)" = 12c300e75bb0ca0c82f76496fafacd7e614c0aba
test "$(git -C ../seL4 rev-parse HEAD)" = 62e345c240a15671484530b4e6e069ce266c28d7
git diff --quiet HEAD
git -C ../seL4 diff --quiet HEAD
status=0
timeout --signal=TERM --kill-after=30s 6h ./run_tests -j1 -f -v --junit-report "$study_dir/junit.xml" \
    ASpec ExecSpec Refine CRefine || status=$?
printf '%s\n' "$status" > "$study_dir/replay.exit"
exit "$status"
