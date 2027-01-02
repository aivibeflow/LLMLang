# RT-38 live PC99 thread-affinity migration

Study `x64-m5-smp-refinement/c2`, experiment
`RT38-PC99-SMP-AFFINITY-MIGRATION-01`. The LLMLang baseline is
`7e6b6ab99bede36c710ffb13c01a624be11db7b1`; the [protocol](protocol.json) was preregistered at
`d621c44911f3d2be59d354b5700474d81ef9da17`. The unchanged kernel is seL4
17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`, on the existing
capacity-128 two-core profile. Updated 2026-12-20.

## Ordinary operation

The [remote resume replay](../PC99-SMP-RESCHEDULE-01/REPORT.md) assigned
affinity before activating a child. The [stall replay](../PC99-SMP-STALL-01/REPORT.md)
suspended a child already running on the remote CPU, and the
[two-round replay](../PC99-SMP-TWO-ROUNDS-01/REPORT.md) followed repeated
suspension and resumption on that same CPU. This experiment asks a
different functional question: whether a live thread actually continues
on the newly selected processor, with its user context carried from the
old processor, compared with requesting the existing affinity.

The root creates one ordinary child with released libsel4, sets it to
priority 254 and CPU1, and resumes it. Root remains at priority 255 on
CPU0 during the tested call. The child sets a register marker once and
waits at a user loop using a distinct stack. Root requests CPU0 in the
migration case or CPU1 in the control. Both invoke the same
`TCB_SetAffinity` API. They differ by only the eight-byte affinity input
word in the loaded user fixture. Once that API returns, root publishes a
continuation flag and issues its own normal decrease to priority 253.
This permits the migrated child at priority 254 to run on CPU0. In the
control the child can continue on CPU1.

The pinned non-MCS source routes the affinity call through
`tcbSchedDequeue`, `migrateTCB` and an enqueue if runnable.
`migrateTCB` returns early for a matching affinity. Otherwise it
updates the TCB affinity field after its architecture-specific helper.
The experiment samples the linked field and the same user's execution
on either side of this path. It does not exercise an explicit user FPU
workload or infer cache, TLB or FPU guarantees from that path.

```mermaid
flowchart LR
  R["CPU0 root owns and starts child"] --> C["Child runs on CPU1 · unique register marker and own stack"]
  C --> A["Root calls public TCB_SetAffinity"]
  A -->|Request CPU0| M["Linked affinity store updates 1 to 0"]
  A -->|Request CPU1| K["No hit at the linked affinity store"]
  M --> U["Child resumes at continuation on CPU0"]
  K --> V["Child resumes at continuation on CPU1"]
```

The marker and stack are read before the call on CPU1 and again at the
continuation. Their equality and the actual per-CPU breakpoint discriminate
a preserved child context from a bare change to a kernel field.

## Hosted startup prerequisite

Two preliminary observer setups could not finish normal AP startup:
the [default-quantum capture](startup-diagnostic.json) and the
[four-instruction quantum capture](small-quantum-startup-diagnostic.json)
reported the last kernel INIT and SIPI on the same emulator tick followed
by CPU1 software reset. The [startup amendment](startup-protocol.json)
uses the same four-instruction Bochs quantum and the same pre-SIPI
execution observer for both paired variants. The observer pauses before
the linked SIPI destination-register store, steps the emulated processors
through the ordinary destination-register instruction, and then resumes
the exact kernel. This is a bounded interpreter boot prerequisite and
not evidence of observer-independent startup. The routine affinity call
and subsequent measurements use the unchanged target and no debugger
writes.

## Results and checks

| Root request | Child before call | Linked affinity store | Child at continuation |
| --- | --- | --- | --- |
| CPU0 | CPU1, affinity 1 | Writes 0 to the same TCB field | CPU0 |
| CPU1 | CPU1, affinity 1 | Store breakpoint does not fire | CPU1 |

In both variants, root receives success for the affinity call. TCB
`0xffffff8000100400` is observed at the linked compare, with the
requested value in RBP and the TCB address in RBX. The stock compiler
inlines the affinity change into `decodeTCBInvocation`. The observed
compare at `0xffffffff8081792f` reads offset `0x378`. In the migrated
case the store at `0xffffffff80817940` targets that same field, and
the field read immediately after the store is zero. The unchanged case
takes the normal same-affinity route and reaches user return without
hitting the affinity store breakpoint. No claim about absence of other
kernel activity is needed for that control.

The before and continuation observations come from CPU-indexed register
views. The child carries R15 marker `0x534d50535553504e` and stack
pointer `0x406000` from CPU1 to the continuation in both cases. The
kernel logger records INIT and reset at tick `499377628`, and accepts
SIPI 4 Bochs ticks later, in both final startup observers. Those counters
qualify the observed emulator run and are not hardware timing
measurements.

The **auditor** checks linked opcode bytes, exact TCB and requested
destination, the two read-only affinity words in the positive case,
the absence of the store in the same-affinity control, and the executing
user CPU, marker and stack. It rejects five offline changed records per
variant. The first observer after startup reached the root marker
but the out-of-line `migrateTCB` breakpoint missed the actual compiler
path. The active inlined path was pinned before the final replay.
[Auditor](audit.py) · [Derived evidence](evidence.json) · [Raw observation](raw-observation.json)


## Reproduction and remaining evidence

Reuse the exact kernel, upstream source tree, build tools and emulator
roots from the [two-round replay](../PC99-SMP-TWO-ROUNDS-01/REPORT.md).
Starting in this directory, run:

```sh
PYTHONHASHSEED=37 python3 -B check.py "$source" "$tree" "$build_tools" "$grub_tools" "$bochs" "$kernel" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$source" "$tree" "$build_tools" "$grub_tools" "$bochs" "$kernel" --raw seed91.json
python3 -B audit.py seed37.json --compare seed91.json
```

The two seed replays agree after excluding the serialized ISO packing digest. The exact CPU IDs here identify Bochs virtual CPUs. The compiled
scheduler and its architecture-specific helpers, emulator and debugger,
firmware, libsel4 generation and input archive remain in the evidence
trust boundary. Criterion c2 needs broader ordering/model evidence,
and c3 still needs concurrent refinement and progress assumptions.
Actual physical multicore execution and independent implementation
correspondence remain open. [Proposed ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
