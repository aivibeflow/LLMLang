# RT-01 — T33 parked cleanup and cancellation in a movable scope

The [T33 assignment](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) freezes a body outcome when cleanup starts. If cleanup parks, stale ready signals and further cancellation requests leave that wait unchanged. Only its matching ready signal permits cleanup to finish and the frozen result to become observable. The [threaded-waker comparison](RT-01-T33-THREADED-WAKE.md) checks two body intervals in the hosted local executor. The [local cancellation comparison](RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) checks requests during a synchronous destructor. This study checks whether a pending cleanup interval represented inside a normal stackless future can use the shipped movable-scope cancellation API directly.

## Native fixture and observations

An admission thread starts one target through `task_submit_movable_child_i64`. The child never switches workers. Its first poll parks the body. After a matching signal it stores the selected result `7` in its cleanup phase, saves a new waker, and returns pending again. A source-worker checkpoint runs an independently admitted marker after each pending return. Late signals from one, two or four threads target the body registration while the cleanup registration is pending. The marker checks that the cleanup interval has still not returned a result before the next action.

Cleanup in this fixture is an explicit phase of the child's future. When the future itself is dropped, its synchronous destructor holds on a separate channel. The admission thread observes queryable readiness and exercises the native result operation during that hold. A fresh thread uses the blocking completion observer after release. The destructor records the cancellation flag on both sides of its hold and records the saved result, if present. The channel deadlines bound the harness and are not timing measurements.

~~~mermaid
sequenceDiagram
    participant H as Admission and cancellation thread
    participant W as Source worker
    participant T as Target future
    W->>T: Poll and park body with generation 1
    H->>W: Signal generation 1
    W->>T: Freeze 7, register generation 2 and park cleanup
    H->>W: Signal old generation 1 and cross the source marker
    alt No cancellation while the cleanup interval is pending
        H->>W: Signal generation 2
        W->>T: Poll cleanup and return 7, then enter destructor
    else Raw cancellation during the cleanup interval
        H->>W: Request cancellation
        W->>T: Enter destructor with 7 still stored, without polling cleanup again
    end
    H->>W: Observe pending result while destructor is held
    H->>T: Release destructor
    W->>H: Publish result once
~~~

The diagram follows the three groups that reach the second wait. A separate cancel-before-body-resumption control exercises cancellation against the first parked interval. The current-source marker is valid for this fixture because the target and the markers stay on the initially owning source worker. This does not exercise actual ownership migration or allow either worker to claim the target.

## Results

The independent phase oracle agrees with all 37 observed histories at each optimization, for 74 native calls in the positive grid. It records one terminal receipt, refusal of a repeat take and a late cancellation request, and pending readiness throughout the held destructor. Both optimization profiles reproduce the exact transcript. In all 36 histories reaching the cleanup wait, the obsolete-signal checkpoint observes a pending result. Twenty-seven of those histories deliver at least one obsolete signal. The falsifier routes the would-be obsolete signal to the current cleanup waker before setting its independent readiness flag. Both builds detect that early poll.

| Cancellation placement | Histories per optimization | Outcome |
| --- | ---: | --- |
| No request before settlement | 12 | A matching cleanup signal resumes the child and publishes the saved result `7`. |
| First body wait | 1 | The first request is accepted, the body does not resume and the native receipt is cancelled. |
| Pending cleanup phase | 12 | The first request is accepted and a duplicate is refused. The destructor records the saved `7` while the native receipt is cancelled, before any matching cleanup signal. |
| Synchronous destructor after a matching cleanup signal | 12 | The first request is accepted during the hold and the flag becomes true. The already returned value `7` is preserved. |

The pending-cleanup observations refute the simple projection in which an ordinary movable future's second wait is a T33 cleanup wait. The native subject leaves the parked cleanup phase without its matching ready signal and reports `Cancelled` despite the saved normal result. Hiding the raw cancellation acknowledgment and the sticky flag would still expose both differences. The held-destructor cases separately recover the earlier observation that the raw runtime can accept a late request while preserving a value already returned to it. A synchronous destructor preserves the no-publication-before-release boundary observed here. It cannot supply the T33 asynchronous wait phase by itself.

A T33-facing adapter would need a distinct cleanup state and a cancellation gate that protects it, together with evidence binding matching ready deliveries, cleanup completion and the frozen result. A cooperative cleanup route could also carry this state away from the bare movable-future interface. Neither is adopted or implemented by this experiment. The direct native operating path from the fixture remains useful for detecting equivalence failures. General concurrent linearization, scheduler fairness, migration and an implementation of the stronger cleanup-wait contract remain open.

The [phase-aware cooperative follow-up](RT-01-T33-COOPERATIVE-CLEANUP.md) tests an application-level cancellation gate and reproduces the raw failure as a bypass control.

## Reproduce

Use the exact runtime at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, CPython 3.12.14 and Linux x86-64. The [source probe](T33-MOVABLE-CLEANUP-01/probe.rs), [independent phase oracle and replayer](T33-MOVABLE-CLEANUP-01/run.py), and [receipt](T33-MOVABLE-CLEANUP-01/evidence.json) preserve runtime and compiler digests, the 37 transcripts, and the two wrong-registration controls. Python hash seeds 37 and 91 match. The table contains categorical counts over a finite grid and no timing estimates. Mermaid source was compared with the trace order. Hosted rendering was not exercised.

~~~sh
fixture=research/language-design/RT-01/T33-MOVABLE-CLEANUP-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$(command -v rustc)" > t33-movable-cleanup.json
cmp "$fixture/evidence.json" t33-movable-cleanup.json
~~~
