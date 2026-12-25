#!/bin/sh
# Debian proot filesystem view for this cloud layout
set -eu
w=/workspace
t=$w/.llmlang-tools
empty=$(mktemp -d)
trap 'rmdir "$empty"' EXIT
env -i HOME="$empty" PATH="$w/.llmlang-venv/bin:/usr/bin:/bin" \
  PROOT_NO_SECCOMP=1 LD_LIBRARY_PATH="$w/proot/usr/lib/x86_64-linux-gnu" \
  "$w/proot/usr/bin/proot" -b "$empty:$t/boogie" -b "$empty:$t/dotnet-8" \
  -b "$empty:$w/why" -b "$empty:/usr/lib/jvm" \
  python3 -B ordinary.py "$1" "$2" "$t/debian/usr/bin/z3" \
  "$t/cvc5/cvc5-Linux-x86_64-static/bin/cvc5" "$w/carcara"
