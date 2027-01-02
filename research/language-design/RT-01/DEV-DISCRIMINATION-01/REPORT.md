# RT-01 public starter cards and composed payment controls

[Study sealed-assignment-calibration](../../../research-management/registry/stage-7.json)
c2 and c3 remain open. [Registered protocol](PROTOCOL.md) published on
research/registry-completion-wave-2 in PR #1102 at
`a8dbf79472fe09e92cb49517869e493be9cfef0a`, tree
`c4abdfc47e545625aaaebdf76a6b450ca4d2a2a5`. Before measuring, the
coordinator confirmed publication and the runner checked ancestry against
the integration clone's remote-tracking branch, exact tree, clean checkout
and equality to the prepared protocol directory. The parent assignment
design remains pinned to `7816eac18c32aa153386b355a00122c21fb4e4fd`.

The public exporter delivered all 69 cards. **No independent starter
decisions are available.** The separate executable comparison found that
observing only the converted total misses two kinds of defects in this
sample. No private cases were opened, generated or evaluated.

## What the payment controls distinguish

The [raw rows](evidence/payments.jsonl) record the input, path and five
ordered observables. Read the table as the number of vectors on which
each altered path differs from the reference in that field. Each column
has ten opportunities per path. Differences within a row can overlap.

| Alteration | Discounts | Source paid | Target total | Target lines | Credit sequences | Any field | Surviving vector IDs |
|---|---:|---:|---:|---:|---:|---:|---|
| Reverse discount ties | 2 | 2 | 0 | 1 | 1 | 2 | 3–10 |
| Convert each line separately | 0 | 0 | 4 | 4 | 4 | 4 | 4–8, 10 |
| Restart refund accumulator | 0 | 0 | 0 | 0 | 7 | 7 | 4, 5, 8 |

In vector 1 the two lines each cost 51 before a one-unit discount.
The designated priority gives payments 50 and 51. Reversing it yields
51 and 50. At rate 1/2 both become the same target pair after total
rounding. Even comparing every refund would miss this allocation defect.

~~~mermaid
flowchart LR
    A["Original priority • paid 50,51"] --> T["Target 25,25"]
    B["Reversed priority • paid 51,50"] --> T
    T --> C["Each line credits 8,8,9"]
    A --> D["Separate conversion • target 25,26"]
    T --> E["Restarted accumulator • each line credits 8,8,8"]
~~~

The paths converge after conversion in this example. Keeping source line
payments exposes the earlier error. The other two alterations change the
converted total or the cumulative refund. All three have at least one
distinguishing vector. No single assertion about a surviving vector
establishes equivalence outside that vector.

[Independent arithmetic](independent.py) reconstructed all 40 rows
(10 references, 30 altered paths) including the exact ordered inputs.
It shares the vector list and Python runtime with the producer.
[Detection IDs](evidence/differences.json) and the later
[field comparison](evidence/summary.json) agree. This finite test uses
public T17, T18 and T16 Python helpers with admitted helper discounts.
It does not establish checkout reachability, native code correctness,
durable command behavior, participant difficulty or a population rate.

## What the starter review still needs

The 73 release digests and all 69 source digests match the
[public preflight](../PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json).
The [card archive](evidence/cards.json.gz) is a gzip JSON object mapping
task ID to exact UTF-8 text. The 69 distinct cards total 247862 bytes.
[Subject pins](evidence/subjects.json) omit the answer field. T30 contributes
five release digests but only its first release goes to reviewers.
The CLI and API use the same exporter. Their agreement checks transport
only. The scheduled [review preflight](evidence/preflight.txt) performed
no semantic scoring.

| Public starter source | Tasks | Evidence the coordinator can supply after the decision |
|---|---:|---|
| Linked artifact | 14 | T56–69 share [seven frozen projects](../../../../agent-test-tasks/examples/projects). Each project digest matched the old role fixture. Supply only the assigned role's files. |
| Linked assignment | 27 | Named public parent briefs. A link alone leaves the executable baseline missing. |
| Described fixture | 23 | Starting-point text. An actual matching fixture still needs identification and independent inspection. |
| Explicit empty start | 5 | T01 and T46–49. Demonstrate construction of the required entry point before counting readiness. |

These classes describe the starting-point lines. They are not a survey
of every implementation in the repository. The [summary](evidence/summary.json)
lists task membership, each card hash and both scheduled slots.
No independent technical reviewers or isolated review channels with
documented custody were furnished. The organizer has seen both keys and
probes and cannot serve as a blind reviewer. Both reviewer ledgers are
absent, so 0 of 138 slots were received, 138 are missing and agreement
and readiness rates are undefined. No reviewer time or model cost was
observed. Neither an unavailable vote nor agreement was imputed.

Follow the [key-free dispatch plan](DISPATCH.txt). Supply one isolated
card at a time, in opposite orders, then inspect only authorized public
starter dependencies after freezing choices. Keep the whole archive,
probes, source repository, hashes of the organizer key and payment results
outside reviewer contexts. Before review confirm that prior exposure to
these public materials has not compromised blinding. Publish review
commitments before running the registered two-ledger command.

The [690 work orders](evidence/requests.json.gz) specify changes and
conditions only. This run commissioned, preflighted and scored zero
private variants. The next private step needs separate authorized custody,
the exclusion inventory and independent executable positive and rejection
checks for each changed assignment. The public cards do not estimate
first-submission defect bands. No criterion verdict or ADR change.

## Reproduction and limits

One registered invocation each of route, review preflight, payments and
independent comparison, all exit 0 with a 180-second limit each, no
retries. The [execution record](evidence/execution.log.gz) preserves
the host, tool versions, exact commands and runner UTC times.
[SHA-256 manifest](evidence/SHA256SUMS) names the original run paths.
The organizer key is retained separately from dispatch, with only its
digest in that manifest. The [protocol](PROTOCOL.md#execution-and-reviewer-separation)
gives the commands for a future authorized replication at the pinned
revision. Use a fresh output location and label any replication separately.

To check the archived observations from the result checkout, without
launching a new experiment, run the following with CPython 3.12.16.
The [post-run script](summarize.py) checks the stored hashes, source and
release identities, ordered design cells and field differences. It
constructs the unfilled schedule and does not adjudicate any answer.

~~~bash
set -euo pipefail
s=research/language-design/RT-01/DEV-DISCRIMINATION-01
python3 -B "$s/summarize.py" | cmp - "$s/evidence/summary.json"
~~~

The table and diagram use the archived field counts and vector 1.
Hosted Mermaid rendering was not tested.
