# POB-035 — Real-time order and FIFO replies in six overlapping queue histories

- **Registry study ID** `contract-corpus-routing/c3`
- **Research item** `POB-035-OVERLAPPING-QUEUE-01`
- **Status** Completed for the finite scalar encoding. The implementation-level concurrency route and broader criterion remain open.
- **Decision status** Exploratory
- **Baseline** `341e984f3976185cbcd00f98bedc462025aeb7d9`
- **Evidence** Ordinary Toolchain publication, exact Boogie input, compiled scalar observations and independent finite reconstruction
- **Updated** 2026-12-20

## Problem

[POB-035](cases/POB-035.json) starts with an empty queue and one completed enqueue of value 1 and one completed dequeue. A proposed linear order must honor real-time precedence (O1). The observed reply must be allowed by some legal FIFO order (O2). We asked whether the ordinary Toolchain can distinguish those two properties on the finite event roster and refuse publication when either required property fails.

The response-order and invocation-order candidates each pass both properties for all six histories. The always-empty variant fails O2 only. A control that changes the proposed order while preserving the reference replies fails O1 only. The experiment takes atomicity as a premise and supplies event positions as scalar arguments.

## Histories and independent specifications

`E` and `e` mark enqueue invocation and response. `D` and `d` mark dequeue invocation and response. There are exactly six permutations with each invocation before its response. `EeDd` forces enqueue first and `DdEe` forces dequeue first. The other four histories overlap, allowing either order. These are the two disjoint schedules and four overlapping schedules in the archived [composed oracle](composed_oracles.py). The strong contract admits the six histories only when the input `atomic` equals one. The same six histories at zero provide separate observations outside the premise.

An I64 return encodes both the proposed order and observed reply.

| Return | Proposed order | Dequeue reply |
| --- | --- | --- |
| 0 | Dequeue, enqueue | Empty |
| 1 | Dequeue, enqueue | 1 |
| 2 | Enqueue, dequeue | Empty |
| 3 | Enqueue, dequeue | 1 |

The independent oracle first collects all response-before-invocation edges, then tries the two orderings and replays FIFO using a list. It compares the proposed order with the legal order set for O1 and the observed reply with the set of all legal replies for O2. A third diagnostic asks whether the proposed order itself explains the reply. Under overlap, O1 and O2 can both hold even when the reply requires the other legal order.

```mermaid
flowchart LR
  schedule["Invocation and response event positions"] --> orders["Legal order set from real-time edges"]
  orders --> sequence["Replay each legal order on an empty FIFO"]
  order["Proposed order"] --> o1["O1 checks legal order membership"]
  orders --> o1
  reply["Observed dequeue reply"] --> o2["O2 checks existence of a legal FIFO reply"]
  sequence --> o2
  order --> coupled["Separate check of the proposed order and reply pair"]
  sequence --> coupled
  reply --> coupled
```

The diagram separates the two original obligations from the extra consistency diagnostic. A legal order is derived from observed endpoints under the explicit atomic profile.

## Method and controls

The [protocol](POB-035-OVERLAPPING-QUEUE-01/protocol.json) was recorded before running the [canonical candidate bodies](POB-035-OVERLAPPING-QUEUE-01/bodies.json). The [runner](POB-035-OVERLAPPING-QUEUE-01/check.py) authors ordinary provided and public contracts under three profiles, O1, O2 and both. For each of the four candidates it checks the exact stored body, interface binding, contract rows, saved conformance and refinement obligations, and the required commitment decision. It retains the actual emitted Boogie procedures and the source-confirmed counterexamples. For comparison it publishes the same four bodies in a separate package with empty contracts, then observes the exact C ABI results at O0 and O3 for six atomic and six non-atomic inputs per candidate.

The [separate audit](POB-035-OVERLAPPING-QUEUE-01/audit.py) reconstructs legal orders directly from the intervals. It checks the entire emitted input guard on 5,184 small diagnostic carriers per profile, and the selected guarantee on every encoded tag and adjacent invalid tag and error value within the admitted domain. It interprets all 12 actual Boogie bodies on all 12 recognized histories per body and compares the returned tags with both native modes. The plain package's ordinary verification status is `NO_OBLIGATIONS`. The built artifacts are explicitly `unchecked`.

The source baseline and prepared Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` agree on the selected server and library sources and dependency lockfile. Tool versions are CPython 3.12.14, Boogie 3.5.5, Z3 4.13.3, rustc 1.85.1 and Linux x86-64. The raw ledgers pin binary and source hashes. The two full replays use Python hash seeds 37 and 91. The first setup run reached all proof decisions and stopped at an unnecessarily small limit in the fixture for the shared library size. The completed runs removed that fixture limit and used the same proof and native subjects.

## Results

| Candidate | O1 only | O2 only | Both | Failed histories |
| --- | --- | --- | --- | --- |
| Response-order reference | Published | Published | Published | None |
| Invocation-order alternative | Published | Published | Published | None |
| Always empty | Published | Refused | Refused | O2 at `EeDd` |
| Reversed proposal, reference reply | Refused | Published | Refused | O1 at `EeDd` and `DdEe` |

Eight of twelve profiles publish. Every refinement result verifies because the provided and public declarations agree. The four refused profiles have body conformance failures. At the always-empty counterexample `EeDd`, enqueue has already responded before dequeue invokes. The candidate returns 2, proposing enqueue first and returning empty. The legal FIFO reply is 1. For the reversed proposal, the two disjoint schedules force the original order, so reversing that witness fails O1 while the reported reply retains a legal O2 explanation.

The valid response and invocation candidates choose different orders and replies on two of four overlapping histories, `EDde` and `DEed`. The always-empty candidate has two additional overlapping histories with a legal O1 proposal and a legal existential O2 reply whose pair disagrees with FIFO. The reversed-proposal control has that pair disagreement in all four overlapping histories. These diagnose the gap between the two original checks and an explicitly bound order/reply witness.

Each replay produces 96 native calls across two optimization modes. This includes 48 admitted and 48 outside-assumption observations. The [first ledger](POB-035-OVERLAPPING-QUEUE-01/evidence-37.json.gz), [second ledger](POB-035-OVERLAPPING-QUEUE-01/evidence-91.json.gz), [exact Boogie archive](POB-035-OVERLAPPING-QUEUE-01/wires.json.gz) and [audit totals](POB-035-OVERLAPPING-QUEUE-01/summary.json) preserve results, profiles and artifact identities. The two complete receipts and their corresponding ELF hashes agree byte for byte. The categorical decision table communicates the results directly.

## Related work and open boundary

[POB-008](POB008-SEQUENTIAL-FIFO.md) covers a different sequential FIFO domain. The [concurrent histories study](../RT-07/RT-07-DAFNY-CONCURRENT-FRAME-HISTORY-2026-11-25.md) and [four-counter histories](../RT-07/RT-07-FOUR-COUNTER-HISTORIES-2026-11-25.md) observe different native concurrency subjects. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) keep independent semantics and checked evidence distinct from trusted backend results.

This experiment covers the whole finite POB-035 history roster for a scalar encoding under the declared atomic premise. It trusts the pinned runtime Toolchain, Boogie and Z3 for publication and the selected scalar compiler for native observations. Implementation-level queue linearization, correspondence between live events and the scalar projection, weak memory and independently certified proof admission need separate evidence. The next relevant test captures invocation and response events from an actual concurrent queue and establishes its linearization-point and memory premises. The [corpus routing criterion](../../research-management/registry/stage-1.json) remains open.

## Reproduction

Use the baseline checkout, pinned executable environment and a separate path for the fixture if needed. Build with rustc 1.85.1 (`4eb161250e340c8f48f66e2b929ef4a5bed7c181`), with executable SHA-256 `f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed`. Use the prepared Boogie .NET runtime and Z3 libraries.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" \
    "$BOOGIE" "$Z3" "$out/wire-$seed" > "$out/$seed.json" || exit 1
done
diff -qr "$out/wire-37" "$out/wire-91"
cmp "$out/37.json" "$out/91.json"
gzip -dc "$study/evidence-37.json.gz" | cmp - "$out/37.json"
python3 -B "$study/audit.py" "$PWD" "$out/37.json" "$out/91.json" "$study/wires.json.gz"
```

The audit reproduces the nonvolatile outcome ledger and independently checks the archived Boogie input. The report and diagram were self-reviewed against Q1–Q5. Hosted Mermaid rendering and separate researcher review remain pending.
