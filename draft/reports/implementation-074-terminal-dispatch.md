# Terminal dispatch inside the hosted pair

This follow-up to [retained completion](implementation-074-retained-completion.md)
starts at `883c2ff924a5a82d2d898af23dd58f8e3be1e5e3`. It covers one
deterministic operation inside the selected Linux x86-64 pair runner.
All nine registered primitives remain **ASSUMED**.

## The checked step

[State::settle](../src/server/native_local_tasks.rs#L617) calls
[State::commit_dispatch](../src/server/native_local_tasks.rs#L456)
with `Terminal`, no worker move and an optional CPU measurement.
Specialize to a slot with no heavy permit and exclusive access to
the state. Assume ordinary Rust operations on the selected types,
including equality on workers and generations, safe indexing by
`get_mut`, Option and map operations. Count a successful settlement
only with at least one outstanding task. No CPU measurement is used on
this path. No premise about an earlier cancellation is needed.

| Input to commit_dispatch | Return | Writes |
| --- | --- | --- |
| Missing slot, wrong generation or wrong worker | None | None |
| Current but Runnable, Running with either pending wake, Waiting or Terminal | None | None |
| Current and Cleaning | Some(original waiter map) | Replace that map with empty, publish Terminal, subtract one outstanding |

All other slots and fields retain their values. There is no runnable
enqueue. Success returns Some even for an empty map. Another commit
with the same interval and unchanged terminal slot fails without a
second decrement or transfer. **None belongs to commit_dispatch.**
The calling `State::settle` uses `expect` and requires a valid cleaning
dispatch. This argument does not prove that every caller supplies one.

The [source specialization](../src/server/completion_protocol/settlement.rs)
checks the inherent method roles through the parent extractor and
matches the selected call, [lookup](../src/server/native_local_tasks.rs#L383)
and entire statement sequence. It evaluates the lookup predicate,
ordered execution match, terminal arm, waiter assignments, next state,
accounting and return. The move and heavy bodies are skipped only
behind their exact false guards. Other dispatch ends cannot select
their guarded arms. Unknown reachable syntax or extra writes fail
closed. The separate reviewed 33-function digest still covers the
whole methods, including paths outside this proof.

The receipt model includes `llmlang.terminal-dispatch/v1` with six
execution cases and eight masks. Bits 0, 1 and 2 represent lookup
success, generation equality and worker equality. For a missing slot
both equality bits are immaterial. Only Cleaning with mask 7 succeeds.
The server checks all 48 ordered traces before computing the model
hash. Every protocol binding includes that hash. The original
260-state abstract pair relation still describes the runner under its
existing assumptions. The new step supplies a local condition on
publication, without proving the whole abstraction by refinement.

## Exact boundaries

The [registered contracts](../src/server/builtin.rs#L1190) and
[selected source](../src/server/native_local_tasks.rs) remain unchanged.
Each name below is the suffix of its `builtin__` primitive.

| Entry | Adopted behavior still assumed |
| --- | --- |
| task_cancel_new | Create a fresh local cancellation control |
| task_cancel | Request cancellation and wake a parked task |
| task_completion | Obtain a readiness view of an admitted task |
| task_completion_is_ready | Observe terminal publication after cleanup |
| task_completion_wait | Await publication without taking the result |
| task_completion_wait_for | Await publication until a monotonic deadline without taking the result |
| task_completion_wait_yield_for | Yield once after observing readiness before delivery |
| task_run_cancellable_pair_i64 | Drive and settle two cancellable one-shot computations |
| task_yield | Yield once and resume in the same task |

In particular, [Queue::settle](../src/server/native_local_tasks.rs#L720)
acquires the lock and notifies and wakes waiters after the local step.
The proof assumes the isolated state at entry. It establishes no
mutex behavior, wake delivery, frame destruction, scheduling progress,
heavy accounting, admission invariant or cancellation theorem.

## Focused evidence

All 11 focused Rust tests passed. Eight source mutations changed the
derived table and failed its relation check before the reviewed digest
comparison. Four additional mutations failed source extraction.

* The [independent checker](../build/server/tests/settlement_checks.py)
  interprets the reported traces using Z3 arrays for opaque waiters
  and an integer outstanding count in the target range. The union
  of postcondition violations is unsatisfiable. Seven altered tables
  produce counterexamples, including a write on stale rejection,
  lost return value and duplicate take.
* The [native probe](../build/server/tests/fixtures/terminal_dispatch.rs)
  runs the production method in a temporary copy of the runtime.
  Each of the 48 cases runs with an empty map and with two distinct
  wakers at keys 0 and u64::MAX, then retries the same interval.
  All 96 cases passed at each of O0 and O3. These are synthetic states.
  They check compiled behavior without asserting reachability.
* The [MCP test](../build/server/tests/unified_retained_completion_e2e.py)
  verified the same 14 local checks and both unchanged package identities
  from the previous report on File and SQLite. It restored a clean export
  and changed two private receipts, one missing timer cleanup and one
  containing the previous model hash without the dispatch table.
  Both integrity digests were recomputed. Replay reused 12 checks,
  repaired both receipts and reused 14 after reopening. Both programs
  ran at O0 and O3 on both stores, eight unchecked builds in total.
  The overall verification status remains PARTIALLY_VERIFIED.

Run from the repository root with the project's Rust and Python tools.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  completion:: completion_protocol:: concurrency_checks::tests::completion --include-ignored
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -B draft/build/server/tests/settlement_checks.py
python3 -B draft/build/server/tests/unified_retained_completion_e2e.py draft/build/server/target/debug/llmlang-server
```
