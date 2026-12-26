# RT-38 · Two-core dispatch and translation handoff

**RT38-PC99-SMP-HANDOFF-01** contributes model evidence to
`x64-m5-smp-refinement`. Both c2 and c3 stay open. LLMLang baseline
`7f6d0362835251c33394d31409536511716800a8`, [protocol and fixtures](protocol.json)
published at `59505ed5765df9fd284c95a4ac752c24f5a4e107` before exploration.

## Question and scope

Can a dispatcher see half of a joint affinity and mapping change, or can
a peer retain an old translation past its release? The [migration replay](../PC99-SMP-AFFINITY-MIGRATION-01/REPORT.md)
observed a child resume on the selected virtual CPU in the capacity-128
PC99 non-MCS profile (seL4 17.0.0, `62e345c240a15671484530b4e6e069ce266c28d7`).
The [acknowledgement pilot](../RT-38-X64-TWO-CORE-ACK.md) studied a single
publication round. Here either CPU can initiate arbitrarily many transactions
in a finite model. The joint operation is a synthetic proof obligation for
LLMLang lowering. Affinity changes in the replay do not establish or imply
such a page-table update. No upstream code, ELF, SPG, loader or machine
theorem is an input to this proof.

## Model and observation boundary

Initially both cores are idle with translation 0 cached, no loads in flight,
an unlocked scheduler, and affinity and page-table entry (PTE) both 0.
Each core may read through its cache, filling on a miss, or contend for
the scheduler lock after its read completes. A successful indivisible
test-and-set requires an empty local queue. Failed spins are implicit
stutters. The owner either samples affinity and emits a dispatch decision
at unlock, or toggles the two bits as shown below. A decision records the
target CPU, without executing a context switch.

```mermaid
sequenceDiagram
    participant A as Lock owner
    participant M as Coherent memory
    participant B as Other CPU
    A->>A: Queue affinity then PTE and check affinity
    A->>M: FIFO drain before full fence completes
    A->>A: Drop local translation
    A->>B: Send one invalidation interrupt
    B->>B: Enter even while spinning and finish any read
    B->>B: Drop cached translation
    B->>A: Locked reply
    A->>M: Release and commit
```

The x86-TSO fragment uses aligned coherent words, oldest-first writeback
and newest matching local forwarding. Drains can interleave at every step.
Only one owner writes, with at most two buffered stores by construction.
The lock release is a visible atomic store after drainage. A single pending
interrupt can be delayed while the peer starts reads or requests the lock.
Entry suspends that program until the atomic reply with empty buffer.
The handler takes no scheduler lock. The model combines local invalidation
and send in one transition. It assumes exact delivery to the other CPU,
atomic PTE access, one cache slot per CPU, no speculative fills or delayed
walks, and completion of a read ends every use of that translation.
These are explicit assumptions about ordinary memory and service, without
APIC register, PCID, page-walk cache, device or instruction semantics.

## Checked results

[Producer](explore.py) explores by breadth first search. [Auditor](audit.py)
rebuilds the graph by depth first search using a flat register file and
queues of addresses with the transaction register supplying their values.
It independently advances an abstract bit initially zero. Dispatch must
emit that bit, commit must toggle it, and all other steps stutter. It checks
the initial state and every successor to closure and compares a SHA-256
digest over sorted complete labelled adjacency rows with [raw results](evidence.json).
CPython, both programs, the model specification and digest comparison are
trusted. This is exhaustive finite-state model checking, without a separate
proof assistant or independent human review.

| Obligation | Result in this model |
| --- | --- |
| c2 ordering and interrupt service | Both CPU roles and both toggle directions reached. Service while spinning, service with an unfinished read and forwarding before writeback reached. |
| c3 forward simulation | 654 reachable concrete/abstract pairs, 1,468 edges. Every dispatch and commit matches the serial observer. Every pair can return to the initial pair. |
| c3 ordinary data races | Owner count equals the Boolean lock word. Every affinity read, enqueue and drain has the executing CPU as sole owner. Atomic lock handoff orders successive critical sections. All other shared fields are atomic by assumption. |
| c3 quiescence | Every commit has both memory bits at the new value and neither cache nor outstanding read carrying the previous value. This permits old reads during the transaction. |

Closure makes the safety argument inductive over any finite prefix.
Only dispatch and commit are observable. Reads serve as quiescence probes,
so the proof does not imply atomic visibility of a pair to arbitrary
readers, permission checks, information-flow security or safe frame reuse
outside this model.

**Progress.** Every state has an enabled move. The checker also restricts
the graph to intervals of continuous ownership. For each cyclic strongly
connected component it finds an action label enabled at every member that
always exits the component. An infinite held interval would eventually
stay in one such component, contradicting weak fairness for continuously
enabled labelled steps, including drains, interrupt entry and read
completion. This argument assumes execution continues with no permanent
external stalls. Individual acquisition needs fair arbitration across
repeated opportunities. There is no bound on latency or proof of starvation
freedom for a waiter under weak fairness alone.

## Controls and falsifiers

All four [negative paths](evidence.json) replay in the second semantics.
With early fence completion, the peer invalidates and replies, then refills
before the PTE drains. Unlock still waits for drainage but the stale fill
survives. Skipping peer invalidation preserves the initial stale entry.
Nonexclusive acquisition enables a change and a conflicting sample on
different CPUs together. Masking service while spinning leaves the owner
waiting for a reply and the peer waiting for the lock, with no enabled step.

A separate store-buffering test starts two words at zero. Each CPU writes
one to its own word and reads the other. Enumerating visibility and read
orders independently confirms outcomes 00, 01, 10 and 11 for plain stores.
Both full fences or both locked exchanges exclude only 00. These are
model predictions. The auditor also rejects seven changed records covering
stale protocol, omission, duplication, reordering, changed outcome, changed
graph size and a missing wait witness.

## Reproduction and decision

From this directory run `sh reproduce.sh` ([script](reproduce.sh), CPython
3.12.14, GNU timeout and cmp). Both seeds 37 and 91 must reproduce the exact
file and pass the audit within 120 seconds per invocation. The exploration
limit is 200,000 states per case. The negative searches stop at a witness.
No hardware measurements or timing estimates enter the results.

Under the [roadmap](../RT-38-SEL4-X64-END-TO-END.md) and
[proposed ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md),
keep c2 open for paired physical ordering controls on an identified topology
and the real lock, APIC, interrupt masking and invalidation sequences.
For c3 first relate the actual lock queue, scheduler and remote handler to
these transitions, checking interrupt service during contention and the
precise completion point. Extend to actual translations, revocation and
security policy. M0 upstream theorem replay, M1 instruction and translation
semantics, M2 source invariants and provider refinement, and subsequent
linked/loaded binary and security composition remain prerequisites.
No product or draft decision follows.
