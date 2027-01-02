# RT-26 c3 • Ordinary read delivery authority

Development review of `f694e6169a311265a79992b59103e05efb8b8d98` for
[runtime-budget-settlement](../../research-management/registry/stage-5.json).
No new run, protocol or change to a criterion.

[Shared delivery](HOSTED-SHARED-DELIVERY-01/REPORT.md) established c2 for the
host owner. [Hosted attribution](HOSTED-ATTRIBUTION-01/REPORT.md) preserved
32 live cases and 27 rejected alterations. The next question is whether an
ordinary published read can keep a reservation after cancellation until a
specific owner claims or discards a completed result.

| Boundary | Source at the pin | Consequence |
| --- | --- | --- |
| Host | [run, enqueue and take](../../../draft/src/server/read_executor.rs#L54-L215) | A child account reserves before submission. An owned buffer and receipt travel to a separate host receiver, which can outlive child cancellation. |
| Scheduler | [builtin](../../../draft/src/server/builtin.rs#L1347) and [dynamic scopes](../../../draft/src/server/native_local_tasks.rs#L5370-L5378) | Ordinary scope selects false. Only the crate-private I/O scope selects true for blocking work. The [fixture identity helper](../../../draft/src/server/native_local_tasks.rs#L737-L741) is conditional. |
| Linux x86-64 package | [read](../../../draft/packages/stdlib/functions.json#L33) and [read_exact](../../../draft/packages/stdlib/functions.json#L51) | The raw syscall writes directly into the borrowed destination. The compound operation repeats that read and tracks progress. Neither supplies a host claim or discard receipt. |

The [earlier census](EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md)
identified the direct syscall and the missing admission path. The
[managed fixture](RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md) discarded a
partial result under its own delivery rules. The production decision
left open is when the caller can observe a prefix in its own destination.
For example, if a later read fails after an earlier read filled part of
the slice, dropping a completion message cannot undo that write. This
is a design constraint. No cancellation race was measured here.

A descriptor capability permits access to the file. It does not identify
a budget grant, a delegated invocation or a surviving delivery owner.
In particular, applying host discard after a direct write into caller
memory would assume that no prefix was delivered. A cancellation
acknowledgment cannot establish that fact under
[ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md#L44-L51).

Defer the service trial until an admitted package provider binds the live
grant and task lifetime before starting the read, defines when a prefix
becomes visible and identifies who can settle it after cancellation.
The provider must preserve exclusive access through completion. A trusted
owner that survives child cancellation must retain the hold until a
one-shot receipt binds the grant generation, scope lifetime, invocation
and delivered count, including partial progress. A discard can release
the full hold only with evidence of zero delivery. The owner could
stage bytes privately until claim or account for a visible prefix at
handoff. Neither policy is selected here.

Under accepted [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md#L38-L49),
join worker and delegated intervals to that initiating task and scope
once. Separate logical delivery from physical activity. Accepted
[ADR-057](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/057-resource-limits-and-policy.md#L17-L28)
requires explicit provider coverage for strict admission. Keep raw syscall semantics intact. Once the
route exists, independently compare descriptor consumption and visible
prefix with its exact settlement across cancellation. Reject duplicate
and wrong-owner claims. Record unsupported transport, virtual, resident
and CPU bounds as unavailable. The host stream measurements do not
supply those bounds for the ordinary package.
