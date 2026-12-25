# Unified named function writers and publication

Focused evidence for U023, U026, U027, U030, U031, U132 and U150 on
`4eab5c586d9ea302bd58b93ac85e02faa471d69c`. The tests use the unified
conformance daemon on Linux x86-64.

## Coverage

- [Online authoring](../src/server/changes.rs) now requires reversible
  named text before inserting a new unified function. Existing AST-only
  rows retain their bytes on exact supported reauthoring. The low-level
  codec still reads and reproduces historical AST bytes.
- [Checked forwarding](../src/library/named_function_text/checked_forward.rs)
  preserves the closure variable, signature names and exact target pins.
  Replay reconstructs direct references from digest literals and package
  references from the carried requirement. It checks the path and forwarded
  operands, regenerates canonical text and compares the entire metadata.
  Ordinary scalar replay retains signature qualifiers and uses only the
  parameter and result types for the scalar body.
- [Offline conversion](../src/server/migration.rs) retains the first
  staged named scalar row in deterministic conversion order. Subsequent
  spellings must validate independently and agree on every other field.
  The conversion report retains the spelling conflict. Foreign migration
  validates duplicates before insertion. Cross-package direct pins remain
  subject to the existing mapped-provider refusal.
- [Publication](../src/server/live_publication.rs) and journal recovery
  check changed rows under retained identities. A version and import pins
  cannot authorize overwriting a named row with an independently authored
  spelling. Explicit historical AST and named transitions still use the
  predecessor check and supersede drafts. No cross-catalog spelling
  precedence is specified by ADR-074.
- [HTTP MCP](../build/server/tests/unified_named_writers_e2e.py) authors
  three independent packages, recomputes each BodyHash and ImplHash,
  compares selected bindings and canonical bodies, and restores from
  independent Git clones. First publication and explicit replacement
  use separate concurrent connections on each state store. The winner's
  dump must survive reopening byte for byte. Independent authoring runs
  compare source tables separately from operational verification history.
  Repeat verification and commit must hit cached generation and verdicts.
  A changed result violating the same contract must miss and fail commit.

## Reproduction

Run from the repository root with the server verification tools available.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- named_ semantic_identity record::tests
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test graph -- callback
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test unified_profile --test persistence
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- checked_callback typed_foreign_tail named_ body_index_ identical_converted_payloads a_cross_package_pin a_local_direct_call transaction_tests:: unified_exchange_recovery
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- named_and_archived named_recovery unified_replacement_invalidates unified_recovery_handles_both equal_body_inputs an_inline_c_import
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
for suite in unified_named_writers unified_duplicates unified_ordinary_scalar
do
    python3 "draft/build/server/tests/${suite}_e2e.py" "$PWD/draft/build/server/target/debug/llmlang-server"
done
```

## Observed results

The library runs passed 46 unit tests, 3 graph tests, 41 unified profile
tests and 11 persistence tests. The first server selection passed 51 tests.
After adding the explicit historical transition control, the second passed
7 tests including one repeated recovery test. All three HTTP suites passed.
The new races passed on file and SQLite. Both stores also recovered after
a process exit following each directory switch and rejected the superseded
draft after restoring the original bytes.

## Limits

The checked forwarding forms here are those on the specified shared base.
The separate callback branch adds a pointer identity body. Its render and
replay case needs integration alongside that body. This work changes no
AST opcode, native lowering, graph admission or proof rule. Unsupported
new projections fail before insertion. These focused checks leave the
complete edition and target matrix, native Darwin and release decisions
to integration.
