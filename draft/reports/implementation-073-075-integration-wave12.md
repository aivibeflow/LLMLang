# Wave 12 focused integration

Base `aacee5afe3315b7e7322f220bd003f17c86edc4d` already includes
`a55bd0403061cd3dc1f82230cb7433acbbd00ea5`. All merges preserved their
original parents. The wave 9 evidence and wave 10 audit remain historical.

| Scope | Second parent | Merge |
| --- | --- | --- |
| Parameter modes | `68dff88ed338133e53962b088992e625c003a8b7` | `94d0efc8f` |
| Selected closure | `e2117a2bc63af0359afc25a4e6b642285132df0f` | `e6ac97b29` |
| Verified scalar input | `07feae5d50a58bb900a1f1d368c84c80b794c618` | `4ae78ba0d` |
| Signature reuse and journal | `ae66b64c9cf711992b759379075a903cb9f64030` | `c7bd2d7d1` |
| Historical dependency coverage | `a8bad85a62aa8e550fb2d498993115e5225a3447` | `295736ad7` |
| Queue synchronization | `cdddaa4ed0c963ac357c4f40253bbadac989232b` | `06cfb3abe` |
| Word certificates | `72fb5efd57a851d5d536c1fc45c43c1a698ee8a8` | `56eb6483b` |
| Bounded transfer | `5c8d8e4e2ca953580e2c459f3c84ebeb8436fa85` | `4801f1921` |
| Iteration and fixed values | `8f62d2e56740dd44a96cad69e142bf8b58691048` | `579456e0f` |
| Numeric upgrades | `97a5511af27d016d4609e88e09c26a04952a9522` | `fc6eb4552` |
| Historical wave 10 audit | `1c10068d28d38c99ddca9eca6727a6e8db923497` | `2fd8346a0` |
| Shared wave 11 | `2d4e3ce138de024730cfef43e12bc7013def737a` | `f4aabf84c` |

## Inventory and selected calls

The independent scan exactly reproduced the [wave 11 inventory](implementation-073-075-integration-wave11.json).
The 17 labeled selections retain 602 rows (580 bound, 19 private, three
detached). The 39 unified selections have 625 rows (615 bodies, 348
distinct body implementations, ten declarations). All 92 retired identities
remain excluded across framing, stdio and compiler (55, 4 and 33).
The 94 replacements include the two additional helpers.

The 389 labeled trials reproduced the annotated roster SHA-256
`06eaf31fc93d6cff1f2db57f9ac5ae555a46ee18d2a0daae6eb426189ff22b16`.
File and SQLite agreed for eight selected graphs, 87 labeled exceptions,
146 occurrences, 88 implementations, 167 public bindings and 270 calls
(125 local and 145 imported, 241 distinct obligation hashes). The
[current replay](../build/server/tests/labeled_selected_closure_e2e.py)
pins `35d873e287786e3f143217cc6e38e83c56250584d326fc79bf9cdf8debfa5a30`.
In a scratch comparison, removing only the new application position_iter
row and substituting the earlier application stdlib version and 113 old
call obligation/context pairs from the historical archive reproduced
`2be1928cf73e38d6e21ecbcd92c5986c949e8bef2e3a3fc620f2f64e63d02990`.
No historical identity was installed into a current package.

## Focused checks

* Before the renderer correction, 45 server tests, four library record
  tests, three scalar host tests, 68 Python tests and 23 shared transition
  tests passed. Coverage, plan and transition checks passed.
* The parameter discovery, retained completion, counted scalar, static
  iteration, iteration import, fixed value, parent specialization and
  affine loop drivers passed. Reopened File and SQLite stores each
  checked 66 stdio, 100 framing and 97 compiler parameter queries.
* Both stores and Linux O0/O3 passed seven acquisition, five echo and
  seven copy process cases each. Numeric core, helper and search repins
  passed the paired comparator, including calculator and balance process
  controls. These observations confer no native proof authority.
* Both stores checked 51 of 52 distinct framing queries by replay, with
  one cold solver start and zero warm, commit or restart starts. Damaging
  the 322-byte word witness caused exactly the header query to return to
  Z3, giving 50 replays and two starts. The paired trace comparison
  covered the integrated intact and damaged readers only. The older
  46-hit wave 11 reader is outside the intermediate 50-hit benchmark.
* The first File journal attempt refused inconclusive stdlib verification.
  A fresh run under lighter load passed without a solver change. File
  used the focused current split in a scratch driver and SQLite ran
  `verification_same_store.py --integrated`. Both checked changed live
  dependency rejection and the warm framing split of 51 package and one
  local replay. The historical before/after timing comparison stays separate.

## Cold import, emission and current proof identities

Stage 0 initially refused the launcher twice. Comparing the complete
receipts isolated a cold `solver_check=true` on the standalone append
body versus a receipt hit at emission. The portable stdlib publication
had already discharged the package query without populating the local
standalone receipt. The single execution flag changed the renderer,
helper, frame and launcher digests.

The [renderer](../src/server/startup_frame/renderer_source.rs) now asks
the same verifier to check the same selected append provider again after
a cold body solve. It compares the entire proof, permitting only the
execution flag on that body to transition from a solve to reuse. The
actual second response supplies the evidence. A failed first proof never
gets a second attempt. No change to the Stage 0 equality gate was needed.
The replay mutation, renderer identity and active publication tests
passed. The active test used the regenerated File packages after an
initial invocation lacked that fixture location.

File and SQLite agreed on every non-path build field. Both ordinary
imports matched the immediately built renderer and launcher subjects.
The launcher hash remains
`b0fc3466d9cabcc17cf4574bbed3124a893c0802eafdd4b8cca8df3e258cdb1c`.
Replacing the two new stdlib verification history file pins in a scratch
copy of the seed reproduced the earlier seed byte digest. The current
Stage 0 and MCP Rust digest is
`d64ff91ab37e318a01cffe877b76319b1691c596aac9a494dc225b5d9eb00eaf`.
The publication check reached its final equality assertion against the
old seed. The captured publication differed solely there. Checked the
saved output against the refreshed fixture and continued through the
linker, negative controls and two Stage 2 reproductions. The selfbuild
seed, runtime and handoff changed. Its 35 members and the 631525-byte
owned output stayed fixed at
`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`.
The descriptor bootstrap comparison changed only the stock compiler
fingerprint. The combined descriptor graph was left unchanged.

The separate incoming proof check's `8e62aa55…` digest did not reproduce.
Both ordinary verification replies, including isolated source facts,
passed the complete ledger checks against the prior wave 11 File build
and current File and SQLite outputs. All six comparisons produced
`0c09727910b4b7c6cac5a5d62786b3e3e704abc262803be5720668000f390e30`.
The [proof driver](../build/server/tests/current_compiler_proofs_e2e.py)
now also verifies the full selected launcher against the publication
fixture. Its final save checks passed on the captured replies. Each had
17 verdict hits, zero direct Z3 starts and zero package rows. The 35
members, 92 linked calls, 62 stored obligations and six historical runs
retain conditional and unproved boundaries.

## Opt-in verified scalar input

The Linux host and both stage images were frozen before authoring the
two inputs. Both stages agreed for scalar_inputs (1096 bytes) and
ordered_gap (542 bytes). The native oracle, stale selection, unchecked
input, wrong image, changed live files and restore controls passed.
The advertised successful response at this revision has exactly five
fields. The [test](../build/server/tests/current_verified_scalar_e2e.py)
checks the complete live response including field names, types and digest
patterns before comparing the stage projections. No cache_stats field
was returned by this host. No later handoff edition was imported.
The two separate authoring runs differed only in their fresh snapshot
IDs and corresponding unit digests. Within each run both stages agreed
on evidence, unit digest and Rust.

These are focused checks. No full release matrix or native Darwin run
was performed. Native output remains unchecked. The opt-in input route
does not authorize general package compilation. No additional resource,
foreign, descriptor, pthread, ByteVec, loop-invariant, display or hardware
policy is implied. Linux File read_exact remains gated.
