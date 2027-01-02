# CQ-ARM-01 — Can a producer safely skip a completion signal?

Protocol only. Baseline `de213aca0a2153ff96ad30ad2f81c1f3f19372d3`.
[OS-03](../README.md#os-03-asynchronous-ipc), registry `os-async-ipc`,
open c1 subset. Both c1 and c2 stay open. Freeze this file and
[cases.json](cases.json) together on the shared branch before observations.
Record the reachable registration SHA and both file hashes in the report.

## Question and boundary

Can a producer signal only an armed waiter, save at least one signal
relative to unconditional signalling and preserve the same outcome and
lease on every listed schedule? A client that checked an empty completion
queue (CQ) just before publication may otherwise sleep forever.

This is a sequentially consistent Python model preflight for a future
LLMLang service. It assumes a previously authorized read-only frame lease
and a single trusted server. [Frame identity](../../RT-38-COMPOSED-MAPPING-AND-IPC-2026-11-25.md)
and [cancellation accounting](../../../RT-26/RT-26-CANCELLATION-ACCOUNTING.md)
motivate the generation check and deferred release. Apply accepted ADR-052
and ADR-053 to ownership and cleanup. The atomic steps here abstract away
weak memory and instruction selection. ADR-072 and ADR-084 are proposals.

## Frozen steps

Each row starts fresh with one accepted operation, its only CQ slot
reserved, server read access live, all bits clear and no terminal.
Use the exact identity and byte interval in the fixture. No capability
moves. Each letter is one indivisible step in the listed order.

```mermaid
flowchart LR
    E[Observe empty] --> A[Arm] --> R{Slot ready?}
    R -->|yes| B[Disarm and bypass wait]
    R -->|no| W[Consume pending bit or block]
    W -->|Signal delivered| D[Drain and settle]
    B --> D
```

- E checks empty. A sets armed. R rereads the slot and, if full,
  clears armed and selects bypass. W on bypass does nothing. Otherwise
  W consumes a pending bit and disarms, or blocks with armed still set.
- C requests cancellation. Only C before P changes the result. C never
  ends access, releases a lease or publishes a terminal.
- P ends server access and publishes the initialized record in the
  reserved slot. Store the original key, transport OK and either cancelled
  with zero bytes or success with 16 bytes. S samples armed at S.
  The always arm signals unconditionally. The armed arm signals only
  when set. A signal wakes a blocked client directly and clears armed,
  or sets one sticky pending bit. Count emissions separately from wakes.
  A late pending bit after drain is allowed in this single-use fixture.
- D requires bypass or a completed wait and the matching full slot.
  Consume it, return slot and lease, then expose exactly one record.
  A blocked D is a missed wake. Record failure without synthetic progress.

## Comparison and rejection

Run both arms in file order over all six rows. Independently derive an
operation ledger from token positions without importing producer logic.
The server can read exactly until P. The client cannot reuse before D.
Between P and D exactly one record exists. At and after D exactly one
terminal must match the original key, transport, C/P order and byte count.
Check every prefix. Independently classify sleep from P relative to R
and S relative to W. P before R bypasses W. Otherwise S before W
leaves a consumable signal and W before S requires direct wake at S.
For the conditional arm require emission exactly when A precedes S
and no bypass or drain has disarmed the waiter by S.

Run the five additional armed rows in fixture order, changing only the
named action. Force R to see empty, suppress S, return the lease at C,
replace the queued success with cancellation at C, or append another
terminal at late C, respectively. Require the corresponding missed wake
(first two), premature reuse, wrong disposition or duplicate terminal.
A crash never qualifies as detection.

Reject safety on any ordinary discrepancy. Reject the saving hypothesis
unless armed emits strictly fewer signals in total and never more per
row. Require all 12 ordinary and five faulty attempts and detection of
every fault for a positive finding. Missing attempts, failed controls or
unverifiable provenance leave the comparison inconclusive. Retain all
counterexamples. No timing inference follows from signal counts.

## Reproduction contract and remaining work

After publication implement sibling commands `python3 -B replay.py cases.json > raw.jsonl`
and `python3 -B check.py cases.json raw.jsonl` in a clean checkout here.
One local run per command, 10 seconds each, no retries or network.
Preserve Python version, commands, implementation SHA, exits, stderr
and ordered before/after state per step including identity, rights,
slot, lease, wait bits, signals, wakes and terminals. Bind each attempt
to input hashes, registration, arm, schedule and fault. The checker must
reject deletion, duplication, reordering, stale hash, swapped operation
and flipped verdict independently on copies of the same evidence.

The required integration control is synchronous stock seL4 17.0.0 PC99
(`62e345c240a15671484530b4e6e069ce266c28d7`, [baseline](../../PC99-TWO-READY-QUEUE-01/REPORT.md)),
one waiting worker, one endpoint call and reply for the same 16 bytes.
Require OS-01 isolation and OS-02 lease evidence before that comparison.
Neither model arm supplies this control. Register its actual image,
services and execution inputs separately before running it.
Remaining tests include repeated waits, coalescing, reverse replies,
wrap, saturation, peer death, authority transfer, emitted memory orders,
the 100-in-128 burst and all three transports on named hardware.
This preflight supplies no kernel, binary, performance or hardware verdict.
