# RT-33 — Typed verification under an ordinary MCP cancellation notice

- **Registry study** `smt-32-37-integration/c3`
- **Experiment** `SMT-TYPED-CANCEL-NOTICE-01`
- **Baseline** `023b7f5d98db3771dc1b29123c0821b8d3703c42`
- **Evidence** Ordinary authenticated loopback HTTP, exact Z3 inputs and terminal Toolchain receipts
- **Decision status** Exploratory

The [resource-limit replay](RT-33-SMT-TYPED-RESOURCE.md) confirmed that solver budget exhaustion stays inconclusive. The [typed command study](RT-33-SMT-TYPED-COMMAND-PROFILE.md) checked a local negotiation adapter. This experiment asks whether a standard MCP `notifications/cancelled` notice changes the outcome while ordinary `verify_workspace` or `commit_workspace` awaits its first solver response. Clients need to distinguish receipt of a notice from actual interruption of a request that could publish or leave proof history.

The [protocol](SMT-TYPED-CANCEL-NOTICE-01/protocol.json) was recorded at `fb036cbb`. The [ordinary U8 record fixture](RT-33-RECORD-CLAIM-REUSE.md) returns `(sample, 1)`. The two claims specify tag one and tag two. Each ordinary operation is exercised without a notice, with a notice for the exact live request ID, and with a notice for another ID. The notice conditions use the active authenticated MCP session over a separate loopback connection.

~~~mermaid
flowchart LR
    Q["Ordinary verify or commit"] --> S["Actual Z3 returns its first status"]
    S --> H["Test relay pauses delivery of that status"]
    N["Same-session notice for exact or other request ID"] --> M["Check for completion or acknowledgement before release"]
    H --> M
    M --> R["Release genuine unchanged SMT response"]
    R --> E["Inspect typed roles, acknowledgement and commit result"]
    O["Ground exact queries over all U8 inputs"] --> E
~~~

The relay forwards the ordinary query unchanged to the pinned solver, records its genuine first decision and holds its delivery until the client fixture releases it. The typed operation remains outstanding at the send boundary. The fixture controls when the reply becomes visible. It does not make claims about ongoing solver computation or client disconnects. The short observation window checks message order and supplies no latency estimate.

| Ordinary operation | Correct tag in all three arms | Wrong tag in all three arms |
| --- | --- | --- |
| Verification | Both roles verified | Both roles rejected |
| Required commit | Published with both exact verified obligation IDs | Refused with `VerificationFailed` |
| Backend outcome | Two actual UNSAT checks per arm and operation | Two actual SAT checks per arm and operation |

There are 12 primary requests, 24 solver checks and eight notices per seed. No typed request ended before release. All eight notices returned HTTP 202 with an empty body after release. Sending the same method with its own JSON-RPC request ID after the main operation returned `-32601`. That is a separate diagnostic. For the pinned server, the [request adapter](../../../draft/src/server/main.rs) handles the initialization notification and has no ordinary command dispatch for other notices.

The [audit](SMT-TYPED-CANCEL-NOTICE-01/audit.py) compares normalized query and response streams across the three arms. It independently grounds each distinct exact query at all 256 U8 values and recomputes the expected returned record. Tag one gives 256 UNSAT violation queries and tag two gives 256 SAT violation queries. Both complete receipts agree. Each eligible follow-up verification produces the same expected dispositions. The successful commits preserve two distinct obligation identities. Concurrent request scheduling for competing workspaces was outside this experiment.

| Criterion | Observed result | Remaining work |
| --- | --- | --- |
| c3 · Typed API cancellation and negotiation | Standard notices trigger no observed cancellation on the selected typed verify or commit route. Ordinary acceptance and refusal follow the actual solver outcomes. | Exercise a maintained client-requested cancellation and capability route during ongoing solver work and verify its terminal evidence policy. |

Use CPython 3.12.14, the prepared Toolchain source `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and the pinned Debian Z3 4.13.3 runtime. The [first receipt](SMT-TYPED-CANCEL-NOTICE-01/seed-37.json) and [second receipt](SMT-TYPED-CANCEL-NOTICE-01/seed-91.json) retain normalized wires, raw answers and exact tool hashes. The independently derived [summary](SMT-TYPED-CANCEL-NOTICE-01/evidence.json) reproduces byte for byte. The table and diagram describe categorical observations.

~~~sh
study=research/formal-verification/RT-33/SMT-TYPED-CANCEL-NOTICE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" \
    > "$out/$seed.json"
  cmp "$study/seed-$seed.json" "$out/$seed.json"
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json" "$Z3" | cmp - "$study/evidence.json"
~~~
