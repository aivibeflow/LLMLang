# RT-01 T35 concurrent bank transfers

[T35](../../../agent-test-tasks/examples/T35-concurrent-bank-transfers.md) separates binding a request ID from deciding its transfer. A submit reserves the identity and payload while leaving the balances available. Settlement checks the current source balance, changes balances only for a paid transfer and records the final outcome and journal entry together. Identical retries observe the same status and conflicting payloads preserve the first binding.

The production Toolchain verifies and publishes typed scalar eligibility predicates for first submit, pending settlement and sufficient funds. The model generator projects those predicates from the exact Contract IR and combines them with separately authored finite state updates. The TLA model keeps the original balance triple, current balances, indexed payloads and phases, and journal order. Since every binding is immutable, an entry can reference its request ID without losing the payload or outcome. The independent model derives both success and refusal responses from the public rules and enumerates every complete successor.

```mermaid
flowchart LR
    A["Submit binds an unused request ID"] --> P["Pending: no reserved funds"]
    P --> S["Settle against current balances"]
    S -->|Covered| T["Commit debit, credit, Paid and journal together"]
    S -->|Insufficient| D["Commit Declined and journal with balances intact"]
    T --> R["Replay immutable outcome on the same ID"]
    D --> R
```

The diagram shows the admitted lifecycle; missing IDs and conflicts produce stuttering in the finite state graph. Each TLC operation can be issued by either worker. Worker identity is absent from the public persistent view, so the graph comparison identifies worker-equivalent copies of the same labeled edge rather than dropping changes to balances or journal order.

## Findings

TLC and the independent reference agree on all 209,167 states and 387,576 distinct labeled edges. The dot graph contains 775,152 edge rows, two worker instances per distinct edge. It covers all seven initial balance triples, three IDs and 12 admissible payloads per ID. Safety passes without fairness. Eventual settlement of each pending ID passes under weak fairness of its successful settlement by either worker, including declined outcomes.

| Formal control | Witness |
| --- | --- |
| Debit and credit twice | For a one-credit transfer from B to A at `(0,1,2)`, the wrong state `(2,-1,2)` retains sum three but violates nonnegativity and journal replay. |
| Separate the final outcome from its journal entry | TLC exposes a Declined status with an empty journal even though balances remain unchanged. |
| Remove settlement fairness for ID 1 | TLC finds a stuttering loop with ID 1 pending and no other pending ID. The retained settlement fairness clauses are disabled. |

The host experiment checks all 16 scalar guard inputs at each optimization and ten joined two-worker histories per build. It forces both arbitration orders for conflicting submissions, independent submissions, repeated settlement, competing withdrawals and opposing transfers. For the two withdrawals from A at `(2,1,0)`, settling the larger first yields `(0,3,0)`; settling the smaller first yields `(1,1,1)`. The independent serial witness accounts for both responses and the complete balances, registry and journal. The host mutex surrounds the entire state replacement.

The exact guard projection and manually authored finite state updates have separate provenance. The host uses native scalar guards inside a Python fixture. The results leave production LLMLang transaction refinement, observer timing outside this host boundary, general state-contract translation and native scheduler fairness open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T35-CONCURRENT-TRANSFERS-01/run.py) preserves the exact identities, production Contract IR, native race observations and normalized TLC witnesses in the [receipt](T35-CONCURRENT-TRANSFERS-01/evidence.json). Its [generated model and configurations](T35-CONCURRENT-TRANSFERS-01/generated/) can be checked independently.

```sh
fixture=research/language-design/RT-01/T35-CONCURRENT-TRANSFERS-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
jq -S 'del(.tlc.no_fair_first | .distinct, .generated, .pending)' \
  "$fixture/evidence.json" > "$out/reference.json"
jq -S 'del(.tlc.no_fair_first | .distinct, .generated, .pending)' "$out/evidence.json" \
  | cmp "$out/reference.json"
diff -r "$fixture/generated" "$out/generated"
```

The weakened progress check can stop while TLC is still exploring the graph. The [two-run receipt](T35-CONCURRENT-TRANSFERS-01/search-replay.json) preserves the different search counts at that interruption. The terminal verdict and retained witness match, as do the complete safety graph, complete fair-progress graph, native observations and generated sources. The diagram was checked against the task projection, TLA model and host transitions. Hosted rendering was not tested.
