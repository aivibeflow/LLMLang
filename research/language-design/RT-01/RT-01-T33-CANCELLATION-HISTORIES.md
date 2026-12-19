# RT-01 — Linearization witnesses for observed T33 cancellation races

The [T33 task](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) allows cancellation and a normal return to meet at the body decision boundary. The chosen result must remain fixed through cleanup. The [cooperative prototype](RT-01-T33-COOPERATIVE-CLEANUP.md) tested cancellation at predetermined phase boundaries, and the [handoff follow-up](RT-01-T33-COOPERATIVE-HANDOFF.md) tested a controlled transfer after outcome selection. This study records overlapping native calls around body selection and checks whether each observed history admits a sequential explanation. It uses the original single-worker cleanup fixture for this race and keeps the worker-transfer experiment separate.

## Recorded operations and model

The native probe records invocation and response events for an external cooperative cancellation, an external ready notification, the worker's selection of its result, and a later cancellation during the cleanup wait. It starts from an already parked body. A test variant uses a barrier to release one, two or four requesters and the ready sender. Each requester records its invocation before the barrier. The ready sender records its invocation after the barrier and then sets independent readiness and signals the body. This setup seeks overlapping operations rather than a balanced sample of scheduler outcomes.

Two additional controls ensure observable overlap of a request with outcome selection. In the first, the requester executes the gate operation before releasing the controller, then holds its response until the task selects its outcome. In the second, the request starts but waits to reach the gate until the ready sender has caused selection. Both record a request interval that spans the worker's selection. They force opposite orders at the gate. A source-worker checkpoint verifies pending cleanup, and the harness checks that an obsolete waker leaves it pending, that the destructor delays publication, and that the receipt can be taken only once.

~~~mermaid
flowchart LR
    A["Parked native body"] --> B["Record invocation and response intervals"]
    B --> C["Constrain completed-before-invoked operations"]
    C --> D["Search legal sequential orders with an independent state model"]
    D --> E["Verify the chosen outcome and archived witness"]
    F["Forge a selected value or a late accepted request"] --> D
    D --> X["Reject a history with no legal order"]
~~~

The checker requires one effect and response per operation and preserves the order of any two nonoverlapping operations. It searches legal sequential orders using three model fields: whether a request was recorded, whether the body is ready and whether an outcome has already been selected. A first cancellation can record a request only before selection. A ready signal supplies the readiness condition. A selected cancellation or normal result is immutable. In this specific cooperative implementation a prior request wins the parked body's selection. The assignment permits additional outcomes for an already-running body. A found order is a linearization witness for these recorded operations under the restricted model, with irrelevant worker details hidden.

## Results and falsifiers

All 176 native histories had a witness. There are two captures per optimization, each with 36 free races and eight forced-order controls. The captured free races all selected cancelled. The forced-order controls publish both outcomes. Recording and barriers deliberately influence the schedule, and these counts supply no probability estimate.

| Native profile and capture | Histories | Histories with cancellation overlapping selection | Cancelled | Completed |
| --- | ---: | ---: | ---: | ---: |
| O0, first | 44 | 17 | 40 | 4 |
| O0, second | 44 | 15 | 40 | 4 |
| O3, first | 44 | 19 | 40 | 4 |
| O3, second | 44 | 16 | 40 | 4 |

Every archived forced-order control was changed in two independent ways for the checker falsification. Reversing the selected value while preserving the original response intervals leaves no valid order. Claiming that the later cancellation was accepted after cleanup was selected also leaves no valid order. The checker rejects all 64 forged histories. These are deliberate edits to recorded traces, separate from the 176 native observations.

The interval check verifies the partial order visible at the probe boundary. It does not inspect internal runtime dispatch or establish a linearization theorem for arbitrary waits, claim rights, migration or fairness. The handoff comparison tests a different, controlled transition after selection. A proof for the complete runtime would need to connect those hidden steps and observable rights to the assignment model and account for every interleaving. The observed ability to order requests against result selection supports the cooperative prototype within the current finite scope. No production decision follows.

## Reproduce or verify the archive

Use Linux x86-64, Git 2.56.1, Rust 1.85.1, CPython 3.12.14 and the pinned native runtime `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [derivation patch](T33-CANCELLATION-HISTORIES-01/probe.patch) applies to the cooperative prototype at `588d62b995bda94fdef2f74e5b04bea874a1e6c8`. The [replayer and checker](T33-CANCELLATION-HISTORIES-01/run.py) compile the exact derived source at O0 and O3. The [receipt](T33-CANCELLATION-HISTORIES-01/evidence.json) retains the source and compiler digests, raw event sequences, exact interval counts and witnesses. The native schedules are nondeterministic. A fresh run is evaluated against the same model and need not reproduce the exact sequence of observed overlaps. The archive checker reproduces all judgments without re-executing the runtime. No timing series is used. The categorical table gives the exact observed denominators. The workflow diagram was inspected against the probe and checker. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-01/T33-CANCELLATION-HISTORIES-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" --check "$fixture/evidence.json"
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$(command -v rustc)" > t33-native-histories-new.json
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" --check t33-native-histories-new.json
~~~
