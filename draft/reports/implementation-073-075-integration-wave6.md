# Linux integration of the bootstrap compiler, scalar writes, record arithmetic and verification reuse

The first parent starts at [wave 5](implementation-073-075-integration-wave5.md)
`e0fd1ed06cff5677d70511c7e010017a39d601f1`. All six integrations retain
the original commits.

| Change | Second parent | Merge |
| --- | --- | --- |
| Fixture and callback correction | `86a36ea720db6abb8563f6720aa5bf39a826157a` | `924bccfa` |
| Linux guest comparison | `4b03e819f15b64c24d4f716ef0cf6adbe4d964b3` | `896c4b38` |
| Logical values and mutable locals including `87a6649b` | `8f640f50a07a023fa4228c299ce004f9091f9d0c` | `03e51318` |
| Maintained cache comparison | `ac07552d384a4bc2433bd14a9e22d2cc4529353e` | `91a506cc` |
| Current compiler publication | `9ac09633dca52d8ba9c00d4340485fe0dc5c0e6a` | `fecd18bd` |
| Record expressions and nominal fields | `c1e7e756f46642e136fad61e2b6025173726a7a2` | `20e57ae4` |

## Integration findings

The conflict in canonical_ast.rs involved counted loops and scalar
writes. Each branch and loop body gets a copy of the lexical type and
writable binding sets. Counted computation control retains its own
gate. The mutable scalar test reads its example from the historical
framing fixture, retaining the original implementation pin.

Initial cold import of the Linux stdlib failed at the record mutation
parser. Casts and binary expressions had selected this parser even for
unrelated multi-argument providers. The arithmetic dispatch now requires
the qualified record signature, one concrete receiver with an optional
Boolean guard. Field assignments retain their existing dispatch. A
library regression checks both accepted signatures and two unrelated
provider signatures. Cold imports exercise the actual provider bodies.

The three corrected files from `86a36ea7` are byte-identical to that
commit. The borrowed argument test read both historical tables. The
shared errno test exercised the direct synchronous C target and
delegated worker, including refusal of the unclassified callback in
async and suspending paths.

## Catalog accounting

The [inventory and receipts](implementation-073-075-integration-wave6.json)
count stored occurrences per selection. Comparing the three archived
implementation sets and the current dumps gives the following counts.

| Product | Retired | Current |
| --- | ---: | ---: |
| Framing | 55 | 55 |
| Scalar stdio | 4 | 4 |
| Bootstrap compiler | 33 | 35 |
| Total | 92 | 94 |

The retired sets are disjoint. No current implementation uses a retired
identity. The compiler adds reserve_output and convert_reserved_output.
The 17 labeled selections retain 602 rows, with 580 bound occurrences,
19 reached privately and three other syscalls rows. The six unified
roots contain 132 rows including the three Linux provider selections.
These counts do not imply historical equivalence. The five corrected
framing refusals retain their separate status.

## Linux observations

The exact v6.12 image produced the pinned bzImage. Each store ran
nine host tests and three isolated single-vCPU TCG guests. All six
observations matched the [original private comparison](implementation-080-linux-io-boot.json).
The QEMU, firmware, BIOS, kernel, source and refusal plan hashes match.
The integrated server and rebuilt link artifacts have their own hashes.
File read_exact remains refused. The guest results grant no confinement,
release, isolation, pathname provenance or foreign authority.

## Focused checks

The server and library suites ran 69 and 73 selected tests. All 42
profile tests and the separate U018 regression passed, for 185 Rust
tests before counting the Linux guest harness. The five Python tooling
suites passed 48 tests. The coverage check and independent inventory
agreed on the 23 roots. Each inventory pin digest hashes the sorted
implementation hash array encoded as compact JSON with SHA-256.
The active and retired digests use the corresponding three-product
unions. The two generated source hashes appear in framing, stdio order.

File and SQLite runs exercised mutable scalar writes, 17 scalar
predicates and their caller, guarded sums, record expressions, POD
paths, affine paths and loop controls at O0 and O3. The ordinary scalar
driver also passed. These checks include arithmetic counterexamples,
cleanup traces and invariant refusal. The integrated runtime source
digest matches wave 5.

The certificate and verification reuse drivers passed. Separate
ordinary requests for builtin, syscalls and bootstrap_scalar_stdio
matched the [maintained comparison](implementation-073-075-maintained-cache.md)
at cold verification, warm verification, commit and process restart.
Across these twelve requests the server recorded zero direct Z3 starts
and zero Boogie batches. This sample leaves the original eleven-package
benchmark and its incomplete paired libm comparison unchanged.

## Compiler replay

A cold import exceeded the 480-second launcher HTTP timeout during
parallel tests. The compiler driver now allows 1,800 seconds per HTTP
request. Other launcher users retain 480 seconds. Solver limits, Stage 0
deadline and required publication evidence are unchanged.

The first Stage 0 invocation used the default binary and returned
UnsupportedProfile. The targeted comparison uses the unpublished
unified-conformance feature for both server and Stage 0. A separate File
session restored the three provider packages and framing, imported
stdio, rebuilt framing and stdio at O0 and executed the framing witness.
The compiler then imported at the expected version and stdlib pin, with
35 bindings and 94 distinct product implementations across the session.

### Exact receipt comparison

I rebuilt the server at the compiler parent and reopened a private copy
of the File state. Its primitive runtime was
`sha256:5961b0cdcae192cbd5c85010bbd820bdd56719841cd387ea888f5a46690d30c7`.
The integrated runtime differs in native.rs and c_abi.rs. The reopened
parent produced a different receipt from its cold fixture. Its renderer
recorded a direct solver check where the cold import followed by build
recorded reuse. Both recorded VERIFIED. The renderer subjects differed
only in this observation and the dependent capacity query hash.

To isolate that difference I used the observed cold renderer receipt
with the parent frame and helper subjects, recomputing the reserved
dispatch, ownership, run_frame, project_helper and launcher digests
in dependency order with their versioned domains. This reproduced
the exact parent fixture
`4190e210cf61b230d50d921a1c92500309421ce8f6d2c2070ede29271dae3920`.
The integrated ownership chain has different stdin, stdout, cleanup and
provider query hashes. The launcher subject outside the two linked
receipts is unchanged. No replay flag was stripped from the fixture
comparison. The historical server comparison is diagnostic only.

Both File and SQLite cold runs rejected a stale import and selected
the same 35 bindings. The MCP build and standalone Stage 0 agreed on
813,993 bytes of Rust. The two linked executables emitted identical
630,611-byte outputs. Version, reservation failure, truncated capacity
frame and damaged pin controls passed. Each driver stopped at the final
fixture comparison after saving the full publication record. Only
`launcher` differed. After rebinding it to
`2307109571f07b9eabee890eca2f69703c5e50ea4f295f83d7a6d1e5d7fbc0f4`,
I repeated that comparison on the two saved records, including byte
comparison against the entire fixture. Both matched. I did not repeat
the cold builds after the fixture edit.

## Required CI summary

The Linux syscalls summary now reads the general and callbacks journals
separately. I expanded the matrix in the producer workflow and used
the two resulting artifact paths with the actual summary arguments.
Two synthetic records contributed eight history hits, two package rows,
eleven local rows and twenty Z3 starts. Removing the callbacks journal
marked that job missing and the summary incomplete. Six existing cache
statistics tests passed. This edit changes only the reporting inputs.

## Acceptance boundary

The native builds remain unchecked. Ownership evidence is conditional.
Independent same-hash text publication, unguarded invariant attachment,
managed dup/dup3, pthread foreign protocols, Linux File read_exact and
hardware premises remain gated. This Linux sample does not include the
final matrix, Darwin execution, a new backend or shared publication.
