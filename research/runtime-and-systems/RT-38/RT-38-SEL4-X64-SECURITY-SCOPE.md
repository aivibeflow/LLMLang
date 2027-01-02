# RT-38 upstream X64 policy-proof scope

**Research item:** RT-38-X64-SECURITY-SCOPE-01 / X64-M4

**Status:** Completed for the upstream selector and source-scope audit

**Outcome:** X64 policy-proof transfer remains unsupported by the checked routes

**Decision status:** No decision requested

**Baseline:** `caca483f3b6f4c827556fcd5c0e981ccb2e6c29e` from the research branch

**Evidence type:** Mixed source provenance and executable selector observation

**Updated:** 2026-12-20

**Normative boundary:** Exploratory only. ADR-084 remains proposed.

## Problem and hypotheses

At the seL4 17.0.0 l4v pin, does the registered X64 regression route select the upstream access-control and confidentiality theory chain, and what evidence would still be required to claim those properties for an LLMLang binary? The verified-configuration report lists X64 C-level functional correctness. The present question is narrower than rechecking that report or proving any X64 security property. It targets the exact route, architecture imports and theorem premises.

## Completion criteria and evidence

The [pre-run protocol](SEL4-X64-SECURITY-SCOPE-01/protocol.json) fixes the study ID, scope, observable tests and falsifiers. Upstream documentation and theory source were reviewed as prior art before the selector and architecture-closure replay. Earlier source or CI reports remain unchanged.

| Criterion and observable test | Expected outcome or falsifier | Observed result and scope | Evidence and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| C1 · resolve eight architecture-specific import paths at the policy-image entries | Three supported comparators resolve all sampled paths. X64 resolves at most seven. A missing comparator path or complete X64 selection falsifies the expectation. | ARM, AARCH64 and RISCV64 resolve 8/8 each. X64 resolves 0/8, as does the ARM_HYP control. The graph traces registered session declarations and selected imports. | [Receipt](SEL4-X64-SECURITY-SCOPE-01/evidence.json), `route`. Compare named ROOT theories and parsed top-level imports against independently obtained recursive Git metadata. | Provide the X64 architecture-specific policy, initialization and correspondence theories and check the resulting resolved theory closure. |
| C2 · compare the real selector to independently expanded XML | Positive comparators include all policy prerequisites. X64 rejects the chain through its Access exclusion. Disagreement between the two methods falsifies the expected route. | The three comparators return the same 17-command closure. Explicit X64 and ARM_HYP queries return exit 2 and name `Access`, `InfoFlow`, `InfoFlowCBase` and `InfoFlowC` as dependent on removed tests. All four names still appear in X64's registered-test listing. | [Receipt](SEL4-X64-SECURITY-SCOPE-01/evidence.json), `selection`. The independent XML traversal calculates the inherited and sequenced prerequisite sets. It shares pinned XML documents with the selector and does not call the selector's parser. | Once the X64 policy route is implemented and reviewed, run the ordinary selector and replay the selected sessions with proof checking enabled. |
| C3 · resolve security source statements and check the documented/CI scope | Source declarations and CI status alone leave X64 policy-proof applicability unresolved. A checked X64 theorem and matching M3 policy relation would overturn that result. | Nine selected statement or locale anchors are recoverable. The X64 published list supplies C-level functional correctness without fast path. Six archived official X64 job successes have no independently checked local session receipt. The combined binary-policy relation remains unresolved. | [Receipt](SEL4-X64-SECURITY-SCOPE-01/evidence.json), `source_statements` and `release_evidence`. The checker requires the exact theorem-side premises, recomputes the documentation Git blob, and compares exact prior CI and composition records. | Derive the authority, observation and scheduler relations for the exact M3 subject. Check integrity, access-control availability and confidentiality as separate obligations. |

## Prior art and alternatives

The [pinned source baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) reads functional refinement declarations and the documented X64 profile. The [official CI audit](RT-38-SEL4-X64-UPSTREAM-CI.md) checks successful workflow statuses without the exact resolved configuration and detailed execution logs needed for proof replay. The [M0 input study](RT-38-SEL4-X64-PROOF-INPUT-READY.md) isolates design generation and selection of the functional targets. The [M7 profile audit](RT-38-X64-PROFILE-COMPOSITION-AUDIT.md) records the separate missing binary and policy links. This work adds actual selector behavior for the policy targets, a source-availability control across architectures and a map of the prerequisites in the available theorem statements.

A registered ROOT declaration can nominate a theory even when its architecture-specific source is absent. Conversely, a successful X64 workflow can be meaningful for the enabled functional-proof targets while leaving the policy route outside its scope. The exact source and executable selector are complementary discriminators. A full Isabelle run is a stronger check once the specific X64 theory path exists. This pilot does not add a toy security model because it would leave the same missing architecture and M3 relations and would not check the identified transfer.

## Formal vocabulary and assumptions

In the selected access-control source, `pas_refined aag` expresses policy refinement of the state for an authority graph `aag`. The inspected kernel-step integrity statement relates the resulting state to its initial reference state under explicitly stated authority, scheduler, domain-separation and kernel-invariant premises. A separate statement preserves `pas_refined` through the step. These are source declarations about the abstract kernel model.

The selected information-flow transfer source uses the same initial state, domain assignment, observation and equivalence parameters, and flow policy in its abstract and concrete models, with a stated refinement premise. Its C-level nonleakage statement is inside `valid_initial_state_C`, which includes a seriality premise for invariant-related C states. The C-level big-step refinement requires a nonempty user-operation relation. This is an explicit relation on behaviors rather than a claim inferred from the fact that an instruction or syscall ran.

```mermaid
flowchart LR
  XML["Pinned policy-test XML and architecture exclusions"] --> Dry["Actual selector dry run"]
  XML --> Closure["Independent dependency expansion"]
  Roots["Registered ROOT and theorem-source imports"] --> Slots["Exact architecture source slots"]
  Dry --> Scope["Upstream source and selection boundary"]
  Closure --> Scope
  Slots --> Scope
  Proof["Initial-state, authority and observation premises"] --> M4["Separate integrity, availability and confidentiality obligations"]
  M3["Exact M3 binary and refinement relation still required"] --> M4
  Scope --> M4
```

The top paths determine what can be selected and located in pinned source. They do not execute the theorems shown in the lower paths.

## Experiments and method

Use the seL4 17.0.0 l4v pin `12c300e75bb0ca0c82f76496fafacd7e614c0aba` and the exact docs revision recorded by the prior source receipt. The [runner](SEL4-X64-SECURITY-SCOPE-01/check.py) acquires 35 selected blobs by exact revision and independently checks each against the supplied Git tree. It reads five pinned precedent records from the source baseline, archived CI, proof-input study and M7 audit. The independent XML expansion is reused from the M0 audit as a comparison implementation. The upstream selector runs only with `--dry-run` or `--list`. Stdout, stderr and exit code for each selector invocation are retained unchanged apart from line splitting and removal of surrounding whitespace.

The source lookup covers eight sampled paths for each of five architecture choices. It resolves those expected paths using the exact tree. Matching ARM examples and selected shared source are fetched byte for byte. The wider transitive Isabelle graph and theorem objects are outside this lookup. The runner reads the published property labels independently of the selector and checks the five documented architecture property lists against the pinned source scope.

**Fixture:** [Pre-run protocol and falsifiers](SEL4-X64-SECURITY-SCOPE-01/protocol.json) and [stable output](SEL4-X64-SECURITY-SCOPE-01/evidence.json).

**Tool versions:** CPython 3.12.14 with `lxml` 6.1.1 and `psutil` 7.2.2 on Linux.

**Expected output:** checker exit 0, exact agreement of the positive selector sets and XML oracle, and the X64 exclusion, missing source-slot and scope observations in the receipt.

```sh
revision=12c300e75bb0ca0c82f76496fafacd7e614c0aba
out=$(mktemp -d)
gh api "repos/seL4/l4v/git/trees/$revision?recursive=1" > "$out/tree.json"
study=research/runtime-and-systems/RT-38/SEL4-X64-SECURITY-SCOPE-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/tree.json" "$out" > "$out/security-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/security-$seed.json" || exit 1
done
```

## Results and evidence classification

| Claim ID | Claim | Primary class | Scope and evidence | Remaining limitation |
| --- | --- | --- | --- | --- |
| C-01 | Registered policy ROOT session names are shared, while their architecture slots differ. | Observation | C1 at the exact l4v Git tree. `InfoFlowCBase` extends `CRefine` and explicitly imports `Refine`, `Access` and `InfoFlow`. The sampled X64 architecture slots are absent. | No Isabelle session import or proof-kernel execution was performed. |
| C-02 | Listing the four labels on X64 does not make the policy chain selectable. | Experimental result | C2. Three positive architectures select 17 distinct regression tests. X64 and ARM_HYP exclude the named chain through `Access`; the X64 default dry run omits all four. | This reproduces the pinned wrapper and XML choices. Actual CI per-job invocation options are not inferred from these local dry runs. |
| C-03 | The examined C-oriented nonleakage source declaration requires a separate refinement and initial-state argument, and the X64 published list does not supply a policy theorem. | Prior-art claim | C3. The exact C proof source names a flow policy and an abstract-to-C refinement instance. The cited X64 documentation limits its claim to C-level functional correctness, no fast path. | The premises have not been checked for X64 or the exact LLMLang binary. |

### Negative results, rejected options and UNKNOWN

Requesting the X64 policy chain in the dry-run selector exits 2; the ordinary named route is excluded before any proof command runs. The four names remain visible in the list control because that output describes registration. An exit-0 positive comparator shows selection only. It neither checks duties like resource availability nor establishes a theorem for a different architecture.

No exact X64 policy proof was recovered from the audited sources or official CI receipts. The pinned source alone does not establish how M3's single-trace refinement interacts with a separately specified observer equivalence. Boot observations do not supply the required authority invariants or relational policy. The configuration document's access-control availability label for supported profiles is distinct from unconditional liveness, fairness, starvation freedom or timing. No timing measurements or hardware tests were performed.

## Limitations, decision boundary and traceability

The result is an exact upstream prerequisite and selection audit for [X64-M4](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria). It preserves the cited upstream architecture proof scopes without transferring them to X64. It changes no language feature, accepted ADR, release configuration or verification gate. X64-M4 remains open. An independent follow-up needs the X64 architecture-specific policy theories and ordinary enabled selector route, a proof-checked X64 abstract/policy chain, and the checked M3 binary relation with the exact authority, initialization and observer obligations. A valid M3 correspondence is a premise for this work rather than proof of all three policy properties.

## Reproduction and quality-gate review

Seeds 37 and 91 produced byte-identical receipts. Q1 traceability uses pinned blobs, docs and report inputs. Q2 reproduction uses the upstream selector and retained outputs. Q3 labels source statements and dry runs explicitly. Q4 uses three positive architectures, the separate ARM_HYP exclusion and the X64 registration control. Q5 leaves the architecture and binary-policy gates open. These checks use independent XML expansion for the selected-command claim. They do not stand in for an independent theorem replay. The Mermaid scope diagram was reviewed against the recorded boundaries. Hosted rendering was not performed.
