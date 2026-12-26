# Linux bootstrap stdio

Use a fresh unified-conformance catalog on Linux x86-64. Import
[builtin, syscalls and stdlib](../profiles/linux-framing) in that order,
then import this directory. The four library exports pin only
`stdlib:native_package` at
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
Build with this import and VersionHash
`f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7`.
Other stdlib selections can give the same importer VersionHash.

## Replacement at the pre-release boundary

The [V15 comparison input](../../build/server/tests/fixtures/bootstrap_scalar_stdio)
is the four-row snapshot
`4bb4ea4bf40bf4c40eb763576ec8e90e993d0405efbacfa629ccf3242f9b1306`.
The historical classifier compares the emitted wrappers against those
exact inputs. The current publication uses named bodies, selected File
and TransferError types, and newly verified provider calls. Each result
preserves the outer error channel. The historical equivalence result
does not establish equivalence across this change.

| Export | Retired ImplHash prefix | Current ImplHash prefix | Provider prefix |
| --- | --- | --- | --- |
| stdin | 952aa0e3e7cd | 8b54b85a9392 | a1566fb6a00d |
| stdout | dcb2aba0c52c | b598e3b11ee8 | a881d7c90ac5 |
| read | 9f93e948a0a9 | 255521e443c1 | 90fe191633b6 |
| write_all | b0f456692d30 | ee366eca4a3f | 2c724c22bc2c |

The [query receipts](../../build/server/tests/fixtures/stdio_proofs.json)
identify the four implementations, their exact providers, assembly checks
and ownership or transfer queries. The publication has four compatibility
obligations. Its two stored runs both concern read obligation `315af0ab`
and report `PROVED_UNDER_ASSUMPTION`. The other checks do not create
additional durable runs. All four source checks are conditional. The
read errno frame and write loop termination remain open. Native builds
report `unchecked`.

Three compiler rows contain historical symbol strings in projector
tables and nested source literals. The v14 archive producer uses its
own [pinned Git revision](../../../tools/bootstrap/stage0_v14_launcher.py).
The current typed host test extracts the frame, removes the archived
symbol substitutions, and links the four exact new exports. Its validator
and renderer callbacks are fixtures. See the [compiler publication](../bootstrap_rust_compiller/README.md)
for its separate selected dependency graph and comparison inputs.

## Reproduction

From the repository root, run the following with a server built using
`--features unified-conformance`.

```sh
python3 -B tools/check_unified_coverage.py
python3 -B draft/build/server/tests/current_stdio_catalog_e2e.py "$conformance"
```

The test re-authors from the comparison inputs over HTTP MCP. It
compares regenerated semantic tables and obligations, checks the stored
run bytes independently of new timestamps, and restores clean Git copies
on File and SQLite. O0 and O3 exercise descriptor ownership, incompatible
modes, reads and writes and the typed host adapter. The negative controls
change provider selection and remove or rekey each caller obligation.
