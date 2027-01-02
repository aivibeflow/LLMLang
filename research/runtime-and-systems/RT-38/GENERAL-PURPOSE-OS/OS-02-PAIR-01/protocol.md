# OS-02-PAIR-01 — Replacement allocation with a live sibling

**Prospective only.** One registered boot requires prior coordinator
authorization of this published commit and tree. No guest execution in
preparation. Existing [OS-02](../README.md#os-02-components-and-resources)
scope, `os-resource-domains/c1`. No criterion closure, PR or normative change.
Preserve wave-3 base `456343066988e71884c622016fc0dac9acfaefbe` and
development commit `c3b3ad94ce9b079079036fe7c668f70fabdb9873`.
The development branch continues this existing assignment during the
[coordination transition](https://github.com/aivibeflow/LLMLang/blob/d66148bd034ab83101346f293d45d986dbb7af26/MULTI-AGENT-DEVELOPMENT.md#6-activation-existing-work-and-exceptions).
This publication alone does not establish journal authorization.

## Decision before observation

Should a service that must admit a one-page replacement while its sibling
stays live use a shared bump-allocated untyped with individual deletion,
or reserve a child untyped per service and revoke its descendants?
The consumer is the next OS-02 service allocator. Admit a policy to the
replacement path only if it serves the replacement in this trace, maintains
the sibling's two addresses and later refills the entire original region.
Report the paired difference as delegated minus central replacement pages,
each zero or one. If just one qualifies, carry only it forward for this
requirement. A tie at one keeps both and favors neither. A tie at zero
requires a different reservation strategy. No comparison is admissible
unless all paired evidence and controls pass. Reject an observed broken
rollback, address contradiction or lost sibling for that path. Missing or
ambiguous evidence, unexpected framework failure, timeout, wrong identity
or accepted mutation makes the comparison inconclusive. Preserve the
actual attempted prefix, including unexpected results. No retry.

[ALLOC-01](../OS-02-ALLOC-01/REPORT.md) retained no transaction rows.
[ALLOC-02](../OS-02-ALLOC-02/protocol.md#development-qualification-and-budget)
retains five successful 32-pair development captures after correction and
a separate eight-pair cut. Its 10,000-pair registered series has no result
here. Both roles used a single task. The [VKA result](../OS-02-VKA/REPORT.md)
showed one sibling lookup after releasing a separate allocation. It did
not force reuse under pressure. This test instead holds one allocman
allocation across both arms. The [pinned kernel](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/src/object/untyped.c#L171-L212)
resets allocation position when no descendants remain. That makes
the lifetime of a sibling relevant to early reuse.

## Exact functional trace and accounting

Use [paired.c](paired.c) with the real VKA installed by upstream sel4test.
One boot is the independent unit, one fixed-order pair. Allocate one 16 KiB
ordinary untyped. Run central first, then delegated on the identical pool
without returning its cookie between arms. Central retypes directly into
child CNodes. Delegated creates two 8 KiB untypeds in parent VKA slots
and copies the corresponding untyped capability into each child. Each
delegated child executes its own retypes. Both use fresh sel4test helper
processes, each with a separate CSpace and VSpace, and communicate by
synchronous endpoint IPC. The parent retains region authority. No mock
allocator, physical mapping, Linux backing file or proxy accounting.

```mermaid
flowchart LR
  B[Sibling holds two frames] --> A[Request three more pages]
  A --> P[Two created and third denied]
  P --> R[Rollback partial service]
  R --> N[New process requests one page]
  N --> S[Release replacement and reread sibling]
  S --> F[Release sibling and refill four original pages]
```

1. Generation 1 takes two 4 KiB frames and waits for a parent message.
   Generation 2 requests three. Require two successful allocations and
   seL4_NotEnoughMemory (10) with zero remaining bytes for the third.
   This is real pool exhaustion after partial construction. Keep successful
   leases pending until the process rereads its addresses and joins.
2. Delete individual child frame caps centrally or revoke the delegated
   region, then clean up generation 2. Open generation 3 in a fresh process
   with one requested page, using the former generation 2 region in the
   delegated arm. Accept either the original third page or the same
   zero-byte capacity error. Record this endpoint before releasing the
   replacement. Empty processes also join and are cleaned up.
3. Require generation 1 to reread both previous addresses after replacement
   cleanup. Retire it, release any parent partition slots and create four
   simultaneous frames from the same root. Require all four original
   physical addresses in order before deleting any refill frame.
   Delete the refill caps and free their VKA slots. Only after the second
   refill and cleanup delete the root cap, return its slot and free its
   cookie once.

Every PAIR record gives arm, generation, operation, source, destination,
status and value. Generation zero denotes the arena. Reserve records size
bits, slot and cookie. Begin and end bind root, slot and cookie. Take,
delete and free bind parent CNode and slot. Partition binds source,
destination and size bits. Open binds process CNode, first reserved slot
and request count. Delegate binds parent region and child untyped slot.
Central and local bind child CNode and target slot, with remaining bytes
on exhaustion. Address and reread bind those slots to child-reported
physical addresses. Pending adds the completion endpoint slot and count.
Join and revoke carry live counts. Cancel identifies the deleted child
slot. Close follows helper cleanup. Refill records page index, reuse the
observed address, and return the original slot and cookie. Void calls
record zero only when they return.

[Ledger](ledger.py) reconstructs the ordered pool, partition and frame
lineage, live child identities, slot reservations and outstanding leases.
At pressure both arms must have four live frames backed by 16 KiB once,
five reserved frame slots across the two children and, only for delegated,
two additional child untyped slots and two parent region slots. A failed
request has no frame. No early accounting credit follows from deleting a
cap. The successful child lookup and subsequent full retype are distinct
checks of availability. All child processes must close before refill.
The parent CSpace itself is pre-existing. Metadata, endpoint and process
construction internals are excluded from the charged pool.

[Audit](audit.py) requires a successful marker stop, exact three-test
framework roster (two framework checks plus DOMAINPAIR0001), matching
identity, complete rows, and rejects old VKA receipts. Apply eleven edits
to copies of actual successful input only. Require rejection of omission,
duplication, reversed cancels, changed policy, false pressure success,
wrong revoke target, wrong owner, changed sibling address, changed reuse
address, changed final cookie and reversed suite verdict. Report both
arms, all failed or missing operations and every control separately.

## Frozen artifacts and commands

Use the [17.0.0 manifest and build](../OS-02-VKA/README.md#development-reproduction)
at /workspace/upstream and the [CPIO and QEMU provisioning](../OS-02-VKA/protocol.md#frozen-inputs-and-preparation).
Kernel 62e345c240a15671484530b4e6e069ce266c28d7, seL4_libs
262a34dcb2f3285be01df9e5404d911132d567a6, sel4test
f27e4f4cdd020ef9b37f15ded76a3b38477761f0. Retain the earlier domain_vka.c
source in the build. From this study directory after the earlier build,
without running that test, use the same compiler and tool paths.

```sh
set -eu
cp paired.c /workspace/upstream/projects/sel4test/apps/sel4test-tests/src/tests/
cd /workspace/upstream/build
cmake -DLibSel4TestPrinterRegex='^DOMAINPAIR0001$' .
ninja -j4
BUNDLE=/workspace/shared/os02-pair-bundle
mkdir "$BUNDLE"
cp -r images "$BUNDLE"
cp apps/sel4test-driver/sel4test-tests/sel4test-tests apps/sel4test-driver/archive.archive.o.cpio simulate kernel/gen_config/kernel/gen_config.h "$BUNDLE"
```

[Digests](pins.json) freeze the prepared bundle, QEMU 10.0.13 and firmware.
[Preparation](prepare.py) passed static checks on these inputs, including
the new selector and both linked call paths, driver offset 560304 and
archive offset 128. The prior driver and saved guest log were rejected
as wrong subjects. No positive runtime result or mutation score yet.

Use a clean detached checkout at independently confirmed approved SHA REV.
Require any applicable journal registration and coordinator approval before
collection. Use Debian 13 x86-64, system Python 3.13, binutils 2.44, at
least 5 GiB available RAM after cgroup limits and 64 MiB free output space.
Use a fresh OUT path. Record all command arguments, exits, elapsed budgets,
preflight, identity, raw stdout, stderr, serial, stop record and SHA-256
digests outside the checkout. Run once from this directory.

```sh
set -eu
BUNDLE=/workspace/shared/os02-pair-bundle
TOOLS=/tmp/tcg
OUT=/workspace/shared/os02-pair-attempt-01
timeout 30 /usr/bin/python3 -B prepare.py "$BUNDLE" "$TOOLS"
timeout 155 /usr/bin/python3 -B collect.py "$BUNDLE" "$TOOLS" "$OUT" "$REV"
timeout 30 /usr/bin/python3 -B audit.py "$OUT" "$REV" "$BUNDLE" "$TOOLS"
```

The unchanged [collector](collect.py) caps the guest at 120 seconds with
three seconds for termination and 8 MiB per output stream. The earlier
single-case collector used about 20 seconds of host budget. This budget
allows additional process work without treating elapsed time as a metric.
One TCG CPU, 3 GiB guest RAM, no NIC, monitor or storage drives.
Trust the pinned implementation, child reporting, emulator, host and
capture. This case cannot establish physical reclamation after allocman
free, zeroing, inter-manager isolation, timing, a general policy ranking
or LLMLang behavior. Fixed order limits causal interpretation. Preserve
all earlier obligations, including broader pressure and sandbox tests.
