# Worker switch resumption and selected fiber entries

The starting point was `84b0e9835590d2c368be1db48dc98ab747dbbdbd`.
ADR-052 and ADR-053 require preservation of the suspended state, the
owning task and its local storage. ADR-070 distinguishes task switches,
waits and blocking. ADR-071 preserves pinned placement. This change
covers the existing Linux hosted two-worker operation.

## Faults and guards

Two controlled dispatcher faults failed on the starting runtime with the
new test bodies inserted and no guard changes.

* A switch future polled first in a source context then under another
  queue at the same slot index returned true. The future now retains
  weak queue identity, the slot number and the address of the task's
  stable boxed errno. It accepts success only on that task's destination.
  The queue never recycles admitted slot indices. A mismatched poll
  returns false without issuing another placement or wake.
* A recorded cancellation before the source dispatcher committed the
  transfer caused an ordinary stack resume on the source to return true.
  The fiber now reloads worker TLS across a non-inlined call boundary and
  checks its active switch frame, expected placement, errno identity and
  borrow/foreign guards. Returning to the original worker requires the
  returned-source placement. Cancellation can still unwind through the
  live frame and settle after cleanup.

Both injections use private test hooks. The second injects a request into
an admitted cancellable slot. The external request interface still waits
for its specified handoff or return. Neither test demonstrates a public
ability to reassign a pending future or request premature cancellation.

The typed source visitor also lost the runner when it recorded stackful
entries. It now carries the runner with each admitted named or direct
entry, including pinned completion borrows. The selected graph follows
these separate activation edges for blocking checks and scheduling
evidence. An external driver does not acquire the fiber body as inline
work. An imported switch-only fiber has known mask 2 while its synchronous
driver has mask 16. A cancellable fiber can have mask 6. These positive
observations leave other unknown bits unresolved.

## Focused evidence

The ordinary MCP fixture reuses the pinned fiber author, its 32 invalid
body cases, wrong identity provider and C-export refusals. It checks
stackless and stackful switches, cancellation after handoff and return,
the completion borrow, recursive calls and duplicate attempts. It
reopens and imports into independent File and SQLite stores, compares
all 37 primitive boundary rows and the scheduling projection, and
changes a movable entry while retaining an exact direct pin to the old
implementation. Native artifacts run at O0 and O3 as UNCHECKED.

Separately, the prior server authored builtin, libc and pinned_fiber.
Both new stores imported those snapshots unchanged. The application
snapshot in that run was
`afabcfa5cb0928fbb1b52a1616454b35d18a0adfa87e9e24afa263b06be4fad6`.
Independent publications may differ in timestamped run IDs. On reopening,
all 37 implementation hashes and call lists stayed equal. All 37 runtime
and primitive contract hashes changed. The projection went from 8 to 21
submitted edges across the same 36 functions. The new stores agreed on
the complete projection and boundaries.

| Evidence | Original server | Candidate server |
| --- | --- | --- |
| Primitive runtime SHA-256 | `99761ff847c7138116281ad22846b3fb8cc5a7c39cc71a6f025bac4d0a7360db` | `16840f35dfb10b7e00e5009371170245c2bfd67ed9ebc66aa49d940241841487` |
| Scheduling context | `21fec3c768d1f8a62ac77c9ccdb1596770c7d2fd77cab8a886baf9e6c857345f` | `370421ce04af387db51ff14394c43a3fd087b96ef504fc94cfa840b6e99ed196` |

The existing affine submission and typed completion capture replays
passed on both stores. The stackless handoff test exercised FLS, errno,
worker identity, cancellation, nontransferable borrows and forged providers.
The 14 selected native tests passed at each optimization level, including
stale wakes, duplicate cancellation, cleanup before publication and private
cross-queue routing.

## Reproduction

From `draft/build/server` with the Linux repository toolchain, run

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
export PYTHONPATH=tests:.
for suite in resume_context affine_submission unified_completion_capture
do
    python3 -B tests/${suite}_e2e.py target/debug/llmlang-server || exit 1
done
tmp=$(mktemp -d)
for name in native_fiber_stack native_local_tasks heavy_policy
do
    echo "#[path = \"$PWD/../../src/server/$name.rs\"] mod $name;" >> "$tmp/harness.rs"
done
for level in 0 3
do
    rustc --edition=2021 --test --cfg llmlang_stackful -C opt-level=$level "$tmp/harness.rs" -o "$tmp/runtime"
    "$tmp/runtime" --test-threads=1 worker_switch_is_bound cancelled_source_resume \
        movable_fiber_switches_once movable_fiber_returns_once returned_fiber_observes \
        movable_fiber_ignores_stale checked_stackful_park movable_task_hands_off \
        early_late_duplicate native_local_i64_survives typed_task_locals_are_destroyed \
        cancelled_movable_fiber_releases owned_movable_cancel_request drop_and_foreign_guards
done
```

## Boundary

The selected runtime providers remain ASSUMED. Neither worker placement
nor a private dispatcher test establishes public SwitchTo across executors.
That would require an admitted executor selection and ownership-transfer
interface, including its refusal and cancellation paths. The existing
deadline, cleanup and result-taking rules, foreign gates and heavy
scheduler policy are unchanged. No new native target was exercised.
