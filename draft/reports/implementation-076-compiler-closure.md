# Direct byte operations and the hosted compiler closure

This implementation check starts from `577831ca7c42e2e1b06df0105ff2c6aaa498ed16`.
It uses the `linux-framing` and `linux-descriptor-bootstrap` selections
in the [maintained catalog](../build/server/tests/fixtures/maintained_feature_profiles.json).
The compiler imports use builtin, syscalls and stdlib. The framing packages
are separate consumers of the byte analyzer.

## What the hosted walk finds

The [regression](../src/server/publication/compiler_closure_tests.rs) checks
the exact imported VersionHashes, reads the call graph and runs the ordinary
Linux x86-64 publication walk with lifecycle selection. It rederives each
selected owner's feature index and checks the stored bytes. The counts below
apply to each selection independently.

```mermaid
flowchart LR
    A[35 compiler roots] --> B[45 implementations via 70 call obligations]
    A --> C[50 implementations via typed lifecycle walk]
    B --> D[Compare owner and implementation pairs]
    C --> D
    D --> E[5 additional implementations]
```

All 45 implementations from call obligations occur in the typed walk.
The additional five are `stdlib.to_vec`, `stdlib.extend_from_slice`,
`builtin.trap`, `stdlib.File.dispose` and `syscalls.close`. Reading call
obligations alone misses generic operations and cleanup. The walk selected
49 bindings, no callback or foreign slots and no static initializers.

| Hosted selection | ADR-076 selected graph digest |
| --- | --- |
| linux-framing | `49eb2979d63de88d133df3f244e9ec528a5d80f3803c37fe957fb1ae6b1a4073` |
| linux-descriptor-bootstrap | `e199da6d90dd005f513d3903d3ecf37af7b259e1899993dd855af5c95225592f` |

All 35 compiler summaries are complete. The full set of required features
remains unknown because 15 selected provider summaries are incomplete.

| Owner | Incomplete implementations |
| --- | --- |
| builtin | syscall, trap |
| syscalls | close, fcntl, read, write |
| stdlib | append_bytes, extend_from_slice, to_vec, File.dispose, io.read, io.stdin, io.stdout, io.write, io.write_all |

## Source profile diagnostic

[ADR-076](../adr/076-target-profile-capability-bitset.md#shared-crust-bootstrap-profile)
requires both members to support at least `lang.type.i64` and `lang.type.u64`.
The hosted graph's known set contains both plus `lang.cleanup`. Comparing
against the published example minima for each member and their intersection
leaves `lang.cleanup` uncovered in all three comparisons. The actual admitted
member sets and project allowlist are unavailable. The example minima cannot
establish whether either translator provides cleanup.

Under each empty-architecture source scope, only 12 portable bindings match
and the hosted entry is absent. Neither source scope is a registered build
target here. Both member diagnostics and the bootstrap intersection remain
**incomplete**. A positive result would require independently admitted
members, actual source selection and entry, complete transitive evidence
including generated operations, and the applicable entry restrictions.
No archive admission or verifier policy changes follow from this check.

## Bitwise AND and repeatable checks

The [byte walk](../src/server/dependency_upgrade/effects/byte_body.rs)
visits both typed operands of bitwise AND. Only affected bodies use the new
inference context. The decimal helper `helper_4c2f` transfers its vector
and needs `lang.type.u64`. The escaping helper `helper_8506` abandons its
first vector on an early exit and additionally needs `lang.cleanup`.
Rebuilding through [ordinary imports](../../tools/bootstrap/rebuild_function_features.py)
in file and SQLite stores produced identical bytes. Only these two rows
changed in each 55-row framing index, bringing each to 10 complete rows.
The other 45 remain incomplete.

Run the focused checks from the repository root with Rust 1.85.1 and the
repository's verifier prerequisites. The full closure test is opt-in
because it imports both complete dependency selections.

```sh
cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features verified-scalar-host --lib -- --include-ignored --nocapture \
  maintained_compiler_closure maintained_byte_features maintained_framing_bitwise_features \
  only_features_canonical_rules only_features_selected_transitive_repin_and_recovery
```

The [recorded diagnostics](implementation-076-compiler-closure.json) are the two
JSON lines prefixed by the selection names. They include the exact
unknown implementation hashes and diagnostics, graph digests, additional
nodes, route scopes and known features.
