#!/bin/sh
set -eu
cd "$(dirname "$0")"
lean=${LEAN_436:-lean}
out=$(mktemp -d)
trap 'rm -f "$out"/*.olean "$out/receipt.txt"; rmdir "$out"' EXIT
export LEAN_PATH="$out"
{
  "$lean" --version
  sha256sum protocol.json extension.json Join.lean Profiles.lean Interface.lean
  for module in Join Profiles Interface; do
    timeout 180 "$lean" -DwarningAsError=true -o "$out/$module.olean" "$module.lean" || { cat "$out/receipt.txt"; exit 1; }
  done
} > "$out/receipt.txt"
cat "$out/receipt.txt"
cmp receipt.txt "$out/receipt.txt"
