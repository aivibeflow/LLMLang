# RT-07 — Dafny P03 ordered prefixes, multiplicity and native range frames

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) compares the same proof obligations through candidate language and verification paths. [Dafny P03](DAFNY-ACCEPTANCE-01/Cases.dfy) sorts a selected subrange and preserves its multiset and the surrounding values. The [transfer study](RT-07-DAFNY-TRANSFER-BOUNDARIES.md) checks the two-cell swap lemma with small C observations. This study checks the minimum-selection invariant, multiset preservation over a complete abstract trace, and actual typed LLMLang source on every observed prefix of the native sort.

## Obligations and observations

A frame specifies which observations must be unchanged outside the selected interval. Multiplicity means that every distinct value has the same number of occurrences before and after the sort, regardless of ordering. At each outer step the scan finds a minimum among the unprocessed entries, swaps it into the current position and moves the boundary. The completed prefix is ordered and no value in it exceeds a value in the remaining region. Both loops decrease a finite remaining width. The full run uses exactly the requested number of selection passes. A bounded mode returns after a specified number of passes, making every intermediate prefix observable through the same compiled path.

~~~mermaid
flowchart LR
    A["Exact input array and selected interval"] --> S["Typed LLMLang selection loop"]
    S --> P["Stop at a selected pass boundary"]
    P --> X["Capture complete native array and pass count"]
    A --> O["Sort independently and preserve the original multiplicities"]
    A --> B["Lean proves minimum selection and abstract trace properties"]
    O --> C["Compare prefix order, multiplicity and outside fields"]
    X --> C
    B --> C
~~~

Lean checks that the candidate minimum remains valid after another element enters the scanned interval. The checked swap preserves the multiset even with intervening positions. A complete abstract trace that selects a minimum and retains a permutation of the remaining values then yields both ordering and multiplicity. A separate theorem binds the untouched prefix and suffix to the original range. The abstract trace proof assumes that the concrete loop has those steps. The finite native checks exercise that correspondence but do not certify the compiler or pointer layer.

The Linux ABI takes a mutable I32 allocation and nonnegative I64 start, length and pass budget. The harness supplies allocations covering the requested interval, with `start + len` representable in I64, and no competing access. It observes the full allocation after each call, including the original fields outside the range. The empty interval over an empty array passes a null pointer and performs no reads or writes. The Toolchain stores the exact typed body and an `ASSUMED` raw-memory boundary, and reports `ASSUMPTIONS_RECORDED`.

## Results

The generator enumerates all arrays of lengths zero through six over three repeated values and two longer arrays with descending entries and I32 boundary values. It tests every legal subrange, including empty and full ranges, and every stopping budget from zero through the range length.

| Subject | Native calls per optimization | Complete calls | All multiplicity failures | Complete multiplicity failures |
| --- | ---: | ---: | ---: | ---: |
| Correct swap | 79,456 | 27,262 | 0 | 0 |
| Write the minimum into both positions, matching the Dafny mutation | 79,456 | 27,262 | 29,791 | 8,697 |

All 317,824 native calls across the two variants and two optimization levels preserve the outside frame. The correct body matches the independently sorted prefix and original multiplicities for every stopping point. The faulty body still preserves ordering and the separation of its actual prefix from the remaining suffix, and every complete result is sorted. In the first fault, swapping `[0, -1]` replaces both values with `-1`; the result is ordered and loses the zero. Checking only order and the write frame misses these failures. Both optimization profiles produce identical exact observations within each variant.

The result supports carrying distinct ordering, multiplicity and frame obligations through a typed bounded-memory adapter. It leaves reusable source extraction, production raw memory proof and the general source-to-proof relation open. No latency, human readability or agent repair data were measured.

The [ordered-pass follow-up](RT-07-DAFNY-P03-ORDERED-PASSES.md) relates the exact typed subjects to the minimum scan, ordered physical stores and a budgeted trace under a scoped memory interpretation.

## Reproduce

Use the locked Toolchain server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. Configure the server's pinned solver environment. The [typed body](DAFNY-P03-NATIVE-SORT-01/sort.body.json), [Lean proof](DAFNY-P03-NATIVE-SORT-01/Range.lean), [runner](DAFNY-P03-NATIVE-SORT-01/run.py) and [ledger](DAFNY-P03-NATIVE-SORT-01/evidence.json) retain the tools, exact bodies, checked assumptions and finite observations. The result digest encodes length, start, end and completed passes as big-endian U32 values, followed by the observed signed I32 cells. Two Python hash seeds reproduce the ledger. The diagram was checked against the runner, and hosted rendering was not tested.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-P03-NATIVE-SORT-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$LEAN" > dafny-p03.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/evidence.json" dafny-p03.json
~~~
