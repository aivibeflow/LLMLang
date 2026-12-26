# Linux integration of scheduling, mixed records, scalar predicates and loan checks

Four ordinary merges started from [wave 4](implementation-073-075-integration-wave4.md)
at `e03943f3c1b5c7174632c9a54c0e04790a3b6e49`. There were no text conflicts.

| Change | Merged tip | Merge |
| --- | --- | --- |
| Completion workers including scheduling effects `5d5df55a` | `9c9b7de731f8143336f6208807f10337977b9c80` | `57505a2d` |
| Mixed record fields | `ae7bb9d2c1caf3ba2ec3ca2ebe846053265d7ba5` | `79cbf539` |
| Short-circuit Boolean returns | `59bd83ef9562a2780cdca5cdcbe0bc997fa6611d` | `f8f0d627` |
| Bounded Linux I/O comparison | `ae205dff9e5a00a9fb4156da35703bccbdf913e9` | `feec5156` |

## Ordinary authoring and replay

* File and SQLite each re-authored and restored the exact
  [completion_work fixture](../build/server/tests/fixtures/completion_work)
  at `b6dc3f5a547145c20d260246c09a3dfe641d4551a5d9a1c098a4228a06e4878f`.
  Five implementations yielded ten verified body and refinement checks
  with no primitive boundaries. Both polls use the same child and
  required contract. Both stores ran O0 and O3 builds. This fixture
  remains separate from the 59 framing and stdio replacements.
* The hosted completion replay retained nine assumptions, checked five
  refusals and exercised thread startup failure. Callable effects ran
  through the default daemon. The [snapshot](implementation-073-075-integration-wave5.json)
  records scheduling contexts for the combined conformance binary,
  including the imported consumer and the changed selected callback
  and cleanup providers. These contexts include the executable digest.
* Mixed records exposed a test expecting a renamed local to fail in
  its original workspace. The integrated test compares exact declaration
  and release pins in two workspaces. Reuse in the reopened workspace
  retains the complete stored rows and the same version. The independent
  workspace still rejects the competing spelling. The wave 4 guarded
  sum test ran unchanged.
* The short-circuit test restored 11 predicates and a qualified caller
  on both stores and executed O0 and O3. The input includes the historical
  U8 digit predicate. The selected mixed field profile remains Linux x86-64.

## Runtime receipts

Only `native.rs` changed among primitive runtime v3 inputs. The new digest
is `sha256:3fc327f7e2b4e24f869e74c4266e989fe2a91c4f613cba6b180147ef6b664c09`.
Reconstructing all five syscall and five errno adapter query preimages
reproduced their hashes under both runtimes. The 21 libc edges and
16 other obligations retained the same subjects. The three managed
descriptor query preimages changed only in cleanup, ownership, seek
and owned close evidence.

Ordinary authoring regenerated the stdio obligation dump and index.
Only the stdin and stdout ownership and assembly queries and write_all
write and assembly queries changed. The read obligation and the two
stored runs referring to it stayed unchanged. Every other file in
draft/packages matches wave 4.

## Linux I/O

The offline build reproduced the [pinned v6.12 comparison](implementation-080-linux-io-conformance.md)
from the digest-checked archive. The initial objtool link picked a static
libelf archive. After supplying the local shared library link I resumed
the same build from the checked configuration. Both the resulting
vmlinux and the comparison JSON matched the published SHA-256 values.
The inspector checked 30 byte ranges and the Z3 arithmetic controls.
The image was neither installed nor booted.

The combined three-provider checkout used replay manifest
`0d2a83667151b99288ba918280d4d51eb73be46498e05b9c555fb64e9399a500`.
The frame packet for this selection has SHA-256
`f3b2d4650791a56e1b712f1168cb4269763189ff9f48b51c39999cd269a88d9c`.
Its 18 checks and 12 conditional induction results leave admission
false. File and SQLite refused File read_exact. The private adapter
harness passed nine native tests. Independent local storage and
MemoryReader checks passed. Confinement, release, isolation and
pathname provenance remain open.

## Combined checks and limits

The File replay imported builtin, syscalls, stdlib and framing from Git.
After restart it imported refreshed stdio and built both products at O0.
The framing witness passed. The union contained exactly 59 implementations.
Framing and stdio generated source hashes matched wave 4. The separate
stdio driver covered both stores at O0 and O3, including stale and
missing obligation controls. The coverage projection is byte-identical
to wave 4 with 23 roots. The scalar and pointer callback replay retained
its exact query and refinement contexts.

Default and unified-conformance server builds passed offline with locked
dependencies. The focused checks comprised the following selections.

* 47 server tests passed plus two explicit archive tests for the
  combined Linux reader and stale memory proofs. Four other ignored
  catalog tests were outside this selection. The library passed 61
  selected tests and the unified profile passed 42. The Python tooling
  selection passed 47 tests.
* 23 successful focused driver invocations covered the ordinary,
  scheduling, loan, descriptor, scalar and instruction paths above.
  This count excludes the separate combined File replay, earlier
  failed attempts and the offline image comparison. The mixed record
  run verified 43 mutation and four construction checks, reused 53
  state checks and exercised cleanup traces at O0 and O3 on both stores.
* The instruction driver preserved 13 alternate routes and checked
  21 SIMD exports on the host and two QEMU profiles. The 21 boundary
  digests changed with the runtime. Approval remains pending and the
  linked receipt remains absent.

Native execution remains unchecked. Managed dup and dup3, the foreign
pthread protocol and unguarded invariant attachment remain outside the
admitted forms. This isolated selection excludes the separate wave 2
CI correction and the final cold matrix.
