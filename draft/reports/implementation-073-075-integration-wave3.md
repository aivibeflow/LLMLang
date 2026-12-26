# Linux integration of callback, ownership and catalog changes

Six ordinary merges from [wave 2](implementation-073-075-integration-wave2.md)
at `4a620cb341707d43eebfda57c836e5a1de4c596b` preserved the following
tips. The descriptor commit was already an ancestor of the pthread
commit. No text conflicts required resolution.

| Work | Commit |
| --- | --- |
| Descriptor transfer | `8f73ee4834e8572f1913691030be0b4a2920fa37` |
| Hosted pthread lifecycle | `b6c08d61ce44b5fb309131b47d6bc3086ec2d738` |
| Concrete sum contracts including nested exits | `eea5701cf88d0c0813afc505a45008c61d960bbf` |
| Affine loops and selected task effects | `b2b1f89ab6f898cfc0bfeae74c8d6c7235f01a09` |
| Nested record callbacks | `fece99ab2c07c4b946dfff4411d6338f5fe85131` |
| Four stdio replacements | `fb2a64b49135e552339970f408dcfaccf8566fda` |
| Retained callback requirements | `0215054e4afb6daa6bf31a5cb460f9cf46647409` |

## Proof identities

Only `native.rs` changed among the primitive runtime v3 inputs.
The [context snapshot](implementation-073-075-integration-wave3.json)
records the new digest and the [scalar publication](implementation-080-scalar-publications.json)
identities before and after this change. Reconstructing the five transfer
and five errno adapter queries in both contexts reproduced the two sets of
hashes. The 21 libc call edges bind the adapter queries and feed the 16
other obligations. The two 37-row tables retained the same subjects.
The syscalls obligation digest, package versions, bindings, imports and
five approved raw domains and possible effects remain unchanged.

## Typed callers and hosted execution

* `unified_sum_contracts_e2e.py` verified five body and public refinement
  pairs, with nine apply refusals and seven verify and commit failures.
  Each File and SQLite O0 and O3 build exercised 67 comparisons.
  `unified_guarded_sums_e2e.py` replayed six implementations with
  195 results and four non-Copy destruction traces per build. The
  propagation and explicit generic caller regressions passed too.
* `unified_affine_loop_e2e.py` verified 12 checks for six providers
  and rejected 14 invalid loops per store. Both stores executed O0
  and O3. `affine_submission_e2e.py` checked 28 refusals per store,
  reverified after restart and ran the Linux application. The seven
  hosted boundaries remain assumed. The cancellable pair call retained
  obligation `9a404f985125039b8bc8d415b892315e5d3637c31867b9241f48dc0d8c2803a2`
  and context `546213c3a68099f0b6c6642b813a04fe4eeb99bf74fea6195d708207524b6d4a`.
  Its integrated primitive contract digest is
  `sha256:5a0c721abcb61adcd8589e794b2237ae6d3bab76f57066c5dcde6ab0dc4a8a72`.
* `check_pthread_lifecycle.py` verified ten internal checks and rejected
  27 omitted guards per store. O0 and O3 exercised hosted lifecycle and
  spawn failure. The foreign pthread protocol remains unapproved.
  `check_linux_descriptor_transfer.py raw` retained the missing fresh
  acquisition and atomic replacement conditions for dup and dup3.

## Descriptor and stdio reconciliation

The original managed descriptor test failed receipt equality on the
merged server. I built a second conformance binary from `8f73ee48`
and replayed the same three-package Git checkout. Its full receipt
matched that commit's [descriptor fixture](implementation-080-descriptor-transfer.json).
The merged runtime changes the raw syscall contract and the associated
cleanup, ownership, owned close and seek queries. Rehashing the exact
`llmlang-stdio-descriptor-transfer/v1` inputs under each context reproduced
both sets of three query hashes. Only those hashes changed in the fixture.
The unchanged driver then passed on both stores, including seven source
mutations and the linked managed descriptor controls per store.

The cold stdio import from `fb2a64b4` failed with
`call obligations disagree with the resolved source`. Using the
descriptor binary at its earlier runtime reproduced all four original
proof records and obligation rows against the selected Linux providers.
Ordinary MCP authoring under the merged runtime generated the same
VersionHash, four implementations, providers and required contracts.
Only the following proofs and corresponding call contexts changed.

| Caller | Updated query hashes |
| --- | --- |
| stdin and stdout | ownership and assembly |
| write_all | write and assembly |

I installed the regenerated obligation dump and index plus those six
[query hashes](../build/server/tests/fixtures/stdio_proofs.json).
The read obligation stayed
`315af0ab287543c26befd6583ab6a06933ffeec7c0f69bf174919922e7648cb4`.
The two stored runs both refer to it. Their dump and index remain
byte-identical to the original stdio selection. No newly timed runs
were substituted. Read conditions and write termination remain open.

## Callback dependencies

The scalar and pointer replacement test retained the importing version
`43ccff9e03ba6bbe34b9ebfc78cc45d7ccd217948231e136d298d7539b98c9e7`
on File and SQLite. It checked the retained modular query separately
from the selected implementation contexts, including a transitive
replacement. The record test rejected the incorrect projection,
accepted the replacement preserving the required field, and executed
both Linux builds against the local C fixture. The tests confer no
authority for arbitrary foreign callbacks.

## Cumulative release selection

`current_stdio_catalog_e2e.py` regenerated the four forwards and
checked all proof identities. File and SQLite restored clean Git packages
and executed the descriptor and typed host witnesses at O0 and O3. Both
stores produced the same inputs and outputs. Each export also rejected
a missing obligation and a rekeyed obligation.

An additional File replay imported builtin, syscalls, stdlib and framing
from the wave 2 selection and refused the original wave 3 stdio archive.
After restart the four packages were intact. Import of the regenerated
stdio archive completed the selection. Inspecting the two calling
packages found 59 distinct functions. The framing checker reconciled
147 compatibility edges and executed its native witness. The O0 source
digests matched the original observations.

| Package | SHA-256 |
| --- | --- |
| bootstrap_spg_framing | `8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc` |
| bootstrap_scalar_stdio | `b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914` |

`tools/check_unified_coverage.py` produced identical reports before
and after the receipt update. It counted 23 roots, 55 replaced framing
rows and four replaced stdio rows. The historical classifier still has
679 matches, five refusals and ten declarations. The active corrections
make no equivalence claim for the five refused bodies. Alternate profiles
and the four retained compiler and syscall inputs are unchanged.

## Additional controls and limits

* The server selection passed 79 tests. The nested callback cases used
  owned, shared and exclusive inputs with File/static and SQLite/shared
  linkage at O0 and O3. They exercised the counterexample and damaged
  layout and proof controls. The library selection passed 36 tests and
  the unified profile suite passed 42. The Python tool selection passed
  47 tests.
* `check_linux_approved_scalars.py` replayed 80 model cases, 55 rejected
  edits and 17 injected native controls per store. `check_linux_loans.py`
  passed eight private native tests and kept Linux File `read_exact`
  refused for lack of all-return confinement, release and isolation.
  No descriptor, pthread or foreign memory approval follows.
* These focused Linux checks omit the full cold matrix. The combined
  59-function check used File at O0. The two-store stdio test covered
  O0 and O3. The independent callback repin test used an abstract
  alternate binding for negative selection checks. Native execution
  was Linux only.
* Earlier instruction runs hit floating verification deadlines under
  concurrent load. One consumer refused missing provider evidence when
  the provider returned `UNKNOWN`. The final isolated run passed without
  retries or changed deadlines. It retained 13 alternate routes, checked
  21 SIMD exports and ran the linked oracles on the host and both QEMU
  profiles. All 21 boundary digests changed with the runtime. Approval
  remains pending and the linked receipt remains absent.
