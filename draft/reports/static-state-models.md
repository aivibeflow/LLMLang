# Five local state models for signed constructors

The [eight function witnesses](static-typed-replay.md) cover both
constructors. The five remaining cold Z3 checks ask whether the state
rules admit a model. Each succeeds on SAT. None is a proof by refuting
a negated constructor guarantee.

## Exact queries

[Captured assertions and complete response rows](static-state-models.json)
include the order of model requests and every rule and occurrence.
The SHA-256 column below abbreviates the digest of the assertion block
including its final line feed. It is a trace locator. The existing
receipt key additionally binds the query section, full job, structure
dependencies, language and component registry, server and solver
fingerprints, host and environment.

| Assertion digest | Job | Constraints on signed I32 fields | Observed model |
| --- | --- | --- | --- |
| 520e2501 | Start contract | left.x < right.x | -1, 0 |
| 99fa88b7 | Finish contract | right.x = 7 | 7 |
| 555e47d5 | Cell contract | x >= -20 | 0 |
| d2cb23e6 | Finish composition | right.x = 7 and both children >= -20 | 0, 7 |
| 728fa86a | Start composition | left.x < right.x and both children >= -20 | -1, 0 |

The Finish composition declares right.x first. Its model request reads
left.x first. The test checks each assignment against its original
assertions and exact requested order with separate Z3 processes.
Five single-coordinate mutations violate an invariant while staying in
the I32 domain. Each becomes UNSAT under the same assertions.
A different assignment could satisfy the same predicates.

[ADR-026](../adr/026-structure-contracts-and-invariant-verification.md)
requires compatibility of the applicable state rules. These are
declaration checks, including Start which neither initializer returns.
There is no caller implementation for these jobs under
[ADR-029](../adr/029-caller-scoped-verification-obligations.md).
Neither existing function proof route supplies a package certificate
for this SAT result. The implementation keeps these entries local
under [ADR-069](../adr/069-package-verification-run-history.md).
It never takes package status or a supplied model as a new proof.

## Local admission and observations

After checking local receipt identity and integrity, reconstruct the
expected single response row. Resolve field types and check widths,
evaluate every predicate with the stored typed values, and compare
the exact rebuilt witness and provenance. Composition uses the same
occurrence traversal as solver generation. Check both children even
when they share a declaration. Missing, duplicate, reordered or extra
fields, wrong roles and changed pins fail the comparison. Unsupported
expressions, depth over 64 or checked i128 arithmetic failure fall back
to ordinary solving. This is an additional filter for existing trusted
local verdicts. It never runs as a cold admission route.

The following counts are per request per store, excluding test probes.
The fixture uses File and SQLite and compares both outputs with the
[existing identity and certificate ledger](static-typed-replay.json).
No measured verification or commit started a Boogie batch.

| Request | Direct Z3 | Local verdict hits | Generated certificates | Rechecked certificates |
| --- | ---: | ---: | ---: | ---: |
| First constructor | 9 | 0 | 4 | 0 |
| First warm verify or commit | 0 | 5 | 0 | 4 |
| Second constructor retaining first | 4 | 5 | 4 | 4 |
| Second warm verify or commit | 0 | 5 | 0 | 8 |
| First verify after clean Git import | 5 | 0 | 0 | 8 |
| Restart | 0 | 5 | 0 | 8 |
| Swap two local files and truncate a third | 3 | 2 | 0 | 8 |
| Different local environment fingerprint | 5 | 0 | 0 | 8 |
| Warm verify after either recovery | 0 | 5 | 0 | 8 |
| Change child minimum to -19 in a separate draft | 7 | 2 | 4 | 0 |
| Tighten minimum to -1, invalid left child | 7 | 2 | 2 | 0 |
| Cold, all eight package witnesses truncated | 13 | 0 | 8 | 0 |
| Cold, exchanged roles or exchanged equations | 7 | 0 | 2 | 6 |
| Cold, six valid proofs padded above 10 KiB | 5 | 0 | 0 | 8 |

Changing the minimum affects Cell and both compositions. The standalone
Start and Finish checks still apply. No local state verdict crossed
the changed environment. No additional cold solver savings are claimed.
Package selection, the startup image and function verification semantics
remain unchanged.

## Reproduction

Use the [matching server and fixture setup](static-initializer-calls.md#reproduction).
Use Z3 4.13.3 for the recorded model choices and put it on PATH.
The optional Linux trace contains the fixture process writes. Keep
it in the temporary work directory.

```sh
strace -s 10000 -f -e write -o "$work/writes" python3 -B "$tests/static_typed_paths.py" "$debug/llmlang-server" "$work/damage" >"$work/replay.json"
cmp "$work/replay.json" draft/reports/static-typed-replay.json
python3 -B "$tests/static_state_models.py" "$work/writes"
cargo test --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- state_models:: proof_receipts::tests closed_component_lower closed_result_rechecks --test-threads=1
```
