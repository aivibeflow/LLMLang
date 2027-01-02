# T46. Balanced search tree

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** An empty implementation of an ordered set with owned binary nodes. This extends the P05 recursive traversal case with insertion and rotations.

**Additional minimum capability.** Recursive data, ownership transfers, checked arithmetic, structural induction and proof of correspondence between typed SPG and Lean.

## Inputs and inherited rules

A valid tree is finite, acyclic and unshared. Each node has a signed I32 key, left and right children and exact U64 size and height caches. Empty children have size and height zero. Node size is one plus the two child sizes. Height is one plus the larger child height. Every left key is strictly smaller than its ancestor at this split and every right key strictly larger. The heights of siblings differ by at most one at every node. The harness supplies a valid tree and one I32 key. Assume sufficient stack and storage.

## Assignment

**Change.** Implement `insert(tree, key)` returning the resulting tree and a Boolean reporting whether a new key was inserted. Descend by key, leave a duplicate unchanged and insert a new key at a leaf position. Restore caches and AVL balance bottom-up. For left excess rotate right, first rotating the left child left if its right subtree is taller. Use the mirror rule for right excess. Preserve every transferred subtree. The exact resulting shape is observable.

Implement `scan(tree)` for any valid tree, including the result of insertion. A recursive in-order traversal returns the sequence of keys and a U64 node count computed by visiting both children independently of the size cache. It leaves the entire tree unchanged.

**Examples.** Inserting 2 into root 3 with left child 1 yields root 2 with children 1 and 3, size 3, height 2 and `true`. Scanning yields `([1,2,3],3)`. Reinserting 1 returns the same tree and `false`. Scanning an empty tree yields `([],0)`.

**Formal deliverable.** Supply a Lean kernel-checked proof for all valid trees and keys, bound by checked decoding to the exact typed SPG bodies, contracts and recursive dependencies. Prove the traversal theorem separately, then compose it with insertion. Exhibit nonvacuous empty, duplicate and asymmetric rotation cases. List assumptions and axioms, pin tools and inputs, and provide independent replay commands. Include negative controls for an omitted child and a stale proof after a rotation changes. Mark unsupported recursion, ownership or correspondence explicitly as `unsupported`.

**Contract obligations.** Establish strict global order, exact membership and multiplicities, complete ownership, cache equations, balance and the specified rotation choices. Prove each recursive descent decreases on a proper subtree. Bound counts, heights and intermediate arithmetic, including at the I32 extremes. The returned count must equal the length of the traversal and the number of distinct keys.

**Independent check.** Reconstruct sizes and heights without reading caches. Compare traversal with an independently sorted set and compare shapes after all four rotation cases. Include asymmetric subtrees, ties on duplicate insertions and moves of a nonempty middle subtree. Check that the proof binds the actual recursive calls.
