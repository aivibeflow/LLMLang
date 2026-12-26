# Occupied workers and pinned dispatch

This extends the [admission checks](implementation-071-heavy-accounting.md)
at the shared queue boundary of [T13 and T16](../../plan-threads.md).
[ADR-071](../adr/071-heavy-fiber-scheduling.md) permits explicit heavy
classification before execution. The hosted fixed pair still has one
pinned heavy fiber and one ordinary peer. The movable driver owns its
own frames and transfers. The blocking adapter runs delegated work.
Neither is an entry point for pinned heavy stacks.

## Three reproduced failures

On `9a29557db69aee8f3d790300e417c908251fc4ff`, three targeted
state-machine tests failed.

- Cancel-and-join before first dispatch left every generation at zero.
  A replacement admission could mistake that for initial construction.
  Queue publication, dispatch and cancellation now end preparation.
  Subsequent heavy admission requires an open scope even before the
  first poll. The two pre-cancelled tasks consumed six simulated CPU ns
  for cleanup, then released both places.
- A second request on an ordinary worker could claim a heavy grant
  during the ordinary poll. Heavy queues now treat running and cleaning
  slots as occupying their worker through committed handoff. The direct
  test injects a duplicate request. No public duplicate driver was seen.
- Fair-share counted a pinned group as eligible while its only worker
  was executing ordinary work. After two 20 ns slices elsewhere the
  group returned at zero instead of 40. The dispatcher now subtracts
  occupied ordinary workers from its configured availability snapshot
  before the policy refreshes group activity. The grant table continues
  to track running heavy groups. Without a configured set, selection
  considers the requesting worker only.

## Linux observations

A private two-thread run used the real pinned driver, two fiber stacks,
one ordinary future, one permit and a simulated per-thread CPU clock.
The destination dispatcher held the ordinary terminal handoff while
the source ran two quantum intervals and exited. Synchronization waits
were outside the coroutines. The destination group rejoined at 40 ns,
then used four ns. Both normalized service accounts reached 44 ns.
Actual heavy CPU charges totaled 48 ns, excluding the ordinary 1,000 ns
and the floor adjustment. All three tasks settled and no permit remained.
The case also passed 20 additional runs at each optimization level.

The focused selection passed 42 scheduler and 10 additional movable,
offload and shutdown tests at each of O0 and O3. Four embedded probes
passed at both levels. The entry probe also compiles with the hosted
policy configuration without the multi-group probe. It checks worker
eligibility, cancellation after parking, another worker's grant, an
ordinary peer, stale and wrong-worker terminal attempts, and duplicate
settlement. Three successful intervals charged 3 + 4 + 5 ns.

HTTP MCP on File and SQLite exercised the existing countdown author,
commit, cold import and verification path. Twelve builds covered FIFO,
uniform and fair-share at both levels on both stores. Six invalid
quantum configurations were refused. The worker-resume replay also
checks wrong provider placement, changed binding resolution and a
retained direct pin.

Independent imports of the earlier builtin, libc and pinned_fiber snapshots
retained application identity
`afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6`.
Compared with the preceding checkpoint both stores retained 37 provider
implementation identities, 79 call records and the same scheduling
projection of 36 functions and 21 submitted edges except for its context.
All 37 primitive contract hashes refreshed with runtime digest
`sha256:eb137f61ca731bf145236cd9c6b3a87325f413c6c545b50ec0914333f9803360`.
The new scheduling context was
`41a08d13ae1e5836c56b9c3571f5ea160d10591e2bbe2c297f5e4fbab86210d5`.

## Replay

Use the build and harness from the [previous report](implementation-071-heavy-accounting.md#reproduction).
From `draft/build/server` with that harness and PYTHONPATH run

```sh
set -e
for level in 0 3
do
    rustc --edition=2021 --test --cfg llmlang_stackful --cfg llmlang_heavy_policy_probe \
        -C opt-level=$level "$tmp/harness.rs" -o "$tmp/runtime"
    "$tmp/runtime" --test-threads=1 heavy pinned_fiber:: grant backward_saved \
        movable_scope movable_ready_frame cancelled_offload movable_task_hands_off \
        worker_switch_is_bound pinned_fiber_cancel drop_and_foreign_guards
done
python3 -B tests/entry_checks.py
python3 -B tests/heavy_accounting_e2e.py target/debug/llmlang-server
python3 -B tests/resume_context_e2e.py target/debug/llmlang-server
```

Hosted evidence remains ASSUMED and native execution UNCHECKED.
Public dynamic pool admission and multi-worker heavy configuration
remain gated on edition adoption and production placement and lifetime
evidence. The private controls grant no cross-executor switch, priority
change, replacement thread, retroactive promotion, signal preemption,
inline blocking, fairness guarantee or deadline.
