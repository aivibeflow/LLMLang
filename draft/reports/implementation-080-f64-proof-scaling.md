# Cold F64 forwarding proofs

This experiment starts from `5809c080709f52c858e323e19da16c85ec9defe5`
and measures the change in `45d7456d0efd2efd01c5012977fd81e288efba00`.
It leaves [the portable selection](implementation-080-portable-float-calls.md),
including the maintained F80 replacements, unchanged. The combined square
root and rounding closure still returns UNKNOWN. A completed isolated
ties-to-even comparison takes 154 direct Z3 starts instead of 210.

## Proof boundary

Each cold workspace reauthors the maintained closure with the existing
hash assertions and adds one ordinary named forwarding caller per selected
operation. There are no repeated top-level check identities. In the
combined group there are 17 bodies (12 providers and five wrappers), 18
call refinements, ten public refinements and three callee preconditions.
The repeated work occurs *inside* body postconditions.

The ties provider `abd7cce15e` and expanded wrapper `58a3b5e06e` use
the same three direct summaries. With those same premises they issue
56 identical postcondition queries. The two jobs retain separate call
resolution, checks and evidence. In particular a successful provider
verification alone cannot establish the wrapper.

For F64 body postconditions without primitive assumptions, retain the
transitive declarations referenced by **all** assertions and model
observations. A discarded definition is a pure abbreviation. Any model
of the smaller query extends to the original by choosing arbitrary
unobserved free inputs and evaluating the unused acyclic definitions.
Restriction gives the converse, including the same observed bit patterns.
No guard or case is dropped. Fixed-bit specialization is unchanged.

Within one floating verification with a known solver fingerprint, remember
only direct UNSAT answers. Match the full rendered text, observation names,
provided contract, direct implementation and contract summaries, bound
implementation and provided/required premises, density and tactic mode.
Any changed assumption in the query or changed summary breaks equality.
The set stops growing at 4096 entries or 32 MiB of key strings. There is
no new persistent evidence. Existing receipt admission, solver replacement
fingerprint checks, summary eligibility and deadlines stay in force.

## Results

Each entry below gives verified checks over total checks, verify wall
seconds, direct Z3 starts and identical-query hits. All incomplete runs
returned UNKNOWN. Every run used a fresh store with zero prior verdict
or package history hits and no certificate replay. The
[measurements](implementation-080-f64-proof-scaling.json) also give
server CPU seconds excluding Z3, solver elapsed seconds, binary SHA-256,
ordered check and pin identity digest, verified row digest and prior
verdict counts. Body entries use implementation prefixes and list starts,
solver seconds, hits and status for bodies with hits or at least a second
of solver work. Journal counts agree with the direct-start counter.

| Group | Pair | Store | Baseline | Candidate |
| --- | --- | --- | --- | --- |
| round_ties64 | controlbase / controlopt | file | 6/16 · 30.30 · 70 · 0 | 16/16 · 22.14 · 154 · 56 |
| round_ties64 | controlbase / controlopt | sqlite | 7/16 · 30.18 · 88 · 0 | 16/16 · 20.78 · 154 · 56 |
| round_ties64 | serialfloat / serialopt | file | 16/16 · 27.96 · 210 · 0 | 16/16 · 12.02 · 154 · 56 |
| round_ties64 | serialfloat / serialopt | sqlite | 7/16 · 30.52 · 87 · 0 | 16/16 · 16.32 · 154 · 56 |
| round_basic64 | controlbase / controlopt | file | 13/21 · 30.11 · 45 · 0 | 10/21 · 30.45 · 42 · 1 |
| round_basic64 | controlbase / controlopt | sqlite | 21/21 · 22.13 · 60 · 0 | 19/21 · 26.46 · 61 · 2 |
| round_basic64 | serialfloat / serialopt | file | 12/21 · 30.14 · 43 · 0 | 10/21 · 30.15 · 42 · 1 |
| round_basic64 | serialfloat / serialopt | sqlite | 11/21 · 30.17 · 43 · 0 | 10/21 · 30.43 · 42 · 1 |
| round64 | base1 / candidate1 | file | 18/32 · 30.13 · 114 · 0 | 32/32 · 21.19 · 195 · 59 |
| round64 | base1 / candidate1 | sqlite | 18/32 · 30.14 · 112 · 0 | 15/32 · 30.28 · 59 · 2 |
| round64 | base2 / candidate2 | file | 18/32 · 30.13 · 137 · 0 | 32/32 · 27.88 · 199 · 58 |
| round64 | base2 / candidate2 | sqlite | 16/32 · 30.29 · 53 · 0 | 13/32 · 30.46 · 50 · 1 |
| combined | base1 / candidate1 | file | 25/48 · 241.41 · 786 · 0 | 25/48 · 241.29 · 675 · 1 |
| combined | base1 / candidate1 | sqlite | 24/48 · 241.42 · 539 · 0 | 44/48 · 232.67 · 580 · 97 |
| combined | base2 / candidate2 | file | 25/48 · 241.30 · 716 · 0 | 45/48 · 214.67 · 567 · 87 |
| combined | base2 / candidate2 | sqlite | 24/48 · 242.19 · 479 · 0 | 44/48 · 200.95 · 539 · 59 |

The serial File ties comparison verifies the same 16 rows with the same
verified evidence digest in both builds. Its provider still discharges
the guarded postconditions. The wrapper retains two solver starts.
The saving of 56/210 (26.7%) is measurable without counting unfinished
queries. Both stores completed both candidate ties runs. In the combined
rounding group File completed twice and SQLite remained deadline sensitive.
Basic rounding regressed in the parallel controls, including SQLite
going from complete to two UNKNOWN. Solver starts on incomplete runs
are work performed before failure. They do not estimate work saved.

### Why the combined group remains open

The family starts at 30 s and dense cases extend it up to 240 s. In
the first File baseline the square-root provider `f90f7f390f` consumed
425 solver checks and 158.530 s. Its forwarding caller `50ad1952bb`
consumed a further 157 and 49.792 s before the deadline. In the first
File candidate the provider took 425 and 174.030 s and the caller
reached only 41 and 15.538 s. The provider consumed four direct
summaries while the caller consumed a public bound premise. These
are different proofs. The ties wrapper ordered after them did not get
a full budget. In the first SQLite candidate an earlier helper timed
out and inline expansion yielded 39 matches in the square-root caller.
Both square-root bodies still returned UNKNOWN. Neither ordering nor
fallback permits transferring proof between different sets of premises.
In the repeat, File still timed out on helper `1afb1fac57` and both
square-root bodies. SQLite timed out on floor provider `2f4ab809a0`,
its wrapper `499a3cfdc6` and both square-root bodies. Higher completion
counts under fallback do not demonstrate faster square-root proofs.

A separate diagnostic took the floor and ceiling summary queries
(RTZ with RTN or RTP) from a cold File basic run. Replacing the 64-bit
input by a fixed sign concatenated with 63 free bits preserved the
domain across the two cases. With the bit-vector tactic the positive
ceiling case alone returned UNKNOWN at 5.118 s. Splitting the top two
bits instead gave four UNSAT cases for each in one probe (3.857 and
3.769 s total respectively). This was an offline diagnostic with no
matched end-to-end gain established. No partition or budget change
ships. The isolated groups exercise separate requests and do not
establish combined verification.

## Reproduction and controls

Use the pinned environment in the [earlier report](implementation-080-portable-float-calls.md)
and Z3 4.13.3. The baseline executable was built at
`84f0dc516cfa153150775b24c83878961ac2e865`. Through `5809c0807` the
Rust differences were formatting and tests. The candidate was built
with the production changes in `45d7456d0` before adding its test-only
module changes. Use the same release settings on each checkout and run
the candidate driver for both images from the repository root.

```sh
CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=256 \
CARGO_PROFILE_RELEASE_INCREMENTAL=true cargo build -j2 --locked --release \
  --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
export PYTHONPATH="$PWD/draft/build/server/tests:$PWD/tools/bootstrap:$PWD/tools"
taskset -c "$core" python -Bu tools/bootstrap/profile_portable_f64.py \
  "$binary" "$root/$label-$store-$group" "$store" "$group"
python -B tools/bootstrap/summarize_portable_f64.py "$root" results.json
cargo test -j2 --manifest-path draft/build/server/Cargo.toml --locked \
  --features unified-conformance --lib -- floating_terms::tests:: floating_native::tests:: --include-ignored
```

Use new directories. UNKNOWN writes the measurements then fails the
assertion. Run the summarizer after all intended pairs have finished.
For base1/2 and candidate1/2 run File on CPU 0 and SQLite on CPU 1 in
parallel, each doing round64 then combined. For controlbase/controlopt
use CPUs 2 and 3 with round_basic64 then round_ties64. For serialfloat
and serialopt alternate baseline and candidate on one CPU per group
(File pair then SQLite pair, CPU 4 for ties and 2 for basic). CPU
affinity did not isolate host load. Other cores saw overlapping builds,
diagnostics or other groups. The serial comparison serializes the two
images and stores for that group only. Timings are observations.

Eight focused Rust tests passed, including full and reduced SAT/UNSAT
queries with model roots and a spare input. The models arm passed on
both images and stores. Each checked five correct sign inversions and
five incorrect identities with exact counterexamples for both zeros,
the least positive subnormal, positive infinity and a quiet NaN with
payload one. Every bad workspace refused commit. Unified coverage
passed (694 rows). These were targeted cold verifications. No full
publication replay, native changes or new proof authority were involved.
