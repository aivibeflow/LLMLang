# Unified publication recovery and named record replay

Focused U134 and U150 implementation from
`38bc831826a04813fee3bc7d0a5f4fdb69d97d29`. The
[accepted wire rules](../adr/implementation-073-075-unified-profile.md)
and [Protobuf schema](../build/library/proto/spg.proto) remain unchanged.
All MCP runs use the unified conformance build. AG-3 still gates production
use.

## Durable state

A pending journal contains an entire successor state. Equality between
its root and the installed package alone could allow replay to discard
another publication or replace workspace receipts. On a switched unified
publication [recovery](../src/server/lib.rs) now checks the predecessor
and [reconstructs the transition](../src/server/live_publication.rs)
before saving the successor.

| Durable observation | Action |
| --- | --- |
| Predecessor still installed | Keep it and retire interrupted staging as before |
| Installed publication matches the journal | Check retained rows, exact transition, resolved calls and publication closure before advancing |
| Successor already persisted | Accept identical state after revalidation and retire the journal |
| Switched package with incomplete successor or unresolved selected provider | Refuse replay and retain the journal and durable state |

The transaction changes one catalog slot. Activation applies the normal
supersession rules. A commit can close one matching open workspace and
append verification evidence. The revision report must name that workspace
and revision, pass the writer's status gate, link runs to obligations and
account for every newly recorded run. Prior evidence and request receipts
must survive. This comparison uses the trusted local predecessor and
journal. It cannot authenticate two independently replaced copies.

Cold reopen checks stored definition and selection identities, replays
unified workspace function rows, and checks the request digest, package,
workspace and revision of retained idempotency receipts. It does not
re-execute arbitrary historical edits or grant proof authority to a report.
Recovery resolves the switched root against the unchanged providers. An
unrelated older caller can still pin a retired provider. Using that caller
continues to require its own selection checks.

## Controls

[Process-exit tests](../src/server/transaction_tests.rs) use the server
writer and stop the child before and after the directory switch, state
write and staging retirement. Additional controls change one journal or
draft fact at a time. Each store must preserve the predecessor and pending
record on refused replay, then recover the exact saved state after the
test restores its inputs. The tests include a proof-bearing commit and an
import whose provider is missing in both recovered state records.

[HTTP MCP](../build/server/tests/unified_recovery_e2e.py) authors a caller
with a direct call and a package call, stores both packages in Git and
imports fresh checkouts into independent File and SQLite servers. The
test compares all raw rows, including observed history, checks selected
graph links, reopens, replays native inputs and compares the reimported
files byte for byte. Imports remain `unchecked`.

Each store exercises 19 refused imports. One lacks its provider, seven
truncate different files, ten alter typed function records and one repeats
a truncated import after publication. The typed records use an independently
decoded and re-framed LZ4 block. The changes cover missing and unsupported
text versions, direct and package references, contract and signature pins,
BodyHash and ImplHash. Three additional build requests omit a binding,
substitute the generated source digest or omit a provider receipt.

## Reproduction

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- unified_function_wire_tests unified_version_wire_tests unified_import_wire_tests storage::tests
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- transaction_tests recovery state_storage unified_exchange unified_build_receipt unified_build_replays unified_state_write_failure named_recovery unified_publication_fails_closed unified_publication_replaces verification_runs::tests --test-threads=4
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_recovery_e2e.py "$server"
python3 -B draft/build/server/tests/unified_named_writers_e2e.py "$server"
python3 -B draft/build/server/tests/unified_local_identity_e2e.py "$server"
```

## Results and limits

The 26 library tests and 26 server tests passed. All three HTTP MCP suites passed on each
store. The recovery suite rejected 38 imports and six build requests in
total and produced two Linux x86-64 executables that exited with status 3
and no output. The named writer and local identity suites preserved the
existing spelling through races, duplicate discovery and restart.

This checkpoint leaves the independent named presentation decision open.
It does not cover every AST or foreign form, every native artifact
selection or cache, a maintained catalog migration, a full cold matrix or
Darwin execution. No proof, foreign authority or hardware gate changes.
