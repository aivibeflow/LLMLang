# ADR-070 scalar polls and checked callback applications

This extends [current callable contracts](implementation-070-current-contracts.md)
from `00a31459a7b53d2c48be7c29ed9b936b0216b09f`. T07b remains partial.

## Executed paths

The verifier replays the validated scalar computation graph. Cold
construction captures values. Polling activates the pinned child. A
potential park contributes both `coroutine_wait` and `coroutine_switch`,
including when a particular execution is immediately ready. Each
declaration is checked with the intrinsic coroutine restriction. The
graph independently excludes inline thread blocking on every async root.
The existing activation and ownership checks reject escape, duplicate
polls and unmatched consumption on an arm. This route admits only scalar
captures and closed child computations. Dropping a cold computation has
no user cleanup or external waker on this path.

For a checked scalar application, the consumer must exactly forward one
argument to the checked parameter. Its target must be an exact local call
or a selected provider. The closure check uses the retained bound at
the indirect call. The target must satisfy that requirement even if the
wrapper has no restriction. A public provider cannot use a stronger private
body to discharge a missing or weaker public guarantee. The executable
walk checks both emitted edges at the wrapper, the forwarding consumer
and every transitive target. Tentative dependency replacement now checks
scheduling restrictions even without an `only_features` clause.

The existing `feature_contexts` receipt includes checker revisions for
closed polling and checked application. The poll input includes ordered
cold and inline edges, local effects, signature features and exact body
identities. The callback input includes the per-wrapper occurrence,
required contract, selected package inputs, consumer and target. Both
also bind the selected native profile and emitted source. These checks
run independently of scalar implication and value proofs.

## Scope and remaining evidence

* The stackful scalar package tail has no admitted caller precondition
  proof or complete suspension and exit evidence. A declared bound fails
  at that boundary. General stackful bodies and movable tails remain gated.
* The static nested record cleanup plan selects a release binding with an
  empty function contract. Mutation and destructor bodies do not yet admit
  scheduling clauses. No negative effect guarantee follows from their
  private bodies, state proofs or observed drop order. Extending this
  requires retaining and checking a release premise through every generated
  drop, including failure, cancellation and transfer.
* Foreign and record callbacks, unknown helpers, external wakers, hosted
  runtime operations and resource-owning captures remain outside these
  declarations. No OS or scheduler authority changes. Hosted runtime
  assumptions remain **ASSUMED** and native observations **UNCHECKED**.

## Focused Linux x86-64 replay

The focused library run passed 21 tests with `cargo test --offline --locked --lib -- scheduling checked_callback` from `draft/build/library`. The server run passed 17 tests. From `draft/build/server` run

```sh
cargo build --locked --offline --features unified-conformance --bin llmlang-server
cargo test --locked --offline --features unified-conformance --lib -- native::scheduling:: unified_computation:: checked_callback_ unavailable_caller_precondition_proof_blocks_verify_and_commit only_features_selected_transitive_repin_and_recovery
for test in unified_invocation_effects_e2e unified_scheduling_effects_e2e unified_callback_repin_e2e unified_computation_e2e unified_affine_paths
do
    python3 -B "tests/$test.py" target/debug/llmlang-server
done
```

The invocation test checks both File and SQLite with independent Git
imports and restart. It compares normalized masks 0 and 6, exact provider
pins, selected contexts and O0/O3 observations across the two stores.
It rejects a zero-bound wait, missing and wider callback requirements,
a private guarantee substituted for the public requirement, a callback
permitting thread blocking under a prohibition, a local mismatch under an
unrestricted wrapper, an unavailable provider version, stale receipts,
a restricted stackful tail and a restricted destructor. The prior scalar
suite checks an unclassified arithmetic helper under an all-effects
coroutine clause. The independent affine replay covers 37 mutation
checks, 10 authoring refusals and instrumented cleanup on both exits.

| Package | VersionHash |
| --- | --- |
| poller | `784509fe5bb238c279356d850e8b35537b258639d2115d05b9f32581b010b3de` |
| producer | `840071ca62c8c539a538b78fb0dad9858446e8c591909b187a8be82a3e02b9bf` |
| wrapper | `1f977f61a80145220f6791b40a5fc824690f8224845803717369cd10d0d8e9c1` |
| localok | `507857a29750900ad5216115eff741c0e5f98060a482a2220b820b77634154a6` |
