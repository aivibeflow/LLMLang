# Bootstrap SPG function and signature input

This V15 fixture preserves the exact 55-row comparison graph and its legacy
reader regression. Do not install it in the active development catalog.

This prototype checks the framing and decodes the LZ4 blocks of existing
SPG table dumps in LLMLang. It reads one `.dump` file from stdin using
Linux x86-64 `stdlib::io`. The source blocks are stored in the SPG
function records and can be inspected in [functions.json](functions.json).

The scanner checks the current dump magic `LLSPG\x0b\r\n` and walks
the 40-byte frame headers described by the [persistence implementation](../../../../../src/library/spg.rs).
Each header starts with a little-endian unsigned 32-bit compressed length
and raw length, followed by 32 bytes holding the record hash. The scanner
checks the existing limits of 1 through 1,052,704 compressed bytes and
1 through 1,048,576 raw bytes, then consumes exactly the declared payload
length. The decoder supports literal runs, extended lengths, and repeating
matches with overlapping source and destination. It checks every input
and output span, enforces the [LZ4 block format's final-sequence constraints](https://github.com/lz4/lz4/blob/v1.10.0/doc/lz4_Block_format.md#end-of-block-conditions),
and requires
the decoded size to equal the frame header. A 4 KiB read buffer, a 40-byte
header, and two reusable buffers at the declared frame limits bound memory
independently of the dump length.

Status 0 means EOF was reached at a frame boundary and all encountered
payloads decoded successfully. An empty table is valid. Status 1 means
malformed framing or an invalid LZ4 block, and status 2 means I/O failed.
The program writes no output.

## Typed function wire input

Pass one table name, `functions` or `function_signatures`, to check the
corresponding canonical v15 wire records after decompression. The caller
selects the table from the package, since the dump does not carry a table
discriminator. With no argument the program checks framing and LZ4 only.
The typed modes preserve the same exit statuses and silent output.
A malformed typed record or mismatched frame digest returns status 1.

| Table | Required length-delimited fields in wire order |
| --- | --- |
| `functions` | 2 implementation hash, 4 source body, 5 provided contract hash, 6 signature hash, 7 architecture, 8 OS |
| `function_signatures` | 1 signature hash, 2 signature text |

The typed decoder checks field keys, presence, bounded minimal length
encodings, UTF-8, and lowercase hexadecimal hash spelling. The six
function fields cover the source arm of v15 `FunctionRecord`. Foreign
function bodies, unknown fields, and duplicate or out-of-order fields are
rejected. Empty target fields must still be present. The decoder keeps
byte spans into the LZ4 output so the source, signature, and target bytes
are available exactly as stored.

## Frame content digest

The typed modes reconstruct the [repository Content Hash input](../../../../../src/library/record.rs).
The bytes start with `llmlang-spg-content/v1\0` and continue with compact
canonical JSON for `{"content":row,"key":key}`. The row uses the sorted logical
column names and its primary key is the implementation or signature hash
string. JSON escapes quotes, backslashes, and control bytes. Other UTF-8
bytes are preserved. The canonical material is bounded by six times the
maximum raw frame size plus the fixed keys and punctuation.

The reader computes SHA-256 in LLMLang and compares its 32 bytes with the
digest in the frame header. Typed reads also require strictly increasing
primary keys, which rejects duplicate keys even if their content differs.

## Dump and index agreement

Pass the path to the table's `.index.json` file as the second argument to
validate the pair. The dump still comes from stdin.

```sh
reader functions /path/to/package/functions.index.json < /path/to/package/functions.dump
reader function_signatures /path/to/package/function_signatures.index.json < /path/to/package/function_signatures.dump
```

The [canonical index encoder](../../../../../src/library/spg.rs) writes a compact JSON
object with strictly sorted 64-character lowercase hexadecimal digests,
unsigned decimal offsets, and a single final newline. Every offset starts
at the frame header, counting the eight-byte dump magic. The reader checks
the decimal conversion for overflow and compares each verified frame digest
and its actual offset to one index entry. EOF requires every entry to have
been matched once. The indexed profile accepts at most 192 KiB of index
bytes and 2,048 entries. Malformed indexes and mismatched pairs return 1.
An index file that cannot be opened or read returns 2.

## Declared kernel package input

Use `package` mode on an existing package directory. The caller can pass a
requested snapshot ID to compare with the declaration in `package.json`.

```sh
reader package /path/to/bootstrap_scalar
reader package /path/to/bootstrap_scalar REQUESTED_SNAPSHOT_ID
```

This profile checks the exact canonical `manifest.json` bytes for
`llmlang.spg.tables.v15`, edition `2.5.8.1.1` and the repository registry
digest. Reader version `2` uses the current `builtin` `0.4.32` and
`stdlib` `0.9.42` pins. The existing read-only fixture profile recognizes
the exact `0.9.41` manifest used by the archived kernel. Snapshot mode
reconstructs the identity with the pins of the validated input. Changing
that pin invalidates the declared snapshot even when every table is
unchanged. Neither metadata check installs a dependency or authorizes
a build or migration of an earlier development revision.
It reads the canonical package declaration with a safe package name and
selected binding-version label, a null entry-point selection, and a
64-digit lowercase hexadecimal snapshot ID. Each declaration is limited
to 1 KiB. The optional snapshot argument checks the declared ID for exact
agreement.

The reader checks the two named dump/index pairs in that directory, starting
with `function_signatures`. Each signature key must match the
[repository signature identity](../../../../../src/library/signature.rs) for the
signature text, declared edition, and registry. Every `functions` row must
refer to a signature in that checked local table. The same pair status
codes apply, and success produces no stdout.

## Exact selected binding

Use `resolve` with the package directory and its fully qualified interface
name. An optional implementation and required-contract hash pair checks
the two resolved pins against a caller's expectations.

```sh
reader resolve /path/to/bootstrap_scalar bootstrap_scalar.main
reader resolve /path/to/bootstrap_scalar bootstrap_scalar.main IMPL_HASH CONTRACT_HASH
```

The reader takes the selected version label from `package.json`. It checks
the indexed `versions`, `interfaces`, `bindings`, and `contracts` dumps,
recomputes the version and interface identities, and checks the singleton
v4 binding digest and rule-free function contract identity. This profile
requires one row in each of those four tables, an exact `x86_64:linux`
binding, and empty indexed `structure_bindings`, `exports`, and
`contract_rules` tables. The selected implementation must exist locally,
be applicable to Linux x86-64, and provide the same contract pin required
by the interface.

Success writes the implementation hash and then the required contract
hash, each followed by a newline. Rejected selections produce no output.
This profile covers the kernel's singleton binding layout. Broader target
fallback, multiple binding versions, and contract refinement remain open.

## Kernel snapshot identity

Use `snapshot` to recompute the repository snapshot ID from a supported
kernel package. The optional argument checks the requested ID as well.

```sh
reader snapshot /path/to/bootstrap_scalar
reader snapshot /path/to/bootstrap_scalar REQUESTED_SNAPSHOT_ID
```

The reader checks all 15 v15 dump/index pairs and reconstructs the
[server's exact snapshot input](../../../../../src/server/lib.rs) as compact JSON
for `["llmlang-server-snapshot/v1", Program]`. It uses the repository's
`Program` member order and sorted table, row, and column names. Empty
`constants` and `exports` are omitted from the projection after their
pairs pass validation. The selected binding-version label must match
its checked `versions` row. The SHA-256 digest must match the declaration
in `package.json`. The serialized projection is limited to 4 MiB.

This mode accepts the kernel's singleton version, binding, interface, and
rule-free function contract shapes, call-compatibility obligations, and
certificate-free verification runs with `VERIFIED` or
`PROVED_UNDER_ASSUMPTION` status. Constants, exports, contract rules, and
structure tables must be empty. The kernel dependency declarations must
match the pinned manifest profile used by `package` mode.

Snapshot mode verifies the local snapshot identity. Use `resolve` to check
the exact selected implementation and required contract. Dependency loading,
proof replay, signature grammar checks, and implementation identity checks
remain separate. Compiling the kernel's own source also requires lowering
its calls, branches, loops, byte buffers, and I/O.

## Selected function and signature fields

```sh
reader selected-fields PACKAGE INTERFACE SNAPSHOT IMPLEMENTATION CONTRACT SIGNATURE
```

This mode checks the requested local snapshot and singleton Linux x86-64
binding in one indexed scan. It matches the requested implementation and
required contract, takes the signature hash from that function row, and
checks it against the requested signature and the checked signature table.

Success writes the six typed function fields followed by the two typed
signature fields, in the wire field order above. Each field has a
four-byte little-endian unsigned length followed by its original bytes.
The reader buffers both rows until every snapshot and binding check passes.
A rejected request exits 1 with empty stdout and stderr. A stdout write
error exits 2. Dependency admission remains the surrounding bundle's
responsibility.

## Fields from a checked compiler bundle

```sh
reader bundle-fields BUNDLE ROOT_SNAPSHOT PACKAGE IMPLEMENTATION PROVIDED_CONTRACT SIGNATURE
```

`PACKAGE` is one of `bootstrap_scalar`, `builtin`, `syscalls`, or `stdlib`.
The explicit Stage 0 catalog must name the requested root snapshot and the
same three pinned dependency releases described below. This command supports
the source-only v15 compiler package with multiple bindings and checks the
declared selected version against its canonical version row. It can select an
exact implementation with no public binding, such as a projector helper.

The reader checks all four complete snapshots. It scans the selected package
last, buffers its two field rows, and writes the standard eight length-prefixed
fields only after every snapshot, implementation, provided contract, and
signature pin passes. A rejected request emits nothing. The executable
consuming these fields still supplies its own projection and linking logic.
Saved verification verdicts remain package data.

## Pinned kernel dependency catalog

```sh
reader catalog /path/to/prepared-kernel-bundle
reader snapshot /path/to/prepared-kernel-bundle/builtin BUILTIN_SNAPSHOT_ID
```

The `catalog` command reads the Stage 0 `stage0-bundle.json` profile and exact
kernel pins. It accepts the member order emitted by the Stage 0 fixture,
with JSON whitespace between tokens. The caller supplies a prepared bundle
with the explicit child paths `builtin`, `syscalls`, `stdlib`, and
`bootstrap_scalar`. The reader checks those paths in installation order.
It verifies each package's name, selected version and declared snapshot ID
against the catalog pins, as well as the exact canonical v15 manifest,
including direct dependency versions. There is no package search. The
catalog is limited to 4 KiB and each declaration to 1 KiB.

The command reconstructs and hashes the complete canonical snapshot
projections of the pinned `builtin` 0.4.32, `syscalls` 39, `stdlib` 0.9.41,
and `bootstrap_scalar` 3 packages. It checks all v15 dump and index pairs
and matches their logical rows to the declared and catalog-pinned
identities. The builtin profile adds ordered
portable and target-specific binding rows, expression-based `requires`
contract rules, body-conformance obligations, and certificate-free
`ASSUMED` verification runs. The same builtin projection is available
through `snapshot`.

The syscalls profile checks integer literal constants of type `I32` or
`U16`, including the constant identity `llmlang-constant/v1\0` computed
from the name and logical declaration. It projects recorded
`syscall_boundary` rules into canonical logical JSON, including the nested
declaration, outcome, ordered lists, and command maps. Supported nested
messages are bounded to 32 KiB. The projection treats syscall metadata as
data and does not run any recorded operation.

The same table checks are available independently with
`syscalls_constants [index-path]` and `syscalls_rules [index-path]`, reading
a dump from stdin. Use `snapshot /path/to/syscalls REQUESTED_SNAPSHOT_ID`
to check the complete pinned syscalls projection.

Use `reader snapshot PACKAGE SNAPSHOT` for the complete pinned stdlib
0.9.41 projection. It reuses the decoders below and the same canonical
Program hash as the other snapshots. It follows exact logical row content
and accepts equivalent valid LZ4 encodings with agreeing indexes.

The optional `reader stdlib-bindings PACKAGE SNAPSHOT` command checks the
release binding identity separately.
The reader checks the canonical manifest and selected version, the
indexed function and structure binding rows, and the empty exports table.
It rebuilds the repository's v4 binding identity from both ordered row
arrays and compares it with the pinned version's binding hash. This
profile covers portable and Linux x86-64 structure bindings and requires
every binding row to name that selected version.

The optional `reader stdlib-records PACKAGE SNAPSHOT` command checks
the released constants and contract rules separately. It reuses the constant identity
check for the copyable enums in stdlib 0.9.41 and recomputes the v1
identity of each expression ensures, labeled error guard, and error
declaration. The reader pins the SHA-256 of each committed canonical
index, then checks every record digest and offset against that index.
Changing a row and recomputing its identity, frame digest, and index
cannot replace the release pins.

The optional `reader stdlib-structures PACKAGE SNAPSHOT` checks the
released v15 structure declarations and types separately. It recomputes each shape,
type, and declaration identity, including a declaration's derived type
pin. The supported declarations are record fields with the released scalar
or enum constant member types and the single Linux file descriptor resource
shape. The reader pins both released indexes and checks that the legacy
structure layout table is empty.

The optional `reader stdlib-verification PACKAGE SNAPSHOT` checks the
released verification tables separately. The reader recomputes each
v1 obligation ID and v2 run ID and checks that every run refers to an
authenticated local obligation. The two released indexes pin the exact
logical rows and offsets. The reader decodes only the certificate
container and serializes its opaque payload in the canonical base64 form
for hashing. It uses the existing SPG frame limit and does not apply the
local publication size policy. Stored statuses are authenticated data.
They confer no authority and this mode neither checks nor replays proofs.

The separate table commands check the committed release index bytes where
documented. Full snapshot and catalog checks authenticate the canonical
logical projection and use saved indexes to verify frame digests and
offsets.

A silent status 0 reports successful authentication of the applicable
scope. Status 1 reports an unsupported profile or a mismatch, and
status 2 reports a missing or unreadable input. The catalog covers the
selected kernel and its three pinned dependency snapshots. Package
installation, proof checking, and compiler self-compilation are separate.

## Native MCP check

Use Linux x86-64, Rust 1.85.1, a native linker, and liblz4 available to
Python for the independent test oracle. Put Z3 4.13.3 on `PATH` or set
`Z3` to its executable path for the standard I/O proofs used by the
native build.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
python3 -B draft/build/server/tests/bootstrap_spg_framing_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

The test imports the canonical package and its pinned dependencies, builds
through MCP, and pipes real SPG and synthetic fixtures through the native
artifact. A temporary MCP workspace reuses the same decoder and exposes the
completed bytes to compare against liblz4. For typed records it compares
the selected field bytes and presence against MCP `inspect_spg` on imported
packages. It also independently reconstructs the Content Hash from those
rows and checks the saved index. The native pair tests exercise altered
digests and offsets, missing and duplicate entries, and reordered and
duplicate records. Append another `.dump` file for the LZ4 comparison or
the companion `bootstrap_scalar` directory for the full regression on the
kernel's saved inputs.

The package-mode regression checks the reader's own package and any
supplied kernel package, compares the requested snapshot with MCP import,
and exercises mismatched pins, missing declarations and tables, and
signature identity and reference failures with otherwise valid indexes.

The selected-binding regression compares the two emitted pins with the
MCP-loaded tables. It checks rejections for missing versions, interfaces,
implementations and contracts, incorrect requested pins, and altered
binding records or offsets.

The snapshot regression reconstructs the exact projection independently from
MCP-loaded rows. It compares both the reader and the committed kernel, then
checks a renamed declaration, a changed selected version, a nonempty
unsupported table, and a changed verification run with a valid frame digest
and index.

The catalog regression compares the committed builtin snapshot to the
projection independently reconstructed from MCP, then tests the explicit
kernel bundle. It rejects altered catalog entries, order, paths, dependency
names, versions or declared snapshots, missing inputs, and changed builtin
content with a matching frame digest and index.

The syscalls regression checks both committed table pairs and compares the
generated reader's snapshot result with MCP import. It replaces a constant
with a different valid value, recomputes the constant identity, content
hash, record ordering and index, and checks that the original snapshot
pin rejects the changed package.

The stdlib binding regression verifies the real version and its 42
function bindings and four structure bindings. It independently
re-encodes all four structure records and checks their original frame
digests. A changed structure binding is rejected with a recomputed frame
digest and index, including when the version record is also rehashed.


The stdlib record regression independently encodes the five released
constants and 31 rules and matches every frame digest and saved index.
It rejects a modified enum and a modified rule after their identities,
frame digests, and indexes have been recomputed.


The structure regression independently re-encodes the four declarations
and their types and matches their frame digests and indexes. It separately
rejects a renamed declaration and a changed member type with recomputed
identities, frame digests, and indexes.


The verification regression independently encodes all 93 obligations and
74 runs, including the two released certificate containers. It matches all
row digests and saved indexes, then rejects a rehashed public refinement,
a rehashed run, and changed opaque certificate payloads with consistent
frame digests and indexes.


The stdlib snapshot regression independently reconstructs the complete
Program from MCP-loaded rows. It verifies the same snapshot after
re-encoding a structure table with updated offsets. It also rejects a
changed verification run with a new canonical ID, frame digest, index,
and independently recomputed snapshot declaration.


Pass `--projector-package /path/to/bootstrap_scalar` to the native MCP
regression to exercise the version 14 compiler fixture from
`f682269b5a4f64608e5ab5c26a2290826429e98e`. The test reads the real private
projector and launch function and one implementation from each dependency.
It also rejects wrong pins, a wrong index in an unselected dependency, and
a modified projector row with a recomputed frame digest and index.
