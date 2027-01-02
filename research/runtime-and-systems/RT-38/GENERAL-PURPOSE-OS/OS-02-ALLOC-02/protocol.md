# OS-02-ALLOC-02 — Durable paired allocation receipts on PC99 under QEMU TCG

[OS-02](../README.md#os-02-components-and-resources), `os-resource-domains/c1`.
Prospective follow-up to [the Bochs timeout](../OS-02-ALLOC-01/REPORT.md).
LLMLang baseline `e03ce2d8cf60700a76336d3ae284ae295a79ea47`.
No status or normative change. [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
remains proposed. The registered series has not run at this revision.

> Run identical allocation and teardown traces under both policies.
> Independently reconcile untyped regions, kernel objects, slots, frames
> and outstanding leases after cancellation, quota exhaustion and partial
> construction.

## Preserved question and changes

Can both managers reclaim the full 32 KiB reservation after a failed
construction, exhaustion and cancellation of a copied frame capability
while preserving the sibling's last frame until release? Preserve the
[allocator](../OS-02-ALLOC-01/allocator.c), [transaction and accounting rules](../OS-02-ALLOC-01/protocol.md#mechanism-and-scope)
and the exact **10,000 paired generations**, 20,000 rows. Hierarchical
allocation starts odd generations, central starts even ones. The first
uses two 16 KiB child untypeds and subtree revocation. The second uses
individual deletion in one pool. Both roles share a single initial
C task, root CNode and address space. A loan is an outstanding copied
frame capability with no mapping or concurrent borrower.

The prior guest reached entry but no transaction records survived
the one-hour deadline. Merely increasing the deadline leaves the
same observation gap. Two changes apply here.

* Use QEMU 10.0.13 software translation (TCG), one virtual CPU,
  model max, 256 MiB, no network or acceleration device. The
  [prior qualification](../../RT-38-SEL4-X64-BOOT-QUALIFICATION.md)
  found TCG cannot supply process-context identifiers (PCID).
  [Build](build.py) the unchanged upstream seL4 17.0.0 source
  `62e345c240a15671484530b4e6e069ce266c28d7` with the supported
  KernelSupportPCID=OFF setting. Compare all generated kernel settings
  with [capacity 128](../../PC99-TWO-READY-QUEUE-01/raw-observation.json).
  Only SUPPORT_PCID may change. Retain verification-build mode, 16
  domains, non-MCS and disabled fastpath. Verify the [new kernel and
  configuration pins](pins.json). Static compilation reproduced the
  original registered user ELF SHA-256
  `5351e782838a1f52c9ebac09e89e8ac7439c5a076ad5837876dd9fe14fa65b43`.
  The earlier Bochs observations remain separate. There is no PCID-on
  result or speed comparison between emulators.
* [Observe](observe.py) through the child emulator's standard I/O
  debugger channel with virtual execution breakpoints and register
  and memory reads. No guest code, registers or data are patched.
  Stop after the second cycle returns, before the loop comparison.
  Persist the state and both rows together before continuing. Cross
  the next loop head with the pair breakpoint disabled before rearming.
  This prevents another stop at the same instruction being mistaken
  for a completed generation. Reject unexpected indices.

```mermaid
flowchart TD
  B[BootInfo and entry registers] --> P[Stop after two cycle returns]
  P --> F[Append pair and sync file]
  F --> G{More pairs?}
  G -->|Yes| H[Stop at next loop head and rearm]
  H --> P
  G -->|No| T[Terminal marker and balance]
  T --> A[Independent ledger]
  F -. interruption .-> A
  A --> V[Verified prefix and separate completion flag]
```

The ledger can verify a prefix after interruption. Only a valid terminal
record following all pairs can support completion. A partial prefix
never substitutes for unobserved suffixes or another boot.

## Input, observation and audit contract

The registered root ELF has entry 0x400000, loop head 0x402125, return
from the second call at 0x402147 and terminal marker 0x40000c. Verify
with `objdump --disassemble=root_main` and `nm` on the rebuilt ELF.
The 32-generation development ELF uses 0x402122 and 0x402144.
Capture the initial 4 KiB BootInfo page at RDI. For pair g starting
at one, read 64 bytes of state at 0x406000 and 488 bytes at
0x406040 + 488(g−1). Capture state again at the terminal marker.

The stream begins with a 4,284-byte entry record, then 740 bytes per
pair and a 252-byte terminal record. Each contains a little-endian
64-bit monotonic nanosecond offset, the first 148 bytes of QEMU's
x86-64 register reply, the payload above and a 32-byte SHA-256 of
the preceding digest concatenated with this record before its digest.
Seed the chain with the SHA-256 of the exact identity.json bytes.
The observer syncs identity and directories, then each frame before
resuming. The clock starts after reading BootInfo. Differences include
host scheduling, guest execution, debugger work and storage costs.
Use them for capacity planning only.

[Audit](audit.py) uses the [independent reference ledger](../OS-02-ALLOC-01/check.py)
and a separate decoder. It checks the actual profile, subject, entry,
BootInfo slots, physical region, ordered requests, replies, addresses,
generation, loan and resource balances. Check every 244-byte row and
both policy arms before crediting a pair. A record with corruption
or missing bytes stops verification at the previous intact boundary.
Return the verified count, length and digest of the prefix where
available. Missing terminal, trailing data or a nonzero stage exit
prevents a positive verdict even with all 10,000 pairs.

Require all [35 controls](controls.py) to reject as specified, including
torn and whole-frame cuts, a missing terminal, omission, duplication,
wrong identity and denominator, changed control flow, balance, credit,
order, policy, address, request and reply. Semantic edits receive
recomputed chain links to test the ledger directly. A digest alone
cannot identify fabricated evidence. Trust remains in the pinned guest
recording its calls, the upstream ABI, repository build helpers,
emulator, host storage and Python. No kernel-private object census.

A confirmed incorrect reply, premature credit, surviving loan,
inconsistent address or sibling loss falsifies accounting. Treat an
unresolved mismatch, lost evidence or exceeded budget as inconclusive.
Report each policy's complete, missing and failed units separately,
paired call-count and peak-slot differences, and costs including failed
commands. One boot is the independent unit. Do not infer a population
rate, hardware performance, inter-manager confinement, zeroed contents,
LLMLang kernel execution or proof. The separate sandbox and
fragmentation obligations in c2 remain open.

## Development qualification and budget

Run `/usr/bin/python3 -B development.py` to read the [development receipts](development/)
without starting any guest. These are engineering checks outside the
registered denominator. The first prototype used a single step to
rearm. Its eighth stop repeated generation seven and the checker
credits only seven. After the loop-head correction, five separate
32-generation development captures passed the ledger and mutation
suite. A deliberate interruption after eight synced records returned
nonzero and verified exactly eight pairs. The final driver also syncs
the metadata and directories before the first record.

| Development capture | Verified pairs | Entry through last pair interval, ns | Linear estimate for 10,000, seconds |
| --- | ---: | ---: | ---: |
| 2 | 32 | 5,403,257,726 | 1,688.52 |
| 3 | 32 | 1,128,484,138 | 352.65 |
| 4 | 32 | 3,058,594,956 | 955.81 |
| 5 | 32 | 1,008,799,665 | 315.25 |
| [Wrapper](development/e2e/commands.jsonl) | 32 | 814,305,369 | 254.47 |

The interval is the last pair timestamp minus the entry timestamp,
including the first pair and excluding the last sync and terminal
stop. Multiply by 10,000/32. The 3,600-second cap exceeds twice the
slowest linear estimate, leaving room for packaging and startup.
Actual contention or nonlinear cost can exhaust this budget. Only the
registered attempt can establish full coverage.

## One-shot commands

Use a clean detached checkout after independently confirming publication
of the protocol SHA on the shared branch. Debian x86-64, system Python
3.13.5, GCC 14.2 and binutils 2.44. Use absolute paths. Follow the
[original source and build setup](../OS-02-ALLOC-01/protocol.md#reproduction-and-budget)
for SRC, BUILD and GRUB (boot_tools only). Extract the emulator and
emulator_dependencies lists from the [package manifest](../../SEL4-X64-BOOT-QUALIFICATION-01/packages.json)
under TCG after verifying hashes. Add [Debian libslirp0](https://deb.debian.org/debian/pool/main/libs/libslirp/libslirp0_4.8.0-1+deb13u1_amd64.deb)
SHA-256 `6125698173f8be0d0de01ff897a0df3c5e50fb09f70238b26dd6574aaa0934e1`
for the runtime linker. No network is used during testing. OUT must be
a new external path. Execute here with the [one-shot wrapper](trial.py).

```bash
set -eu
rev=$(git rev-parse HEAD)
mode=dev
# Only after publication confirmation, set mode=registered.
/usr/bin/python3 -B trial.py "$mode" "$rev" "$SRC" "$BUILD" "$GRUB" "$TCG" "$OUT"
```

One preparation (-j2, 300 seconds), one registered boot (3,600 seconds),
one audit (120 seconds) and one control suite (300 seconds), no retries.
Require 512 MiB spare disk and 3 GiB available RAM with a 3 GiB virtual
limit per process. Keep preflight, build.json, commands, exits, streams,
serial and QEMU logs, identity and checkpoint bytes losslessly, including
failures. QEMU is terminated by the observer after capture. Preserve
local binaries for inspection outside Git. If capture fails with a stream,
the wrapper runs the prefix audit and returns failure. It skips the
controls on incomplete results. Do not resume or combine attempts.
