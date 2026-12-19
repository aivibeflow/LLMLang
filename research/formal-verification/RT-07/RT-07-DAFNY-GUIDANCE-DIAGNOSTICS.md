# RT-07 — Proof guidance and diagnostics for Dafny P01–P05

[PLAN §2.6](../../../PLAN.md#dafny-language-and-verification-transfer-study-cross-cutting-stage-2) asks which Dafny obligations and guidance transfer to LLMLang. The [construct comparison](RT-07-DAFNY-CONSTRUCT-TRANSFER-2026-11-25.md) and [scoped native comparison](RT-07-DAFNY-NATIVE-TRANSFER.md) map the shared semantics and the five deliberate faults. This study keeps each Dafny method's public contract and executable implementation fixed while removing one proof-only annotation at a time. For the reference and faulty bodies, it pairs exact Dafny verifier diagnostics with fresh reports from the ordinary LLMLang Toolchain.

## Comparison and acceptance rules

A proof annotation here is an explicit loop invariant, decreases clause or local assertion. Removing one keeps the public preconditions, postconditions and data-frame declarations intact. Other hints remain in place, including any ghost snapshot needed by those hints. For Dafny this answers which specific omissions are tolerated by each configured verifier. It does not find a minimal proof or establish that the same implementation cannot verify using a different annotation. Changes to a contract would answer a different question.

The LLMLang subjects are the published U8 copy, I32 search and sort, and the two arena implementations. They use an assumed raw-memory primitive and an otherwise plain contract. They carry exact typed identities and additional memory, range, count or representation requirements in the corresponding checked interpretations. A runtime predicate is a property checked by a separate oracle on observed executions. A behavioral verification check in this study means a Toolchain body or refinement proof reported against the exact subject. Publication, a successful build, or a raw-memory assumption does not supply that property.

~~~mermaid
flowchart LR
    P["Five shared contracts and paired implementation faults"] --> D["Dafny: replay exact methods, then erase one proof hint per run"]
    P --> L["LLMLang: republish the matched exact typed fixtures"]
    D --> A["Capture proof acceptance, error sites and incomplete outcomes"]
    L --> B["Inspect exact primitive, status and behavioral checks"]
    L --> C["Use separate Lean interpretations and native oracles"]
    A --> Q["Record annotation dependencies and backend support"]
    B --> Q
    C --> Q
~~~

The two branches investigate different evidence. Dafny verifies each full source contract with its annotated implementation. The current LLMLang Toolchain reports a conditional primitive boundary on the exact stored body. The independent LLMLang interpretation and the native replay can distinguish the reference and faulty variants without making a Toolchain verification claim.

## Results

All ten unchanged Dafny references verify and all ten fault invocations reject the published mutant, with five cases under two solver profiles. The recorded locations and messages reproduce the corresponding archived diagnostics.

| Case | Source guidance exercised | Dafny fault diagnostic | LLMLang scope for the corresponding fault |
| --- | --- | --- | --- |
| P01 copy | Three loop invariants for range, copied prefix and outside frame, plus a remaining-length rank. Ghost state and the scratch snapshot stay in place. | Two invariant maintenance failures and an out-of-range write. | Conditional unsafe source. The [snapshot proof](RT-07-DAFNY-P01-SNAPSHOT-PROOF.md) exposes both a missed destination and a corrupted frame on the same input. The byte-range interpretation requires disjoint scratch. |
| P02 search | Two loop invariants, one rank and three local order or absence assertions. | The decreases expression might not decrease. | Conditional unsafe source. The [signed-loop proof](RT-07-DAFNY-P02-SIGNED-LOOP.md) exhibits the repeated singleton state. The native deadline is a bounded observation. |
| P03 sort | Seven invariants, two ranks and four local assertions. Assertion isolation is held fixed. | The multiplicity assertion might not hold. | Conditional unsafe source. The [ordered-pass proof](RT-07-DAFNY-P03-ORDERED-PASSES.md) exhibits a complete ordered result that loses an occurrence. The full-sort property requires sufficient pass budget. |
| P04 links | No local proof hints. The public contract supplies alias, vacancy, validity and frame premises. | A postcondition for the reciprocal update could not be proved. | Conditional unsafe source. The [arena proof](RT-07-DAFNY-P04-ARENA-PROOF.md) exposes the missing reverse observation in the exact one-store subject. |
| P05 tree count | One explicit structural decreases clause. The result type and count bound remain fixed. | The count postcondition could not be proved and a checked newtype conversion might fail. | Conditional unsafe source. The [arena proof](RT-07-DAFNY-P05-ARENA-PROOF.md) connects the decreasing wrong-child recurrence to an incorrect result. |

The ten fresh Toolchain reports all return `ASSUMPTIONS_RECORDED`, zero behavioral checks, and an `ASSUMED` `unsafe_source` boundary. Each exact source identity matches the earlier native receipt. The native and checked source models reject the erroneous behaviors under their individual assumptions. The ordinary Toolchain does not reject these five faulty bodies through the equivalent Dafny obligations. The equivalent production proof obligations remain unsupported for all five subjects in this profile. A restricted, checked Dafny rendering remains viable for the mapped spans and affine-loop subset. It would need to retain exact subject, observation and assumption provenance and reject each fault with an applicable obligation. Keep an independent LLMLang verification interface for the unsupported fragment and carry the status of each premise alongside its exact subject.

### Single-annotation deletions

There were 24 distinct deletions and 48 verifier invocations across the two profiles. The comparison below counts distinct deletions, with either disagreement or one incomplete invocation placed in the last column.

| Case | Verifies with both | Obligation unproved with both | Profiles differ |
| --- | ---: | ---: | ---: |
| P01 | 1 | 3 | 0 |
| P02 | 4 | 2 | 0 |
| P03 | 5 | 5 | 3 |
| P04 | 0 | 0 | 0 |
| P05 | 1 | 0 | 0 |
| Total | 11 | 10 | 3 |

Each of the five explicit decreases clauses could be omitted individually while preserving a verified reference in both profiles. Dafny's termination checking still rejects the stalled binary search in the full proof. All twelve invariant deletions lose successful verification in at least one profile. Of the seven local assertions, six can be omitted individually under both profiles, including the three binary-search assertions. The earlier two-assertion P02 deletion remains a separate checked variant. These results do not establish that all individually removable hints can be deleted together.

The three solver differences all concern P03. Removing the cross-boundary ordering invariant (line 67) or the inner minimum invariant (line 75) leaves unproved obligations with Z3 4.12.1 and causes a 20-second verifier timeout with Z3 4.14.1. Removing the pre-swap slice decomposition assertion (line 86) leaves an unproved assertion with Z3 4.12.1 and verifies with Z3 4.14.1. The source outcome is therefore sensitive to the selected solver profile. The timeouts are incomplete evidence. The receipt retains the exact source edit, outcome and diagnostic site for each profile.

## Reproduce

Use Dafny 4.11.0 with its exact bundled Z3 4.12.1 and 4.14.1 and CPython 3.12.14. The runner uses one verifier worker per invocation, a 20-second verification limit and a 75-second process deadline. The solver profiles use separate temporary directories. The study records classifications and exact structured diagnostics without drawing timing conclusions. The same pinned Toolchain Server revision and solver environment as the [native comparison](RT-07-DAFNY-NATIVE-TRANSFER.md) reproduce the ten reports.

The Toolchain replay uses the [JSON body records](RT-07-DAFNY-NATIVE-TRANSFER.md#body-records-and-replay-identity). Its source paths and file digests change. The final diagnostic comparison still reads the archived receipts.

~~~sh
fixture=research/formal-verification/RT-07/DAFNY-GUIDANCE-DIAGNOSTICS-01
LC_ALL=C PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$DAFNY" > dafny-guidance.json
cmp "$fixture/evidence.json" dafny-guidance.json
PYTHONHASHSEED=91 python3 -B "$fixture/toolchain.py" "$LLMLANG_SERVER" > dafny-toolchain.json
python3 -B research/formal-verification/RT-07/DAFNY-NATIVE-TRANSFER-01/check.py --compare "$fixture/toolchain.json" dafny-toolchain.json
python3 -B "$fixture/compare.py" > dafny-diagnostic-comparison.json
cmp "$fixture/comparison.json" dafny-diagnostic-comparison.json
~~~

The [independently specified deletion spans and comparison](DAFNY-GUIDANCE-DIAGNOSTICS-01/compare.py), [Dafny receipt](DAFNY-GUIDANCE-DIAGNOSTICS-01/evidence.json) and [Toolchain reports](DAFNY-GUIDANCE-DIAGNOSTICS-01/toolchain.json) identify the corresponding exact proof and diagnostic inputs. Both raw receipts match byte-for-byte at Python hash seeds 37 and 91 in this environment. The Mermaid source was inspected against the experiment paths. Hosted rendering was not tested.

## Remaining live comparison

There were zero model or human participant observations. The [host readiness receipt](../../research-management/planning-and-synthesis/EXTERNAL-EXECUTION-READINESS-01/evidence.json) and [prerequisite analysis](../../research-management/planning-and-synthesis/PLAN-RECONCILIATION.md#continuation-evidence-and-external-prerequisites) record the unavailable authorized model and independent evaluator environment. The technical alternative uses the same specifications, fixed proof edits and seeded faults across the pinned verifier settings. After those external prerequisites are met, the [trial protocol](../../../agent-test-tasks/PROTOCOL.md) gives the paired authoring and independent evaluation procedure. First qualify each language arm with the reference and mutations using the commands above. Use the public P01–P05 solutions and deletions for preflight only, and prepare hidden variants outside the authoring workspaces. Report behavioral success and formal coverage separately. Count repairs, false positives, incomplete proofs and unsupported cases. No relative agent effort, model success rate or human readability result follows from this technical comparison.
