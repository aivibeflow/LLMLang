#!/usr/bin/env bash
set -euo pipefail
study_dir=$(pwd -P)
export USER_HOME="$study_dir/replay-home" L4V_ARCH=X64
isabelle="$study_dir/Isabelle/bin/isabelle"
test "$("$isabelle" options -b -g skip_proofs)" = false
test "$("$isabelle" options -b -g quick_and_dirty)" = false
test -s replay-home/.isabelle/heaps/polyml-5.9.2_x86_64_32-linux/Refine
sha256sum replay-home/.isabelle/heaps/polyml-5.9.2_x86_64_32-linux/Refine
status=0
timeout --signal=TERM --kill-after=20s 4m "$isabelle" build -v -j 1 -d l4v -d design-witness RT38_Design_Witness \
    > design-witness.log 2>&1 || status=$?
printf '%s\n' "$status" > design-witness.exit
test "$status" -eq 0
"$isabelle" export -n -d l4v -d design-witness -O design-witness-exports \
    -x '*:rt38/**' RT38_Design_Witness > design-witness-export.log 2>&1
find design-witness-exports -type f -print
