# Linux integration of conditional induction, records, native inventory and recovery

The first parent starts at [wave 3](implementation-073-075-integration-wave3.md)
`04c11cd18688ce704ae140063275c1d5888bce95`. The four merges preserve
these parents and their intermediate commits.

| Change | Second parent | Included | Merge |
| --- | --- | --- | --- |
| Conditional affine induction | `f04ec2f38dac21f28373d93aa4a62b696661548a` | `26ebddf1` | `16392ffa` |
| Concrete records | `b5aba0c81bb39b6444be8e501b838beae7f7305a` | `fcae9a5b` | `2eedadc4` |
| Native inventory | `04949bd4413c0bf6e857a7538df008592489b82b` | `8c8ac856` | `2bd188c8` |
| Unified recovery | `12b7761d8bf0780ddd633c1c7a1e608ab7aba60f` | `38bc8318` | `9a574636` |

Two documentation conflicts required resolution. The [generic caller report](implementation-073-075-sum-calls.md)
keeps its original path. The [concrete caller report](implementation-073-075-concrete-sum-calls.md)
keeps the incoming text under a separate name. Both adjacent U132 and U133
updates remain in the ADR plan.

## Runtime and proof identities

Only `native.rs` and `c_abi.rs` changed among the runtime v3 inputs.
The [context snapshot](implementation-073-075-integration-wave4.json)
records the original and integrated receipts.

* Reconstructing the five raw scalar and five errno adapter queries under
  both runtimes reproduced each hash. The 21 libc edges feed another
  16 obligations. The 37 subjects are unchanged. Only the libc aggregate
  and ten query hashes changed in the scalar publication fixture.
* The managed descriptor replay changed the primitive contract. The three
  transfer queries reproduce under both contexts. The proof differences
  were confined to cleanup, ownership, seek and owned close.
* Ordinary MCP authoring regenerated the stdio obligation dump and index.
  The stdin and stdout ownership and assembly queries changed, as did
  the write_all write and assembly queries. Both stored runs refer to
  the unchanged read obligation
  `315af0ab287543c26befd6583ab6a06933ffeec7c0f69bf174919922e7648cb4`.
  Their bytes remain intact. All other files under draft/packages match
  wave 3, including the selected and alternate implementations.

## Combined MCP tests

* Recovery on File and SQLite restored the exact graph and history,
  reproduced exit 3 and refused 19 damaged imports and three stale
  receipts per store. Local identity, duplicate, named writer, ordinary
  scalar and named byte sequence checks passed.
* The earlier guarded sum test expected renamed binders to fail in
  a reopened workspace. The revised test checks the retained pin and
  full row, verifies the reuse and republishes the original version.
  It checks independent spelling conflicts at apply and at the commit
  of an already staged competitor. Six implementations replayed at O0
  and O3 on both stores.
* The concrete sum caller produced six checks and 56 receipts. Seven
  edits failed at apply and five failed at verify and commit. A weak
  guarantee stayed UNKNOWN. Five sum contract pairs and the explicit
  generic caller and parametric sum regressions passed. The nested
  record test verified 37 mutation checks and refused ten proposals.
  It exercised transient, early, normal and cleanup invariant failures
  and compared O0 and O3 traces on both stores.
* Per store, the affine step test verified 14 checks with four expected
  input probes. Loop induction verified 16 checks. The step, loop,
  cleanup and submission tests recorded 11, 20, 22 and 38 refusals
  respectively. The cleanup and submission reports retained 11 and
  seven assumptions. Unguarded invariant attachment remains outside
  the admitted forms.
* The raw and managed descriptor and approved scalar drivers passed.
  Hosted pthread lifecycle verified ten checks and rejected 27 guard
  omissions per store. Managed dup and dup3 and the foreign pthread
  protocol remain unapproved.

## Product and build checks

The coverage projection matches wave 3 byte for byte, including 23
roots, 55 current framing implementations and four stdio replacements.
A File MCP session imported clean Git copies of builtin, syscalls, stdlib
and framing. After restart it imported the refreshed stdio package and
built both products at O0. The union contained exactly 59 implementations.
The native framing witness passed. The generated source hashes were
`8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc`
for framing and
`b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914`
for stdio. The separate stdio driver re-authored all four exports,
checked both stores at O0 and O3 and refused missing and stale obligations
for each export. Read conditions and write termination remain open.

The default and unified-conformance server binaries built offline with
locked dependencies. Selected Rust tests passed in the server (96),
library (73) and unified profile (42). The Python tool selection passed
47 tests. Eight Linux loan controls passed and File read_exact still
requires all-return suffix confinement, release and isolation.

Native inventory and lifecycle passed with both stores, including static
and shared library replacements and stale receipt rejection. The scalar
and pointer callback test reproduced the wave 3 modular query and
refinement contexts exactly. The managed descriptor, scalar and stdio
originals in the snapshot equal the integrated wave 3 entries.

The first instruction run refused UNKNOWN provider evidence under load.
After compilation the original driver passed without changed limits or
retries. It checked 21 SIMD exports, including 65,536 EXTRQ control
pairs, and ran on the host and the baseline and optional QEMU profiles.
All 13 alternate routes are unchanged. The 21 boundary digests changed
with the runtime. Hardware approval remains pending with no linked
receipt. Native execution is unchecked. These are focused Linux tests
and do not cover the final cold matrix.

The record callback replacement control passed. Both HTTP schema
checks passed using the system Python with jsonschema 4 after the
default environment lacked that module. In total 30 focused driver
invocations passed, counting separate store or mode invocations once
each and excluding earlier failed attempts and the combined File replay.
