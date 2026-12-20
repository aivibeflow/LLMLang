# RT-38 actual singleton queue and TCB state during PC99 Yield

**Registry study** `x64-m2-source-refinement`, criteria c2 and c3.

**Experiment** `RT38-PC99-SINGLETON-QUEUE-STATE-01`.

**Baseline** Repository `5ea41b84eb935eda46ec55804948314c5e7487cc` and upstream seL4
`62e345c240a15671484530b4e6e069ce266c28d7`.

**Evidence** Exact linked upstream ELFs, raw emulator memory and an
independent occupancy oracle.

**Decision status** Exploratory under proposed
[ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and method

The [linked Yield replay](RT-38-SEL4-X64-YIELD-DISPATCH.md)
observed two calls with the same TCB pointer. That trace did
not determine which ready queue contained the pointer or
whether the associated ready bits agreed with the queue.
The [hosted selector composition](RT-38-SEL4-X64-SCHEDULER-COMPOSE.md)
takes the association between a priority and its real queue
record as a premise. This study asks whether the smallest
ordinary upstream case supplies that premise in actual memory.
The [protocol](PC99-SINGLETON-QUEUE-STATE-01/protocol.json) fixes
five stops during the existing single-thread Yield fixture.

The kernel source initializes the root thread as Running at its
maximum priority in domain 0. The non-MCS Yield branch calls
dequeue and append, then requests rescheduling. On choosing
a thread, the scheduler consults both bitmap levels, reads the
head of the selected queue and calls the switch path. That
path dequeues the selected thread. For this candidate topology,
the oracle predicts absence before append, a singleton queue
after append and absence after the switch.

The debugger stops at exact linked call sites and the stock
`switchToThread` entry. It reads all 256 head/end pairs for
domain 0 at each stop, the domain's level-one word and four
level-two words, and the named TCB and scheduler fields.
The emulator observes held state without changing it.
The linked TCB accesses used by the check are matched to
the exact object file's field displacements.

```mermaid
flowchart LR
  A["Running root · not queued"] --> D["Yield dequeue leaves empty bank"]
  D --> P["Append root to priority 255"]
  P --> B["One head/end pair and two matching ready bits"]
  B --> C["Switch path receives root as selected TCB"]
  C --> E["Dequeue singleton · bank and bitmaps clear"]
  E --> R["Resume the same root"]
```

The arrows describe the source-predicted and observed queue
progression in domain 0. The observations leave behavior
with an additional runnable thread open.

## Results

Both images report the same Running root TCB
`0xffffff800f008400` with domain 0 and priority 255 at all five
kernel stops. At the switch entry the actual argument equals
the singleton queue's head. The idle TCB address remains
distinct. The existing user probe resumes on both runs.

| Checkpoint | Entire domain queue bank | TCB queued bit | L1 | Physical L2 words | Scheduler action |
| --- | --- | ---: | ---: | --- | --- |
| Before the Yield dequeue | All 256 entries empty | 0 | 0 | All zero | Resume current |
| After that dequeue, before append | All 256 entries empty | 0 | 0 | All zero | Resume current |
| After append and reschedule request | Priority 255 only, head and end both root | 1 | `0x8` | `[0x8000000000000000, 0, 0, 0]` | Choose new |
| At linked `switchToThread` entry | Same singleton | 1 | `0x8` | `[0x8000000000000000, 0, 0, 0]` | Choose new |
| After schedule, before activation | All 256 entries empty | 0 | 0 | All zero | Resume current |

The two singleton snapshots also show null previous and next
scheduler links. The level-two word for logical group 3 is
stored at physical index 0 by the pinned inverted layout.
The two nonzero words agree with a list containing only
priority 255. This is one witnessed instance of the queue to
bitmap relationship assumed by the hosted selector. The
upstream source path and the observed state agree on which TCB
is runnable and selected. A checked source refinement for
LLMLang remains a separate obligation.

The [raw memory and debugger records](PC99-SINGLETON-QUEUE-STATE-01/raw-observation.json)
preserve the complete domain banks and sampled object bytes.
The [independent audit](PC99-SINGLETON-QUEUE-STATE-01/audit.py)
rebuilds a list of occupied headers from each bank, computes
the expected bitmap separately and checks the observed values.
It also binds each read to its linked object address and checks
the TCB state and action fields. Each seed checks 2,560 queue
headers across ten snapshots, five per image. Four offline
controls per image change head identity, a level-two bit,
the queued bit or the resulting current TCB. All are refused.

## Reproduction and remaining scope

Use CPython 3.12.14, GNU binutils 2.44, Bochs 3.0 and the
[pinned Bochs and GRUB roots](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
Prepare the exact two upstream PC99 ELFs from the
[linked dispatch reproduction](RT-38-SEL4-X64-YIELD-DISPATCH.md#reproduction).
The [runner](PC99-SINGLETON-QUEUE-STATE-01/check.py) binds the
eight upstream source files, prior media, exact whole ELFs and
tools. It uses sparse media and small debugger output files.
Both complete replays match their raw and structured receipts
byte for byte.

```sh
study=research/runtime-and-systems/RT-38/PC99-SINGLETON-QUEUE-STATE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$SEL4_SOURCE" "$PC99_IMAGES" "$GRUB_TOOLS" "$BOCHS_TOOLS" "$out" \
    --raw "$out/raw-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  cmp "$study/raw-observation.json" "$out/raw-$seed.json" || exit 1
done
python3 -B "$study/audit.py" > "$out/audit.json"
cmp "$study/audit-evidence.json" "$out/audit.json"
```

The table and diagram give the categorical results without a
timing chart. Hosted Mermaid rendering remains unchecked.
The observations rely on the pinned debugger and emulator.
They do not cover queue traversal under contention, any second
runnable TCB, domain changes, architecture or FPU switching,
hardware behavior, or proof of a mutable LLMLang provider.
A later test with two differently ordered runnable TCBs would
exercise head selection between distinct objects, then supply
targets for checking the list, pointer and effect assumptions.
[X64-M2 c2 and c3](../../research-management/registry/stage-6.json)
remain open.
