# ADR-056 — Account for resources across task scopes

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Scope** — Typed resource metrics, attribution across tasks and threads, runtime and native measurement boundaries, and evidence
- **Related decisions** — [Native ABI](019-bidirectional-native-library-abi.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Memory model](052-ownership-and-memory-model.md) · [Threads and coroutines](053-threads-coroutines-and-local-storage.md) · [Resource limits and policy](057-resource-limits-and-policy.md)
- **Design sources** — [RT-26 resource programme](../../research/runtime-and-systems/RT-26/RT-26-HIERARCHICAL-RESOURCE-ACCOUNTING-AND-ENFORCEMENT.md) · [Task switches](../../research/runtime-and-systems/RT-26/RT-26-TASK-SWITCH-ACCOUNTING-2026-11-25.md) · [Migrating CPU attribution](../../research/runtime-and-systems/RT-26/RT-26-MIGRATING-TASK-CPU-2026-11-24.md) · [Resource authority](../../research/runtime-and-systems/RT-26/RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md)

## Context

A worker can execute multiple coroutines. A coroutine can resume on another worker, delegate a blocking operation, or retain resources after a cancellation request. Process totals cannot assign that work to the correct task. Wall duration includes waiting. A native I/O result can describe a different quantity from storage or transport activity. The runtime needs explicit semantics for which events are counted and which entity owns each charge.

## Decision

### Metric identity and observations

Expose a versioned metric registry and typed runtime operations through LLMLang libraries. A metric identity commits to its unit, measurement boundary, quantity kind, and aggregation rule. A quantity includes its metric identity. Arithmetic and comparison require compatible units and scopes. Conversion between different meanings of bytes or time requires an explicitly defined conversion and its evidence.

| Public model | Required logical fields and constraints |
| --- | --- |
| Metric descriptor | Exact identity, name, unit, quantity kind (`cumulative`, `live`, or `sampled`), attribution and aggregation rule. Each identity has one canonical definition. |
| Attribution | A runtime task and owning scope where known, or an explicit worker, process, container, resource-owner, or unattributed scope. Task and scope references include a lifetime or generation sufficient to distinguish reuse. |
| Observation | Metric identity, attribution scope, observation interval or sampling instant, coverage, and availability. An available observation supplies a typed quantity, producer and guarantee class. An unavailable observation carries a reason such as unsupported target, denied permission, or missing provider. |
| Effect receipt | Exact invocation, owner/scope and metric, terminal disposition and known progress. A receipt records definite quantity or explicit uncertainty. An opaque operation may require separate native observations and may have no task-attributable receipt. |

Availability classes distinguish exact values for the declared boundary, bounded estimates with stated error, samples, and unavailable values. Coverage distinguishes full coverage of the declared domain from partial or unattributed work. If a subtree has an unknown contribution, its aggregate exposes the known subtotal and missing coverage. An unavailable measurement is not zero.

### Scope and ownership

Attach accounting identity to the runtime task and its admitted scope tree. A nested await retains that identity. Spawning creates a child identity in the selected scope. Delegated work retains the original requester and exact invocation. A runtime service can report independent overhead in its own scope or accept an explicit attributable invocation. A worker's TLS lookup may find the current context. Changes to user FLS cannot change authority or attribution.

Charge each event once to one originating owner in its metric. Expose a self total and, for additive metrics, a subtree total that includes every charged event in that scope once. Summing several inclusive totals would double count shared ancestry. For live resources, derive current occupancy from outstanding ownership and leases. Compute a subtree peak from its combined live occupancy over time. Peaks of separate children cannot be added as if simultaneous. Only combine observations from compatible sources and effective windows.

Resources may outlive their creating task. The ledger retains the resource's accounting owner or transfers charge to an admitted successor over one synchronized handoff. Holding several aliases does not multiply an owned allocation charge. Releasing an accounting owner requires explicit ownership transfer or terminal disposition. Detached or external work with no admitted transfer is unattributed at task scope and can still be reported at its observed OS scope.

### Attribution points and initial metrics

| Metric | Accounting point and initial coverage |
| --- | --- |
| CPU time | Sum same-thread CPU-clock deltas at the task execution boundaries defined below. Include task cleanup and each uniquely attributed delegated interval once. Waiting is separate wall time. Dispatcher overhead and uninstrumented worker work are separate worker totals. |
| Dispatch, suspension, and change of task owner | Count each defined logical event at the dispatcher. A task can yield and resume without an owner change. OS context switches, task dispatches and suspensions have separate descriptors. |
| Logical allocated, live, and peak bytes | Instrument the selected allocator and scope-specific runtime allocations. Record allocation ownership and allocator provenance through release; charge actual logical bytes once. Track stack reservations and committed stack pages as separate metrics where available. Separate virtual address range, allocator-retained capacity, and sampled resident or shared memory. |
| File and disk I/O | At a mediated read's terminal delivery, count exactly the logical bytes delivered by the API, including any delivered prefix in a partial or error result. Count mediated operations separately. Track file length, backing storage and native disk counters independently. Raw operations outside the adapter are outside that adapter's coverage. |
| Socket I/O | Count delivered bytes and, when observable, bytes dequeued from a transport queue separately. A truncated datagram can consume more bytes than the application received. Wire counters, retransmissions and kernel work use their own native scope. |
| Hardware and software events | Report exact provider, native measurement scope, availability, and relevant sampling or multiplexing information. A denied PMU request is unavailable. A separately selected thread CPU-time metric has its own units and guarantees. |

An execution interval starts after the active task context is installed and ends before the worker context is restored. Sample the executing thread's CPU clock at those boundaries. Use the same boundaries for stackless and stackful tasks, including intervals that run required task cleanup. Exclude dispatcher overhead, time parked or queued, and time the OS did not schedule the executing thread. Document unavoidable measurement overhead separately. A native synchronous call inside the interval contributes CPU without necessarily supplying per-operation memory or I/O attribution.

Measure delegated work on its executing worker and charge each uniquely identified interval to the initiating task and scope once through the matching invocation. Do not charge a segment again when it is already part of a task interval. The task-wide observation can include delegated CPU; an execution quantum charges only the fiber's own active interval, never the delegated worker's CPU. Reserve scheduling capacity and manage timeouts outside the observer. OS and deployment adapters declare what they can observe independently of the language scheduler. [Scoped metrics](../../research/runtime-and-systems/RT-26/RT-26-NATIVE-READ-ADMISSION-AND-RESOURCE-SYNTHESIS-2026-11-25.md) · [Allocator ownership](../../research/runtime-and-systems/RT-25/RT-25-COMPONENT-ALLOCATOR-OWNERSHIP-2026-11-25.md)

```mermaid
flowchart LR
    D["Task dispatch and cleanup intervals"] --> A["Task and scope attribution"]
    I["Mediated operation receipts"] --> A
    W["Delegated work with invocation identity"] --> A
    A --> L["Single-origin ledger"]
    L --> S["Self and subtree observations"]
    K["Native process and worker data"] --> N["Provider-scoped observations"]
```

### Interfaces and verification

The initial API exposes `resource.current_scope()`, `resource.observe(scope, metric)`, and read-only self or subtree snapshots. Access requires a scope capability with observation rights. Runtime adapters publish charge events through internal typed interfaces. User code and foreign callbacks cannot forge settlement receipts or task identity.

The native adapter supplies target-specific provider, supported scope, fidelity and coverage. Exact model or proof evidence must pin the metric semantics, provider, observation boundary, target and applicable assumptions. A process case supplies finite observation at the selected program boundary. It cannot establish general attribution or convert a physical measurement into a portable budget proof. Contracts may specify a resource effect, supported logical bound or required reporting mode. The verifier treats effects outside an admitted provider's model as unknown under the existing proof policy.

Scopes, counters and receipts are runtime state. This decision adds no SPG table or manifest field for live state. Gate any new language-level resource effect notation through the ordinary language version mechanism. Report runtime policy and observation data separately from the canonical body.

## Implementation order and acceptance

1. Reuse the dispatch, task identity, scopes and terminal receipts in the threads plan. Record paired intervals with a deterministic clock and compare task, worker and cleanup totals across both coroutine kinds.
2. Force migration between two workers. End the first clock slice before releasing that worker and begin the next on the receiving worker. An unrelated task running during the wait contributes nothing to the waiting task's CPU total. Repeat with a delegated blocking call and check single attribution.
3. Track one shared allocation with two references and one explicit transfer to a longer-lived owner. Verify live bytes, subtree peak and allocator-matched release. Compare the logical metric with an independent virtual/resident observation without equating the values.
4. Run a short read and a truncated datagram. Verify each logical receipt and the separate delivered/dequeued metrics. Have one port report partial coverage and one native metric report permission denied. Verify neither appears as a complete zero.
5. Validate hierarchy aggregation with sibling activity and child cleanup. Keep self and inclusive totals distinguishable. Use scoped experiments and report instrumentation cost and unobserved coverage before making a supported-target claim.

The first release requires exact task events and mediated logical read bytes. CPU-clock providers and the rest of the metric catalogue are independently gated by target coverage and validation; acceptance of this model does not certify a provider or a supported target. If a provider cannot supply a metric, report it as unavailable or partially covered as appropriate, never as a complete zero. A wall-time or CPU cancellation threshold supplies no hard interruption guarantee by itself.
