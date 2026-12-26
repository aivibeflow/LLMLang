# Reconstructing a nested result in an imported callback

The [earlier callback checks](implementation-073-075-native-callbacks.md)
passed an embedded Pair through unchanged. Starting at
`47f4924ae5d5bdf4f3f888531d84a58d17e32eb1`, this change allows a pure,
unary callback to construct the Pair from its own fields inside a Frame
result. Both records have exact Linux x86-64 System V layouts. The
[canonical projection](../src/library/checked_record_transform.rs)
preserves the existing whole-field encoding. A nested constructor binds
the exact declaration and the ordered list of destination and source
names. Every source must project from the corresponding subobject of
parameter zero. One level of explicit reconstruction is supported.
Whole-field copies may still contain further nested plain records.

## Selection and replay

```mermaid
flowchart TD
    A[Owned Pair or snapshot of a borrowed Pair] --> B[C adapt]
    B -->|Owned Frame| C[Noncapturing checked application]
    C --> D[Consumer with retained callable requirement]
    D --> E[Selected imported transformation]
    E -->|Owned Frame| B
    B -->|Owned Pair| F[C client]
    G[Provider body proof and public promise] --> H[Publication selection]
    I[Invocation and refinement proof] --> H
    H --> J[Replay against linked rows]
    J --> E
```

The [field model](../src/server/dependency_upgrade/callbacks/records.rs)
expands signed I32 and I64 leaves. The provider exchanges x and y of the
embedded Pair and exchanges the outer a and b. Z3 checks the reconstructed
fields against the declared postconditions. Boogie checks the retained
invocation premise over the full input domain and the provider implication
over independent inputs and outputs. The implementation query separately
substitutes the actual projections. A wrong x projection must yield a
counterexample with unequal value.p.y and result.p.x and block publication.

The [selection](../src/server/publication.rs) binds both query digests,
the body digest, both contracts, signature, layout hashes and source
effects to the selected site and dependent binding. [Native lowering](../src/server/native/checked_callback.rs)
recomputes that evidence on linked rows. The closed constructor has no
calls or implicit cleanup. The provider closure includes `lang.type.i64`
for the Frame leaves. The consumer retains `lang.indirect_call`.
These facts describe the selected LLMLang source. They establish no
effect bound for arbitrary C code. [ADR-077](../adr/077-checked-callback-contract-syntax.md)
keeps the enclosing contract separate.

## Focused replay

Run with Rust 1.85.1, GCC 14.2.0, Z3 and Boogie.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail aggregate_callback checked_forward
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail_rebuild --test-threads=4
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail_imported_nested typed_foreign_tail_imported_record_refusals publication::callback_tests checked_callback_package_repin --test-threads=4
```

The [ordinary in-process MCP tests](../src/server/foreign_tail_tests.rs)
create, verify, commit and reopen vendor and client packages. The C
provider independently asserts size, alignment and offsets, invokes a
Frame to Frame function pointer, then checks all four result fields.
Frame is 24 bytes with stack argument and indirect result via RDI.
The C client compiles against the generated header. For inputs (17,30)
and (4,7) it expects (143,226) and (120,200), respectively.

The outer Pair may be owned, shared or exclusive. Both borrowed forms
snapshot a live initialized Pair before calling C. Null and misaligned
addresses must abort. Validity, permissions and absence of conflicting
access remain caller premises. Neither the original address nor a
loan crosses the callback boundary. Native artifact status remains
`unchecked`. No resource transfer, cleanup implementation, attached
state invariant, mutable foreign storage, retention, capture, unwinding
or external invocation guarantee is established. The Linux File loan
gate and hardware authorities are unchanged.

## Observed coverage

All three groups passed with 29, 4 and 8 tests respectively and no
ignored cases in those selections. The three new successful input modes
each ran on File with the static provider and SQLite with the shared
provider at O0 and O3. Those 12 combinations exercised 24 successful
callback invocations. The borrowed cases also checked 16 aborts. The
opposite store and linkage pairings were outside this run.

The tests rejected changes to both proof queries, provider inputs, body,
layouts, features, calls and cleanup. Additional controls damaged the
nested declaration's state, cleanup and copy policy on private copies of
the published package. The public edit controls exercise malformed
constructors, captures, a changed target, incompatible prototypes and
stale native selection. The earlier scalar and pointer matrices were
not rerun.
