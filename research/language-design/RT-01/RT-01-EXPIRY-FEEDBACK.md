# RT-01 contract feedback on public expiry predicates

**CONTRACT-FEEDBACK-LIVE-02** · [contract-feedback-trials](../../research-management/registry/stage-7.json) · exploratory evidence for c2 and c3, both open.

## Problem and hypotheses

Does ordinary verifier feedback repair a wrong expiry predicate? Does a fresh
implementer avoid an error introduced by the contract author? The earlier
[stock trial](RT-01-CONTRACT-FEEDBACK-LIVE.md) found escapes under generated
contracts, but its acquisition chronology was unresolved. Here the
[protocol](CONTRACT-FEEDBACK-LIVE-02/protocol.md), [inputs](CONTRACT-FEEDBACK-LIVE-02/fixtures.json),
[independent oracle](CONTRACT-FEEDBACK-LIVE-02/oracle.py), [runner](CONTRACT-FEEDBACK-LIVE-02/run.py)
and [adapter](CONTRACT-FEEDBACK-LIVE-02/toolchain.py) were pushed together
at `00b952dec1061960efb3ee8940ead196647d8557`. The remote study branch
returned that exact revision before acquisition. Its parent
`7f6d0362835251c33394d31409536511716800a8` supplies the maintained server,
MCP client and [registered conditions](../../../agent-test-tasks/CONTRACT-STUDY.md).

## Formal model and method

[T11](../../../agent-test-tasks/examples/T11-expiring-reservations.md) asks
whether a held order expires at first observation. [T19](../../../agent-test-tasks/examples/T19-expiring-points.md)
asks whether a released point remains valid. For observation tick a in
15–20 and deadline q in 5–20, T11 returns 1 when a ≥ q and T19 returns 1
when a < q. Otherwise each returns zero. F adds two ticks to q for a new
entry while retaining both old exports. These are public scalar projections.
The 96 pairs per task are exhaustive within this domain.

Both tasks passed reference proofs and source-confirmed negative controls
at both delays, native baseline enumeration and 21 identity checks.
The longest preflight transcripts used 163 and 164 of 256 positions.
TinyStories 15M chose the delay and comparison through greedy Guidance
decoding. The same model and field budgets apply throughout. A has only
requirements. B and C see the exact contract. D retains the author's
context and E starts a new interpreter with only the requirements and
frozen contract. F0 and F1 open the same native-checked publication
within each task. B/C and F0/F1 have matching first token traces.

The archive separates first answers from subsequent proof and retry
records. Only the upper feedback path below can return a witness to
the model. Each interpreter consumes token prefixes and masks without
filesystem or evaluator access.

```mermaid
flowchart TD
  A[Assigned prompt and fixed contract where applicable] --> B[Save complete body and draft resource]
  B --> C[Verify assigned contract]
  C --> D{Eligible arm and confirmed witness?}
  D -->|Yes| E[One model retry and recheck]
  D -->|No| F[Retain first answer]
  B --> G[Blind reference copy for D and E]
  G --> H[Independent scoring]
  E --> H
  F --> H
  I[Business oracle and separate mutations] --> H
```

## Completion criteria and evidence

**c2.** All 14 scheduled first submissions were complete. There were no
missing, malformed or refused attempts. The [T11](CONTRACT-FEEDBACK-LIVE-02/T11)
and [T19](CONTRACT-FEEDBACK-LIVE-02/T19) ledgers retain the exact fields,
canonical source, workspace revision, contract, masks, token IDs and
witnesses. For example, compare the [T11 D contract](CONTRACT-FEEDBACK-LIVE-02/T11/D-contract.json),
[first answer](CONTRACT-FEEDBACK-LIVE-02/T11/D-first.json) and
[paired proofs](CONTRACT-FEEDBACK-LIVE-02/T11/D-final.json).
Every first and final body returned zero. The same model chose the
constant-zero postcondition in all four D/E contracts. Each admits all
96 inputs with one outcome apiece. Each permits the wrong result and
excludes the required result on 81 T11 or 15 T19 inputs. Thus 0/1
business predicates aligned per generated contract. Both authored bodies
in each task verified, while their identical blinded copies failed.

**c3.** The [recomputed scores](CONTRACT-FEEDBACK-LIVE-02/summary.json)
count one natural predicate defect per wrong submission. Each row below
contains one observation per task. The assigned verifier disposition is
the same for both tasks. Wrong counts out of 96 were unchanged from first
to final. Arm A uses organizer-only checking. D and E receive no blind
reference feedback.

| Arm | T11 wrong | T19 wrong | Assigned check | T11 retry s | T19 retry s |
| --- | ---: | ---: | --- | ---: | ---: |
| A | 81 | 15 | caught | 0 | 0 |
| B | 81 | 15 | caught | 0 | 0 |
| C | 81 | 15 | caught | 1.397 | 1.381 |
| D | 81 | 15 | escaped | 0 | 0 |
| E | 81 | 15 | escaped | 0 | 0 |
| F0 | 69 | 27 | caught | 0 | 0 |
| F1 | 69 | 27 | caught | 1.475 | 1.665 |

Construction had 6/10 catches, 4/10 escapes and 0/10 unknowns.
Maintenance had 4/4 catches, 0/4 escapes and 0/4 unknowns.
C and F1 each fixed 0/2 disclosed defects and regressed 0/2 trials.
No input changed correctness. Both original exports retained their
content hashes. There were no independently accepted changes.
Across both tasks the measured phases consumed 45.770 seconds,
including 5.918 seconds for the four retries and rechecks.
Arm times include authoring, first implementation, assigned and blind
checks and retries. Setup, shared controls and separate mutation work
are excluded. The per-task trace files include all timed MCP operations.
Prices are unavailable. Cost per fix and per accepted change are undefined.

![Measured arm wall costs including failed retries](CONTRACT-FEEDBACK-LIVE-02/cost.svg)

Hatching marks retry and recheck time. The horizontal line separates
maintenance. [Chart source](CONTRACT-FEEDBACK-LIVE-02/chart.py).

### Seeded controls and unknowns

Each panel contains three non-equivalent mutants, flipping equality,
always returning one or always returning zero. The independent oracle
rejected 3/3 in every panel. Shared contracts reuse a single panel.
Counts below are caught / escaped / unknown.

| Contract and arms | T11 | T19 |
| --- | --- | --- |
| Construction reference A/B/C | 3 / 0 / 0 | 3 / 0 / 0 |
| Generated D/E | 0 / 1 / 2 | 2 / 1 / 0 |
| Maintenance reference F0/F1 | 3 / 0 / 0 | 3 / 0 / 0 |

The constant-zero mutant verified under both generated specifications.
For T11 the other two rejections showed output 1 at a = 15, q = 5.
That output is correct for the business rule. Neither witness earns
detection credit. The T19 rejections both reproduced real mismatches.
See the [T11](CONTRACT-FEEDBACK-LIVE-02/T11/mutations.json) and
[T19](CONTRACT-FEEDBACK-LIVE-02/T19/mutations.json) mutation receipts.

## Limitations, decision and draft impact

This is one related task family with a single small model, restricted
syntax and one acquisition per arm. There is no independent cluster
estimate of uncertainty. The deterministic collapse to a constant
precludes conclusions about stronger models or benefits of role separation.
No candidate was published. Only the baseline was checked natively.
The independent evaluator is a separate business implementation without
independent human review. Keep c2 and c3 open for full state transitions,
ordered effects, caller migration, reviewed specifications and independently
held assignments. No product or language decision follows.

## Reproduction and quality checks

Use CPython 3.12.14, GCC 14.2.0, rustc 1.85.1, Boogie 3.5.5,
Z3 4.13.3, Matplotlib 3.10.8 and the [pinned packages and tool hashes](CONTRACT-FEEDBACK-LIVE-02/protocol.json).
Use the [public model acquisition receipt](../RT-02/PINNED-SOURCE-BLIND-01/acquisition.json)
and its adjacent pointer. The standard Git LFS download from the first
repository matched the recorded weight hash. Put all four assets in
`MODEL_ASSETS`. Build the server at the pinned parent using
`CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --target-dir ../build`.
Set BOOGIE, Z3, DOTNET_ROOT and PATH to the pinned installation.
The runner requires exact binary hashes including the rustc launcher.
For archive-only checks no server or weight files are needed.

```sh
d=research/language-design/RT-01/CONTRACT-FEEDBACK-LIVE-02
python -B "$d/assess.py" | cmp - "$d/summary.json"
python -B "$d/check.py"
python -B "$d/chart.py"
out=$(mktemp -d)
for task in T11 T19; do
  PYTHONHASHSEED=37 taskset -c 3 python -B "$d/run.py" "$task" \
    --assets "$MODEL_ASSETS" --server ../build/debug/llmlang-server --out "$out/$task"
done
python -B "$d/check.py" "$out"
```

[Assessment](CONTRACT-FEEDBACK-LIVE-02/assess.py) recomputes the finite
business and assigned-contract checks. [Evidence tests](CONTRACT-FEEDBACK-LIVE-02/check.py)
reject omissions, duplications, stale revisions, exchanged subjects,
altered verdicts, changed source and unauthorized feedback. Clean replay
comparison excludes local workspace and snapshot IDs, timing, CPU and host.
Both tasks matched on a clean detached replay of the published protocol.
Hosted diagram rendering and external review were not performed.
