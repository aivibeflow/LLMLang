# U149 active size source and scoped Linux replay

ADR-080 assigns `USize` the existing fixed 64-bit unsigned semantics.
The active MCP signature reader, package staging and unified record reader
now check the same decoded parameter and result types. The check includes
nested type expressions and structured payloads. Names of parameters,
dependent extents and managed roles retain their spelling. The reader
rejects legacy or lowercase size type tokens and the reserved signed size
name before publication. Machine words and `U64` keep distinct identities.

The active annotation parser and renderer translate at the source boundary.
The v1 AST continues to encode the scalar as `usize` and the optional result
as `Option<Usize>`. The matching active result annotation is `Option<USize>`.
These wire choices preserve BodyHash preimages. Historical signature
resolution continues to verify the exact original text. The builtin
migration resolves each original signature before restamping the three
unbound BD-7 templates. The raw syscall keeps its separately selected
prototype. No historical package or catalog was rewritten.

## Reproducible scope

Run from the repository root on Linux x86-64 with the project's native
verification dependencies available.

```sh
(
  cd draft/build/library
  cargo test --locked --test unified_size_spelling --test unified_profile --test graph --test persistence
  cargo test --locked --lib -- signature::tests sum_wire_spellings sequence_surfaces_collapse
)
(
  cd draft/build/server
  cargo build --locked --features unified-conformance --bin llmlang-server
  cargo test --locked --lib -- size_spelling:: bootstrap_size_boundary:: the_shipped_builtin_records_exact_primitive_assumptions registered_system_signatures_replay_only_in_the_historical_profile callable_source::tests unified_syscall --test-threads=2
  report="$(mktemp -d)/rehearsal.json"
  LLMLANG_USIZE_MIGRATION_REPORT="$report" cargo test --locked --lib -- --ignored usize_publication_rehearsal
  cmp "$report" ../../../review/2026-12-15-u149-manifest.json
)
server="$PWD/draft/build/server/target/debug/llmlang-server"
for test in unified_size_spelling unified_stdlib_byte_sequence active_linux_io_boundary unified_size_closure
do
  python3 -B "draft/build/server/tests/${test}_e2e.py" "$server"
done
```

The scoped closure test starts with two empty catalogs, one File and one
SQLite. Each authors the raw builtin, the reviewed syscall subset and stdio
through MCP. The stdlib workspace then adds the two reviewed byte functions.
The test checks their original signature hashes and body text, checks all
named stdlib records against archived frames and independently computes the
active signature, body, implementation and selected byte interface hashes.
It compares both publications including build inputs and archive files,
excluding only verification history from the cross-run file comparison.
Each independent Git clone must match its complete original directory.

| Publication | VersionHash |
| --- | --- |
| builtin | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| syscalls | `5740ad6ac92ab064dd72a45b9bd62bd767c55bd82beedb8b32e9c6b8eb421afe` |
| stdlib | `a81c29c65553b0f90de16d8274040c22685801947bf815d504b05f0e69af8838` |

A cold SQLite catalog refuses missing dependencies. It then imports the
File-authored Git copies in provider order. The controls substitute the
historical byte prototypes, stdlib version, syscall provider version and
first-byte implementation in the build receipt. The exact O0 rebuild
executes byte search, bounded mutation including the maximum unsigned
index, stderr acquisition, write and close. The two byte functions have
body and public refinement checks. File transfer proofs remain conditional
on the reviewed foreign premises. Imported packages and native artifacts
retain the status `unchecked`.

The 18-package historical rehearsal reproduced the checked-in comparison
manifest byte for byte, SHA-256
`9098d3d35212aa9bb66fcf055d684a446b547f92663c22d0fb722d1c673d1084`.
It records 73 signature remaps and 92 source bodies. Only builtin publishes
and restores in that migration. The first refusals are missing system
linkage in 11 closures, the pinned historical syscall catalog in four,
the legacy structure projection in one and the unadmitted `F8E4M3FN`
surface in libm. The smaller MCP-authored Linux graph above does not
establish admission of those historical closures.

This scope excludes final catalog regeneration and the final cold matrix.
Historical syscall pointer names, bootstrap compiler input literals and
historical comparison projections remain edition-specific. The migration
rehearsal measures the remaining closures separately. It does not authorize
additional syscall providers, Darwin linkage, unsupported type projections
or bootstrap publication.
