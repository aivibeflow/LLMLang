# RT-00 — Claim audit for public verification studies T44–T55

[PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules) calls for reading the evidence supporting substantive claims. This pass checks selected program, artifact and protocol claims from eleven public development studies at `d1561eea0ea9af6dca9a6495ffbf5a521141b74a`. It continues the [T40, T41 and T43 audit](RT-00-ORDER-AND-TRACE-CLAIM-AUDIT.md). [T51](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) already has separate bounded pilot evidence and is outside this cohort.

The runner reads immutable Git blobs, checks producer SHA-256 bindings, and applies separate computations to individual claims. A replay of each original producer can also exercise its proof toolchain and execution environment. This pass instead reconstructs selected totals and checks observations from recorded intermediates, to detect errors that a repeat of the original validator could share.

```mermaid
flowchart LR
    Git["Pinned report, receipt and producer blobs"] --> Identity["Match every declared producer digest"]
    Identity --> Math["Derive finite counts and selected expected results"]
    Identity --> Artifacts["Compare retained model, IR and linked bytes"]
    Identity --> Traces["Check recorded state transitions and negative controls"]
    Math --> Claims["Scope each claim to its observed boundary"]
    Artifacts --> Claims
    Traces --> Claims
```

The diagram describes the audit pipeline. Each route uses a different observable. For example, a linked byte match establishes the tested machine-code identity, while a refund history needs both store logs to support a conservation claim.

| Source | Reconciliation and evidence class | Boundary or falsifier |
| --- | --- | --- |
| [T44 unsigned sorting](../../language-design/RT-01/RT-01-T44-UNSIGNED-SORT.md) | An independent selection loop reconstructs 10,791 inputs per build, native read counts, 2,405 sorted-but-wrong-multiplicity controls and 4,150 restored out-of-frame writes. | A changed multiplicity or a read/write outside the admitted range fails the corresponding claim even if the final view is sorted. The enumeration covers lengths through four. |
| [T45 list reversal](../../language-design/RT-01/RT-01-T45-LIST-REVERSAL.md) | The number of distinct active node orders and pool sizes gives 3,914 layouts, 19,572 visits in the instrumental build and 3,900 multi-node forward-only controls. A three-node witness checks both link directions. | Reciprocal disagreement after a forward traversal falsifies the contract. The receipt uses flat IDs under exclusive access. |
| [T46 AVL insertion](../../language-design/RT-01/RT-01-T46-AVL-TREE.md) | A height recurrence counts 2,374 admitted trees and 21,366 insertion inputs. The finite faulty runs report 672 membership disagreements. The retained rotation witness detaches key `-8`. | A key that disappears from the reachable set falsifies the insertion claim even when reachable balance and stored heights agree. |
| [T47 wide allocation](../../language-design/RT-01/RT-01-T47-WIDE-ALLOCATION.md) | Exact fractions reconstruct rounded or allocated results for six directed receipt inputs within the 1,863-input native sample. A distinct binding selects the midpoint mutant. | A tied remainder assigned against the named rule falsifies the directed claim. General optimality for the production implementation requires additional proof. |
| [T48 chunk equivalence](../../language-design/RT-01/RT-01-T48-CHUNK-EQUIVALENCE.md) | Cut-set counting gives 24,775 partitions and 395,950 input scenarios per optimization. The reordered control has 108,124 failures with equal ending balances. The encoded symbolic magnitude is 9,223,372,043,297,226,750. | Reordering two observable outcomes falsifies trace equivalence even with an equal final balance. The wide result is a symbolic merge of two summaries. |
| [T49 checked division](../../language-design/RT-01/RT-01-T49-CHECKED-DIVIDE-IR.md) | Six generated artifacts match their recorded bytes. The actual LLVM diff changes one instruction and an independent count gives 3,135 saved divide operations in the bounded domain. | Changed operands or a changed failure/effect trace require new correspondence evidence. The receipt covers one named rewrite. |
| [T50 linked copy](../../language-design/RT-01/RT-01-T50-LINKED-COPY.md) | The audit decodes the retained ELF program headers, binds the 198-byte entry and 61 reachable instruction starts, and checks three retained loaded-address examples and eight relocation records outside the entry. | An observed PC outside the closed entry or a changed loaded entry invalidates the measurement binding. Full exact instruction-to-proof correspondence remains open. |
| [T52 generation queue](../../language-design/RT-01/RT-01-T52-GENERATION-QUEUE.md) | The retained model digest matches and the native histories show each of two named consumers winning its forced ordering. | A second successful claim of the same ticket, or a successful stale slot claim after generation reuse, falsifies the bounded protocol. The finite graph has 980 states. |
| [T53 quota transfers](../../language-design/RT-01/RT-01-T53-QUOTA-TRANSFERS.md) | Independent enumeration gives 1,296 seeds, 352,000 first decisions and 588,992 replay no-ops. Both native thread orders and the close/move scenario retain charge conservation across 14 logged steps. | Relocating historical spent capacity or changing the state during decision replay falsifies the ledger claim. Fairness search traces and search counts are retained separately. |
| [T54 distributed payment](../../language-design/RT-01/RT-01-T54-DISTRIBUTED-PAYMENT.md) | Independent summation of both append-only store histories reconstructs the wallet, escrow and bank balances across 42 recorded O0 steps, including 13 process exits. A retained TLC back edge represents a missing-reply cycle. | A pre-commit exit with a changed durable row, or a refund plus committed credit yielding excess money, falsifies the corresponding claim. |
| [T55 scheduler refinement](../../language-design/RT-01/RT-01-T55-SCHEDULER-REFINEMENT.md) | The abstract module matches its instantiated copy. The native commit pair begins with equal visible fields and differing pending-signal fields, then reaches different visible results. Four counterexample classes are checked in the recorded graph. | Erasing the pending field as a simple stutter changes the possible successor at park commit. The finite concrete graph contains 3,208 states. |

This is a source and evidence review performed during development. It does not replace each original Lean or TLC replay, independent human review, live or sealed participant evaluation, or general production verification. No accepted design changes. The useful next boundary for verification is a checked connection between production inputs, modeled states and actually loaded instructions, especially where one passing observation could hide a change in event order or write effects.

## Reproduce

Use Git 2.56.1 and CPython 3.12.14 with the pinned commit present. The [runner](FORMAL-PUBLIC-CLAIMS-01/check.py) and [receipt](FORMAL-PUBLIC-CLAIMS-01/evidence.json) preserve the checks and all 111 exact input identities. The two hash seeds produced the same receipt. The diagram was inspected against the runner. Hosted Mermaid rendering was not exercised.

```sh
study=research/research-management/RT-00/FORMAL-PUBLIC-CLAIMS-01
out=$(mktemp)
PYTHONHASHSEED=37 python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
PYTHONHASHSEED=91 python3 -B "$study/check.py" > "$out"
cmp "$study/evidence.json" "$out"
```
