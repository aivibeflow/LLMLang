# U148 and U149 · Wave 11 type spelling

Base `2d4e3ce138de024730cfef43e12bc7013def737a`. Scope is the
[wave 11 roster](implementation-073-075-integration-wave11.json) and
[ADR-080](../adr/080-target-abi-word-integers.md). U149 remains partial.

## Admission

The scalar author rejected `uword`, but ordinary unified interface authoring
accepted `() -> uword`, `() -> Option<Iword>`, a structured option of
`iWord` and `<UWord>(x: UWord) -> UWord`. These could acquire signature and
interface hashes even though the scalar and generic body paths use reserved
built-in names. The [shared typed check](../src/library/signature/size.rs)
now rejects those spellings and shadowing before staging. The existing SPG
signature-row reader and descriptor search use that check too. Rejection
preserves the revision. There is no case folding of an accepted identity.
Parameter identifiers, dependent buffer lengths and managed field names
stay outside the type-name rule.

`IWord` and `UWord` remain separate named integers. Linux i686 and x86-64
select 32 and 64 bits respectively. Neither is the fixed 64-bit `USize`.
`ISize` has no type definition. Preserve scalar AST tags `iword`, `uword`
and `usize`, the v1 composite codec, historical `Usize`, and Rust backend
names. No language edition or ABI changed.

## Selected inputs

The [wire inventory](../build/server/tests/current_word_inventory.py)
recomputes signature and implementation digests, checks interface and
binding references, resolves all nine distinct native import pins to
roster publications and compares all 663 binary indexes with frame offsets
and content keys. The roster has 39 unified directories and 32 distinct
(package name, VersionHash) pairs. Preserve each directory's imports.

| Unified occurrence | Total | Contains USize |
| --- | ---: | ---: |
| Signature | 665 | 81 |
| Implementation prototype | 625 | 63 |
| Binding | 640 | 63 |
| Named body text, including literals | 625 | 181 |

No current signature uses a word type, a historical size token or a
reserved signed size. No type spelling change is needed in the selected
manifests or remaining non-function tables. The 21 function occurrences
with historical spelling divide into two groups.

* Sixteen compiler records across both selections (nine ImplHashes)
  retain [authenticated protocol literals](../packages/bootstrap_rust_compiller/README.md).
  Two also mention `ISize`. The token-tree check excludes literal contents
  before checking identifiers. Substituting bytes would change behavior.
* Five stdlib copies of `cstring_from_bytes` retain the v1 call descriptor
  `Option<Usize>` under ImplHash
  `7b18c96da9b46d827de4ef40b31042a5843dae91f000d484b95583c597901c0b`.
  The source uses the active spelling. A codec change would require a
  separate decision.

No selected row needs a restamp or provider repin for this fix. The
[print test](../src/server/named_print_tests.rs) removes and reauthors
each of the 625 rows twice, comparing the complete stored row and key,
including ten declarations. This checks identity independently of the
wire inventory's use of the stored BodyHash.

## Labeled selections and remaining work

The 17 labeled selections have 602 rows. The historical token occurs in
65 signatures and 24 bodies, with four overlaps. All 85 are bound in
their own selections. The [comparison roster](../build/server/tests/labeled_named_roster.py)
provides 56 target occurrences for 17 rows. A comparison grants no
substitution authority. The other 68 have no target in that roster
(56 syscall adapters, four libc, four stdlib, one hardware libm and
three examples). The emitted rows include original snapshot, dependencies,
contract and scope, candidates or exclusion. No old snapshot was edited.

For a future adopted replacement, start with that row's actual provider
selection and public contract. Resolve its exclusion first. Stage typed
source in dependency order, update signature, interface and exact call
pins together, recompute body and implementation identities and verify
the selected closure. Publish and restore twice from clean inputs, compare
receipts and reject stale selections. Preserve independently selected
variants. This audit does not authorize any missing provider, lifecycle,
hardware or signed-size premise.

## Replay

Run from the repository root with Rust 1.85.1, the i686 Linux musl standard
library, qemu-i386, liblz4 and the ordinary server prerequisites.

```sh
export CARGO_PROFILE_DEV_DEBUG=0
m=draft/build/server/Cargo.toml
b=draft/build/server/target/debug/llmlang-server
t=draft/build/server/tests
cargo build --locked --offline --manifest-path "$m" --features unified-conformance --bin llmlang-server
python3 -B "$t/current_word_inventory.py" --rows | sha256sum
python3 -B "$t/unified_target_word_e2e.py" "$b" --qemu-i386 qemu-i386
python3 -B "$t/unified_size_spelling_e2e.py" "$b"
python3 -B "$t/labeled_named_catalog_e2e.py" "$b"
python3 -B "$t/unified_active_named_e2e.py" "$b"
cargo test --locked --offline --manifest-path draft/build/library/Cargo.toml --lib -- target_word::
cargo test --locked --offline --manifest-path "$m" --features unified-conformance --lib -- wave9_named_print
```

The 39 selection headers, 625 unified rows, 85 labeled matches and summary produce SHA-256
`2ff0bb9d84d8e1fabb0f15b911c2ca5e424c8592b9adfec15dcf387267b8ed27`.
File and SQLite replayed word VersionHash
`b0282b20d08a231f6d69be29c26ce828f6d73dc1555d4de5061436f35b101406`
after Git restore, with matching proof and build inputs for the checked
conversions and stale receipt refusals. The i686 witnesses ran under
QEMU. Fixed-size Linux witnesses passed at O0 and O3 on both stores.
The restarted labeled catalog digest was
`8ea54585ebe8c79a5c274150a827e81c64580b61c47e6e41ad42c016d68ca208`.
Native observations and unchecked imports confer no proof status.
