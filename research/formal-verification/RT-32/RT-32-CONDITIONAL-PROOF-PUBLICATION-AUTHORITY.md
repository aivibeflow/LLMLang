# RT-32 conditional premise discharge, revocation and local publication authority

- **Registry study ID:** conditional-proof-authority.
- **Local experiment ID:** conditional-proof-publication-authority-01.
- **Status:** Completed for the exact two-binding local fixture and named controls.
- **Decision status:** No decision requested.
- **Baseline:** e30753e6d1423cb9598368103632b0d37a4ac687.
- **Evidence type:** Exact retained inputs, fresh Lean kernel proof and executable isolated SQLite policy comparison.

## Problem and hypotheses

Check whether a concrete locally checked caller theorem, a provider premise and its active leaf can justify a closed local publication at the exact selected binding after revocation. Reuse the earlier RT-32 state model's exact-key and independently checked one-way composition premises. Construct two concrete binding variants, each with its own leaf witness and provider proof under that leaf. Check a standalone modular theorem and both composed results in the Lean kernel. Bind checked declarations and compiled input identity to the fixture endpoints, scope, imports and checker. The SQLite gate mediates only isolated fixture history.

Compare closed-only display and policy-labelled conditional draft display under one strict transactional closed gate. Compare an admission-time-only recommendation in a nonpublishing model when revocation occurs between preview and final changes. Keep former closed receipt history distinct from current admitted use. Include exact old and rebound controls, absent local/provider/leaf roles, stale provider/leaf keys, checked plus later unknown, wrong request scope, explicit fixture conflict, stale parent, revoked before preflight, revoked after preflight, selected binding changed after preflight, and closed then revoked. No represented proof dispute is signed or emitted as a closed receipt. No production authority, issuer keys, remote workflow or deployed Toolchain behavior is in scope.

## Completion criteria and evidence

| Criterion and test | Falsifier | Observed result | Exact evidence and independent check | Remaining work |
| --- | --- | --- | --- | --- |
| CP-01. Check the exact historical rules and new Lean fixture, and bind both complete role chains to their subjects. | A missing kernel proof, foreign axiom, cross-binding discharge or mismatch in source, theorem, tool or import identity. | Original four axiom reports and state model reproduce. Nine new declarations check without axioms. Both wrong-binding premises fail actual Lean type checking. | Exact source, tool, compiled module, theorem and emitted key identities appear in the receipt. | General SPG and runtime correspondence remains open. |
| CP-02. Run the complete named case cohort under both display policies with strict closed publication. | A conditional or conflict display commits a closed receipt, old exact evidence closes the changed binding, or a later UNKNOWN erases already checked exact evidence. | 16 named cases per display policy match the declared outcomes. Four valid historical rows per policy are listed across separate databases. No stale, incomplete or disputed case creates a row. | The checker compares each route with the independently declared expected phase and display results. | Larger dependency graphs, real proof conflicts, and policy adoption remain outside scope. |
| CP-03. Distinguish current revocation, mathematical closure and retained history under controlled operation order. | A revoked generation reaches strict commit, historical bytes change after revocation, or the admission-time comparator is mistaken for a real write. | Both precommit revocation and binding replacement reject the old request. Revocation of an already published result preserves the historical row and ends active applicability. | The checker reads current scope, authority and parent in the SQLite transaction. The stale preview countermodel never writes; historical bytes are compared after reopening. | No production authentication or concurrent process/crash test. |

## Prior evidence and alternatives

The [original caller states](RT-32-CALLER-EVIDENCE-STATES-2026-11-25.md) define exact local, provider and leaf receipt roles. The [compiled admission comparison](RT-32-COMPILED-CLAIM-ADMISSION-2026-11-24.md) binds theorem type and imported subject separately from an example signer. The [persistent store experiment](RT-32-PERSISTENT-PROOF-CACHE-2026-11-25.md) verifies three admitted receipts and updates a closed selection. This experiment connects freshly checked concrete mathematical roles to an exact local authority model. It does not import a prior theorem on the assumption that a similar name or signature identifies the same claim.

The **closed-only** display policy exposes exact closed evidence when current authority applies. The **conditional-draft** display policy may additionally expose a locally checked but incomplete, disputed or inactive result with its status attached. Neither policy creates a closed publication from a draft. An **admission-time-only** model records the recommendation a stale preview would retain if the final state were ignored. It has no write operation.

## Definitions and assumptions

A **binding** is the exact tuple of generation, provider, required Contract and import context used by the fixture. The old and current tuples are `(1, 101, 17, 301)` and `(2, 102, 17, 302)`. Contract token 17 is shared across the switch. The compiled module and imported rules retain their separate exact digests. The two import values are explicit modeled context identities; there is one real historical Lean module import, not two real application import environments.

A **local theorem** derives caller behavior given the provider premise. The provider theorem depends on the leaf. For each binding, the leaf fixes one integer offset, the provider adds it to 10, and the caller adds one more. The bound results are 13 and 14. The shared implication checks under either binding. The two provider and leaf facts have different exact Lean types. A successful kernel reduction establishes the mathematical proposition about that fixture. The active SQLite policy's generation and predecessor establish a distinct local admission condition under a modeled writer authority.

```mermaid
flowchart LR
    L["Checked modular caller theorem"] --> C["Compose exact provider and leaf"]
    P["Checked binding-specific provider and leaf"] --> C
    C --> D["Closed-only or conditional draft display"]
    C --> G["Strict local transaction"]
    A["Current binding, policy generation and parent"] --> G
    G --> H["Local closed history"]
    H --> V["Current applicability is evaluated separately"]
    D -. "preview has no write action" .-> V
```

The diagram separates mathematical composition, display, admission and retained history. Current policy can withdraw applicability without changing the theorem's truth or deleting the old history row.

## Results and evidence classification

The [Lean fixture](CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/Fixture.lean) imports the exact archived discharge lemmas and checks the three concrete roles and two compositions. Fresh axiom output agrees with the original four declarations. The nine new checks list no axioms. The [negative file](CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/WrongBinding.lean) submits the genuine old leaf and provider proofs where the current types are required. Lean rejects both. The Python runner uses the exact compiled role declarations and the two emitted subject keys. A role with no checked receipt cannot be discharged by an UNKNOWN diagnostic or an unrelated exact receipt.

| Discriminator | Local theorem and composition | Closed gate and active history |
| --- | --- | --- |
| Exact old or current | Local theorem checks and both applicable premises close. | Each fresh case publishes one exact row. |
| Missing local, provider or leaf | Missing local is pending. Missing provider or leaf keeps the checked caller conditional. | No closed row. The draft policy can display a labelled incomplete theorem only when local evidence exists. |
| Stale provider, leaf or import identity | The current scope has an outstanding premise despite the earlier proof. | No closed row or active prior proof inferred. |
| UNKNOWN alone or after a checked leaf | UNKNOWN alone leaves a premise unresolved. On the exact checked leaf the later diagnostic does not erase previously applicable evidence. | The latter case publishes; the former does not. |
| Exact fixture dispute | Local theorem still checks. The injected provider dispute blocks composed admission. | A dispute can display only as a draft. No contradictory theorem or fabricated proof enters the gate. |
| Stale predecessor | The mathematical proof remains closed. | The local transaction refuses the stale parent. |
| Revocation before preview | Mathematical closure remains available. | Preview and commit both refuse the closed publication. |
| Revocation after preview or activation of another binding after preview | The earlier preview can recommend publication. At the current binding, old provider and leaf are stale. | Re-reading the active state transactionally refuses both cases. The preview comparison never commits. |
| Publish, then revoke | Mathematical closure remains available. | The reopened database keeps the same historical row and no longer presents it as currently applicable. |

The [case oracle](CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/cases.json) fixes the expected local, mathematical, policy and display states. A separate disposable database holds each of the 32 policy/case comparisons. Four cases publish under each display policy. Three retain an active closed row and one retains its historical row after revocation. The verifier reproduces the original finite state results while checking these additional authority orders. No claim is made about concurrent writer scheduling or arbitrary interleavings.

## Limitations, decision boundary and traceability

The authority setting is a local fixture row, not an authenticated issuer linked to a deployed proof consumer. The study deliberately does not synthesize conflicting kernel proofs, issue actual signed publication evidence or derive an authority decision from imported theorem bytes. The two policy cuts are sequential controlled orders. There is no claim about crash recovery, remote revocation propagation, a cross-process race or production atomicity among all participating stores. Linking an exact selected SPG, its generated proof inputs, compiled context, verified native behavior and actual authorized publisher remains necessary before claiming the production authority edge.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) retain the separation of source/obligation correspondence, checked proof and exact admission. This evidence advances [conditional-proof-authority c2](../../research-management/registry/stage-2.json) for the local exact fixture. The broader criterion stays open until a production authority edge can be exercised.

## Reproduction and quality review

Use Git, CPython 3.12.14, SQLite 3.53.1 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. The [runner](CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/check.py) checks the exact Lean binary, reruns both current kernel paths and compares source and local policy receipts. Hash seeds 37 and 91 yield byte-identical [evidence](CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/evidence.json).

```sh
study=research/formal-verification/RT-32/CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" --lean "$LEAN" > /tmp/llmlang-conditional-authority.json
cmp "$study/evidence.json" /tmp/llmlang-conditional-authority.json
```

Q1 passes for exact source and authority inputs. Q2 passes for inspectable Lean declarations, explicit policy cases and the independent expectation table. Q3 passes for keeping proof, display, actual local publication and authority status separate. Q4 passes for named stale, missing, wrong-binding, dispute and revocation controls. Q5 passes for retaining the accepted architecture and remaining gates. The comparison records exact finite counts and no timing. The diagram was checked against the artifact without hosted rendering.
