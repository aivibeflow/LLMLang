# RT-33 frozen and independently labelled evidence cohort

[SMT-03, SMT-05 and SMT-06](../../../plan-smt.md#a-research-and-formalization) need a stable comparison set in which query, source context, expected outcome and evidence strength remain distinct. Previous studies retain exact artifacts separately. This checkpoint pins five admitted fragments and joins them by exact bytes to a deliberately bounded comparison ledger. It checks the published samples and includes explicitly refused evidence. It does not run a solver or import a solver verdict as the oracle.

## Scope and construction

A **query** is one exact satisfiability question, including declarations, asserted conditions and its context. Some LLMLang queries are refutations of a candidate source claim under an explicit domain. An UNSAT answer to that question can establish the scoped claim only if the encoding correspondence and evidence policy hold. A **control** changes a premise, scope, result or input format to test a specific refusal boundary. QF_BV has one incremental stream containing 256 individually scoped concrete questions. Its four checked arithmetic outcome fields are observations on each pair rather than separate satisfiability questions.

```mermaid
flowchart LR
  Tree["Pinned baseline and original receipts"] --> Wire["Exact query bytes, scope, source and profile"]
  Wire --> Oracle["Truth tables, explicit models and exact proof bindings"]
  Wire --> Controls["Preserve grammar, witness, certificate and process refusals"]
  Oracle --> Ledger["Freeze separate result and evidence fields"]
  Controls --> Ledger
  Trust["Kernel, checker runtime and source correspondence"] --> Ledger
```

The manifest uses a deterministic construction for the ordered four-bit stream, whose exact hash must match both solver runs in the original study. Other profiles preserve individual query digests. Copying the vendor status alone would lose polarity and bound changes and would misclassify a runtime checker verdict as a closed proof. Repeating the original runner instead reproduces execution but can retain the same oracle mistake. This pass independently checks finite arithmetic, formula truth, and selected premise and scope relationships against the archived records.

## Frozen comparison set

| Profile and exact cohort | SAT | UNSAT | Label and boundary |
| --- | ---: | ---: | --- |
| [Canonical DIMACS](RT-33-LLMLANG-LRAT-DIMACS.md), five formulas | 2 | 3 | Exhaustive Boolean truth tables with up to eight valuations. Three exact positive LRAT artifacts retain their hashes. |
| [QF_LIA scalar VCG](RT-33-NATIVE-VCG-DIRECT-SMT.md), 23 questions | 11 | 12 | Exact typed-wire binding, checks of both reported SAT projections and the recorded partition boundaries. The [checked Lean theorems and dependency graphs](RT-33-VCG-CHECKER-PDG.md) bind every UNSAT label. |
| [QF_LRA affine inequalities](RT-33-LINEAR-CERTIFICATE-BINDING.md), five questions | 3 | 2 | Explicit rational witnesses and independently summed integer-coefficient contradictions. The checked rule uses only its exact typed scope. |
| [QF_BV four-bit pair stream](RT-33-TINY-BV-CHECKED-BOUNDARY.md), 256 scoped questions | 256 | 0 | Both solver echoes and all 1,024 arithmetic outcomes match exact integer intervals and modulo-16 words, with a separate invalid-count tag. |
| [QF_AX frames](RT-33-SMT-ARRAY-FRAME.md), eight questions | 3 | 5 | Explicit two-element witnesses and matched Lean frame lemmas for the admitted source-model interpretation. Finite absence alone is not used as a general array refutation. |

The 297 labels count queries, including the scoped pair checks and the two crafted satisfiable Boolean formula controls. They do not measure tool accuracy on a benchmark distribution. The ledger preserves 237 finite DIMACS grammar controls, the exact combined formula and certificate dispositions, 28 linear certificate cases, bit-vector signedness mutations and seven process faults. Negative evidence remains separate from a false satisfiability result.

## Evidence and trusted boundary

| Boundary | Evidence retained and applicability |
| --- | --- |
| Input wording and typed semantics | For scalar VCs the exact stored subject, domain, formula and question polarity survive into the exact wire. Other fixtures use the explicit signed clause, integer-coefficient rational, bit-vector or extensional-array semantics from the corresponding study. |
| Independent kernel route | Lean kernel checks exact scalar or bounded local statements with reported standard axioms. The Lean or typed reference result has its own model and decoding obligations. Compiler and deployed checker correspondence remain independent prerequisites. |
| External search and evidence | Z3, cvc5 and CaDiCaL supply differential statuses, models or certificates in the original studies. The checked Boolean input profile uses ordered LRAT. External CPC runtime evidence remains conditional under the [Logos graph](RT-33-VCG-CHECKER-PDG.md). The graph retains the 2,118 native-computation axioms as an independent open premise. Alethe, DRAT and LFSC boundaries follow the [pinned format inventory](RT-33-SMT-PROOF-INVENTORY.md). |
| Policy and transport | Parser shape, declaration and model-width failures, malformed or stale artifacts, unsupported forms, deadlines and process errors have distinct dispositions. An admitted source claim still requires applicable proof evidence, source correspondence and the project gate. |

Use this set to compare exact adapter or checker behavior separately from performance. The executable commands, versions, sizes, seeds, limits and independent oracle scope are recorded in the original reports linked in the table. For measurements, rerun those routes with their pinned tool configurations, retain raw command and stage timings, and compare like stages. This freeze does not combine native and delayed-process timing or infer resource limits from a successful parse. Additional theory families, standard benchmark splits, completeness or search claims, and a production-equivalent bootstrap remain open. The wider SMT-01–06 group remains open.

## Reproduction

Use CPython 3.12.14 and a Git checkout containing LLMLang revision `d2b334e129dc8646e2e41bbe5727c3366ee2e4cd`. The [manifest runner](SMT-EXACT-COHORT-01/freeze.py) checks 11 pinned input blobs and independently reconstructs the retained labels or references to their proofs. The [ledger](SMT-EXACT-COHORT-01/evidence.json) stores all case keys, exact query digests, named oracles and refusal information. Seeds 37 and 91 produce byte-identical ledgers. The Mermaid graph was checked against the evidence paths. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/SMT-EXACT-COHORT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/freeze.py" > "$out/cohort-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/cohort-$seed.json" || exit 1
done
```
