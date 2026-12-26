# Typed provider features in the hosted compiler graph

This check follows the [compiler closure](implementation-076-compiler-closure.md)
at `b5634649d80c71b2a835ed79f0bf87e63b37414c`. It covers the Linux x86-64
`linux-framing` and `linux-descriptor-bootstrap` compiler selections.
[Recorded evidence](implementation-076-provider-features.json) lists the
exact VersionHashes, selected graph digests and provider implementation pins.
The two selections share all 15 selected provider implementations.

## Direct requirements

The [descriptor analyzer](../src/server/dependency_upgrade/effects/file_body.rs)
checks the named projection and typed operation, descriptor representation,
access and result declarations. The [byte analyzer](../src/server/dependency_upgrade/effects/byte_body.rs)
checks the loan against the parameter binding and visits the pushed value.
Neither path grants lowering or verifier eligibility.

| Selected stdlib operation | Direct features | Source of requirement |
| --- | --- | --- |
| `append_bytes` | `lang.type.u64` | The room calculation and slice length use USize. The output is an exclusive loan. |
| `io.stdin`, `io.stdout` | `lang.type.i64`, `lang.type.u64`, `lang.cleanup` | The fcntl argument is U64 and its status is I64. Flag failure or access rejection disposes the owned duplicate. Success transfers it. |
| `File.dispose` | `lang.type.i64` | Explicit release discards the signed close status. The owning exit schedules automatic disposal. |
| `io.read`, `io.write` | `lang.type.i64`, `lang.type.u64` | The borrowed transfer uses a USize length, signed syscall status and U64 count. |
| `io.write_all` | `lang.type.u64` | The suffix cursor and transferred count are unsigned. The pinned writer consumes the signed status separately. |

For each profile an independent pass read archived bindings and call obligations,
checked the typed bodies against named source and callee signatures, and
compared all 15 implementation pins and 10 outgoing call obligations to
the derived results. The stored `resolved_calls` lists only those explicit
obligations. Lifecycle selection separately includes the generated cleanup
and generic dependencies.

```mermaid
flowchart LR
    A[35 compiler roots] --> B[45 via 70 explicit call obligations]
    B --> C[50 with lifecycle and generic dependencies]
    C --> D[42 complete direct summaries]
    C --> E[8 incomplete direct summaries]
```

## Limits

The two primitive bodies `builtin.syscall` and `builtin.trap` need reviewed
primitive capability evidence. The raw ABI wrappers `syscalls.close`,
`syscalls.fcntl`, `syscalls.read` and `syscalls.write` retain unresolved
syscall or buffer operations. The generic `stdlib.to_vec` and
`stdlib.extend_from_slice` require clone evidence for the selected type.
All eight retain null direct features and diagnostics.

The known union includes `lang.cleanup` beyond the example signed and
unsigned 64-bit minima for both [ADR-076](../adr/076-target-profile-capability-bitset.md)
members and their intersection. Both source scopes match 12 portable
bindings and lack a registered target and compiler entry. The transitive
result remains incomplete. This check grants no source profile, archive
admission or strict `only_features` result.

## Reproduction

```sh
cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features verified-scalar-host --lib -- --include-ignored --nocapture \
  maintained_compiler_closure maintained_provider_features
```

The [focused checks](../src/server/publication/compiler_closure_tests.rs)
include withholding the referenced structure declarations or the selected
writer while retaining the caller. Both cases must yield incomplete rows.

Use [ordinary import regeneration](../../tools/bootstrap/rebuild_function_features.py)
with the [catalog](../build/server/tests/fixtures/maintained_feature_profiles.json)
in dependency order. For both compiler selections include builtin, syscalls,
stdlib and bootstrap_rust_compiller. For linux-core, linux-examples,
linux-descriptors and darwin include each available builtin, syscalls and
stdlib. File and SQLite stores must agree byte for byte. The six stdlib
indexes include the same supported forms in other bindings, including
stderr and a portable append. Only derived sidecars and the two inventory
hashes change within the publication data.
