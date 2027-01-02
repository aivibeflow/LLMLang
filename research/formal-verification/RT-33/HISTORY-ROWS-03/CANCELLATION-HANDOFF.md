# Workspace preview cancellation · compiler owner handoff

**Missing on both inspected heads.** Static review on 2026-12-27 UTC,
[RT-33 c3](../../../research-management/registry/stage-2.json) open.
[HISTORY-ROWS-03](REPORT.md) observed recovery from budget refusal.
No cancellation experiment was run. The contract below is a proposal for
the owner of the daemon, verifier and MCP client.

## Current call boundaries

| Boundary | [#1106 at 4fa78104](https://github.com/aivibeflow/LLMLang/commit/4fa78104b323c919757658fd5269a3a91cf33c0b) | [#1069 at 9a43a449](https://github.com/aivibeflow/LLMLang/commit/9a43a44982f56907b78338443c9b4a064a9f0382) |
| --- | --- | --- |
| HTTP handler → blocking service | [lock before dispatch](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/http.rs#L370-L382), [session and reply](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/http.rs#L497-L535) | [same ownership through run_blocking_request](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/http.rs#L373-L398), [session and reply](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/http.rs#L512-L550) |
| Adapter request → tools/call → Server.call | [notifications and request ID](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/main.rs#L181-L214), [tool call](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/main.rs#L249-L263) | [notifications and request ID](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/main.rs#L244-L277), [tool call](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/main.rs#L314-L328) |
| Preview → verification → publication | [preflight, meter, required proof, record and store](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/lib.rs#L459-L495) | [selection, fresh and ordinary routes](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/lib.rs#L948-L1004), [live publication](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/live_publication.rs#L182) |
| Sequence candidate loop | [solve and reserve_history](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/sequence_proof.rs#L2894-L2936) | [solve_selected with multiple certificate formats](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/sequence_proof.rs#L3368-L3422) |
| Mandatory commit verification | [verify_revision](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/src/server/lib.rs#L2508-L2521) | [verify_revision and frame checks](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/lib.rs#L5234-L5255) |

Both handlers take the same exclusive service lock for ordinary POSTs,
including notifications. A second POST queues behind the target. The adapter
only acts on notifications/initialized in the ID-less branch. HTTP 202 for
an ignored notification says nothing about the target. The request ID is
used for the reply and never reaches the verifier. Disconnect leaves the
blocking job in control. Neither path exposes terminal interruption.

[Local callback polling](https://github.com/aivibeflow/LLMLang/blob/4fa78104b323c919757658fd5269a3a91cf33c0b/draft/build/server/boolean_replay.py#L51-L88)
can suppress a local verdict after a completed preview. The separate
[boolean_session cursor](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/main.rs#L1143-L1148) has no workspace admission.
The [#1069 pin](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/src/server/boolean_requirement.rs#L6-L16) lacks #1106's optional
query and aggregate limit. Do not assume the registered client is portable
to that head. A client-only adapter cannot interrupt either server.

## Proposed owner change

Initially advertise an opt-in capability for ordinary verify_workspace
only. Keep commit_workspace and force_fresh outside it, including skip_update
and revision-zero persist_fresh. Preserve their existing behavior and all
required evidence, revision, selection, issuer and review checks.

1. **Ingress.** Share authenticated session metadata with a bounded control
   registry outside the service mutex. Preserve origin, bearer, size, protocol,
   readiness and expiry checks. Before queuing a negotiated preview, reserve
   (session generation, typed JSON-RPC ID), preserving integer versus string.
   Reject ID reuse for that session, including after settlement. Bound the
   retained IDs and require explicit session rotation at capacity. Treat
   unknown, expired or foreign targets as ineffectual. Route ID-less
   `notifications/cancelled` with `params.requestId` through this registry
   without taking the domain lock. Never wait for that lock while holding
   the registry lock. Keep domain operations serialized.
2. **Execution.** Pass an explicit request context through dispatch, call,
   verify_revision, check_plan and the sequence loop. Revalidate the session
   and expected revision when dequeued. Check for stop before work, between
   obligations and candidates, around bounded solver calls and before
   publication. In #1069 replace the Boolean-only candidate short circuit
   with fallible traversal where necessary. Propagate interruption distinctly
   from a proof miss, UNKNOWN, budget refusal or permission to fall back.
   Let a blocking call finish at its existing deadline or safely drain and
   discard its worker before reuse. Restore the meter and release resources
   before reporting interruption. Do not advertise prompt interruption inside
   a non-cooperative call.
3. **Publication.** Choose one winner under the request state lock before
   the first externally visible evidence or issuer write. Audit record and
   issuer hooks before choosing the boundary. A final check at store alone
   can be too late. Keep provisional changes private. A winning stop discards
   the candidate, preserves the prior report and history, and emits no proof.
   Private cache writes may remain subject to ordinary rechecks. Once publishing
   wins, finish normal persistence and report the actual outcome even if
   cancellation arrives. Never infer success from crossing the boundary.

The proposed state machine serializes cancellation against publication.
Ordinary pre-publication errors also compete with stop for a single outcome.

```mermaid
stateDiagram-v2
    [*] --> Queued
    Queued --> Running
    Queued --> Stopping
    Queued --> Failed: revalidation failed
    Running --> Stopping
    Running --> Publishing
    Running --> Failed
    Stopping --> Cancelled: cleanup complete
    Stopping --> Indeterminate: cleanup uncertain
    Publishing --> Completed: stored
    Publishing --> Failed: definite failure
    Publishing --> Indeterminate: persistence uncertain
```

4. **Settlement.** Expose negotiated, read-only request status on the
   independent control path, scoped to the original session and ID. Return
   phase, target workspace and revision, terminal outcome and publication
   disposition. Distinguish queued cancellation from interruption after
   execution began. Stop requests are idempotent. HTTP acceptance is never
   settlement. Preserve ordinary tool errors when they win. With lost
   session, worker failure or uncertain storage, reconcile the authoritative
   revision and report before proceeding. Fence abandoned workers until
   cleanup. Disable [automatic session replay](https://github.com/aivibeflow/LLMLang/blob/9a43a44982f56907b78338443c9b4a064a9f0382/draft/build/server/mcp_client.py#L180-L198)
   for these requests. The client needs a concurrent sender pinned to the
   original session and ID, independent of its blocking call.

## Future entry-point acceptance

Before any new observation, register the exact integrated build and controls.
Use real authenticated HTTP with a deterministic test synchronization point
inside replay, plus one after the publication decision. Require recorded
running state before sending stop. Check both race outcomes, duplicate and
cross-session notifications, late delivery, failure cleanup and session loss.
After confirmed interruption compare the stored report, workspace and history,
then require fresh successful bounded verification and ordinary unmetered
commit on the same revision with mandatory checks. After publication wins,
require the actual persisted outcome and reject any cancellation claim.
A sleep, client timeout or absent response cannot establish interruption.
No standalone production adapter or source change is proposed on this branch.
