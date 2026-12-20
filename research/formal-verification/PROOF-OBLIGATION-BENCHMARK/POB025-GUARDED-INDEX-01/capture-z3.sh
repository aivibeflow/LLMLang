#!/usr/bin/env bash
# Preserve the exact direct solver input while forwarding the stream.
set -o pipefail
tee "$LLMLANG_Z3_CAPTURE/query.$$.smt2" | "$LLMLANG_REAL_Z3" "$@"
