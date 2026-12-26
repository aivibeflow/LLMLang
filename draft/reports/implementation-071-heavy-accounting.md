# Heavy admission and worker occupancy

[ADR-071](../adr/071-heavy-fiber-scheduling.md) accepts opt-in admission
before execution, FIFO, uniform and weighted fair-share. The implementation
remains staged under [T16](../../plan-threads.md#t16-stage-cpu-heavy-stackful-scheduling).
The Linux hosted loop selects a single pinned heavy task and an ordinary
peer. Its rotating budgets are 100,000 or 200,000 thread CPU nanoseconds.
FIFO has no budget. General group assignment and pool configuration remain
outside that build option.

## Dispatcher changes

The shared slot table now enforces a positive outstanding limit separately
from live permits. Heavy admission validates both limits before enqueueing.
A closed fixed batch accepts no replacements after dispatch starts. In an
open scope every nonterminal heavy slot still counts, including parked,
cancelled and cleaning tasks. The existing terminal commit releases that
capacity. A new task gets a fresh slot. Ordinary peers consume no heavy
capacity. The fixed hosted runner has one heavy place. The private
two-fiber probe has two. The accounting scans slots on heavy admission
and checks worker occupancy when a heavy permit is live. This avoids
maintaining a second counter across settlement and cancellation.

Two direct state-machine controls failed before the guards. A second
dispatch request on an occupied worker could claim another task with a
spare permit. A quantum request before the initial CPU sample incorrectly
faulted the lane. These were internal requests. No duplicate native worker
was observed in the public runner. The dispatcher now rejects a busy
worker through pause, cancellation, cleanup and fault drain. A different
eligible worker may still make progress. Sampling requires the heavy
interval and an active checkpoint must match the current task before
reading the clock. An unstarted grant ignores a pause request. Invalid
samples after start still fault the lane. A request never releases a
permit. The existing dispatcher commits a saved handoff or terminal exit.

## Focused Linux evidence

- 38 scheduler and policy checks at each of O0 and O3. Two parked tasks
  retained two places with zero live permits. A third admission failed
  through cancellation and cleanup and succeeded after settlement.
  The charges were 2 + 2 + 7 CPU ns. Other controls covered wrong worker,
  stale and duplicate acknowledgments, current task mismatch, clock
  failure, overrun, weighted service, shutdown, stack address, FLS,
  errno slot and pinned thread identity.
- The deferred grant, entry/drop, lifecycle and terminal probes each
  passed at both levels. The deferred overflow probe explicitly keeps
  admission open to admit its second task after the first settles.
- HTTP MCP authored, verified, committed, imported and reopened a
  cancellable countdown and its builtin provider on File and SQLite.
  Each store rejected FIFO with a quantum, uniform with zero and
  fair-share with 150,000 ns. FIFO returned 1 after completion.
  Both rotating policies returned 0 after the peer observed the unsettled
  fiber and requested cancellation once. All 12 builds were UNCHECKED.
  The submitted fiber edge and provider receipts agreed across stores.
- A separate cold import of the existing builtin, libc and pinned_fiber
  snapshots preserved application snapshot
  `afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6`.
  Compared with `f4efa44295930c61a25498f6d654448fc8b71958`, all 37 ASSUMED
  provider implementation hashes and 79 call records stayed identical.
  Both stores agreed on all refreshed runtime and primitive contract
  hashes. The runtime digest became
  `sha256:bc16fc66fc73374107296ba41d49d97604f79b52fa02bd3bc137407bcdb6ce27`.
  The 36 functions and 21 submission edges were unchanged. The scheduling
  context became `824a9652904cf2e207bee806f3199d216e32c96317c5284b007a25c25e0bee7d`.

The O3 real-clock probe used seed 7, four heavy tasks, two permits, a
200,000 ns quantum and a checkpoint every 64 iterations. Linux reported
1 ns thread CPU clock resolution and four available processors. Both
runs started foreground work with two live and two queued heavy tasks.
These single observations include thread startup in the foreground delay.

| Policy | Group CPU ns (0 / 1) | Maximum overrun ns | Foreground delay ns |
| --- | --- | --- | --- |
| Uniform | 9,539,825 / 8,091,055 | 565,626 | 5,179,396 |
| Fair-share | 10,000,435 / 9,712,381 | 206,991 | 3,893,796 |

## Reproduction

From `draft/build/server` on Linux x86-64 run

```sh
set -e
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
python3 -B tests/heavy_accounting_e2e.py target/debug/llmlang-server
tmp=$(mktemp -d)
for name in native_fiber_stack native_local_tasks heavy_policy
do
    echo "#[path = \"$PWD/../../src/server/$name.rs\"] mod $name;" >> "$tmp/harness.rs"
done
for level in 0 3
do
    rustc --edition=2021 --test --cfg llmlang_stackful --cfg llmlang_heavy_policy_probe \
        -C opt-level=$level "$tmp/harness.rs" -o "$tmp/runtime"
    "$tmp/runtime" --test-threads=1 heavy pinned_fiber:: grant backward_saved
done
python3 tests/measure_pinned_heavy.py --opt 3 --seed 7 --repeat 1
```

## Remaining scope

The accepted profile excludes retroactive heavy classification. Sampling
ordinary workers cannot provide the strict cap. No automatic live
promotion, replacement thread creation, priority changes, signals,
cross-executor SwitchTo or inline thread blocking were enabled. A pinned
continuation keeps its worker. Only an eligible dispatcher can reuse
that worker after handoff. General T13 pool integration, dynamic public
admission, transitive bounds for recursive and arbitrary cleanup paths,
and edition-level enablement still require separate evidence. The private
scheduler probes do not establish a fairness guarantee or deadline.
