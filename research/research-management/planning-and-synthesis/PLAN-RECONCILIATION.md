# Research plan reconciliation and remaining evidence

## Live study coverage

The [study registry](../registry/README.md) links each [plan](../../../PLAN.md)
item to its tests and reports. Use the [study index](../../../RESEARCH.md#study-reports-by-id)
to follow evidence for a particular criterion. Run
`python3 -B tools/check_research_registry.py` at the repository root for
current coverage. The seven archived MVP items track engineering delivery.
A partial study may have multiple substantive results.

```mermaid
flowchart LR
    Q["Research question"] --> T["Observable criterion"]
    T --> R["Report with primary inputs and scope"]
    R --> C["Independent evaluation and negative controls"]
    C --> V{"Criterion supported?"}
    V -->|Yes| D["Record evidence for this criterion"]
    V -->|No| O["Retain the open test and the next experiment"]
```

Check the actual experiment and the limits on its use before treating a
criterion as met. Review decisions separately. The [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md)
assesses 144 features, 18 pairs and 26 groups. The
[recommendations](ARCHITECTURE-RECOMMENDATIONS.md) address 29 design questions.
The following examples record the scope of those reviews. Current dispositions
and follow-up work live in the registry.

## Remaining studies and premises

| Plan scope | Work present and next missing evidence |
| --- | --- |
| §0.1 corpus relationships | Exact inventory, citation reachability, selected duplicate/supersession judgments and bilingual gap checks are present. The corpus still needs broader semantic contradiction and claim-level comparison. Some public and configured external sources were unavailable on the audited route. [Relationship delta](../RT-00/RT-00-RELATIONSHIP-DELTA-REVIEW.md) · [Citation reachability](../RT-00/RT-00-CORPUS-CITATION-REACHABILITY.md) |
| §0.2 all material claims | The two historical review cohorts and scoped current claim audits are retained. They do not cover every claim in 1,325 research documents. Some original-run material remains unavailable; new executions retain their separate chronology. [Continuation cohort](../RT-00/RT-00-CONTINUATION-CLAIM-REVIEW.md) · [Independent handoff](../RT-00/RT-00-HANDOFF-CLAIM-REVIEW.md) |
| §1.3.2 source-to-verifier correspondence | Refuted, unknown, unsupported, conditional and tool-error dispositions are distinguished. The proof-field experiment uses two renderers and two Lean versions. Full production source-to-backend applicability and renderer integration remain missing. [Toolchain verdicts](../../formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) · [Proof-field matrix](../../formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) |
| §2.6 Dafny | The scoped technical comparison is complete. All five Dafny cases and faults were checked with both solvers, including audited deletions of individual proof hints. Exact LLMLang Toolchain reports identify unsupported production behavioral verification at the same subjects, with separate checked interpretations and finite native controls. Full source-level proof correspondence and matched live-agent guidance remain open. [Guidance and diagnostics](../../formal-verification/RT-07/RT-07-DAFNY-GUIDANCE-DIAGNOSTICS.md) · [Dafny reference](../../formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) · [Actual P01 source](../../formal-verification/RT-07/RT-07-DAFNY-P01-NATIVE-OVERLAP.md) · [P02–P05](../../formal-verification/RT-07/RT-07-DAFNY-TRANSFER-BOUNDARIES.md) |
| §7.5 pricing and contract-only pilots | T01–T04 reference and defect preflights, 14 frozen role setup packages, and the A–F scoring rehearsal run. Independent live participants, sealed evaluation material, resources and blinded results are absent. The 690 public design cells count as planned possibilities; they do not count as executable sealed trials. [Pricing preflight](../../language-design/RT-01/RT-01-PRICING-PILOT-PREFLIGHT.md) · [Contract-only and A–F](../../language-design/RT-01/RT-01-CONTRACT-STUDY-HARNESS.md) · [Variant protocol](../../../agent-test-tasks/VARIANTS.md) |
| §7.5 formal pilots | T33 checks native transitions, cleanup observations and 72 threaded-waker histories per optimization. T42 relates the exact stored copy bodies to an independently checked ordered memory trace under a narrow interpretation. T51 checks a full finite model against native/SQLite observations and extends it with 4,608 overlapping database histories. The movable-scope check finds a counterexample to mapping raw cancellation directly to T33 cleanup. General source-to-proof correspondence, arbitrary native scheduler linearization and wider target applicability remain open. [T33 movable cleanup](../../language-design/RT-01/RT-01-T33-MOVABLE-CLEANUP.md) · [T33 threaded wakes](../../language-design/RT-01/RT-01-T33-THREADED-WAKE.md) · [T42 operational copy](../../language-design/RT-01/RT-01-T42-OPERATIONAL-COPY.md) · [T51 writer overlap](../../language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) |
| §7.8–7.9 context, syntax and assistance | Same-revision context recovery, controlled failure attribution, independent build checks and fixed-output tool comparisons are present. The [context trial](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-LIVE-CONTEXT.md) measures acceptance, actual tokens and automated review effort. The [syntax trial](../../language-design/RT-31/RT-31-PINNED-PROFILE-TRIALS.md) compares three profiles. Both need matched reruns under [verifiably published protocols](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090). [Context replay](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md) · [MCP attribution](../../language-design/RT-31/RT-31-ATTRIBUTION-CAPTURE-LIMITS.md) |
| §4.1 live generation | The scripted controls have separate local inference follow-ups. In the [SGLang trial](../../language-design/RT-01/RT-01-SGLANG-PINNED-INFERENCE.md), eight of 36 attempts lack a demonstrated valid edit within budget. The [DSPy trial](../../language-design/RT-01/RT-01-DSPY-PINNED-LOCAL.md) lacks a verifiable selection before held-out evaluation. The loopback self-test covers cold and warm request accounting. The matched vLLM and SGLang serving comparison remains open. [SGLang](../../language-design/RT-01/RT-01-SGLANG-FRONTEND-REPLAY.md) · [DSPy](../../language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md) · [Engine protocol](../../language-design/RT-01/RT-01-ENGINE-PREFIX-TRACE.md) · [Cache structures](../../language-design/RT-01/RT-01-ENGINE-CACHE-STRUCTURES.md) |

## Continuation evidence and external prerequisites

The historical examples below preserve their own experimental scope. See
the [current registry](../registry/README.md) for later observations and
remaining checks.

| Scope | Additional continuation evidence |
| --- | --- |
| §0.1–0.2 | The exact baseline audit checks 133 distinct commit strings. The source resolution audit checks 1,336 declarations in 747 receipts and separates verified historical paths from matched content. The authority audit contrasts relevant historical and live references with exact acceptance history and reruns the recovered RT-19 prototypes. [Baseline pins](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md) · [Receipt resolution](../RT-00/RT-00-RECEIPT-SOURCE-RESOLUTION.md) · [ADR references](../RT-00/RT-00-ADR-STATUS-REFERENCES.md) |
| §1.3.2 | Current scalar verification output is captured and tested through Boogie and direct Z3. The F64 bridge adds native unsigned-word observations and the arithmetic study separates finite refutation from unrestricted proof exhaustion. [Scalar](../../formal-verification/RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) · [F64 bridge](../../formal-verification/RT-33/RT-33-F64-NATIVE-BRIDGE.md) · [Arithmetic](../../compiler-and-translation/RT-13/RT-13-LLMLANG-F64-ROUNDING.md) · [Actual scalar verdict reuse](../../formal-verification/RT-33/RT-33-SCALAR-SPELLING-PROOF-REUSE.md) · [Full-range scalar checks](../../formal-verification/RT-33/RT-33-SCALAR-WIDE-CORRESPONDENCE.md) |
| §1.3.2, I64 binding and calls | Exact production captures cover public and provided outcomes, checked overflow and required declarations at calls. Rebinding requires fresh checks under changed proof inputs, while restoration reuses applicable successful procedures. Source replay distinguishes genuine call or body violations from an `UNKNOWN` modular witness. [Public refinement](../../formal-verification/RT-33/RT-33-I64-PUBLIC-REFINEMENT.md) · [Binding reuse](../../formal-verification/RT-33/RT-33-I64-BINDING-REUSE.md) · [Overflow](../../formal-verification/RT-33/RT-33-I64-ERROR-REFINEMENT.md) · [Pinned calls](../../formal-verification/RT-33/RT-33-I64-CALL-ERROR.md) |
| §2.6 | All five native task mechanisms and exact fault expressions have independently checked finite tests, alongside the 26 Dafny verifier outcomes. The exact P01–P05 bindings cover a snapshot copy, signed search, concrete sorting passes and scoped physical arena models. The comparison checks 11 subject identities against 39 original Dafny clause lines. Production-wide proof transfer and the participant comparison remain open. [P01 snapshot](../../formal-verification/RT-07/RT-07-DAFNY-P01-SNAPSHOT-PROOF.md) · [P02 signed search](../../formal-verification/RT-07/RT-07-DAFNY-P02-SIGNED-LOOP.md) · [P03 ordered passes](../../formal-verification/RT-07/RT-07-DAFNY-P03-ORDERED-PASSES.md) · [P04 flat stores](../../formal-verification/RT-07/RT-07-DAFNY-P04-ARENA-PROOF.md) · [P05 recursion](../../formal-verification/RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md) · [Dafny transfer](../../formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md) |
| §7.5 | All 69 released task briefs pass public shape checks. T05–T06 compares two native consumers and three replacement candidates. T33 now tests cleanup acknowledgment and sticky flags separately on the shipped local executor. [Public assignment roster](../../language-design/RT-01/RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) · [Pricing replacement](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md) · [T33 projection](../../language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) |
| §7.8–7.9 | Two exact tokenizer vocabularies measure 73 public packets and 16 pinned context views under three reversible renderings. Input counts, context sufficiency and live model outcomes have distinct evidence. The latest production comparison identifies the scalar source-form contribution to exact implementation identity. [Production profiles](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) [Tokenization](../../language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md) |

The [original readiness probe](EXTERNAL-EXECUTION-READINESS-01/run.py) makes unauthenticated HEAD requests to public model metadata endpoints and checks only declared local capabilities. The [host receipt](EXTERNAL-EXECUTION-READINESS-01/evidence.json) records proxy tunnel refusal at the Hugging Face and official Ollama endpoints, while an npm control succeeds. No CUDA, ROCm or render devices are visible. A Landlock version query returns ENOSYS, which describes the visible syscall interface. A nested bubblewrap launch cannot set up its UID map on this host. The [descriptor-based worker experiment](../../security/RT-16/RT-16-WORKER-ISOLATION-2026-11-25.md) remains a bounded native isolation control for a different launch interface. These checks leave the approved model path and isolated evaluator required for scored trials unresolved.

~~~mermaid
flowchart LR
    R["Exact public task, model settings and evaluator roster"] --> P["Check service and evaluation isolation prerequisites"]
    P --> A["If available, run preflight and matched live trials"]
    P --> B["If unavailable, retain exact lower-level experiments and missing observations"]
    B --> C["No scored live samples or performance ranking"]
~~~

The existing [engine protocol](../../language-design/RT-01/RT-01-ENGINE-PREFIX-TRACE.md) provides the runnable matched SGLang and vLLM trace driver once common model, tokenizer and hardware settings are available. The [trial protocol](../../../agent-test-tasks/PROTOCOL.md) requires sealed evaluation outside the participant's workspace. The readiness probe neither sends prompts nor accesses sealed fixtures. Run it with CPython 3.12.14 and curl on the chosen host to record a new observation. Its time and capabilities are intentionally live fields. The observed refusals apply only to the tested environment and public routes.

~~~sh
fixture=research/research-management/planning-and-synthesis/EXTERNAL-EXECUTION-READINESS-01
python3 -B "$fixture/run.py" > external-execution-readiness.json
~~~

The [inventory](../RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#t69-checkpoint) reconstructs 5,364 exact artifacts, the [anchor replay](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#t69-checkpoint) finds zero first-party errors, and the [eleven-study claim audit](../RT-00/RT-00-FORMAL-PUBLIC-CLAIMS.md) reconciles selected formal claims against 111 Git blobs. The [organizer calibration](../../language-design/RT-01/RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md) independently evaluates all seven public task pairs.

The [source-provenance continuation](../RT-00/RT-00-RECEIPT-ALL-FILE-TYPES.md) resolves 178 additional archived fields, and the [wording review](../RT-00/RT-00-TEXT-OVERLAP.md) adjudicates all ten selected relationships. The [T50 step replay](../../language-design/RT-01/RT-01-T50-STEP-CORRESPONDENCE.md) and [T41 arithmetic replay](../../language-design/RT-01/RT-01-T41-LOADED-ARITHMETIC.md) extend exact subject correspondence. The [anchor checkpoint](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#loaded-arithmetic-checkpoint) replays with zero first-party errors.

The [readiness recheck](EXTERNAL-EXECUTION-READINESS-01/continuation-1ac31fa9.json) observes the same public proxy refusals and unavailable isolation primitives after the executor resumed.

See the [69-assignment public evidence roster](../../language-design/RT-01/RT-01-PUBLIC-CALIBRATION-ROSTER.md) and the [resumed Logos rebuild and checked proof comparison](../../formal-verification/RT-07/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md#resumed-build-and-restricted-comparison). The [anchor recheck](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#public-calibration-checkpoint) reports zero first-party errors.

The [historical source audit](../RT-00/RT-00-RECEIPT-PRODUCER-HISTORY.md) closes the enumerated 189-field provenance set. The [current anchor replay](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#historical-source-audit-checkpoint) finds zero first-party errors.

The [concurrent and incremental solver evidence](../../formal-verification/RT-33/RT-33-NATIVE-VCG-INCREMENTAL.md), [current source inventory](../RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#verification-continuation-checkpoint), and [current anchor scan](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#verification-continuation-checkpoint) bind the latest scoped deliverables.

The [inventory](../RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#predicate-transformer-continuation-checkpoint) verifies 5,619 tracked artifacts and explicit document-link reachability for all 1,504 reports. An [independent anchor scan](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#predicate-transformer-continuation-checkpoint) finds zero first-party errors across 15,309 link occurrences. The [predicate-transformer study](../../formal-verification/RT-33/RT-33-NATIVE-VCG-TRANSFORMERS.md) and [SMT and X64 claim audit](../RT-00/RT-00-SMT-X64-CLAIM-AUDIT.md) record the added bounded evidence.

The [corpus inventory](../RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#certificate-stream-continuation-checkpoint) verifies 5,657 artifacts and document-link reachability for all 1,512 Markdown and MDX files. The [offline link check](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#certificate-stream-continuation-checkpoint) confirms zero first-party errors, and the [citation delta](../RT-00/RT-00-VERIFICATION-CITATION-DELTA.md) records 22 added public request URLs. The [bounded ordered certificate-stream proof](../../formal-verification/RT-33/RT-33-LLMLANG-LRAT-TRACE.md) adds model-level soundness for that profile.

The [state and native route inventory](../../formal-verification/RT-33/RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) completes VCG-01 for the frozen initial comparison cohort. The [Boogie 3.5.5 package replay](../../formal-verification/RT-33/RT-33-BOOGIE-355-NUGET-REPLAY.md) fills the reference package identity gap for VCG-08. The [veriT archive replay](../../formal-verification/RT-33/RT-33-VERIT-ARTIFACT-AVAILABILITY.md) runs the historical CAV artifact and records three Carcara refusals.

The [PC99 boot qualification](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOOT-QUALIFICATION.md) adds reproducible feature refusals for both pinned images and a monitor-checked ring-three observation in a separate diagnostic build. The [bounded DIMACS text binding](../../formal-verification/RT-33/RT-33-LLMLANG-LRAT-DIMACS.md) checks the exact accepted signed rows against the ordered certificate checker. The [Bochs PCID-enabled handoff](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-BOOT.md) adds checked runtime observations for both exact PC99 ELF files while leaving the broader X64-M1 requirements open. The [seL4_Yield replay](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-YIELD.md) adds one exact ABI and trap/context transition with a matched no-call control. The independent follow-ups [audit archived claims](../RT-00/RT-00-LATE-VERIFICATION-CLAIMS.md), [check the current migration gate](../../formal-verification/RT-33/RT-33-VCG-MIGRATION-GATE.md) and [validate an exact rational certificate rule](../../formal-verification/RT-33/RT-33-LINEAR-CERTIFICATE-BINDING.md). Later evidence covers [physical paging words](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-PAGE-WALK.md), [four-bit semantics](../../formal-verification/RT-33/RT-33-TINY-BV-CHECKED-BOUNDARY.md), [deadline publication](../../formal-verification/RT-36/RT-36-TOOLCHAIN-DEADLINE-PUBLICATION.md) and the [historical changed-role queue](../RT-00/RT-00-CHANGED-ROLE-QUEUE-REPLAY.md). The [frozen solver and checker cohort](../../formal-verification/RT-33/RT-33-SMT-EXACT-COHORT.md) links 297 bounded query labels to exact scope and evidence without closing the wider SMT-01–06 group. The [verification archive route audit](../RT-00/RT-00-VERIFICATION-ARCHIVE-ROUTES.md) adds structured package reachability and scope comparisons to Stage 0.1. The [linked INVPCID replay](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-PC99-INVPCID.md) observes the type-2 instruction complete at boot on both exact images, with cache effects still open.

## Verification authority

The [recommendation update](ARCHITECTURE-RECOMMENDATIONS.md#verification-decisions-and-remaining-work) evaluates the verification decisions at `6cde2554e638bd9cd9027eb991c2488b218580ee`. Between the synthesis publication and that revision the [RFC](../../../draft/RFC.md) changed from blob `4a207c36c2676fa2657f0e86caa4bc2d1dd93374` to `ad14581d4bc67663a564846340f297e65d47d795`. Of the nine ADRs in the historical check, only ADR-018 changed. Applying the original unchanged-file test to today's checkout would reject the documented amendment.

| Review point | Reading of the RFC at the review revision | Remaining limit |
|---|---|---|
| ADR-018 and ADR-082, accepted | The scalar target and verification architecture sections assign generation to LLMLang and preserve legacy checks until migration. The amendment changes generation and backend priority while retaining capability and evidence policy. | The RFC expresses VER-ARCH requirements in prose. The table below records the scope and limits for each requirement. |
| ADR-037 and ADR-040, accepted | RFC lines 665–668 preserve legacy scalar verification during migration, supported counterexample replay and revision identity. Lines 3289–3292 retain the primitive trust boundary and modeled digests. | ADR-037 lines 243 and 256 change the route description and diagram. ADR-040 line 120 extends the ban on silently assuming primitive conformance to the native generator. Neither edit establishes provider correctness. |
| ADR-083, accepted | All 16 SMT-ARCH rows match the decision verbatim. The RFC allows external solvers and requires independent checking under strict policy. | Matching text supplies no evidence of checker soundness, source correspondence or implementation coverage. |
| ADR-084, proposed | The Sources entry and the open seL4 research section keep the PC99 target provisional. | No adopted kernel profile or end-to-end proof follows from the proposal. |

### Native verification coverage

The following manual comparison uses [ADR-082 lines 29–40](https://github.com/aivibeflow/LLMLang/blob/6cde2554e638bd9cd9027eb991c2488b218580ee/draft/adr/082-native-verification-ir-and-vcg.md#L29-L40) and the [RFC at the same revision](https://github.com/aivibeflow/LLMLang/blob/6cde2554e638bd9cd9027eb991c2488b218580ee/draft/RFC.md#L2904-L2967). Each row identifies a passage and the interpretation used in the recommendation. Where the RFC compresses a rule, retain the more specific ADR condition.

| Requirement | RFC lines | Reading and qualification |
|---|---|---|
| VER-ARCH-001 | 2906–2914 | LLMLang owns the versioned typed VIR derived from the resolved graph. The ADR explicitly requires formal semantics. The passage describes shared semantics and typed models. |
| VER-ARCH-002 | 2906–2914, 2916–2921 | Native generation identifies all required obligations with provenance. The core path excludes reliance on external generators. |
| VER-ARCH-003 | 2916–2921 | External frameworks cannot define core semantics. The RFC names Boogie and Why3. Apply the ADR restriction also to Viper, Dafny and equivalent frameworks. |
| VER-ARCH-004 | 2910–2914, 2920–2921 | Solver-independent obligations and versioned capability interfaces support direct adapters. Keep solver-specific syntax confined to transport as stated in the ADR. |
| VER-ARCH-005 | 2906–2910 | Compilation and verification share the resolved identities and target profile. VIR remains derived. |
| VER-ARCH-006 | 2923–2931 | Independent checking binds the certificate to the query. Strict admission rejects unsupported evidence. Trusted-solver policy is a separate case. |
| VER-ARCH-007 | 2923–2929, 2933–2942 | The trust base, premises, provider closure and query correspondence bound each result. The ADR requires recording evidence strength per claim. |
| VER-ARCH-008 | 2940–2942 | The RFC names invalidation inputs and a full recomputation reference. Compare both generation and admission under changes. |
| VER-ARCH-009 | 2918–2921, 2923–2931 | Optional research, differential and replay routes remain subject to evidence checks. Tool agreement alone cannot close a claim. |
| VER-ARCH-010 | 2933–2939 | The theorem target includes source correspondence and implementation binding. ADR-082 identifies Lean as the initial proof environment. |
| VER-ARCH-011 | 2923–2931 | Distinguish solver reports, checked evidence, conditional and bounded findings, replayed violations and unresolved evidence. |
| VER-ARCH-012 | 2916–2918, 2959–2967 | The post-migration dependency rule covers direct and transitive dependencies. Keep legacy checks until parity, review and clean build, install and CI evidence exist. |

The [authority check](check_authority.py) uses the published main history.
The nine accepted decisions and RFC at `aaab501bb20ff93c700e1e08a3060ff61a486558`
match the original technical inputs. The review revision contains the six
decision changes identified above. The checker validates those files, the
RFC passages, decision statuses and the links to current recommendations.
Run it from a full clone with the reviewed architecture documents.

```sh
python3 -B research/research-management/planning-and-synthesis/check_authority.py
```
