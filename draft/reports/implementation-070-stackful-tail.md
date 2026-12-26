# ADR-070 bounded stackful scalar tails

This extends the [poll and callback checkpoint](implementation-070-invocations.md)
at `def8a5c5b74e1afec52058c655699511aebc3725`. T07b remains partial.

## Boundary

The existing checked graph permits a nonmovable `effects(suspends)`
scalar tail with one qualified synchronous return. The arguments are
Copy bindings or literals. The proof projection removes the callable
qualifier only from the local scalar VC signature, after validating the
canonical tail and requiring an explicit provided scheduling rule.
The stored prototype, call site, target and implementation remain exact.
The caller must establish the retained precondition. Direct forwarded
counterexamples now resolve to the retained interface and required contract
even when the provider has no local implementation in the caller's graph.

The provider implementation must establish its declaration, the binding
must meet its public promise and the selected public promise must meet
the retained caller requirement. The tail uses that last requirement,
even if the private body is pure. Its effective permission excludes
`thread_block` even at mask 31. The existing feature receipt includes
`adr-070/stackful-tail/v1`, the normalized declaration, selected closure,
native target, actual emitted calls and source identity.

Only the three already supported static scalar failure labels enter
closed scheduling analysis. They lower directly to error variants.
The emitted tail wraps the scalar result in `Some`, preserving both
`Ok` and `Err`. It has no checkpoint, scope guard, resource capture,
dynamic callback, custom conversion or destructor. No `None` is synthesized
for a request. The pinned executor can skip the entire body on prior
cancellation. A request made during execution can lose to ordinary return.

## Remaining gates

A release operation selected by `parent_record` still requires the exact
empty function contract. The record mutation checker does not carry a
scheduling rule for that operation. Supporting such a claim would require
an exact required release contract attached to the generated drop, public
and provided refinement, and evidence for every drop on normal, failure,
transfer and cancellation paths. An empty contract cannot prove zero effects.
General stackful bodies, movable tails, explicit cancellation checkpoints,
external callbacks, unknown helpers and scheduling policy remain outside
this projection. Hosted execution remains **ASSUMED**. The separate Linux
observations are **UNCHECKED**.

## Reproduction

Run from `draft/build/server` on Linux x86-64.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
cargo test --offline --locked --features unified-conformance --lib -- native::scheduling:: unified_computation:: checked_callback_ unavailable_caller_precondition_proof_blocks_verify_and_commit only_features_selected_transitive_repin_and_recovery public_precondition_replay_confirms_only_exact_forwarded_inputs
for suite in unified_stackful_tail_e2e unified_invocation_effects_e2e unified_scheduling_effects_e2e
do
    python3 -B "tests/$suite.py" target/debug/llmlang-server || exit 1
done
```

The 18 focused Rust tests exercise forwarded witnesses, unavailable caller
proofs, recursive cleanup checks, poll sites and exact callback repins.
Both stores replay clean Git imports, process restart and Linux O0/O3.

| Caller | VersionHash |
| --- | --- |
| fiber | `fd4a4ca4375be48e852c413e519c888899fe3a5a4b4d0a73728f4dfceeb8695a` |
| fallible | `4e50184dbd3da5424fac2b8ad456429b33b40079599057851208a76d20f664b1` |

The fallible witness invokes the selected artifact in a pinned fiber with
an ordinary peer. It checks success, InvalidInput, pre-cancellation, a
duplicate request and return after a request. Removing the caller guard
produces a confirmed public contract counterexample and blocks commit.
The invocation suite rejects missing and wider bounds, reliance on private
provider facts, inline blocking, stale contexts, a non-tail temporary,
unclassified arithmetic, an explicit cancellation helper and an await.
The earlier polling, wrapper and local caller VersionHashes are unchanged.
