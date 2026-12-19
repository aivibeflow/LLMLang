# RT-01 T46 AVL insertion and uncached traversal

The [T46 assignment](../../../agent-test-tasks/examples/T46-balanced-search-tree.md) extends [P05 recursion](../../formal-verification/RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md) to insertion in an owned AVL search tree. An AVL tree has sibling heights differing by at most one at every split. The result preserves strict I32 order, introduces exactly one new key or leaves the entire duplicate tree unchanged, and applies the specified single or double rotation. In-order traversal must return the sequence and the count by visiting both children. Neither traversal quantity depends on a cache.

The candidate uses a flat arena with five I64 cells per node: the widened I32 key, two child indices and exact size and height. The signed index −1 denotes an empty child. A free slot receives a new node, and the allocation counter distinguishes insertion from a duplicate. The fixtures admit two separate valid spans for the arena and the allocation counter and require a free slot and enough stack. Within such a flat byte extent the nonnegative cache values and cell offsets fit their signed representation, even though the abstract contract uses U64 caches. A scan exports a U64 count and writes widened keys to a separate output span of sufficient capacity. It computes the left count first so the right output begins after the parent key.

```mermaid
flowchart LR
    A["Descend left or right by I32 key"] --> B{"Duplicate or empty child?"}
    B -->|Duplicate| U["Return original subtree and allocation count"]
    B -->|Empty child| C["Initialize one free node"]
    C --> P["Return through saved parent frames"]
    P --> H["Compare child heights"]
    H -->|Balanced| F["Refresh size and height"]
    H -->|One side is too tall| R["Single rotation or child rotation then parent rotation"]
    R --> M["Transfer the middle subtree and refresh both caches"]
    F --> S["Scan both children independently of caches"]
    M --> S
```

Right rotation transfers the promoted node's former right child to the demoted node's left edge. Left rotation has the mirrored transfer. A double rotation uses this same operation twice. The [Lean model](T46-AVL-TREE-01/Tree.lean) proves exact traversal and structural count separately. Each rotation preserves the entire in-order sequence. The balance proof handles all four choices and proves the insertion result is balanced and grows by at most one level. An independent ordering proof preserves strict in-order comparisons. Composing the two with the count theorem proves the insert flag, exact multiplicities and composed traversal count. Recursive calls use proper subtrees with decreasing structural size. A machine arithmetic lemma bounds cell offsets and counts under the arena extent premise. Empty, duplicate and asymmetric rotation examples are kernel checked.

The replay checks the full canonical stored bodies and signatures, exact direct dependencies including recursive self-edges, and required contract identities. A changed rotation invalidates the research binding even while the caller's source text stays the same. The verifier reports `ASSUMPTIONS_RECORDED` for unsafe source. The exact-data check does not certify the general SPG decoder or prove the flat arena ownership representation and native compiler simulation in Lean. Those are correspondence requirements beyond this evidence. The recursive proof proves the declared structural source model; the native replay separately checks the arena's ownership, caches and outputs.

## Native observations and faults

Per optimization, each variant checks 21,366 insertions into all admitted AVL shapes over subsets of nine I32 keys with initial length 0–7. This includes 8,865 fresh keys and 12,501 duplicate requests. The reference agrees with a separate immutable shape oracle on all four rotation choices, 1,056 cases of each and 168 cases of each with a nonempty transferred middle subtree. The arena checker independently recomputes size and height at every reachable node, rejects aliasing and cycles, checks exact retained slot keys and compares the returned sequence with the distinct sorted set.

Each variant and optimization also scans the 2,374 original shapes twice. The cache-poisoning control replaces both stored cache values while keeping the links intact. It probes the source path's independence from caches outside the valid-tree premise. The reference returns exactly the same observed sequence and count, including an empty scan that evaluates no memory.

| Variant | Native outcome per optimization |
| --- | --- |
| Reference | All 21,366 post-insertion shapes and scans agree. No detached nodes, wrong membership or wrong scans. |
| Drop the middle subtree | 672 allocations become unreachable and membership is wrong although the resulting reachable trees retain valid caches and AVL balance. |
| Visit the left child twice | 21,348 post-insertion traversals disagree with exact in-order observation. Insertion itself still matches. |

A valid-looking balanced shape and locally correct caches do not establish complete ownership. The controls identify distinct proof obligations for subtree transfer and exact traversal. The stale receipt check concerns the research binding and does not claim the production verifier accepted a transferred closed proof.

The [public organizer-control replay](RT-01-T46-ORGANIZER-CONTROLS.md) checks each named rotation shape, the height-neutral ancestor size change, the count-only failure and the changed recursion edge.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [source templates](T46-AVL-TREE-01/), [runner](T46-AVL-TREE-01/run.py) and [receipt](T46-AVL-TREE-01/evidence.json) retain exact tool and subject identities, the recursive dependency graph, proof axioms, denominators, representative rotation cases and ordered observation digests. The axioms are `propext`, `Classical.choice` and `Quot.sound` where needed. Counts are exhaustive in the finite matrix.

```sh
fixture=research/language-design/RT-01/T46-AVL-TREE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

The two hash seeds produced identical receipts. The diagram was checked against the insertion and read-only traversal boundaries. Hosted rendering was not tested.
