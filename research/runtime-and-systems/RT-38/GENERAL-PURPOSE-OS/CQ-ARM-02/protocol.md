# CQ-ARM-02 — Reusing a completion slot after a delayed signal

Preregistration for [OS-03](../README.md#os-03-asynchronous-ipc),
`os-async-ipc` c1 subset. Baseline
`4d5d85ecc3c8de35c78726e4fb5511a8c590ebd8`.
Freeze this file, [cases](cases.json), [replay](replay.py),
[checker](check.py) and [revision binding](pin.py) in one reachable
commit on PR #1098 before execution. No observations are included.

## Question

[CQ-ARM-01](../CQ-ARM-01/REPORT.md) ended after a single drain. A
notification left pending could survive reuse. Even conditional signalling
can sample a newly armed waiter after the old reply was consumed.
Does inspecting the slot after each wait return and rearming on empty
deliver exactly one correct result per generation without early reuse
or indefinite sleep on the fixed histories? Is a second slot check after
rearming necessary in the publication gap?

Compare a sequentially consistent queue to an independent operation
ledger. Both generations use ID 101 and frame 3, bytes 0 through 15.
Only the generation distinguishes the two transactions. Assume a trusted
server and a preauthorized read lease. No authority moves. Each schedule
starts from an empty, unarmed queue with no pending notification.
The client reuses the frame after the first drain. The server may still
owe a signal decision for that first publication.

## Event contract

Each space-separated token in the fixture is atomic. A suffix identifies
the generation. The same one-bit notification serves both generations.

- B reserves the sole slot and grants read access for the new generation.
  Retain the pending bit and terminal history. Reset cancellation.
- A arms the consumer. P ends read access and publishes a generation,
  status and actual byte count. A matching C preceding P selects
  cancellation with zero bytes. Otherwise return success with 16 bytes.
  C after P leaves the published record intact. Ignore an old C.
- S samples the current armed flag even for a delayed decision. When
  disarmed, stay silent. Wake a blocked client directly and disarm it,
  otherwise set the pending bit or merge into an existing bit.
- R checks the slot after arming. A full slot disarms and bypasses W,
  leaving pending untouched. W consumes a pending bit and disarms, or
  blocks until signalled. V inspects after a wait return. A blocked V
  with no remaining signal is a missed wake. An empty slot requires a
  fresh A and R. D checks generation and quiescence, returns the slot
  and lease, and appends the matching terminal.

```mermaid
flowchart LR
    A[Arm] --> R{Slot full?}
    R -->|yes| D[Validate generation and drain]
    R -->|no| W[Wait for bit or direct wake]
    W --> V{Record present?}
    V -->|no| A
    V -->|yes| D
    D -->|Reuse after first drain| B[Begin next generation]
    B --> A
```

## Discriminators and decision

Use all six two-generation rows in file order. Carry tests retention
through admission. Late-direct and late-pending move S7 across W.
Coalesced places both signals before one wait. Rearm-gap publishes
while the client is disarmed after an empty inspection. Quiet provides
a silent S7 control. C7 and C8 test stale, early and late cancellation.

The checker fixes hand-authored predictions for S, R, W and V separately
from the producer. It reconstructs each prefix from admission, C/P
order, drain positions, the latest bit event and wait milestones.
Compare every post-state, including initial B7, the complete ordered
roster, subjects, provenance and verdicts. The ledger requires terminals
7 then 8 with matching status and bytes, no reader after P, a lease
through each undrained prefix and no terminal caused by a bare signal.
Record per-row sets, merges, direct wakes, consumes, retries and drains.
The fixed histories have no sampling interpretation.

Run five fresh armed fault rows after the ordinary rows. Stop each at
the first specified violation and preserve its full prefix.

| Mutation | Required witness |
|---|---|
| trust-bit | Empty V appends the previous terminal again. |
| match-id-only | C7 sets cancellation for the live generation 8. |
| release-at-cancel | C8 drops the lease while the reader is live. |
| clear-before-wait | W discards the merged bit and blocks. V detects the missed wake. |
| omit-recheck | The last R sees empty despite publication. Replace the final D with W V to observe the blocked client. |

Require all six ordinary rows to match and all five faults to produce
the exact registered discrepancy. Require the checker to reject seven
independent copies with omission, duplication, reordering, stale hash,
changed terminal generation, flipped verdict or cleared carried bit.
A genuine ordinary safety or progress violation falsifies the candidate.
A prediction disagreement requires investigation. Missing rows, crashes,
timeouts, failed controls or unverified provenance preclude a positive
finding. Preserve failures without retries or post hoc edits.

## Execution after publication

Use a clean worktree at the verified registration commit. From this
directory set CQ_REV to its full published SHA. Run each command once,
locally with Python 3.12, ten seconds per command, no network or paid
runner. Save both outputs, stderr, exits, version, commands and hashes.
The second command includes all evidence mutations.

```sh
timeout 10s python3 -B replay.py "$CQ_REV" > raw.jsonl
timeout 10s python3 -B check.py "$CQ_REV" raw.jsonl > check.json
```

Both criteria remain open. This model assumes atomic operations and
fixed permissions. ADR-052 memory ordering and ADR-053 runtime cleanup
still need implementation evidence. OS-01 isolation and OS-02 lease
controls precede synchronous stock seL4 integration. Multi-slot wrap,
saturation, reordered replies, peer death, hostile descriptors and the
100-in-128 burst remain outside this test. No performance, LLMLang
binary, kernel or hardware inference is admitted.
