# OS-02-ALLOC-01 — Reclaiming a frame loan on booted PC99

[OS-02](../README.md#os-02-components-and-resources), `os-resource-domains/c1`.
Preregistration on LLMLang baseline `de2c30e9baa2f18c7354aaf31d725217ee84d05b`.
No decision requested. [ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
is proposed. This is an experimental C manager using the generated
libsel4 interface in a guest. It adds no hosted requirement to LLMLang.

> Run identical allocation and teardown traces under both policies.
> Independently reconcile untyped regions, kernel objects, slots, frames
> and outstanding leases after cancellation, quota exhaustion and partial
> construction.

Can an allocator return the complete reservation after a cancelled
frame loan, preserving a sibling frame until its own release? The
[Linux descriptor ledger](../CQ-LEASE-01/REPORT.md) cannot observe
untyped memory or kernel capability slots. Here one initial task
allocates real objects in seL4. The [previous capacity study](../../PC99-TWO-READY-QUEUE-01/REPORT.md)
found no ordinary RAM descriptors at the stock limit of 50. Use its
supported capacity 128 profile, unchanged upstream seL4 17.0.0
`62e345c240a15671484530b4e6e069ce266c28d7`, X64_verified, one core,
fastpath off, non-MCS, no VT-x. Use the [frozen identities](fixture.json).
Require its exact kernel and configuration before boot.

## Mechanism and scope

The [allocator](allocator.c) runs at user privilege from [startup](start.S).
An untyped capability authorizes creation of objects from a region.
A CNode is a capability table. A slot contains at most one capability.
The manager reserves 15 initially empty root slots. It selects the first
ordinary BootInfo region of at least 32 KiB and retypes one 32 KiB pool.
The two policies have the same logical requests and different release
mechanisms. The central manager allocates directly from the pool and
deletes individual capabilities. The hierarchical manager delegates two
16 KiB untyped subregions to roles B and A and revokes descendants
before deleting each region. Both roles run in the same initial task and
capability space. The experiment tests accounting and kernel-enforced
region sizes. It does not test isolation between untrusted managers.

Each generation executes both policies. Odd generations start with
hierarchical allocation, even with central allocation. Use exactly
10,000 generations in one fresh boot. The diagram shows one policy's
ordered transaction. Every edge requires the expected reply.

```mermaid
flowchart TD
  P[Reserve 32 KiB] --> X[Create TCB then try occupied slot]
  X --> R[Roll back and check empty]
  R --> B[Allocate four B frames]
  B --> A[Build A and copy its frame capability]
  A --> Q[Request one extra frame]
  Q --> C[Cancel via individual deletes or subtree revoke]
  C --> S[Check A slots empty and B frame still present]
  S --> T[Release B and check slots]
  T --> F[Retype whole pool and delete both caps]
  F --> Z[Check empty and return credit]
```

1. Create one thread control block (TCB) for A. An endpoint requested
   in its occupied slot must return DeleteFirst. Delete the TCB and
   probe absence before continuing.
2. Allocate B's four consecutive 4 KiB frames. A receives one 4 KiB
   frame, a 4 KiB page table, a 2 KiB TCB, a 64-slot CNode (32 bytes
   each) and a 16-byte endpoint. The 64 empty internal slots belong to
   that CNode. No internal slot receives a capability. All sizes follow
   the pinned X64 constants. Account the five frames once each.
3. Issue a lease by copying the A frame capability into the loan slot,
   identified by policy, generation and owner. Query the physical
   addresses of all frames and the loan via Page_GetAddress. A second
   A frame must fail with NotEnoughMemory and 4,080 bytes left in MR0.
   The failed destination must be empty. B already consumes exactly
   16 KiB, making this the same physical limit for central allocation.
4. Cancel with one outstanding lease. Require all A slots including the
   loan to be empty before settling it. Query B's last frame again.
   Release B and check all B and region slots. Absence uses CNode_Copy
   into the always-empty scratch destination with a required FailedLookup
   from the source. An unexpected success or any other error stops the task.
5. Require successful retyping of the entire pool into one same-size
   untyped child, delete it and the pool, probe both slots and only then
   return 32 KiB credit. This witnesses allocability under seL4's lazy
   reset semantics. It does not require a particular internal free index.

The work area outside the pool includes a fixed 4,880,000-byte receipt
array, 64-byte summary, two 8-byte allocator variables and an 8 KiB
stack. Boot mappings, IPC buffer, libsel4 globals, executable and root
CNode are pre-existing infrastructure. Count live root slots separately
from physical object bytes. A copied capability is an extra slot and
no new frame. There are no mapped loans or asynchronous borrowers.
No claim about concurrent quiescence, confinement, authority transfer
between address spaces, zeroed contents, CPU service, fragmentation
over mixed lifetimes, latency, hardware, LLMLang execution or refinement.
These require separate tests including c2.

## Evidence and decision

[Driver](run.py) uses the prior PC99 media builder, extracts and compares
the kernel and module, boots with Bochs and takes read-only debugger
snapshots at initial entry and the terminal user marker. [Checker](check.py)
independently decodes BootInfo and constructs the slot derivation graph,
physical extents, retype capacity, address sequence, required requests
and replies. It uses no allocator or driver code. The reference allocator
can use the end of live children because this schedule allocates again
only after a full subtree reset or while all prior allocations remain
live. This simplification would be invalid for arbitrary holes.

Each binary row has 61 little-endian 32-bit words. The header gives
generation, policy (0 central, 1 hierarchical), owner, peak outstanding
loan count, exhaustion remainder, event count and seven frame addresses
(B0–3, A, loan, B3). The 48 event words contain, from high to low,
opcode (4 bits), source (4), destination (4), object type (5), size
exponent (4), quantity (3) and returned error (8). Opcodes 1–5 mean
retype, delete, copy, get address and revoke. Source 15 denotes the
selected BootInfo cap. Other slots are relative to the first empty slot
in the order declared in the allocator. Unused event words must be zero.
The eight 64-bit summary fields record source, first slot, completed
rows, failure, reserved bytes, outstanding loans, cumulative credit
and global allocator plus receipt bytes. The checker tests omission,
extra and substituted duplicates, stale revision, wrong image, invalid
slot bounds, changed loan, address, reply, request and residual credit
state (outstanding loans). Require all eleven prescribed rejections.

Accept the bounded accounting prediction only if every ordered row
and both terminal balances match, the exact guest and kernel are bound,
and all negative controls fail for their specified reasons. A confirmed
residual, alias discrepancy, premature credit, wrong error, changed
sibling or inability to reallocate falsifies the prediction. Missing
boot, early stop, truncation, failed integrity check, timeout or checker
disagreement prevents a positive verdict. Keep partial counts and
failure records. No automatic status change. One deterministic boot
is the independent unit. Report paired differences in calls and peak
live slots and totals per arm without population or timing inference.
The checker trusts the pinned executable to record its own calls, the
kernel reply ABI and Bochs debugger. It cannot authenticate fabrication
or directly enumerate private kernel objects.

## Reproduction and budget

Publish the exact protocol SHA on the shared branch and independently
confirm reachability before registered execution. Use a clean detached
checkout there, Debian x86-64, system Python 3.13.5, GCC 14.2.0 and
binutils 2.44. Use absolute paths. SRC is the pinned [seL4 archive](https://codeload.github.com/seL4/seL4/tar.gz/62e345c240a15671484530b4e6e069ce266c28d7).
Extract the [build packages](../../SEL4-X64-BUILD-SCOPE-01/packages.json)
under BUILD and the [boot_tools list](../../SEL4-X64-BOOT-QUALIFICATION-01/packages.json)
plus [Bochs packages](../../SEL4-X64-BOCHS-BOOT-01/packages.json)
under EMU with dpkg-deb -x after SHA-256 verification. No QEMU packages
are needed. Use the [build dependencies](../../RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction).
No network during testing. Set OUT to a new empty external directory.
Run here with Bash. [Preparation](prepare.py) requires the original
configuration and exact kernel. No guest code is run by the host CPU
outside Bochs interpretation.

```bash
set -eu
rev=$(git rev-parse HEAD)
mode=dev
# After publication confirmation only, set mode=registered.
ulimit -v 3145728
timeout 300 /usr/bin/python3 -B prepare.py "$SRC" "$BUILD" "$OUT/work"
timeout 3600 /usr/bin/python3 -B run.py "$mode" "$rev" "$OUT/work" "$EMU" "$OUT/guest"
timeout 120 /usr/bin/python3 -B check.py "$mode" "$rev" "$OUT/guest"
```

One registered preparation (-j2), one boot (256 MiB guest) and one
audit, no retries. Limit each process to 3 GiB virtual memory and
reserve 512 MiB scratch. Observe the wall deadlines above. Preserve
commands, versions, exits, stdout, stderr and elapsed time even on
failure. Preserve guest identity, configuration, debugger script and
logs, BootInfo, state and rows losslessly. Retain the local root ELF
and build for the checker, rebuild from pinned inputs for external
comparison. Keep binaries outside version control and publish binary
receipts as compressed data. Development used two generations including
both orderings, full buffer capacity and separate static compilation
of the registered ELF. Development does not enter the denominators.
