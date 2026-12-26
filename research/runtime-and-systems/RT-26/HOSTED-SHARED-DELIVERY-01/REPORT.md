# RT-26 — Cancellation retained shared read credit through host delivery

The [host executor](../../../../draft/build/read-executor/README.md) kept
three of five bytes reserved after acknowledging cancellation in all
eight cancelled cases. A completed read alone did not debit the account.
The owner could take the two bytes once or drop the result.

This meets [runtime-budget-settlement c2](../../../research-management/registry/stage-5.json)
for the public hosted Rust executor. The [earlier route census](../EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md)
found no such path in the ordinary dynamic scope. Here the release
library supplies the blocking pool, admits before publishing a movable
child and binds the receipt to the original read. The scheduler moved
the child between distinct workers and offloaded the read to a third
thread in all 12 cases.

## What separated physical consumption from settlement

In every process the parent kept the first pipe empty while the sibling
pipe contained BCD. The sibling requested three bytes against two
available. Admission failed before the cancellation step, at the release
barrier and after completion. The parent supplied OK only after the
second refusal. Its pipe samples showed BCD still queued until fresh
admission. In all six observed processes the linked counters saw one
read per pipe, returning two and three bytes respectively.

| Arm | Cases | A charged | Available after A | Final spent | Final delivered operations |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cancel and claim | 4 | 2 | 3 | 5 | 2 |
| Normal claim | 4 | 2 | 3 | 5 | 2 |
| Cancel and discard | 4 | 0 | 5 | 3 | 1 |

Amounts are logical bytes per case. Cancellation acknowledged once
and refused a duplicate in both cancellation arms. A stale receipt
with matching numeric labels could not spend the hold. Claiming OK
released the unused byte. Replaying the claim spent nothing. Discard
returned the full reservation despite the same two bytes leaving the
pipe. Fresh B rejected A's receipt, delivered BCD once and refused
replay. Thus dropping a result changed charges by two bytes while
cancelling with delivery changed them by zero.

## Collection and independent check

After publication of [the protocol](protocol.md) at
`4226e85ad1f7b96635de3615986389b533b169b4`, tree
`bafcac0de5e35e0022b4528f85508d5c8141d8f4`, a clean detached
checkout ran the [frozen order](plan.json) once. The [raw record](raw.json)
contains 164 barriers, tool and artifact hashes, command transcripts
and all 12 client exits. The [independent checker](audit.py)
reconstructed the ledger and checked the event order, pipe depths,
thread placements, call counters and pinned inputs. The [audit](audit.json)
rejected 16 of 16 altered records. Each arm matched across modes
and rounds. These are repeated controls on one deterministic workload.
There is no independent population for an uncertainty estimate.

| Round | Client | Arm | Barriers | Process interval (ms) |
| ---: | --- | --- | ---: | ---: |
| 1 | plain | cancel | 14 | 48.860 |
| 1 | observed | cancel | 14 | 9.819 |
| 1 | plain | normal | 14 | 27.368 |
| 1 | observed | normal | 14 | 17.082 |
| 1 | plain | discard | 13 | 76.168 |
| 1 | observed | discard | 13 | 8.570 |
| 2 | observed | discard | 13 | 21.335 |
| 2 | plain | discard | 13 | 26.786 |
| 2 | observed | normal | 14 | 9.358 |
| 2 | plain | normal | 14 | 31.452 |
| 2 | observed | cancel | 14 | 28.887 |
| 2 | plain | cancel | 14 | 46.611 |

Setup took 19.742 s and client intervals summed to 0.352 s.
The [runner](run-receipt.json) used 20.563 of 900 s and the
[audit](audit-receipt.json) used 0.528 of 120 s, totaling 21.090 s
before rounding components. No failures, retries or exclusions.
For archive verification from a checkout containing the pinned commit run

~~~sh
d=research/runtime-and-systems/RT-26/HOSTED-SHARED-DELIVERY-01
timeout 120 python3 -B "$d/audit.py" 4226e85ad1f7b96635de3615986389b533b169b4 "$d/raw.json"
~~~

The host retains delivery authority after child cancellation. This
does not interrupt a kernel read or establish device traffic limits.
Unchanged SPG stdlib reads and arbitrary providers are outside this
profile. Criterion c3 remains open. It requires interval attribution,
live provider authority and separate measures with overshoot bounds.

```research-verdict
{
  "study": "runtime-budget-settlement",
  "criterion": "c2",
  "protocol": {
    "commit": "4226e85ad1f7b96635de3615986389b533b169b4",
    "path": "research/runtime-and-systems/RT-26/HOSTED-SHARED-DELIVERY-01/protocol.md"
  },
  "observations": [
    "research/runtime-and-systems/RT-26/HOSTED-SHARED-DELIVERY-01/raw.json"
  ],
  "independent_check": "research/runtime-and-systems/RT-26/HOSTED-SHARED-DELIVERY-01/audit.py",
  "controls": "Three sibling refusals per case. Stale, peer and duplicate claims refused. Six observed clients matched six plain clients. The checker rejected all 16 mutations.",
  "paired_analysis": "Both rounds agreed across observer modes. The four cancel and claim runs matched the four normal runs on charges. Four discard runs saved two logical bytes each despite the same pipe consumption.",
  "cost": "One offline release build and twelve clients. Runner 20.563 s and independent audit 0.528 s. No failures or retries.",
  "outcome": "All eight cancelled children retained three of five bytes through acknowledgment. Claiming OK spent two once and freed the third. Discard released all three. A fresh three-byte sibling succeeded in every case.",
  "limitations": "One Linux x86-64 host executor with mediated pipe reads. No claim about SPG stdlib reads, other providers, physical quotas, or worker interval accounting."
}
```
