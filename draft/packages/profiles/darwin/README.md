# Darwin declarations and portable stdlib

Use a fresh unified catalog for this profile. Its stdlib selection is
independent of the compiler and Linux core selections.

| Package | VersionHash | Exact imports | Availability |
| --- | --- | --- | --- |
| [darwin_io](darwin_io) | `a50c47e0ec439cd4316583d61b0d3d7ac473b45a19b1b24be834fc3d32ee722c` | `System:shared_library_only` with no package version | Ten C declarations scoped to macOS AArch64 |
| [stdlib](stdlib) | `6831691c6ed2f47d0d2e9b5b39b488f43ab0ef19b7e435f14dd7960050e54d41` | None | 21 unscoped implementations |

The [receipt](../../../build/server/tests/fixtures/darwin_publication.json)
maps all ten labeled declarations to current named bodies. The
[reviewed witness](../../../../tools/bootstrap/darwin_io_0_3_0_evidence.json)
covers the historical System import and `macos-aarch64-c` calling
convention. The reader checks each signature, symbol, target, contract,
ABI and effect rule. The declarations report `NO_OBLIGATIONS`.
Native Darwin build, linkage and behavior remain untested here.

The stdlib selection reuses the 21 unscoped implementation hashes from
[Linux core](../linux-core/stdlib). Its 32 body and 18 refinement
obligations verified on both stores. The 86 stored runs are verified.
Linux O0 selected only these 21 implementations, with no imports,
resolved dependencies or native resolutions. Native status is `unchecked`.

## Apple arm64 record metadata

[ADR-021](../../../adr/021-structures-and-data-layout.md) and
[ADR-068](../../../adr/068-network-byte-order-in-structure-layouts.md)
separate target layout identity from the
[ADR-073](../../../adr/073-unified-imports-and-foreign-calling-conventions.md)
calling convention. The recorded `macos-aarch64-c` version 1 uses the
[registered LP64 profile](../../../src/library/abi_contract.rs). The
[ABI word](../../../adr/080-target-abi-word-integers.md) is 64 bits
with eight-byte alignment. Pointer representation is checked independently
through the C classifier. Formula 2 places the promoted anonymous I32
argument of open in an eight-byte stack slot. Its storage size remains
four bytes. No word lowering target is enabled by these metadata checks.

Each unit enum stores its U32 discriminant. The following values are
bytes. Array stride equals size in each case.

| Record | Field offsets in declaration order | Size | Alignment | Padding |
| --- | --- | ---: | ---: | --- |
| File | fd 0, access 4 | 8 | 4 | None |
| OpenOptions | access 0, creation 4, truncate 8, append 9 | 12 | 4 | Two trailing bytes |
| TransferError | cause 0, transferred 8 | 16 | 8 | Four bytes after cause |

Exact layout and type rows are stored without a structure binding.
The binding VersionHash therefore stays unchanged. Replay independently
recomputes each geometry digest and type identity, including target
and version. The Linux descriptor profile cannot select the Darwin File.

## File operation checks and remaining proof requirements

Ordinary `apply_change_set` now checks the eleven named candidates in an
uncommitted stdlib workspace. The [source checker](../../../src/library/canonical_ast/darwin_file_source.rs)
parses each complete block and compares it with the closed operation
for its typed signature. The current forms use the new nominal records
and USize spelling. The archived comparisons retain their original pins
and spelling. The open form has its own bounded parser, so the general
Result printer limit is unchanged.

The [workspace check](../../../src/server/changes/darwin_file.rs) requires
the exact record layouts, types and provided contract. For direct
System calls it also requires the current darwin_io package version
and the interface identities covering the C prototypes and effects.
The [receipt](../../../build/server/tests/fixtures/darwin_publication.json)
maps those requirements to the selected declaration implementations.
Each source digest covers the normalized block, typed signature,
contract, profile, records, calls and outstanding requirements under
the current language and registry. It cannot serve as a BodyHash,
ImplHash, solver run or authority for execution.

| Candidate | Locally checked shape | Missing evidence |
| --- | --- | --- |
| dispose | Exclusive receiver, release closure and discarded close result | Vacate before close and return with descriptor consumed |
| close | Owned receiver, release and failure-only errno conversion | Consuming close and valid failure errno access |
| stdin, stdout, stderr | Exact descriptor, duplicate, flags and Result branches | Owned acquisition, descriptor preservation, failure cleanup and errno access |
| open | Options, path and creation flags, stat and fstat exits | Pointer bounds, descriptor ownership, initialized metadata layout, cleanup and errno access |
| seek | SeekFrom branches, checked offset and result mapping | Descriptor preservation and failure errno access |
| read | Mutable prefix, access guard, EOF and byte count | Bounded prefix effects, exclusive loan release and errno access |
| write | Shared prefix, access guard, zero and byte count | Count bound, shared loan release and errno access |
| write_all | Shared suffix, interrupted retry and progress | Selected local writer, positive bounded progress and shared suffix release |
| read_exact | Mutable suffix, EOF, retry and partial progress | Selected local reader, suffix confinement, loan release on every return and isolation |

Each operation returns `REQUIRES_PROOF` before staging. The File structure
binding remains blocked on the cleanup lifecycle. No pending operation
is in the product catalog. The original [stdlib](../../stdlib) and
[darwin_io](../../darwin_io) remain available for existing consumers.

## Local arithmetic and outcome checks

[The local proof runner](../../../../tools/bootstrap/darwin_file_local.py)
reads the checked named requests above. It selects 15 scalar projections
in a temporary MCP test package with macOS AArch64 scope. Its VersionHash
is `6ed61d856143c9b8fc129bf990e5f801a033c7d48de3f6a2f531c09fea3e5e1e`.
The receipt links each helper to the source digests of the wrappers
that use that expression. No production package imports the helpers.
The projections have independent scalar contracts. The server checks
body conformance and public refinement for each projection and verifies
that both contract domains are inhabited.

For write_all and read_exact, let `t` be the transferred byte count and
`n` the length. At a loop head with `t < n`, the USize suffix index
preserves the U64 value. If a successful step reports `0 < count <= n - t`,
then `t + count` fits U64, increases strictly, stays within the buffer
and strictly reduces the remaining length. An interrupted retry leaves
`t` unchanged. An error preserves the partial count. On exit the bound
and failed loop guard imply `t == n`. Removing either count premise
produces a confirmed counterexample. Nothing proves a native provider
satisfies those premises or that retries eventually stop.

The remaining checks cover the request cap, positive count conversion,
guarded seek offset and return conversion, the open path copy index,
errno widening and four error maps using the declaration order of
IoError. For a failed open the creation flag, stat status and regular
file predicate are inputs. No proof infers initialized metadata from
a status code. Separate finite checks exercise 25 valid flag combinations
and all 65,536 mode values. None grant memory or descriptor authority.

Replay uses ordinary apply, verify and commit followed by clean Git
import and fresh workspace verification on each store. It also checks
six counterexamples, refusal of a mutated package commit and Linux
`MissingImplementation` for the helper selection. The 30 obligations
and 60 runs in `local_lemmas` are separate from the portable stdlib
and the eleven still-pending File operations.

## Replay

Use the unified-conformance server and verification tools described in
[Linux core](../linux-core/README.md#replay). Run from the repository root.

```sh
server=draft/build/server/target/debug/llmlang-server
work=$(mktemp -d)
python3 -B tools/bootstrap/current_darwin_providers.py "$server" "$work/metadata" --regenerate
python3 -B tools/check_unified_coverage.py
```

Regeneration uses ordinary MCP authoring, verification and commit.
Replay restores clean Git copies into File and SQLite, verifies each
workspace, builds only the portable selection on Linux and checks
refusal of stale linkage, ABI and dependency inputs.
