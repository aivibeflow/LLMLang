# Cleanup in the common bootstrap profile

**Draft implementation checklist for owner review. No profile admission.**

[ADR 076 defines cleanup](../../draft/adr/076-target-profile-capability-bitset.md#L40)
as “Compiler-generated automatic cleanup of owned objects, including required order and exits.”
Its [bootstrap rule](../../draft/adr/076-target-profile-capability-bitset.md#L173-L181)
already decides when it belongs in the project allowlist B.
“Add a feature beyond the minimum only for a demonstrated reachable requirement supported by both routes.”

**Keep the example minima unchanged.** If either resolved source closure
needs cleanup, B must include `lang.cleanup` and **both** members must
support it. Until then, reject that selection. If neither needs it after
complete analysis, omit it. The owner decision is whether to prioritize
implementing deterministic synchronous cleanup on both routes or restructure
the portable source to avoid automatic destruction and recheck both closures.
Single-threaded execution and synchronous I/O still leave owners at early exits.

## Evidence and limits

The [hosted walk](https://github.com/aivibeflow/LLMLang/blob/b5634649d80c71b2a835ed79f0bf87e63b37414c/draft/reports/implementation-076-compiler-closure.md)
found the same lower bound in `linux-framing` and `linux-descriptor-bootstrap`.
Each reached 50 implementations. All 35 compiler summaries were complete,
but 15 provider summaries remain unknown. Known requirements include
`lang.type.i64`, `lang.type.u64` and `lang.cleanup`. The lifecycle walk
reaches `File.dispose` and `syscalls.close` beyond the call-obligation graph.

The [typed analysis](https://github.com/aivibeflow/LLMLang/blob/b5634649d80c71b2a835ed79f0bf87e63b37414c/draft/src/server/dependency_upgrade/effects/byte_body.rs#L532-L553)
flags `main` and `run_frame`. Transferring the vector from `project_call`
does not itself require local destruction. Trace the receiving owner too.
Only 12 portable bindings match each empty-architecture source scope.
Neither selects the hosted entry. Both admitted member sets and the actual B
are unavailable. The [metadata API](../../draft/src/library/source_profile.rs)
returns `Unsupported` even for consistent declarations.

## Evidence required before adding cleanup

1. Resolve the same compiler and translator sources independently for
   `("", "c-lang")` and `("", "rust-lang")`. Pin edition, registries,
   member identities, ABI, tools, provider contracts and runtime. Include
   generated operations and implicit exits. Unknown summaries block admission.
   Check both closures against B and B against the member intersection.
2. Derive one destruction order per exit from [ADR 063](../../draft/adr/063-structure-cleanup.md#lifetime-and-release).
   For complete owners in edition `2.5.8.1.1`, invoke owner cleanup first,
   then parents before fields in layout declaration order. An adopting
   edition uses reverse field order then reverse parent order after owner
   cleanup. Destroy only initialized parts on partial construction, in
   reverse completion order. Moves transfer the obligation. Abort has no
   cleanup guarantee.
3. **C11** can route returns and errors through explicit cleanup blocks
   tracking live components and clearing moved slots. **Rust** can use
   scoped owners where drop order matches, with explicit sequencing where
   it differs. Independently compare each generated path with the required
   trace. Check exclusive access, ended borrows and one release per live
   resource. Neither language choice establishes conformance.
4. Exercise ordinary success, rejection, early errors, partial initialization
   and transfer at O0 and O3. For selected [Linux close](../../draft/adr/065-affine-resource-contracts.md#L65-L68),
   consume authority on either returned outcome without retry. For the
   [owned-buffer proposal](https://github.com/aivibeflow/LLMLang/blob/87c041238c81dbcee25992018fb14b9d77df32f7/tools/bootstrap/host-boundary/owned-buffer-proposal.md),
   settle fatal versus recoverable reservation first. Check prefix preservation
   on recoverable denial and release by the correct owner across repeated
   compilations. A cleanup flag grants no allocator, descriptor or host access.
