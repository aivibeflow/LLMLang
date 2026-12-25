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

The initial writer tests above precede pointer integration. The merge
below retains the callback checkpoint's ABI, graph and proof rules.
Named rendering adds no new AST opcode or lowering rule. Unsupported
new projections fail before insertion. These focused checks leave the
complete edition and target matrix, native Darwin and release decisions
to integration.

## Pointer and scalar integration

This merge preserves both `eba578b40ff48a14774d8387a8336fbd12eaa17b`
and `a86dbf7ddad2437e04445de6a850f9e943d116fe`. Source classification
retains the byte program, file buffer, foreign tail and pointer checks.

The pointer identity renderer accepts the admitted single pointer
binding and emits its original name in a return statement. It checks
the exact signature and empty contract. Explicit unsafe callback
applications preserve their scope. The wire controls exercise constant,
mutable and nested pointer types, malformed expressions, substituted
bindings, wrong signatures and contracts. They compare the old AST and
new named encodings for the same identity, then re-encode both.

[Named pointer replay](../build/server/tests/unified_named_pointer_e2e.py)
uses independently authored packages with two different closure spellings,
including inside C adapters. It compares bindings, interfaces, imports
and implementation identities. It replays Git checkouts on each store,
checks the exact dump after import, races two imports with identical
predecessor inputs, and checks both static and shared provider receipts.
It also exercises a bad convention, missing target, capture, absent unsafe
scope, attempted pointer access and a stale callback map.

[Catalog replay](../build/server/tests/unified_named_writers_e2e.py)
also exercises a second owner of the same implementation. An independently
authored conflicting spelling fails admission. The identical record can
be shared and survives restart. A failed replacement and an identical
import leave the generation and verdict caches warm for the original
verified workspace. This does not specify a display preference among
independent catalogs.

### Overlapping byte grammars

A checked prefix guard and a Linux byte-record program can carry identical
named text and prototype. The replay path reconstructs the dedicated
range only when the typed guard, canonical text, empty reference lists,
metadata and freshly computed BodyHash agree. Other records still require
their own checked projection. The ordinary identity verifier still
recomputes the complete ImplHash. The new wire test builds both projections
from one named block, checks distinct hashes and exact round trips, and
rejects changed trivia. This keeps both historical encodings readable.

The exact bootstrap prefix rewrite with a stdlib import uses its dedicated
writer. This prevents an invalid rewrite from taking the general byte
record path after the dedicated parser rejects it.

### Integrated checks

Run the focused tests from the repository root.

```sh
cargo test --locked --manifest-path draft/build/library/Cargo.toml --lib -- abi_contract native_candidates foreign_tail checked_callback named_ semantic_identity record::tests
cargo test --locked --manifest-path draft/build/library/Cargo.toml --test unified_profile --test persistence --test graph
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- typed_foreign_tail unified_callback_export unified_shared_provider_is_bound unified_foreign_declaration unified_native:: unified_build_receipt_records unified_archive_staging unified_transitive_foreign linux_shared_imports abi_evidence_is_canonical a_foreign_declaration_migrates dependency_upgrade::tests checked_callback native_static_mcp callback_matrix::matrix_ named_ body_index_ transaction_tests:: unified_exchange_recovery --test-threads=3
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- named_recovery named_and_archived body_index_ checked_callback_pointer_indirect checked_callback_exact_package_selection typed_foreign_tail_closed_callback unified_exchange_recovery --test-threads=3
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server="$PWD/draft/build/server/target/debug/llmlang-server"
for suite in named_pointer named_writers compound_text guarded_float named_syscall stdlib_bounded_append stdlib_vector size_spelling simd_store owned_byte_vec stdlib_byte_sequence launch_arguments ordinary_scalar duplicates byte_program cycle decimal_suffix guarded_byte_range guarded_byte_read shared_byte_order stdlib_digit utf8_transfer bootstrap_fields byte_builder
do
    python3 "draft/build/server/tests/unified_${suite}_e2e.py" "$server"
done
python3 draft/build/server/tests/unified_target_word_e2e.py "$server" --qemu-i386 /tmp/named-qemu/usr/bin/qemu-i386
```

The word test used the Rust i686 Linux musl target and Debian's
`qemu-user` executable extracted under the temporary directory. The
native host could not execute the i686 witness directly. The callback
selection passed 95 tests, including all 324 scalar and 100 pointer
combinations, before the two byte grammar fixes with four threads and
again on the final code with three threads. The final library selection
passed 72 unit, 38 graph, 11 persistence and 41 unified profile tests.
The additional 21 server tests passed and overlap the first selection.

Twenty-five HTTP controls passed through this integration, including the
word witnesses and the rerun of the guarded float checks after the first
attempt reached the verification deadline under concurrent load.
The two new named suites, guarded ranges and general byte programs passed
again on the final daemon. The longer stdlib vector control passed on merge
`4f3b384ebee910c2194634c150c9312c8ecf36ce`. It refused the altered
source, bound and suffix, restored the builtin, stdlib and bootstrap
packages from clean Git checkouts with both stores, and checked all
14 bootstrap functions for named text. The original prefix rewrite
and source rewrite oracles executed at O0 and O3. The optional historical
stage0 comparison and external size-boundary inputs were omitted. The
suite selection does not cover every release artifact or edition.
