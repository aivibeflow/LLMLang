# Ordinary scalar return predicates

Focused U150 checkpoint based on
`12b7761d8bf0780ddd633c1c7a1e608ab7aba60f`. [ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md)
requires ordered typed operands and a name-preserving printer. The
[accepted wire rules](../adr/implementation-073-075-unified-profile.md)
require exact call references on restore. The canonical expression model
already has Boolean short-circuit nodes.

## Inventory and gap

The [checked-in comparison inventory](../build/server/tests/fixtures/package_equivalence_snapshot.json)
covers 694 rows in the ten package and ten example roots at this base.
There are 679 matching projection hashes, ten foreign declarations and
five framing refusals. The [independent accounting](../../tools/check_unified_coverage.py)
checks the package and implementation key of every source row. Three
sources have a plain synchronous Bool result and only fixed-width scalar
integer or Bool parameters. They illustrate the difference between
matching a projection and accepting a body through ordinary authoring.

| Original source | Unified route and test |
| --- | --- |
| Balance audit `b27ae42b` | Explicit guarded returns, [arithmetic runner](../../tools/bootstrap/check_linux_arithmetic.py), selected in balance_ops |
| libc output decision `eb500bc7` | Restricted total scalar, [decision runner](../../tools/bootstrap/check_libc_decisions.py), private in the combined catalog and exported only for the probe |
| stdlib digit predicate `47ab10b8` | The arithmetic runner rewrites the predicate to branches. This checkpoint tests the unmodified logical source directly |

[Live catalog evidence](implementation-073-075-live-named.json) and the
[composed ledger](implementation-080-composed.json) record the following
Linux publications. Counts are published rows and selected implementation
pins when built as a root. Reconciliation at this base matched versions,
imports and selected counts for all 13 packages. The newer libc receipt
adds three private implementations. The other differences are one private
balance helper and eight unselected libm rows.

| Package or example | Published | Selected |
| --- | ---: | ---: |
| builtin | 4 | 4 |
| syscalls | 9 | 9 |
| stdlib | 25 | 25 |
| libc | 9 | 6 |
| libm | 121 | 113 |
| linux_net | 2 | 2 |
| bootstrap_rust_compiller | 35 | 35 |
| bootstrap_scalar_stdio | 4 | 4 |
| bootstrap_spg_framing | 55 | 55 |
| balance_ops | 4 | 3 |
| calculator_ops | 4 | 4 |
| 0001-hello-world | 1 | 1 |
| 0009-syscall-hello-world | 1 | 1 |
| **Total** | **274** | **262** |

The separate numeric profile has 66/63 including the calculator and
balance examples and a 43/41 stdlib. The reserved profile has 49/47
including echo and a 35/33 stdlib. The [extended stdlib](implementation-080-stdlib.json)
has 44/42 and the [closed memory receiver](implementation-080-memory-native.json)
has two selected implementations. These versions cannot be substituted
for each other's import pins. These are prior named recovery and native
selection receipts. The checkout lacks their complete generated catalogs
and per-body proof records. No new all-body verifier or native result
is inferred from aggregate counts, syntax replay or the historical keys.

## Authoring and replay

On the base conformance binary, ordinary MCP rejected the exact source
`{ value >= 48u8 && value <= 57u8 }` at line 1 column 3. The new
[frontend](../src/server/scalar_source.rs) accepts this tail or an explicit
return. [Projection](../src/library/canonical_ast.rs) keeps both comparisons,
the ordered logical node and the U8 literals. [Named replay](../src/library/named_function_text/ordinary_scalar.rs)
regenerates `{ return ((value >= 48u8) && (value <= 57u8)); }`. Reversing
the comparisons changes identity even though the truth table is identical.
The earlier explicit-if publication retains its separate AST and pins.

| Identity | Digest |
| --- | --- |
| BodyHash, also the original comparison hash | `b1c255874bc482be6b256fd5fa5b574a820b3d525ff30a852665cc116f778df9` |
| ImplHash, original signature and empty contract | `ec96f080554cf79a802e6ceff7759ef4ed1b35938747be28be1c40441df0d07a` |

[Lowering](../src/server/unified_source.rs) emits the same sequence of
conditional exits for proof and native execution. For AND, false exits
before evaluating the right operand. For OR, true exits. Negation reverses
the resulting value. The lowering never copies a call or checked division.
This covers return predicates, homogeneous chains and bounded mixed guards.
A mixed guard that requires another compound left test at a branch join
fails closed. Logical initializers, general value-position composition and
non-Boolean bitwise operators remain outside this scalar extension.

## Checks

[HTTP MCP](../build/server/tests/unified_scalar_predicates_e2e.py) tests
the real source, formatting, local renaming, operator, operand order, width
and contract changes. It constructs expected ASTs independently, recomputes
the hashes and checks a direct and a qualified call. Git checkouts restore
into File and SQLite, then each server reopens before verification and
Linux x86-64 O0 and O3 execution. Imports and native code retain unchecked
status. The test uses a disposable publication and leaves the active
regeneration recipes unchanged.

```sh
python3 -B tools/check_unified_coverage.py
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests logical_ short_circuit scalar_ir_projection
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: named_lowering_catalog every_shipped_row_has_an_explicit_equivalence_classification --test-threads=4
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_scalar_predicates_e2e.py "$server"
python3 -B tools/bootstrap/check_libc_decisions.py --server "$server"
```

The focused Rust runs passed 26 library tests and 28 server tests, including
the shipped-row equivalence classification and named catalog replay.

The focused MCP run made 12,288 native assertions across two stores,
two optimization levels, twelve functions and 256 inputs. Each U8
function covered its full input domain. The U16 variant covered 0 to 255.
Eight invalid change sets left the workspace revision unchanged. A stale
expected import set failed on each cold store. Both a false range claim
and a reversed division guard failed commit under their explicit
postconditions. An earlier control with an empty contract permitted
publication and generated no proof verdict. The final paired order check
uses the same `result == (value != 0)` contract in both directions.

Separately, the test-only libc decision bindings passed the existing
O0 and O3 witness. Running the arithmetic helper with `combined=False`
for stdlib, calculator_ops and balance_ops reproduced all three expected
isolated versions. Both stores reimported their Git checkouts and passed
the existing witnesses at O0 and O3. The arithmetic helper still uses
the previous explicit-if version of the digit test.

The independent presentation decision, complete active catalog replay,
broader expression coverage and AG-3 remain open. This change does not
alter record or concurrency forms, provider or hardware authority, or
historical package files. It does not qualify Darwin execution or the
final cold matrix.
