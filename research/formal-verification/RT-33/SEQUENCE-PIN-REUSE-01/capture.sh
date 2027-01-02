#!/usr/bin/env bash
# Forward each exact solver input line after recording it for this process.
set -o pipefail
tee "$LLMLANG_SEQUENCE_STREAMS/$$.smt2" | "$LLMLANG_SEQUENCE_REAL_Z3" "$@"
