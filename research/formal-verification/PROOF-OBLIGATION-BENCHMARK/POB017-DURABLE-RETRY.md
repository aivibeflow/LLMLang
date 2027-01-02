# POB-017 ordinary retry logic with a durable result fixture

[POB-017](cases/POB-017.json) asks whether duplicate delivery can increase credit after a request was already applied. It fixes exactly 31 delivery histories of length zero through four over two request IDs. The model assumes one durable atomic receiver and represents lost acknowledgments by repeated delivery. [Scenario 130](../../runtime-and-systems/RT-10/RESEARCH-SCENARIO-130-DURABLE-INVOCATION-RESULTS.md) separately studies actual process interruptions and the gap between effect and receipt commits. Here the question is how the finite retry logic, exact generated proof route and a real storage commit boundary agree on the same histories.

## State and observed boundary

The SQLite fixture stores one balance row and one immutable result per seen request ID. A first result is the balance immediately after the first committed credit for that ID. A retry returns the original first result, even when another request has since changed the current balance. The native Toolchain step consumes declared presence bits, the key, the current balance and the previous result. A zero prior result represents absence. The step returns the new credit and reply using the code `8 * credit + reply`. The bounded result fits both fields without overlapping. It performs no I/O.

Two ordinary positive bodies implement the transition. One increments current credit only when a receipt is absent. The other recomputes credit from the two presence bits and conditionally adds the new ID. The negative body increments credit for repeats while retaining their first result. These compare the value of a receipt with the distinct state it must protect.

The caller fixture starts a real SQLite immediate transaction, reads both tables, calls the generated native export, and commits the balance and any first result in that transaction. It closes the writer and opens a separate reader for each state check. When a key appears again later in a history, the harness withholds its first acknowledgment after the commit. The later delivery recovers the committed first result. The empty history also reopens and checks zero credit and an empty receipt table.

```mermaid
sequenceDiagram
    participant H as Delivery harness
    participant D as SQLite file
    participant N as Compiled LLMLang step
    H->>D: Begin and read credit and receipts
    H->>N: Execute step with exact prior state
    N-->>H: New credit and invocation result
    H->>D: Persist credit and first result together
    H->>D: Commit, close writer, reopen reader
    Note over H,D: Suppress first acknowledgment when a retry is in the history
    H->>D: Next delivery reads persisted first result
```

The independent oracle uses first appearance order and distinct IDs in each input prefix. It computes its expected final state, per-step original result and withholding separately from the SQLite state and native code. It compares both successful result values and receipt rows. The negative control also has a separate prefix model in which current credit is the delivery count and each immutable receipt records the first delivery position.

## Native and verifier results

| Candidate, per optimization mode | Histories | Actual deliveries | Different final credit histories | Different credit prefixes |
| --- | ---: | ---: | ---: | ---: |
| Guarded credit | 31 | 98 | 0 | 0 |
| Set cardinality | 31 | 98 | 0 | 0 |
| Increment on repeat | 31 | 98 | 26 | 54 |

Each row includes 32 withheld first acknowledgments and 32 subsequent recoveries from committed receipts. Each preserving arm agrees on the complete sequence at O0 and O3. In the two-delivery history `[0, 0]`, both candidates and the mutant recover original reply 1. The mutant leaves balance 2 while the preserving candidates leave balance 1. The [raw archive](POB017-DURABLE-RETRY-01/captured/histories.jsonl) records all 186 arm/mode histories, 588 delivered prefixes and the reopened state for each prefix.

The ordinary [positive body and refinement input](POB017-DURABLE-RETRY-01/captured/admitted.bpl) admits both preserving steps. An independent interpreter reads the exact submitted scalar code, checks the declared domain and compares all ten admitted step states per body. The [negative input](POB017-DURABLE-RETRY-01/captured/refused.bpl) differs on six of those states. The verifier confirms that key 0 with both current credit and prior result 1 receives code 17, which carries credit 2 and reply 1. Public refinement remains verified, but the changed body is rejected and commit returns `VerificationFailed`. The negative native observations use an explicitly separate ordinary plain-contract package with the same body, different claim identity and no obligations. Native artifacts report `unchecked`.

## Scope and reproduction

The verified condition covers the pure step with its stated input invariants. The storage harness supplies those inputs and independently checks their post-commit correspondence. SQLite here is a real file-backed, single-writer fixture with rollback journal DELETE and synchronous FULL. Simulated acknowledgment loss takes place after commit. The experiment does not exercise abrupt process or power loss, competing writers, real remote request identity, uncertain storage outcomes, receipt expiry, or a production receiver. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) preserve the independent evidence and verification boundaries. The broader [corpus criterion](../../research-management/registry/stage-1.json) remains open.

Use CPython 3.12.14 with SQLite 3.53.1, Rust 1.85.1 and the prepared Linux x86-64 server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1 with Boogie 3.5.5 and Z3 4.13.3. The [preregistration](POB017-DURABLE-RETRY-01/protocol.json), [bodies](POB017-DURABLE-RETRY-01/bodies.json), [runner](POB017-DURABLE-RETRY-01/check.py) and [receipt](POB017-DURABLE-RETRY-01/evidence.json) record the exact workload and observations. The [replay comparison](POB017-DURABLE-RETRY-01/replay-comparison.json) retains artifact hashes for both seeds. The two submitted queries, raw histories and semantic receipt projection match. The table reports categorical results without timing measurements.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB017-DURABLE-RETRY-01
out=$(mktemp -d)
PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=37 python3 "$study/check.py" "$out/captured" > "$out/evidence.json"
diff -qr "$study/captured" "$out/captured"
```
