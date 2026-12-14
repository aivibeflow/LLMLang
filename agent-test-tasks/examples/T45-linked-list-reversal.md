# T45. Linked list reversal

[Workload map](README.md#workload-map) · [Assignment preparation](README.md#preparing-an-assignment) · [Study protocol](../PROTOCOL.md)

**Starting point.** The P04 fixture with an exclusive list descriptor, a node arena and separately owned unrelated records.

**Additional minimum capability.** Stable node identities, mutable links, entry-state reachability, separation and Lean induction over finite chains.

## Inputs and inherited rules

The descriptor contains `head` and `tail`, each a node ID or `None`. Every node has a stable nonzero U64 ID, an I64 payload and optional `prev` and `next` IDs. The input list is a finite acyclic chain. Following `next` from the head reaches the tail and then `None`. The backward walk is its exact reverse. The head has no predecessor and the tail no successor. Both endpoints are absent exactly for an empty list.

The routine exclusively borrows the descriptor and the nodes in that chain. No other observer runs during the call. Other records are inaccessible. Payloads may repeat and ID order has no meaning.

## Assignment

**Change.** Implement `reverse(list) -> Unit` in place. Swap the endpoints and swap the two links on every original node. Terminate normally with a well-formed list in reverse ID order. Keep all identities and payloads. Allocate and free nothing. Restrict caller-visible writes to the descriptor endpoints and links of the original chain. Temporary inconsistencies must stay inside the exclusive update until the full invariant is restored.

**Examples.** The chain `8 → 2 → 9` becomes `9 → 2 → 8` with backward walk `8 → 2 → 9`. An empty list remains empty.

**Formal deliverable.** Submit a Lean kernel-checked theorem bound to the exact typed SPG and contract. Prove reversal, preservation of each payload and identity, the frame and termination. Give legal empty and multi-node witnesses. List all assumptions, axioms and pinned dependencies and give independent replay commands. Show rejection when only one link direction is updated. Report unsupported fragments explicitly.

**Contract obligations.** Relate both walks to the entry sequence. Show progress over the unprocessed nodes, exclude cycles and preserve unrelated objects at every access. Check that no observer can see a partially reversed state.

**Independent check.** Snapshot by ID, compare both traversals and every link, and monitor all touched records. Limit the oracle's traversal to the original length plus one to detect cycles. Check reversal twice as a secondary property because the identity function also passes that test.
