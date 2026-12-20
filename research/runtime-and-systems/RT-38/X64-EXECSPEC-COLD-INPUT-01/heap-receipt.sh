#!/usr/bin/env bash
# Require one nonempty heap directly under a platform directory.
set -euo pipefail
heaps=${1:?expected fresh user heap directory}
target=${2:?expected session name}
[[ $target == ExecSpec || $target == ASpec ]]
listing=$(mktemp)
trap 'rm -f -- "$listing"' EXIT
find "$heaps" -mindepth 1 -name "$target" -print0 > "$listing"
mapfile -d '' -t matches < "$listing"
((${#matches[@]} == 1)) || { echo "Expected exactly one $target heap" >&2; exit 1; }
file=${matches[0]}
[[ -f $file && ! -L $file && -s $file && ${file#"$heaps/"} =~ ^[^/[:space:]]+/$target$ ]]
# find -exec does not propagate the digest program's failure.
checksum=$(sha256sum -- "$file")
[[ ${checksum:0:64} =~ ^[0-9a-f]{64}$ && ${checksum:64} == "  $file" ]]
printf '%s\n' "$checksum"
