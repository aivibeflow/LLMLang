# Linux v6.12 IPv4 loopback comparison for 0008

**The deployment obstacle is resolved for this separate guest only.**
The [current entry decision](implementation-080-entry-matrix.md) stands.
Both MCP stores reproduced the same 11 edges and entry refusal, including
the constructor-only, wrong-role, wrong-contract and renamed-socket controls.
The archived program ran with verification status `unchecked`.

## What changed in the comparison

Two separate output trees from Linux commit
`adc218676eef25575469234709c2d87185ca223a` gave identical selected files,
including these SHA-256 values.

| Input or output | llmlang-loopback-v1 |
| --- | --- |
| .config | `e32330b2901f042c799065315f33659339dfbc213aa0cfb2d1396104630e7200` |
| vmlinux | `54591f2172e5bb927e9dd4f836729381ecf7734106248bf83b3996c41dde4dcf` |
| bzImage | `a8b660709ca747b018ef51223cc7dc86328c32598f553e00ded6b06b5c425a1f` |

The [recipe](../../tools/bootstrap/build_linux_loopback.sh) enables NET,
INET, ELF, initrd and serial console on x86-64 tinyconfig. IPv6, hardware
network drivers, modules and SMP are off. NET builds the loopback device.
The [manifest](implementation-080-loopback.json) pins the source archive,
selected sources and objects, build tools, config, executables, emulator,
firmware, matrix and original main source. For each missing role the checker
matches its archive implementation with the x86-64 syscall table, generated
header, strong text symbol and jump destination in disassembled
`x64_sys_call`. Those checks establish presence in the chosen build.
They do not prove dispatch semantics or all possible returns.

| Missing role | Number | Remaining caller and provider work |
| --- | ---: | --- |
| socket | 41 | Raw result domain, errno, and fresh listener or client on success |
| bind | 49 | Live socket and confined initialized address of the declared length |
| listen | 50 | Successful transition to listening, failure state and effects |
| getsockname | 51 | In/out length, actual initialized prefix, address representation and release |
| connect | 42 | Exact peer input, loan release, blocking and failure state |
| accept | 43 | Paired null outputs here, fresh accepted owner or no acquisition on failure |

The other five matches are the two linux_net helpers plus read, write and
close. The full entry still requires typed control flow, the mutable address
and byte routes, fresh read prefixes, per-return release, distinct live
descriptors and settlement on every exit. A working guest supplies none of
these contracts. The original non-network image still passes its separate
six-stub check. Its receipts and all 602 labeled rows remain unchanged.

## Reproduce

Use the commit tarball from
`https://codeload.github.com/torvalds/linux/tar.gz/adc218676eef25575469234709c2d87185ca223a`.
Run from the repository root with new output directories. The comparison used
Debian amd64 GCC 14.2.0-19, binutils 2.44, flex 2.6.4, bison 3.8.2, m4 1.4.19,
bc 1.07.1, static glibc development files, QEMU system x86 10.0.13 and SeaBIOS
1.16.3. Use the ordinary server test Python environment and Rust 1.85.1.
For unpacked tools set M4 and BISON_PKGDATADIR to the m4 executable and
bison data directory. Supply `--libs` for a private QEMU library directory.

```sh
set -eu
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
server=$PWD/draft/build/server/target/debug/llmlang-server
for store in file sqlite
do
  root="$out/kernel-$store"
  bash tools/bootstrap/build_linux_loopback.sh "$archive" "$root"
  python3 -B tools/bootstrap/check_linux_loopback.py --root "$root" --archive "$archive" \
    --work "$out/replay-$store" --store "$store" --server "$server" \
    --qemu "$qemu" --bios "$bios" --roms "$roms"
done
```

Set `out` to an existing parent, `archive` to the tarball, `qemu` to
qemu-system-x86_64, `bios` to bios-256k.bin and `roms` to the directory
containing linuxboot.bin and linuxboot_dma.bin. Supplying only `--root` and
`--archive` checks build inputs and handlers without booting. The checker
rejected the old profile, wrong archive, changed .config, bzImage, vmlinux,
generated header, socket.c and substituted BIOS in eight separate controls.

## Guest observations

Each replay uses separate current and archive MCP state. The latter imports
the four pinned historical snapshots and builds 0008 at O0 and O3.
[Run identities](implementation-080-loopback-runs.json) record the observed
artifact hashes. Temporary Rust source paths and debug identifiers can vary.
Each replay records fresh binary and initrd hashes in receipt.json and checks
the package pins and full ordered guest markers against the manifest.

QEMU TCG runs with one CPU, no NIC, host mounts or disks.
[Guest PID 1](../../tools/bootstrap/linux_loopback_init.c) observes
EADDRNOTAVAIL while lo is down, raises lo inside the guest, binds an
ephemeral loopback port and observes EADDRINUSE on a duplicate bind.
A four-byte getsockname buffer reports 16 bytes and leaves the 12 sentinel
bytes after the prefix intact. A reported length alone cannot certify
initialization.

Each of four builds returned 0 and echoed all 19 bytes including NUL and
0xff. Each returned 1 with empty output for lo down, descriptor limits
3, 4 and 5, and read-only stdout. That is four successes and 20 expected
failures. The fixture checks exit status and combined output. It does not
infer the failing syscall, cleanup, liveness or general kernel behavior
from those outcomes.
