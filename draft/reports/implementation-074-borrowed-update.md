# Exclusive byte update across a local call

This focused U150 follow-up to [fixed arrays](implementation-074-array-writes.md)
starts at `5977f520d0389f94af5900d0c2873718abab5849`. It uses the existing
[sequence assignment rules](../adr/implementation-073-075-sequences-loop-family.md)
and the exact `append_initialized_byte(dst, prefix, byte)` contract.

## Checked operation

The [named reader](../src/library/named_function_text.rs) reconstructs a
synchronous function with signature
`(dst: &mut [U8], prefix: USize, byte: U8) -> USize`. It recognizes a
complete reborrow, followed by a checked addition at the selected slot
only when the returned cursor advances. The caller supplies zero to
the leaf. The explicit sum and compound update reconstruct the same AST.

```rust
{
    let written = call("2b5ad4c52b078aa53662d1aa5efbf2b7776eb41c17d5c39de415549a59df4bcf",
        "5592d786615230d0432f7d104cf125b4d64c99f5a7f6f2431bb39a4ed6a901bc",
        &mut dst[..], prefix, 0u8);
    if written != prefix { dst[prefix] += byte; }
    written
}
```

* The [direct signature](../src/library/canonical_ast/direct_call.rs)
  has one exclusive operand and two values. The sole storage argument
  denotes the complete initialized slice. Neither scalar can alias it.
  The callee receives the same length and base, and the caller cannot
  read the slice during the loan.
* [Resolution](../src/server/byte_update.rs) requires the named local
  leaf, its exact implementation, contract, signature and portable target.
  Its entire body is a length test, at most one byte write and a scalar
  return. It cannot retain storage, suspend, reallocate or call out.
  The caller reads its slot only after the call returns.
* [Sequence verification](../src/server/sequence_proof.rs) constrains
  the post-call map and cursor by the leaf contract at byte zero. It
  proves the selected access is in range and the byte sum fits. Equality
  of the entire final map with the specified single store or unchanged
  input covers all other cells. A body receipt for the exact leaf,
  contract and rule is required even when the caller query succeeds.
  Publication and native admission check both bodies. The selected
  private provider is emitted even without an interface binding.

## Reproduction

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests direct_call::
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- unified_source::tests scalar_source:: scalar_replay:: scalar_frontend:: boogie_lower:: named_lowering_catalog loop_identity_rules_collapse_spellings_and_desugaring changes::tests::unified_ sequence_proof::borrowed_update sequence_proof::join_needs array_proof --test-threads=4
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- sequence_proof::borrowed_update --ignored
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_borrowed_update_e2e.py "$server"
python3 -B draft/build/server/tests/unified_array_updates_e2e.py "$server"
python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py "$server" --state-store file
python3 -B draft/build/server/tests/unified_owned_byte_vec_e2e.py "$server" --state-store sqlite
python3 -B draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py "$server" --state-store file
python3 -B draft/build/server/tests/unified_stdlib_byte_sequence_e2e.py "$server" --state-store sqlite
```

The [MCP test](../build/server/tests/unified_borrowed_update_e2e.py)
uses the maintained stdlib append source and the existing ByteVec copy
and move fixtures. File and SQLite independently publish version
`90a12135d29a3a10285d837178812c77181e46a491b53cc3528b3421900ec772`.
The independently checked caller BodyHash is
`56cd37d1bd4a6367fa3649d6132c974166f0be769b740653aa833cc5db283baf`
and ImplHash is
`7d9eb9fc7d7680bd40fc849e3a1ee4fa0ab5862dfa29f883c2fd60d03622fc76`.
Independent verification runs can differ. Each Git round trip restores
its own complete tables, including its history, before fresh verification.

Fourteen refused edits per store exercise shared, partial, aliased and
uninitialized operands, invalid guards, index, width and result, and
stale or unsupported providers. Five altered verification conditions
admit counterexamples. Missing, unchecked, wrong-kind or mismatched
provider evidence cannot discharge the dependent proof.

The native harness copies into an owned ByteVec, passes an interior
mutable slice and moves the owner after return. It checks the cursor,
all ten bytes including both sentinels, allocation address and capacity.
Nine lengths, eleven positions including maximum USize and every byte
give 25,344 trials per Linux x86-64 build, 101,376 across both restored
stores and O0/O3. Each build also rejects a witness retaining another
mutable loan of the same storage (Rust E0499). The owner-to-slice
composition is in the Rust harness.
The reborrow and post-call update are in LLMLang.

This checkpoint does not generalize mutation to arbitrary vector
capacity, partially initialized storage, overlapping loans, NonCopy
elements or suspension. It supplies no foreign-memory authority or
Linux File read_exact proof.
