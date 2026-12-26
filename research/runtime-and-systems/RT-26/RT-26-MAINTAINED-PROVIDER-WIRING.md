# RT-26 — Maintained provider and interval-accounting wiring

**Study:** `runtime-budget-settlement/c3`. **Experiment:** MAINTAINED-PROVIDER-WIRING-01.
**Evidence:** scoped source review, not execution. **Disposition:** partial. No runtime or ADR changes.

## Question, method, and boundary

Can the maintained hosted executor supply an ADR-056 observation with end-to-end runtime-owned identity, an owned worker interval, delegated effect, and stated coverage, without inserting the research test observer? The [protocol](MAINTAINED-PROVIDER-WIRING-01/protocol.json) was published at `7cf75005a4c3dfb945ae5e146ae713d8d5133cb5`; the [source checker](MAINTAINED-PROVIDER-WIRING-01/audit.js) at `26daad32fde0bd9a8cbde8d6b1c9ea7187d7a66a`. Both were read back before the comparison. The [observations](MAINTAINED-PROVIDER-WIRING-01/source-observations.json) pin the nine source and CI blobs and save positive controls. All nine named Git blob identities agree between the pinned main and #1098 revisions. The checker extracts exact line fragments; manual review follows the named entry points. It is not a whole-program absence theorem.

The earlier [RT-26 claim traceability](../../research-management/RT-00/RT-00-B-05-02-RT26-CLAIM-TRACEABILITY-PILOT-2026-11-21.md) and the [quota reachability review](EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md) address credit and evidence boundaries, not the module linkage of the ADR-056 interval provider. The current observation is distinct from c2 and does not repeat the provider read fixtures.

~~~mermaid
flowchart LR
    P["Ordinary hosted lowering"] --> T["Native local task runtime"]
    T --> H["Opt-in heavy dispatch CPU permit"]
    A["Dedicated interval-trace test target"] --> T
    A --> S["Harness samples and owner/clock identities"]
    S --> L["ADR-056 trace replay and ledger"]
~~~

The shared task runtime in the diagram does not imply that the left-hand production path receives the test's observe/replay interface.

| Route | Evidence and exact boundary |
|---|---|
| Ordinary task runtime | [Emitter](../../../draft/src/server/native.rs#L4392-L4394) includes the maintained native task runtime. [Task identity](../../../draft/src/server/native_local_tasks.rs#L729-L763) ties completion to queue and slot across worker/dispatch changes. The explicit provider-facing capture in this block is under the managed-read fixture gate. |
| Opt-in heavy scheduler | [Dispatch](../../../draft/src/server/native_local_tasks.rs#L2144-L2196) samples after installing task context and before leaving it only for a started heavy interval. [Settlement](../../../draft/src/server/native_local_tasks.rs#L503-L520) updates lane CPU accounting and marks a missing/invalid clock as failure. [Pinned policy](../../../draft/src/server/native_local_tasks.rs#L3074-L3098) supplies the native thread clock when enabled. This is a real operational worker-clock consumer. It is not an exported task-tree metric observation and does not account for the separate blocking worker or process RSS/TCP. |
| ADR-056 ledger and capture | [Interval ledger](../../../draft/src/server/interval_accounting.rs#L7-L71) separates task/scope lifetime, clock identity, owned versus delegated work, and known versus unavailable readings. [Hosted trace test](../../../draft/build/server/tests/interval_trace.rs#L5-L75) explicitly includes both interval modules and the native runtime and captures thread CPU time in the harness. [CI](../../../.github/workflows/llmlang-server-build.yml#L42-L45) runs these test entry points. In the named ordinary library, emitter and scheduler, the checker finds no reference linking these modules; the positive test controls all resolve. |

## Metric and authority boundary

[Serial I/O](RT-26-NATIVE-DELEGATED-METRIC-SETTLEMENT.md) observes receipt-bounded logical delivery independently of datagram dequeue and mapped/resident pages. [Cancelled offload](RT-26-CANCELLED-OFFLOAD-DELIVERY.md) and [pipe cleanup](RT-26-MOVABLE-PIPE-CLEANUP.md) bind bounded provider and cleanup events. [Concurrent mapping](RT-26-CONCURRENT-MOVABLE-MAPPING.md) measures virtual versus resident under controlled private mappings. [Managed quota](RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md) and [CPU brackets](RT-26-MANAGED-QUOTA-CPU-BRACKETS.md) report real activity and worker identity through a test-host observer; [TCP](RT-26-TCP-CANCELLED-OFFLOAD.md) separates transport and delivered results for its loopback fixture. None turns the scheduler's internal heavy permit into an observation of all task-tree effects.

For this ordinary route, no new all-provider live authority, observation coverage, or overshoot bound is demonstrated. Use **unavailable**, not zero, for a metric not emitted by the chosen provider. Historical scoped observations, including bounded delivery and observed mapping overshoot, keep their own units and claims. [ADR-056](../../../draft/adr/056-resource-accounting-and-attribution.md) treats coverage/availability separately. Do not add RSS samples to virtual bytes, infer transport from consumed bytes, or attribute heavy-lane time to a delegated invocation without an identity join.

A minimal nonduplicate runtime follow-up requires one supported provider publishing a task/scope lifetime and invocation-identifiable receipt on the ordinary path. On that exact build, place two distinct labelled tasks on a shared worker, delegate one bounded read to a second worker, and require the returned interval and read receipt to refer only to the owner. Separate unsupported memory and transport from their numerical zero controls. Wrong owner, overlapping sample, missing provider, repeated receipt and missing coverage are falsifiers. Neither a synthetic observer nor a replay of the test host would satisfy ordinary provider coverage.

## Reproduce source corroboration

With the protocol's two exact commits available, run from the repository root:

```sh
d=research/runtime-and-systems/RT-26/MAINTAINED-PROVIDER-WIRING-01
tmp=$(mktemp -d)
node - "$d/protocol.json" > "$tmp/bundle.json" <<'JS'
const fs = require("node:fs");
const {execFileSync} = require("node:child_process");
const p = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const git = (...a) => execFileSync("git", a, {encoding:"utf8"});
const bundle = Object.fromEntries(Object.entries(p.subjects).map(([label,commit]) =>
 [label,{commit,files:Object.fromEntries(p.sources.map(path=>{
   const id=commit+":"+path;
   return [path,{sha:git("rev-parse",id).trim(),content:git("show",id)}];
 }))}]));
process.stdout.write(JSON.stringify(bundle));
JS
node "$d/audit.js" "$tmp/bundle.json" | cmp "$d/source-observations.json" -
```

No native case, CPU sampling, timing, resource charge, or unsupported-as-zero claim was generated by this review. Criterion c3 remains open.
