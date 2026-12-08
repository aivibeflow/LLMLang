# ADR-057 — Enforce hierarchical resource limits and policies

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Scope** — Resource authority, hierarchical admission and settlement, delegation, live limits, throttling, deadlines, and limit handlers
- **Related decisions** — [Native primitive contracts](040-native-primitive-contracts.md) · [Memory model](052-ownership-and-memory-model.md) · [Threads and coroutines](053-threads-coroutines-and-local-storage.md) · [Resource accounting](056-resource-accounting-and-attribution.md)
- **Design sources** — [RT-26 reservation](../../research/runtime-and-systems/RT-26/RT-26-COOPERATIVE-BUDGET-RESERVATION.md) · [Cancellation settlement](../../research/runtime-and-systems/RT-26/RT-26-CANCELLATION-ACCOUNTING.md) · [Delegated quota](../../research/runtime-and-systems/RT-26/RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md) · [Timer refill](../../research/runtime-and-systems/RT-26/RT-26-TIMER-REFILL-2026-11-25.md) · [Limit handlers](../../research/runtime-and-systems/RT-26/RT-26-LIMIT-HANDLER-SETTLEMENT-2026-11-25.md) · [Durable outcomes](../../research/runtime-and-systems/RT-26/RT-26-DURABLE-LIMIT-HANDLERS-2026-11-25.md)

## Context

Several tasks may consume one parent budget. Checking a balance and spending it in separate steps lets siblings overcommit. A cancelled syscall may still have consumed data. A limit handler can respond after its original scope or remaining capacity has changed. These cases require admission with shared synchronization, typed settlement, and authority checks at the point of action.

## Decision

### Authority and guarantee classes

The host or supervisor grants an unforgeable capability for a metric, scope, effect domain, provider, ceiling and allowed actions. An LLMLang program can request a scope or a tighter ceiling. The granting authority can restrict the result further. Moving a capability follows ordinary ownership rules. Delegation narrows or partitions authority and cannot widen the domain, budget, actions, or lifetime. Revocation closes new admissions while existing reservations retain their settlement rights.

A grant request specifies the requested enforcement class and any explicitly allowed fallback. Its result is one of granted, explicitly weaker fallback, denied, or unsupported. A supported grant reports the effective scope, metric, ceiling, accounting unit, coverage and enforcement point. The runtime preserves the provider and authority generation at admission and rechecks them before applying a delayed policy action.

| Guarantee | Boundary |
| --- | --- |
| Strict admission | A mediated effect cannot start until its known upper bound is reserved. The broker guarantees that its admitted operations stay within their declared maximum. An unknown bound or a provider without required coverage cannot satisfy the grant. |
| Bounded overshoot | Supply an explicit validated maximum excess and detection latency where claimed, including concurrent work and the longest unchecked interval. A configuration lacking those premises cannot claim a numeric bound. |
| Cooperative observation and action | Observe the limit at defined points and request a policy action. A task or native call can continue between points. Report any unknown bound as such. |
| Native hard enforcement | A validated OS or deployment provider enforces a stated limit at its own scope. The capability covers that scope. A process limit does not create a per-coroutine guarantee. |

The raw kernel interface retains its raw semantics. A metered operation must pass through an admitted provider or an external isolation boundary. Libraries cannot promise a strict cap over arbitrary native code that can bypass the broker. CPU consumed between dispatch boundaries supports a cooperative threshold. Native CPU, address-space and cgroup controls advertise their actual scopes and guarantees. [Authority and native limits](../../research/runtime-and-systems/RT-26/RT-26-RESOURCE-AUTHORITY-BOUNDARY-2026-11-25.md) · [CPU timer scope](../../research/runtime-and-systems/RT-26/RT-26-CPU-TIMER-SCOPE-2026-11-25.md)

### Limit kinds and time

| Kind | Definition |
| --- | --- |
| Cumulative budget | Over one scope lifetime, or one explicit fixed window, limit the sum of committed use and outstanding reservations. Use a monotonic clock and half-open windows. An invocation is bound to its admission window at each scope. Late settlement updates that window. Keep unsettled window records until disposition is known. This measures work admitted in the window. |
| Live resource limit | Bound outstanding held capacity plus occupied capacity. Settlement turns a reservation into an owned lease. A lease stays charged until release or an admitted transfer. Memory and open-handle limits require separate units. |
| Concurrency limit | A live resource limit whose lease represents an admitted task or operation. Define whether queued work counts as a separate metric. Completion and required cleanup precede lease release. An executor's execution permit is separate: it covers one dispatch interval and can return at a safe handoff while the task or operation lease remains held. |
| Rate limit | A token bucket with explicit units per period, positive period, burst capacity and initial fill. At an admission boundary, advance by all elapsed periods, saturate at the burst cap, and debit accepted units from the leaf and relevant ancestors together. A delayed timer wake prompts re-evaluation. In the initial rate contract tokens pay for the admitted maximum at admission and are never refunded. Actual consumption is settled independently in the accounting ledger. |
| Deadline or wait timeout | An absolute monotonic instant. Admission verifies it before granting new work. A wait timeout ends that wait without settling the effect. Interrupting or cancelling an already running effect uses its separate contract. |

Refill uses elapsed monotonic periods from a fixed origin. Use checked or saturating arithmetic as appropriate so overflow cannot mint credit. Waiters recheck eligibility after notification and after relevant time boundaries. Each limiter declares its queue policy. The initial broker promises no universal fairness. Shrinking a limit within a window is refused if it would fall below irrevocable spent and reserved capacity. An authorized operator can close further admissions immediately.

### Reservations, leases, and settlement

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

### Shared and delegated capacity

A shared child has a local ceiling and competes against shared capacity at ancestors with no portion set aside. A delegated child has a reserved partition. At delegation, debit the corresponding parent capacity as one partition. Inside the partition, deduct child and further descendant usage locally. Ancestors already covering the partition must not also apply a second enforcement debit for its contents. They can still report actual child usage using accounting receipts.

Freeze new work in the delegated subtree before reclaiming its capacity. Return only the definitely unused portion. Outstanding requests and live leases remain reserved until matched disposition. Confirmed cumulative spend stays charged for the issuing window. On finalization transfer that spend to the enclosing ledger and retire the partition atomically. A retry of reclamation cannot free capacity twice. Do not reuse a revoked generation for a new delegation. Live ownership can end only through release or a checked transfer. The initial implementation supports one parent per scope and static partitions for cumulative or live limits. Rate policies use shared admission on the configured path. [Delegated quota proof and controls](../../research/runtime-and-systems/RT-26/RT-26-DELEGATED-QUOTA-RECLAMATION-2026-11-25.md)

### Limit handlers and throttling

A handler receives a typed event with a unique event and invocation identity, scope and authority generations, metric and guarantee, requested amount, observed held and spent values, soft and hard ceilings, reason, and deadline. Values are an observation at one point. Only the broker grants capacity under current state. The handler executes outside ledger locks, with a separate bounded allowance and deadline. Its own exhaustion produces a deterministic failure without another resource event.

| Handler outcome | Broker action |
| --- | --- |
| Continue or reduce | Recheck current scope, cancellation, authority, deadline, provider and all limits under the admission lock. Reduction supplies a smaller request. The effect can start only after a fresh successful admission. |
| Throttle or pause | Record the action and a retry condition or an explicit resumption requirement. No new hold is granted by the action. A queued waiter rechecks all inputs when it becomes eligible. |
| Deny or cancel | Reject the request or close the authorized scope and request cooperative cancellation. Preserve existing held resources until exact settlement. |
| Escalate | Send the event to an authorized supervisor. A decision from that supervisor goes through the same checks and cannot exceed host authority. |
| Failure, expiry, or stale decision | Return a typed refusal. A different action for an already applied event conflicts. Identical replay returns the recorded outcome without another debit. |

Reserve a soft notification threshold separately from the hard cap. A policy can permit a request across the soft threshold when admission under the hard cap still succeeds. It cannot waive a hard limit. Record the applied decision and any new reservation together. For a durable deployment, persist the event decision, hold and receipt consistently. On restart recover held or completed state before reopening admission. A journal records ledger decisions. It cannot by itself prove whether an unrelated external effect executed, so uncertain effects retain their holds pending authoritative reconciliation.

### APIs and placement

Expose typed library APIs for requesting and entering resource scopes, budget delegation and revocation, observation, and policies. General consumers request a metered operation through a library. The trusted provider owns the internal reservation and settlement interfaces. Illustrative callable surface:

```text
resource.request_scope(parent, requested_limits, fallback_policy) -> ScopeGrantResult
resource.delegate(scope, request)                                -> Result<DelegatedGrant, LimitError>
resource.reclaim(grant)                                          -> Result<Reclamation, LimitError>
resource.observe(scope, metric)                                  -> Observation
io.read_with_budget(scope, descriptor, buffer)                  -> Result<ByteCount, ReadError>
```

The executor supplies task identity, dispatch boundaries, cooperative wait and cancellation. The ledger, policy adapters, timers and handlers can be libraries, using trusted runtime or OS operations only at the applicable boundary. Compile-time contracts may require a grant or name a mediated effect and its bound. A verified logical budget does not prove real-time progress, physical usage or native coverage. Runtime ledger data and provider receipts do not add package schema fields.

## Implementation order and acceptance

1. **Logical read budget.** Give two child tasks a shared parent cap of five logical bytes. Reserve three for the first. Deny the second request for three while the first is held. An exact terminal result delivering two bytes charges two, frees one unit of the reservation, and makes three available. Repeat with delivered prefixes on success and error, cancellation before and after the provider starts, and concurrent admission. Cancel one child and verify that siblings remain eligible to admit work, subject to still-held holds. Delayed and duplicate receipts cannot double-charge, release spent bytes or settle another invocation.
2. **Live resources and delegation.** Revoke a partition with spent, held and free capacity. Only the known free amount returns immediately. Verify terminal settlement, duplicate reclaim, two-scope lease transfer, failed acquisition, and cleanup ordering. Model-check the ledger invariants with the independent bounded corpora before testing the native runtime.
3. **Rate, deadline and handlers.** Use an injectable clock for missed ticks, exact period boundaries, saturation, competing siblings, wait timeout and post-window settlement. Race a handler's continue decision against another admission, scope cancellation, generation replacement and duplicate delivery. Exhibit explicit refusal on timeout, failure or unavailable authority, without new capacity.
4. **Provider claims.** Compare the precise logical limits with separate physical or process-level measurements. Run hard-request rejection when the provider only offers a cooperative threshold. Test explicit fallback and verified target capability for each claimed adapter. Publish units, scope, overshoot bounds or unknown status, and overhead.
5. **Durability where enabled.** Fail and recover before admission, after writing the hold, after external work with no receipt, and after recording the terminal receipt. Verify exactly-once ledger transitions, no automatic replay of uncertain native effects, and scope/window identity on late settlement.

The first production slice is the strict mediated logical read budget at the existing task and invocation boundaries. Broader limits, rate control, resource-specific native enforcement and durable policy need independent implementation evidence for each supported configuration. Acceptance of this model does not certify providers or add any package schema.
