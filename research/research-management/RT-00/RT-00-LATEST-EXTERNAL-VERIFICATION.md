# RT-00 independent replay of external verification claims

- **Research item:** [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), RT-00 and RT-33.
- **Status:** Completed for the package identities, archived proof parser cases and bounded integer submissions below.
- **Outcome:** The fresh package and first-query checks reproduce the recorded Boogie boundary. Carcara reproduces three legacy format refusals. The separate Sudoku model enumeration agrees with the recorded Lean and solver results.
- **Baseline:** `f7848a551848d90c0a0545075fd34c8a88347fbc`.
- **Evidence type:** Independent executable replay and exact receipt comparison.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem, existing evidence and alternatives

The [package replay](../../formal-verification/RT-33/RT-33-BOOGIE-355-NUGET-REPLAY.md), [historical veriT study](../../formal-verification/RT-33/RT-33-VERIT-ARTIFACT-AVAILABILITY.md) and [SMT-LIB submission replay](../../formal-verification/RT-33/RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md) use different ways to relate an executable result to admitted evidence. This study asks whether independently selected checks reach the same conclusions from the pinned bytes, and whether apparently interchangeable evidence can be distinguished. A mismatched package member, named-query outcome, proof parser response or affine model would falsify its scoped conclusion.

The [earlier archive route check](RT-00-VERIFICATION-ARCHIVE-ROUTES.md) observed response headers and executable digest continuity. The fresh Boogie package check reads the delivered bytes and actual installed payload. It does not use the original research runner or NuGet to calculate the archive comparison. Repeating only a tool version, solver verdict, or subprocess status would omit respectively the byte identity, rule admission or requested goal.

## Scope and method

```mermaid
flowchart LR
    A["Official ZIP and local store"] --> P["Compare member bytes and installed entrypoint"]
    A2["Exact historical Boogie inputs and first queries"] --> B["Fresh Z3 query replay"]
    C["Historic veriT proof bytes and named affine query"] --> D["Fresh Carcara parser replay"]
    E["Three public SMT-LIB submissions and one guard swap"] --> F["Separate affine evaluator over two complete candidates"]
    E --> G["Fresh Z3, cvc5 and Lean results"]
    F --> H["Compare source metadata, models and process results"]
    G --> H
```

The branches check independent boundaries. Boogie source files and comparison receipts come from the exact historical revision named by the package study. The verifier binds six procedure names to the archived first solver queries, and runs those inputs directly with the pinned Z3. Carcara reads the three original proof texts against their common exact query. The verifier reconstructs the two other veriT inputs from that original query and checks their recorded output and process dispositions. The Sudoku oracle derives a finite exhaustive domain from source constraints before comparing labels, and separately rechecks the recorded Lean theorems with the pinned kernel.

## Results and claim traceability

| Claim | Independent check and observed result | Boundary and affected research |
| --- | --- | --- |
| Boogie 3.5.5 archive and local store are byte-bound. | Read the public 2,872,146-byte ZIP, checked its SHA-256 and SHA-512 and the ZIP member roster. The fresh response digest header matched the computed SHA-512. All 48 tool payload members in the ZIP match the actual local store and the archived hashes. Both cached local packages also match. The 54-member archive declares `BoogieDriver.dll`. | Archive contents and package declaration. The SDK content hash and the sidecar are separate values in the original receipt. Historical NU3018 and NU3028 warnings leave revocation unconfirmed. No new signature validation or managed host dispatch check was performed. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md). |
| The six matched Boogie jobs have exact, reproducible first-query dispositions. | Rebound six named procedures and the query identity annotations against both historical comparison receipts, then obtained three SAT and three UNSAT results in a fresh Z3 run. The recorded job without a matching name has exit 0 and counts 0 verified / 0 errors. | Fresh query replay plus archived lifecycle observations. This pass did not rerun Boogie's generator or prove source-to-query correspondence. The seventh, unmatched division subject is outside this cohort. [Why3 differential](../../formal-verification/RT-33/RT-33-VCG-WHY3-DIFFERENTIAL.md). |
| Legacy veriT proof modes differ from the checked parser's accepted syntax. | Rehashed the three traces and freshly reproduced Carcara's parser refusals at tokens `1` and `set`. Modes 1 and 2 have identical output bytes on this one query. The independent rational bounds show that `amount ≥ 2` and `amount ≤ 1` conflict, while `1/2` satisfies the altered lower bound of zero. The late-option record has exit 255 and no proof artifact. | Parser behavior on the historical producer's stored bytes. No veriT process or modern 2026.05 archive was replayed. The errors arise before proof-rule validation. [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). |
| Three public submission labels agree with complete model enumeration and exact replay. | Derived the only two affine candidates from nonnegative integers `board + cells = 1`, `rows = columns = cells` and `a1 = 1`. Evaluating every assertion leaves two models for RC-02, zero for RC-04, one for RF-03 and zero for the operand swap. Fresh Z3 and cvc5 output and all four Lean reports match their archived fields. | Exhaustive for the three source scripts and their derived control. These public submission Git blobs do not establish membership in an official release or representativeness. [SMT benchmark cohort](../../formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md#required-solver-and-checker-benchmark-cohort). |

### Negative controls

The two archived Z3 binaries share the nominal version 4.13.3 and differ in SHA-256. A deliberate swap of either binary into the other evidence route fails the exact tool check. Matching a tool version string would incorrectly collapse the records.

The operand-swapped Sudoku query is UNSAT and retains the source SAT annotation. Both solvers exit 1 on the archived derived input. Replacing only the annotation with UNSAT changes the file hash and leaves the model set empty. Both solvers then return UNSAT with exit 0. The two independent dimensions are the semantics of the asserted formula and whether the solver process accepted the metadata on that exact input.

## Limitations and decision boundary

These bounded checks reproduce specific evidence components. They do not re-establish general translation correctness, certificate-policy admission, historic cryptographic signature revocation, or comparison coverage for other solver versions. The broader §0.2 material claim map and the relevant migration and checker gates remain open. This study changes no acceptance rule.

## Reproduction and draft impact

**Fixture:** [evidence.json](LATEST-EXTERNAL-VERIFICATION-01/evidence.json), with the 17 exact Git inputs, the archive/member results, tool-bound outputs and the new metadata control.

**Tool versions:** CPython 3.12.14, Git 2.56.1, pinned Boogie 3.5.5 store and shim, Z3 4.13.3 in two distinct packaged builds, cvc5 1.4.2, Carcara 1.2.0 and Lean 4.36.0 on Linux x86-64.

**Expected output:** the [runner](LATEST-EXTERNAL-VERIFICATION-01/check.py) exits 0 if the checked bytes and independent outcomes reproduce the saved evidence. Pass both Z3 paths explicitly. The first matches the Boogie receipt, and the second matches the submission receipt.

```sh
study=research/research-management/RT-00/LATEST-EXTERNAL-VERIFICATION-01
scratch=$(mktemp -d)
curl --disable --fail --silent --show-error --max-time 20 --max-filesize 3000000 \
  -o "$scratch/boogie.3.5.5.nupkg" \
  https://api.nuget.org/v3-flatcontainer/boogie/3.5.5/boogie.3.5.5.nupkg
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --package "$scratch/boogie.3.5.5.nupkg" --boogie "$BOOGIE" \
    --boogie-z3 "$BOOGIE_Z3" --sudoku-z3 "$SUDOKU_Z3" --cvc5 "$CVC5" \
    --carcara "$CARCARA" --lean "$LEAN" --verify "$study/evidence.json" || exit 1
done
```

Q1 traceability, Q2 inspectable method, Q3 evidence classification, Q4 negative controls and Q5 decision boundary pass for this scope. The independent runner shares the pinned inputs, retained tool binaries and original Lean statements with the published studies. No private evaluator fixture or separate human approval was used. The flow diagram was checked against the implementation. Hosted rendering was outside local validation.
