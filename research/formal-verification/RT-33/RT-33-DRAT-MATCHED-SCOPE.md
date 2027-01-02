# RT-33 DRAT and LRAT closure on the same Boolean fixtures

The [LRAT baseline](RT-33-LRAT-CHECKER-BASELINE.md) checks three exact DIMACS contradictions with a narrowly profiled Lean checker and independent truth tables. This follow-up asks whether a comparable DRAT transport rule agrees with the upstream reference checker on the same formulas. DRAT is a clausal certificate format whose proof rows add or delete clauses. This profile requires exactly one empty-clause addition at the end. It aims to distinguish an accepted contradiction from adherence to the required transport contract. The result contributes to [SMT-04 and SMT-07–12](../../../plan-smt.md#b-independently-certified-checker).

## Candidate transport and reference checker

The same pinned CaDiCaL 2.1.2 binary produces the text DRAT certificates. The runner builds the reference DRAT-trim checker from the exact public source at `2e3b2dc0ecf938addbd779d42877b6ed69d9a985`. The proposed text profile caps the raw string at 4,096 bytes and 64 rows, admits decimal clauses with nonzero variables inside the declared dimension, and requires a single terminal empty clause. The runner separately checks the original bytes and a candidate prefix when the only following rows delete nonempty clauses. The trimmed prefix receives its own digest and reference replay. This study does not qualify general proof modification or a DRAT parser against a formal specification.

```mermaid
flowchart LR
  CNF[Exact DIMACS from the LRAT study] --> Export[CaDiCaL text DRAT]
  CNF --> Oracle[Earlier independent truth-table proofs]
  Export --> Profile[Check declared transport and terminal empty]
  Export --> Reference[Run DRAT-trim on original proof]
  Profile --> Prefix[When only cleanup follows, check a separate prefix artifact]
  Prefix --> Replay[Run DRAT-trim on the exact prefix]
```

The paths separate the stricter byte profile and semantic checking. An alternative is accepting any complete contradiction the reference checker finds while processing the inputs. That approach permits useful early closure but cannot on its own enforce an explicit final proof row in a strict evidence envelope. The independent Lean theorem for the LRAT route is a separate mathematical result, with proofs bound to exactly the same input clauses.

## Observations

| Exact formula | Reference DRAT-trim on raw export | Profile on raw export | Reference DRAT-trim on admitted prefix |
| --- | --- | --- | --- |
| Opposing units | `VERIFIED` | Refused because an empty clause precedes cleanup deletion | `VERIFIED` |
| Four exclusions | `VERIFIED` | Eligible | `VERIFIED`, identical bytes |
| Implication chain | `VERIFIED` | Refused because an empty clause precedes cleanup deletion | `VERIFIED` |

Six controls isolate the boundary. DRAT-trim finds the unit contradiction from the clauses without any proof bytes. It also reports `VERIFIED` for the four-exclusion proof without its terminal step. Both cases fail the candidate transport. Replaying the well-formed four-exclusion proof on the independently satisfiable three-exclusion formula is transport-eligible and returns `NOT VERIFIED`. Three remaining controls—an extra empty clause, an unrecognized row and an out-of-range literal—are refused at the transport boundary and never sent to the reference checker.

The cohort has three positive formulas and one satisfiable wrong-query control. The separate [Lean LRAT result](RT-33-LRAT-CHECKER-BASELINE.md) gives a formal checker soundness theorem with different input rules. This experiment records DRAT-trim outcomes and deterministic transport tests. Its options, executable digest and exact proof bytes are pinned, but it leaves independent source-to-binary correspondence, general DRAT rule soundness, actual resource isolation, and admission into LLMLang open. No timing or resource estimates are reported.

## Reproduction

Use CPython 3.12.14, GCC 14.2.0, the pinned CaDiCaL executable and access to `raw.githubusercontent.com`. The [runner](DRAT-MATCHED-SCOPE-01/check.py) verifies the reference source against its Git blob, compiles it with the recorded options and runs the fixed positive and refusal controls. The [receipt](DRAT-MATCHED-SCOPE-01/evidence.json) includes tool and proof hashes and both raw and prefix certificate bodies. The two hash seeds produce byte-identical receipts.

```sh
study=research/formal-verification/RT-33/DRAT-MATCHED-SCOPE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$CADICAL" "$(command -v gcc)" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

The diagram was checked against the separate replay paths. Hosted rendering was outside local validation.
