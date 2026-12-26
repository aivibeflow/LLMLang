# Two sequential PC99 blocking stall rounds

**Registry study** `x64-m5-smp-refinement` · criterion c2 · `RT38-PC99-SMP-TWO-ROUNDS-01`\
**Baseline** LLMLang `489f4f227125481d5ae194185a82c8ef04a6b109` · seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`\
**Status** Bounded hosted observations and conditional finite ordering model, with c2 and c3 open\
**Updated** 2026-12-20

## Question and bounded experiment

Can the same normally running child be suspended, resumed to observable progress, and suspended anew, with two distinguishable blocking IPI rounds on the same exact PC99 SMP image? The [previous stall replay](../PC99-SMP-STALL-01/REPORT.md) observes one successful blocking round. Its count resets to zero after both arrivals. A repeated-round check must show that the new call sees the completed first sense as its starting state and makes its own progress after relaunching the real remote thread.

The [preregistered protocol](protocol.json) keeps the exact capacity-128 SMP kernel ELF `2cae6ab55a9951860c28317e9c76de60ded3d6095d4595aaa68875d4b4cfbbba`, same pinned two-vCPU Bochs configuration and normal libsel4 API. Only generated user headers and fixture code are built. The root owns the child TCB, places it on CPU 1 and performs the ordinary sequence `Suspend → Resume → Suspend`. Each Suspend starts with the child executing its user loop on CPU 1. The child's heartbeat is an aligned word incremented by the child's own code in the address space it shares with root. The measured PC and marker corroborate actual remote execution. The root waits until the heartbeat is fresh after Resume. The matched control executes the first Suspend and Resume, then skips the second Suspend through one different loaded data word in the [fixture](probe.c).

```mermaid
sequenceDiagram
    participant R as CPU 0 root
    participant A as CPU 1 child
    participant B as Shared IPI barrier
    R->>A: First Suspend sends blocking vector 158
    R->>B: CPU 0 arrives
    A->>B: CPU 1 arrives after stall callback
    B-->>R: Release first call, sense 0 to 1
    R->>A: Normal Resume
    A-->>R: Child reaches running loop with a fresh heartbeat
    R->>A: Second Suspend sends blocking vector 158
    R->>B: CPU 0 joins the new round
    A->>B: CPU 1 joins the new round
    B-->>R: Release second call, sense 1 to 2
```

The sequence follows the sampled run. The audit also permits either arrival order inside each round. Release means the root's ordinary API call returns success after the observed arrival checkpoints. This diagram depicts the blocking path, with the ordinary non-blocking reschedule traffic between rounds outside the monitored event set.

## Results and independent comparison

| Test | Two-round fixture | Matched one-round control |
| --- | --- | --- |
| Initial owned child and first Suspend | Six successful setup APIs, live CPU 1 child, then successful first Suspend. | Same scope and successful first Suspend. |
| First physical barrier phase | `(count, sense, targets)` starts at `(0, 0, 0)`. Blocking dispatch sets one remote target. Arrival counts are 0 then 1, and root returns at `(0, 1, 1)`. | The first round reaches the same sense and count. |
| Fresh valid work between epochs | A successful Resume and heartbeat 140→144, with CPU 1 again in the user loop. | Same observed renewal after successful Resume. |
| Second physical barrier phase | The round starts at `(0, 1, 1)`. Both CPUs reach the linked `lock xadd`; arrival counts are again 0 then 1. The ninth completed API succeeds at `(0, 2, 1)`. | The second checkpoint crosses no monitored sender, receiver or arrival. The barrier remains `(0, 1, 1)`, the child continues on CPU 1 and the completed API count stays eight. |

The [runner](check.py) reuses the exact linked site and physical-address checks from the single-round experiment. It separates debugger breakpoint windows across the real successful Resume, reads both CPU register files and captures physical barrier words at every relevant stop. The [independent audit](audit.py) checks the raw breakpoint identities and arguments. It refuses an old second sense, a duplicated second participant, and missing heartbeat renewal in synthetic copies of the observed evidence. The table records categorical states and full counted events from the [raw output](raw-observation.json).

## Conditional ordering

The [separate model](ordering.py) enumerates two rounds with one sender arrival and one receiver arrival per round, an indivisible abstract arrival which advances sense on the second arrival, a saved sense taken at each round start, and a sender return guarded by a changed sense after its arrival. The model assumes sequential initiation, ordered publication of the relevant state, and no wrapping. An independent projection enumerates permutations of the two participants in each phase. Both methods produce exactly four terminal traces with zero premature second returns. The observed real sequence projects into one of those traces.

A model-only stale-snapshot control keeps the first saved sense for the second phase. It yields six possible terminal traces, two with second return before the second receiver arrival. The test discriminates the round-local guard and illustrates why phase separation matters. The model does not derive those premises from the executable, and the observed Bochs order does not establish the model's completeness on hardware. Both the bounded model and the concrete same-image repeat are recorded in the [verdict](evidence.json).

## Reproduction and remaining scope

Prepare the [same two-node source and tool inputs](../PC99-SMP-STALL-01/REPORT.md#reproduction-and-limits) and supply the exact preceding SMP ELF. The runner checks kernel, tool, prior receipts and source identities. Both requested seed replays check the same fixture sources, capture both profiles and compare all substantive data. The transient ISO digest can vary because packaging embeds timestamps.

```sh
cd research/runtime-and-systems/RT-38/PC99-SMP-TWO-ROUNDS-01
PYTHONHASHSEED=37 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools smp-cap128.elf --raw /tmp/two-rounds-37.json
PYTHONHASHSEED=91 python3 -B check.py sel4 tree.json build-tools grub-tools bochs-tools smp-cap128.elf --raw /tmp/two-rounds-91.json
python3 -B audit.py /tmp/two-rounds-37.json --compare /tmp/two-rounds-91.json
```

The exact mature artifact remains an upstream hosted profile. Overlapping initiation, indefinite liveness, arbitrary rounds, counter wrap, competing workloads, electrical timing, hardware ordering and translation invalidation remain unmeasured. Proof for an admitted X64 SMP configuration and a per-artifact LLMLang correspondence remain open under proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

| Quality gate | Review for this slice |
| --- | --- |
| Q1 · Traceability | Pass. Preregistration, exact reusable ELF, source/tool identities and local evidence are pinned. |
| Q2 · Inspectable method | Pass. The individual CPU views and raw physical words are decoded independently of Bochs command generation. The finite ordering comparison uses an independent projected construction. |
| Q3 · Claim classification | Pass. Operational observations and a conditional model carry separate premises and result scopes. |
| Q4 · Falsifiers | Pass. The executed matched control, three evidence failures and one explicit model-only stale condition test independent claims. |
| Q5 · Decision boundary | Pass. Both full M5 criteria stay open. |
