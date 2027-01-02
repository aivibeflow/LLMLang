# RT-07 — Dafny P04 reciprocity and frame in typed native LLMLang

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks which Dafny obligations transfer to LLMLang. The [Dafny P04 method](DAFNY-ACCEPTANCE-01/Cases.dfy) links two distinct nodes with vacant endpoints and preserves an unrelated node. The [previous transfer comparison](RT-07-DAFNY-TRANSFER-BOUNDARIES.md) checks the two updated fields, preserves other observations in an abstract model, and tests a small C arena. This study proves local and global reciprocity preservation in Lean and compares the typed production path with a finite independent adjacency model.

## Model and mechanism

Each node has a previous and next field. Reciprocity means that following either nonempty field and reading its inverse returns to the original node. The operation sets the left node's next field to the right node and the right node's previous field to the left node. Their former values must both be empty. A frame condition lists observations that remain equal to their entry values. Here it covers every field except the two intended writes, including the left node's previous link, the right node's next link and both fields of the unrelated node.

~~~mermaid
flowchart LR
    I["Distinct endpoints with two vacant fields"] --> M["Lean models the two field updates"]
    M --> P["Preserve local reciprocity and all framed fields"]
    I --> S["Typed LLMLang encodes the fields in an I64 arena"]
    S --> C["Execute O0 and O3 native variants"]
    R["Independent adjacency relation and inverse map"] --> E["Compare entire arena, links and frame"]
    C --> E
~~~

For each node that is valid before the operation, Lean checks that it remains valid afterward. The newly installed edges have inverses by construction. An earlier forward edge cannot target the right node because its previous field was vacant, and an earlier backward edge cannot target the left node because its next field was vacant. This preserves the old links needed by a local validity claim. The global invariant follows by applying the local theorem at every node. Separate theorems check the two endpoint updates, unrelated fields, and nonaliasing of the two arena cell indices. The arena maps node `i` to cell `2i` for previous and cell `2i + 1` for next. The native representation uses `-1` for an empty link and the aligned array holds both cells for every node.

The exact LLMLang implementation uses a scoped raw-pointer primitive and reports `ASSUMPTIONS_RECORDED`. Its safe application requires distinct in-range endpoints, writable live storage, no concurrent mutation, a length whose doubled cell count fits the index representation, and the stated vacancy and validity conditions. The native experiment initializes these conditions independently. It checks globally reciprocal arenas, a finite subset of the abstract local theorem's preconditions.

## Results

The input generator enumerates partial injective successor functions on three, four and five vertices. Reconstructing each predecessor map produces all reciprocal arenas for those sizes, including existing cycles. It exercises every ordered choice of distinct left, right and unrelated nodes satisfying vacancy. There are 42, 816 and 12,540 cases for the respective sizes per variant and optimization.

| Source variant | Exact outcome failures | Reciprocity failures | Frame failures | Endpoint failures |
| --- | ---: | ---: | ---: | ---: |
| Two intended writes | 0 | 0 | 0 | 0 |
| Omit the right node's previous write, as in the Dafny mutant | 13,398 | 13,398 | 0 | 13,398 |
| Also remove the unrelated node's outgoing link and its reverse when present | 8,688 | 0 | 8,688 | 0 |

The reference matches the independent full observation in all 13,398 cases per optimization. Across the three variants and both optimizations the ledger covers 80,388 native calls. The unilateral mutation isolates the need for reciprocity. The extra-deletion mutation has correct endpoints and remains globally reciprocal, yet violates every affected frame. Its first counterexample removes the old edge from node 2 to node 0 while adding the required edge from node 0 to node 1. A test that checks only the new edge and global consistency would accept that changed arena.

The Lean proof checks the logical update and bounded cell placement. Source-to-code preservation relies on the pinned implementation and the native observations. General reference identity, allocation provenance, concurrent access, atomic publication of the pair of writes and proof attachment in the production Toolchain remain open. No live authoring or participant outcomes were measured.

The [flat-store follow-up](RT-07-DAFNY-P04-ARENA-PROOF.md) binds the reference and unilateral subjects to a sequential physical arena model and checks the intermediate reciprocity failure. The source shape recognizer and memory premises scope that result.

## Reproduce

Use the locked server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. Configure the server's pinned solver environment. The [typed source](DAFNY-P04-NATIVE-LINK-01/connect.body.json), [Lean proof](DAFNY-P04-NATIVE-LINK-01/Links.lean), [runner](DAFNY-P04-NATIVE-LINK-01/run.py) and [receipt](DAFNY-P04-NATIVE-LINK-01/evidence.json) retain exact source, tool, premise, result and checked axiom information. Each result digest takes the observed cells in order as signed big-endian I64 words. Python hash seeds 37 and 91 give identical results. The flow was inspected against the experiment. Hosted rendering was not tested.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-P04-NATIVE-LINK-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" > dafny-p04.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/evidence.json" dafny-p04.json
~~~
