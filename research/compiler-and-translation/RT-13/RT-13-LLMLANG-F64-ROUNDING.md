# RT-13 — Typed LLMLang binary64 rounding and proof boundaries

The [binary64 comparison](RT-13-BINARY64-CONTRACTION-2026-11-25.md) separates independently rounded and fused arithmetic across C, Rust and Java. This study adds production LLMLang subjects with the same operand corpus. It tests a split multiply-add and a source control that moves the addition into the multiplication's right operand. The experiment studies preservation of the source expression, distinct failure dispositions, and the gap between arithmetic NaN classification and raw payload bits. [PLAN §1.3.2](../../../PLAN.md#132-contract-ir-and-controlled-natural-language-rendering)

## Exact observations requested

Each native entry takes three unsigned 64-bit words and bitcasts them to F64. The split body computes `(a * b) + c`. The control computes `a * (b + c)`. Each body transfers the result back to U64 through a bitcast. The inputs cross all 19 pinned bit patterns from the earlier corpus, covering both zeros, subnormals, finite extremes, infinities and multiple NaN encodings. A rational oracle uses round to nearest, ties to even, independently of the Toolchain. It rounds after each source operation, handles invalid operations and infinities explicitly, and groups all NaN encodings into their shared category. For non-NaN outcomes it preserves the exact word, including the sign of zero.

~~~mermaid
flowchart LR
    I["Pinned operand words and independent rational oracle"] --> B["Author split and regrouped typed LLMLang expressions"]
    B --> P["Run five exact witness contracts for each source"]
    B --> N["Build both broad fixtures at O0 and O3"]
    I --> C["Compare complete oracle and native observations"]
    N --> C
    P --> E["Retain verified, refuted, unsupported or unknown evidence"]
    C --> E
~~~

## Toolchain verification

The five exact input triples distinguish one-rounding from separately rounded reference values, overflow before cancellation, underflow before addition, the sign of zero, and a NaN category. Each fixed contract uses the independent split result as its required output. The production direct-Z3 path verifies all five split subjects. It rejects four of the five regrouped bodies, with witnessed exact inputs and outputs. Both source expressions agree on the selected signed-zero input, so both verify there. Under the NaN contract the split expression classifies infinity multiplied by zero as NaN, while the regrouped expression reaches infinity. Refuted subjects fail publication.

The unchecked unrestricted argument experiment exposes two more boundaries. A predicate that reads the bits of a computed F64 expression is rejected with an explicit NaN payload diagnostic even under the added NaN guard. A separately expressed unrestricted classification and exact-value obligation passes authoring and yields `UNKNOWN` for body conformance because the solver reaches the verification time limit. Public refinement under identical contracts verifies, and publication still fails. A larger solver budget, another renderer or an independently checked proof would need separate evidence.

## Native comparison

| Source expression | Inputs per optimization | Nonmatching results against its own oracle | Disagreements from the split reference | NaN results |
| --- | ---: | ---: | ---: | ---: |
| Split multiply then add | 6,859 | 0 | 0 | 2,955 |
| Add first, then multiply | 6,859 | 0 | 2,120 | 2,935 |

The broad fixtures are published as executable subjects with no behavioral proof claim. Both optimization profiles match the exact non-NaN words and shared NaN class in all 27,436 calls. For each expression the raw result digest differs between O0 and O3 while the normalized digest is equal. Since normalization changes only NaN representations, these differences arise within that category. The negative source control matters even when the same three input values and numeric types remain present. The experiment observes the values being matched and leaves exception flags, alternate rounding modes, assembly performance, unrestricted source proof and whole-target correspondence open.

## Reproduce

Use the locked Toolchain server at repository revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Z3 4.13.3-1 on Linux x86-64. Set the pinned solver environment. The [runner](LLMLANG-F64-ROUNDING-01/run.py) and [ledger](LLMLANG-F64-ROUNDING-01/evidence.json) retain the exact inputs, tools, clauses, source hashes, counterexamples, outcome digests and verification dispositions. The digests encode ordered unsigned big-endian U64 words. Both Python hash seeds produce identical categorical ledgers. Hosted Mermaid rendering was not tested.

~~~sh
fixture=research/compiler-and-translation/RT-13/LLMLANG-F64-ROUNDING-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > llmlang-rounding.json
cmp "$fixture/evidence.json" llmlang-rounding.json
~~~
