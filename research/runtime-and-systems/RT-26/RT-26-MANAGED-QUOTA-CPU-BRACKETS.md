# CPU brackets for delegated native reads and task-side observations

- **Registry study** `runtime-budget-settlement/c3`
- **Experiment** `MANAGED-QUOTA-CPU-BRACKETS-01`
- **Baseline** [Pinned tree](MANAGED-QUOTA-CPU-BRACKETS-01/baseline)
- **Status** Bounded executable attribution comparison; broader criterion remains open

## Question and scope

The [managed movable quota replay](RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md) established exact worker placement and the distinction between bytes returned by a provider and logical delivery. The [concurrent mapping study](RT-26-CONCURRENT-MOVABLE-MAPPING.md) recorded intervals with shared sample boundaries and therefore did not sum them as disjoint execution time. This experiment asks whether the same maintained delegated read can be assigned separate, non-overlapping Linux thread CPU brackets on the provider and task sides without counting the wait at the fixture gate.

The [registered test](MANAGED-QUOTA-CPU-BRACKETS-01/protocol.json) freezes the three original cases, O0 and O3, read outcomes, event correspondence and independent contradiction controls. The ordinary Toolchain builds the published stdlib. The research harness uses unchanged maintained scheduler, quota and host-adapter source and adds only local timing observations. It leaves the production profile and its authority unchanged. The underlying adapter remains test-host gated.

```mermaid
flowchart LR
    A["Stable task identity and delegated invocation"] --> B["Release worker gate"]
    B --> C["Provider clock: open, read, close"]
    C --> D["Terminal prefix delivered or discarded"]
    D --> E["Task clock: local result validation if delivered"]
    D --> F["Independent held/spent and receipt checks"]
```

## Method and result

The provider bracket starts on its blocking worker after the gate and ends after the native file operation. Separate synchronous polling-worker brackets cover managed result validation after awaits, pinned cancellation acknowledgement, and the movable scoped admission refusal. The clock is `CLOCK_THREAD_CPUTIME_ID`, which observes CPU charged to the executing OS thread. Both endpoints also check that the thread did not change. Each provider callback independently observes no active task identity. Attribution comes from the adapter's retained originating identity, exact invocation sequence and receipt checks. It does not derive a task identity from the blocking thread alone.

For each of two fresh builds at both optimization levels, the independent audit checks nine brackets. Four are delegated file-provider intervals and five are local task observations. The worker IDs match the exact prior trace roles, and the audit checks monotonic disjoint intervals before treating them as separate brackets. It rejects a wrong-worker substitution and a manufactured overlap. The original oracle still reconstructs 5 provider/5 delivered bytes for the movable pair, 5 provider/3 delivered bytes for pinned cancellation, and zero provider/delivery in the scoped offload refusal. There is no cancelled-task delivery bracket, and the scoped refusal has no provider bracket.

| Scoped CPU window | Brackets | Observed range (ns) |
| --- | ---: | ---: |
| Delegated file-provider work | 16 | 16,119–134,562 |
| Task-side local observation or refusal | 20 | 404–28,563 |

The [aggregate](MANAGED-QUOTA-CPU-BRACKETS-01/audit.json) includes extrema in CPU nanoseconds and sample counts. They describe observed instrumentation windows, not benchmark latency or cross-thread elapsed time. Clock sampling and validation contribute to the windows. The experiment does not measure all task polls, parked or scheduling time, resident or virtual memory ownership, kernel/device traffic, or hard executor CPU admission. The [Stage 5 criterion](../../research-management/registry/stage-5.json) remains open for those broader checks and provider authority coverage.

## Reproduction

Use the unchanged prepared server and stdlib inputs identified in the [original method](RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md#reproduction). The [runner](MANAGED-QUOTA-CPU-BRACKETS-01/check.py) adds timing to the original fixture at exact checked locations and records artifact identities plus raw runtime event lines in the [first](MANAGED-QUOTA-CPU-BRACKETS-01/replay-37.json) and [second](MANAGED-QUOTA-CPU-BRACKETS-01/replay-91.json) receipts. The [timing helper](MANAGED-QUOTA-CPU-BRACKETS-01/timing.rs) uses the Linux x86-64 timespec ABI. The diagram was reviewed against the runner. Hosted rendering was not tested.

```sh
study=research/runtime-and-systems/RT-26/MANAGED-QUOTA-CPU-BRACKETS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json"
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json"
```
