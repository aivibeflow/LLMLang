# U149 migration scopes and reviewed provider selection

This follow-up starts at `307d49bab347958fd84e69bff318b28bb4be564c`.
It uses the shipped snapshots, their recorded labels and the original
[18-package comparison](../../review/2026-12-15-u149-manifest.json).
No other branch or replacement of the historical inputs is required.
The baseline still describes a migration without external linkage evidence.

## Offline admission

The [runner](../../tools/bootstrap/regenerate_size_roster.py) restores the
two providers outside the size roster and all 18 selected roots over HTTP
MCP. Each root then receives its own offline File copy. Only scopes that
actually reach `darwin_io@0.3.0` receive the
[explicit linkage and C ABI evidence](../../tools/bootstrap/darwin_io_0_3_0_evidence.json).
The evidence matches the owner decision and classifier used by
`the_shipped_darwin_io_converts_with_its_foreign_contract_rules`.
The reviewed snapshot is
`ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7`.
The accepted import is
`4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad`.
A different snapshot, policy, evidence record or provenance digest fails
the runner. Generic migration still requires its explicit evidence.

| First result across 18 historical roots | Without evidence | With reviewed evidence |
| --- | ---: | ---: |
| Published and restored builtin | 1 | 1 |
| Missing proven System linkage | 11 | 0 |
| Pinned syscall contract catalog | 4 | 15 |
| Legacy structure family | 1 | 1 |
| Unsupported historical libm floor projection | 1 | 1 |

The independently converted Darwin provider is outside the 18 roots.
Its ten declarations select `System:shared_library_only` with convention
`C` at VersionHash
`a50c47e0ec439cd4316583d61b0d3d7ac473b45a19b1b24be834fc3d32ee722c`.
Each declaration retains its source signature and effect contract, including
the distinct fcntl overloads. SDK validation and Darwin execution remain open.
The scoped migration leaves all files unchanged on refusal. It carries the
original historical package beside each admitted publication.

## Linux development publications

The Linux publication path authors reviewed bindings through ordinary MCP.
It never rewrites the trusted historical syscall catalog
`83cc4698bcb6d70cb5e9d2392e4235a07fbb275f1e264e82de9470f0ff0fcb04`.
Of 358 historical syscall implementations, nine have exact bindings in
the selected graph. These are read, write, open, close, fcntl, openat, lseek,
stat and fstat. Their implementation, ABI operands, comparison pins, rule
identities, primitive assumptions and selected providers are checked again.
The remaining 346 bound wrappers and three unbound continuation forms are
omitted. File and kernel behavior remains conditional on the reviewed premises.

The historical TCP example depends on a legacy structure provider.
Rule TB-2 still refuses automatic translation. The ordinary Linux graph
authors the reviewed exact socket address layout and checks the two
linux_net exports across all 65,536 ports. This does not supply the TCP
example's remaining syscall authority. The archived libm floor body
`00bc4640f1dd9fccd2440d7d7896606d5b505c82aed5d0cd376eea6493dbc5e8`
runs for all 256 encodings in the historical environment. Its unresolved
calls still prevent ordinary unified storage. The separate active libm
publication covers only the three reviewed SIMD stores.

The shared byte publisher checks the original hashes for `to_vec` and
`extend_from_slice` alongside the two size-bearing functions. The compiler
prototype for the guarded prefix rewrite previously reached a broader
byte-record reader. That path admitted an implementation that appended
the contract twice. The dedicated reader now handles this exact prototype
with stdlib imports. Its existing source, bound and suffix mutation controls
run before publication. The original BodyHash and both exact provider
requirements remain mandatory.

## Reproduction

Run from the repository root on Linux x86-64 with the normal Rust and
verification tools. Choose new output directories.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
binary="$PWD/draft/build/server/target/debug/llmlang-server"
python3 -B draft/build/server/tests/unified_size_roster_e2e.py "$binary"
python3 -B draft/build/server/tests/libm_size_spelling_e2e.py "$binary"
python3 -B tools/bootstrap/regenerate_size_roster.py "$binary" /tmp/size-offline --migration-only
python3 -B tools/bootstrap/regenerate_size_roster.py "$binary" /tmp/size-replay
```

The offline output includes `migration.json` for every scope, the canonical
witness, the admitted archives and their protobuf mappings. The Linux run
also exports `syscalls.json` keyed by historical implementation, the
Darwin declaration correspondence, the Linux packages and `linux.json`
with exact source rows, selected bindings and native build inputs.
Qualified interface matches are recorded as candidates only.
The two authoring stores compare semantic package files separately from
verification history. Each clean Git archive must match every original
file. Both empty stores replay each graph at O0. Native artifacts and
imported packages retain the status `unchecked`. The final optimized
matrix and full-catalog regeneration remain separate work.

## Focused evidence

The [receipt index](implementation-080-size-roster.json) records exact
VersionHashes, imports, implementation counts and the 17 remaining
historical refusals by root. The runner emits it as `summary.json`.
The server digest identifies the local debug build. A different build
can change this digest and the digest of `linux.json` that includes it.

The focused run exercised the runner in phases. Compiler authoring ran
in parallel with the eight other packages using a prior clean export of
the three providers. Their VersionHashes, import pins and all semantic
archive files matched the new providers before the cold replays. The
standalone command authors these providers first. Independent offline
runs reproduced identical `migration.json` bytes. The focused Rust suite
passed 86 tests and both separately invoked migration proof tests.
The stale controls covered missing linkage and ABI evidence, substituted
witnesses, the historical syscall VersionHash, the old write implementation
in the native build inputs and a stale syscall pin in stdlib.

Both authoring stores reproduced 78 named and selected implementations
across nine Linux packages. Eight names occur among the 18 historical
roots and linux_net is a separate provider. Each of the four cold O0
replays matched all nine package receipts, the 22 compiler bindings
and the ten separate Darwin declarations. The native controls included
the guarded prefix rewrite and authenticated source, hello-world output
and write failure, stdio, metadata and seek, framing, the socket address
layout and 768 SIMD store cases. These checks exercise selected exports
and do not claim whole-package equivalence.
