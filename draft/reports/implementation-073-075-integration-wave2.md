# Focused Linux integration after the framing replacement

The starting point was [wave 1](implementation-073-075-integration-wave1.md)
at `0263ba9d0cea2e0a4dd8fbb81444ec3ef7cf98e4`. Five ordinary merges
preserved the following parents in order.

| Work | Commit |
| --- | --- |
| U135 verification cache | `195c55f2fdc7f4de9163b5f06340bae08b0f4109` |
| Affine submissions | `93468afee1e284854d55eb5dd760fc4e56c248b5` |
| Propagation and failure | `539c6ac56e9a75c179bdfacd32517c66674064b0` |
| Framing graph and U018 | `42effe3e31ae8732a60025e9252ff93f10ffc1d7` |
| Local loan evidence | `fbaa333f594eeef19bbd6f640b0ff2e4b7e4f869` |

The merges had no textual conflicts. The verification cache initialization
and tagged scalar failure check both landed in `lib.rs`. The exact
[Linux provider selection](../packages/profiles/linux-framing) supplied
the loan and graph checks. The provider receipt used archive digests
of those three directories and the versions and imports observed by
ordinary MCP import into a fresh File store.

## Runtime context

Of the primitive runtime v3 inputs, only `native.rs` changed since wave 1.
The [snapshot](implementation-073-075-integration-wave2.json) records the
new runtime and the two [scalar receipt](implementation-080-scalar-publications.json)
digests. Reconstructing the five transfer and five errno adapter query
preimages under both contexts reproduced both sets of hashes. All 21
libc call edges bind the adapter context. The projection input includes
the call edges, changing the other 16 obligation keys too. Replaying the
old and new 37-row tables retained the same obligation subjects. The
syscalls obligation table, selected bindings, imports, package versions
and approved five raw domains and possible effects remain unchanged.

## Focused controls

* `verification_cache_scale.py` measured 52 SQLite requests over 13
  scalar stand-ins with 274 functions and 262 selected bindings. Cold
  verification started 13 Boogie batches. Warm verification, commit and
  restart started zero batches and zero direct Z3 checks. Restart recorded
  300 generation disk hits. The workload models the inventory widths.
  `verification_certificate_target.py` passed with cvc5 and Carcara at
  the [pinned digests](../../research/semantic-representation/spg-and-identity/LARGE-SPG-SCALE-01/probes-fad805c6/README.md).
* `affine_submission_e2e.py` rejected 25 invalid cases, replayed seven
  assumed boundaries after restart, ran the native application and
  refused Linux i686. Build status stayed `unchecked`. This covers the
  hosted computation slots. General factory signatures remain open.
* `unified_propagation_e2e.py` checked eight providers and 16 refusals.
  `unified_fail_e2e.py` covered three labels and the reversed guard.
  Both exercised File and SQLite at O0 and O3. Size spelling, 11
  parametric declarations, 29 concrete sum callers and seven owned
  cursor forms also passed their existing drivers.
* `check_local_loans.py` confirmed six storage diagnostics, 29 invalid
  blocks and six stale import refusals per store. The Linux File
  `read_exact` refusal still requires all-return suffix confinement,
  release and isolation. Local storage checks confer no pathname
  provenance or foreign authority. `check_memory_read_exact.py` exercised
  the internal MemoryReader separately on both stores at O0 and O3.
* `check_linux_approved_scalars.py` reproduced the 80 solver cases and
  rejected 14 wrapper and 41 caller edits. File and SQLite each refused
  three stale builds and passed native success, EBADF and 17 injected
  controls. `check_linux_loans.py --file-control` retained the three
  raw loan refusals and passed all eight private native tests.
* The generation, verification reuse, package certificate and selected
  repin drivers passed. The cold package replay counted two checked
  certificate hits and 18 sequence solver checks. Damaged or substituted
  certificates forced the original queries back through the solver.
* `builtin_instruction_e2e.py` ran through public MCP with retries of
  unchanged requests after floating verification deadlines. The host and
  both QEMU profiles ran the linked oracles. All 13 alternate routes and
  publication versions stayed fixed. The 21 new boundary digests remain
  pending, with no linked receipt.
* Rust selections passed 33 server tests and seven library tests. Two
  additional server tests replayed the selected Linux provider graph
  and the MemoryReader archive. Four tests needing other catalogs stayed
  ignored. The 42 library profile tests and 45 Python tooling tests passed.

## Current framing selection

The [replacement graph](../packages/bootstrap_spg_framing/README.md)
retains the three selected providers. The original 55 rows remain in
the comparison fixture only. The five U018 corrections have distinct
active identities. Their successful checks do not establish behavioral
equivalence with the refused bodies.

Using `unified_framing_dispatch_e2e.author` with the current contract
pins and refusal controls on a fresh File store reproduced all 55 pins.
The countermodel commit returned `VerificationFailed`. Eight root
mutations failed at apply. The verifier checked 53 body and interface
pairs, 135 local refinements and six provider checks. The three read
checks retained conditional query
`345b98ff27ba5f7d4968272e6c81f348f778f67444ae90a9b722b36af4207451`.
Syscall and trap remain assumed. The workspace stayed `PARTIALLY_VERIFIED`.

The publication resolved 147 call obligations and 86 vector dependencies.
Version `f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a`
and generated O0 source SHA-256
`8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc`
matched the stored selection. Of 37 generated package files, 35 matched
byte for byte, including the verification obligations. Only the verification
run history and its index differed. The historical observations remain
intact. This focused authoring path omitted the separate stage0 comparison.

`current_framing_catalog_e2e.py` restored the checked-in graph on File
and SQLite. Each refused four damaged imports and one stale receipt,
executed the framing witness and reproduced the inputs after restart.
Each default server refused 14 inspection requests under root or
transitive provider drift, recovered on restoration and refused to
build the unified graph. Both stores returned identical tables and
build inputs. The native artifact remains `unchecked`. This run did
not include the final full cold matrix.
