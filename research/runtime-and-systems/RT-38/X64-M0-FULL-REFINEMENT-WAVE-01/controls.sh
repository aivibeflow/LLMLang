#!/usr/bin/env bash
set -euo pipefail
study_dir=$(pwd -P)
isabelle="$study_dir/Isabelle/bin/isabelle"
for side in positive negative; do
    export USER_HOME="$study_dir/control-$side-home${CONTROL_RUN_SUFFIX:-}"
    fixture="$study_dir/control-$side${CONTROL_RUN_SUFFIX:-}"
    mkdir "$USER_HOME" "$fixture"
    case "$side" in
        positive) proposition=True;;
        negative) proposition=False;;
    esac
    printf 'session RT38_%s = HOL +\n  theories Control\n' "$side" > "$fixture/ROOT"
    printf 'theory Control imports Main begin\nlemma rt38_%s: %s by simp\nend\n' \
        "$side" "$proposition" > "$fixture/Control.thy"
    for option in skip_proofs quick_and_dirty; do
        value=$("$isabelle" options -b -g "$option")
        printf '%s=%s\n' "$option" "$value"
        test "$value" = false
    done
    status=0
    timeout 300 "$isabelle" build -b -v -j 1 -o threads=2 -o system_heaps=false \
        -o skip_proofs=false -o quick_and_dirty=false -d "$fixture" "RT38_$side" \
        > "$study_dir/control-$side.log" 2>&1 || status=$?
    printf 'control_%s_exit=%s\n' "$side" "$status"
    if [[ $side = positive ]]; then
        test "$status" -eq 0
        rg -Fq "Finished RT38_positive (" "$study_dir/control-positive.log"
    else
        test "$status" -ne 0 && test "$status" -ne 124
        rg -iq 'Failed to apply (initial )?proof method' "$study_dir/control-negative.log"
        rg -iq "^\*\*\* +1\. False$" "$study_dir/control-negative.log"
    fi
done
