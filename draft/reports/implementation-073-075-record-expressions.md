# Concrete record expressions and unit enum state

Parent `ae7bb9d2c1caf3ba2ec3ca2ebe846053265d7ba5`.
The [ordinary MCP fixture](../build/server/tests/unified_record_expressions.py)
extends the [mixed POD owner](implementation-073-075-pod-paths.md) with
two nominal enums. Both declare Idle and Busy. The Part invariant requires
its state and echo fields to agree and its U8 value to be at most 100.
Whole has a separate enum of the same shape. The test exercises this body
on an exclusive owner and an analogous consuming Result operation.

```
{
    let old = p.base.first.part_value;
    let prior = p.base.first.state;
    p.base.first.part_value = (old * 2u8) - old;
    p.base.first.state = constant::nested::Status::Busy;
    p.base.first.echo = p.base.first.state;
    if stop { return old + 1u8; }
    p.base.first.state = prior;
    p.base.first.echo = prior;
    return old * 2u8;
}
```

## Exact identity

[ADR-066](../adr/066-closed-enums.md) defines the qualified name and ordered
declaration as inputs to the constant hash. The selected package catalog
resolves a named variant before canonical replay. The AST retains its
`constant_hash` and declared variant name. The record field and state view
must refer to that same hash. A closed unit value uses its ordinal only in
the selected layout and solver, with an explicit finite domain. State
equality and inequality compare fields of the same nominal type. The test
checks that two matching variant lists with different qualified names have
different hashes and that their values cannot be substituted.

## Proof and lowering

The named reader captures operands, operator order and local slots.
[Projection](../src/server/parent_record/expressions.rs) checks each field
against its complete parent or nested path and records the write count
where a read occurred. Computations refer to earlier temporary results.
The [state solver](../src/server/state_solver.rs) selects each reachable
return prefix and checks all of its intermediate results, including unused
bindings, before checking state guarantees. Mathematical results are
unbounded in the defining equalities. The target range is a separate
obligation. A failing proof reports the entry state and offending operation
without requesting an unrepresentable post-state from Z3.

The supported operators are addition, subtraction and multiplication
between equal fixed-width or equal named word types. Explicit conversions
connect I64 with IWord and U64 with UWord, subject to target range checks.
The native copy resolves word spellings using the exact selected ABI.
The source keeps its word identities. The usual cleanup provider selection
and normal, early, error and transfer rules apply. The enum declaration
set and calculation list participate in the state job key. Enum construction
also binds the declaration set into the certificate formula.

## Reproduction and boundaries

From `draft/build/server`, build with
`cargo build --locked --features unified-conformance --bin llmlang-server`
and run `python3 -B tests/unified_record_expressions.py target/debug/llmlang-server`.
The fixture recomputes body and implementation hashes and replays retained
named text. It imports a clean Git package independently with File and
SQLite, runs Linux x86-64 O0 and O3 artifacts and separately instruments
the emitted providers to observe cleanup order.

The published fixture version was
`d99550fcbcbb857a6110f17abd188c401a8cd7abf6d4b804d32f3d05b9e0663a`.
Verification produced 32 mutation and five construction checks. A second
verification reused 43 state checks including compatibility and composition.
Eleven invalid source edits and four invalid state views failed admission.
Twelve more bodies failed verification and commit. Eight had out-of-range
arithmetic, including an overflowing U64 field product. The other four broke
the enum invariant on one exit, during cleanup or at construction.

This path retains the existing unit-only aggregate layout and requires
copyable enum fields. Payloads, non-Copy enum projection, numeric enum
coercion, ordering, general match proofs, division, arbitrary conversions
and new foreign representations are outside this implementation. No new
state predicate syntax is introduced. Only the registered Linux x86-64
aggregate ABI is selected. The ordinary Z3 cache was exercised. The
optional Carcara checker was unavailable.
