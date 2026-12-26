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

Five enums and the File, OpenOptions and TransferError declarations
are present. File retains its noncopyable Darwin descriptor and dispose
requirement. No exact Darwin layout or structure binding is selected.
The current exact layout implementation admits only Linux x86-64.
A separate uncommitted workspace pins darwin_io and probes each
of the eleven labeled macOS candidates. The current frontend rejects
dispose, stdin, stdout, stderr, read, write, close, write_all, read_exact,
seek and open. The receipt records each first diagnostic. The original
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
