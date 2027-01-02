# T11 sealed preflight for logical expiry changes

- **Registry study** `sealed-assignment-calibration`, criteria c2 and c3
- **Experiment** T11-SEALED-EXPIRY-01
- **Baseline** `526c21d5f04f326be34cda3009377d90fd5528e0`
- **Status** Organizer-side native calibration, partial criterion evidence

## Scope and variants

Can each [T11 variant axis](../../../agent-test-tasks/VARIANTS.md) distinguish a single changed expiry rule while preserving immutable saved replies, ordered events and native basket stock movement? The [public T11 fixture](RT-01-T11-EXPIRY-COMPOSITION.md) checks 666 histories on a singleton order domain. This follow-up uses ten distinct held-development histories with multiple products in every admitted reserve basket, both initial stocks outside the earlier public fixture, and the paired conditions from the variant matrix. The first accepted submission at the selected boundary is either a fresh command key or a replay of the earlier successful reservation. The [T11 brief](../../../agent-test-tasks/examples/T11-expiring-reservations.md) governs the unchanged behavior. The [registered protocol](T11-SEALED-EXPIRY-01/protocol.json) fixes the variants and their falsifiers before execution.

| Change | Independently observed distinction |
| --- | --- |
| Duration | The declared duration changes the stored deadline. A submission at the old deadline and the later due boundary distinguish the changed rule. Replays keep the new original deadline. |
| Expiry order | When several baskets are due together, order by earliest deadline, with descending ID for tied deadlines. Native releases and emitted events follow that order. |
| Equal-time precedence | Already-overdue orders expire before handling a submission. Orders still held at exact equality expire after the reply marker. An exact-time fresh ship can consume its basket first. Explicit advance remains inclusive. |
| Grace window | Keep the nominal stored deadline. Delay the expiry check by the grace interval and exercise both the last retained state and its succeeding release. |
| Maximum tick | Decline an out-of-range input without request lookup, expiration or clock movement. Accept the next legal boundary at the narrowed maximum, retaining a later nominal deadline. |

The reply marker is the position of the host decision in the recorded event list. A combined observation carries that list and final snapshot. This study does not claim that a network peer observed the reply before the later expiration became visible.

## Method and results

The [host driver](T11-SEALED-EXPIRY-01/drive.rs) keeps the logical tick, bounded orders, exact ordered basket payloads, journal and event list. It calls the exact native T07 hold, release and sell functions and the verified T05 basket rebate from the [ordinary build route](T11-SEALED-EXPIRY-01/check.py). It records native product releases by expired order and retains complete successive state snapshots in the restricted run. The [independent oracle](T11-SEALED-EXPIRY-01/oracle.py) derives availability from Held and Shipped orders, derives pricing independently, and reconstructs expiry sets and call timelines. It compares each reference or one-rule omission across the entire history, including terminal order details and unchanged prior journal entries. Neither path reads a wall clock.

```mermaid
flowchart LR
  T["Check input tick against current clock and horizon"] --> E["Find orders due before the selected decision boundary"]
  E --> A["Release product stocks and emit ordered expiry events"]
  A --> J["Check saved ordered payload, conflict or new command"]
  J --> R["Record response marker"]
  R --> P["For equal-time variant, expire still-held exact-due orders"]
  P --> V["Compare complete state and native release order with independent oracle"]
```

| Observable | Count per reference candidate and optimization |
| --- | ---: |
| Histories with fresh or replayed first submission | 5 each |
| Full command observations | 74 |
| Reference mismatches | 0/74 |
| Omitted-policy controls distinguished | 10/10 |
| Ordered basket expiries and native expiry-product releases | 16 and 32 |
| Native holds, sales and rebate calls | 46, 8 and 23 |
| Rejected inputs and retained deadlines beyond narrowed horizon | 2 each |

At equal time the replay-first case keeps its original quote, places the exact-due event after the reply marker, and performs no new reservation or price call. The paired fresh case ships at that boundary. Omitting the changed policy makes the exact-due order expire before the decision and the fresh ship returns closed. The expiry-order controls independently verify each native product release sequence. The no-repeat assertion checks that each expired order emits one event per history, including later visits to the same tick. The [organizer audit](T11-SEALED-EXPIRY-01/organizer-audit.json) records all totals and exact tool inputs. Both native and host optimization settings agree, and two hash-seed repetitions produced byte-identical private observations on the same cohort.

## Criterion disposition and custody

These ten held cases supply bounded T11 evidence for criteria c2 and c3. The state-machine result belongs to the Rust host and the verified pricing result to the underlying LLMLang provider. There is no production LLMLang timing proof, persistent or concurrent publication evidence, participant data or independent external reviewer approval. Both criteria remain open for the rest of the study and durable restricted custody.

The published [commitment ledger](T11-SEALED-EXPIRY-01/private-commitments.json) contains only random identifiers and salted commitments. The frozen manifest, commitment openings and exact observations stay in a temporary mode-`0700` organizer directory with mode-`0600` records, outside participant and repository workspaces. Its lifetime is that of the current executor. The [audit](T11-SEALED-EXPIRY-01/audit.py) checks the public roster and can verify the full exact histories if an authorized custodian holds the openings.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 and Toolchain `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Boogie 3.5.5, Z3 4.13.3 and .NET 8.0.419. The initialized restricted replay workspace requires the frozen manifest and commitment ledger.

```sh
study=research/language-design/RT-01/T11-SEALED-EXPIRY-01
python3 -B "$study/audit.py"
PYTHONHASHSEED=37 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label first
PYTHONHASHSEED=91 python3 -B "$study/check.py" --private-root "$ORGANIZER_REPLAY" --server "$LLMLANG_SERVER" --label second
python3 -B "$study/audit.py" --private-root "$ORGANIZER_REPLAY"
```
