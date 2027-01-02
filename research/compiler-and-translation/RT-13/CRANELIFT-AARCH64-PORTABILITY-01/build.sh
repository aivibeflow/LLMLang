#!/bin/sh
set -eu
checkout=$1
tools=$2
guest=$3
std_archive=$4
work=$5
study=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
target=aarch64-unknown-linux-gnu
if [ ! -e "$guest/lib" ]; then
    ln -s usr/lib "$guest/lib"
fi
printf '%s  %s\n' "$(jq -r .sha256 "$study/rust-target.json")" "$std_archive" | sha256sum -c -
mkdir -p "$work/fixture/src" "$work/sysroot/lib/rustlib" "$work/stdlib"
tar -xJf "$std_archive" -C "$work/stdlib"
ln -s "$work/stdlib/rust-std-1.85.1-$target/rust-std-$target/lib/rustlib/$target" "$work/sysroot/lib/rustlib/$target"
cd "$checkout"
pin=$(jq -r .baseline "$study/protocol.json")
src=research/compiler-and-translation/RT-13/cranelift-checked-add
for item in Cargo.toml Cargo.lock; do
    git show "$pin:$src/$item" > "$work/fixture/$item"
done
git show "$pin:$src/src/main.rs" | sed '/^fn main(/,$d' > "$work/fixture/src/main.rs"
cat "$study/guest-main.rs.in" >> "$work/fixture/src/main.rs"
LD_LIBRARY_PATH="$tools/qemu-10.0.13/usr/lib/x86_64-linux-gnu" "$tools/qemu-10.0.13/usr/lib/llvm-19/bin/clang" \
  "--target=$target" "--sysroot=$guest" -nostdlibinc \
  -isystem "$guest/usr/include/aarch64-linux-gnu" -isystem "$guest/usr/include" \
  -std=c17 -O2 -c research/compiler-and-translation/RT-13/MODE-WARM-LOOP-01/driver.c -o "$work/common.o"
export RUSTC="$tools/rust-1.85.1/bin/rustc"
export CARGO_HOME="$tools/cargo-home" CARGO_TARGET_DIR="$work/target"
export CLIF_TOOLS="$tools" CLIF_GUEST="$guest"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS="--sysroot=$work/sysroot -Clinker=$study/guest-link.sh -Clink-arg=$work/common.o --remap-path-prefix=$work=/llmlang/work"
test "$("$RUSTC" --version)" = "rustc $(jq -r .rustc "$study/rust-target.json")"
exec "$tools/rust-1.85.1/bin/cargo" build --offline --locked --release --jobs 2 --target "$target" --manifest-path "$work/fixture/Cargo.toml"
