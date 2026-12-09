# Nominal owned mappings for an independent worker

**Status** — Non-normative design note for discussion. The names and examples below
are illustrative and require a language decision before use in package source.

**Source baseline** — `ea35105839c01ec8124ed82e82cfee758fdcd5bf`

## Existing rules and the gap

[ADR-065](../adr/065-affine-resource-contracts.md) identifies an affine capability by
resource kind and fresh acquisition identity. An admitted result branch can issue
one owner. A later branch can move it, retain it, consume it, or quarantine it
when its disposition is unknown. The ADR leaves the general contract encoding and
checker open. The current [descriptor encoding](../adr/063-structure-cleanup.md)
stores `resource { field, profile }` on a noncopyable record with a cleanup
operation. Its Linux descriptor profile protects one own `I32` field and checks
the acquisition and release against the selected native contracts.

The approved Linux x86-64 `mmap` contract records the `map_memory` effect and a
successful result with meaning `mapped_address`. It also covers operations such
as fixed-address replacement. An address result has no affine acquisition
identity, owned extent, or initialized kernel TID projection. `AtomicRef<I32>`
supplies a language atomic reference with no kernel clear-TID role. The private
allocator and test-gated descriptor already separate these concerns. The
allocator owns one fresh mapping and prepares the control page. The checker
models the ownership transitions from trusted inputs.
[Syscall records](../packages/syscalls/contract_rules.json) ·
[Private allocator](../src/server/native_thread_start.rs) ·
[Private descriptor](../src/server/native_resource/affine/worker_mapping_descriptor.rs)

## Proposed representation

Use one nominal, move-only `OwnedWorkerMapping<State>` for the fixed independent
Linux x86-64 worker layout. `State` denotes a conceptual checker phase, which can
lower to distinct nominal type identities without adding general state-parameter
syntax. `Prepared` and `Reclaimable` carry the same mapping authority in their
respective phases. `RunningWorker` holds that authority inside the worker scope
and admits only settlement.

| Element | Proposed encoding |
| --- | --- |
| Nominal profile | Candidate `linux_worker_mapping` discriminator within the existing `resource { field, profile }` shape. |
| Backing field | One protected own `U64` field `base`, with `copy_policy: forbidden`. The compiler and declaring runtime control its initialization and disposal. Ordinary code has no writable projection or constructor from an address. |
| Extent and layout | The fixed profile derives `[base, base + 69632)` from its own layout identity. The first 4096 bytes are the guard page, the writable stack runs from offset 4096 to 65536, and the control page starts at offset 65536. The aligned `I32` clear-TID slot is 16 bytes into that page, at offset 65552 from `base`. This first profile needs no author-provided length or slot offset field. |
| Authority | The checker binds the type, target, layout identity, and selected boundary pins to a fresh acquisition at the successful prepare edge. Moving the record preserves that identity even when its native representation contains only the base. Reuse of the same base by a later allocation creates a distinct acquisition. |

Variable extents or relocatable control pages would require an encoding for
dependent extents and projection validity. A general mapping type can remain a
separate decision.

## Issuance and transfer

1. Issue a `Prepared` owner only on a successful edge of the designated runtime
   allocator, selected by exact implementation, required contract, target, and
   trusted boundary identity. The allocator uses fresh private anonymous
   `mmap` with a kernel-chosen address, read/write protection, and the fixed
   extent. It checks a nonzero page-aligned base, overflow-free end, supported
   page geometry, and successful guard-page protection. It initializes stable TLS,
   the typed entry argument, and the exact clear-TID field to zero before
   publishing the owner. If setup fails, the allocator settles its private
   partial owner through the applicable rollback or fail-stop path. Its caller
   receives no prepared authority.
2. The trusted start adapter projects clear-TID only from the exact prepared
   acquisition and for its worker scope. The projection confers the declared
   `CLONE_PARENT_SETTID` publication and `CLONE_CHILD_CLEARTID` clear and wake
   operations, plus the runtime's acquire reads and wait on that slot. It cannot become an escaping pointer or a general mutable atomic
   loan. The start adapter checks the exclusive owner and the exact compatible,
   synchronous System V entry pin before entering the dedicated continuation.
3. A trusted clone failure with no admitted child returns the same `Prepared`
   owner and error, with its acquisition and prepared state preserved. Success
   transfers the owner to `RunningWorker` and invalidates the caller's prepared
   binding. Only a matching kernel-clear observation after successful start,
   together with the worker's separate result publication, permits settlement.
   The start contract must establish that the kernel publishes the expected TID
   before returning success, or has already cleared it after exit. The initial
   zero alone supplies no settlement evidence.
   A result becoming available or a wait waking leaves the stack live while the
   worker still owns it.
4. Settlement returns `Reclaimable` for the same acquisition. A checked release
   takes `Prepared` or `Reclaimable` by value, with no active loan, and calls the
   approved `munmap` on the exact full extent once. Zero consumes the authority.
   For the first profile, propose quarantining an unexpected negative result and
   ending the process through a fail-stop path. An error would carry no usable
   owner back to source or permit a retry based on the address. This policy needs
   ratification before a generated destructor can delegate to release. Scope
   cleanup settles a running worker before it can release the mapping.

The transitions keep one owner through preparation, start, and settlement.
Preparation and terminal release both have an explicit disposition.

```mermaid
stateDiagram-v2
    [*] --> Prepared: checked mapping and control initialization
    [*] --> PrepareFailed: failed preparation after rollback
    PrepareFailed --> [*]
    Prepared --> Prepared: admitted clone failure returns same owner
    Prepared --> RunningWorker: admitted clone success transfers owner
    RunningWorker --> Reclaimable: exact kernel clear and result publication
    Prepared --> Released: checked whole-range release succeeds
    Reclaimable --> Released: checked whole-range release succeeds
    Prepared --> Quarantined: unexpected release error
    Reclaimable --> Quarantined: unexpected release error
    Quarantined --> [*]: proposed fail-stop
    Released --> [*]
```

## LLMLang-shaped cases

The following uses illustrative names for future checked calls. The example stays
inside one worker scope and settles every normal branch.

```text
let mapping = match prepare_worker_mapping(worker_context) {
    Ok(prepared) => prepared,
    Err(error) => return Err(error),
};
match start_worker(mapping, pinned_worker_entry) {
    Ok(worker) => {
        let (result, reclaimable) = join_worker(worker);
        release_worker_mapping(reclaimable);
        return Ok(result);
    },
    Err((prepared, error)) => {
        release_worker_mapping(prepared);
        return Err(error);
    },
}
```

Two refusal cases exercise the boundary.

- `let mapping = OwnedWorkerMapping { base: raw_mmap_result };` fails issuance.
  Even a page-aligned address from an approved `mmap` wrapper supplies only the
  address result. It could come from a different acquisition or layout and
  supplies no checked control-page initialization.
- After `Ok(worker) = start_worker(mapping, pinned_worker_entry)`,
  `release_worker_mapping(mapping)` fails because `mapping` was moved. The
  running handle also fails the release precondition. A copied TID, wakeup,
  or clear observation for another acquisition cannot substitute for settlement
  of this worker.

## Ratification and implementation

**Needs ratification.** Adopt the nominal profile discriminator and its protected
`U64` representation, fixed extent and clear-TID projection, and the private
issuance and settlement interfaces. Approve the dedicated start and clear-TID
assumptions for those interfaces and choose the release error disposition before
requiring implicit disposal. The generic `clone` catalog entry constrains
caller stack and TLS. The independent start needs the dedicated continuation's
own contract. If this encoding becomes part of SPG, version it in the owning
language component. This note assigns no edition, profile default, or public
pthread behavior.

**Implements accepted rules once ratified.** Reuse fresh acquisition identities,
exclusive borrowing and moves, branch-sensitive retained and consumed outcomes,
and checked cleanup and publication from ADR-065, ADR-052 and ADR-053. Pin the
existing records for mapping, protection and release, validate the runtime layout
and slot provenance, and drive both start outcomes through the prepared-worker
guard. Keep the kernel effects at their trusted boundary. Publish the join result
only after settlement. The existing standalone worker driver exercises the
private runtime path, and the test-gated checker exercises model transitions.
These are inputs to a future source-package conformance check. The examples in
this note have not been compiled as LLMLang.
[Ownership](../adr/052-ownership-and-memory-model.md) ·
[Thread lifecycle](../adr/053-threads-coroutines-and-local-storage.md) ·
[Private worker checker](../src/server/native_resource/affine/worker_tid.rs) ·
[Standalone driver](../build/server/tests/native_build_e2e.py) ·
[Libc plan](../../plan-libc.md#4-integrate-posix-thread-adapters)
