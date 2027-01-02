# LLMLang feature compatibility and feasibility audit

This audit addresses [PLAN §8, step 8](../../../PLAN.md#8-immediate-execution-order) and [issue #370](https://github.com/aivibeflow/LLMLang/issues/370). It reconciles the complete feature inventory against admitted decisions and scoped research. The input revision is `fd6679dbd01e24888af6f6d884cb9a669ceace8d`. It pins the feature registry, plan, research register, taxonomy, option matrix and dependency map, with exact blob identities in the ledger. Later comparisons are identified separately. Feature assessments describe the researched boundary and carry no adoption authority.

## Method and result

The [assessment register](FEATURE-AUDIT-01/assessment.tsv) evaluates each of 144 features individually. A condition states what a result covers, the remaining mechanism or the unverified premise. The linked [evidence directory](FEATURE-AUDIT-01/sources.json) identifies exact reports, dependency edge IDs and applicable open questions for every evidence group. The [interaction register](FEATURE-AUDIT-01/interactions.tsv) separately assesses 18 representative pairs and 26 higher-order interactions. It covers deterministic observation and concurrency, obligation coverage, dependency closure, translation, identity, merge, native resource lifetime, trust, package resolution, model context and migration. Other pairs carry an explicit Unresolved default, including component pairs of assessed groups where no pairwise assessment was made. This default and the named tests prevent interpreting missing evidence as compatibility. No independence claim is inferred from the working branch authorship.

```mermaid
flowchart LR
    S["Pinned feature, dependency and decision registries"] --> F["Assess each named feature"]
    S --> X["Select material pair and group requirements"]
    E["Scoped source, replay and counterexample records"] --> F
    E --> X
    F --> C["Classify and name the exact limits"]
    X --> C
    C --> L["Retain conflicts and unreviewed relationships"]
    C --> R["Link recommendations to open LL questions"]
```

| Classification | Meaning | Feature count |
| --- | --- | ---: |
| Compatible | Coexists with the stated checked partner and scope | 16 |
| Conditional | Requires the stated mechanism, premise, narrower claim or additional evidence | 116 |
| Unresolved | Available results do not establish feasibility or applicability | 11 |
| Not Selected | Outside the applicable baseline policy | 1 |
| Conflict | The named combination of requirements has a distinguishing contradiction | 0 as standalone features |
| Impossible | An explicit general guarantee is logically unattainable under the stated premises | 0 as standalone features |

The interaction ledger records conflicts and one impossibility at requirement level. A feature can remain useful in a narrower scope even where a specific combination fails. A Conflict or Impossible result needs the exact incompatible requirements. Development cost or an unavailable environment belongs in a conditional or unresolved finding.

## Conflicts, restrictions and compatible paths

| Interaction | Evidence and possible relaxation |
| --- | --- |
| **I02**, deterministic full effects across admitted actor deliveries | The same test input has six full ordered observations. Requiring one full trace while admitting all six orders gives different values to the same purported deterministic observation. Choose one governed order with evidence, define a trace set, or explicitly narrow the public projection. [Parsed resource corpus](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) · [Common publication comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) |
| **I03/I34**, terminal publication while cleanup waits | The native T33 mutation publishes from a state where cleanup is unfinished and its independently expected result remains pending. An after-settlement response preserves the requirement. A separate provisional event can expose progress without being a completion receipt. [T33 native transitions](../../language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md) |
| **I05**, total termination checking for all admitted arbitrary computations | If the admitted fragment simulates arbitrary machines, map any machine and input to a program that halts exactly when that machine does on its input. A total exact termination answer on every resulting program would decide the halting problem. Restrict the fragment, require applicable proof, or return an explicit unknown. This is an analytical boundary independent of solver runtime. [Proof orchestration](../../formal-verification/RT-33/PROOF-OBLIGATION-BENCHMARK.md) |
| **I07**, complete precise reuse from insufficient information | The observed graph has a call with no enumerable target. Exact edits can alter a possible callback effect without being visible in the modeled callee list. Requiring both zero over-invalidation and zero stale reuse from that same incomplete list precludes distinguishing the two scopes. Include complete target evidence or widen/recompute conservatively. [Call dependency replay](../../semantic-representation/RT-06/RT-06-CALL-DEPENDENCY-BOUNDARIES.md) |
| **I09**, replacement under one unchanged exact implementation identity | A selected binding can change while the previously pinned body remains addressable. Replacing the pinned body under its old exact identity would violate the accepted call meaning. Advance the exact binding and affected receipts, or retain the old provider for its old request. [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md) · [Exact dependency replay](../../semantic-representation/RT-06/RT-06-SERVER-CALL-REPLAY.md) |
| **I12**, external-only authoritative objects with a complete reconstructible checkout | A clean text merge can omit declared source required for semantic reconstruction. Require a complete declared source tree and exact external pins before admission. The prior external-only authoritative KV alternative remains historical under ADR-014. [Source closure replay](../../toolchain-and-collaboration/RT-24/RT-24-GIT-REPLAY-SOURCE-CLOSURE.md) · [ADR-014](../../../draft/adr/014-git-semantic-merge.md) |
| **I15**, revocation effective before an unfenced use | In the native descriptor and emulated issuer scope, admission-only checks allow a stale effect after revocation. Successful effect-time checks share a serialization boundary with the effect. Relax the guarantee to lease duration or introduce a gate that orders the actual effect. [Issuer replay](../../language-design/RT-04/RT-04-PLATFORM-ISSUER-REPLAY.md) |
| **I27**, scoped exact local receipts and validation | T51's TLC graph, native decision and SQLite adapter agree for all 32,256 distinct transitions. The stale mutation preserves the sum and gives a wrong history. Keep ordered historical receipt and exact prior-state checks in addition to local conservation. [Joint ledger replay](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) |

The **parsed source-to-publication comparison** strengthens the feasible common boundary with 24,576 local checks. It does not make the four restricted profiles complete candidate languages. Representative performance, usability, foreign interaction and evolution measurements across whole implementations remain absent. The **hosted FFI audit** names support and failure boundaries across 16 configured OS/CPU pairs; an object/link check and emulator or alternate provider carry only their stated deployment weight. **Proof evidence** remains scoped to exact subject, verdict class, checked translation/assumptions and tools. **Git and package evidence** separate authoritative source, reproducible views, artifact bytes and authorization. Those interactions determine applicability before weighting other trade-offs. [Parsed comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) · [FFI matrix](../../compiler-and-translation/RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md) · [Verdict distinctions](../../formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) · [Accepted decision crosswalk](../ACCEPTED-ADR-RESEARCH-BASELINE.md)

## Validation and limits

The [validator](FEATURE-AUDIT-01/check.py) checks unique feature coverage, evidence and exact Git blob existence, all referenced edge and LL identifiers, pair/group totals, and records current ADR status from the pinned tree. The [ledger](FEATURE-AUDIT-01/evidence.json) retains all 144 assessments, 44 stated interactions and exact input identities. There are 10,296 possible feature pairs, of which 10,278 are explicitly unresolved by default. The theoretical impossibility and conflict arguments are stated above with their premises. The validator checks the references and structure. The cited experiments and source reviews supply substantive evidence. This audit does not rerun all cited experiments or establish conditions for an unreviewed relationship.

```sh
fixture=research/research-management/planning-and-synthesis/FEATURE-AUDIT-01
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > feature-audit.json
cmp "$fixture/evidence.json" feature-audit.json
```

The validation ran with Git 2.56.1 and CPython 3.12.14. Mermaid source was checked against the audit flow. Hosted rendering remains unverified. [Registry](../../../FEATURE-REGISTRY.md) · [Research option matrix](../RESEARCH-OPTION-MATRIX-01.md) · [Dependency map](../RESEARCH-DEPENDENCY-MAP.md) · [Open decisions](../../../PLAN.md#91-open-design-questions)
