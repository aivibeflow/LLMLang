# ADR-070 current callable contracts

Base `06742ece0500b84ea3dd3efa4aac801e33f696c8`. This supersedes the
activation question in [the parsing checkpoint](implementation-070-clause-checks.md).
[T07b](../../plan-threads.md#t07b-check-scheduling-effects-at-coroutine-boundaries)
remains partial.

[Poll and checked callback admission](implementation-070-invocations.md) extends the scope below.

## Transport and enforcement

In an ordinary unified MCP `put_contract`, include the following element
in `rules`.

```json
{"kind":"scheduling_effects","predicate":"effects { allows_up_to(coroutine_wait) forbids(kernel_entry) }"}
```

This prints as `effects { allows(coroutine_switch, coroutine_wait) }`.
The normalized predicate is `{"scheduling_effects":{"allowed_mask":6}}`.
The existing rule and contract digests consume this normalized content.
The storage reader validates the presence and validity of the mask.
Historical formats still reject tag 7. Absence leaves the declaration
unspecified. No existing row gains a guarantee.

The gate resolves the selected scalar closure, checks the reachable
typed operations and every branch, then checks the provider's bound,
public interface, retained call requirement and enclosing caller.
A package call cannot exploit a tighter private implementation.
An exact direct edge with no summary requires checking the body under
the caller's limit. Existing signature, pin and value refinement checks
still apply. The static rule contributes no assumption to Boogie.

The existing `feature_contexts` receipt binds the normalized mask and
`adr-070/closed-scalar/v1` checker revision with the selected contracts,
implementation identities, dependency inputs, target, native source and
compiler version. The selected gate runs again on admission and build.
The compile check requires a closed scalar runtime and matching lowered
calls. Native executions remain **UNCHECKED**.

Only synchronous scalar transfer, local control, comparisons and
linked calls within this checked subset are covered. Arithmetic helpers,
unknown backend operations, startup, cleanup, recursion, callback
applications, external primitives and coroutine declarations remain
outside this admission path. Those need complete effects for the actual
lowered operation, invocation and exit paths. Coroutine blocking remains
forbidden even with an all-effects permission. Hosted evidence remains
**ASSUMED**. No syscall catalog, public scheduler permission, edition or
native trust domain changes.

## Reproduction on Linux x86-64

From `draft/build/library` run `cargo test --offline --locked --lib scheduling`.
From `draft/build/server` run the following focused commands.

```sh
cargo build --offline --locked --features unified-conformance --bin llmlang-server
cargo test --offline --locked --features unified-conformance --lib --bin llmlang-server -- native::scheduling:: only_features_schema_preserves_ordinary_rules only_features_canonical_rules only_features_selected_transitive_repin_and_recovery
python3 -B tests/unified_scheduling_effects_e2e.py target/debug/llmlang-server
python3 -B tests/unified_computation_e2e.py target/debug/llmlang-server
python3 -B tests/capability_eligibility.py target/debug/llmlang-server
python3 -B tests/scheduling_syscall_target.py target/debug/llmlang-server
```

File and SQLite each exercise all 24 valid masks, absent versus zero,
preset aliases, ten malformed ChangeSets, a nested local branch, an
imported public call and a source-confirmed false postcondition. Negative
cases include wider, missing and tighter private versus retained public
bounds, an unproved arithmetic helper, an unsupported async boundary,
tampered rule bytes and stale build inputs. Restart and clean Git import
preserve these VersionHashes and selected contexts. O0 and O3 both
observe `Ok(7)` through the consumer.

| Package | VersionHash |
| --- | --- |
| sched | `0eb433489c2a71185cd5af77ba91a7c2d5501e2fb7d6764a795ac2f9e213ddae` |
| caller | `edec553d25bf2f549847cf4d42e3759301168b58263d60158a41dc74e364ea6c` |
