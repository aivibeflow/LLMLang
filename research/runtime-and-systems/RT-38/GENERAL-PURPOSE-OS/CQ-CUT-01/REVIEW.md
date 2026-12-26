# RT-38 OS-03 · Review of completion delivery after peer exit

**Decision, 2026-12-26.** Mark `os-async-ipc/c1` met for the registered
cooperative Linux experiment. The study remains partial. This review
records the decision after independent replay of the published
[results](REPORT.md). The original report and data remain unchanged.

> Replay reordered replies, coalesced notifications, wraparound, queue saturation, cancellation and peer death against a separate operation model. Check terminal outcomes, authority transfer and buffer lifetime.

## Registration and fresh evidence

The collector verified the shared PR #1098 head at
`e986e0fe942b59acb555893887de955902fc86b4` before executing the
[protocol](protocol.md) with its [fixed cases](cases.json), [host](host.py)
and [independent checker](audit.py). The test was open at registration.
The [first](raw/first.jsonl) and [clean](raw/clean.jsonl) traces came
from distinct clean worktrees at that SHA. They were published at
`e656b258da8a674bdc35f8a31b64be4bdc750c58`. Both headers pin system
CPython 3.13.5 and Linux 6.18.64 x86-64. The review adds no live trials.

## Evidence against the rule

The following line numbers apply to both JSONL files. Each execution
admitted 740 requests across six private batches. The reference checker
constructs slot images from physical index 126, computes the descending
published prefix and assigns peer death only to its complement. It checks
each full ledger against that construction without importing host code.

| Requirement | Agreement in each execution |
| --- | --- |
| Reordering and wraparound | Replies descended from the highest admitted ID. Four batches crossed the byte cursor boundary from 254. All six ended with equal head and tail and cleared slots. |
| Coalesced notifications | Lines 4–6 show one signal for 100 records. Lines 10–12 show three eventfd writes accumulated into one read of 3, followed by EAGAIN. The ring yielded all 128 records. |
| Saturation | Five full batches refused extra reservations at admission, after acknowledgment and at the cut, for 15 full refusals. Six duplicate IDs were refused. Lines 10 and 34 show all physical slots occupied. |
| Cancellation | Credits stayed reserved after all six early acknowledgments. Five published cancellations stood. The unpublished request in lines 14–19 ended peer-dead. Four late cancellations preserved success. |
| Peer death and terminal uniqueness | Lines 14–37 cover exits after 0, 1, 65 and 128 publications. The matching PID exited 23, the socket reached EOF and the bell stayed empty. Each admitted ID received one terminal outcome, totaling 417 successes, 5 cancellations and 318 peer-dead outcomes. Stale and duplicate settlement attempts were ignored. |
| Transfer and buffer lifetime | All 740 SCM_RIGHTS readers matched device, inode, size and marker. Read-only mode and EBADF on write were observed. The worker closed 422 readers before publication. The other 318 were still live at the cuts. Settlement followed the corresponding exit for these loans. Every owner rewrote and read back the next marker at settlement, and each batch restored its original descriptor inventory. |

At the mixed cut, both [first](raw/first.jsonl#L30) and
[clean](raw/clean.jsonl#L30) retained replies for IDs 128 through 64,
including one cancellation. Only IDs 1 through 63 ended peer-dead.
The six paired scenarios agreed in both executions. Counts describe the
fixed schedules and do not estimate failure frequency.

## Independent replay and cost

The independent reviewer confirmed the cut counts, all 20 rejected
mutations and a byte-for-byte match with the [recorded audit](raw/audit.json).
These checks cover missing, repeated and reordered records, stale or
substituted evidence, altered verdicts, early release, overbooking, wrong
signals, exit evidence, double settlement and cleanup. The archive check
from this directory also matched at the result commit. The pipeline exited
zero with no cmp output.

```bash
set -eo pipefail
/usr/bin/python3 -B audit.py e986e0fe942b59acb555893887de955902fc86b4 raw/first.jsonl raw/clean.jsonl | cmp - raw/audit.json
sha256sum raw/audit.json
```

```text
bebb3b34840e2222e3bca3230c07b1b3ce1f78f12185a2bb95c5b9fcc8de7944  raw/audit.json
```

The [first](raw/first-invocation.json), [clean](raw/clean-invocation.json)
and [audit](raw/audit-invocation.json) commands took 0.455403848,
0.260486124 and 0.445004758 seconds. All exited zero with empty stderr.
Total registered command time was 1.160894730 seconds, with no retries,
exclusions or missing batches. Later archive review is outside that total.

## Scope and next work

The result relies on cooperative Linux processes, controlled publication
gates and trusted capture. A lost committed reply, premature reuse,
missed readiness or duplicate terminal would falsify the conclusion.
Counter accumulation occurred before polling. The earlier
[CQ-WAKE-01](../CQ-WAKE-01/REPORT.md) sleep and rearming checks are
complementary evidence only and contribute no trials to this verdict.
The experiment establishes no arbitrary interleaving guarantee, scheduler
wake count, seL4 notification semantics, physical frame or DMA safety,
LLMLang execution or kernel proof. Leave c2 open for a comparison of
synchronous, readiness and completion transports on named hardware with
matched work, depth and copy strategy, including costs and failures.

```research-verdict
{
  "study": "os-async-ipc",
  "criterion": "c1",
  "protocol": {"commit": "e986e0fe942b59acb555893887de955902fc86b4", "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01/protocol.md"},
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01/raw/first.jsonl",
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01/raw/clean.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/CQ-CUT-01/audit.py",
  "controls": "All 20 first-trace mutations were rejected, including stale acceptance, changed verdict, missing EOF, premature refund, overbooking and duplicate settlement.",
  "paired_analysis": "All six matched schedules agreed between clean worktrees on terminal order and counts, slot contents, notification accumulation, authority and buffer settlement.",
  "cost": "Two live executions and the registered audit took 1.160894730 seconds in total. All exited zero with no exclusions or retries.",
  "outcome": "Each run settled 740 admissions exactly once. Reordering, coalescing, wraparound, saturation, cancellation and peer death matched the independent operation ledger, including 65 preserved replies and 63 peer-dead outcomes at the mixed cut.",
  "limitations": "Cooperative private Linux objects and controlled schedules only. No seL4 notification, kernel proof, physical reclamation or transport performance conclusion."
}
```
