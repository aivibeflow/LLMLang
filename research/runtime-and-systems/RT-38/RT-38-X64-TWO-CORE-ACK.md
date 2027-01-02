# RT-38 two-core publication and completion under an x86-TSO model

The [scoped SMP and DMA reuse study](RT-38-SCOPED-SMP-DMA-REUSE-2026-11-25.md) requires a backing completion from each participating CPU. The [PC99 physical page walk](RT-38-SEL4-X64-PC99-PAGE-WALK.md) reconstructs a single-core translation and leaves remote invalidation outside its scope. This pilot asks whether a sender can return from a one-round, two-core acknowledgement protocol before the receiver has completed the published request. It supplies a bounded ordering discriminator for [X64-M5 and benchmark X64-B08](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria).

## Model and upstream source boundary

CPU 0 stores a one-word request payload and then a flag. CPU 1 waits to observe the flag, reads the payload and performs an abstract operation for the observed value. Its completion marker carries that same value. For this single request, the initial value is 0 and the requested value is 1. Each participating CPU performs one atomic counter arrival that requires its local store buffer to be empty. The last arrival enqueues a new sense marker, which is the signal that both arrivals occurred in this round. CPU 0 can pass its wait using the sense in shared memory or by forwarding its own pending sense store. The receiver has the same load rule at its wait. CPU 0's reuse checkpoint checks whether the exact completion marker is visible.

```mermaid
sequenceDiagram
  participant Sender as CPU 0 sender
  participant RAM as Ordered shared memory
  participant Receiver as CPU 1 receiver
  Sender->>RAM: Publish payload then flag through its FIFO
  RAM->>Receiver: Observe flag then read payload
  Receiver->>RAM: Commit matching completion before its locked arrival
  Sender->>RAM: Locked sender arrival
  Note over Sender,Receiver: Either CPU can arrive last and write the new sense
  Sender->>Sender: Observe new sense, then check completion at reuse
```

The arrival arrows identify the two required participants and permit either order. This is a model trace, with FIFO stores, one coherent shared memory and ordinary-memory load forwarding. A locked arrival does not execute until the issuing CPU has drained its stores. In this pilot an abstract completion marker follows the modeled operation. A real invalidation, any drainage of outstanding accesses, a correct participant census and exactly-once dispatch in the same epoch remain premises.

For comparison, the runner binds seven source files from the seL4 17.0.0 kernel pin `62e345c240a15671484530b4e6e069ce266c28d7` to independently obtained Git blob IDs. The recorded source order in the generic blocking path is argument setup, dispatch, then `ipi_wait`. The generic dispatch code uses a release store for the pending flag, and the pending check uses an acquire load. In the x86 handler, the PCID operation is reached through mode dispatch and the handler clears the flag and joins the barrier after dispatch returns. The barrier uses an acquire-release counter increment and waits for a sense change. The original source separately selects the logical-ID dispatch path and defines different APIC barriers for xAPIC and x2APIC. The audit records those source distinctions. It does not equate C atomics with an observed linked sequence or establish actual APIC delivery, hardware invalidation or C-argument access ordering.

## Results

The operational checker enumerates instruction steps and store drains. A separate checker enumerates all total orders satisfying the projected event constraints, including different sense observations depending on which core arrives last. The checkers agree on the complete terminal projected traces in every case, with all repeated polls and silent store-issue steps omitted. These are distinct traces of the finite model. Their counts are neither hardware observations nor probabilities.

| Model variant | Terminal projected traces | Matching completion at reuse | Reuse without matching completion | Blocked |
| --- | ---: | ---: | ---: | ---: |
| Publish payload and wait for both arrivals | 6 | 6 | 0 | 0 |
| Omit the sender's sense wait | 20 | 14 | 6 | 0 |
| Receiver attempts completion after joining the barrier | 9 | 4 | 5 | 0 |
| No remote participant arrives | 1 | 0 | 0 | 1 |
| No remote participant arrives and sender omits its wait | 1 | 0 | 1 | 0 |
| Publish the flag before its payload | 20 | 11 | 9 | 0 |

One successful trace reuses after the receiver has arrived and before the sender's sense store is visible globally. The sender was last and reads its own pending sense. In the other arrival order the sender needs the receiver's sense store to drain before it can continue. In the late-completion control, the receiver's completion becomes visible after the sense in both orderings. If the receiver is last, its completion drains behind its own sense store. If the sender is last, the receiver must observe the sender's sense before it can issue completion. The evidence records a witness and a count for each observable outcome.

Lean checks that the payload is visible before the receiver's read under the chosen publication edges, and that either valid arrival order forces completion before reuse. It also checks a witness that allows a sender-last return before global sense visibility. The two implication proofs report `propext` and `Quot.sound`; the witness reports no axioms. These are small conditional ordering results. The Lean terms do not prove that the Python operational machine, the upstream C implementation or PC99 hardware establishes those premises.

## Scope and reproduction

Strictly ordered execution would obscure the buffered sense observation. An unordered store model would discard the same-core publication guarantee. For this experiment FIFO ordering is a stated x86-TSO premise, distinct from the source-level memory model in [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md). This pilot leaves repeated epochs, counter reset and wraparound, duplicate or misdirected interrupts, C compilation, APIC register effects, device-written memory, real translation/cache invalidation and independent hardware measurement open. The lost arrival is an endpoint with no enabled useful step in this finite run. It is evidence that the modeled wait can withhold reuse, with fairness and recovery outside scope. No timing runs were made and X64-M5 remains open.

The [checker](X64-TWO-CORE-ACK-01/check.py) runs both enumerators, checks the source/archive pins and invokes Lean on the [ordering lemmas](X64-TWO-CORE-ACK-01/Ordering.lean). The [receipt](X64-TWO-CORE-ACK-01/evidence.json) records the tool and source identities, model programs, exact trace counts and witnesses. Use CPython 3.12.14, Lean 4.36.0, the pinned seL4 archive and its independently obtained recursive Git tree. The Mermaid diagram was checked against the protocol steps. Hosted rendering was outside local validation.

```sh
revision=62e345c240a15671484530b4e6e069ce266c28d7
out=$(mktemp -d)
curl -fsSL "https://codeload.github.com/seL4/seL4/tar.gz/$revision" -o "$out/sel4.tar.gz"
gh api "repos/seL4/seL4/git/trees/$revision?recursive=1" > "$out/tree.json"
study=research/runtime-and-systems/RT-38/X64-TWO-CORE-ACK-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/sel4.tar.gz" "$out/tree.json" "$LEAN" \
    > "$out/ack-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/ack-$seed.json" || exit 1
done
```
