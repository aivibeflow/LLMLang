# RT-33 initial SMT engine and implementation reuse boundaries

**Study ID:** SMT-ENGINE-REUSE-BOUNDARIES-01

**Baseline:** `e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c` on the research continuation branch.

**Decision status:** Research recommendations under accepted ADR-082 and ADR-083.

[SMT-01](../../../plan-smt.md#a-research-and-formalization) asks which established engines and verified checker work inform LLMLang and which pieces need independent treatment. The [solver inventory](RT-33-SMT-PROOF-INVENTORY.md) checks versioned licenses and proof-format interfaces. The [historical veriT study](RT-33-VERIT-ARTIFACT-AVAILABILITY.md) finds exact bytes from a distinct archived executable and observes a parser boundary. The [trust map](RT-33-SMT-INITIAL-TRUST-BENCHMARK.md) identifies independent research roots. This study asks whether version-bound source can justify an engineering reuse disposition for each required engine without conflating its license, solver verdict, proof checker, and canonical query semantics.

## Completion criteria and evidence

| Criterion | Falsifying outcome | Result and scope | Evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| SR-01 · Bind engine boundaries to the exact Z3, cvc5 and historical veriT source. | Published source metadata disagrees with the retrieved bytes, a declared receipt refers to a different revision, or the named engine boundary is absent. | Met for the three selected engine specimens. | [Receipt](SMT-ENGINE-REUSE-BOUNDARIES-01/evidence.json) compares raw public source bytes with Git provider object IDs and verifies the archival source layer by digest. | Later engine releases and exact per-query dispatch need separate review. |
| SR-02 · Identify versioned license evidence at its exact scope. | The historical distribution license is assigned to a different source release, or archive packaging notices are presented as a whole-image license. | Met for the recorded source and distribution disclosures. | [Receipt](SMT-ENGINE-REUSE-BOUNDARIES-01/evidence.json) binds the historical Nixpkgs and Lean declarations. The [prior inventory](RT-33-SMT-PROOF-INVENTORY.md) records the selected Z3 and cvc5 license texts. | A future redistribution decision needs complete exact dependency and package review. The unreachable 2026.05 veriT archive remains a recorded acquisition gap. |
| SR-03 · Record an actionable research reuse disposition for the required engines and verified references. | A third-party engine becomes an authoritative semantics dependency or its plain verdict is admitted as independently checked proof. | Research roles selected below. | The prior [capability](RT-33-SMT-INITIAL-CAPABILITIES.md) and [trust](RT-33-SMT-INITIAL-TRUST-BENCHMARK.md) manifests give the supported check boundaries and assumptions. | Production correspondence and the native bootstrap remain separate acceptance tasks. |

## Versioned engine and checker roles

| Artifact | Observed boundary and license evidence | Research disposition |
| --- | --- | --- |
| Z3 4.13.3 | The pinned source SMT context declares separately registered theory objects and propagation queues for theory equalities and atoms. Its release source carries MIT terms. Two different archived packages report the same version string, so the trust manifest pins the binary digest per route. | Reuse as an external comparison and model producer on exact admitted queries. Preserve solver verdicts and separately check named source models. Keep the canonical source semantics and verification rules in LLMLang. |
| cvc5 1.4.2 | The pinned solver interface owns separate propositional and theory engines and retains preprocessed assertions sent to the propositional engine. Its release source uses modified BSD terms. The prior package evidence separates GMP and LibPoly notices. | Reuse as an external differential and certificate producer. Admit only separately validated proof rules and supported parsers with preserved query identity, scope and exact assumption order. |
| veriT | The source in `veriT9f48a98` explicitly coordinates theory clauses with a SAT solver, includes congruence and calls the linear arithmetic proof interface. The earlier replay observes three legacy format exports and Carcara parser refusals. Nixpkgs declares BSD-3-Clause for the separately identified 2021.06.2 distribution and pins its source archive. Two installer notices in the vintage artifact layer match one another. The archived layer provides no top-level engine notice at the three tested names. | Retain the exact historical artifact as an external format comparator. Keep its distribution version, executable proof observations and license metadata separate. Select no veriT source or binary for incorporation. |
| Lean 4.36.0 standard LRAT and SMTCoq | The pinned Lean source uses Apache-2.0 terms and supplies `check` and `check_sound` for typed CNF and action arrays. SMTCoq's pinned source documents separate proof-witness intake and supplies CeCILL-C license text. The earlier inventory also pins the corresponding Logos, Carcara and LFSC reference disclosures. | Reuse the existing Lean theorem and checker as an independent experimental reference for the bounded ASCII RUP LRAT subset. Keep SMTCoq as prior art. Specify LLMLang-controlled admission, parser correspondence and obligations independently. |

```mermaid
flowchart LR
  Subject["LLMLang canonical query and source scope"] --> Engine["Exact optional external engine"]
  Engine --> Claim["Observed model or proof transport"]
  Claim --> Checker["Separately justified checker or oracle"]
  Subject --> Checker
  Checker --> Evidence["Only scoped admitted evidence"]
  License["Source and package provenance"] --> Review["Separate reuse/distribution review"]
  Engine --> Review
```

The diagram separates source and license provenance from checking the statement. The engine declarations document coordination boundaries. They provide no proof of a complete solver, support for untested profiles or validity for any particular output. Using a mature engine as a differential comparator avoids recreating its search implementation for this phase. The separately checked proof/model path remains explicit, including the trusted compiler and runtime dependencies mapped by the initial trust study.

## Reproduction and decision boundary

Use CPython 3.12.14 and public access to the exact Git source and archived OCI source layer. The [runner](SMT-ENGINE-REUSE-BOUNDARIES-01/check.py) checks the archived receipts at the study baseline, rehashes the selected public objects and reads three exact members from the bounded OCI layer without starting its container or executing a solver. Both seeded runs produced identical [receipts](SMT-ENGINE-REUSE-BOUNDARIES-01/evidence.json). The altered source control refuses a notice with different bytes. The diagram order was compared with the checked roles. Hosted rendering and whole-deployment licensing review were outside this study.

```sh
study=research/formal-verification/RT-33/SMT-ENGINE-REUSE-BOUNDARIES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/reuse-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/reuse-$seed.json" || exit 1
done
```

This completes the named inventory and reuse comparison for the selected research subjects. The actual license and proof interface bytes of veriT 2026.05, broader redistribution choices, compiler qualification and a production admission decision remain outside the completed scope.
