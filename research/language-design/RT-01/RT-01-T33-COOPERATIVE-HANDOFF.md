# RT-01 — Protected T33 cleanup after native worker handoff

The [T33 assignment](../../../agent-test-tasks/examples/T33-scheduler-cancellation.md) asks whether a selected body outcome survives a cleanup wait, obsolete signals and further cancellation. The [cooperative cleanup prototype](RT-01-T33-COOPERATIVE-CLEANUP.md) checks those observations on one worker. This study extends the same fixture with a native stackless handoff after the body selects its result and before cleanup registers its wait. It asks whether the earlier outcome and refusal checks still hold on the actual destination worker.

## Candidate and scope

The application phase gate retains the selected result before asking the runtime to move the child. The source worker records a distinct handoff phase under the same lock used by cancellation. An external controller observes that phase, attempts a group of cooperative cancellations, and releases a channel so the native `task_switch_worker` operation can proceed. The gate declines the requests. The child resumes on the destination, completes the handoff operation and parks cleanup there. A separately submitted marker switches to that destination to observe a later poll on the same worker. The fixture compares native thread identities at the body poll, handoff selection, cleanup registration, markers and destructor. The evidence stores the verified identity relation instead of process-specific thread IDs.

~~~mermaid
sequenceDiagram
    participant H as External requester
    participant S as Source worker
    participant D as Destination worker
    S->>S: Park body with a source registration
    H->>S: Request body cancellation or signal matching body readiness
    S->>H: Freeze the body result and enter handoff phase
    H->>S: Send cooperative cancellations and release the handoff
    S->>D: Switch native worker
    D->>H: Register and park cleanup
    H->>D: Attempt cleanup cancellation and signal old source registration
    D->>H: Destination marker confirms cleanup remains pending
    H->>D: Signal current cleanup registration
    D->>H: Finish cleanup, run destructor and publish frozen result
~~~

The sequence depicts predetermined observation boundaries, with groups of one, two or four external requesters allowed to contend within a group. The handoff group runs after selection, before the runtime handoff is released. The destination group runs after cleanup parks. This separates the application's gate from a claim of atomicity for arbitrary invocations concurrent with the native transfer itself.

The runnable probe is a [small derivation patch](T33-COOPERATIVE-HANDOFF-01/probe.patch) on the exact earlier cooperative source. The replayer validates the earlier receipt and source digests, applies the patch to an isolated copy and checks the native threads through the unmodified runtime. The no-transfer fixture remains the matched comparison. A broader implementation could put the phase gate inside the executor to make its guarantees intrinsic to the exported native handle. That option needs its own proof of point-of-decision, registration identity and publication authority.

## Observations and controls

| Observation | Count per optimization |
| --- | ---: |
| Histories with a physically distinct destination worker | 36 |
| Projected result equal to the matching no-transfer case | 36 |
| Cooperative requests refused before releasing the handoff | 84 |
| Cooperative requests refused while destination cleanup is parked | 84 |
| Old source signals delivered during the destination wait | 60 in 24 histories |
| Terminal results after cleanup | 18 completed and 18 cancelled |

The 72 ordinary calls cover all 36 settings at both O0 and O3. The independent comparison checks the frozen outcome and acknowledgment counts from the two body choices and checks the full projected receipt against the earlier no-transfer run. Native assertions require the destination marker and destructor to use the same distinct worker and the result to remain pending through the destructor hold.

The two controls are run separately at each optimization. Raw cancellation bypassing the gate on the destination drops cleanup and loses the saved normal result. An early signal to the current destination registration produces a repoll while readiness is still false. After readiness becomes true, the retired registration still leaves the task pending. The replacement registration completes cleanup and publishes `7`. These controls distinguish the phase gate from the raw handle and the live registration from its earlier generation.

This result supports the scoped relation for handoff plus a single physical cleanup wait. It leaves the native worker-transfer interval and T33 logical wait generations distinct. Treating the transfer itself as the T33 cleanup park would consume the one logical cleanup wait before the explicit cleanup registration. A full projection still needs to justify which administrative transfers are hidden and how externally observed ownership rights follow them. Competing claims, arbitrary handoff/cancel overlap, a migration during cleanup, and fairness remain outside this fixture. No production policy is selected.

## Reproduce

Use Rust 1.85.1, CPython 3.12.14, Git 2.56.1 and Linux x86-64. The [replayer](T33-COOPERATIVE-HANDOFF-01/run.py) reads runtime revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and probe revision `588d62b995bda94fdef2f74e5b04bea874a1e6c8`. The [receipt](T33-COOPERATIVE-HANDOFF-01/evidence.json) records the base and derived source digests and both profiles' results. Python hash seeds 37 and 91 reproduce the same output. The table contains exact categorical counts for this grid and no timing measurements. The diagram source was inspected against the synchronization and trace checkpoints. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-01/T33-COOPERATIVE-HANDOFF-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$(command -v rustc)" --generated t33-handoff.rs > t33-cooperative-handoff.json
cmp "$fixture/evidence.json" t33-cooperative-handoff.json
~~~
