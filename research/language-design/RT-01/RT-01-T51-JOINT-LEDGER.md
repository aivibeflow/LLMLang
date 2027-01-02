# RT-01 — T51 joint ledger reference across Lean, TLC and the Toolchain

The [T51 assignment](../../../agent-test-tasks/examples/T51-concurrent-bank-ledger.md) requires a bounded ledger whose atomic publications preserve balances, revision order and immutable receipts. The [earlier stale publication check](RT-01-FORMAL-PILOT-QUALIFICATION.md#t51-stale-publication-and-local-conservation) verifies scalar snapshots and the real Toolchain's stale workspace check. This follow-up joins a real verified LLMLang decision body to a local transactional ledger and compares the full TLA+ graph. The SQLite transaction is the fixture's publication boundary. Toolchain package publication verifies and distributes the decision code.

The state contains two balances in 0–5, two signed transfer amounts with magnitudes 1–4, a revision in 0–2, immutable receipts and a pending, ready or done phase for each client. A ready client holds both saved balances and a saved revision. Publication first compares the current revision. A stale attempt clears the saved view and returns to pending without a receipt or balance change. A current attempt evaluates insufficiency before receiver capacity. Success or refusal appends one exact receipt and advances the revision inside a single transaction.

```mermaid
flowchart LR
    S["Read one atomic snapshot"] --> C{"Saved revision still current?"}
    C --> |"No"| R["Retry with no receipt or balance change"]
    C --> |"Yes"| N["Execute exact verified LLMLang decision"]
    N --> W["Atomically store balances, revision and receipt"]
    L["Lean decision and publication properties"] --> Q["Compare exact finite local decisions"]
    N --> Q
    T["TLC states and action edges"] --> A["Replay each edge in SQLite"]
    W --> A
    R --> A
```

The native decision returns one integer, `36 × status + 6 × a + b`, with status 0 for Posted, 1 for Insufficient and 2 for Full. Balance bounds make decoding unique. The Toolchain verifies the exact I64 body against six result clauses and four input clauses. Lean checks bounds and conservation, insufficient-funds precedence, the stale frame, exact receipt append and revision count. All 288 admitted decision inputs agree between the verified native function, the Lean model and an independent source-and-destination oracle. The kernel reports standard logical axioms only.

## Finite correspondence and counterexamples

TLC enumerates all 2,304 initial conditions. Its graph has 27,648 distinct states and 32,256 state-changing edges. The independent enumerator agrees on every state and exact edge. The runner restores each exact predecessor in an isolated SQLite database and executes the corresponding read or publish action. Every resulting full state agrees with the graph, including saved snapshots, individual receipts, phases, balances and revision.

| Concrete action outcome | Exact edges replayed |
| --- | ---: |
| Snapshot read | 13,824 |
| Retry with no publication | 4,608 |
| Posted | 5,184 |
| Insufficient receipt | 5,760 |
| Full receipt | 2,880 |

TLC checks safety without fairness and eventual completion with weak fairness for each client's read and publish actions. At most two receipts finish clients. Each stale attempt requires a publication since its saved revision, so interference is finite in this model. Removing X's publish fairness permits stuttering with X ready and Y done. A stale mutant can write an Insufficient receipt based on superseded balances. Its concrete replay retains the conserved sum while replacing current balances (1,0) with stale balances (0,1). The serial receipt invariant rejects it. The unmodified SQLite gate treats that attempt as a retry and keeps the prior revision and receipt. A separate WAL reader sees old balances and an empty receipt prefix during one overlapping commit. It sees new balances and the matching receipt together after refreshing its transaction.

The [overlapping-writer follow-up](RT-01-T51-OVERLAPPING-WRITERS.md) checks separate SQLite writer connections and the observer on 4,608 held-lock and stale-retry histories using this exact verified native decision.

The [public organizer-control replay](RT-01-T51-ORGANIZER-CONTROLS.md) checks exact public transaction prefixes, two historical queries and the named weakened-fairness stutter on the original finite model.

## Scope and reproduction

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

The joint result combines checked model properties with exhaustive local decision equality and concrete graph replay. The packed decider and receipt fields bind the common observation. The replay restores predecessors independently. The WAL control separately observes one overlapping read. Broader concurrent physical histories, power-loss durability, a general SPG-to-Lean theorem and deployment suitability remain open. No agent submissions were evaluated.

Use CPython 3.12.14, SQLite 3.53.1, Lean 4.36.0, OpenJDK 21.0.13, TLC 2.19 from TLA+ 1.7.4 and the locked Toolchain with Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3. The [runner](T51-JOINT-LEDGER-01/run.py) pins the inputs and checks the actual exported graph. The [ledger](T51-JOINT-LEDGER-01/evidence.json) retains source, proof and contract digests, graph counts and complete normalized fault traces. Hash seeds 7 and 37 agree after excluding the fresh ELF digest. No timing was measured. The Mermaid flow was inspected against the implementation. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-01/T51-JOINT-LEDGER-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" "$TLC_JAR" > t51-joint.json
```
