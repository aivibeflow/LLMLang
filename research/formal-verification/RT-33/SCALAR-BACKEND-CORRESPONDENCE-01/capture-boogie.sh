#!/bin/sh
set -eu
if test -f obligations.bpl; then
    digest=$(sha256sum obligations.bpl | cut -d' ' -f1)
    cp obligations.bpl "$LLMLANG_BPL_CAPTURE/$digest.bpl"
fi
exec "$LLMLANG_REAL_BOOGIE" "$@"
