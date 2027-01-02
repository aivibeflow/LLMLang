# Ordinary LLMLang typed release and cancellation settlement

**Registry study** `source-paths-and-cleanup/c3` · **Experiment** `RT03-TYPED-SETTLEMENT-STOCK-01`

**Outcome** Three native positives and four refusal controls on stock Linux x86-64. The composed source-path analyzer criterion remains open.

**Source baseline** [Draft #1098 head 0bbc76a77fbe5ed0aae50bbfc78520784130edfa](https://github.com/aivibeflow/LLMLang/commit/0bbc76a77fbe5ed0aae50bbfc78520784130edfa).

## Question and evidence boundary

The [typed settlement follow-up](../../../research-management/planning-and-synthesis/RESIDUAL-LANGUAGE-VECTORS.md#exclusions-and-remaining-c2-evidence)
calls for an ordinary typed owner and a separate scoped loan, release
disposition, and cancellation before terminal publication on one workload.
The [finite protocol](../../../research-management/planning-and-synthesis/TYPED-SETTLEMENT-SPACE-01/protocol.json)
enumerates those distinctions and excludes production authoring. This
experiment runs a bounded stock source fixture and leaves that enumeration
intact.

The [RT-04 cancellation experiments](../../RT-04/RT-04-ASYNC-RESOURCE-CANCELLATION-2026-11-25.md)
used Rust guards. The [RT-04 migration cleanup experiment](../../RT-04/RT-04-RUNTIME-MIGRATION-CLEANUP.md)
ran an ordinary LLMLang task with a modeled lease, an injected consuming
error and a distinct worker. [RT-10 terminal settlement](../../../runtime-and-systems/RT-10/RT-10-ASYNC-TERMINAL-SETTLEMENT-2026-11-25.md)
used a real descriptor with Python cancellation and retained cleanup.
The [previous RT-03 native composition](../RT-03-PARSED-OWNERSHIP-CLEANUP.md)
already runs owned return, cancellation and native unwind with authored
work budgets. The [latest composed route report](../RT03-EXACT-COMPOSED-SOURCE-ROUTE-02/REPORT.md)
separately checks the maintained research lowerer and inspects the
production MCP request schema. The new observations are the exact typed
retaining result, actual descriptor state under both dispositions, the
matched loan failure, ordinary inline cancellation for that record, and
live ordinary MCP rejection of the requested analyzer budget.

## Workload and independent expectations

The exact move-only `Owner` holds the pipe's read descriptor and has an
ordinary synchronous cleanup method. A separate `Buffer` record carries
7. LLMLang passes the owner by value and the buffer by shared borrow.
The ordinary result signature is
`Result<I32,Structure<settlement.Owner>>`. The borrowed value is read by
the release wrapper. The [fixture provider](provider.c) records an
identical synthetic status of −7 for two paths. On a consuming attempt the
provider closes the real descriptor, and the wrapper disarms the local
guard and returns `Ok(-7)`. On a retaining attempt the provider leaves
the descriptor live and the wrapper returns the same typed owner through
`Err(owner)`. The caller checks descriptor state through a separate
`fcntl(F_GETFD)` observation, then normal guard cleanup releases the
returned owner. The synthetic status exercises ownership disposition
independent of status. The native `close` itself succeeds.

For cancellation, the child establishes a loan of the separate buffer
before yielding. The source uses that loan on the resume-to-release
path, so its scope spans the suspension. The child holds the same typed
`Owner` while suspended. A peer observes that completion is initially
pending, requests cancellation, waits for completion, and checks that the
descriptor is closed when it sees readiness. The final pair delivers no
child result and the peer's positive sentinel. The cancellation path runs
the owner's ordinary disposer. Passing the buffer to that disposer or
exporting a retained owner through a cancelled result is outside the path.

```mermaid
flowchart LR
    A["Live Owner and separate Buffer loan"] --> B["Explicit release"]
    B --> C["Consumed: close and return scalar"]
    B --> D["Retained: return typed owner"]
    D --> E["Caller observes open descriptor; guard closes"]
    A --> F["Child yields with owner and loan"]
    F --> G["Peer requests cancellation"]
    G --> H["Inline disposer closes descriptor"]
    H --> I["Peer observes ready completion; pair has no child result"]
```

The paths share the same exact structure declarations and provider.
The cancellation adapter is an ordinary synchronous LLMLang function
around each direct fixture call. The inline fixture uses no worker,
blocking wait or external service. This is a bounded execution, with no
general scheduling-effect inference for arbitrary C imports or system
calls.

## Observed results

| Case | Earliest decisive gate or native event trace | State |
| --- | --- | --- |
| Valid loan, consuming status −7 | `10 20 37 40 41 70 90` | Process exit 0. The descriptor is closed and the result carries no owner. |
| Valid loan, retaining status −7 | `10 20 37 40 42 71 50 51 90` | Process exit 0. The returned typed owner carries the observed open descriptor. Its caller-side disposer closes it once. |
| Expired loan | Native build, `E0597` | The ordinary workspace accepted and published the request. The exact borrowed value does not live long enough for the call. No executable was produced. |
| Reuse after moving owner | Native build, `E0382` | The ordinary workspace accepted and published the request. A second by-value call uses the moved owner. No executable was produced. |
| Cancellation before terminal observation | `10 20 30 50 51 80 90` | Process exit 0. The request precedes one guard close. Peer readiness and final cancellation outcome are subsequently observed. |
| Same typed provider through offload | Authoring, `ValidationFailed` | The concrete synchronous I64 provider gate requires scalar arguments. No native artifact or observation for this arm. |
| Requested termination budget 1 | Request validation, `InvalidArguments` | The ordinary verifier rejects `termination_budget` as an unknown field and accepts the matched ordinary request. This is no analyzer exhaustion result. |

The [protocol's event key](protocol.json) decodes the trace. The real
descriptor test is synchronous and local. Events 40–42 carry the
injected release status and native post-attempt descriptor state. Events
50–51 bracket the separate disposer call and the independent descriptor
probe. For the cancellation path, event 30 precedes the actual request,
event 80 is emitted only after a readiness read and closed-state check,
and event 90 requires the cancelled child and completed peer in the
runtime pair. This checks the observed event order, without sampling
possible races or directly instrumenting the internal publication
instruction. Output is buffered by the fixture until after the checks
and each trace comes from a fresh process.

The three positives ran through stock ordinary `apply_change_set`,
`verify_workspace`, `commit_workspace`, a fresh-package import and
`build_package`. The verifier recorded `ASSUMPTIONS_RECORDED` and the
fresh native results were `unchecked`. The archived Rust diagnostics
come from the generated native compilation of these LLMLang sources.
The C fixture does not implement the typed ownership path or executor.

## Prospective registrations and refused attempts

Each input revision was confirmed by its full remote branch hash before
the corresponding runtime or authoring attempt. The receipt retains every
setup and per-case request and response.

| Frozen inputs | Material change and observations |
| --- | --- |
| [c86db6a39d4c8b331a9624898d583bcb78f25f38](https://github.com/aivibeflow/LLMLang/commit/c86db6a39d4c8b331a9624898d583bcb78f25f38) | Preregistered [initial runner and fixtures](initial-authoring-raw.json.gz). Textual `Option<Structure<…>>` failed at authoring before all seven arms. |
| [c0ba10cb9b08f0e184822ce890869ea85d73f668](https://github.com/aivibeflow/LLMLang/commit/c0ba10cb9b08f0e184822ce890869ea85d73f668) | Used the maintained typed `Result` spelling. The [scalar loan attempt](scalar-borrow-raw.json.gz) published but failed native lowering for the scalar reference. The coroutine's convenience-method spelling also failed authoring. |
| [fc27ac391254f1674c59c33143be4cb8d8403b86](https://github.com/aivibeflow/LLMLang/commit/fc27ac391254f1674c59c33143be4cb8d8403b86) | Used an [exact buffer and explicit patterns](exact-buffer-raw.json.gz). Both release arms and the Rust refusals matched. Direct C calls from the coroutine still failed authoring. |
| [e8ca3bc5ea60c4bfc88087e3012745c5dec30cf9](https://github.com/aivibeflow/LLMLang/commit/e8ca3bc5ea60c4bfc88087e3012745c5dec30cf9) | Used ordinary synchronous C adapters and reran the [complete roster](final-raw.json.gz). All seven independently specified rows matched. |

The final receipt contains 43 calls and three successful native builds.
The [independent audit](audit.py) reconstructs all three traces,
checks the exact base snapshot and the object of native build and checks
the refusal stage. It rejects missing, duplicate and reordered rows, a
wrong snapshot, wrong trace order, and a same-status wrong ownership
disposition. See the [audit output](final-audit.json). No separate human
review or hosted rendering was performed.

## Limits and reproduction

The typing and native fixture establish one lawful inline consuming and
retaining comparison and a distinct cancellation path. The offload
source gate remains visible. The experiment does not measure offload of
the typed owner and loan, cancellation with a retaining release or a
real kernel close error. It also does not compose cross-call unwinding,
divergent cleanup, and analyzer budget exhaustion on these exact source
revisions. The [registry's c3](../../../research-management/registry/stage-1.json)
stays open. A maintained source analyzer supporting the composed
workload and a real bounded analysis request remains needed to record
source-bound timeouts/unknowns across revisions. No production code,
normative design or shared index changed.

Build with `cargo build --locked --manifest-path draft/build/server/Cargo.toml`
and the ordinary Boogie/Z3 environment. The tested stock binary SHA-256
is `f3b82b79016b906fa18f90a5f46e753431a877ef463e801ab47589d1c76c536c`.
The raw receipts bind server, fixture, tools, snapshot and artifact
identities. The final execution used Linux x86-64, Rust and Cargo 1.85.1,
GCC 14.2.0, binutils 2.44 and Z3 4.13.3.

Run the experiment from the final freeze and replay the archived audit
from the findings revision. The output paths below assume a writable
Cloud workspace.

```sh
d=research/language-design/RT-03/RT03-TYPED-SETTLEMENT-STOCK-01
PYTHONHASHSEED=37 python3 -B "$d/check.py" \
  --server draft/build/server/target/debug/llmlang-server \
  --output /workspace/settlement-replay.json.gz
python3 -B "$d/audit.py" "$d/final-raw.json.gz" | cmp "$d/final-audit.json" -
```

The transition check retains the existing obligations with zero new verdicts.
The local registry check flags this branch-only report as unassigned because
the shared catalog is unchanged. At delivery, the remote #1098 head had
advanced to `89ae7c729cf8b80e9fab6dbc852445520f975879`. All observations
remain bound to the requested `0bbc76a77fbe5ed0aae50bbfc78520784130edfa`.
