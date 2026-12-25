#!/bin/bash
# Usage: pairs.sh baseline candidate baseline-index candidate-index package output
# All arguments are absolute paths. Each completed trial is restartable.
set -eu
cd "$(dirname "$0")"
mkdir -p "$6"
for id in a1 b1 b2 a2 a3 b3; do
    case "$id" in
        a*) server=$1 ;;
        b*) server=$2 ;;
    esac
    if ! test -s "$6/$id.json"; then
        echo "$id"
        python -B run.py "$server" 100 "$6/$id.json"
    fi
done
for id in a1 b1 b2 a2 a3 b3; do
    case "$id" in
        a*) index=$3 ;;
        b*) index=$4 ;;
    esac
    for control in named semantic; do
        "$index" "$5" "$control" > "$6/$id.$control"
    done
done
