# Short-circuit values in ordinary scalar expressions

This U150 checkpoint extends the [return predicate run](implementation-074-scalar-predicates.md)
at `59bd83ef9562a2780cdca5cdcbe0bc997fa6611d`. It follows
[ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md) and the
[ordered AST rules](../adr/implementation-073-075-ast.md).

## One evaluation order

The [parser](../src/server/scalar_source.rs) retains an explicit immutable
`let in_range: Bool = ...;` binding and checks the annotation during
[projection](../src/library/canonical_ast.rs). Inferred locals use the same
typed AST. The [printer and package reader](../src/library/named_function_text/ordinary_scalar.rs)
keep meaningful names and exact call pins. No new AST tags or wire versions
are needed. The existing logical nodes now compose in ordinary scalar
locals, returns, equality operands, conditions and arguments. This includes
mixed guards whose left and right operands both contain logical expressions.

[Execution lowering](../src/server/unified_source.rs) keeps logical values
inside the expression at the original evaluation site. Negation tests its
single Boolean operand against false. [Boogie](../src/server/boogie_lower.rs)
stores the left value once. The only path that updates this temporary
executes the right operand, including all calls, precondition assertions,
error exits and narrowing assertions. AND takes that path on true and OR
on false. The [witness interpreter](../src/server/scalar_replay.rs)
independently takes the same edges, and native emission uses Rust's lazy
operators. No operand or continuation is copied.

Both sides must type check and resolve even when an operand is unreachable.
The static call graph retains the required contract and refinement checks.
A skipped borrowed direct call still fails ordinary scalar lowering.
Mutable locals, non-scalar roles and new foreign assumptions are outside
this extension.

## Reproduction

Run the focused [MCP test](../build/server/tests/unified_scalar_predicates_e2e.py)
from the repository root.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests logical_ short_circuit scalar_ir_projection
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: scalar_replay:: scalar_frontend:: boogie_lower:: named_lowering_catalog --test-threads=4
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
PYTHONPATH=tools/bootstrap:draft/build/server/tests python3 -B draft/build/server/tests/unified_scalar_predicates_e2e.py draft/build/server/target/debug/llmlang-server
```

The test reads the shipped `stdlib.is_ascii_digit` predicate, retains its
original typed comparison BodyHash and checks a typed local initialized
with the same expression. It independently builds expected ASTs, hashes
every provider body and implementation, and resubmits six printed bodies
through ordinary authoring. Local renaming and formatting reuse the pin.
Swapping operands, changing the operator or width changes BodyHash.
Changing the contract changes ImplHash.

A test during implementation reproduced missing proof selection under an
exact call. The scan recursed through lists and missed the arguments held
in call objects. With an empty caller contract, the argument
`value < 256u16 || (value as U8) == 0u8` reached publication even though the
cast only executes outside the U8 range. The corrected scan visits call
arguments. The guard `value > 255u16` discharges the proof on the evaluating
edge. The unsafe form must fail commit independently of caller guarantees.

## Focused evidence

The focused Rust runs passed 26 library tests and 29 server tests.
The interpreter test records each actual call in order on three paths
through a mixed conjunction and disjunction.

The MCP run rejected twelve malformed or unsupported edits without advancing
the workspace revision. A nonidentical, unverified direct contract pin was
rejected during authoring even under `false && ...`. Six counterexamples
prevented publication. These values are observations from the run. The
test accepts any confirmed out-of-range witness where several are possible.

| Control | Input | Confirmed outcome |
| --- | ---: | --- |
| OR in place of the digit conjunction | 0 | True outside the interval |
| Division before the nonzero check | 0 | DivisionByZero |
| Addition before the upper bound guard | 255 | ArithmeticOverflow |
| Inverted guard before the pinned helper | 0 | Unsatisfied callee precondition |
| Inverted guard on a U16 argument cast | 256 | U8 narrowing range violation |
| Weaker public requirement for the helper | 0 | Provider precondition violated in contract refinement |

The disposable provider version was
`76f3be68692d4be0dba346e0b87962450b21b02b022e00059e8080596db9b936`.
Its Git checkout and the dependent package were imported into fresh File
and SQLite stores. Both reopened, checked retained rows, reverified the
provider and refused a stale expected import set. The qualified caller
uses both the digit predicate and a Boolean identity helper with exact
interface and contract pins. Linux x86-64 O0 and O3 made 279,552 native
assertions, counting 16 provider results and one qualified result over
0 to 255, plus a guarded conversion over all 65,536 U16 values, for each
store and optimization level. Native execution remains unchecked.

This run covers the ordinary immutable scalar subset. It does not extend
other frontends, assignment semantics, provider approval or scheduling.
No catalog migration, independent presentation policy, full cold matrix
or Darwin execution is claimed.
