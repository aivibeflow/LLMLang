# U147 mixed inputs and immutable whole-owner results

Base `f488a4c99ca549e448213be9cb2975fc3f282dd2`. The existing
[ADR-054 mapping](../adr/054-structure-operations-and-object-behavior.md)
can now use one value and independent shared record arguments.
The [MCP test](../build/server/tests/unified_mixed_relations.py) uses
the same logical Start declaration at all three positions. Each Start
contains repeated left and right Cell parents with an I32 leaf x.

## Two separately checked forms

* The copyable provider constructs a new Finish. Its promise is
  `record_result(left.x = origin.left.x + 1, right.x = peer.right.x)`.
  Each source satisfies left.x < 0 and right.x >= 0. Construction
  checks the two parent write invariants and the separate Finish
  operation-exit relation left.x <= right.x. Swapping peer and audit
  changes a promised result even with identical physical layouts.
* The forbidden-copy provider returns Start. Its promise is
  `record_result(left.x = origin.left.x, right.x = origin.right.x)`.
  The existing immutable body checker follows moves from parameter
  1 through locals 3 and 4. Only the last live slot can return.
  Each provider proof includes the move chain and each declared leaf
  is checked against the incoming owner. A promise referring instead
  to peer.right.x fails when origin.right.x = 0 and peer.right.x = 1.
  The numeric state proof alone cannot establish ownership.

Both providers take peer, origin, audit. The direct and imported
callers take audit, peer, origin and forward slots 1, 2, 0. Admission
checks the passing mode at each position, the logical revision, the
selected Linux x86-64 SysV type and layout and the exact public mapping.
The caller checks nine input and three independently indexed result
invariant occurrences. A call proof requires separate provider body
and call refinement evidence. No step copies a noCopy value to
construct a new record or returns a borrowed parameter.

Ordinary failures include duplicate actual slots, a loan of the moved
owner, an exclusive reborrow, a stale selected implementation, use
after move, implicit ancestor extraction, stale layout pins and altered
public guarantees. The arithmetic control underflows at I32 minimum
before adding one back. The final invariant control allows origin
(0, 1) and peer (-1, 0) by weakening each source's constraint to
left.x < right.x. The equations produce (1, 0) and the separate
Finish check rejects it.

## Reproduction and scope

Build the locked unified-conformance server and run
`python3 -B tests/unified_mixed_relations.py target/debug/llmlang-server`
from `draft/build/server`. File and SQLite use independent stores.
The test commits each package, imports a clean Git checkout, rechecks
named body and implementation hashes, graph edges and proof contexts,
then exercises both direct and imported exports at Linux O0 and O3.
The native observations, including compiler refusals of moved-owner
reuse, remain unchecked.

| Package | VersionHash | Provider or imported wrapper ImplHash |
| --- | --- | --- |
| mixed | `2fdd91b069e0a8044067e15b611fb7af40588e31e3688fba269a98b3bd79dbac` | `fd2a0b596533ae787623421ebf454e26d62e85fc2dfbbaccc635a79aced525a7` |
| mixedclient | `f9d7816f76d204a37936fe052655c25ffffde7ad6c430f0ccdcd8723a8110123` | `d210ac8bf3789e24e4a99a0babf473c24da5a854bf3633fec03510cff387e4db` |
| linear | `b88e0f09fef84aedd239a9e83ea44c6e42266e00b408101a0dc5b423e43fa248` | `91c7475cb7a5dcc7959c3b92f895170952f1befc3cd1784629a1b8f022998fc8` |
| linearclient | `ccff2c6c65fe2591ae4e23d6610ce85f75dacb522c875ba85c99553d3eb7ab06` | `12346c9decdb9ea2d4e0a74fed9e3b987bf9c07e59c47b5a5716771c48749b97` |

The immutable transfer has one unconditional return, no resource
payload, no cleanup operation and no unresolved drop order. Multiple
owner disposal, record mutation with this mapping, escaping borrows,
conditional result clauses and managed atomicity remain outside this
route.

## Changing the selected move chain

The replacement returns origin directly. Its version is
`72c904f94d448a4ad4ba9d3488fa670d891bab65c96a17e4afd022ea85e10fd3`
and the provider implementation is
`0398a109cecdef0420e9dbbdf4d28cd1805f993a327780b0cc6cf28c06b10815`.
The direct caller changes. The imported wrapper and its package version
remain stable across the explicit repin. Its imports and both proof
identities change.

| Evidence | Two moves | Direct return |
| --- | --- | --- |
| Wrapper context | `39373f5113fdaaf43ce77b97dbe0300671a00a5667a93973e23bb669770f87ad` | `f1ef40b3e6dd9d720183628bd7de79dc0bf0bc8e3683dbc329acea05721c6ffc` |
| Call obligation | `9cfa21da87d65fd25aacfa90224cf8dd5020dcfa516d8802c2329dfaecf54a80` | `7f0b9c0fa4cdc80225fd68e136ccb4ee5d1801f840549c6fb912ebfd33da6fbb` |

Per store the new script rejected 27 change sets, blocked five invalid
commits and refused the stale imported build before repinning. Linux
O0 and O3 observed all four exports with three input vectors each.
Four additional compilations per store rejected reuse of the moved
value after a direct or imported call.

Focused results were 28 library tests, 11 server tests and three MCP
scripts passing. The regressions covered `unified_parent_linear` and
`unified_inherited_relations`. The server tests included receipt
mutation and the prior managed protocol checks.
