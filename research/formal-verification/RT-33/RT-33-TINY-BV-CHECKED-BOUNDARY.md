# RT-33 checked four-bit addition and left shift

**Tracking** [SMT-02](../../../plan-smt.md#a-research-and-formalization), [SMT-21](../../../plan-smt.md#d-theory-modules-and-combination), and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

The [numeric semantics comparison](../../language-design/RT-03/RESEARCH-SCENARIO-45-NUMERIC-SEMANTICS-AND-OVERFLOW.md) separates mathematical arithmetic, wrapping words and checked outcomes. The [signed scalar path model](RT-33-NATIVE-VCG-PATHS.md) checks arithmetic before committing a value in its I64 fragment. This study asks whether a separate, deliberately tiny bit-vector transport can retain the same distinction between a word and its checked interpretation. The objective is local evidence for encoding and model replay. It leaves production lowering and checker promotion open.

## Semantics and comparison paths

The fragment has two four-bit operands. For addition, each operand is decoded using either unsigned values in $[0,15]$ or two's complement signed values in $[-8,7]$. A signed word with raw value $w$ decodes as $w$ for $w < 8$ and $w - 16$ otherwise. For shift the second operand always denotes an **unsigned** count. The candidate profile admits counts 0 through 3 and returns `invalid_count` before testing representability for every other count.

The mathematical oracle performs exact integer addition or exact multiplication by $2^c$ for an admitted left shift of count $c$. It tests the full result against the selected interval. A successful result carries the four-bit encoding of the exact integer. An overflow or invalid count carries no payload.

In the bit-vector interpretation, a four-bit arithmetic operation gives the low word. Addition is also evaluated with each input extended to five bits. An admitted shift is evaluated with the input extended to eight bits and the count zero-extended to match that width. Five bits hold all exact sums of two four-bit inputs in the chosen interpretation. Eight bits hold the exact products for every admitted count. Sign extension applies to signed values and zero extension to unsigned values. If the extended low word differs from the widened operation, the exact result was out of range. An explicit unsigned count comparison remains required because SMT-LIB `bvshl` has a result even for a count at least the word width.

```mermaid
flowchart LR
    B["Exact four-bit operands"] --> I["Independent exact integer oracle"]
    B --> L["Lean widened-word model and exhaustive theorems"]
    B --> W["Scoped QF_BV declarations and concrete pair"]
    W --> M["Replay solver model with exact input echo and sorts"]
    M --> R["Reconstruct invalid count, overflow or fitted word"]
    I --> C["Compare every tagged outcome"]
    R --> C
    L --> C
```

The [Lean source](TINY-BV-CHECKED-BOUNDARY-01/CheckedBoundary.lean) checks a theorem for each operation and interpretation at exactly width four. The runtime comparison uses Z3 and cvc5 with identical exact requests, echoing both operands in every result before decoding the Boolean flags and returned words. The Python oracle uses integer arithmetic and interval checks rather than either solver's expressions. The raw word fields are also compared against modulo-16 arithmetic over all pairs, including those for which the checked contract exposes no word.

## Results

All 256 ordered pairs were checked for each operation and interpretation. Each solver produced 256 bound models, recovering 1,024 tagged outcomes with exact agreement against the arithmetic oracle. The four finite Lean theorems report only `propext`, `Classical.choice` and `Quot.sound`.

| Operation | Value | Overflow | Invalid count | Total |
| --- | ---: | ---: | ---: | ---: |
| Signed addition | 192 | 64 | 0 | 256 |
| Unsigned addition | 136 | 120 | 0 | 256 |
| Signed left shift | 30 | 34 | 192 | 256 |
| Unsigned left shift | 30 | 34 | 192 | 256 |

Addition differs in tag between signed and unsigned interpretations on 112 input pairs. The two shift variants have equal totals, yet differ on 14 pairs. Aggregate counts alone would miss those shift mismatches.

The frozen controls expose the following defects in actual solver executions.

- Using the unsigned overflow condition for signed addition hides overflow at raw words 7 and 1. It invents overflow at raw words 15 and 1, which decode to −1 and 1 in the signed interpretation.
- Omitting the shift-count guard changes shifting raw zero by four from an invalid count to a successful zero.
- Using the already truncated signed shifted word as evidence of representability loses the overflow of $4\times 2$.
- Comparing a declared four-bit value against a five-bit value yields an error in both tools. Z3 additionally prints a trailing `sat` after that error. The replay requires the complete status and exact typed model, which refuses both outputs.

The model decoder also refuses synthetic replies with a stale operand pair, a wrong-width word or an appended diagnostic. The [receipt](TINY-BV-CHECKED-BOUNDARY-01/evidence.json) preserves each complete model in the declared field order, the independent tagged outcome rows, the full mutation requests, the query assembly prefix and the byte digests of complete unmodified transcripts. Concrete pairs are ordered lexicographically. This is a finite semantic comparison rather than a performance test.

## Scope and remaining work

The proposed encoding preserves a distinct invalid-count outcome and signedness-dependent overflow for this fixed profile. A transport that carries just the truncated word cannot recover those distinctions in general. A transport based on mathematical integers can express the checked bounds directly, as in the prior scalar work. The tested widening pattern provides an independent word-level comparison that retains exact bits and models. This result does not select overflow, saturation, trap or shift policies for LLMLang. It also does not prove exact production VIR-to-wire correspondence, compiler behavior, width parametric semantics, arbitrary parser correctness, bit blasting or any solver algorithm. SMT-02 and SMT-21 retain those remaining scope requirements. No production evidence gate changes.

## Reproduction

The source baseline is `9681fe4440fd0113485a8b3e98f682af66f91681`. Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, Z3 4.13.3 and cvc5 1.4.2, and supply the dynamic-library search path required by the Z3 build if applicable. The [runner](TINY-BV-CHECKED-BOUNDARY-01/check.py) preserves tool version strings and executable digests with the model and wire receipts. The solver calls use a 15-second timeout. The two recorded Python hash seeds give byte-identical receipts. The Mermaid flow was checked against the implementation paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/TINY-BV-CHECKED-BOUNDARY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$Z3" "$CVC5" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
