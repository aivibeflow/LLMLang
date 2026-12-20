#!/usr/bin/env bash
set -euo pipefail

status=${1:?expected Isabelle status}
log=${2:?expected Isabelle log}
[[ $status == 1 ]]
grep -Fq 'Failed to finish proof' "$log"
grep -Fq 'LLMLang_Smoke_Invalid.thy' "$log"
grep -Eq '^[*[:space:]]*1\.[[:space:]]+False([[:space:]]|$)' "$log"
