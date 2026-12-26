# Decision proposal for owned bootstrap byte buffers

**Draft for owner review only.** This proposes no change to an accepted ADR,
provider, emitter or gate. The [counted host](README.md) explicitly leaves
owned storage open. Its [header](counted_host.h) supplies no allocator.

## Decision requested

Approve or reject a **fallible, provider-owned byte buffer** shared at the
semantic level by the C11 and Rust bootstrap routes. Decide whether to
authorize new fallible source interfaces and repin affected callers, or
retain the selected fatal reservation semantics and require both backends
to preserve them. Also decide whether the proposed move, failure and release
rules below should govern a private bootstrap interface. Concrete provider
selection, resource bounds and ABI approval would remain separate decisions.

## Why this matters on the maintained path

At `ceca5ef01e905694f9b71ab4eda70a60c3fb6c59`, the [selected path](../c11-operands-diagnostic.json)
runs from `main` through `project_call` to `call_operands`. The [compiler publication](../../../draft/build/server/tests/fixtures/compiler_publication.json)
selects `project_call` implementation
`463cd47a290b3f657aa697aee265e5895444e0c08e374afdc8bf074c36e9843f`.
Its typed body has nine copy sites and seven extensions. Eight rejection
paths return an empty vector. The construction path copies the header once
and appends seven times. These are static counts across branches.

| Selected [stdlib](../../../draft/packages/profiles/linux-framing/stdlib) interface | Implementation | Required contract |
| --- | --- | --- |
| `stdlib.to_vec` | `2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628` | `77536620875eca013366ee649bb4c55271bd8163ed4702e774a018146adb940f` |
| `stdlib.extend_from_slice` | `9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc` | `c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c` |

The copy uses [fatal `allocation::values`](../../../draft/adr/implementation-073-075-sequences-loop-family.md)
and traps on a rejected push. Extension calls `vector::reserve` before
cloning. Neither signature exposes recoverable denial. The ordinary
compiler's emitted Rust instead maps each helper failure to
`AllocationDenied`. Its [Rust helper](../../../draft/src/server/bootstrap_vector_runtime.rs)
uses `try_reserve_exact` before extending. Successful byte comparisons
cannot settle this difference. No C allocator or release provider occurs
among the 49 selected bindings.

To audit the retained evidence, resolve both package references in the
[maintained package](../../../draft/packages/bootstrap_rust_compiller/README.md)
against the selected bindings and compare their contracts above. Inspect
the [ledger's missing provider results](../../../draft/build/server/tests/current_compiler_proofs_e2e.py#L374-L430).
The local emission query
`a0d166d8b95ec64b5775aab6b546bbd8611525a154a87f12bf728812d80b875f`
covers the fourteen-field step and requested LSC writes. It establishes
neither allocation nor transfer. Use the [member extraction rule](../../../draft/build/server/tests/current_compiler_emission.py#L50-L77)
and [sealed hashes](../../../draft/build/server/tests/fixtures/compiler_selfbuild.json)
to identify the emitted Rust member with SHA-256
`c94ca23a35f604d62aaa166471c80d7766fee21fa430373f204844ddeb8db159`.

## Proposed contract if the fallible option is chosen

- An explicit provider context supplies empty creation, fallible reserve,
  scoped read and exclusive write access, prefix commit and consuming
  release. An opaque owner identifies its provider instance and live
  allocation. Empty success carries zero initialized bytes. No allocator
  call or non-null address is required for zero capacity.
- Check length plus additional bytes against arithmetic, target and provider
  limits before mutation. Denial or overflow leaves the owner, initialized
  prefix and capacity unchanged. Successful relocation preserves the prefix,
  invalidates old addresses and retires replaced storage exactly once.
  No live view may span growth, move or release.
- Only bytes below length are readable. Write the disjoint source into
  reserved tail storage, then commit the initialized length. Capacity
  remains at least length. A failed operation exposes no partial result.
- Return a distinct success or error tag. Success moves the owner into
  a vacant result slot and invalidates the local owner. Error leaves the
  slot vacant and releases all live locals. The final owner releases
  exactly once through the originating provider. Reject stale, duplicate
  and foreign releases. Specify an infallible release for a valid owner
  or defer providers unable to guarantee it.

A provider interface permits hosted and future freestanding implementations
to establish these obligations independently. A caller-supplied bounded
destination would instead require a size bound and a different return and
lifetime contract. No heap, arena, growth strategy or OS service is assumed.
[ADR 016](../../../draft/adr/016-compiler-bootstrap.md) and
[ADR 076](../../../draft/adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile)
require independent admission of the same source under both member profiles
and their common allowlist, including signed and unsigned 64-bit integers.
Allocator bindings require separate checks. Validate each target's widths,
layout, calling convention, allocator pairing and borrow lifetimes under
[ADR 019](../../../draft/adr/019-bidirectional-native-library-abi.md) and
[ADR 052](../../../draft/adr/052-ownership-and-memory-model.md).

## Proposed acceptance evidence

1. Pin exact source, interface, implementation, contract, target, runtime
   and allocator identities. Require new applicable behavioral evidence
   for any changed edges. Refuse missing or substituted providers before
   emission. Independently check length arithmetic, prefix preservation
   and the owner state on every returning path.
2. Use the [real fourteen-field oracle](../../../draft/build/server/tests/fixtures/compiler_emission_oracle.rs#L110-L146)
   in both row orders with all operator and operand combinations. Compare
   complete LSC bytes, malformed-input empty success and error tags in
   freshly linked C11 and Rust at O0 and O3. Retain exact sources and
   ordered link inputs.
3. Under a provider that can force growth, deny initial allocation and
   each of the seven extensions separately. Check prefix preservation
   before cleanup, no escaped result, every retirement and final release,
   and zero live owners after repeated calls. Separately check no-growth
   appends, relocation, overflow, and wrong-provider or stale releases.
   For a fatal policy, require the specified termination observation
   instead of a recoverable result.

These are proposed checks only. The [historical qualification blocker](../c11-qualification.md)
and all existing acceptance gates remain in force.
