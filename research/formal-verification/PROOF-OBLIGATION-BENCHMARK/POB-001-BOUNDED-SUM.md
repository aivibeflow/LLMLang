# POB-001 — Bounded sum proof and slice execution

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-001-BOUNDED-SUM

**Status:** Completed for this finite comparison. The typed proof and broader criterion stay open.

**Decision status:** Exploratory

**Baseline:** 14f6e8cc66663695412f4bf9ee700747faf860b4, with maintained Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary Toolchain, exact submitted Boogie and native finite observations

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-001](cases/POB-001.json) requires the mathematical sum of every element, including zero for an empty list. Can the ordinary Toolchain admit the appropriate body and public obligations for an actual slice loop and an explicit scalar carrier? Can an independent oracle distinguish omission of the last logical element when unused carrier cells may hold nonzero values?

The scalar reference published after both ordinary obligations verified. The drop-last body failed body conformance and the required commit refused it. Both slice bodies were refused at strong-contract authoring. In separate plain-contract native builds, the reference agrees with the oracle on all 108 carrier inputs at each of O0 and O3. The mutant differs on 54 carrier inputs and 26 distinct logical lists at each optimization.

## Formal model and assumptions

A carrier has length n and three I64 cells, a, b and c. The exact benchmark domain includes all lengths zero through three and all elements in {-1, 0, 1}. The first n cells form the logical list. Each unused cell independently ranges over the same alphabet. The four lengths supply 1, 3, 9 and 27 distinct lists and 27 carrier inputs each.

The reference accumulates an actual slice of length n. The fault stops before the last element. The separate scalar reference selects zero, a, a + b, or a + b + c by length. Its control selects the shorter prefix. The strong ordinary contract declares the length and cell domains and uses four disjunctive clauses to constrain the exact result.

```mermaid
flowchart LR
    I["108 carriers encode 40 lists"] --> S["Exact scalar reference and drop-last body"]
    I --> T["Exact slice reference and drop-last body"]
    S --> B["Ordinary Boogie body and refinement"]
    B --> G["Reference publishes and drop-last refuses"]
    T --> A["Strong authoring refuses both slice bodies"]
    T --> N["Plain-contract O0 and O3 observations"]
    I --> M["Independent mathematical prefix sums"]
    B --> V["Finite comparison of submitted procedures"]
    N --> V
    M --> V
```

The ordinary proof and native comparison use different subjects. The plain publication preserves exact slice body bytes. Results show that changing padding preserves the return in the finite domain. The runner did not track actual reads.

## Prior art and alternatives

The [guarded-index experiment](POB025-GUARDED-INDEX.md) distinguishes scalar proof, unsupported typed checks and plain-contract compilation. This study adds a traversal and an omission control. [T41](../../language-design/RT-01/RT-01-T41-CHECKED-ARRAY-SUM.md) supplies a model of signed overflow and ordered reads under different memory and input premises. The [route census](CURRENT-ROUTE-CENSUS.md) identified POB-001 through POB-005 as a cluster of missing ordinary routes. This experiment adds one scalar anchor with a recorded typed limitation.

## Experiments and method

**Fixture:** [Protocol](POB-001-BOUNDED-SUM/protocol.json), [canonical bodies](POB-001-BOUNDED-SUM/bodies.json), [initial templates](POB-001-BOUNDED-SUM/bodies-initial.json), [ordinary runner](POB-001-BOUNDED-SUM/check.py) and [independent audit](POB-001-BOUNDED-SUM/audit.py).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. The runner records exact tool and support-file hashes.

**Expected output:** Exit zero, identical semantic observations and submitted bytes across seeds and separately recorded image hashes.

The [initial receipts](POB-001-BOUNDED-SUM/initial-37.json) record ordinary scalar authoring rejection for two trailing expressions. The declared retry added explicit returns to those two bodies. The original [protocol](POB-001-BOUNDED-SUM/protocol-initial.json), all strong predicates and both slice templates are retained.

The runner collects ordinary role and admission records, reads back exact identities and archives the [submitted backend input](POB-001-BOUNDED-SUM/wire/). The separate audit checks selected body, contract and refinement, then interprets the exact Boogie body on the 108 admitted carriers. It also compares the emitted admissibility conditions over a 750-point diagnostic domain of lengths −1 through 4 and cells −2 through 2. The Z3 forwarding wrapper archives repeated sessions and empty streams too. Gzip preserves the exact mixed line endings of those streams. The finite proof-route audit evaluates the selected Boogie procedures.

## Completion criteria and observations

| Scoped criterion | Observation | Falsifier or remaining work |
| --- | --- | --- |
| O1 · Ordinary scalar sum | Reference body conformance and public refinement verified and the package published. The drop-last body failed the same contract and commit returned VerificationFailed. Refinement of equal declared contracts verifies. For the recorded source-confirmed input n=1 and cells (−1, 0, 0), the mutant returns 0 and O1 requires −1. | Acceptance of the complete mutant would falsify the gate result. |
| O1 · Strong slice proof request | Both applications returned ValidationFailed at authoring. The selected dispatcher reported “expected a floating-point operand” for both names. Their signatures use I64. Neither subject reached the required publication decision. | The general cause of this dispatch outcome is unmeasured. A rerun needs a maintained typed relation and generated prefix obligation for this body shape. |
| O1 · Finite native comparison | Each reference agrees in all 108 cases per mode. Each mutant differs on 18 carriers for each positive length, 54 total. The corresponding distinct list counts are 2, 6 and 18. Both return zero on empty input. | Wrong reference output or padding-sensitive results would falsify finite correspondence. Plain publication reports NO_OBLIGATIONS and both artifacts report unchecked. |

The [seed 37](POB-001-BOUNDED-SUM/evidence-37.json) and [seed 91 receipts](POB-001-BOUNDED-SUM/evidence-91.json) preserve image digests and exact statuses. The independently computed [audit ledger](POB-001-BOUNDED-SUM/audit.json) records the counts. The table conveys the finite measurements without a timing chart.

## Limitations and decision boundary

The scalar carrier represents the entire fixed benchmark input domain and supplies an exact ordinary proof comparison for that carrier. The actual slice loop has separate finite return-value coverage. General sequence lengths, physical reads, source-to-binary equivalence and independently certified Boogie evidence were outside scope. A typed proof needs an exact maintained slice-prefix relation and a submitted obligation that rejects a divergent result. The [Stage 1 criterion](../../research-management/registry/stage-1.json) remains open under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Reproduction and traceability

Run from the repository root with the four recorded executable paths and the pinned .NET and Z3 runtime libraries available in the environment.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-001-BOUNDED-SUM
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/$seed-wire" > "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/$seed-wire" > "$out/$seed-audit.json" || exit 1
  cmp "$out/$seed-audit.json" "$study/audit.json" || exit 1
  for submitted in "$study"/wire/*.bpl; do
    cmp "$submitted" "$out/$seed-wire/${submitted##*/}" || exit 1
  done
  for submitted in "$study"/wire/*.smt2.gz; do
    name=${submitted##*/}
    gzip -dc "$submitted" | cmp - "$out/$seed-wire/${name%.gz}" || exit 1
  done
  diff -u <(jq -S 'del(.native.modes[].artifact_sha256)' "$out/$seed.json") \
    <(jq -S 'del(.native.modes[].artifact_sha256)' "$study/evidence-$seed.json") || exit 1
done
```

Both seeds preserve the same submitted files and semantic observations. The native image digests differ and the receipts retain both. The reason was outside the study. The diagram was checked against the workflow and results. Hosted Mermaid rendering and independent human peer review were not performed.
