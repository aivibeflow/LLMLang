# RT-26 maintained executor quota reachability

**Study:** `runtime-budget-settlement/c2`. **Experiment:**
`RT26-EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01`.
**Disposition:** blocked at the maintained production composition boundary;
c2 remains open. No substitute provider, production changes, or new
executor execution.

The [registered question](protocol.json) and [census](check.py) were
first published at [`ba8cd88b307aa07dc4a01d6d371ef3bc177fd232`](https://github.com/aivibeflow/LLMLang/commit/ba8cd88b307aa07dc4a01d6d371ef3bc177fd232). The initial census stopped at a source assertion rather than emitting a receipt: the lexical inventory also found two test-configuration annotations outside the adapter definition files. The [amended registration](https://github.com/aivibeflow/LLMLang/commit/f2276c3df86c298f9af72c82d0c34d7f7a589a5f) records those exact source hits, checks their test gates instead of omitting them, and precedes both full reruns. It compares main
[`153976c6`](https://github.com/aivibeflow/LLMLang/tree/153976c60f209f761da543f3a8b7e3e3760287f9)
with the frozen
[#1090 research tree `b617cd30`](https://github.com/aivibeflow/LLMLang/tree/b617cd30bd2c407cb17679585d8855d7b9f540eb).
The [source receipt](evidence.json) retains exact file hashes, source
lines and published implementation identities. This adds a current
source discriminator to, rather than repeats, the earlier native runs.
Both registered checker invocations produced byte-identical receipts.
A separate Git diff over all 11 source and package-table inputs found
no differences between the two revisions. The scoped inventory contains
51 lexical references on each revision; its only two auxiliary
references in the server source are the declared test-configuration hooks.

## Where the two paths stop

| Boundary | Maintained source in both pinned trees |
| --- | --- |
| Production lowering | The normal native translation unit includes `native_local_tasks.rs` for the scheduled profile. It does not include `read_quota.rs` or `mediated_read.rs`, and the ordinary server library root does not declare either module. |
| Ordinary movable task | `task_submit_movable_child_i64(scope, task)` reaches `submit_movable`, whose refusal condition is closed admission or aborted dispatch. It receives neither a quota grant nor a disclosed byte bound. `request_admitted_task_cancel` registers the request against the task slot and notifies readiness; `task_take_movable_result_i64` consumes the ordinary task receipt. None is a read-quota receipt transition. |
| Dynamic offload | Both workers of `task_run_movable_scope_i64` use `drive_movable(..., None, false, ...)`. The offload path requires an active blocking context before beginning submission. This is a separate missing link when the planned case must run as an admitted movable child with a blocking delegate. |
| Published Linux x86-64 read | The bound `stdlib.io.read_exact` implementation `f6b04326…` calls `stdlib.io.read` `b128be45…`; that body calls `syscalls::read` directly. Both identities and bodies match across the pins. The published read path does not import the test-host adapter. |
| Real components under test | The in-memory ledger and mediated read adapter exist; the normal CI test targets and fixture generator reference them. The task-bound `ManagedReadBinding` and `ManagedDelegatedRead` are compiled only under `cfg(all(test, llmlang_managed_read_fixture))`. Its auxiliary managed-live-lease module and task-identity capture hook are also test-gated. The adapter reserves in its provider-owned ledger before invoking the real offload function. It does not make the ordinary admission gate quota-aware. |

```mermaid
flowchart LR
  A["Normal LLMLang native lowering"] --> B["Movable scope admission"]
  B --> C["Task cancellation and completion receipt"]
  A --> D["Published read_exact -> read -> syscall"]
  E["Rust test harness plus fixture cfg"] --> F["Managed read binding and ledger"]
  F --> G["Real task offload when a blocking context exists"]
  F --> H["Read-quota terminal settlement"]
```

An ordinary task completion is not evidence of a matching logical-read
terminal receipt. Conversely, genuine provider-level accounting over a
real native read does not establish that the maintained production
executor refuses an over-budget read before the provider begins.
The graph shows that missing composition, not a discovered scheduler
incorrectness.

The archived [ordinary admission replay](https://github.com/aivibeflow/LLMLang/blob/b617cd30bd2c407cb17679585d8855d7b9f540eb/research/runtime-and-systems/RT-26/EXECUTOR-ADMISSION-CREDIT-01/REPORT.md)
already demonstrated the native distinction: B was admitted while A
was active in the ordinary open scope; the closed-scope control refused.
The later [managed-host study](https://github.com/aivibeflow/LLMLang/blob/b617cd30bd2c407cb17679585d8855d7b9f540eb/research/runtime-and-systems/RT-26/RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md)
used the maintained scheduler, ledger and compiled stdlib under the
test-only adapter. It demonstrated scoped quantity and cancellation
behavior but found that the ordinary dynamic movable scope does not
provide offload. These are cited historical runs, not executions
performed by this census.

## Exact prerequisite and next discriminator

First expose a maintained read-admission/provider path in the actual
build whose trusted scope carries task lifetime/generation and an
invocation-bound reservation across dispatch, cancellation and terminal
settlement. The read operation, not all unrelated task submissions,
must check hierarchical credit before entering the provider. If the
chosen profile is the dynamic movable child and delegated worker route,
it must also demonstrably support the blocking context on that route.
Adding a third integer argument or reusing the fixture ledger does not
establish those connections.

Then run this minimal fixture on that linked route, with deterministic
barriers and an independent observation of provider entry and executor
events:

| Checkpoint | Required root balance: held / charged / available |
| --- | --- |
| Ceiling 5; A acquires maximum 3; provider allowed to start once | 3 / 0 / 2 |
| Fresh B requests 3 before A's terminal event; refuse before provider entry | 3 / 0 / 2 |
| A cancellation acknowledged, another B request still refused | 3 / 0 / 2 |
| If authenticated delivery wins, accept A's matching two-byte logical result once | 0 / 2 / 3 |
| Replay that same terminal identity; reject a conflicting or foreign identity without mutation | 0 / 2 / 3 |

Use a fresh invocation for a B attempt after settlement, so the old
recorded refusal is not mistaken for a new capacity check. If
cancellation wins, an authenticated discard releases the reservation
without charging the undelivered worker result. Record that as a
separate branch; cancellation acknowledgment alone changes neither
balance. Neither branch claims a cap on raw transport or buffer reads.

## Reproduce

With both source commits available in a checkout, run:

```sh
d=research/runtime-and-systems/RT-26/EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01
python3 -B "$d/check.py" /path/to/source-checkout "$d/protocol.json" | cmp "$d/evidence.json" -
```

The command checks that both commits resolve exactly, pins bytes through
Git, records ordinary and fixture-side positive references, and resolves
published standard-library bindings by interface and implementation IDs.
The bounded scan is neither a whole-program non-reachability theorem
nor an assertion about private worktrees or other platforms. No new
end-to-end success, cancellation receipt or physical I/O run is claimed.
