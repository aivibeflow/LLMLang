# OS-02-ALLOC-01 — PC99 reached the allocator but timed out before readback

**Outcome** Inconclusive for [OS-02](../README.md#os-02-components-and-resources),
`os-resource-domains/c1`. Neither policy has a complete recorded cycle.
Both criteria remain open. No architecture decision or verification claim.

## Registered attempt

Can the same reservation be reclaimed after partial construction,
frame exhaustion and loan cancellation under central deletion and
hierarchical revocation? The [protocol](protocol.md) specified 10,000
generations with both policies in each. The coordinator confirmed
publication on [PR 1102](https://github.com/aivibeflow/LLMLang/pull/1102)
before the attempt. The detached checkout matched commit
`b837a103af410bb529dbac1d5728c94647f00d27`, tree
`5d29440d428245f6710f353b3f449bc85ba3abf0` and the prepared study subtree.
There was one preparation and one run, no protocol change or retry.
Short development boots are excluded.

The [preflight](raw/preflight.json) records 2,232,840,192 bytes of
free disk and 6,769,082,368 bytes of available memory. The per-process
virtual memory bound was 3 GiB. The host was Linux x86-64 6.18.64
with system Python 3.13.5, GCC 14.2.0 and binutils 2.44. The
[pinned build tools](../../SEL4-X64-BUILD-SCOPE-01/evidence.json),
[Bochs 3.0 packages](../../SEL4-X64-BOCHS-BOOT-01/packages.json)
and [guest identities](raw/identity.json) bind this attempt to
upstream seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`.
The [build output](raw/prepare.stdout.gz) and [pins](fixture.json)
match the capacity-128 kernel, configuration and registered root ELF.

| Stage | Deadline in seconds | Exit | Elapsed nanoseconds |
| --- | ---: | ---: | ---: |
| Prepare kernel and headers | 300 | 0 | 59,933,048,707 |
| Compile root task, package and boot | 3,600 | 124 | 3,600,069,220,609 |
| Registered accounting checker | 120 | Not started | Unmeasured |

The [commands](raw/commands.jsonl) took 3,660,002,269,316 ns together,
including the interrupted invocation. Times cover the command wrappers
and are unsuitable for comparing allocator speed. The registered
shell stops on error. There was no terminal input for [check.py](check.py)
or its eleven negative controls. The [compressed logs](raw/) preserve
both commands' standard streams, including empty streams.

## What survived

The [capture script](raw/observe.rc) requests the summary and the
entire receipt array only after the terminal user breakpoint. The
[debugger log](raw/debug.log.gz) contains the initial user entry at
`0x400000`. The [serial output](raw/serial.log.gz) shows kernel handoff.
The [BootInfo page](raw/boot.bin.gz) contains 95 untyped descriptors,
25 ordinary regions large enough for the pool and first free slot
1315. The first eligible descriptor, slot 1286, covers 1 MiB at
physical address `0x100000`. These are available inputs.

```mermaid
flowchart LR
  A[Matching kernel and user images] --> B[BootInfo captured at entry]
  B --> C[Single guest run]
  C --> D[Deadline and SIGHUP]
  C -. terminal marker unobserved .-> E[State and row dumps unavailable]
```

The [Bochs log](raw/bochs.log.gz) records SIGHUP and final RIP
`0xffffffff80811956`. The [linked symbol interval](raw/symbols.txt)
from `/usr/bin/nm -n "$OUT/work/build/kernel.elf"` places that
instruction inside `invokeUntyped_Retype`. A single interrupted
instruction does not distinguish progress from a stall or identify
a completed generation.

Both `state.bin` and `rows.bin` were absent. Thus **0 of 20,000 planned
rows are available** and the executed count is unknown. No paired
difference, loan balance, error response or reclamation result can be
inferred. The deadline alone neither validates nor falsifies the two
accounting policies. This is one boot of upstream seL4 in Bochs with
one C task. It provides no LLMLang kernel, inter-manager isolation,
hardware or physical timing result.

## Offline check and next test

Run `/usr/bin/python3 -B recount.py` here. The [offline check](recount.py)
verifies [archive digests](raw/digests.json), input identities, exits,
time sums, BootInfo, user stop and termination against the stored bytes.
It cannot replace the registered transaction audit or authenticate the
emulator. No operational guest binary is committed.

A subsequent protocol should keep both policies and the 10,000 paired
generations, add read-only checkpoints at completed pair boundaries
and preserve verified prefixes independently of the final stop. First
qualify checkpoint overhead on development inputs and budget the full
run from observed progress. Require a new published SHA before measuring.
A partial prefix cannot settle the full test. The separate sandbox,
authority, zeroed reuse and fragmentation work in c2 remains outstanding.
