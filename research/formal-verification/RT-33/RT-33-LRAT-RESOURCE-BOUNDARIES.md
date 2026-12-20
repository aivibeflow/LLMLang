# RT-33 exact resource boundaries in the initial DIMACS and LRAT text checker

**Study ID:** LRAT-RESOURCE-BOUNDARIES-01

**Historical baseline:** `ed47c9fde55b0fa52cc119adaf37ef195a5fb6af`.

**Decision status:** Research under ADR-083. No admission rule changes.

[SMT-10](../../../plan-smt.md#b-independently-certified-checker) requires evidence that the parser and decoder reject out-of-profile inputs safely. The [exact initial profile](RT-33-SMT-INITIAL-CAPABILITIES.md) caps the DIMACS clause count at 32 and LRAT proof text at 4,096 bytes and 64 actions. The [initial DIMACS and ordered LRAT composition](RT-33-LLMLANG-LRAT-DIMACS.md) checks malformed and oversized text plus a valid maximum-count formula. This study asks how each individual limit interacts with an otherwise valid refutation. It uses only small public propositional inputs and the existing proof checker. It does not run an external search or alter the checker.

## Completion criteria and falsifiers

| Criterion | Observable test and falsifier | Evidence to collect |
| --- | --- | --- |
| RB-01 · Exact clause limit | On a one-variable inconsistent formula, increase from 32 to 33 explicit clauses and rebase the final proof line ID. The exact-bound formula should verify. The over-bound pair must refuse without interpreting an extra clause as part of an admitted formula. | Complete DIMACS and LRAT bytes, independent simple unit-clause oracle, and compiled wrapper dispositions. |
| RB-02 · Exact parsed action limit | Append one additional mathematically redundant RUP addition before the final empty clause so the proof changes from 64 to 65 legal actions, always under the byte limit. A valid 64-action input should pass; an input with 65 actions must refuse. | Parser action counts, conditional mathematical proof validity for the constructed sequences and wrapper dispositions. |
| RB-03 · Exact proof byte limit | Keep a valid action fixed and use one trailing parser comment to reach 4,096 and 4,097 bytes. The larger input must refuse. The equal-bound input may expose a narrower parser rule, which must be identified if it also refuses. | Exact bytes and parser outcome before the profile check, with separate record of the final Boolean decision. |
| RB-04 · New results scoped to existing source and checker | A source pin differs or an accepted pair's DIMACS formula is satisfiable in the exhaustive one-variable oracle. | Exact source module identities, tool digest and stable paired replay output. No time or memory guarantee follows from these guards alone. |

## Observations

All six proofs parse as ordered action streams, and the separately called
Lean trace check accepts all six hand-encoded clause lists. The full DIMACS
and LRAT wrapper accepts all three equal-bound inputs and refuses all three
over-bound inputs. The parser observations are separate calls, so a
successful parser result for an over-bound case does not imply the wrapper
ran that parser on the rejected path.

| Criterion | Controlled pair | Clauses | Parsed actions | Proof bytes | DIMACS decoder | Full wrapper |
| --- | --- | ---: | ---: | ---: | --- | --- |
| RB-01 | At limit / above | 32 / 33 | 1 / 1 | 11 / 11 | Decodes / refuses | Accepts / refuses |
| RB-02 | At limit / above | 2 / 2 | 64 / 65 | 697 / 708 | Decodes both | Accepts / refuses |
| RB-03 | At limit / above | 2 / 2 | 1 / 1 | 4,096 / 4,097 | Decodes both | Accepts / refuses |

The RB-01 input grows by one copy of the positive unit. Both clauses in the
opposing unit pair keep their original identifiers. The final addition ID
tracks the size of the initial list. For RB-02, each extra unit is entailed
by the first input clause, which conflicts with the temporary assumption
that falsifies the proposed unit. The unchanged opposing units justify
the final empty clause. RB-03 changes only the number of ASCII characters
inside the trailing parser comment. An independent Python oracle checks
both complete valuations of the single variable in every input. Neither
valuation satisfies any input.

```mermaid
flowchart LR
    A[Source DIMACS rows] --> B[Decode and bound clause count]
    C[Exact certificate bytes] --> D[Check byte count, parse, bound action count]
    B --> E[Check the proof trace]
    D --> E
    E --> F[Decide the input pair]
```

The diagram shows the wrapper's data dependencies. The experiment observes
the formula decoder, raw proof parser and encoded trace separately to
distinguish profile refusals from malformed or semantically invalid traces.

## Reproduction and applicability

RB-04 passed on the exact five Lean modules and executable recorded in the
[receipt](LRAT-RESOURCE-BOUNDARIES-01/evidence.json). The module source
bytes are unchanged between the experiment and `f65b79c82e9399439205ff004d5fdf6b956442cc`.
The [runner](LRAT-RESOURCE-BOUNDARIES-01/check.py) imports the historical
modules from Git, builds them with Lean 4.36.0 and executes the generated
harness. It records entire inputs and their dispositions. The two full
receipts generated with Python hash seeds 37 and 91 were byte-identical.

```sh
study=research/formal-verification/RT-33/LRAT-RESOURCE-BOUNDARIES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" "$out" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

The report and receipt match all three predeclared guard pairs and preserve the
source and tool identities. The exact guard boundaries are confirmed for this
prototype. A generalized parser refinement proof, malformed input costs,
time and space limits, and a production integration replay remain open under
the registry study `smt-07-12-proof-checker`. No elapsed time or memory
measurements were taken. The diagram follows the two wrapper input paths
and the tested gates. Hosted rendering and separate technical review remain
outstanding.
