# RT-33 — Separating the proof roles in the mandatory scalar authoring fixture

The [clean CI acceptance pilot](RT-33-VCG-CLEAN-CI-ACCEPTANCE.md) established that the first scalar verification fixture in the required `authoring` group fails without Boogie. The [checked modular I64 study](RT-33-NATIVE-VCG-CALL.md) covers an input-dependent increment and overflow. The [generation and proof cache study](RT-33-VCG-REGENERATION-CACHE.md) checks exact rerendering and cache behavior on another bounded scalar fragment. This study binds a detached, machine-checked comparison to the actual older-edition authoring workload, which includes a zero-argument constant provider, a pinned forwarding call, and an explicit export. It asks which aligned proof roles must be carried over when this exact legacy CI oracle is migrated.

## Exact source and scope

The maintained [authoring fixture](../../../draft/build/server/tests/verification_reuse_target.py) calls [`first_operations`](../../../draft/build/server/tests/mcp_e2e.py) to create `add`, which returns an I64 literal, and `main`, which returns a call pinned to the provider implementation and required contract. The default legacy language version is `0.1.0.0.0`. The fixture includes a fresh request in version `0.2.1.0.0` as an invalidation control. Each selected contract has no precondition and one equality guarantee for a successful I64 result. The baseline literal and all four promises are 42. The baseline declaration is shared across roles by hash.

The legacy fixture changes only the returned literal for one negative and changes the shared contract for the other. The second change affects the provider promise, required call promise, caller promise and public promise together. The new scenarios select equalities of 41 or 42 so each of the remaining proof roles can fail on its own. The caller and public promises move together when moving just the caller's promise would also make the public refinement false. The original and additional requests all go through the ordinary Toolchain, including actual commit.

```mermaid
flowchart LR
    A["Constant body returns A with success tag"] --> P["Provider conformance: A = P"]
    P --> R["Pinned required contract refinement: P = R"]
    R --> C["Modular forwarding body: R = C"]
    C --> Q["Public refinement: C = Q"]
    Q --> W["Compose an exact public result"]
    A --> S["Independent direct observation of A"]
    S --> D["Classify any counterexample"]
    C --> D
```

In the diagram, `A` is the literal and `P`, `R`, `C` and `Q` are the provider, required, caller and public equality promises. A modular caller proof is conditional on the required contract; the workspace needs the provider proofs as well. The range of successful values is the signed I64 interval and the error tag is zero. The only input is the empty argument tuple, so the required precondition is true and the exact guarantee is inhabited by its promised value.

## Paired observations

| Source request | Provider body | Required refinement | Caller body under required promise | Public refinement | Toolchain commit |
| --- | --- | --- | --- | --- | --- |
| Baseline | Pass | Pass | Pass | Pass | Published |
| Maintained changed body, actual value 41 | Fail | Pass | Pass | Pass | Refused |
| Maintained changed premise, actual value 42 and all promises 41 | Fail | Pass | Pass | Pass | Refused |
| Caller and public promises request 41, required promise 42 | Pass | Pass | Fail | Pass | Refused |
| Required, caller and public promises request 41, provider still promises 42 | Pass | Fail | Pass | Pass | Refused |
| Only public promise requests 41 | Pass | Pass | Pass | Fail | Refused |
| Same baseline equality in alternate language edition | Pass | Pass | Pass | Pass | Published |

For every request the runner reads the stored SPG bodies, I64 signatures, selected interface and binding, and exact contract rule identities. A decoder recognizes only a constant-return body and a direct zero-argument call to the exact provider, with exact equality rules and the two historical editions. Six controls check that it refuses unsupported or unresolved stored shapes. The independent Lean model defines the successful outcome and forwarding relation. The role theorems reduce the four checks to equality of the independently decoded values. The runner checks five general model theorems, 28 role instances including negated false obligations, and two end-to-end compositions with an empty command search path. The Lean axiom audit reports at most propositional extensionality, `propext`.

The same runner captures the actual Boogie source submitted during each normal managed verification. It checks the named body, required-body declaration and refinement procedure for each reported context. It matches the exact no-precondition and equality clauses and the forwarding call and error branch against the decoded subject. It compares the report dispositions and evidence classes against the independent checks. The failures report the corresponding exact observed value and distinguish the body and refinement layers. A maintained mutation can leave the modular caller body green while the exact provider returns a value outside the required contract. Publication in every such case still fails.

## What this supplies for migration

The detached comparison gives one candidate specification for the semantics of this required fixture. A direct evaluator for these two source forms is sufficient to decide the four equalities. A proof-based implementation can reuse the checked decomposition and instance judgments, while a future generalized VCG could emit typed obligations for the same roles. Extending the workload to nonempty argument lists, checked arithmetic, richer preconditions, effectful calls or arbitrary required declarations would need additional source decoding and supported semantic rules.

The legacy CI receipt also tests exact preview-to-commit reuse, commit-first reuse from the same catalog, solver-image verdict invalidation with preserved generation, forced rechecking after cold import, new-function generation granularity, alternate-edition invalidation and journal events for both admission and refusal. The unchanged maintained test passed with Boogie restored. The managed backend's event counts describe the current batching and are not an equivalence criterion for a different implementation. The corresponding migration properties are exact reuse without repeated proof or generation, precise invalidation and refusal of stale or unproved imported evidence under the applicable policy. This experiment checks the semantic role outcomes at both editions and preserves the production publication results. It does not implement a native cache, native authoring backend, certificate admission, or coverage of the legacy cache lifecycle for the new route. Production correspondence for the remainder of the authoring suite stays open under VCG-10.

The comparison trusts the pinned Toolchain's resolved SPG observations, the bounded Python decoder and artifact association, the existing managed verifier for the legacy reference and the Lean kernel for the detached rules. The Lean model checks implications for the selected fragment and does not prove that the production emitter implements those rules for arbitrary source.

## Reproduce

Use CPython 3.12.14, the pinned prepared server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5 with .NET 8.0.419, Z3 4.13.3-1 and Lean 4.36.0. The [runner](VCG-MANDATORY-SCALAR-CALL-01/check.py), [Lean rules](VCG-MANDATORY-SCALAR-CALL-01/ClosedCall.lean) and [receipt](VCG-MANDATORY-SCALAR-CALL-01/evidence.json) retain executable and source pins, exact emitted files, checked rule instances and recorded refusal outcomes. The two seeded replays agree byte for byte. The diagram was checked against the observed proof roles. GitHub diagram rendering was not exercised.

```sh
study=research/formal-verification/RT-33/VCG-MANDATORY-SCALAR-CALL-01
PYTHONHASHSEED=37 python3 -B "$study/check.py" \
  --server "$LLMLANG_SERVER_RESEARCH" --boogie "$BOOGIE" --z3 "$Z3" \
  --lean "$LEAN" --output /tmp/mandatory-scalar-call.json
cmp "$study/evidence.json" /tmp/mandatory-scalar-call.json
```
