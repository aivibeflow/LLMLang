# U147 named source and provider inputs

Baseline `543f9efcd2936a128b0bb0ad66b1ef838151e816`. No product row,
historical fixture, signature, public contract or provider pin changed.

## Scope of the evidence

The [Wave 13 inventory](implementation-073-075-integration-wave13.md)
matches the [Wave 11 roster](implementation-073-075-integration-wave11.json).
The existing [two-pass source test](../src/server/named_print_tests.rs)
removes each row before reauthoring. It checks 625 unified occurrences
including declarations. It deliberately preserves the first line of
provider-specific source. That test alone cannot detect a lost second
directive or demonstrate an MCP publication cycle.

The [wire audit](../build/server/tests/current_named_selection_audit.py)
reconciles the 39 current selections. It compares selected manifest
implementation sets with the closure of bindings under stored local
call obligations and compares the complete selected binding tuples.
Counts are occurrences across separate selections.

| Unified row | Stored | Selected | Provided contract has rules |
| --- | ---: | ---: | ---: |
| Bound body | 600 | 600 | 417 |
| Unbound body | 15 | 9 | 15 |
| Foreign declaration | 10 | 10 | 7 |
| Total | 625 | 619 | 439 |

The two libc selections each store the same three unselected pthread
decisions. There are 348 distinct body implementations and ten distinct
declarations. There are 640 bindings including aliases and target scopes.
388 bindings have public contract rules. In 72 the public and provided
hashes differ. These counts describe stored contracts, without implying
proof success or permission to substitute a different contract.

The separate 602 labeled occurrences have 570 bound bodies, ten declarations,
19 reached private bodies and three detached syscall bodies. The 92 retired
keys (55 framing, four stdio, 33 compiler) are outside both active counts.
The 694 historical comparisons include 679 matches, five retired refusals
and ten declarations. See the [coverage checker](../../tools/check_unified_coverage.py).

## Exact call context

All 553 stored local and 245 external call obligations retain their
callee's provided hash. For external calls the audit also checks a matching
public contract and bound implementation under the exact native package
import. 201 have a unique provider path. The other 44 split evenly between
the two reviewed bootstrap families. Each has nine compiler, nine framing
and four stdio obligations on the same stdlib version. The audit groups
these by existing deployment path only for comparison. It records the
different import tables and exact obligation contexts. Production still
checks the selected provider inputs. These are stored obligation counts,
not dynamic call counts or independent fresh proofs of every dependency.

The digest of the ordered selection evidence is
`2ed593d9d034fbf798b03a9bb8ff62c8deaae80cff9c8eff0313f7099c79e443`.
It includes the wire function identities and named-text digests, signatures,
interfaces, bindings, contracts, rules, imports and call contexts.

## Regression and focused replay

On the baseline, an ordinary comment followed by a false
`// stdlib <version> inputs <64 zeroes>` directive survived authoring as
the unchanged stock implementation for framing `read_file` and
`write_bytes`, and compiler `run_frame` and `main`. The parser discarded
the comments before the input check could see the hidden receipt. The
original provider still governed execution. A second directive after a
valid header could also be discarded.

The [preamble check](../src/library/canonical_ast/ordinary_run_frame.rs)
now validates the complete leading trivia for these four roles, preserving
the exact first-line format. Nested block comments, ordinary line comments
and literal data do not select a provider. Unannotated source keeps the
existing rules. The stock and descriptor stdlib inputs remain respectively
`fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889`
and `4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477`.

The [MCP check](../../tools/bootstrap/check_named_receipts.py) exercises
both deployments separately on File and SQLite. Each negative request
uses the current revision. Subsequent valid authoring must still succeed
on that revision. It replays named text and checks exact ImplHash, commits
the unchanged selection through ordinary verification, then recovers the
publication from an independent Git clone into a fresh store. It recomputes
BodyHash from the inspected semantic AST, checks named wire text, and
compares functions, signatures, contracts, rules, interfaces, bindings,
imports and obligations. The [descriptor authoring test](../../tools/bootstrap/check_descriptor_executables.py)
separately covers initial staging from an empty package.

The paired replay rejected 16 stale requests, accepted both presentations
for each of 16 role occurrences and recovered eight package commits. All
eight functions dumps matched the selected archives byte for byte. The
focused library test covered exact and invalid headers for all five catalogs.

Run from the repository root with the existing Linux proof toolchain and
a fresh output directory.

```sh
python3 -B tools/check_unified_coverage.py
PYTHONPATH=tools python3 -B draft/build/server/tests/current_named_selection_audit.py
cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --test frame_receipt
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
PYTHONPATH=draft/build/server/tests python3 -Bu tools/bootstrap/check_named_receipts.py draft/build/server/target/debug/llmlang-server /tmp/named-receipts
```

The default production gate remains in place. This uses the existing
conformance build and ordinary public requests. No general AST completeness,
new presentation conflict policy or release readiness follows. Independent
same-identity presentations, general statement-bearing expression arms
beyond the admitted [fixed choices](implementation-074-fixed-values.md),
and dynamic loop invariants remain outside this result.
