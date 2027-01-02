#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
p() { timeout 300 python3 -B "$@"; }
p audit_integration.py run1.jsonl.gz
p variant.py audit_integration run2.jsonl.gz
p check_challenge.py live.gz client
p check_challenge.py original-negative.gz original
p variant.py check_challenge strengthened-negative.gz strong
p controls.py run1.jsonl.gz run2.jsonl.gz
if [[ $# == 1 ]]; then
    export CVC5=$(command -v "${CVC5:-cvc5}")
    test -x "$CVC5"
    out=$1
    mkdir -p "$out"
    p collect.py "$out/run1.gz"
    p audit_integration.py "$out/run1.gz"
    p variant.py collect "$out/run2.gz"
    p variant.py audit_integration "$out/run2.gz"
    p live.py "$out/live.gz"
    p check_challenge.py "$out/live.gz" client
    p challenge.py "$out/original.gz"
    p check_challenge.py "$out/original.gz" original
    p variant.py challenge "$out/strong.gz"
    p variant.py check_challenge "$out/strong.gz" strong
fi
