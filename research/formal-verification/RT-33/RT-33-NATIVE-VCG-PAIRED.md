# RT-33 — Paired verification of matched scalar SPG bodies

**Status:** Bounded paired experiment for [VCG-08](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). Broader coverage, costs and migration are open.

The [legacy scalar baseline](RT-33-NATIVE-VCG-BASELINE.md) freezes captured obligations and distinguishes a verifier error from a source or domain witness. The [restricted VIR](RT-33-NATIVE-VIR-SPG.md) and [direct adapter replay](RT-33-NATIVE-VCG-DIRECT-SMT.md) provide a separate narrow route. This experiment asks if each accepts or refutes the same exact stored subject and contract on three reference/fault pairs. Each pair varies the body while retaining the same public contract identity. An ordinary verified division exercises candidate abstention.

The production Toolchain authors the candidate and its public binding in a real workspace. The checker independently reads the stored body and signature and captures the exact Boogie input selected by the production report. It records body conformance and public refinement separately with the actual publication attempt. On the candidate side it builds the typed VIR from the same source, retains the same admitted input domain, and formulates two searches: for an uncovered input and for a generated outcome that disagrees with the independent arithmetic specification. Z3 and cvc5 receive the same typed-to-SMT transport. A separately constructed one-variable integer-sign partition checks each result and the case-specific mathematical oracle replays counterexample inputs.

```mermaid
flowchart LR
    S["Exact resolved body and public contract"] --> B["Existing Toolchain and captured Boogie input"]
    S --> V["Typed restricted VIR for same binding"]
    B --> L["Record conformance, refinement and publication"]
    V --> Q["Check coverage and outcome with direct SMT"]
    A["Independent source arithmetic and integer partition"] --> Q
    L --> W["Replay source-confirmed witnesses against candidate"]
    Q --> W
```

The diagram compares two evidence routes joined by the exact typed subject and declared domain. The legacy Toolchain performs all actual publication. Direct query results characterize the candidate observation and leave legacy admission in place.

## Results

| Pair or control | Live Toolchain conformance and publication | Direct outcome-refutation query |
| --- | --- | --- |
| Saturating increment reference | Verified and published | UNSAT |
| Saturating increment without the saturation branch | Source-confirmed ArithmeticOverflow at maximum I64, publication refused | SAT at maximum I64 |
| Narrow-contract increment reference | Verified and published | UNSAT |
| Replace increment by addition of two | Source-confirmed ArithmeticOverflow at maximum-minus-one, publication refused | SAT. cvc5 selected the same endpoint, while Z3 supplied a different admitted input with a wrong ordinary value. |
| Negative-guard reference | Verified and published | UNSAT |
| Move the negative-guard cut from zero to one | Source-confirmed return of zero rather than one at zero, publication refused | SAT at zero |
| Division by three | Verified and published | Unsupported by the candidate, with no direct query emitted |

Public refinement checks verify separately in every subject because the required and provided contracts are equal in each workspace. This does not rescue a wrong body. All six candidate coverage queries returned UNSAT, including for the changed bodies that cover their inputs but have wrong observations. On all six supported cases the direct outcome query agrees with the purpose of the respective live Toolchain conformance result. Both direct engines return the expected search result on all twelve exact queries, with independent sign partitions and witness replays. The three legacy source-confirmed values also satisfy the corresponding direct disagreement predicates.

The paired cohort discriminates lowered sign mistakes, missed checked errors and unsupported input shapes while preserving original publication gates. These results are useful for a future native VCG differential suite at exact source and contract identities. This study does not measure timing, memory, all required obligation classes or Why3 portability. The direct queries use only the scoped candidate semantics and do not provide a universal production correspondence theorem. The independent arithmetic check is separate from any solver certificate. No cutover is proposed by this replay.

## Reproduction

Use CPython 3.12.14 and the [locked Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce), including Boogie 3.5.5, Z3 4.13.3-1 and cvc5 1.4.2. The [runner](NATIVE-VCG-PAIRED-01/check.py), [exact Boogie captures](NATIVE-VCG-PAIRED-01/generated/) and [receipt](NATIVE-VCG-PAIRED-01/evidence.json) retain the source and semantic identities, tools, direct query bytes and observed witnesses at pin `060a792523884d262d6986473393b161627405d9`.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-PAIRED-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$BOOGIE" "$Z3" "$CVC5" \
        --generated "$out/generated-$seed" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
    diff -r "$fixture/generated" "$out/generated-$seed" || exit
done
```

Both seeds reproduced byte-identical receipt and capture files. The diagram was inspected against the two verification routes. Hosted rendering was not tested.
