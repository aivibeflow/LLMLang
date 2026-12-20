#!/bin/sh
set -eu
clang="$CLIF_TOOLS/qemu-10.0.13/usr/lib/llvm-19/bin/clang"
lld="$CLIF_TOOLS/llvm-19/usr/lib/llvm-19/bin/ld.lld"
lib="$CLIF_GUEST/usr/lib/aarch64-linux-gnu"
export LD_LIBRARY_PATH="$CLIF_TOOLS/qemu-10.0.13/usr/lib/x86_64-linux-gnu"
exec "$clang" "--target=aarch64-unknown-linux-gnu" "--sysroot=$CLIF_GUEST" \
    "--gcc-toolchain=$CLIF_GUEST/usr" "--ld-path=$lld" "-L$lib" \
    "-Wl,-rpath-link,$lib" "$@"
