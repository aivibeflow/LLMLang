# ADR-056 — Resource attribution, limits and enforcement

- **Status** — Accepted design
- **Source decisions** — [ADR-056](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/056-resource-accounting-and-attribution.md) · [ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md)
- **Scope** — Resource measurement, attribution, hierarchical limits, and settlement.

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

## Hierarchical resource policy

### Decision

#### Authority and guarantee classes

The host or supervisor grants an unforgeable capability for a metric, scope, effect domain, provider, ceiling and allowed actions. An LLMLang program can request a scope or a tighter ceiling. The granting authority can restrict the result further. Moving a capability follows ordinary ownership rules. Delegation narrows or partitions authority and cannot widen the domain, budget, actions, or lifetime. Revocation closes new admissions while existing reservations retain their settlement rights.

A grant request specifies the requested enforcement class and any explicitly allowed fallback. Its result is one of granted, explicitly weaker fallback, denied, or unsupported. A supported grant reports the effective scope, metric, ceiling, accounting unit, coverage and enforcement point. The runtime preserves the provider and authority generation at admission and rechecks them before applying a delayed policy action.

| Guarantee | Boundary |
| --- | --- |
| Strict admission | A mediated effect cannot start until its known upper bound is reserved. The broker guarantees that its admitted operations stay within their declared maximum. An unknown bound or a provider without required coverage cannot satisfy the grant. |
| Bounded overshoot | Supply an explicit validated maximum excess and detection latency where claimed, including concurrent work and the longest unchecked interval. A configuration lacking those premises cannot claim a numeric bound. |
| Cooperative observation and action | Observe the limit at defined points and request a policy action. A task or native call can continue between points. Report any unknown bound as such. |
| Native hard enforcement | A validated OS or deployment provider enforces a stated limit at its own scope. The capability covers that scope. A process limit does not create a per-coroutine guarantee. |

The raw kernel interface retains its raw semantics. A metered operation must pass through an admitted provider or an external isolation boundary. Libraries cannot promise a strict cap over arbitrary native code that can bypass the broker. CPU consumed between dispatch boundaries supports a cooperative threshold. Native CPU, address-space and cgroup controls advertise their actual scopes and guarantees. [Authority and native limits](../../research/runtime-and-systems/RT-26/RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md) · [CPU timer scope](../../research/runtime-and-systems/RT-26/RT-26-CPU-TIMER-SCOPE-2026-11-25.md)

#### Limit kinds and time

| Kind | Definition |
| --- | --- |
| Cumulative budget | Over one scope lifetime, or one explicit fixed window, limit the sum of committed use and outstanding reservations. Use a monotonic clock and half-open windows. An invocation is bound to its admission window at each scope. Late settlement updates that window. Keep unsettled window records until disposition is known. This measures work admitted in the window. |
| Live resource limit | Bound outstanding held capacity plus occupied capacity. Settlement turns a reservation into an owned lease. A lease stays charged until release or an admitted transfer. Memory and open-handle limits require separate units. |
| Concurrency limit | A live resource limit whose lease represents an admitted task or operation. Define whether queued work counts as a separate metric. Completion and required cleanup precede lease release. An executor's execution permit is separate: it covers one dispatch interval and can return at a safe handoff while the task or operation lease remains held. |
| Rate limit | A token bucket with explicit units per period, positive period, burst capacity and initial fill. At an admission boundary, advance by all elapsed periods, saturate at the burst cap, and debit accepted units from the leaf and relevant ancestors together. A delayed timer wake prompts re-evaluation. In the initial rate contract tokens pay for the admitted maximum at admission and are never refunded. Actual consumption is settled independently in the accounting ledger. |
| Deadline or wait timeout | An absolute monotonic instant. Admission verifies it before granting new work. A wait timeout ends that wait without settling the effect. Interrupting or cancelling an already running effect uses its separate contract. |

Refill uses elapsed monotonic periods from a fixed origin. Use checked or saturating arithmetic as appropriate so overflow cannot mint credit. Waiters recheck eligibility after notification and after relevant time boundaries. Each limiter declares its queue policy. The initial broker promises no universal fairness. Shrinking a limit within a window is refused if it would fall below irrevocable spent and reserved capacity. An authorized operator can close further admissions immediately.

#### Reservations, leases, and settlement

Use the task and scope identities from ADR-053 and the metric registry from the accounting decision. A reservation key binds the grant generation, scope lifetime, exact invocation, metric and issued window. An immutable request binds that key to its maximum amount and effect provider. A retry for a recorded key and same request returns its existing outcome without repeating the effect. A request that changes the amount or provider needs a fresh key. Conflicts and stale receipts are explicit errors.

1. Under one logical synchronization point, check the scope state, authority and applicable ceilings at the leaf and every affected ancestor. Include outstanding reservations in the capacity check. Either reserve the whole path before work can start or leave it unchanged. Start with a serialized ledger. Any finer-grained design must show equivalent visibility.
2. The trusted provider executes the admitted effect with the reserved maximum. The ledger transfers the start right once from a held reservation to a running invocation. Mark it running before offering the right to the provider. A duplicate request observes pending or completed state and receives no start right. An authorized scope cancellation closes only the affected scope and its descendants to new work and may ask their providers to stop. A task-level cancellation request does not close its parent scope or other children to admission. Acknowledgment does not settle a started effect.
3. A matching terminal receipt replaces the hold with definite cumulative spend or an occupied lease and releases the unused remainder. An operation proven never to have started can release its entire hold. A timeout, lost response, or mismatched receipt leaves unsettled capacity held. Actual usage outside the reserved maximum is a provider contract violation. Record it as such and stop relying on that provider's strict guarantee.
4. Releasing a live lease returns capacity once. A transfer checks the receiving scope and commits charge movement atomically with the ownership transfer. Failure leaves the old owner and charge in place. Cleanup and late completion retain owner identity until their resource dispositions are known.

For the initial strict mediated read budget, the provider reserves the maximum number of bytes the API may deliver from the invocation, atomically at the scope and all applicable ancestors before the read starts. The charge is the number of logical bytes the API actually delivers to its caller, including a delivered prefix in a partial result or an error result with defined partial progress. Physical I/O, bytes buffered internally but not delivered, and transport bytes discarded outside the delivered prefix are not charges for this metric. Refund only the difference between the reserved maximum and the exact delivered count after the matching terminal receipt is recorded. Mere cancellation, timeout, or uncertain delivery never authorizes a refund; zero requires exact evidence of no delivery.

For cumulative budgets, cumulative confirmed spend plus outstanding holds plus outstanding delegated capacity at a scope cannot exceed its ceiling. For a live limit, use occupied capacity in place of cumulative confirmed spend. Run independent cumulative and live checks when both apply. The transaction covers all metrics requested by the operation or grants none. Observability of inclusive use does not create another debit.

```mermaid
flowchart LR
    R["Typed request"] --> C{"Authority and capacity on every affected scope"}
    C -->|deny| F["No reservation or effect"]
    C -->|grant| H["Outstanding hold"]
    H --> P["Provider executes within admitted maximum"]
    P --> S["Matching terminal receipt"]
    S --> M["Commit spend or live lease"]
    S --> U["Release confirmed unused capacity"]
```

#### Shared and delegated capacity

A shared child has a local ceiling and competes against shared capacity at ancestors with no portion set aside. A delegated child has a reserved partition. At delegation, debit the corresponding parent capacity as one partition. Inside the partition, deduct child and further descendant usage locally. Ancestors already covering the partition must not also apply a second enforcement debit for its contents. They can still report actual child usage using accounting receipts.

Freeze new work in the delegated subtree before reclaiming its capacity. Return only the definitely unused portion. Outstanding requests and live leases remain reserved until matched disposition. Confirmed cumulative spend stays charged for the issuing window. On finalization transfer that spend to the enclosing ledger and retire the partition atomically. A retry of reclamation cannot free capacity twice. Do not reuse a revoked generation for a new delegation. Live ownership can end only through release or a checked transfer. The initial implementation supports one parent per scope and static partitions for cumulative or live limits. Rate policies use shared admission on the configured path. [Delegated quota proof and controls](../../research/runtime-and-systems/RT-26/RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md)

#### Limit handlers and throttling

A handler receives a typed event with a unique event and invocation identity, scope and authority generations, metric and guarantee, requested amount, observed held and spent values, soft and hard ceilings, reason, and deadline. Values are an observation at one point. Only the broker grants capacity under current state. The handler executes outside ledger locks, with a separate bounded allowance and deadline. Its own exhaustion produces a deterministic failure without another resource event.

| Handler outcome | Broker action |
| --- | --- |
| Continue or reduce | Recheck current scope, cancellation, authority, deadline, provider and all limits under the admission lock. Reduction supplies a smaller request. The effect can start only after a fresh successful admission. |
| Throttle or pause | Record the action and a retry condition or an explicit resumption requirement. No new hold is granted by the action. A queued waiter rechecks all inputs when it becomes eligible. |
| Deny or cancel | Reject the request or close the authorized scope and request cooperative cancellation. Preserve existing held resources until exact settlement. |
| Escalate | Send the event to an authorized supervisor. A decision from that supervisor goes through the same checks and cannot exceed host authority. |
| Failure, expiry, or stale decision | Return a typed refusal. A different action for an already applied event conflicts. Identical replay returns the recorded outcome without another debit. |

Reserve a soft notification threshold separately from the hard cap. A policy can permit a request across the soft threshold when admission under the hard cap still succeeds. It cannot waive a hard limit. Record the applied decision and any new reservation together. For a durable deployment, persist the event decision, hold and receipt consistently. On restart recover held or completed state before reopening admission. A journal records ledger decisions. It cannot by itself prove whether an unrelated external effect executed, so uncertain effects retain their holds pending authoritative reconciliation.

#### APIs and placement

Expose typed library APIs for requesting and entering resource scopes, budget delegation and revocation, observation, and policies. General consumers request a metered operation through a library. The trusted provider owns the internal reservation and settlement interfaces. Illustrative callable surface:

```text
resource.request_scope(parent, requested_limits, fallback_policy) -> ScopeGrantResult
resource.delegate(scope, request)                                -> Result<DelegatedGrant, LimitError>
resource.reclaim(grant)                                          -> Result<Reclamation, LimitError>
resource.observe(scope, metric)                                  -> Observation
io.read_with_budget(scope, descriptor, buffer)                  -> Result<ByteCount, ReadError>
```

The executor supplies task identity, dispatch boundaries, cooperative wait and cancellation. The ledger, policy adapters, timers and handlers can be libraries, using trusted runtime or OS operations only at the applicable boundary. Compile-time contracts may require a grant or name a mediated effect and its bound. A verified logical budget does not prove real-time progress, physical usage or native coverage. Runtime ledger data and provider receipts do not add package schema fields.

### Implementation order and acceptance

1. **Logical read budget.** Give two child tasks a shared parent cap of five logical bytes. Reserve three for the first. Deny the second request for three while the first is held. An exact terminal result delivering two bytes charges two, frees one unit of the reservation, and makes three available. Repeat with delivered prefixes on success and error, cancellation before and after the provider starts, and concurrent admission. Cancel one child and verify that siblings remain eligible to admit work, subject to still-held holds. Delayed and duplicate receipts cannot double-charge, release spent bytes or settle another invocation.
2. **Live resources and delegation.** Revoke a partition with spent, held and free capacity. Only the known free amount returns immediately. Verify terminal settlement, duplicate reclaim, two-scope lease transfer, failed acquisition, and cleanup ordering. Model-check the ledger invariants with the independent bounded corpora before testing the native runtime.
3. **Rate, deadline and handlers.** Use an injectable clock for missed ticks, exact period boundaries, saturation, competing siblings, wait timeout and post-window settlement. Race a handler's continue decision against another admission, scope cancellation, generation replacement and duplicate delivery. Exhibit explicit refusal on timeout, failure or unavailable authority, without new capacity.
4. **Provider claims.** Compare the precise logical limits with separate physical or process-level measurements. Run hard-request rejection when the provider only offers a cooperative threshold. Test explicit fallback and verified target capability for each claimed adapter. Publish units, scope, overshoot bounds or unknown status, and overhead.
5. **Durability where enabled.** Fail and recover before admission, after writing the hold, after external work with no receipt, and after recording the terminal receipt. Verify exactly-once ledger transitions, no automatic replay of uncertain native effects, and scope/window identity on late settlement.

The first production slice is the strict mediated logical read budget at the existing task and invocation boundaries. Broader limits, rate control, resource-specific native enforcement and durable policy need independent implementation evidence for each supported configuration. Acceptance of this model does not certify providers or add any package schema.
