#!/bin/sh
# Optional same-host reproduction. Compile the pinned sources, never run the archive.
set -eu
d=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d)
cd "$tmp"
tar -xJf "$d/raw.tar.xz" O3.rs O3.probe.rs O3 O3.rlib
mv O3.rs package.rs
rustc --edition=2021 --target x86_64-unknown-linux-gnu --crate-name llmlang_native \
  --crate-type rlib -C overflow-checks=yes -C target-cpu=x86-64 -C opt-level=3 \
  --remap-path-prefix="$PWD=/tmp/.tmpDBn3UL" -o program "$PWD/package.rs"
mv program libprogram.rlib
rustc --crate-name observer --edition=2021 -C opt-level=3 --extern llmlang_native=libprogram.rlib \
  --remap-path-prefix="$PWD=/tmp/f80-live" "$PWD/O3.probe.rs" -o observer
sha256sum O3.rlib libprogram.rlib O3 observer
cmp O3 observer
