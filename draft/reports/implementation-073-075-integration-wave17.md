# Wave 17 focused integration

The first column is the merge commit, followed by its first parent and
the assigned second parent. The base is the terminal Wave 16 branch.
No concurrent shared correction or unassigned descendant entered this wave.

```
32d54f1b6cafa794a44d9a69e8da003f9d2ffdb2 2fa495de3aea11e8378c4d696d44e9ce31033f09 bd15099f86350c5aee4f7decac3d1b9a532b6d03
81bbce65f0694865d88f1dbf28983d6ecec05f6b 32d54f1b6cafa794a44d9a69e8da003f9d2ffdb2 00a31459a7b53d2c48be7c29ed9b936b0216b09f
aa3ffb5f69991e0f395931a8a9456e17fad56eef 81bbce65f0694865d88f1dbf28983d6ecec05f6b 50287e7c7f510463bf389ef54a38ee76935686b3
6d87895ee9fb083b2109fe537973c06c0b251c5a aa3ffb5f69991e0f395931a8a9456e17fad56eef 36789153feb10bd2f53ca28d4aa4cb662d7c5230
f192a8a52ba962ef4bdb0d7464bf4d7f6aeb0dbf 6d87895ee9fb083b2109fe537973c06c0b251c5a db9e26bac4393da7040d2d1a38e7290468805378
8c51811909db8acce11e9cd7ede5ff7966e4dfd7 f192a8a52ba962ef4bdb0d7464bf4d7f6aeb0dbf 73267cf9cb0ca3f78e1bbdc624c9c90e8cf21615
```

## Current identities

The supplied managed transfer adds a single three-export unified selection
at `examples/profiles/managed/managed_balance_transfer`. Its sorted
implementation digest is
`aa313b564d3cd7e05aa2debe8522d5d67d4a2dc4e23773c182bf16a2685d7d2a`.
All prior function selections and implementation pins match the Wave 16
inventory. The 40 unified selections now contain 628 rows. The 17 labeled
selections still contain 602 rows. The retirement scan covers 92 old
identities, with 94 replacements including two compiler helpers. Earlier
fixed-scope inventories retain their historical denominators.

The integrated primitive runtime digest changed from
`7295d52a60c7f4215333bdeb610e515771a542d54d818814c128c808807cc957`
to `f0260e802033c77b80c215d1e574a84a1d7e3f01e33d24160b6fab9850de993c`.
The managed transfer needs the managed-region runtime. Structural publication
returns its own decision and has no scalar error channel. These changes in
native selection and the ABI adapter required new context checks.

## Reconciliation

* Generic observer checks keep the forwarding guard. Closed calls remain
  explicit. The scalar callable bound also guards the scheduling projection
  at commit. Typed callback, SPG and hosted entry checks stay mandatory.
* Component and record expression arithmetic now enter the cached state
  construction together. Projected input satisfiability is still checked.
  Closed constructor certificates carry their exact implementation, layout,
  type and contract. The static slot uses the approved pure nullary call.
  The historical literal route is excluded. Signed and nested results keep
  their typed proof route and public calls require a separate provider proof.
* The synchronous read and pipe/poll memory assumptions are separately
  recorded in ADR-052. Neither authorizes a public receipt, new dispatch,
  unrestricted foreign access or a general kernel theorem.

## Focused checks

* The ordinary effect checks, managed transaction and read checks, guarded
  region, signed records and hosted feature refusals passed. The schema
  now describes the existing layout and type operations used by static
  constructors. The hosted entry test validated actual MCP requests and
  responses on File and SQLite, including O0/O3 and the restricted helper.
* The three static suites passed on both stores with CVC5 and Carcara
  configured. The initial default environment lacked those executables
  on PATH. The initializer and result certificate reports reproduced
  `static-initializer-calls.json` and `static-result-calls.json` byte for
  byte, including swapped witness controls. All 17 coverage tests passed.
* Explicit generic constraints and ownership passed on File and SQLite.
  Application ownership and private pipe lowering passed on both stores,
  including the rejected dispatch and changed operand controls.
* Ordinary publication added one CString obligation
  `f44c0373e79080a9f2571baeca6f4b7daab7b826d2b4fc0c1b0985370830fa44`
  and its checked run
  `bb74533bf06fed7958d5dadc7c9ec3dd8dd6b395b5337174de602ab02b2f35e4`.
  The trap premise changed, the certificate bytes matched the earlier
  witness, and every prior obligation and run was retained. Only the new
  pair was selected from the MCP commit. The framing stdlib has 65
  obligations and 332 runs. No older premise authorizes the new lookup.
* The named audit now checks 643 bindings, 553 local and 245 external
  calls. It hashes to
  `03d1a8f9cb3af6caffbf28f4cd251d37d078cf57638e3b0c3ea24a670ab51da4`.
  Comparing the expanded roster with its prior proof tables found 127
  changed contexts in 12 selections. Caller, callee and required contract
  multisets and all other audited fields matched. The provider and consumer
  changes were issued from ordinary MCP and checked against selected rows.
* The core provider File and SQLite reports and build inputs matched.
  The first SQLite import stopped on an inconclusive sequence proof during
  concurrent builds. A fresh SQLite replay matched File with unchanged
  solver limits. Both descriptor bootstraps, all six descriptor consumer
  selections and both descriptor executables matched across stores. Stale
  imports were refused. Only the main and run-frame linked proofs changed
  in the descriptor compiler. Its framing receipt stayed identical.
* 26 distinct Rust tests passed. After the first run caught a missing
  pair of limit fields in the diamond test constructor, the corrected
  fixture initialized and checked I64 minimum and U64 maximum through the
  typed call. The six follow-up tests included this correction and the
  active CString proof identity. No boundary assertion was dropped.
* The independent libm import on each store retained the 388 obligations
  with digest
  `a1753f768312d0db26ff6516f037e0a66c3f8ba716a5499a36603bd83198f572`.
  The prior 388 verified results remain scoped to the recorded server and
  authenticated local cache. No new full verification or attribution to
  package certificates was made.

## Compiler and publication checkpoint

* Stage0 matched all 814,429 bytes of the seed reconstructed from the
  Wave 16 seed with the changed proof-file pins. Its SHA-256 is
  `efd3de54072ae5d2df46f4c4d1506437963eda26dbc32f6fe026f6ccad35ac31`.
  The frozen selfbuild reproduced 35 outputs and all 631,525 owned bytes
  (`816db413e0022584de43baeded4131afe09ce4d17a7ce8a0171e32c806eaa5ab`).
* Both cold compiler replies recorded 25 direct solver attempts, two
  package certificate rechecks and 23 history hits with zero misses.
  The ledger changed only in the primitive premise and the main and
  run-frame link receipts. Replaying both captured MCP replies and tables
  with independent composition controls and the native oracle produced
  ledger `d7e87fe7b0d5941236cca229df812414e5b3042c1b2d28ab2b4f5e27a8f84cd7`
  and composition
  `b2c5ce12b6f90f739bac2a3e75d2cf598a401e420c920f69f51d9d2cf035b5b`.
* After checkpoint `819617c32bb6cf6feb02e59ac22d45b065908eb9`, all
  outstanding checks finished. The 44-row stdlib application replay
  produced identical File and SQLite evidence, including both stale
  selections and 14 balance and 27 calculator observations per store
  and optimization level. O0 and O3 are unchecked native observations.
* Eight certificate cases passed across File and SQLite. They covered
  cold and warm reuse, restart, corruption and wrong-key controls.
  Each linked restart rechecked 56 package certificates with 76 history
  hits, zero misses, zero direct solver starts and 55 distinct solver checks avoided.
* The first read driver completed the native observations and exceeded
  the daemon readiness window on restart. The paired run passed with
  the startup wait increased from 10 to 360 seconds. Solver limits were
  unchanged. The conditional frame summary and both application ownership
  and pipe lowering receipts matched exactly. The [read context changes](implementation-073-075-integration-wave17-read.json) record the ten
  changed digests against the earlier read-caller and read-interval
  reports. Other fields of those two reports matched. The process scope
  remains conditional and the generic read edit remains refused.
* The compiler and managed protocol are conditional. Native observations
  remain unchecked. Neither the general File route nor U147 is closed.
  No release matrix, Darwin execution or shared CI result is claimed.
