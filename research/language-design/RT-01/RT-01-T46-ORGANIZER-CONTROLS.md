# RT-01 T46 — Public AVL-tree organizer controls

The [T46 assignment](../../../agent-test-tasks/examples/T46-balanced-search-tree.md) requires AVL balance, strict signed ordering, preservation of the whole owned node set, correct size and height caches, and an exact in-order scan. The [ten public organizer rows](../../../agent-test-tasks/secret.md#t46-balanced-search-tree) expose cases where some of these properties hold while others fail. This replay qualifies those rows for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The runner republishes the exact [T46 reference subject](RT-01-T46-AVL-TREE.md) with its typed routines and recursive dependencies. It compares O0 and O3 insertion results against separately specified shapes, computes size and height by visiting each reachable native node once, and verifies that the scan returns the exact sequence and count. The negative controls separately inject an outdated cache, a reported count based on the wrong subtree, and an explanatory same-node recursion edge with a different source identity.

```mermaid
flowchart LR
    K["Pinned public input and expected shape"] --> N["Run exact native insertion and scan"]
    N --> H["Recalculate ownership, size, height and order"]
    N --> C["Compare the scan sequence and count separately"]
    K --> D["Challenge stale cache, count and recursive decrease"]
    H --> R["Record each control outcome"]
    C --> R
    D --> R
```

The arena owner is identified by its occupied slots and the unique traversal from the root. An insertion count cannot compensate for a missing middle subtree. The independent traversal also allows the calibrated count-only result to differ while the sequence remains correct.

| Organizer row | Observation |
| --- | --- |
| T46.01 | The empty scan returns no keys and count zero. The minimum I32 key becomes a leaf of size and height one. |
| T46.02–T46.05 | All four rotation shapes, including their transferred middle subtrees, match exactly. All six owned keys appear in the output of each scan. |
| T46.06 | Inserting into the shallow side keeps the height at three and raises the root size from six to seven. The independent cache check rejects the outdated size. |
| T46.07 | The native sequence has six keys and count six. Duplicating the left count at the root yields the distinguishable reported count seven. |
| T46.08 | The duplicate key leaves the root, occupied slots, links and caches identical and records no allocation. |
| T46.09 | Both I32 limits remain ordered. The near-maximum key is inserted at the required ordered position. |
| T46.10 | The reference scan terminates with count three. The changed recursion rule sends a node to itself and leaves its structural rank unchanged. It also changes the source identity, so the original proof binding cannot serve the changed subject. |

Both optimizations produce the same recorded outcomes. The count-only fault and recursion-edge challenge are independent controls. The latter checks identity and the failed rank condition without executing an unbounded recursive call or asserting a production cache verdict. It supplements the [original proof and complete bounded tree replay](RT-01-T46-AVL-TREE.md). These public controls yield no participant or sealed-variant observations.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The [runner](T46-ORGANIZER-CONTROLS-01/check.py) and [receipt](T46-ORGANIZER-CONTROLS-01/evidence.json) retain the native nodes and cache fields, exact cases, proof-scope controls and source identities. Both hash seeds reproduce the receipt. The diagram was inspected against the runner. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T46-ORGANIZER-CONTROLS-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" > "$out"
cmp "$study/evidence.json" "$out"
```
