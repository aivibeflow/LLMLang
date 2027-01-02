#!/bin/sh
set -eu

if ! test -f obligations.bpl; then
    exec "$LLMLANG_REAL_BOOGIE" "$@"
fi

digest=$(sha256sum obligations.bpl | cut -d' ' -f1)
base="$LLMLANG_BUDGET_CAPTURE/$digest"
cp obligations.bpl "$base.bpl"
printf '%s\n' "$@" "/rlimit:$LLMLANG_BOOGIE_RESOURCE_CAP" > "$base.args"
status=0
"$LLMLANG_REAL_BOOGIE" "$@" "/rlimit:$LLMLANG_BOOGIE_RESOURCE_CAP" > "$base.stdout" 2> "$base.stderr" || status=$?
printf '%s\n' "$status" > "$base.status"
cat "$base.stdout"
cat "$base.stderr" >&2
exit "$status"
