#!/bin/sh
# Rebuild and replay the serialized Lean declarations in an isolated directory.
set -eu
export PATH="$(dirname "$LEAN"):/usr/bin:/bin"
export LC_ALL=C
export LEAN_PATH="$(mktemp -d)"
cp ../SAT-EXECUTABLE-01/Search.lean CDCL.lean Watches.lean "$LEAN_PATH"
cd "$LEAN_PATH"
test "$(sha256sum "$(command -v leanchecker)" | cut -d' ' -f1)" = 2b2ff08805ace61c935b023f8114ac3f7f1d3bc79cb4e8c47ef7801a5af58798
for module in Search CDCL Watches; do
  "$LEAN" -DwarningAsError=true -o "$module.olean" "$module.lean" > "$module.axioms"
  sha256sum "$module.lean" "$module.olean"
  leanchecker --verbose "$module" 2>&1
  echo "$module replay exit 0"
done
