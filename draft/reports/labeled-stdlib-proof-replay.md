# Six remaining labeled stdlib checks

Base `e22e1838f8276020ca01e220ee9afe0cb6a538e3`. The
[prior experiment](implementation-073-075-certificate-retention.md)
used the unchanged labeled 0.9.42 input plus an isolated 0.9.42-retention
selection. This reruns that scoped HTTP experiment with the same 53
functions and selection VersionHash
`72f88214a25a0f2eb44cb9767106886ea9b846993725321094c355b0c8b58b1e`.
The 103 original rows stay on the immutable input. No product dump was
changed. The [six observations](labeled-stdlib-proof-replay.json)
record the full keys, role, caller or interface, applicable primitive
premises, contract, rule, obligation, context, certificate size and
digest, and each store's actual run and toolchain. They confer no trust.

| Check | Key prefix | Bytes | Previous restriction |
| --- | --- | ---: | --- |
| Slice first observation | f4a2464c | 184 | Quantified index and callback outcome arrays |
| Iterator first observation | 778873ec | 134 | Yield prefix, callback array and overflow exit |
| Join measurement and frame | 72d66a01 | 92 | Two uninterpreted output functions and conditional width |
| Decimal body equation | 6587b3cd | 224 | Labeled logical declaration |
| Decimal public refinement equation | df8ff85b | 224 | Same declaration, selected interface |
| Decimal call refinement equation | e68236f4 | 224 | Same declaration, exact caller |

## Independent replay rules

The traversal selector in the existing fragment format matches the
complete typed token stream, including all declarations, array sorts,
constants, assumptions, guards and exits. Each of the three closed
schemas bounds input and cut trace separately at 4,096 bytes. It reduces
counterexample existence to an overapproximation in integer arithmetic.
The existing cut checker verifies the submitted elimination steps.
The outer key still uses the original wire and language registry.
No sequence length, array size or number of callbacks is enumerated.

For either scan let P(n,A) assert that every j in [0,n) has index j and
false outcome, and in iterator mode was yielded. At entry P(0,A) holds.
The loop premise makes calls equal cursor. A store at calls writes cursor,
so a read there returns cursor. Reads below cursor are unchanged. A hit
uses the present outcome and the unchanged earlier prefix. On a miss,
an arbitrary index in the extended prefix either lies below calls or
equals calls. In the latter case the explicit miss and yield guards
supply exactly the new facts. The checked arithmetic covers that split,
initial bounds, increment, progress and the slice exit at length.
For an iterator the increment either fits or cursor equals Usize maximum.
The latter guard proves only the stated terminal observation equation.
The exhausted case retains P and the negative yield guard. These are
local verification conditions, with no claim about callback purity or
scheduler progress.

For join, actual and expected have identical bodies for every index,
including the separator and untouched suffix. The measurement branch
retains count bounded by maximum minus the new start. In the copy branch
cap equals start plus count plus later. Count and later are nonnegative.
When previous holds, width is one. Dropping the other width and unused
bounds only weakens the refuted query. The rule does not grant memory.
The current selection still resolves intrinsics and checks the ordinary
append call. The join history context binds its actual trap assumption.
The composed unified join provider gate stays separate.

The decimal route checks the exact labeled U64 signature and complete
ordered, parentless, copyable 20-field U8 declaration. The labeled
record has no separate ABI layout row. This proves logical field equations
only. Unified records still require their exact layout. The existing
checker verifies every division, digit, range and expected field. Wire
`ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11`
is shared, but each job and role has its own key and supplemental
obligation. This cannot discharge a whole provider or call by itself.

## Observations per store

| Phase | Direct Z3 checks | Distinct direct wires | Boogie batches | Generated | Replayed |
| --- | ---: | ---: | ---: | ---: | ---: |
| Issue on new selection | 23 | 21 | 1 | 23 | 0 |
| Clean import verification | 0 | 0 | 1 | 0 | 23 |
| Damaged import verification | 6 | 4 | 1 | 6 | 17 |
| Warm or restart, each | 0 | 0 | 0 | 0 | 23 |
| Issuer commit | 0 | 0 | 0 | 0 | 23 |

Both stores exported 275 runs and 149 obligations in the new selection.
A fresh import matched every inspected table. Changing one traversal
trace, substituting another query's proof, inserting 12,288 opaque bytes
and rotating the three decimal role proofs restored exactly the expected
four wires and six checks. The damaged export round-tripped byte-for-byte
and verification left the imported snapshot unchanged. The cold Boogie
batch is real and is excluded from direct Z3 counts. These observations
do not certify the entire package.

Use the build and HTTP reproduction commands in the prior report with
the updated retention driver and helper. The driver writes the observed
keys and counts in each store's results.json. The verdict-only regression
uses a compound byte subscript outside the atomic search fragment.
