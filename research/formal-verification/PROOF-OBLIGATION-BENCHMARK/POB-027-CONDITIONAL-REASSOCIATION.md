# POB-027 — Conditional reassociation through ordinary verification

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-027-CONDITIONAL-REASSOCIATION

**Status:** Completed for the exact finite benchmark and its ordinary claim controls

**Decision status:** Exploratory

**Baseline:** f26265f06552d5b84cd64d3db69ffda442ce066d with ordinary Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary Toolchain, exact submitted Boogie procedures, finite independent audit and native observations

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-027](cases/POB-027.json) asks whether the left and right groupings agree under the admitted operation, and whether an actual regrouping implementation returns the original left value. The grouping property (O1) concerns the mathematical expressions. The return property (O2) also constrains the body. The experiment tests whether the ordinary verifier preserves that distinction and checks the admitted operation at both the provider and public boundaries.

The two correct candidates pass both obligations and publish. The exact +1 mutation publishes with O1 alone and fails when O2 is required. Widening both admissions to include subtraction fails the grouping law in the body check. Widening only the public admission separately fails refinement while verification of the unchanged provider body succeeds.

## Formal model and assumptions

The input carrier contains an I64 operation tag and three I64 operands. Zero selects addition and one selects subtraction. Each operand is in {0, 1, 2}, so there are 27 addition tuples and 27 subtraction tuples. The benchmark admits addition only. The formulas deliberately represent subtraction explicitly so that dropping the assumption changes the checked contract. All intermediates fit I64 on the entire fixed carrier.

With selected operation f, the left grouping is f(f(x,y),z) and the right grouping is f(x,f(y,z)). O1 requires the two to agree. O2 requires the observed return to equal the left grouping. The reference computes the right grouping, and the alternative computes the left grouping under addition and the right grouping under subtraction. The mutant returns the right grouping plus one under either operation. Thus O1 is independent of the mutant's output. Under subtraction the right result exceeds the left by 2z.

```mermaid
flowchart LR
    I["27 admitted add tuples and 27 outside probes"] --> P["Provided and public operation admission"]
    P --> O["O1 grouping equality and O2 exact result"]
    O --> V["Reference and alternative publish"]
    O --> M["Add-one fails the full body claim"]
    O --> W["Widened provider law fails in body check"]
    P --> C["Widened public scope fails refinement"]
    I --> N["Independent oracle and native O0/O3 observations"]
```

The independent oracle checks each declared admission, selects the mathematical operation and distinguishes formula agreement from the returned value. O0 and O3 invoke the three successfully published bodies. The mutant runs under the separately verified truthful O1-only contract. Subtraction observations expose the boundary but remain outside each published provider's contract.

## Prior art and alternatives

[POB-010](POB010-ARITHMETIC-ROUTING.md) compares fixed addition expressions against a body with changed arithmetic. [POB-026](POB026-CONDITIONAL-ARITHMETIC.md) separates arithmetic range and output requirements and tests widening caller admission. Here the exact benchmark has an operation selector and a grouping relation independent of the body return. It requires a negative outcome even when the same unchanged provider body passes under its original assumption. For example, a caller can violate provider admission on a subtraction input where both groupings happen to agree. Counting matching outputs alone would miss that boundary.

## Experiments and method

**Fixture:** [Preregistered protocol](POB-027-CONDITIONAL-REASSOCIATION/protocol.json), [canonical body records](POB-027-CONDITIONAL-REASSOCIATION/bodies.json), [ordinary runner](POB-027-CONDITIONAL-REASSOCIATION/check.py), [actual Boogie input](POB-027-CONDITIONAL-REASSOCIATION/wire/) and [independent auditor](POB-027-CONDITIONAL-REASSOCIATION/audit.py).

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3 on Linux x86-64. Both raw receipts contain exact executable and source-input hashes.

**Expected output:** Exit zero, exact submitted inputs and audit ledgers repeated across both seeds, and the same native values and image sizes. Whole image digests are retained separately.

The authoring runner reads back both contract scopes and exact selected bodies. The ordinary receipt identifies actual Boogie procedures and saved obligation records. The independent audit reads their guards, body instructions, success condition and public-provider precondition bridge. It evaluates the guards over 2,500 diagnostic inputs around the contract bounds. For each of the 54 case inputs it checks the body and separately evaluates every postcondition over the 14 integer result values from −5 to 8 and both error states. This distinguishes a vacuous O1 or dropped O2 from a correct query for the observed body output. The ordinary host artifacts are built one at a time.

## Completion criteria and observations

| Scoped subject | Body conformance | Public refinement and result |
| --- | --- | --- |
| Reference and alternative, O1 plus O2, add-only admission | Verified | Verified and published. Every admitted addition return is the exact left sum. |
| Mutant, O1 only, add-only admission | Verified | Verified and published. Its exact result still differs from the left sum on all 27 additions. |
| Same mutant, O1 plus O2 | Rejected | Equal public and provider contracts refine. Required commit refuses. The source-confirmed input (op=0, x=2, y=2, z=2) has both groupings 6 and returned value 7. |
| Original reference, both admissions widened to include subtraction, O1 only | Rejected | Equal public and provider contracts refine. Required commit refuses. For (op=1, x=0, y=2, z=1), the groupings are −3 and −1. Eighteen of the 27 subtraction inputs violate O1. |
| Original reference, wider public admission only, O1 plus O2 | Verified under original provider precondition | Public refinement rejects all 27 newly admitted subtraction inputs. The verifier confirms a contract counterexample at (op=1, x=0, y=0, z=0), with both groupings zero. Required commit refuses. |

Each optimization returns 54 values per export, with 27 admitted and 27 outside inputs. The reference and alternative disagree with the left subtraction grouping on 18 outside inputs. The mutant disagrees with the left result on all 27 additions and all 27 outside subtraction probes. All native outcomes agree with the independent candidate-specific expectations. Both artifact receipts say unchecked. The [machine audit](POB-027-CONDITIONAL-REASSOCIATION/audit.json) and [seed 37](POB-027-CONDITIONAL-REASSOCIATION/evidence-37.json) and [seed 91 receipts](POB-027-CONDITIONAL-REASSOCIATION/evidence-91.json) retain exact counts, roles and witnesses. The table communicates these finite outcomes without a timing chart.

## Limitations and decision boundary

This is a scoped comparison of the original arithmetic case through its exact scalar operation descriptor within the fixed operand bounds. It gives evidence that the ordinary required publication gate distinguishes the three ways the fixed grouping claim can fail. Wider operand ranges, overflow, other operator laws, checked solver certificates and machine-checked compiler correspondence remain open. The [Stage 1 criterion](../../research-management/registry/stage-1.json) continues under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Reproduction and traceability

Run from the repository root with the recorded Toolchain tools and the pinned .NET and Z3 runtime libraries. The O3 artifacts share digest and size. The two O0 artifacts share size and finite behavior but differ in digest. The reason was outside this experiment.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-027-CONDITIONAL-REASSOCIATION
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    "$out/$seed-wire" > "$out/$seed.json" || exit 1
  PYTHONHASHSEED=$seed python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/$seed-wire" \
    > "$out/$seed-audit.json" || exit 1
  cmp "$out/$seed-audit.json" "$study/audit.json" || exit 1
  diff -r "$out/$seed-wire" "$study/wire" || exit 1
  diff -u <(jq -S 'del(.native[].elf_sha256)' "$out/$seed.json") \
    <(jq -S 'del(.native[].elf_sha256)' "$study/evidence-$seed.json") || exit 1
done
```

Exact query bytes, audit counts, roles and native results repeated across the two seeds. The diagram was checked against the data and workflow. Hosted Mermaid rendering and independent human peer review were not performed.
