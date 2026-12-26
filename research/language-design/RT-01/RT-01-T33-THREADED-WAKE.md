# RT-01 — T33 duplicate and stale wakes from external threads

The [T33 assignment](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) asks for wake-up coalescing, distinct wait generations and native correspondence. The [typed transition study](RT-01-T33-NATIVE-TRANSITIONS.md) verifies the finite assignment transitions. The [local cancellation replay](RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) tests the hosted executor with sequentially arranged cancellation requests. This study tests another boundary of the shipped local executor. External threads hold independent clones of the real Rust Waker and can send simultaneous ready signals before a pending poll returns, after it returns, or after a different interval replaces it.

## Experiment

The target future runs two controlled pending intervals and then returns 7. At each interval it records the executor-provided waker. A companion future marks the first post-return opportunity, exercises the old registration after the second interval is waiting, yields once to give an incorrect requeue a chance to run, and then signals the current registration. Each signal group uses one, two or four native threads. A barrier releases clones together for the multi-thread groups. The harness waits for each group to return before it advances the next visible phase. It also calls current and obsolete wakers after terminal readiness and calls the local cancellation method once after settlement. No task body is migrated or processed by two executor threads in this fixture.

```mermaid
sequenceDiagram
    participant P as Target future
    participant E as Hosted executor and companion
    participant W as External waker threads
    P->>E: Register interval 1
    W->>E: Signal interval 1 before or after the pending return
    E->>P: Poll once and register interval 2
    W->>E: Signal obsolete interval 1
    E->>E: Yield once and inspect target progress
    W->>E: Signal current interval 2
    E->>P: Poll once, return result and drop target
    E->>E: Observe terminal readiness after drop
    W->>E: Signal both old registrations
```

The diagram depicts the two body-poll intervals in this fixture. They are not the assignment's body and cleanup wait phases. The native target distinguishes the two wakers and checks that poll three cannot occur before the second current signal. The independent model predicts the visible poll, wake-group, drop and readiness order. It treats repeated valid signals in one interval as a single scheduling event. It treats an obsolete registration as having no effect.

## Results

The grid contains 72 distinct histories per optimization. It crosses two placements of the first signal, three sizes for each current wake group, and four sizes for the obsolete wake group, including zero. In all cases there are exactly three target polls, one destructor entry before readiness, the expected companion and target results, and no additional terminal poll. The obsolete-only checkpoint is passed in every history. There are 54 histories with at least one obsolete signal at that checkpoint. The invalid control routes the supposed old signal through the real current waker. The probe then observes the unexpected third poll and rejects the run at both optimization levels. This distinguishes a working scheduler from a test that never presents an effective ready event.

The observations reduce uncertainty about wake generation and duplicate registration signals at the hosted local executor's native boundary. The fixture covers only the stated orders and signal counts. It leaves general overlapping rights, worker dispatch, cancellation delivered by an external requester, cleanup parking, linearization across arbitrary histories and fairness open. Full T33 qualification still needs those independent correspondences. No draft semantics are adopted.

## Reproduce

Use CPython 3.12.14 and rustc 1.85.1 on Linux x86-64. The [runner](T33-THREADED-WAKE-01/run.py) reads the exact runtime at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, builds [the probe](T33-THREADED-WAKE-01/probe.rs) at O0 and O3, and checks the complete trace and invalid-control termination. The [receipt](T33-THREADED-WAKE-01/evidence.json) retains all 72 transcripts per common output, exact source and compiler identities, and wake invocation counts. Python seeds 37 and 91 and both optimization levels agree. There are no timing measurements. The sequence diagram was checked against the fixture. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T33-THREADED-WAKE-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$(command -v rustc)" > /tmp/t33-wakes.json
cmp "$fixture/evidence.json" /tmp/t33-wakes.json
```
