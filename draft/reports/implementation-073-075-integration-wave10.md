# Wave 10 integration checks

The first parent starts at [wave 9](implementation-073-075-integration-wave9.md)
commit `592e70e697c42d737c25815aaab7ce29c4d7c653`. Nine ordinary
merges preserve the following second parents in order.

| Change | Second parent | Merge |
| --- | --- | --- |
| Shared wave 8 | `e9e3d2a92f511975455d4f7b2e878a9b8390135e` | `9855e9ee7` |
| Descriptor executables | `50b03cbdaae058eb123e8caec168872bfdba0e44` | `bc3e18d88` |
| Application stdlib | `5aef745a1db50396c7efaf1994735e03f3543b30` | `3744f93ce` |
| Wide F80 proofs | `3bb6a6752a36cdabd4e62acda6087f61b57fe4e9` | `ab90b273e` |
| Certificate replay | `714242d521d9ff8359f78b33c6cc0f13e9240c81` | `4bd2d0cfe` |
| Local syscall projections | `31ff268a129ac656c5336d8ceaa332c2578390b6` | `b77b91a7b` |
| ByteVec bounds | `bdcf65b25b5a938331e0ccbd61caa1f3892892f7` | `8fb637577` |
| Concurrent publication | `15eeb0381e232eab779e673b96717d72d0ddfe43` | `cbc67986a` |
| Record and layout identity | `37838c74f8d2004c895dcce927663b7eafc98260` | `db1568fb6` |

## Inventory and integration

The [inventory](implementation-073-075-integration-wave10.json) counts
1,227 stored function occurrences across 56 selections. The 17 labeled
selections preserve 602 rows (580 bound, 19 private, three detached).
The 39 unified selections add 91 to the prior 534. Two descriptor
executables contribute 55 framing and 35 compiler rows. The remaining
addition is `stdlib.position_iter` in the ordinary application selection.

All 92 retired implementations remain absent. The original 94 replacements
include two helpers. The scanner checks the descriptor compiler dump and
compares its two replacement texts against the original projection with
the provider prefix and local calls rebound. It checks the remaining
imports, bindings and obligations for retired pins. A same-length negative
control changes one byte of the descriptor compiler dump.

The numeric entry gate checks pairs of stdlib version and import graph.
The 43-row version retains both historical and combined syscall graphs.
The new 44-row application version requires the ordinary syscall graph.
The 44-row core selection and 25-row bootstrap selection remain distinct.
Scalar calls resolve against the retained revisions before restricting
the scalar type check to used calls. The merge preserves sum-call
precedence and the existing record grammar for the fallible pair.

The runtime pin changed to
`21e5f7877187cd87fb24bf9c4426306fcd52f76ebc0be0697566c0f41eb5d0ae`.
The instruction registry remains pending. Public MCP authoring refreshed
dependent hosted, core and descriptor libc, scalar stdio and application
proofs. Only the application stdlib index changed in the focused File
and SQLite rebuild of the application, framing, core, portable Darwin,
linux_net and libm selections. The maintained index manifest now covers
all 39 unified selections. This count describes inventory coverage.

## Paired checks

* Original framing and compiler builds on File and SQLite retained
  73 and 49 bindings respectively. Both initially failed the prior
  launcher digest. Generated Rust and compiler build inputs were unchanged.
  The provider and ownership queries changed the frame receipt, output
  span context and launcher digest. The linked subject hashes, output
  span wires and process controls passed on the same captured artifacts
  from both stores. The refreshed launcher receipt is
  `92c5d2960991fe78884a34d2ea18c8a54a2ab080089717e41b7571742a6870d8`.
* Both stores reproduced the [descriptor stdio](implementation-080-descriptor-bootstrap.json)
  and [application](implementation-080-descriptor-consumers.json) receipts.
  Stale original stdio obligations, mismatched File buffers and incorrect
  compiler provider inputs were refused. The 43-row library and five
  descriptor applications ran O0 and O3 controls including 14 balance
  and 27 calculator process cases per configuration.
* The unmodified framing archive replayed 28 distinct certificates per
  store at cold, warm, commit and restart. Cold ran 24 direct checks.
  Warm, commit and restart used 24 local rows and no direct checks.
  After corrupting three independent sequence proofs with the SPG writer,
  both stores rechecked 25 certificates and ran 27 direct checks. Query
  and result projections matched between stores and across both arms.
* The focused eight F80 providers were published once. A loaded File
  restart exceeded the daemon's ten-second readiness wait. The replay
  reused the same publication with a longer startup allowance. Both
  stores returned eight matches cold, warm and after restart, and seven
  with I64 unavailable. The two mutated bodies per store failed proof and
  commit. The original File state also reproduced its first response
  using the updated startup argument. Solver limits were unchanged.
  No general libm UNKNOWN campaign ran.
* Both stores reproduced the 43-row ByteVec decision packet exactly.
  The preflight suite checked 11 implications and seven controls. MCP
  preflight and fallible copy tests passed, including Linux O0 and O3
  witnesses. The five syscall examples retained their first full-entry
  refusals with the new local projection and mutation checks.
* Native publication transaction and workspace tests exercised static
  and shared Linux providers, rollback, winner selection and recovery in
  the opposite store. Layout storage checked the separate V16 exact
  edition and rejected unified 2.5.9.1.1.

## Combined applications and executables

The ordinary application upgrade reauthored the 43-row preimage, added
`position_iter` and refreshed the direct stdlib imports of hello, echo,
calculator and balance. Their function dumps were unchanged.
Clean File and SQLite replays produced identical application evidence,
including O0 and O3 process cases and stale selection refusals. The
descriptor graph used the separate 43-row preimage from wave 9 for
the stale import tests. The independent 44-row core and application
search controls passed at O0 and O3 on both stores. Named replay compared
57 ordinary application rows and 18 hosted fixture rows across stores.
Native replay of the regenerated focused F80 indexes ran 1,603 observations
at each of O0 and O3 on both stores, totaling 6,412.

The [descriptor executables](implementation-080-descriptor-executables.json)
were reauthored through public named-source operations after rejecting
the switched graph. Their versions, imports, obligation files and
semantic files reproduced exactly. Only the generated verification run
history differed, so the archived history was retained. Both stores
replayed the 73-binding framing and 49-binding compiler builds at O0,
including process controls and all five linked compiler subjects.
The descriptor stdlib feature index changed between the incoming
executable tip and the integrated tree. Stage 0 refused the stale
index. With the current graph and 35 independently selected bindings,
standalone Stage 0 emitted 814,001 bytes with the same SHA-256 as both
MCP builds, `e0696fe32c33a78f834789886952b581d6671aa42bf3be7067ff744c04fc1a51`. The first
comparison harness used the wrong digest helper after emission.
The stored output was checked directly with sha256sum on a fresh run.

## Test scope and limits

The focused suites passed 15 Rust library tests, 51 Rust server tests
and 60 Python unit tests. The checker examined 296 tasks and LL-020
across 14 plans. The strict wire test covered 309 named rows, 42 package
references, 76 scalar references and 15 callback signatures. Its first
run exposed the additional callable signature of `position_iter`.
The named lowering catalog and shipped equivalence classification passed.

Native builds remain unchecked. File cleanup and provider proofs retain
their precise assumptions. Linux File read_exact, descriptor ownership,
foreign pthread and loan protocols, pathname provenance and hardware
admissions remain gated. The ByteVec interface choice remains pending.
No public API, presentation or loop policy changed. Darwin remained
metadata-only. No full release matrix or shared publication ran.
