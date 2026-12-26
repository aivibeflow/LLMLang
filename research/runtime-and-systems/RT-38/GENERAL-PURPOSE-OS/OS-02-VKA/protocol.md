# OS-02 VKA prospective PC99 functional check

Await coordinator authorization. No guest execution at publication.
Development commit db46d377b56418206ae9156fd65ffb6c52e49e87 on
3ea0cc1181545f2a4d770d5d7ec8cc3eccb81a89.
[Implementation, prior evidence and scope](README.md). This is an integration
prerequisite for os-resource-domains/c1 and c2. Neither criterion closes here.

## Question and decision

Can the pinned sel4test allocman/VKA path expose a complete lease lifetime
for each of two distinct process CSpaces, including successful inspection
in the surviving sibling after cancellation and cleanup of the first?
Admit this mechanism for further paired allocator work only if the one
planned boot satisfies every check below. A witnessed allocation, lookup,
release or balance contradiction rejects this implementation for the
observed path. Missing evidence, bad identity, framework failure, incomplete
capture or an accepted negative control leaves validation inconclusive.
Preserve all failures. No retry or replacement unit.

## Frozen inputs and preparation

Use the exact [manifest and build](README.md#development-reproduction)
in /workspace/upstream. CPIO was missing at initial configuration. Extract
[Debian cpio](https://deb.debian.org/debian/pool/main/c/cpio/cpio_2.15+dfsg-2_amd64.deb)
SHA-256 d8faece250bcf72e91ac15a5fef198be173af18c9f48bae257e7ee937fbc6cdc
locally with dpkg-deb -x and add its usr/bin to PATH. In build run
`cmake -Ucpio_reproducible_flag .` then `ninja -j4`. Confirm the reproducible
flag passes. Copy images/, simulate, kernel/gen_config/kernel/gen_config.h,
apps/sel4test-driver/archive.archive.o.cpio and
apps/sel4test-driver/sel4test-tests/sel4test-tests into BUNDLE, keeping
images/ and using basenames for the other files. The prepared bundle
is /workspace/shared/os02-dev. Stop if any [digest](pins.json) differs.
Extract the [emulator and emulator_dependencies](../../SEL4-X64-BOOT-QUALIFICATION-01/packages.json)
plus [libslirp0](../OS-02-ALLOC-02/protocol.md#one-shot-commands)
from that protocol's Debian URL with SHA-256
6125698173f8be0d0de01ff897a0df3c5e50fb09f70238b26dd6574aaa0934e1
into TOOLS after verifying package hashes. No installation on the host.
[Preflight](prepare.py) checks byte containment at driver offset 560304
and CPIO offset 128, static call sites, QEMU version, image, firmware and
tool identities. Only preflight and static checks have run.

## One authorized attempt

First confirm the published revision and tree independently and obtain
coordinator approval for that exact pair. Use a clean detached checkout
at that revision. Set REV to its full approved SHA. From this directory
on Debian 13 x86-64 with system Python 3.13, binutils 2.44, at least
5 GiB available RAM and 64 MiB free output space, use a fresh OUT path.
Preparation and checks each have 30 seconds. The guest has 120 seconds
plus up to three seconds to terminate. QEMU 10.0.13 runs one TCG CPU,
3 GiB guest RAM and the generated simulator CPU options. No network,
storage drives, monitor or hardware acceleration. Each output stream
has an 8 MiB ceiling. The full argv and environment are in prepare.py.

```sh
set -eu
BUNDLE=/workspace/shared/os02-dev
TOOLS=/tmp/tcg
OUT=/workspace/shared/os02-vka-attempt-01
timeout 30 /usr/bin/python3 -B prepare.py "$BUNDLE" "$TOOLS"
timeout 155 /usr/bin/python3 -B collect.py "$BUNDLE" "$TOOLS" "$OUT" "$REV"
timeout 30 /usr/bin/python3 -B audit.py "$OUT" "$REV" "$BUNDLE" "$TOOLS"
```

Preserve raw serial and standard error, identity, stop record, command
outputs and exits including failures and their SHA-256 values outside
the checkout. [Collector](collect.py) writes serial directly to disk,
syncs at roughly 100 ms intervals and requests termination at the success
marker or deadline. Retain interrupted prefixes without credit for success.
No guest timing inference.

## Independent checks

[Audit](audit.py) recomputes command identity and requires marker stop,
normal exit or requested termination, the exact driver roster including
its two framework checks and a three-pass, zero-disabled summary.
[Ledger](check.py) requires exactly 26 successful events between the
named case and the closing framework check. For each process require
allocate, slot, retype, address and lend, then the second pending event.
At this point both loans must be live, with distinct aligned frame
addresses and six distinct parent slots for children, untypeds and frames.
For process one require cancel, delete frame, return frame slot, delete
untyped, return untyped slot, return cookie and helper cleanup. Require
the second process to inspect successfully before its identical release
sequence. Independently derive each post-event charge from the operations.
Require stable roots, slots, cookies and addresses once assigned, with
zero final tracked balances. Reject all six edits on copies of actual
receipts only, covering omission, duplication, release order, altered
charge, substituted child and reversed suite result.

This checks the producer against the prescribed ledger and child lookup.
It trusts the guest, helper implementation, host and serial transport.
A void allocator return is not independent physical reclamation evidence.
Only one helper executes borrower code. No comparison of allocator policies,
pressure, isolation, replacement, physical performance or LLMLang claims.
