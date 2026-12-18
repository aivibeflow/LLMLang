# Implementation plan for TLA+ scheduler verification

**Architecture boundary:** [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) permits optional TLA+ temporal/model-checking tools, including JVM-based tools, but they must not be a required dependency of the core verification pipeline. A requested property without an eligible route remains unresolved under its publication policy; the model must preserve correspondence to LLMLang-owned semantics.

**Status:** Planned; implementation and evidence pending  
**First task:** [0012 — Task queue with cancellation](examples/0012-scheduler-cancellation.md)  
**Runtime dependencies:** [T08 scheduler](plan-threads.md#t08-implement-the-common-scheduler-and-local-executor)
and [T10 cancellation and cleanup](plan-threads.md#t10-implement-scopes-waits-and-cancellation)
for concrete claims. Report results alongside the
[T15 evidence gate](plan-threads.md#t15-integrate-concurrency-evidence-and-define-the-release-gate).

[ADR-018](draft/adr/018-formal-verification-backends.md) treats TLA+ as a
candidate for concurrent protocols and progress. This plan evaluates that
route; it adopts neither a production TLA+ backend nor new LLMLang syntax.
Use [ADR-052](draft/adr/052-ownership-and-memory-model.md) for visibility
and publication, [ADR-053](draft/adr/053-threads-coroutines-and-local-storage.md)
for runtime semantics, and [ADR-054](draft/adr/054-structure-operations-and-object-behavior.md)
for structure and domain contracts. Start with synchronous transitions at
scheduler boundaries. Do not assume the proposed coroutine integration of
structure contracts is accepted.

The [RT-10 wait study](research/runtime-and-systems/RT-10/RT-10-WAIT-PREDICATES-AND-CANCELLATION-2026-11-25.md)
supplies race scenarios. The [RT-33 adapter study](research/formal-verification/RT-33/RT-33-TEMPORAL-ADAPTERS-2026-11-25.md)
supplies bounded evidence about TLC and Apalache adapters, not evidence
about the scheduler.

```mermaid
flowchart LR
    C["SPG structure, domain and operation contracts"] --> M["TLA+ transitions and properties"]
    M --> T["TLC with exact bounds and fairness"]
    C --> V["Local obligations on operation bodies"]
    R["Runtime and publication boundaries"] --> V
    R --> P["Concrete-to-model correspondence"]
    M --> P
    T --> E["Scoped evidence and witnesses"]
    V --> E
    P --> E
```

A TLC verdict is evidence about the selected finite model. A source
claim also needs evidence that concrete transitions and observations match
the model, and that assumptions used for progress hold for the admitted
execution profile.

## TLA-01. Specify boundaries and contracts

**Depends on:** accepted scheduler and state-contract rules.  
Map the task requirements to a `Task` structure contract, a scheduler
domain contract over tasks, queue entries and execution rights, and
operation contracts for admit, claim, cancel, arm wait, wake, commit park
and settle. Define the observation boundary for each transition and the
effect on unrelated tasks. Make cancellation request distinct from
the cancellation exit. Require completed cleanup before either normal
or cancelled settlement becomes visible. A normal return may win after
a request if execution has yet to take the cancellation exit.

**Exit:** A requirement-to-rule table distinguishes local invariants,
cross-object invariants, transition rules and temporal claims. No rule
silently adds a language-wide fairness guarantee. If existing contract
forms cannot express a required rule, document the gap before inventing
syntax or claiming adoption.

## TLA-02. Build and challenge a finite reference model

**Depends on:** TLA-01.  
Model `Runnable`, `Running`, `Waiting` and terminal states with a
separate cancellation request, wait generation and pending wake. Track
the body or cleanup phase independently. Cleanup can park and resume
without running the body again. Recheck readiness after a wake. Use a
small complete configuration with at least two task identities, two
claimer actors, and enough wait identities to deliver one stale wake.
Keep safety checks independent of fairness. For progress, record the
exact per-action scheduling and external-delivery assumptions, and bound
task work and cleanup or require their progress explicitly. Global
scheduler fairness alone must not be used to infer that a particular
task gets a turn. Check that the assumptions admit successful and
cancelled workflows rather than ruling out meaningful paths.

**Exit:** TLC checks the selected safety properties and conditional
eventual settlement in the named finite configuration. Removing the
relevant progress assumption permits a nonsettling cycle. Separate
fault variants for double claim, lost wake and duplicate settlement
give the expected violations. Save the model, configuration, commands,
tool versions and checked witness traces.

## TLA-03. Derive and validate model input from typed contracts

**Depends on:** TLA-01 and the reference model in TLA-02.  
Use the handwritten model as a comparison oracle only. Project the
supported typed SPG state variables, guards, updates and invariants into
TLA+. Add explicitly reviewed temporal properties, environment actions
and fairness in the model configuration; do not infer them from state
predicates. Refuse unrepresentable effects, unknown operations, or
unsupported state without dropping them. Compare enabled transitions,
observable successor sets and witness traces against an independently
checked enumeration or the reference oracle on the same finite domain.

**Exit:** A relevant contract change changes generated input and evidence
identity. A missing transition or altered guard is caught by a negative
control. The generator is deterministic and refuses unsupported profiles.

## TLA-04. Verify concrete operations and their abstraction

**Depends on:** TLA-01, TLA-03, the T08 handoff protocol and the T10
cancellation and cleanup path on the T09 stackless executor. The finite
model in TLA-02 can run before the runtime is ready.

Verify that each operation's concrete body preserves its applicable
contracts using an eligible LLMLang proof route. Define a mapping from
the concrete queue, task control block and wait records to observable
model state. Show that initialization maps to an initial state and each
concrete visible step maps to an admitted transition; hidden steps may
map to no state change only if they cannot expose an intermediate
violation. In particular, show that the queue/right handoff and
terminal publication are observed atomically at the declared boundary.
Compare controlled native traces at the relevant publication points.
For source-level progress, discharge or expose the scheduling and
environment assumptions and rule out concrete infinite activity hidden
as model stuttering when it would invalidate the claim.

**Exit:** The checked correspondence covers the claimed target and
profile, or the result explicitly stays model-only or conditional.
Observed trace agreement alone is not a general refinement proof.
Drive cancellation before first dispatch, a normal return racing a
request, and a cancellation exit followed by cleanup that waits. During
that wait, repeat the request and deliver a delayed wake from the body.
Check that the stale generation cannot complete the new wait. Deliver
the matching readiness event and require one cleanup completion, one
terminal publication in that order, and no body re-entry. Reject a
variant that publishes while cleanup is still parked. Bind the traces
to the task, wait generation, phase and execution right.

## TLA-05. Integrate the example and evidence gate

**Depends on:** TLA-02 through TLA-04. Use T15's evidence categories.
T15 can close independently of this candidate route.

Package the example as SPG with the runtime bindings and replay the
task's positive and negative scenarios. Bind receipts to the exact SPG
subject, model, translator and checker versions, model configuration,
properties and assumptions, target, runtime contracts and witness-check
result. Distinguish finite-model success, conditional source results,
checked source claims and unsupported cases. Reuse evidence only after
checking applicability to the exact inputs.

**Exit:** A fresh checkout can reproduce the example, native tests and
verification results. Changes to a transition, wait policy, target or
fairness assumption cannot silently reuse stale evidence. An absent
required source proof is not replaced by a green TLC run.
Where the runtime uses the adopting import profile, apply the
[shared dependency replacement regression](plan-dafny.md#shared-dependency-replacement-regression)
to a scheduler provider. Hold the model and fairness fixed and change
the transitive runtime implementation under an unchanged direct version.
Revalidate the concrete correspondence and the affected body proofs.
An applicable finite-model result can survive this change on its own.

## Scope of the first result

Keep specialized local proof routes for operation bodies. A standalone
TLA+ model is the fastest route to finding protocol mistakes, but it can
drift from code; the typed projection and correspondence check address
that limitation. The first milestone does not claim unbounded safety or
liveness. Decide whether to admit the candidate backend for broader use
only after reviewing coverage, diagnostic value and evidence quality.

## Task register

| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| TLA-01 | planned | - | 026, 052, 053, 054 | scheduler 0012 | Map requirements to transitions and observations | Reject settlement before cleanup | - | Identify inexpressible contract rules |
| TLA-02 | planned | TLA-01 | 018, 053 | finite TLC model | Check safety and conditional settlement | Expose nonsettlement without dispatch progress | - | Replay fault traces and fairness controls |
| TLA-03 | planned | TLA-01, TLA-02 | 018, 039, 054 | typed SPG projection | Match enabled transitions and successors | Detect a missing transition | - | Validate deterministic model generation |
| TLA-04 | planned | TLA-01, TLA-03, T08, T10 | 018, 052, 053, 054 | stackless cancellation | Check concrete handoff and cleanup correspondence | Reject publication during parked cleanup | - | Replay repeated cancellation and stale wake |
| TLA-05 | planned | TLA-02, TLA-03, TLA-04 | 018, 069, 073, 075 | scheduler evidence | Replay model, native and source results | Reject stale runtime correspondence | - | Report scope alongside T15 |
