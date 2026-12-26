# Ordered reads and writes of initialized scalar arrays

This focused U150 checkpoint extends [mutable scalar locals](implementation-074-mutable-scalars.md)
at `8f640f50a07a023fa4228c299ce004f9091f9d0c`. It uses the adopted
[assignment and sequence rules](../adr/implementation-073-075-sequences-loop-family.md)
and [ADR-074 identity](../adr/074-bodyhash-and-duplicate-discovery.md).

## Scope and proof

The [source adapter](../src/server/scalar_source.rs) accepts local fixed
arrays initialized by a list of scalar expressions or by repeating a
literal. The implementation limits expansion to 1 through 256 elements.
The [typed projection](../src/library/canonical_ast.rs) checks every
initializer in the enclosing scope, then introduces one fixed extent and
one element type. Only a live mutable local can be the base of a write.
This fragment cannot copy, lend, pass or return the array as a whole.
A scalar read can be used as a pinned call argument.

Both the index and the result of `slice::len` have type `USize`.
An integer literal in index position can take that width. An explicit
`U64` index is rejected. A typed write requires the exact element type.
Compound arithmetic on a simple binding or literal index expands to the
same typed read and assignment as its explicit spelling. More complex
indices are permitted in direct writes only. The
[named reader](../src/library/named_function_text/ordinary_scalar.rs)
retains meaningful bindings and regenerates explicit initializers.

[Proof lowering](../src/server/boogie_lower.rs) initializes a local map in
source order. Each access saves the position and proves its bounds against
the extent of that binding. A store checks the place before evaluating
the right operand, then updates just that cell. Branches share the outer
map. The [interpreter](../src/server/scalar_replay.rs) replays failures
and propagates updates only to bindings live at the join. Native builds
require a verified body with the selected implementation and provided
contract. The stage-zero scalar compiler cannot discharge these proofs.

## Evidence

The [HTTP test](../build/server/tests/unified_array_updates_e2e.py)
uses the maintained fixed-byte and fixed-Boolean bodies in
[bootstrap_callable_body_e2e.py](../build/server/tests/bootstrap_callable_body_e2e.py).
The independently constructed byte AST hashes to
`4c574058602fe5efd7bf5defdbb55ee19e0837f086a5e69abd15039a7b3eb252`.
The test recomputes BodyHash and ImplHash for every function, reauthors
named text, and checks equal identities under local renaming, formatting
and literal expansion. Changing the selected index, extent or arithmetic
operator changes identity.

The dynamic postcondition quantifies over the input probe. It requires
the selected element to contain the updated value and every other
in-range element to retain its original value. The solver also checks
signed arithmetic, guarded division, a U16 to U8 proof conversion and a
pinned positive-input helper called after a short-circuit guard.

Each store authors and commits the same package version
`0659fcb0f43389d4c888d58359c1e00fadc206e3eb59f3ae52594caca9eb4f99`.
Each rejects 17 invalid edits without advancing the revision, including
alias and loan attempts, incomplete initialization, an incorrect call
pin and incorrect widths. Six failing packages per store produce
source-confirmed witnesses and refuse commit. These cover a read past
the end, a write past the end, a guard on another array, a bad index
before division by zero, checked overflow and a write to the wrong cell.

Each Git export is imported unchecked into the opposite backend,
reopened, compared to the original tables and verified again. Seven
exports run on Linux x86-64 at O0 and O3. Each build executes 405,762
calls, including every I8 and U16 input and six USize index samples
through the maximum. The four builds execute 1,623,048 calls.

## Reproduction

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests logical_ short_circuit scalar_ir_projection assignment array_
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: scalar_replay:: scalar_frontend:: boogie_lower:: named_lowering_catalog loop_identity_rules_collapse_spellings_and_desugaring changes::tests::unified_ array_ assignment_ --test-threads=4
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_array_updates_e2e.py "$server"
python3 -B draft/build/server/tests/unified_mutable_scalars_e2e.py "$server"
python3 -B draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py "$server" --state-store file
python3 -B draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py "$server" --state-store sqlite
```

The existing byte-slice regression uses its separate initialized-prefix
contract and checks 2,816 cases per build. General vector or slice writes
still need a verified relation between the actual borrowed storage,
its initialized extent, exclusive access and the post-call frame.
This local proof provides no authority for foreign loans, NonCopy
elements, mutable suspension or Linux File read_exact.
