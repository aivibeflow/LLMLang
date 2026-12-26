# Wave 8 integration checks

The first parent starts at [wave 7](implementation-073-075-integration-wave7.md)
commit `8c6308eaa9851a40cb1585e4009c3d8e47af155a`. The ten ordinary
merges preserve each assigned commit in order.

| Change | Second parent | Merge |
| --- | --- | --- |
| Shared catalog and renderer correction | `0101d458c0a5a7385d94a337104cfdaf141e9663` | `1072b4bc` |
| Child and stream examples | `9c53d03f44c62172c3ccfed6a4a03c7352359ea4` | `c9016f8c` |
| Linux descriptors | `feb94294cad300168605f3c403e185390ad76044` | `e1742e88` |
| Copy enum calls | `d92cf6562044662c28325bacc923e13fda669d58` | `1f5c6824` |
| Scoped verification reuse | `c8909094accadca394c7b9f695392cbeecd18df2` | `920a21da` |
| Static selection and startup | `55ba74a57b5facec819e566deb1baa0949facfca` | `1b4a0c5f` |
| Foreign declarations | `4149f852b97d361f3652579381ea5547b3459604` | `f601875f` |
| Join and echo reservations | `bdeed26b3d8c55d3646f8b846c426259d05ef3a1` | `48c446c1` |
| Darwin local scalars | `2cbc0fc3508ca31f5cc8259d596284769450fea6` | `851b09c4` |
| Record repinning | `199aa8be1e4e7864e1335e57ca5ab965f05b1570` | `21835444` |

## Selected packages

The [inventory](implementation-073-075-integration-wave8.json) counts
stored implementations by package selection. The 17 labeled selections
retain 602 rows (580 bound, 19 privately reached and three detached).
The 29 unified selections hold 457 rows. Two new example directories
add five child and seven stream decisions to the existing 24 local
syscall example rows. Two independent descriptor directories add 14
syscalls and 14 libc functions. Their four builtin providers already
belong to the framing selection.

All 92 historical implementation IDs (55 framing, four stdio and 33
compiler) remain outside those selections. The 94 current implementations
include two compiler helpers. The scan compared implementation sets,
checked labeled call compatibility references and decoded the unified
binding, import and verification obligation frames for retired pins.

## Combined checks

The timing wrapper delegates the unchanged tool and arguments to
`call_inner`. The source audit checks that delegation before checking
the profile guard. The semantic graph cache still checks the complete
static seed for each owner. Qualified scalar lookup retains all matching
provider slots and versions, with a separate local exception for array
length. Named replay checks foreign metadata first. Enum forwarding and
tail record calls retain separate selection and proof paths.

The runtime digest is
`sha256:60e2f6333db92f849d5ef85956c4145dcb207326497f0502f9263a60d67c26d5`.
The instruction proposal context changed with it. No hardware proposal
gained admission. Ordinary MCP commits supplied fresh hosted and libc
verification tables. Three Linux stdlib profiles rejected the old
feature indexes. Fresh imports without that optional index derived the
new index from the same published rows. The core stdlib build inputs
differ from wave 7 only in the capability graph digest.

## Replays and refusals

- All 20 selected server unit tests passed. Eight cover the named
  catalog, every shipped classification, five renderer controls and
  instruction refusal. Six cover assignment of features, copy and join
  receipts, reservation exits and provider substitution. Six cover
  qualified calls, direct and imported pins, historical requirements,
  signature separation and ambiguous slots.
- The Python acceptance, coverage, projection, package replay,
  conformance and CI statistics suites passed 58 tests. The separate
  binding catalog test passed. The plan checker covered 296 tasks
  and LL-020 across 14 plans.
- The 66-row Linux core and the separate 32-row descriptor graph
  replayed from Git on File and SQLite. The latter selected 4 builtin,
  14 syscall and 11 libc rows, leaving three private decisions.
  Each store rejected three stale imports and six invalid requests
  and passed O0 and O3. The hosted protocol retained nine explicit
  assumptions. Linux File read_exact still requires all-return
  confinement, release and isolation.
- The Darwin harness checked ten declarations, 21 portable rows and
  15 separate local scalar lemmas with 30 obligations on each store.
  Six mutation controls ran. All 11 File candidates remain refused.
  These checks confer no platform authority. No Darwin native run
  was attempted.
- The stdio import first rejected stale call obligations. Ordinary
  authoring supplied six new query hashes across stdin, stdout and
  write_all. The read proof stayed unchanged, as did all implementation,
  cleanup and provider pins. The independent stdio driver re-authored
  the four forwards, rejected missing and stale obligations on each,
  and compared cold File and SQLite builds at O0 and O3. Generated
  source retained digest
  `b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914`.
- The compiler driver reached its final comparison with the previous
  fixture after independently matching Stage 0 to MCP, linking both
  artifacts and checking process, capacity and stale inputs. Only the
  seed and launcher fields differed. In the 813,988-byte seed, only the
  stdlib/function_features.pb size and digest line changed. The
  launcher links the new ownership and provider proof through the
  checked frame receipt. Its helper and renderer digests stayed fixed.
  The 35 bindings and 630,611-byte emitted Rust stayed identical.
  The [receipt](../build/server/tests/fixtures/compiler_publication.json)
  records the exact seed, launcher and emission.
- The static recovery driver exercised both journal and switched
  interruption points for both import and commit in each store.
  The maintained cache driver checked builtin and syscalls cold,
  warm and after restart in both stores. This targeted replay does
  not measure speedup or close the outstanding paired libm workload.
- The enum tests checked five public functions and 54-case local and
  cross-package witnesses at O0 and O3 on File and SQLite. Cross-target
  record upgrades exercised contract and feature rollback and the
  transitive cleanup closure. The isolated join witness passed native
  allocation and byte checks on both stores at both optimization levels.
- The foreign inventory originally expected zero unified declarations.
  It now requires exactly the ten in the independent Darwin selection
  alongside the original ten labeled declarations. Structured File
  authoring and named SQLite authoring matched the shipped function,
  signature, binding and import dumps and indexes byte-for-byte. The
  15 refusal cases and Linux named pointer adapter controls passed.
- The Linux application recipe supplied current obligations and runs
  for hello, echo, calculator and balance. The raw syscall hello stayed
  unchanged. The ten-package File and SQLite replays agreed at O0 and
  O3, including echo reservation faults, 27 calculator and 14 balance
  cases per build. The two evidence files shared SHA-256
  `6463315f18516ee55ab3927d77063d1d5cf6d11532e014ffc96c853947d53870`.
- Static selection, selected dependency repinning, local and package
  record calls, owned byte updates, sum calls and fallible copy passed.
  The direct Z3 starts for a new request and the three receipt damage
  cases were 1, 0, 1 and 1 on both stores.
- A second cold File run of the complete compiler driver passed the
  updated fixture comparison. Stage 0 source and the publication JSON
  matched the preceding independently checked outputs byte-for-byte.
- Layout eligibility, record invariants and POD cleanup traces passed.
  The POD harness exercised 43 mutation checks, four construction
  checks and 17 invalid type, ownership or layout controls.
- Stream replay exposed a stale discovery index in the independent
  linux_net package. MCP derived the current index. A separate syscall
  dependency driver re-authored that selection, checked all 65,536
  ports and replayed the graph on both stores at O0 and O3. Its version
  stayed `e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091`.
  The child and stream drivers checked ten and fourteen local obligations
  respectively and rejected eight and seven mutations per store. The
  production process and network entry paths remain refused.
- Both cold imports of the 121-row libm selection retained 1,144
  VERIFIED and 375 UNKNOWN historical run records. This inventory
  adds no hardware proof.

## Scope

The inventory lists 31 focused drivers. The digest paths refer to the
local run outputs, with paired File and SQLite example evidence checked
for equality. Native execution remains unchecked. Descriptor ownership,
foreign pthread authority, independent display conflicts and unguarded
loop invariant attachment remain outside admission. The checks did not
run the full release matrix, guest builds or Darwin native execution.
