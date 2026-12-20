# RT-07 — Dafny P05 recursive counts through the typed native Toolchain

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) treats proof guidance, native observations and executable correspondence as separate evidence. [Dafny P05](DAFNY-ACCEPTANCE-01/Cases.dfy) counts nodes of a binary tree with a structural decrease and an explicit U64 bound. The [transfer study](RT-07-DAFNY-TRANSFER-BOUNDARIES.md) checks structural ranks and a C fixture. Here a real recursive LLMLang source body counts through a read-only arena. The study checks its exact self-call binding, conditional native admission, structural proof and two optimization modes.

## Representation and obligations

The arena stores two child indices per node. The pair for each node follows both of its subtrees, giving postorder: left subtree, right subtree, then parent. The sentinel `-1` denotes an empty tree or child. Each nonempty child's index is strictly less than its parent's. The input fixture checks exact allocated-subtree coverage, no aliases in reachable nodes, strict decrease and unchanged memory. Two unrelated prefix nodes, when included, remain outside the selected root.

~~~mermaid
flowchart LR
    A["Original ordered tree and legal memory"] --> B["Postorder arena with exact child indices"]
    A --> L["Lean structural rank and bounded addition"]
    B --> V["Independently decode and count unique reachable nodes"]
    B --> T["Verify exact self-binding and build on native Toolchain"]
    L --> E["Compare expected count, arithmetic and scope"]
    V --> E
    T --> E
~~~

Lean proves that the recursive node count equals the length of the structural enumeration. It also proves that each nonempty child index is before the parent, including with a nonzero offset for the beginning of its subtree. Another theorem shows that both subtree counts and the intermediate sum `1 + left` fit whenever the total fits. The final unsigned conversion preserves the exact value under the Dafny bound below 2⁶⁴. These theorems assume a structural tree and do not validate arbitrary in-memory pointers.

The Toolchain's object view identifies one self-callee edge with an exact required contract. The two source call occurrences resolve to this same edge. In this profile the actual body has a reviewed raw-pointer boundary, an empty behavioral contract and no behavioral checks. The production disposition is `ASSUMPTIONS_RECORDED`. A native stack-depth bound, concurrent memory stability and certified source-to-proof encoding remain distinct from the theorem and the compiled fixture.

## Observations

The small corpus enumerates all 2,056 ordered tree shapes with zero through eight nodes. Each is encoded twice, with zero or two preceding arena nodes. Additional right-spine trees of depths 16, 32, 64, 128 and 256 are each encoded with both prefixes. The empty tree without a prefix uses a null pointer and never dereferences it.

| Typed variant | Calls per optimization | Incorrect counts per optimization |
| --- | ---: | ---: |
| Original left and right recursion | 4,122 | 0 |
| Reuse the left child instead of visiting the right, matching the Dafny mutation | 4,122 | 3,934 |

Both variants build successfully and both optimization profiles agree. The reference matches the separately decoded and counted tree for every input. The first fault has a two-node tree with an empty left child and a nonempty right child. The mutated body returns one instead of two. The other 188 inputs per optimization do not distinguish the fault, so admitting only symmetric or empty shapes would weaken the test. All 16,488 native calls preserve the input arena. No physical stack usage or runtime performance was measured.

This provides an observed production route for the exact recursive fixture together with a product-independent proof of the structural obligations. Native recurrence comparison does not prove the compiler for every recursive source or input. A future checked source mapping would have to bind the flat arena representation, arithmetic and each call occurrence to its proof context. Live authoring and readability remain unmeasured.

The [flat-arena follow-up](RT-07-DAFNY-P05-ARENA-PROOF.md) checks the two exact call operands against a Lean interpretation over the represented memory cells. It provides a subject-specific correspondence under explicit representation and machine bounds.

## Reproduce

Use the locked Toolchain server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. Configure the server's pinned solver environment. The [body template](DAFNY-P05-NATIVE-TREE-01/count.body.json), [proof](DAFNY-P05-NATIVE-TREE-01/Tree.lean), [runner](DAFNY-P05-NATIVE-TREE-01/run.py) and [receipt](DAFNY-P05-NATIVE-TREE-01/evidence.json) record exact identifiers, assumed boundaries, finite cases and digests. Input digest records contain prefix size, root, cell count and cells encoded as big-endian signed I64 words. The result digest records U64 words in the same input order. Two Python hash seeds reproduce the ledger. The diagram was checked against the production and independent paths. Hosted rendering was not tested.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-P05-NATIVE-TREE-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" > dafny-p05.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/evidence.json" dafny-p05.json
~~~
