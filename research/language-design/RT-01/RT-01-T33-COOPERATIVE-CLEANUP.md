# RT-01 — Phase-aware cancellation for the T33 movable cleanup pilot

The [T33 task](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) requires an immutable body outcome, a cleanup phase that can park, and one terminal receipt after cleanup. The [raw movable-scope comparison](RT-01-T33-MOVABLE-CLEANUP.md) showed that a direct native cancellation request can discard the result selected by an ordinary future before its asynchronous cleanup finishes. This follow-up prototypes phase-aware cancellation over the same public native executor. It tests whether an explicit cooperative gate can preserve the required result and wait boundary for the declared histories.

## Candidate and test scope

An application-level gate shares one mutex-protected lifecycle between the child and its requesters. While a body is parked, the first request records cancellation and obtains the current waker. Callback delivery happens after releasing the gate. Contending requests can observe the recorded request and decline without obtaining their own right to requeue the child. On its next poll the child selects the appropriate outcome and records it in the cleanup phase while holding the same mutex. During cleanup and finishing, the gate declines further cancellation requests and never wakes the child for one. The fixture's normal and cancelled outcomes use distinct successful native I64 receipts, `7` and `-1`. Native cancellation still yields an absent value. Other values and general task result types are outside this adapter.

~~~mermaid
stateDiagram-v2
    [*] --> BodyWaiting
    BodyWaiting --> BodyCancelled: First cooperative cancellation
    BodyCancelled --> CleanupWaiting: Poll and freeze Cancelled
    BodyWaiting --> CleanupWaiting: Matching body readiness and freeze Completed
    CleanupWaiting --> CleanupWaiting: Ignore cancellation or preserve wait after early repoll
    CleanupWaiting --> Finishing: Matching cleanup readiness and use frozen result
    Finishing --> Terminal: Destructor completes and runtime publishes
    Terminal --> [*]
~~~

The diagram links the app-owned state to the native terminal observation. The only producer of a terminal receipt is the native child completion path. Even during the held synchronous destructor, the receipt stays pending. The candidate keeps the underlying raw cancellation handle in the harness. If a caller can invoke raw cancellation on the child directly, the gate cannot enforce the T33 promise. The bypass control explicitly exercises that possibility.

All targets and source checkpoints stay on the initial source worker. The test uses one body wait and one cleanup wait, a cooperative cancellation during the parked body or a matching body-ready signal, and separate contending cancellation groups during cleanup, the held destructor and after settlement. External ready signals use actual cloned Rust wakers. The experiment does not range over a running body's choice between a return and a cancellation exit, worker migration, overlapping wait registration and rights transfer, arbitrary client interleavings, or native fairness.

## Measurements and controls

The grid has 36 histories per optimization. It crosses the two body outcomes, one, two or four requesters in each cancellation group, zero, one or four obsolete signals, and one or four deliveries in each matching ready group. The [phase oracle](T33-COOPERATIVE-CLEANUP-01/run.py) independently checks the selected result, accepted request counts and published receipt for every native history.

| Observation | Count per optimization |
| --- | ---: |
| Cooperative cancellations accepted while the body was parked | 18 |
| Duplicate body requests refused after a successful request | 24 |
| Requests refused during cleanup, the destructor hold and after settlement | 84 in each phase |
| Histories with at least one old body signal during cleanup | 24 |
| Terminal results published after cleanup | 18 completed and 18 cancelled |

Every tested cleanup retained its selected outcome. Every held destructor kept the native result pending, and a second terminal take was rejected. At O0 and O3 the deliberate raw bypass retained the earlier failure: cancellation dropped the child before cleanup completed and the native receipt lost the saved `7`.

The early-signal control drives the current cleanup waker before the independent readiness condition becomes true. This causes a repoll but still yields no receipt. The first implementation of this control reused the earlier waker after the repoll and hit its deadline. The corrected control captures the replacement waker during the repoll and tests both registrations. Once readiness is true, sending the retired waker leaves cleanup pending. The replacement waker finishes cleanup and preserves `7`. This demonstrates why the adapter must refresh any externally held registration after a repoll.

Compared with direct raw cancellation, the gate adds application-owned lifecycle state and a mutex shared by requesters and the child. It also requires control over which cancellation handle is exposed. Integrating the phase distinction into the runtime could make the constraint intrinsic to a single handle, at a larger implementation and correspondence cost. The prototype gives evidence for the cooperative boundary and its counterexamples. It does not select a runtime architecture or qualify full T33 execution.

The [cancellation histories follow-up](RT-01-T33-CANCELLATION-HISTORIES.md) checks overlapping request and selection intervals in the same single-worker configuration. The [native worker-handoff follow-up](RT-01-T33-COOPERATIVE-HANDOFF.md) repeats the same grid across a distinct destination worker and compares the projected receipts.

## Reproduce

Use Rust 1.85.1, CPython 3.12.14, Linux x86-64 and runtime revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [source](T33-COOPERATIVE-CLEANUP-01/probe.rs), [replayer and model](T33-COOPERATIVE-CLEANUP-01/run.py) and [receipt](T33-COOPERATIVE-CLEANUP-01/evidence.json) retain exact source and compiler digests, 36 cases per optimization, and two control transcripts per optimization. Python hash seeds 37 and 91 reproduce identical receipts. The table describes categorical observations, with no timing or statistical estimates. The diagram was inspected against the implementation and the fixture. Hosted rendering remains unchecked.

~~~sh
fixture=research/language-design/RT-01/T33-COOPERATIVE-CLEANUP-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$(command -v rustc)" > t33-cooperative-cleanup.json
cmp "$fixture/evidence.json" t33-cooperative-cleanup.json
~~~
