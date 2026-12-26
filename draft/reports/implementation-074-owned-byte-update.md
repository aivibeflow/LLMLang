# Move, lend and return an owned ByteVec

This focused U150 checkpoint extends the [borrowed update](implementation-074-borrowed-update.md)
at `8d3616dddd3f5e58cb11df92a613c746b8da1450`. [ADR-052](../adr/052-ownership-and-memory-model.md)
defines unique ownership, last use, reborrowing and destruction. The
[sequence and owner rules](../adr/implementation-073-075-sequences-loop-family.md)
restrict this owner representation to byte elements. The existing
`role_compatible` table allows an exclusive sequence view over owned
storage of the same element type.

## Accepted operation

The ordinary source signature is
`(value: ByteVec, prefix: USize, byte: U8) -> ByteVec`. The following
caller uses the private checked reborrow provider.

```rust
{
    let mut storage = value;
    let written = call("7d9eb9fc7d7680bd40fc849e3a1ee4fa0ab5862dfa29f883c2fd60d03622fc76",
        "5592d786615230d0432f7d104cf125b4d64c99f5a7f6f2431bb39a4ed6a901bc",
        &mut storage[..], prefix, byte);
    return storage;
}
```

The [named projection](../src/library/named_function_text.rs) retains
the local names. The [typed call checker](../src/library/canonical_ast/direct_call.rs)
permits this owner argument only in the complete move, call and return
body. It checks the exclusive view of local 3 and both scalar operands.
The original owner is never used after its move. The loan is confined
to the call and its scalar result cannot carry an alias. The owner
returns once after the call. No clone, resize or additional allocation
is available in this body.

[Resolution and lowering](../src/server/owned_byte_update.rs) require a
portable synchronous named writer with its exact implementation and
provided contract. The caller has the existing empty function contract.
Its structural ownership and frame proof is mandatory even without an
explicit postcondition. It cannot provide an arbitrary public claim.
Both the original stdlib leaf and the checked reborrow can be selected.
The latter calls the leaf with zero and adds the requested byte after
the inner loan ends. The only writes are through the initialized slice.
Neither provider receives the vector descriptor or can retain storage.

The [sequence verifier](../src/server/sequence_proof.rs) checks the
writer after the leaf, then checks the owner against the writer.
Publication and native build require the selected owner's body and
contract identities and the exact chain of writer and leaf receipts.
The solver uses the writer's proved frame, one arbitrary observation
index and a symbolic length bounded by capacity. It proves every
selected write lies in the initialized extent and every other cell
is preserved. Allocation identity and unchanged capacity follow from
the move and restricted slice interface. Native lowering propagates
errors with the local still owned, so Rust drops it on that exit.
Both admitted providers are proved successful for this composition.
No runtime error injection is claimed.

## Evidence

The [ordinary MCP test](../build/server/tests/unified_owned_update_e2e.py)
authors two exports and two private providers. Each store rejects 23
invalid edits including partial loans, wrong indices and widths, use
after move, aliases, escape, stale pins and incorrect contracts.
A separate false public claim fails verification and commit. The
independently constructed typed body checks roles, order and references.
Renaming locals and changing trivia preserves identity. Switching
providers changes it.

| Object | Digest |
| --- | --- |
| Package | `f51d3c5c83f90c5f0a2aa13dbb016b40a98c62062f523203347d1f1f48764e2a` |
| Nested BodyHash | `d8b0d48fa4b333a5694679a7aaebc7209a16dd0163db985a48df7e474fd8a524` |
| Nested ImplHash | `02622e7c9751817ed311267e80c77a7535cd314cd8e419d0d801b39332589385` |
| Direct ImplHash | `05d7f05698cefc6d1aa0621fda9e6c77e6deaf6a3673b7b1f2a998e71d2788e1` |

File and SQLite each import the opposite Git export unchecked, reopen
with the same tables, reauthor the named text, verify and build on
Linux x86-64 at O0 and O3. The harness supplies owned vectors and
observes returned owners. All slice creation, lending, nested calls
and updates occur in LLMLang. Nine lengths, two reservation sizes,
eleven indices through maximum USize and all 256 bytes give 50,688
trials per build. Two calls per trial give 405,504 calls overall.
The test observes content, pointer and capacity, checks no early
release and tracks a single release after the returned owner is
dropped for nonzero capacity. Each build also rejects a native use
after move. Four altered solver queries admit counterexamples.

## Reproduction

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests direct_call::
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: scalar_replay:: scalar_frontend:: boogie_lower:: named_lowering_catalog loop_identity_rules_collapse_spellings_and_desugaring changes::tests::unified_ owned_byte_update:: sequence_proof::borrowed_update sequence_proof::join_needs array_proof --test-threads=4
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- owned_byte_update:: sequence_proof::borrowed_update --ignored
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_owned_update_e2e.py "$server"
python3 -B draft/build/server/tests/unified_borrowed_update_e2e.py "$server"
python3 -B draft/build/server/tests/unified_array_updates_e2e.py "$server"
python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py "$server" --state-store file
python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py "$server" --state-store sqlite
```

General subviews, spare-capacity access, growth, other element types,
escaping loans, suspension and foreign calls remain outside this path.
Linux File read_exact still requires independent foreign loan evidence.
