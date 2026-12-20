# RT-01 T45 linked-list reversal

The [T45 assignment](../../../agent-test-tasks/examples/T45-linked-list-reversal.md) extends the [P04 link update](../../formal-verification/RT-07/RT-07-DAFNY-P04-ARENA-PROOF.md) from a local attachment to reversing a complete doubly linked chain. Each entry node has a stable nonzero ID and payload. The input is acyclic and both walks visit the same nodes in opposite order. The call exclusively borrows those nodes' link fields and the two endpoints. It must keep all payloads and IDs and leave unrelated records untouched.

The candidate saves the original endpoints. At each node it reads both links, swaps them and follows the saved original next link. Once the original chain is exhausted it writes the endpoints in reverse order. It allocates no nodes and does not touch payload storage. Following the new next link would revisit the processed part of the chain. Updating only the next links would let a forward-only check accept a structure with stale reverse links. The candidate can temporarily leave the descriptor and the node links out of agreement. The input's exclusive access premise rules out observing that intermediate state.

```mermaid
flowchart LR
    E["Save entry head and tail"] --> H{"Current ID is nonzero?"}
    H -->|Yes| R["Read original prev and next for this ID"]
    R --> L["Swap the two link fields"]
    L --> N["Continue at saved original next"]
    N --> H
    H -->|No| D["Swap the descriptor endpoints"]
    D --> B["Return with both walks reversed"]
```

The [Lean model](T45-LIST-REVERSAL-01/Chain.lean) derives the previous and next fields of each row from the entry ID list. Reversing the list and interchanging the row links gives the same rows. For a list with no repeated IDs, the saved next link follows the remaining entry list despite earlier changes. The unprocessed suffix shortens by one per edit. Lean proves that each admitted node's links swap once, every payload stays fixed and an ID outside any processed prefix retains its entire cell. Reversed endpoints are the original last and first IDs and the resulting rows describe both directions of the reversed unique sequence. The proof includes an empty list and a two-node forward-only counterexample.

The actual Toolchain publishes typed Unit bodies, and the inspection binds the exact ordinary body to the Lean source and its scope. Native IDs use a flat slot layout with two contiguous U64 link cells for each admitted ID from 1 through capacity. Zero encodes absence. The proof checks the corresponding signed offsets under the flat address-span premise. Sparse logical IDs that cannot fit the native arena require a different resolver. The production verifier records `ASSUMPTIONS_RECORDED` for unsafe source. The source interpretation, borrow lifetime, absence of concurrent observers and compiler preservation of access boundaries remain premises.

## Native observations

The runner exercises all 1,957 permutations of every subset of six distinct IDs from a nine-slot arena, with two payload patterns including repeated values and both I64 limits. At each of O0 and O3 it checks 3,914 cases per route. The native reference yields the expected endpoints and both complete walks, leaves every unrelated slot and the buffer sentinels unchanged, and restores the original state after a second reversal. The independent walker refuses an out-of-scope or repeated ID and caps traversal at the entry length plus one. The instrumented route records 19,572 visited nodes per optimization with the expected old and resulting link values. It includes the directed chain 8 → 2 → 9.

The forward-only control passes every forward walk. It fails the reverse walk on all 3,900 multi-node cases per optimization. Including empty and singleton cases distinguishes expected no-change behavior from the multi-node negative control. The ordered observations are from a source-instrumented variant with a separate monitor buffer. They do not assert an instruction-level trace of the uninstrumented binary or a concurrency experiment.

The [organizer-control replay](RT-01-T45-ORGANIZER-CONTROLS.md) checks the ten public cases, including an observed inconsistent intermediate link pair and native identity and premature-stop controls.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [candidate](T45-LIST-REVERSAL-01/reverse.body.json), [runner](T45-LIST-REVERSAL-01/run.py) and [receipt](T45-LIST-REVERSAL-01/evidence.json) retain tool and subject identities, proof axioms, representative records and ordered observation digests. Lean reports only `propext`, `Classical.choice` and `Quot.sound` where needed. Counts are exhaustive for the declared finite domain.

```sh
fixture=research/language-design/RT-01/T45-LIST-REVERSAL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

Both seeds produced identical receipts. The diagram was checked against the source control flow and the entry-order theorem. Hosted rendering was not tested.
