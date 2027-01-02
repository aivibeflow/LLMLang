# RT-33 qualification of shipped Boolean checker artifacts

**Registry study ID:** `smt-38-40-bootstrap`, criteria c2 and c3.

**Experiment:** `SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01`

**Baseline:** `1a8ac7405b947119760204c0754011e14e1f59dd`

**Evidence type:** Ordinary cold package admission, independently checked finite propositions and bounded compiled artifact decisions.

**Status:** Completed for two shipped certificate subjects and two isolated checker builds. The original criteria remain open.

**Decision status:** No promotion requested.

## Problem and hypotheses

Can two existing shipped Boolean certificates be tied to their exact formulas, an independently justified witness rule and observed decisions by the compiled checker? [SMT-38 and SMT-39](../../../plan-smt.md#e-integration-independence-and-certification) require exact artifact qualification and per-profile evidence coverage. The [preregistered comparisons](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/protocol.json) require exact agreement across both Rust builds for valid and invalid payloads and deterministic limits. A false assertion selected as evidence, a certificate accepted for a different conclusion or an incorrect ordinary package history match would falsify the applicable claim.

## Prior art and alternatives

The [finite Boolean search-boundary study](RT-33-SAT-BOOLEAN-BOUNDARY.md) checks hundreds of small detached CNFs and separates supervisor observations from certificate verification. This study starts with archived proof bytes from the production `stdlib`, joins their exact query wire, and checks two compiled optimization profiles on a targeted qualification roster. The [ordinary first-event](../RT-07/RT-07-CERTIFICATE-ADMISSION-PROFILES.md) and [iterator-zip](../RT-07/RT-07-ZIP-BOOLEAN-CERTIFICATE.md) investigations establish source-to-query evidence on freshly authored references and faults. The [affine artifact](RT-33-SMT-AFFINE-NATIVE.md) and [rollback](RT-33-SMT-AFFINE-ROLLBACK.md) studies separately cover typed Lean linear arithmetic. Existing [LRAT checker research](RT-33-LRAT-RESOURCE-BOUNDARIES.md) is a different format and route.

## Model and trusted boundary

The format `llmlang-bool-enumeration/v1` stores a 64-byte query identifier and one assertion index for every assignment in declaration order. The exact identifier binds the format, language version, language-component registry digest and freshly produced wire. A witness is valid when every assignment's selected assertion exists and evaluates to false. The ordinary package eligibility path also binds the saved body obligation to the current selected implementation and verification context. The [format code](../../../draft/src/server/boolean_certificates.rs), [sequence dispatch](../../../draft/src/server/sequence_proof.rs) and [certificate envelope](../../../draft/src/library/verification_certificate.rs) have distinct roles.

```mermaid
flowchart LR
    P[Shipped stdlib runs and exact archived wire] --> D[Bind manifests and certificate subjects]
    D --> C[Cold ordinary Toolchain recheck]
    D --> S[Finite Rust core at O0 and O3]
    D --> L[Independent Lean witness rule and finite replay]
    U[Faulty formulas and bounded input controls] --> S
    U --> L
    C --> E[Compare admission, proof scope and artifact identities]
    S --> E
    L --> E
```

The [standalone harness](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/harness.rs) extracts the exact maintained term grammar, query parser, witness check and query-key function. The producer is present in the slice but this fixture submits existing or explicitly constructed witness bytes. It does not measure witness search. The slice depends on the pinned Rust compiler, Serde JSON and SHA-256 library for format handling and identity, the linker and resolved runtime, and the small extraction wrapper. The ordinary service additionally depends on SPG selections, package loading, trusted source lowering, existing history policy and required managed or external verifier routes. The exact production executable and the two Rust test executables are separate artifacts. The test build excludes the package envelope reader and cache writes, both exercised through existing maintained coverage.

## Results

| Qualification step | Observed result | Boundary |
| --- | --- | --- |
| Shipped subject and cold admission | Archived first-event and zip wire match the exact keys and complete 66- and 68-byte payloads in the two shipped `stdlib` body runs. Fresh ordinary imports independently recheck both run IDs against their shipped implementation and obligation. Neither of the two selected queries reaches Z3. Twenty-one other direct solver calls remain in each run. | Existing prepared production Toolchain and exact two package subjects, with ordinary external checks retained. |
| O0 and O3 checker artifacts | Each Linux x86-64 ELF returns the same 27 categorical decisions on both seeds. Six inputs are accepted, 13 are valid grammar with refused payloads, and eight are outside the accepted grammar or bounds. O0 is 887,296 bytes and O3 is 764,416 bytes. Their whole-artifact hashes differ across optimization profiles and repeat exactly within profile. | Exact extracted core and fixtures, with compiler and runtime files pinned. No universal compiler preservation theorem. |
| Independent theorem and finite case check | The abstract theorem `checkedExcludesModel` shows that selecting one false assertion for every assignment rules out a satisfying assignment. It is axiom-free. Lean checks the actual two shipped witness vectors and refuses all four faulty query/witness pairs using typed terms independently translated from exact retained formula bytes. The finite reductions list `propext` and `Quot.sound`. | The finite kernel result trusts the exact semantic import of these formulas. Rust parser, production lowering and binary semantics remain separate evidence. |

### Negative and unsupported controls

The [independent audit](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/audit.py) checks all six valuations in the two shipped subjects and all 12 valuations in the four faulty subjects, with satisfying assignment counts 1, 1, 4 and 1 for drop, continue, wrong order and missing pair respectively. For each faulty query, recalculating its current identifier still leaves the selected witness semantically invalid. The eight further malformed payloads remove a witness, extend the payload, change the identifier or supply an out-of-range index, once per shipped subject. A valid but false claim to an in-range assertion index supplies the thirteenth invalid payload.

Exact ceilings of eight variables, 256 assertions, 8,192 ASCII bytes and parser depth 64 admit their valid witnesses. Each one-past control is unsupported. The additional unsupported controls cover integer and bit-vector sorts, an assumption command outside the fragment and a non-ASCII identifier. No unsupported item becomes a solver decision in the detached harness. The [two raw runs](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/) retain exact payload bytes, checked identities, artifact hashes, loader dependencies and decisions. The proof and category table suffice for this categorical experiment without latency data.

## Profile readiness and limitations

The [machine-readable crosswalk](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/profile-crosswalk.json) visits all 12 planned theory profiles and all nine mandatory evidence families. It distinguishes these three evidence categories.

| Scope | Evidence and remaining gate |
| --- | --- |
| Exact bounded Boolean | SMT-20 and the Boolean subset of SMT-28 have the production evidence above, with separately checked finite DIMACS and query studies. Solver model reconstruction, richer formula/parser correspondence and full incremental and concurrent coverage remain open. |
| Other maintained checked format | SMT-24 has separate scoped state-construction evidence through Alethe and Carcara. Its exact checker, deployment artifacts and broader arithmetic/context coverage remain separate from this proof. [Maintained profile inventory](../RT-07/RT-07-CERTIFICATE-ADMISSION-PROFILES.md) |
| Scoped comparison or uncovered | Bit vectors, arrays, affine rationals, FP, datatype/string/quantifier profiles, higher-order theory combinations and remaining profiles require the gate-specific controls mapped in the crosswalk. Selected external/oracle comparisons do not establish native readiness. [Frozen evidence cohort](RT-33-SMT-EXACT-COHORT.md) · [First-byte combination](RT-33-SMT-FIRST-BYTE-COMBINATION.md) |

The required [Toolchain CI workflow](../../../.github/workflows/llmlang-server.yml) runs the maintained package certificate fixture. The unchanged fixture passed locally against the pinned server, including its historical package and local proof paths. [Local replay transcript](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/local-ci-fixture.txt) It does not run the new isolated O0/O3 qualification and Lean relation. Full deployment compiler correspondence, hosted qualification of this new study and independent human review remain pending. The source-to-query theorem, parser correctness and independent justification of the entire bootstrap chain therefore stay open. No policy or existing external route changes.

## Reproduction and decision boundary

**Fixture:** [Exact input and build pins](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/protocol.json), including shipped verification runs and the two source/query receipts.

Run from the repository root with the full baseline revision available.
The [runner](SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01/check.py) retrieves the
historical SMT research roadmap from `1a8ac740` for the profile review.
It checks the SHA-256 digest of that document and the other 12 inputs
in the checkout against the original protocol. Subsequent additions
to the live roadmap leave this historical boundary unchanged.

Validate these inputs without invoking any compiler, solver or server
by running the following check.

```sh
python3 -B - <<'PYTHON'
import runpy
from pathlib import Path
study = Path("research/formal-verification/RT-33/SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01")
runpy.run_path(str(study / "check.py"))["check_inputs"](Path.cwd())
PYTHON
```

**Tool versions:** CPython 3.12.14, Rust 1.85.1, Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and Z3 4.13.3 on Linux x86-64. The ordinary Toolchain executable is built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Use its existing prepared Boogie/Z3 environment, and point the last compiler dependency arguments at the exact cached rlibs recorded in the raw receipt.

**Expected output:** Two confirmed ordinary package rechecks, matching 27 decisions under both compiled checker profiles and the archived Lean axiom transcript. A shell wrapper used during capture has a temporary path and corresponding digest. The two reproducibility comparisons omit only those two wrapper-specific fields and preserve the real solver executable identity and all checker artifact hashes.

```sh
study=research/formal-verification/RT-33/SMT-BOOLEAN-ARTIFACT-QUALIFICATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$RUSTC_1851" "$SERDE_JSON_RLIB" "$SHA2_RLIB" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" --lean-output "$out/Qualification.lean"
"$LEAN_436" -DwarningAsError=true "$out/Qualification.lean" > "$out/axioms.txt"
cmp "$study/lean-axioms.txt" "$out/axioms.txt"
```

## Draft impact and traceability

The diagram was checked against the measured artifact and proof routes. Hosted rendering remains untested. The result advances c2 and gives c3 a profile-by-profile readiness ledger. Both original criteria remain open under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
