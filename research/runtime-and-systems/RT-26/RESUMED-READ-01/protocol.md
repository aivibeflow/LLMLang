# RESUMED-READ-01 · runtime-budget-settlement c2 and c3

Baseline 1233bb1dc2c38873df7735e62ec8f39e9300a982 (#1098).
Apply ADR-056 and ADR-057 logical API delivery. Can a cancellation
acknowledgment *inside* the already resumed poll precede exactly one
delivery? Compare peer cancellation during provider wait. Use unchanged
native_local_tasks, read_quota and mediated_read from draft/src/server
with rustc 1.85.1 --test --cfg llmlang_managed_read_fixture --edition=2021
on Linux x86-64. One serial run each at opt-level 0 and 3, 30 s per
binary, 5 s channel/socket guards. Retain failures and disclose retries.

Use task_run_cancellable_pair_i64, two children each allowed 5 sharing
root 5. A:1 requests 3. Block callback until B:1 requests 3 (capacity
denial). In early arm B cancels A and attempts B:2 before unblocking.
In late arms A calls task_cancel on itself on first resumed read poll
before polling the inner future again. Require true then false on repeat,
held/spent 3/0 at denial and acknowledgment. A provider dequeues AZxy
over loopback UDP, returns AZ as success or defined partial error (early
uses success). Early expects discard 0/0, second denial and no consumption.
Both late arms require 0/2 after delivery and unchanged on replay A:1.
B retries old denial then B:3 must receive BCD from BCDz, final spend 3
or 5. Any deviation falsifies that arm. Reject foreign task binding.

Trace every outer user poll against its original task completion, record
thread CPU start/end for polls and delegate callbacks including blocking,
and observe an anonymous 8192-byte mapping before/after touching one
page via mincore at each delegate. Require distinct delegate from poller,
monotone per-thread brackets, two callbacks in order, exact datagrams,
first page resident after touch. No assumed initial residency. Independent
checker reconstructs balances from expected API outcomes, checks intervals,
ownership, event order and rejects missing/duplicate events, substituted
identity, early refund, stale inputs, and conflated transport. No production
linkage, migration, device accounting or general bound inferred.

## Follow-up after initial O0 failure

The first O0 run stopped at late unwrap with OffloadUnavailable. Retain
that failed prediction. Repeat all original arms collecting the negative
outcome on both optimizations. At the late boundary test specifically for
OffloadUnavailable, Discarded on replay, no spend and no delivery. A
returns 12 in this case. Add after and after_partial moving acknowledgment
to immediately *after* taking the API result but before replay. Predict
0/2 then, unchanged on repeat and duplicate, with 5 final. All original
limits and inputs otherwise unchanged. Neither alternate schedule counts
as observing the original predicted sequence.
