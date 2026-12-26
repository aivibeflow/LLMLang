# Ordinary fixed-width scalar forwarding

At a2e4b5cae8b7b4f14352cee5fed5dc5f02733064, an ordinary scalar call
retains a selected implementation and required contract in the native graph.
A set of these edges does not distinguish a call using slots [1,0] from one
using [0,1] or [1,1]. The observed generated Rust for a direct and imported
reversal was correct. The missing check concerned changes to the assembled
unit after lowering.

The server checks synchronous ordinary unified functions with two or more
fixed-width integer parameters and an integer result, with one return of
a parameter or a direct or package scalar call whose arguments are parameter
bindings. Widths are 8, 16, 32 and 64 bits, signed and unsigned. Other
expressions, multi-statement bodies, total and asynchronous forms, target
words, generic and ownership-bearing arguments retain their existing checks.

The check derives both ordered declarations from the immutable functions
and their resolved signatures. It validates the direct target or reselects
the imported public interface from the current target closure, validates
the retained requirement identity separately from the selected public
identity and compares the full outgoing edge set. The existing compatibility
proof still governs differing contracts. The ordered argument IDs in the
validated AST determine which caller names must occur, including repetitions.
The full returned expression must use the exact selected symbol and propagate
the checked result. No operation, executable runtime input, ABI or admission
rule changed.

## Focused reproduction

Use a fresh directory and the pinned Linux conformance toolchain.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- scalar_source::canonical_ast_tests::canonical_direct_source_call scalar_source::canonical_ast_tests::canonical_source_retains scalar_source::canonical_ast_tests::replay_rejects_package tests::unified_build_replays_only_the_exact_active_dependency_receipt scalar_emission::tests::selected_slot_permutations
python -B draft/build/server/tests/unified_scalar_slots_e2e.py draft/build/server/target/debug/llmlang-server /tmp/scalar-slots
```

Five Rust tests passed. Mutations independently swap same-type caller and
provider parameters, change the Rust ABI, exchange or duplicate arguments,
substitute a callee or insert casts. Changed required contracts and an
altered selected provider link are also refused.

The MCP fixture authors two target-specific provider functions and five
client functions on each store. The direct call forwards [1,0] to a
second-slot projection. The imported calls use [1,0], [1,1] and [2,1,0],
including an I32 between two U32 slots. An initial portable imported caller
was correctly refused for lack of an aarch64-linux provider. The fixture
scopes just the imported callers and their providers to Linux x86-64.
The direct pair remains portable.

Each opposite store imports a clean Git checkout as unchecked, reopens
with equal tables and verifies twice. Altering the expected provider pins
fails with MissingDependency. The integer boundary witnesses are unchecked
native observations. The direct false result has a confirmed source
counterexample (x = -1, y = 0). The false imported result is UNKNOWN.
The local scalar replay cannot resolve the external interface as a local
function, so it leaves the model unconfirmed. Both failed commits return
VerificationFailed. The [historical managed receipt mismatch](implementation-080-io-emission.md)
is independent and unchanged. This run uses only freshly authored histories.

The final File and SQLite authoring runs each produced eight VERIFIED
rows for four provider obligation IDs and 22 VERIFIED rows for 11 client IDs.
The normalized histories matched under toolchain
`b75a440730dbf0ebc4ff45e2a8be04a8b0468b29fc70a647dffc5528617c29ff`.
Both recovered builds matched all build inputs and generated source digest
`0870233ecfc4e192050be738bf729c55bbc7ef091fd2076780dcf691f070367b`.
