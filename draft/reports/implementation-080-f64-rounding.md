# F64 rounding after separating reuse and pruning

Starting point `b429ba1e58170401d67f9cf3463395528a526f5a`. The
[prior results](implementation-080-f64-proof-scaling.md) include the
earlier mixed square-root failures and basic rounding regressions. This
follow-up measures only current portable F64 rounding via ordinary MCP.
It changes no provider, caller, contract, proof key in storage or deadline.

## Equivalence and failure handling

For a free binary64 input x, the map x ↦ (x >> 62, x mod 2⁶²) is a
bijection to the four possible two-bit prefixes and a 62-bit word.
The prefixes contain sign and the highest exponent bit. Every lower
exponent bit and fraction bit varies freely. This covers signed zeros,
subnormals, either side of ±2, finite extremes, infinities and every
signaling and quiet NaN bit pattern.

Each branch keeps **all** declarations and assertions of the original
query, replacing the free input declaration by a definition concatenating
the prefix with a fresh 62-bit variable. Any original model restricts to
exactly one branch by assigning its low bits. Any branch model extends
back by evaluating that concatenation and dropping the fresh variable.
The original input symbol remains available for counterexamples. Other
free symbols, call premises, observations and fixed-bit constraints
are unchanged. Inputs with existing fixed bits or derived inputs take
the ordinary route.

The production scheduling hint selects a unary floor or ceiling
postcondition with RTZ in the expanded query and a direct summary.
It controls only which complete proof to attempt. The existing summary
bit-vector tactic checks the four branches in order under the same
absolute deadline. A countermodel or UNKNOWN ends the attempt. Only
four UNSAT answers discharge the original query. Existing independent
inline fallback remains available after a failed summary attempt.
No partial result enters the local UNSAT set.

The exact memo now excludes dense jobs, primitive assumptions,
public bound premises and jobs without direct summaries. It requires a
known solver fingerprint, the original full query including declarations,
the provided contract, consumed direct summaries, observed names and
matching mode. It exists for one floating verification. Every caller
still checks its own selected binding and preconditions. The dense
square-root provider and its public-summary caller stay outside this
optimization. No new authority or persistent evidence is introduced.

## Comparison

All groups start from new stores. Basic has five providers and three
wrappers. Ties has five providers and one wrapper. Round has seven
providers and four wrappers. The [data](implementation-080-f64-rounding.json)
give ordered identity and verified evidence digests, server binary hashes,
CPU and wall seconds, body details and starts as defined in the prior
report. The additional quarters array gives each partition check in
seconds. Identical projected check keys and provider and caller pins
were asserted for every row of each group. Direct starts match the
journal. There were no prior verdict or history hits or certificate
replays. An incomplete cell means UNKNOWN. It cannot be compared as
a completed proof.

* **full** uses the original full query with no local reuse.
* **prune** retains only reachable declarations and disables local reuse.
* **hit** uses the full query and exact request-local reuse.
* **prunehit** uses the starting production path with both optimizations.
* **split** adds the complete partition to hit in a diagnostic binary.
* **final** uses the narrowed production path and the complete partition.

Each cell lists verified checks, seconds, direct Z3 starts and exact
local reuses. The denominators are 21, 16 and 32 respectively.

| Build | Store | Basic | Ties | Round |
| --- | --- | --- | --- | --- |
| full1 | file | 21 · 20.96 · 60 · 0 | 16 · 20.71 · 210 · 0 | 17 · 30.11 · 105 · 0 |
| full1 | sqlite | 21 · 25.37 · 63 · 0 | 16 · 28.81 · 210 · 0 | 15 · 30.33 · 51 · 0 |
| full2 | file | 21 · 28.08 · 63 · 0 | 7 · 30.13 · 129 · 0 | 16 · 30.19 · 89 · 0 |
| full2 | sqlite | 10 · 30.20 · 43 · 0 | 7 · 30.24 · 86 · 0 | 15 · 30.38 · 61 · 0 |
| prune1 | file | 21 · 28.99 · 66 · 0 | 16 · 19.95 · 210 · 0 | 17 · 30.20 · 105 · 0 |
| prune1 | sqlite | 13 · 30.21 · 45 · 0 | 14 · 30.13 · 206 · 0 | 14 · 30.41 · 51 · 0 |
| prune2 | file | 12 · 30.07 · 45 · 0 | 7 · 30.27 · 119 · 0 | 15 · 30.25 · 51 · 0 |
| prune2 | sqlite | 10 · 30.33 · 43 · 0 | 7 · 30.42 · 83 · 0 | 13 · 30.38 · 51 · 0 |
| hit1 | file | 21 · 8.26 · 54 · 3 | 16 · 10.64 · 154 · 56 | 32 · 21.61 · 195 · 59 |
| hit1 | sqlite | 21 · 19.07 · 60 · 3 | 16 · 15.71 · 154 · 56 | 16 · 30.19 · 70 · 2 |
| hit2 | file | 10 · 30.16 · 42 · 1 | 16 · 16.98 · 154 · 56 | 16 · 30.24 · 62 · 2 |
| hit2 | sqlite | 10 · 30.23 · 42 · 1 | 6 · 30.51 · 55 · 0 | 13 · 30.78 · 50 · 1 |
| prunehit1 | file | 21 · 18.30 · 58 · 2 | 16 · 11.14 · 154 · 56 | 32 · 21.96 · 195 · 59 |
| prunehit1 | sqlite | 12 · 30.35 · 43 · 2 | 16 · 19.33 · 154 · 56 | 14 · 30.33 · 50 · 1 |
| prunehit2 | file | 10 · 30.19 · 42 · 1 | 16 · 16.51 · 154 · 56 | 15 · 30.16 · 53 · 1 |
| prunehit2 | sqlite | 10 · 30.16 · 42 · 1 | 16 · 25.57 · 154 · 56 | 13 · 30.28 · 50 · 1 |
| split1 | file | 21 · 5.56 · 60 · 3 | 16 · 9.98 · 154 · 56 | 32 · 14.51 · 201 · 59 |
| split1 | sqlite | 21 · 6.36 · 60 · 3 | 16 · 10.89 · 154 · 56 | 32 · 15.24 · 201 · 59 |
| split2 | file | 20 · 24.82 · 70 · 2 | 16 · 16.36 · 154 · 56 | 32 · 23.91 · 201 · 59 |
| split2 | sqlite | 11 · 30.18 · 46 · 1 | 16 · 23.88 · 154 · 56 | 16 · 30.23 · 66 · 2 |
| final1 | file | 21 · 5.63 · 60 · 3 | 16 · 12.48 · 154 · 56 | 32 · 24.38 · 201 · 59 |
| final1 | sqlite | 21 · 6.61 · 60 · 3 | 16 · 16.78 · 154 · 56 | 13 · 30.18 · 57 · 1 |
| final2 | file | 21 · 8.49 · 60 · 3 | 16 · 22.30 · 154 · 56 | 13 · 30.50 · 54 · 1 |
| final2 | sqlite | 20 · 29.69 · 72 · 1 | 16 · 18.88 · 154 · 56 | 16 · 30.24 · 88 · 1 |

## Interpreting the controls

Pruning alone completed one basic group and no combined rounding group.
Exact reuse with full declarations was enough to remove 56 starts from
a completed ties proof (210 to 154). It completed one combined group.
The diagnostic partition completed three combined groups. Each complete
combined proof used 201 starts and 59 hits, including 56 on the ties
wrapper. Four cases in place of one each for floor and ceiling cost six
extra starts versus the completed 195-start full reuse proof.

The split was still sensitive to contention. In the second diagnostic
pair, basic reached 20/21 on File and 11/21 on SQLite. The first floor
attempt reached its last branch and spent about five seconds on that
branch in each store. There was no partial credit for this attempt.
The verifier can then fall back to inline checking. The SQLite combined
repeat reached 16/32. No claim about improved performance under all
loads follows from these samples. In particular, counts on incomplete
runs are censored by the deadlines.

## Model controls

The Rust test uses 13 magnitudes and both signs. Its hand-encoded
RTZ/RTN/RTP expectations include zero, minimum and maximum subnormal,
minimum normal, 1, 1.5, 2 and its two neighbors, maximum finite,
infinity and two NaNs (signaling and quiet). For each input a deliberately
false floor claim produces the same original and reconstructed model in
the correct quarter. The other three branches are UNSAT. These are 130
solver checks. The test also rejects partitioning a defined result or an
already fixed input.

The MCP badround arm uses the maintained truncation implementation
`4e739ecfae5b72c65d6833d5949686395bef67c57510f0048497c6b46d2f5f79`
with its provided contract, deliberately promising floor and ceiling on
two forwarding bodies. The oracle checks the sign that must round away
from zero and reconstructs truncation by clearing fraction bits with
integer arithmetic. A fractional input and exact reconstructed result
are mandatory. The original and partitioned runs returned these models
on both stores and refused commit.

| Claim | Input | Returned truncation |
| --- | --- | --- |
| floor | `0xc307fffffffffffb` | `0xc307fffffffffff8` |
| ceil | `0x431ffffffffffffe` | `0x431ffffffffffffc` |

## Reproduction

Use the pinned Z3 4.13.3 environment, release flags and command lines
in the [previous report](implementation-080-f64-proof-scaling.md#reproduction-and-controls).
Use fresh directories named BUILD-STORE-GROUP with the table labels,
File pinned to CPU 0 and SQLite to CPU 1 concurrently. Each image runs
round_basic64, round_ties64 and round64 in that order. Run the models
and badround arms separately. The summarizer checks each ordered key set
and compares the reported direct starts with journal events.

The full baseline and prunehit binaries are the prior report's two
unchanged images. The intermediate comparisons used a disposable
diagnostic build from the starting tip. To reproduce prune, keep the
original observed declaration cone and disable the local memo. For hit,
use specialize_assertions on all terms and retain the original memo.
For split, additionally dispatch the four quarters on unary, non-dense
summary queries with an F64 value input, RTZ and either RTN or RTP.
The diagnostic mode selector is absent from production.

Order was full1, prunehit1, split1, hit1, prune1, prune2, hit2, split2,
prunehit2, full2, final1, final2. CPU affinity fixes placement only.
Compiles and tests on other cores overlapped some controls and shared
the CPU quota. Wall comparisons are descriptive. Do not attribute
all deadline differences to declaration pruning, memoization or store
choice. The final path retains no declaration pruning because there is
no demonstrated need for it. The exact hits are directly counted.

## Integration recommendation

Integrate `4bbe5eeb64256ebaaefd1449933685c66a501b22` for the scoped
rounding improvement. Keep the combined deadline gate open. In these
pairs no complete original or starting-tip group became incomplete in
the final build. The final path completed 3/4 basic, 4/4 ties and 1/4
round groups versus 3/4, 2/4 and 0/4 in full and 1/4, 4/4 and 1/4 in
prunehit. The final complete basic runs took 5.63–8.49 s and all used
60 starts, three hits and eight partition checks. All four isolated ties
runs used 154 starts and 56 hits with the same 16 verified rows as the
complete original runs. The full verified evidence digest for each
completed final group equals its corresponding completed split digest.
The test is too small and load-sensitive to establish universal latency
non-regression. In particular the final combined File success took
24.38 s versus 21.96 s in prunehit1, and three combined attempts
remained incomplete.

In final2 SQLite basic the floor provider timed out while the separately
checked wrapper verified. No successful wrapper substitutes for that
provider. In final1 SQLite round and final2 File round both floor and
ceiling providers remained UNKNOWN. In final2 SQLite round both providers
eventually verified but ties reached only 35 provider starts before
timeout. The adverse results are retained. No mixed square-root rerun
was warranted by this change to non-dense direct-summary proofs. The
earlier independent square-root evidence and unresolved mixed runs stand.

All eight final focused Rust tests passed, including the Z3 countermodel
test. Both stores rejected both rounding mutations with the models above,
and the existing models arm passed five sign controls and five exact
counterexamples per store. Each negative workspace refused commit.
Unified coverage passed for 694 rows. There was no full matrix run.
