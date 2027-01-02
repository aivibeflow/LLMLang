# RT-07 — Dafny P02 search completeness and typed native LLMLang

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) compares the same correctness obligations across Dafny and LLMLang. The [Dafny corpus](RT-07-DAFNY-ACCEPTANCE-CORPUS.md) verifies the complete original array method, including nonexistence of a match after a miss. The [transfer study](RT-07-DAFNY-TRANSFER-BOUNDARIES.md) checks the two discard lemmas and arithmetic progress in isolation. This study completes the search proof at the level of the recurrence and tests its actual typed LLMLang implementation at the native boundary.

## Claim and proof model

The subject searches an immutable, sorted prefix of I32 values. It returns an index containing the key or sentinel `-1` if the prefix has no match. Equal values can occupy several positions. The correctness requirement permits any matching position. A stronger replay checks that the model and native loop choose the exact same index. The C ABI admits a valid read-only array for the entire nonnegative I64 length. The harness also passes a null pointer at length zero, where the loop must perform no read. Sortedness, an unchanged allocation during the call, and validity of the range are premises.

~~~mermaid
flowchart LR
    D["Dafny P02 contract and lower-branch mutation"] --> L["Lean search model and invariant"]
    D --> S["Typed LLMLang loop and two mutants"]
    L --> P["Kernel checks hit, miss, and rank"]
    L --> C["Evaluate exact indices for the finite corpus"]
    S --> N["Build and call actual Linux ABI at O0 and O3"]
    O["Independent linear membership and unchanged-array oracle"] --> R["Compare observed results and reject faults"]
    C --> R
    N --> R
~~~

The loop maintains the half-open interval `[lo, hi)`. The invariant states that every original match in the declared prefix lies in this interval. Sortedness allows the low branch to exclude all positions through the midpoint and the high branch to exclude all positions starting at the midpoint. The width `hi - lo` decreases on both branches. An equal midpoint establishes the hit condition. An empty interval and the retained-match invariant imply the miss condition. Lean checks these implications for arbitrary natural bounds and reads satisfying sortedness on the prefix. A separate bound shows that the difference, midpoint and increment fit every supplied nonnegative machine limit that bounds `hi`. This supplies the arithmetic argument for the native I64 loop under the stated premises.

The model is a recursive form of the exact typed loop. The research check inspects the source against the model and tests actual ABI behavior against an independently implemented linear oracle. The Toolchain stores the exact implementation and reports `ASSUMPTIONS_RECORDED` for its raw pointer operation. The checked recurrence is separate from that Toolchain verdict. Full source-to-proof lowering and production pointer validity remain open.

## Native observations

The finite corpus contains all nondecreasing arrays of length zero through eight over five I32 values, all nine specified keys, and 119 additional observations over larger sizes and I32 extremes. The model and the independent linear oracle corroborate the native result and the observed read-only frame.

| Subject | Inputs per optimization | Outcome |
| --- | ---: | --- |
| Reference loop | 11,702 | Every exact index agrees with Lean and every result satisfies the linear reference. |
| Empty the remaining interval when the midpoint is too small | 11,702 | 1,315 false misses. The first is `[-3, -3, -1]` with key `-1`. |
| Replace the lower update with `lo = middle` | 1 | For Dafny's singleton `[1]` and key `2`, the child reaches the call and fails to return by the 1,000 ms deadline. |

The reference and early-exit control account for 46,808 native calls across O0 and O3, and the progress control contributes two isolated calls. Both profiles have equal categorical outcomes and ordered result digests. The early-exit mutant preserves termination and can still miss a present value. The exact Dafny stall mutation fails the progress premise because its singleton interval stays unchanged. The deadline observes the effect of that mechanism in the native run. It does not estimate execution time or establish descheduling behavior.

This case establishes a complete proof of the scoped recurrence and expands the evidence for its typed executable counterpart. The Dafny proof's array safety comes from its verified array model. The LLMLang replay relies on a valid raw memory prefix and finite cross-checks with the captured implementation. A certified renderer and a checked production representation of the stated invariant would be needed to transfer the full theorem to native LLMLang. No live authoring or participant outcomes were measured.

The [signed-loop follow-up](RT-07-DAFNY-P02-SIGNED-LOOP.md) matches the exact stored bodies to a signed step interpretation, checks read bounds and records checked witnesses for both mutations. It keeps the pointer and native correspondence premises explicit.

## Reproduce

Use the locked Toolchain server at repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. Set the pinned Boogie and Z3 environment for the server. The [typed body](DAFNY-P02-NATIVE-SEARCH-01/search.body.json), [Lean theorem](DAFNY-P02-NATIVE-SEARCH-01/Search.lean), [evaluator](DAFNY-P02-NATIVE-SEARCH-01/Evaluate.lean), [runner](DAFNY-P02-NATIVE-SEARCH-01/run.py) and [evidence](DAFNY-P02-NATIVE-SEARCH-01/evidence.json) preserve input and result digests, exact body identities, and proof assumptions. The diagram was checked against the two execution routes. Hosted rendering was not tested.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-P02-NATIVE-SEARCH-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" > dafny-p02.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/evidence.json" dafny-p02.json
~~~
