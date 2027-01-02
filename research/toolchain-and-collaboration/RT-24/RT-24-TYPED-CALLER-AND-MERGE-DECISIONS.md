# RT-24 — Typed caller obligations and actual merge decisions

**Study** `typed-identity-and-conflicts`, criterion `c3`. **Baseline** `2093c13d05c6b7728b8cc2cbdf0071aefbb1274f`.

[PLAN §4.5](../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle) asks how type, effect and ownership changes affect identities, callers and conflicts. The [frozen common histories](RT-24-COMMON-IDENTITY-HISTORIES.md) already compared the three identity schemes and demonstrated that ignoring ownership and effect order makes eight changes look reusable. This follow-up preserves the exact 28 mutations and asks whether callers can retain their old exact pins, which obligations a new pin would require, and what the executable candidate routes actually report. The [preregistered scope](TYPED-CALLER-MERGE-01/scope.md) and [independent expectation table](TYPED-CALLER-MERGE-01/oracle.json) define the tests.

## What each mutation requires

The ledger crosses each of the seven field changes with all four archived profiles, and each of those 28 inputs with stable entity, explicit lineage and scoped slot. The caller retains its own required Contract. The potential provider owns its provided Contract, and the provider can also have a required Contract on a nested call. Each actual declaration retains the archived proof-input hash inside a separate reference-bearing SPG value. This preserves the exact archived projection and allows independent comparison of the new graph's content identity.

| Frozen mutation | Required check before changing the caller's pin | Bounded result |
| --- | --- | --- |
| Signature from I64 input to U64 input | Preserve every previously admitted argument and check the result type and call ABI. | Type-domain witness. The complete candidate model has no behavior for the required input −1. |
| Body identifier change | Re-establish refinement and evidence under the exact required Contract. | Opaque body token. Refinement stays UNKNOWN. |
| Read then close becomes close then read | Preserve ordered observations and resource state, including failure paths. | Effect-order witness. The changed event trace is outside the finite allowed set. |
| Release once becomes transfer and release | Recheck transfer rights, lifetime, aliases and exactly-once cleanup under the caller's ownership assumptions. | Ownership witness. A transfer at the existing release boundary violates the modeled trace. |
| Public Contract changes | Compare its new promise with the caller's exact existing required Contract and check evidence for the new implementation. | Opaque contract identifier. Refinement stays UNKNOWN. |
| Required Contract changes | Independently recheck the callee's outgoing dependency against its new requirement. Preserve the existing caller's own exact requirement. | Opaque contract identifier. Refinement stays UNKNOWN. Competing changes produce a nested-call conflict. |
| Value representation changes | Check boundary layout and typed conversions, then establish that value and observable behavior survive the conversion. | Opaque representation token. Refinement stays UNKNOWN. |

The [maintained finite checker](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/contract_model.py) confirmed 12 counterexamples and returned UNKNOWN for 16 mutations across the 28 profile-tagged inputs. The separately declared finite witnesses are illustrative of the exact three mutation meanings tested here. They cover a signed input and two resource traces under a complete finite premise. They do not establish that the same source actions are expressible in all four profiles, especially C1 pure. C2 mutable adds state and aliasing obligations, C3 actor adds message ordering and authority, and C4 handler adds handling, resumption and cleanup. These are review obligations. The fixture supplies no production semantics for those wider profiles. [RT-04 alternatives](../../language-design/RT-04/RT-04-TYPE-EFFECT-OWNERSHIP-AND-CAPABILITY-ALTERNATIVES.md)

~~~mermaid
flowchart LR
    A["Frozen field mutation and profile"] --> L["Resolve possible occurrence under candidate scheme"]
    L --> U["Ambiguous or new lifetime: unresolved"]
    L --> C["Unique authorized continuation proposes a new value"]
    C --> G["Closed merge checks graph and exact old pins"]
    G --> O["Keep exact old caller when its callee survives"]
    G --> R["Report dependency, update, or retarget conflict"]
    C --> S["Check materialized caller, callee, and required Contract"]
    S --> V["Compatibility still needs exact semantic evidence"]
    A --> F["Finite oracle supplies counterexample or UNKNOWN"]
~~~

The maintained [occurrence resolver](COMMON-IDENTITY-HISTORIES-01/run.py) found a single successor under each scheme for a true continuation. For a split, explicit lineage exposed two options and the other two schemes found no automatic continuation. An independent caller authorization is required in either case. A same-slot recreation produced one raw scoped-slot match and no stable-entity or explicit-lineage match. The fixture treats the scoped match as a new lifetime needing authority. It submits an unresolved decision to the caller validator in both cases. Classification of lifetime and authority is an input to this adapter. The native candidate validator does not discover lineage or choose a successor.

## Structural results and the classification discrepancy

The [closed merge implementation](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/semantic_merge_core.py) and the [exact caller decision validator](../../PROTOTYPES/DEPENDENCY-GRAPH-01/src/candidate_validation.py) ran independently of the obligation table. Entry, caller, callee and Contract identities are materialized in the dependency graph. Archived projection hashes and actual merge input pins are present in the ledger.

| Structural case across 84 model and mutation pairs | Actual disposition |
| --- | --- |
| Add a caller while retaining its old callee | 84 closed candidates with the exact old caller and callee preserved. |
| Add a caller while removing its exact old callee | 84 dependency conflicts identifying the unselected old hash. |
| Competing callee updates | 72 update/update conflicts and 12 retarget conflicts. |
| Competing explicit caller target versions | 84 retarget conflicts naming the exact call site and target. |
| Candidate keeps its exact old pin | 84 successful structural caller validations. |
| Missing callee, pending migration, stale required Contract, unresolved split, unresolved lifetime, or preserve request with a different hash | All 504 structural caller validations refused. |
| Rebind with an unauthenticated fixture label marked PROVEN | All 84 structural validations accepted the exact materialized shape. Every case remains semantically unapproved. |

The preregistered table classified all competing callee changes as update/update. It disagrees with the 12 required-Contract cases, one for every profile and identity scheme. The maintained core compares the tuple of implementation address, required Contract and path condition per call target. Both branches retain the same nested implementation address and independently change its required Contract. The core reports `retarget` at `nested/direct`. The ledger preserves both the initial expectation and the actual more specific conflict. A driver that presents retarget as only a changed implementation address would hide this distinction.

The PROVEN-label control shows a separate boundary. The caller validator verifies exact references, candidate identities and the presence of an evidence identifier. It does not authenticate or check that evidence. The control uses a named fixture label without a proof, and its structural success is recorded without granting migration authority. The type, effect and ownership counterexamples likewise remain separate from the structural result. The stable entity and scoped slot routes can propose ordinary continuations with less explicit history, while explicit lineage records splits and moves. Preserve an exact pin whenever the old object and its evidence still apply. Require separately authorized lineage for changes of lifetime or ambiguous successors. This cohort supplies no production ranking.

## Scope and reproduction

Criterion `c3` has a comparison across all frozen mutations and all three identity schemes, including the narrower native-prototype conflict class and missing compatibility evidence. At the pinned revision the maintained merge comparison is a Python research prototype exercised by the semantic dependency-index CI. The [accepted ADR-014](../../../draft/adr/014-git-semantic-merge.md) and [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) define the architectural boundaries. A production Toolchain route binding all four profile interpretations, per-call semantic proofs, authority and commit publication is not demonstrated here. The unresolved integration belongs to the corresponding runtime, worktree and mapping acceptance checks.

CPython 3.12.14 on Linux x86-64. The [runner](TYPED-CALLER-MERGE-01/run.py) reproduces the original mutation-identity table and checks the archived source identity before executing the comparisons. Seeds 37 and 91 produce byte-identical [evidence](TYPED-CALLER-MERGE-01/evidence.json). The existing candidate validation and closed merge suites passed 17 tests. Counts use fixed fixture denominators and imply no production error rate. The diagram was checked against the experiment. GitHub rendering was unverified.

~~~sh
study=research/toolchain-and-collaboration/RT-24/TYPED-CALLER-MERGE-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" > /tmp/typed-caller-merge.json
cmp "$study/evidence.json" /tmp/typed-caller-merge.json
(cd research/PROTOTYPES/DEPENDENCY-GRAPH-01 &&   python3 -B -m unittest tests.test_candidate_validation tests.test_rt24_semantic_merge_core)
~~~
