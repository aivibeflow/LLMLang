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

## Remaining callable gates

All eleven probes now run with these records available. The exact
Darwin File still requires a consuming dispose binding. Structure
selection currently accepts only the Linux descriptor lifecycle.
A separate uncommitted workspace selects the exact darwin_io version.
The [receipt](../../../build/server/tests/fixtures/darwin_publication.json)
records the first diagnostic for every labeled candidate.

| Candidates | Remaining ordinary authoring refusal |
| --- | --- |
| dispose | Record mutation requires a qualified tail call and rejects this release closure |
| stdin, stdout, stderr | Structural Result rejects a branch statement in descriptor acquisition |
| read | Named read Result requires Linux x86-64 scope |
| write | Unsupported structural Result payload |
| close | Explicit File close requires Linux x86-64 scope |
| write_all | Named File write_all requires Linux x86-64 scope |
| read_exact | Exact read requires its scoped stdlib owner |
| seek | File seek requires the Linux callable-effects owner |
| open | Named structural Result exceeds the text budget |

These are first refusals. Passing a layout check establishes no
descriptor effects, pointer permissions or loan proofs. The original
[stdlib](../../stdlib) and [darwin_io](../../darwin_io) remain available
for their existing consumers.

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
