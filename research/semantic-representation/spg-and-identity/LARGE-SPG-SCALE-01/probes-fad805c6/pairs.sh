#!/bin/bash
# Pass absolute paths to A, B, and a fresh measurement directory.
set -eu
cd "$(dirname "$0")"
mkdir -p "$3"
for trial in a1 b1 b2 a2; do
    case "$trial" in
        a*) server=$1 ;;
        b*) server=$2 ;;
    esac
    echo "$trial"
    if ! test -s "$3/$trial.json"; then
        env -u LLMLANG_CERTIFICATE_CVC5 -u LLMLANG_CERTIFICATE_CARCARA \
            python -B ../reachable-1fdbc716/run.py "$server" 100 "$3/$trial.json"
    fi
    if ! test -s "$3/$trial.extra"; then
        python -B extra.py "$server" "$3/$trial.extra"
    fi
done
