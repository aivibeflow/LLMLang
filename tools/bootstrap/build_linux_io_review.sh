#!/usr/bin/env bash
# Build the comparison image only. Never boot it or install it on the host.
set -euo pipefail
test "$#" = 2 || { echo 'expected v6.12 commit tar.gz and fresh output directory' >&2; exit 2; }
archive=$(realpath "$1")
mkdir "$2"
cd "$2"
export LC_ALL=C KBUILD_BUILD_TIMESTAMP='2024-11-17 00:00:00 UTC'
export KBUILD_BUILD_USER=llmlang KBUILD_BUILD_HOST=io KBUILD_BUILD_VERSION=1 KCONFIG_NOTIMESTAMP=1
echo "8787cc90ca7740ab7c955b6fad83010dc600f14a6d94511b548703e4f0f40caa  $archive" | sha256sum -c -
mkdir src
tar xzf "$archive" --strip-components=1 -C src
make -C src O="$PWD/build" ARCH=x86_64 tinyconfig
src/scripts/config --file build/.config -e 64BIT -e BINFMT_ELF -e BLK_DEV_INITRD \
    -d RANDOMIZE_BASE -d KALLSYMS -d DEBUG_KERNEL -d SECURITY -d AUDIT -d FTRACE \
    -d USERFAULTFD -d IO_URING -d AIO -d SMP -d MODULES -d KPROBES -d X86_X32_ABI -d IA32_EMULATION
make -C src O="$PWD/build" ARCH=x86_64 olddefconfig
echo 'c5ddc841f60a52b9facfccc91adbc6d0bd9140b7963aeb8a0833ef7e4c3ce497  build/.config' | sha256sum -c -
make -C src O="$PWD/build" ARCH=x86_64 -j3 vmlinux
echo '6cb2774eb586283e7c15db8747dc49e4b56e431d3cbe32aedd80d529ad6b05fe  build/vmlinux' | sha256sum -c -
make -C src O="$PWD/build" ARCH=x86_64 -j3 bzImage
echo '3b8cb71caf642d7d254e4fb0ceb4138452dbda98e8fa20263dd6b73dc877bc92  build/arch/x86/boot/bzImage' | sha256sum -c -
