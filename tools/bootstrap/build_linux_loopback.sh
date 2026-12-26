#!/usr/bin/env bash
# Build an isolated IPv4 loopback comparison image. No host installation.
set -euo pipefail
test "$#" = 2 || { echo 'expected v6.12 commit tar.gz and fresh output directory' >&2; exit 2; }
archive=$(realpath "$1")
mkdir "$2"
cd "$2"
export LC_ALL=C KBUILD_BUILD_TIMESTAMP='2024-11-17 00:00:00 UTC'
export KBUILD_BUILD_USER=llmlang KBUILD_BUILD_HOST=loopback KBUILD_BUILD_VERSION=1 KCONFIG_NOTIMESTAMP=1
echo "8787cc90ca7740ab7c955b6fad83010dc600f14a6d94511b548703e4f0f40caa  $archive" | sha256sum -c -
mkdir src
tar xzf "$archive" --strip-components=1 -C src
make -C src O="$PWD/build" ARCH=x86_64 tinyconfig
src/scripts/config --file build/.config -e 64BIT -e BINFMT_ELF -e BLK_DEV_INITRD \
    -d RANDOMIZE_BASE -d KALLSYMS -d DEBUG_KERNEL -d SECURITY -d AUDIT -d FTRACE \
    -d USERFAULTFD -d IO_URING -d AIO -d SMP -d MODULES -d KPROBES -d X86_X32_ABI -d IA32_EMULATION
src/scripts/config --file build/.config -e NET -e INET -d IPV6 -d NETDEVICES -d NETFILTER -d PACKET -e PRINTK -e TTY -e SERIAL_8250 -e SERIAL_8250_CONSOLE -e SERIAL_EARLYCON -d VT -d UNIX98_PTYS -e FUTEX
make -C src O="$PWD/build" ARCH=x86_64 olddefconfig
echo "e32330b2901f042c799065315f33659339dfbc213aa0cfb2d1396104630e7200  build/.config" | sha256sum -c -
make -C src O="$PWD/build" ARCH=x86_64 -j4 bzImage
echo '54591f2172e5bb927e9dd4f836729381ecf7734106248bf83b3996c41dde4dcf  build/vmlinux
a8b660709ca747b018ef51223cc7dc86328c32598f553e00ded6b06b5c425a1f  build/arch/x86/boot/bzImage' | sha256sum -c -
