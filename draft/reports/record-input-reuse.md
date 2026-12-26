# Rechecking a shared input model during one verification

The [ordinary record caller](record-model-replay.md) constructs two
children and their root. Each construction first checks that the typed
input assumptions admit a value. All three consume the same projected
Start, parameter mapping, component order and rule list. They differ
in their output paths and checked guarantees.

## Scope and safety

The Rust state evaluator retains at most one successful input model
during a single evaluation against one solver. Only a projected pair of
I32 inputs with a known solver fingerprint, no projected calls, no record
word or enum bindings and an assertion block up to 16 KiB is eligible.
The key compares the full solver fingerprint, function implementation,
root structure, root type and layout, entire projected input including
ordered rule and occurrence pins, parameter types and order, symbol map
and exact generated assertions. The request fixes the remaining
toolchain, language and selected graph. No entry survives the request.

On a miss, the ordinary solver checks satisfiability and returns the two
values in requested symbol order. Retain a model only after checking
both I32 domains and every input predicate with the existing typed model
evaluator. Repeat this check on each hit, resolving field references
relative to the input occurrence. Unsupported or invalid models cannot
supply a hit. An absent fingerprint takes the original solver route.
An unsuccessful SAT check still prevents construction.

Only existence of a valid input is shared. No model assignment becomes
an assumption for an output goal. Each goal still quantifies implicitly
over all permitted inputs via the original counterexample query. Output
layout, occurrence, overflow and guarantee checks remain separate.
There is no persistent cache, obligation or certificate format change.

## Measurement

The [delta ledger](record-input-reuse.json) covers both stores. Each
request has one projected SAT miss and two validated hits. The trace
test compares every request to the [prior ledger](record-model-replay.json).
It requires exactly two repeated input statements to disappear and the
entire remaining ordered sequence of other solver digests to match.
It separately checks all declaration SAT wires, model hits, verdict
misses, certificate counts, recovered models and publication identities.
Certificate generation and replay are zero. Counts are check-sat
operations, independent of how many solver processes served them.

| Request | Before | After |
| --- | ---: | ---: |
| Cold provider verification | 23 | 21 |
| Imported client verification after provider | 16 | 14 |
| Warm verify, restart or each commit | 6 | 4 |
| Three damaged or rehashed local receipts | 9 | 7 |
| Compatible provider repin | 17 | 15 |
| Changed verifier environment | 22 | 20 |
| Separate step draft | 13 | 11 |
| Changed Start invariant | 10 | 8 |

The four remaining warm queries are the input SAT check and three
component goals. The integrity controls and stale provider refusals
from the prior test still apply. A separate Rust test injects incomplete,
wrong-sort, out-of-range and invariant-violating assignments and a stale
solver fingerprint into the request-local slot. Each requires a new
solver check.

## Reproduction

Use the [same pinned setup and damage fixture](record-model-replay.md#reproduction).
Run the same trace and extraction commands with the current test, then
compare the result to `draft/reports/record-input-reuse.json`.

```sh
cargo test --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- state_models:: cache_stats::tests --test-threads=1
```
