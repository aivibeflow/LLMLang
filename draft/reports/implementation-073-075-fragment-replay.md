# U135 integer cuts and sequence concatenation certificates

[Measured inputs and counters](implementation-073-075-fragment-replay.json)
use the [prior 52-query inventory](implementation-073-075-sequence-replay.md).
BASE is `714242d521d9ff8359f78b33c6cc0f13e9240c81`, with the same
conformance executable as its implementation ancestor 2aac377d.
The selection is the Linux builtin, syscalls, stdlib and framing
publication (93 functions and 93 selected bindings).

## Remaining queries before implementation

| Framing query group | Still solved in BASE | Newly checked | Remaining |
| --- | ---: | ---: | ---: |
| Integer with lookup declarations | 13 | 12 | 1 |
| Other integer | 7 | 4 | 3 |
| Sequence concatenation | 2 | 2 | 0 |
| Bit vector | 2 | 0 | 2 |

The three unhandled integer wires 25, 31 and 64 define functions with
parameters. Wire 47, recognize_record(), has 32 assertions. The goal
and first-bound variants each split into 22 branches with an unresolved
first branch. Including the complete premise list exceeded the bounded
expansion. Wires 14 and 17 use bit vectors. These six queries still use
ordinary solver checks.

The ten stdlib import wires were inventoried separately from the framing
workspace. They comprise the following groups. The machine observations
include exact wire hashes and declaration counts.

* 0, 5 and 6 use before/source or after functions over symbolic indices.
* 1, 4 and 8 introduce abstract sorts and functions.
* 2, 7 and 9 use arrays. Wire 7 has 187 definitions in 23,835 bytes.
  Wire 9 contains eleven universal quantifiers.
* 3 uses sequence lengths, indexed search and capacity conditions.

None was admitted by the new checker. Even independently provable array
identities would require the correct import and provider evidence scope.
The workspace history gate still requires a full verification candidate.
There is no change to the typed Alethe producer or checker. The earlier
parser and holey-proof refusals stand.

## Proof contract

The existing Boolean and residual valuation formats retain their own
parsers. The new format `llmlang-sequence-fragments/v1` uses the same
64-byte exact wire and language key. The reader validates the current
history context, obligation, caller, rule and premises before reuse.
A current certificate checker can admit a proof from a different solver.
Uncertified solver results still need private evidence with the exact
toolchain. A bare VERIFIED row cannot authorize a hit.

For integer formulas the checker reads a bounded, typed extension of
the sequence grammar. It supports up to eight nonrecursive nullary
aliases, one-binding nonshadowing let expressions for the emitted next
variable, unsigned literals through U64, ternary sums and differences,
and short comparison chains. Named integer lookups remain opaque.
The claim selector 0, 1 or 2 denotes the final assertion, that assertion
with the first bound, or all assertions. Each is a necessary condition
for a model of the current wire. The checker expands signed Boolean
cases and splits integer disequality into its two strict orders. A
contradictory sign pair or a false literal closes its branch directly.

In every remaining case, inequalities use mathematical integer semantics.
A strict upper bound becomes a non-strict upper bound smaller by one.
Constant multiples distribute over linear expressions. For a positive
constant divisor d, a fresh integer q satisfies
`0 <= numerator - d*q <= d-1`. This gives the quotient and remainder
even for negative numerators. Unknown terms remain independent integer
variables, a conservative relaxation. Each inequality can be divided
by the gcd of its coefficients with the right hand side rounded down.

The producer searches for eliminating pairs. The certificate carries
a step count per branch, two earlier row indices and a little-endian
u16 pivot per step, then the index of a contradiction. The checker
requires opposite pivot signs, forms a positive linear combination
cancelling that pivot, normalizes the result and verifies an empty
left hand side with a negative upper bound. It reconstructs the branch
rows but never searches for a pivot, runs Z3 or trusts a submitted
inequality. Missing branches, forward references and trailing bytes fail.
When all cases close by Boolean simplification the selector alone suffices
after independent reconstruction.

Selector 3 requires exactly two declarations of Seq Int and a single
assertion of distinctness. The submitted common word must equal both
operands flattened in order using only concatenation, singleton byte
literals and typed empty sequences. Variable and singleton tags are
disjoint. Neither indexing nor extensional sequence axioms are needed.

The checker bounds integer input to 16,384 bytes, syntax depth to 64,
terms to 8,192, each row to 32 variables and each branch to 128 input
rows and 255 total rows. Branch and affine expansion consume a 65,536
work budget. Replay permits at most 256 surviving branches and 4,096
steps. Coefficients and constants use checked i128 operations. Sequence
input is limited to 4,096 bytes. Overflow and exhausted bounds cause
a miss. The existing local writer preference below 10,000 bytes remains
separate from import validity. No new storage outside verification_runs
or new trust for producer state is used.

## Public producer

With the two binaries built from the same release settings as the
prior run, a fresh SQLite producer imported the previous four roots,
opened framing and committed it with no edit. It started 24 direct
checks, replayed 28 package certificates and generated 19 witnesses.
Of those, 18 covered distinct additional queries. The last was another
residual valuation for the shared sourced_text_json / trap_action_json
wire, already represented in the prior package.

The active publication uses the complete MCP output. All 1,130 previous
history rows survive among 1,398 rows. The 48 certificate rows cover
46 unique wires. Only the verification_runs dump and its matching index
changed among the published binary files. Their combined growth of
86,741 bytes includes other normal commit history. The archive digest is
`df8a07ec09a4cd74b7b9556e98902d9c082309125e681dc68422f91b332be1a8`.

The 18 new fragment payloads total 3,352 bytes. Independent decoding of
the stored frames yielded 171 arithmetic branches with 437 cuts. Three
wires closed by Boolean simplification alone, giving 65-byte proofs.
The two sequence proofs are 67 and 155 bytes. The largest proof,
ordered_index_entries(), is 683 bytes with 55 branches and 127 cuts.
The observations give the selector, byte count, payload hash and
branch / step counts or common-word length per new query.

## Reproduction

Follow the [previous public replay procedure](implementation-073-075-sequence-replay.md#reproduce)
using this checkout's driver and corruption helper. Substitute BASE
`714242d521d9ff8359f78b33c6cc0f13e9240c81` in the git archive command
and build BASE and NEW as distinct absolute executable paths. Keep the
same producer output for all arms. Alternatively use the active
publication directly for the consumer steps. The comparison cross-checks
all six arms, including precisely which queries returned to proof search
after corruption. The query references in the JSON are inventory
indices. The producer and consumer server SHA-256 values are in each
request record.

## Same-publication replay

Each server read the exact same newly published package in a fresh
store, with no producer-private files. Counts apply separately to File
and SQLite. The journal measures direct Z3 starts. History counts come
from verification and commit responses. A rechecked package proof and
its saved check describe one event.

| Phase per store | Direct Z3 starts | History hits / lookups | Package checks saved | Local checks saved | Certificate rechecks |
| --- | ---: | ---: | ---: | ---: | ---: |
| All four imports, both readers | 10 | — | — | — | — |
| BASE first verify | 24 | 28/54 | 28 | 0 | 28 |
| NEW first verify | 6 | 46/54 | 46 | 0 | 46 |
| BASE warm, commit, restart each | 0 | 52/54 | 28 | 24 | 28 |
| NEW warm, commit, restart each | 0 | 52/54 | 46 | 6 | 46 |
| NEW damaged publication, first verify | 9 | 43/54 | 43 | 0 | 43 |

This saves **18 of 24** direct starts on first framing verify, or
**18 of 34** including import. The unchanged stdlib import accounts
for all ten import starts. Neither server needed new solves in the
repeated phases. There is no timing or CI-wide extrapolation.

The corruption control exchanges two complete cut proofs and changes
a third derivation after the exact key prefix. The public SPG writer
rebuilds the dump and index. All other files match. Both consumers
accepted the well-formed package, rejected precisely those three
proofs and started the solver on queries 23, 41 and 53 in addition to
the ordinary six. Neither a matching status nor an intact run ID was
sufficient for reuse.

## Controls and limits

The measured implementation is
`5a21d58f31bf99dad140ebe46f4ea8336b3b0dd1`.
Two additional fresh runs used `verification_maintained_cache.py` with
`--wave6 --reapply bootstrap_spg_framing` and each store. Reapplying
the unchanged native pins advanced the revision. Both stores returned
the same identities, projections and cache counters, including 136
dependency checks on each verify. First verify started six direct
checks. Warm verify, commit and restart each started zero. The workspace
still reports `PARTIALLY_VERIFIED`. The certificate counts describe
individual queries only.

Five public targets passed against NEW under
`draft/build/server/tests/` (`verification_record_checks_target.py`,
`verification_certificate_target.py`, `package_certificates_target.py`,
`verification_reuse_target.py` and `verification_generation_target.py`).
These cover missing and corrupt private evidence, mismatched premises,
checker, query and toolchain, as well as changed solver settings and
image. The selected-provider repin control refused three stale paths
per store. The unified coverage check passed.

As a separate differential diagnostic, a temporary standalone build of
the checker core replayed generated witnesses for 2,000 small bounded
integer formulas (Python random seed 714242). Z3 4.13.3 classified 936
as satisfiable. The checker accepted none of those, proved 1,059 of
the 1,064 unsatisfiable cases and declined five. This diagnostic is
outside the package benchmark. Neither its generator nor Z3 is used
by certificate replay. No final matrix or libm retry was run.

All 38 focused Rust library tests passed, including five new fragment
tests. A valid 10,105-byte derivation beyond the key replayed and its
single-byte mutation failed. The local writer's strict size preference
remains separate. Reproduce with the pinned Rust environment from the
previous report.

```sh
cargo test -j2 --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib -- changes::tests::unified_import \
  sequence_certificates:: boolean_certificates:: proof_certificates:: \
  verification_runs:: cache_stats:: proof_receipts:: sequence_proof:: \
  proof_platform:: transaction_tests:: --include-ignored
```
