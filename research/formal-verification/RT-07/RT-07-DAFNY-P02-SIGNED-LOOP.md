# RT-07 — Signed binary-search correspondence for the Dafny P02 subjects

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks which obligations transfer from Dafny to LLMLang. The [Dafny corpus](DAFNY-ACCEPTANCE-01/Cases.dfy) checks the original binary-search method, and the [typed native study](RT-07-DAFNY-P02-NATIVE-SEARCH.md) compares exact outputs with a checked natural-index recurrence and a linear scan. This follow-up adds an explicit signed body interpretation linked to three exact published LLMLang subjects. It addresses arithmetic, control flow and the concrete address of each element read.

## Interpreted loop and its proof

The loop searches the half-open interval `[lo, hi)`, starting at `[0, len)`. In the signed source, the element offset is `lo + (hi - lo) / 2`, with division truncating toward zero. Because the body executes only when `lo < hi`, the dividend is nonnegative and the signed midpoint equals the natural-index expression. When the input length fits nonnegative I64, the difference, quotient, sum and lower bound increment all fit. The checked forward step preserves the current interval bounds and strictly decreases its width whenever it continues. The mathematical signed model uses an immutable read function for the live prefix. The caller must supply a stable, readable allocation, valid pointer arithmetic and nondecreasing I32 values within that prefix. The C ABI supplies an I32 key.

~~~mermaid
flowchart LR
    S["Read exact published source and signature"] --> M["Recognize full loop and select lower-update mode"]
    M --> A["Interpret signed guard, arithmetic, address and action"]
    A --> R["Reference: prove progress and match natural search"]
    R --> P["Correct result and every read inside the prefix"]
    A --> F["Controls: false miss and unchanged singleton state"]
    N["Native O0 and O3 replay"] --> O["Check final results and bounded stall observation"]
    P --> O
    F --> O
~~~

The signed interpretation has one transition per guard evaluation. Its active transition reads exactly the calculated midpoint and either returns that index or supplies the next pair of bounds. Lean checks that the recursive interpreter implements that transition and that its signed result encodes the earlier checked natural-index result. The simulation emits the ordered list of element offsets at which it reads and proves that every offset lies in the admitted interval. A length of zero produces an empty trace and returns `-1`. Sortedness gives the reference postcondition. A hit has the queried value at a valid offset and a miss means every element in the prefix differs from the key.

## Binding, controls and limits

The replay reopens the Toolchain snapshots, checks their full typed signature and exact inspected body, then selects a lower-update mode only after matching the whole canonical token sequence. It generates a theorem instance for each stored implementation identity. Seven changed shapes are declined, including a different offset operand, midpoint divisor, guard and sentinel. The parser and translation from the exact source subset are outside the Lean kernel. A production-certified source and memory semantics would allow a general result beyond those three recognized shapes. The Toolchain records the unsafe-memory assumption and reports `ASSUMPTIONS_RECORDED`.

| Exact variant | Checked signed interpretation | Native corroboration |
| --- | --- | --- |
| Reference | Valid continuing steps decrease width. The complete interpretation returns a correct signed index or miss and keeps every read in range. | 11,702 exact results per optimization agree with the earlier Lean evaluator and separate linear oracle. |
| Discard the lower interval | For the sorted prefix `[0, 0, 7]` and key `7`, the first update empties the interval and returns a false miss. | 1,315 false misses in 11,702 cases per optimization. |
| Stall the lower update | For `[1]` and key `2`, the one-step transition repeats the exact same state. | One call per optimization exceeds the fixed 1,000 ms observation deadline. |

The model exposes a distinct property for each control. A decreasing step may still discard a valid match. An unchanged state repeats in the pure model with fixed input, while the isolated native timeout is a bounded observation. The 46,810 native calls across both profiles reproduced the earlier JSON receipt byte-for-byte. Native executions check final results and the unchanged array. The ordered read list is checked in the source interpretation. Machine-level load tracing, pointer validity, compiler optimizations and matched live-agent trials remain outside this result.

## Reproduce

Use the same pinned Toolchain, solver environment, CPython 3.12.14 and Lean 4.36.0 as in the [native report](RT-07-DAFNY-P02-NATIVE-SEARCH.md). The [signed model](DAFNY-P02-SIGNED-LOOP-01/SignedLoop.lean), [generated instances](DAFNY-P02-SIGNED-LOOP-01/Subjects.lean), [runner](DAFNY-P02-SIGNED-LOOP-01/run.py) and [receipt](DAFNY-P02-SIGNED-LOOP-01/evidence.json) preserve exact artifacts, tool digests and logical axioms. The receipt reproduces with Python hash seeds 37 and 91. The [native receipt](DAFNY-P02-NATIVE-SEARCH-01/evidence.json) contains the finite observation denominators and exact ordered result digests. The table records previously published counts and proof scope and adds no measured series to chart. The diagram source was inspected against the checks. Hosted rendering remains unchecked.

The [body record migration](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity) changed input paths and file digests. Use the following comparison for current runs.

~~~sh
root=research/formal-verification/RT-07
proof="$root/DAFNY-P02-SIGNED-LOOP-01"
PYTHONHASHSEED=91 python3 -B "$proof/run.py" "$LLMLANG_SERVER" "$LEAN" --generated p02-subjects.lean > p02-proof.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$proof/evidence.json" p02-proof.json
cmp "$proof/Subjects.lean" p02-subjects.lean
PYTHONHASHSEED=91 python3 -B "$root/DAFNY-P02-NATIVE-SEARCH-01/run.py" "$LLMLANG_SERVER" "$LEAN" > p02-native.json
python3 -B "$root/DAFNY-NATIVE-TRANSFER-01/check.py" --compare "$root/DAFNY-P02-NATIVE-SEARCH-01/evidence.json" p02-native.json
~~~
