# RT-33 — External state certificate replay from a cold proof cache

- **Study ID:** RT33-SMT12-EXTERNAL-CACHE-01.
- **Status:** Four normal first-commit cases reproduced. SMT-12 remains open.
- **Baseline:** Plan and source snapshot `ed47c9fde55b0fa52cc119adaf37ef195a5fb6af`, server built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Linux x86-64.

## Question

[SMT-12](../../../plan-smt.md#b-independently-certified-checker) asks for integration of LLMLang's independently justified checker with supported external certificate and model routes. The installed Toolchain already replays some external state certificates. This study asks whether a certificate supplied exclusively through its local artifact cache gets rechecked against today's exact assertion set when the first request is publication. It distinguishes that evidence from a trusted-solver result or a countermodel. The [pre-measurement criteria](SMT-EXTERNAL-CERTIFICATE-CACHE-01/criteria.json) record the scope and four falsifiers.

## Prior art and sources

The [state certificate deadline replay](RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) starts from a published package record and selectively holds the Z3 reply. The maintained [certificate scenario](../../../draft/build/server/tests/verification_certificate_target.py) confirms preview replay from local proof files and rejects an incorrect history certificate. The present scope uses actual first commit after ordinary authoring in a fresh catalog, no package or local run history, a valid file and two incorrect file controls, with the real checker and healthy Z3. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) require exact applicability and separation of proof checking from solving and admission.

## Hypotheses and alternatives

File discovery by a query key could be mistaken for proof applicability. The experiment instead observes the actual checker accepting a complete exact proof and refusing the same proof when the proposition changes. Disabling the checker would exercise tool availability alone, leaving the distinction between a valid and invalid payload unanswered. Leaving ordinary fallback healthy exposes whether package publication and checked-certificate retention are separate decisions in the current profile.

## Model and assumptions

The exact construction assigns `balance = amount`. Its state contract requires `balance ≥ 0` on exit. The unsigned input domain is `[0, 2^64−1]`, so the negation of this condition is unsatisfiable. The signed input domain is `[−2^63, 2^63−1]`, where `−1` is a counterexample. The maintained authoring route provides the source functions, typed state constraints and identity bindings. The runner independently reconstructs each exact QF_LIA query with the negated postcondition and the expected cache key, using the archived language and registry identities. Actual calls of the external checker preserve the full current query before checking. This binds the proof route to the model on the selected fragment.

The origin daemon obtains a complete Alethe payload from the ordinary cvc5 and Carcara route. Each cold branch authors the exact positive subject or its signed counterpart without importing that origin package, and cvc5 is unavailable to all four first commits. The local cache holds either nothing, the exact payload, the same payload with the final resolution step deleted, or the complete unsigned payload at the signed query's own key. The pass-through checker wrapper logs the exact proof digest, query and return disposition before forwarding the checker process output. No history rows are injected.

```mermaid
flowchart LR
  S["Exact construction and state invariant"] --> Q["Current typed counterexample query and cache key"]
  A["Cold cache has one payload or is empty"] --> C["Carcara checks candidate on current query"]
  Q --> C
  C -->|Valid| P["Commit with checked proof"]
  C -->|Invalid or no proof| Z["Ordinary Z3 solver"]
  Z -->|UNSAT| T["Commit with trusted-solver result"]
  Z -->|SAT| X["Reject and report signed source state"]
```

The fallback path retains the current admission distinction. The diagram covers the checked construction rule only, leaving the separate state-compatibility checks on the ordinary route. The checker commands request no holes, skipped rules or added external arithmetic solver.

## Results

| Cold cache and current domain | Actual Carcara call | Fresh construction evidence | Ordinary first commit |
| --- | --- | --- | --- |
| Whole unsigned proof, U64 | `valid`, exit 0 | Checked proof replays; exact proof retained | Published; one certificate replay and zero history hits |
| Empty, U64 | No invocation | Trusted solver confirms UNSAT; no certificate | Published |
| Same U64 proof with final resolution step deleted, U64 | `invalid`, exit 1 | Trusted solver confirms UNSAT; no certificate | Published |
| Whole U64 proof offered under the signed query's own key, I64 | `invalid`, exit 1 | Actual solver countermodel gives `amount = balance = −1` | `VerificationFailed`; no package |

The valid origin proof is byte-identical to the earlier retained payload. The observed Carcara query equals the reconstructed current query in all three cache-present cases. The runner independently invokes Z3 on each exact reconstructed wire and replays any signed model against the arithmetic range and source assignment. The signed commit produces a source result checked by the independent integer oracle. The unsigned preview produced the genuine certificate, while its subsequent acceptance in the cold first commit needs only the checker. The malformed same-query positive shows that a valid source claim may still reach publication under trusted-solver admission without gaining checked proof evidence. This is not a strict certificate-required route.

### Current supported evidence boundaries

| Route | Evidence available in the inspected profile | Boundary for SMT-12 |
| --- | --- | --- |
| Production QF_LIA state construction | cvc5 Alethe checked by Carcara. An exact local cache or matching imported history may supply a proof, which is always rechecked. Trusted Z3 can discharge the current construction without a certificate. | External checker integration for this fragment with a trusted fallback. Neither a general native checker nor a required-certificate policy was exercised. [State solver](../../../draft/src/server/state_solver.rs) · [Certificate route](../../../draft/src/server/proof_certificates.rs) |
| Production state and floating SAT models | Actual state before/after field or construction values and floating raw words. Simple source facts independently replay the signed construction above and the wrong FP8 classification on bytes `0x7c` and peers. | Scope is those tested model witnesses. No generalized production model checker independent of search has been demonstrated. [FP8 source replay](RT-33-FP8-CLASSIFICATION-CORRESPONDENCE.md) |
| Production Boolean sequence evidence | An internal bounded propositional evaluator records or rechecks its own valuation evidence on eligible body-conformance checks. Provider-dependent framing stays outside that history route. | This built-in Rust enumeration format is distinct from a LLMLang-authored checker integrated over arbitrary external solver proofs. [Sequence call site](../../../draft/src/server/sequence_proof.rs) · [Boolean checker](../../../draft/src/server/boolean_certificates.rs) |
| Conditional native evidence | The separately archived native example reports four assumed boundaries under `ASSUMPTIONS_RECORDED`, with exact primitive and target references. | An assumed premise is not a verified theorem. The present cache controls do not discharge those assumptions. [Native assumptions replay](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) |
| Strict evidence selection control | Both normal verify and commit reject the supplied `evidence_policy: strict` field as `InvalidArguments`, without changing the recorded workspace revision. | This blocks that request path on the pinned API. No claim is made about every possible strict policy mechanism. |

The completed criteria are separable. C1 is supported by exact authored identities and keyed assertions in all four cases. C2 is the origin, exact local artifact and one actual check during first commit. C3 is the empty, truncated and signed-transplant comparison including source replay. C4 is the dispatch and conditional-scope inventory above. The further SMT-12 criterion of an independently justified LLMLang checker linked to ordinary publication with required evidence, and the breadth of supported external model routes, remain open. The observed solver-only admission cannot be used as evidence for that migration.

## Limitations and decision boundary

The test covers one state construction rule, two integer domains and one external proof format in the installed server. The trusted components include the server's extraction of the source state obligation, the pinned solver route and Linux process/file observations. Independent arithmetic checks the scoped property and model. Carcara supplies separate checking of exact Alethe bytes without a machine-checked Carcara soundness result. The input artifacts are benign authored fixtures in separate temporary catalogs. The test makes no policy, native-search, production or dependency change.

## Draft impact and traceability

The scope advances [SMT-12](../../../plan-smt.md#b-independently-certified-checker) and the [exact evidence gate](../../../PLAN.md#review-and-verification-gates). Full integration would need an ordinary strict publication path that consumes the implemented LLMLang checker, a preserved checked-vs-solver-only distinction on both positive and negative models, and retained applicability under exact query, polarity and dependency controls.

## Reproduction

Use CPython 3.12.14, the prepared LLMLang server, Z3 4.13.3, cvc5 1.4.2 and Carcara 1.2.0 on Linux x86-64. The [runner](SMT-EXTERNAL-CERTIFICATE-CACHE-01/check.py) uses the [checker proxy](SMT-EXTERNAL-CERTIFICATE-CACHE-01/checker-proxy.py) and checks the frozen tool and source hashes. The [receipt](SMT-EXTERNAL-CERTIFICATE-CACHE-01/evidence.json) stores all proof/query data, actual checker outcomes, tool identities, strict selector errors and checked source states. Both hash seeds regenerated it byte for byte. The diagram was checked against the branch outcomes. Hosted rendering was not exercised. No timing measurements were taken.

```sh
study=research/formal-verification/RT-33/SMT-EXTERNAL-CERTIFICATE-CACHE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER" "$Z3" "$CVC5" "$CARCARA" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
