# Exact layout and declaration replay

U030 and U031 checkpoint from `cc68bce5c3daf2f146a88a5868bba41c4db88725`.
The [wire profile](../adr/implementation-073-075-unified-profile.md)
allows exact record shapes across editions. The [server registration](../src/server/lib.rs)
still admits unified MCP authoring only in the callable-effects edition under
the conformance gate. This checkpoint preserves that distinction.

## What changed

Stored unified drafts lack a live directory to compare on restart.
The previous restart check replayed function text and idempotency inputs
but skipped declaration identities. [Recovery](../src/server/publication.rs)
now checks both stored rows and claimed roots to decide when to reconstruct
the local graph. It validates constant names and compares the recomputed
VersionHash and canonical selection with the stored version. This uses
existing graph validators, including owner-bound static keys and layout
geometry, and leaves unpinned draft imports unresolved.

The [transaction test](../src/server/transaction_tests.rs) changes a key,
changes content, removes a row and adds an unknown field for each of seven
families. All 28 changes per store refused restart without modifying the
damaged state or creating a pending publication. Restoring the test's saved
state reopened the drafts, including a declared unpinned import of an
available provider.

| Family | Changed content in the restart control |
| --- | --- |
| structures | Declaration identity hash |
| structure_layouts | Layout descriptor |
| structure_types | Referenced layout hash |
| structure_bindings | ABI version |
| exports | C symbol |
| static_variables | Literal initializer under the old content key |
| constants | Qualified name under the old digest |

## Cross-store MCP replay

The [HTTP test](../build/server/tests/unified_layout_storage_e2e.py)
authors, verifies and commits three independent packages in each backend,
commits their dumps to temporary Git repositories and clones them into
fresh checkouts for import into the opposite backend. The two authoring
runs compare all stable files. Verification run files and the historical
snapshot metadata can vary between independently timed attempts. Each
restore compares every raw row including history, the original snapshot
or version identity, and all unified live files against its checkout.

| Registration | Positive coverage |
| --- | --- |
| V16, 2.5.9.1.1 | Selected exact Header declaration, layout with network-order port, type, binding, and C aggregate-return export. Independent C checks four-byte size, alignment two, port bytes 12 34 hexadecimal and tag 7. |
| Unified, 2.5.8.1.1 | Selected linux_net.SockaddrIn with Linux x86-64 System V ABI version 1 and a separate C scalar export returning 3. VersionHash `297f743416808278ec50627d5fe3bd6149c8a6aca1a99982ddcf21945d538a92`. |
| Unified, 2.5.8.1.1 | Verified invariant-bearing State construction and named I32 constant. Changing the static field from 7 to 8 and the limit from 17 to 18 preserves the structure and changes both content keys and VersionHash from `f6f2ff609816b6812be54f78f7b0b88217db1d8184b80790c51f617c2a6493a8` to `af0097de723f102bb1e5226709cfac45a3e7f728d9864807a7878d776158f6ff`. |

Each direction checks three cross-edition relabelings and twelve populated
table instances with three changes apiece (unknown field, truncated record,
empty table with matching empty index). The 39 rejected imports preserve
durable state and prior rows. A verified successor replaces the data package.
An attempted reversal using stale predecessor inputs fails, and the exact
successor survives another restart. Each C witness runs at O0 and O3.

## Scope and reproduction

The suite explicitly refuses unified 2.5.9.1.1, static and constant authoring
in V16, and a call in a unified static initializer. Combining all seven
families in a single unified exact-edition publication still requires an
adoption decision. The tests establish neither arbitrary unified record
selection nor mutable static observation, foreign ownership or Darwin execution.
Historical codecs, catalog rows and proof reuse remain unchanged.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test graph -- exact_layout_archive v16_signatures graph_resolves_exact_constant selected_member_edges
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- transaction_tests:: verification_runs::
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=draft/build/server
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_layout_storage_e2e.py "$server"
python3 -B draft/build/server/tests/unified_static_contract_e2e.py "$server"
```
