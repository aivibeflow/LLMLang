# Mutable scalar locals and short-circuit writes

This focused U150 run starts at
`87a6649b924687a6a49b6102b373ae81bdcf1592` and extends the
[logical value checkpoint](implementation-074-logical-values.md).
[ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md) requires
ordered typed identity. The [assignment rules](../adr/implementation-073-075-sequences-loop-family.md)
give a plain local write its own place and keep declared mutability in the
source adapter. The adopted `Let` encoding has no mutability bit.

## Identity and execution

* The [ordinary scalar parser](../src/server/scalar_source.rs) and
  [named reader](../src/library/named_function_text/ordinary_scalar.rs)
  retain the declaration spelling and check writes through the shared
  [typed projection](../src/library/canonical_ast.rs). An initialized local
  must be declared mutable and live in the current scope. Parameters are
  read-only. Branch-local declarations do not escape.
* `index += 1` and `index = (index + (1))` read the same typed U8 binding and
  store the same checked sum. Their hashes agree after a local rename.
  Flipping the operands changes the implementation. Swapping successive
  writes changes BodyHash. The independently constructed two-write body
  has digest `6701a3c91c07ad30d50d23c02a3c755b0edb6351868fec28e4f79293767379ed`.
  There is no wire or presentation policy change.
* [Scalar lowering](../src/server/unified_source.rs) marks storage from
  actual writes to unique canonical locals. The [proof frontend](../src/server/scalar_frontend.rs)
  checks the slot and value type. Both arms use the same outer
  [Boogie local](../src/server/boogie_lower.rs). All right-hand side checks
  finish before the store. An earlier scalar copy retains its old value.
  [Counterexample replay](../src/server/scalar_replay.rs) copies back only
  bindings already live before the selected arm. Native code uses Rust
  locals with checked updates and the original lazy Boolean operations.

## Reproduction

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests logical_ short_circuit scalar_ir_projection assignment
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: scalar_replay:: scalar_frontend:: boogie_lower:: named_lowering_catalog loop_identity_rules_collapse_spellings_and_desugaring changes::tests::unified_ --test-threads=4
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_mutable_scalars_e2e.py "$server"
python3 -B draft/build/server/tests/unified_scalar_predicates_e2e.py "$server"
```

The [mutable run](../build/server/tests/unified_mutable_scalars_e2e.py)
extracts the quoted and token-end flag updates from the maintained
[framing body](../build/server/tests/fixtures/bootstrap_spg_framing/functions.json) at
`3c7d8a242c587b1f459453af53ba31654cf4b4e4831f6639eb3ea019d4b92f1d`
and the U8 index declaration and increment from the
[iterator test](../build/server/tests/owned_iterator_filter.py).
Only these scalar statements are used. The surrounding loops and closure
remain outside this run.

A branch that sets the divisor to zero must skip both a pinned helper's
positive-input precondition and the division. A second example passes a
logical argument through a pinned identity helper after updating its
input. A U16 value is reduced to the U8 range before a proof conversion.
Ten invalid edits leave the workspace revision unchanged. The negative
proof controls check source-confirmed witnesses and refusal to commit.

| Input | Update visible after the join | Failure |
| ---: | --- | --- |
| 7 | 255 followed by checked increment | ArithmeticOverflow |
| 7 | 0 followed by self division | DivisionByZero |
| 7 | 2 replaces the original 1 | Postcondition violation |
| 256 | 256 replaces 0 before conversion | U8 range violation |
| 9 | 0 replaces 1 before a guarded call | Callee requires a positive argument |

## Scope of the evidence

The focused Rust runs passed 28 library and 40 server tests. Both authors
published version
`3475346a0559f25885766286001b13df5da810fb36ad1ac0b407b02a5a45e5c0`
with identical function rows.

Every positive body is submitted through ordinary MCP. The test checks
the AST of the two-write example independently, recomputes all semantic
and implementation digests, and resubmits the eight exported named bodies
including both direct references. The test authors in File and SQLite,
compares immutable function rows and version pins, restores each Git
checkout into the other store and reopens before verification and execution.
Import and native output retain their existing unchecked status.

The Linux x86-64 witness checks seven results on every U8 value and
the narrowing result on every U16 value at O0 and O3 on both stores.
That is 269,312 assertions. The separate logical-value regression still
runs 279,552 assertions, including a qualified caller. The native checks
do not replace the solver or authorize foreign providers.

The boundary here is initialized ordinary scalar locals. The four compound
updates use checked add, subtract, multiply and divide. Unsuffixed
nonnegative update literals can take a known place width from an integer
declaration, literal, conversion or copy of a typed binding. Computed or
call-result initializers with no width at source lowering still need an
explicit operand suffix or a typed binding for non-I64 updates. Arbitrary
borrowed places, parameter writes, record and element mutation, suspension
across updates and loop invariant syntax are outside this block. No new
independent display selection, catalog migration, hardware approval,
Darwin execution or full cold qualification is included.
