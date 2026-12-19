# Research plan reconciliation and remaining evidence

This reconciliation binds the [research plan](../../../PLAN.md) at `f2aacb1349c6acb4c5b099ae87ce4bbe84791424` to its scoped reports, independent checks and unresolved evidence. Its purpose is to complete the audit and recommendation deliverables while preserving real gaps in the research programme. It distinguishes plan items already checked at the pinned revision, bounded investigations with a wider remaining claim, externally dependent observations, and the three reporting deliverables completed in this change.

```mermaid
flowchart LR
    P["Pinned plan checklist and research register"] --> R["Follow exact experiment and review links"]
    R --> B["Record scoped results and open premises"]
    A["Accepted ADR and RFC input blobs"] --> C["Cross-check the feature audit and recommendations"]
    B --> C
    C --> H["Keep unresolved questions and external studies visible"]
```

The [scoped disposition inputs](PLAN-RECONCILIATION-01/open-items.json) identify evidence and remaining work. The [machine reconciliation](PLAN-RECONCILIATION-01/evidence.json) preserves all 79 pinned checkbox entries, heading, line and scope. Of those, 62 already had a checked status. The other 17 contain five broader technical claims, nine external-evidence studies and three final synthesis deliverables. The [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md) assesses all 144 registry entries, 18 pairs and 26 groups. The [architecture recommendations](ARCHITECTURE-RECOMMENDATIONS.md) explain the trade-offs and tests that could change the guidance for every one of the 29 numbered open design questions. The [parsed comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md) uses the same finite source workload and exact publication cases for four policy bundles. It cannot rank fully implemented candidate languages in the absence of shared performance, interoperability, evolution and usability evidence.

## Remaining studies and premises

| Plan scope | Work present and next missing evidence |
| --- | --- |
| §0.1 corpus relationships | Exact inventory, citation reachability, selected duplicate/supersession judgments and bilingual gap checks are present. The corpus still needs broader semantic contradiction and claim-level comparison. Some public and configured external sources were unavailable on the audited route. [Relationship delta](../RT-00/RT-00-RELATIONSHIP-DELTA-REVIEW.md) · [Citation reachability](../RT-00/RT-00-CORPUS-CITATION-REACHABILITY.md) |
| §0.2 all material claims | The two historical review cohorts and scoped current claim audits are retained. They do not cover every claim in 1,325 research documents. Some original-run material remains unavailable; new executions retain their separate chronology. [Continuation cohort](../RT-00/RT-00-CONTINUATION-CLAIM-REVIEW.md) · [Independent handoff](../RT-00/RT-00-HANDOFF-CLAIM-REVIEW.md) |
| §1.3.2 source-to-verifier correspondence | Refuted, unknown, unsupported, conditional and tool-error dispositions are distinguished. The proof-field experiment uses two renderers and two Lean versions. Full production source-to-backend applicability and renderer integration remain missing. [Toolchain verdicts](../../formal-verification/RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) · [Proof-field matrix](../../formal-verification/RT-32/RT-32-PROOF-FIELD-REPLAY.md) |
| §2.6 Dafny | The scoped technical comparison is complete. All five Dafny cases and faults were checked with both solvers, including audited deletions of individual proof hints. Exact LLMLang Toolchain reports identify unsupported production behavioral verification at the same subjects, with separate checked interpretations and finite native controls. Full source-level proof correspondence and matched live-agent guidance remain open. [Guidance and diagnostics](../../formal-verification/RT-07/RT-07-DAFNY-GUIDANCE-DIAGNOSTICS.md) · [Dafny reference](../../formal-verification/RT-07/RT-07-DAFNY-ACCEPTANCE-CORPUS.md) · [Actual P01 source](../../formal-verification/RT-07/RT-07-DAFNY-P01-NATIVE-OVERLAP.md) · [P02–P05](../../formal-verification/RT-07/RT-07-DAFNY-TRANSFER-BOUNDARIES.md) |
| §7.5 pricing and contract-only pilots | T01–T04 reference and defect preflights, 14 frozen role setup packages, and the A–F scoring rehearsal run. Independent live participants, sealed evaluation material, resources and blinded results are absent. The 690 public design cells count as planned possibilities; they do not count as executable sealed trials. [Pricing preflight](../../language-design/RT-01/RT-01-PRICING-PILOT-PREFLIGHT.md) · [Contract-only and A–F](../../language-design/RT-01/RT-01-CONTRACT-STUDY-HARNESS.md) · [Variant protocol](../../../agent-test-tasks/VARIANTS.md) |
| §7.5 formal pilots | T33 checks native transitions, cleanup observations and 72 threaded-waker histories per optimization. T42 relates the exact stored copy bodies to an independently checked ordered memory trace under a narrow interpretation. T51 checks a full finite model against native/SQLite observations and extends it with 4,608 overlapping database histories. The movable-scope check finds a counterexample to mapping raw cancellation directly to T33 cleanup. General source-to-proof correspondence, arbitrary native scheduler linearization and wider target applicability remain open. [T33 movable cleanup](../../language-design/RT-01/RT-01-T33-MOVABLE-CLEANUP.md) · [T33 threaded wakes](../../language-design/RT-01/RT-01-T33-THREADED-WAKE.md) · [T42 operational copy](../../language-design/RT-01/RT-01-T42-OPERATIONAL-COPY.md) · [T51 writer overlap](../../language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) |
| §7.8–7.9 context, syntax and assistance | Same-revision context recovery, controlled failure attribution, independent build checks and fixed-output tool comparisons are present. Live success, token use, review effort and causal tool/syntax differences are unmeasured. [Context replay](../../toolchain-and-collaboration/RT-14/RT-14-PINNED-CONTEXT-REPLAY.md) · [MCP attribution](../../language-design/RT-31/RT-31-ATTRIBUTION-CAPTURE-LIMITS.md) |
| §4.1 live generation | Real SGLang frontend and DSPy selection tests use scripted outputs. vLLM/SGLang cold/warm request accounting is reproducible on a loopback self-test. No matched live runtime and pinned checkpoint pair ran on the current host. [SGLang](../../language-design/RT-01/RT-01-SGLANG-FRONTEND-REPLAY.md) · [DSPy](../../language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md) · [Engine protocol](../../language-design/RT-01/RT-01-ENGINE-PREFIX-TRACE.md) · [Cache structures](../../language-design/RT-01/RT-01-ENGINE-CACHE-STRUCTURES.md) |

The result is a complete index of the pinned checklist and its recorded evidence, including the distinct engineering checklist in §8.1. A checked plan row records its scoped evidence, not whole-language correctness. Record architecture suggestions in the research register and leave decision status in §9.1. The [§8.3 dependency table](../../../PLAN.md#83-external-evidence-and-approval-dependencies) permits bounded reports with missing external premises visible. It does not convert missing commercial model access, native target execution, authorizations or independent review into a successful observation.

## Continuation evidence and external prerequisites

The checklist contains 65 checked rows and 14 open rows at both the original continuation pin `e34d93958c22dfa72187c9ec8c3233f743794c6c` and the later checkpoint `b2cb970399eda57fe1e1068fb2eb1df60107374b`. The counts apply to the same 79 entry scopes. The later inventory verifies 4,813 browsable research artifacts. The current working plan has 67 checked rows and 12 open rows after completing the supported technical §2.6 comparison and the bounded formal-pilot qualification in §7.5. Matched live agent trials remain unmeasured and the production parity plan remains open. [Checkpoint receipt](../RT-00/BRANCH-INVENTORY-01/continuation-b2cb9703.json)

The [continuation receipt](PLAN-CONTINUATION-01/evidence.json) verifies that the plan at `6e5c95cd83b8eba15e2f17280db3244a39c764f3` references 142 existing local paths across its 79 rows. It preserves each referenced tree or blob identity, plus the original link text in its checkbox row. Of the 12 open rows, two require corpus-wide content review, one requires wider production verifier correspondence, and nine need live or sealed study evidence. Exact references support navigation and replay. Each source's evidentiary scope must be checked separately, and this scan does not test fragment rendering or fetch external links. The intermediate [branch snapshot](../RT-00/BRANCH-INVENTORY-01/continuation-4e658923.json) verifies 4,904 artifacts and a distinct repeated-query role for two scalar bodies.

| Scope | Additional continuation evidence |
| --- | --- |
| §0.1–0.2 | The exact baseline audit checks 133 distinct commit strings. The source resolution audit checks 1,336 declarations in 747 receipts and separates verified historical paths from matched content. The authority audit contrasts relevant historical and live references with exact acceptance history and reruns the recovered RT-19 prototypes. [Baseline pins](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md) · [Receipt resolution](../RT-00/RT-00-RECEIPT-SOURCE-RESOLUTION.md) · [ADR references](../RT-00/RT-00-ADR-STATUS-REFERENCES.md) |
| §1.3.2 | Current scalar verification output is captured and tested through Boogie and direct Z3. The F64 bridge adds native unsigned-word observations and the arithmetic study separates finite refutation from unrestricted proof exhaustion. [Scalar](../../formal-verification/RT-33/RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) · [F64 bridge](../../formal-verification/RT-33/RT-33-F64-NATIVE-BRIDGE.md) · [Arithmetic](../../compiler-and-translation/RT-13/RT-13-LLMLANG-F64-ROUNDING.md) · [Actual scalar verdict reuse](../../formal-verification/RT-33/RT-33-SCALAR-SPELLING-PROOF-REUSE.md) · [Full-range scalar checks](../../formal-verification/RT-33/RT-33-SCALAR-WIDE-CORRESPONDENCE.md) |
| §1.3.2, I64 binding and calls | Exact production captures cover public and provided outcomes, checked overflow and required declarations at calls. Rebinding requires fresh checks under changed proof inputs, while restoration reuses applicable successful procedures. Source replay distinguishes genuine call or body violations from an `UNKNOWN` modular witness. [Public refinement](../../formal-verification/RT-33/RT-33-I64-PUBLIC-REFINEMENT.md) · [Binding reuse](../../formal-verification/RT-33/RT-33-I64-BINDING-REUSE.md) · [Overflow](../../formal-verification/RT-33/RT-33-I64-ERROR-REFINEMENT.md) · [Pinned calls](../../formal-verification/RT-33/RT-33-I64-CALL-ERROR.md) |
| §2.6 | All five native task mechanisms and exact fault expressions have independently checked finite tests, alongside the 26 Dafny verifier outcomes. The exact P01–P05 bindings cover a snapshot copy, signed search, concrete sorting passes and scoped physical arena models. The comparison checks 11 subject identities against 39 original Dafny clause lines. Production-wide proof transfer and the participant comparison remain open. [P01 snapshot](../../formal-verification/RT-07/RT-07-DAFNY-P01-SNAPSHOT-PROOF.md) · [P02 signed search](../../formal-verification/RT-07/RT-07-DAFNY-P02-SIGNED-LOOP.md) · [P03 ordered passes](../../formal-verification/RT-07/RT-07-DAFNY-P03-ORDERED-PASSES.md) · [P04 flat stores](../../formal-verification/RT-07/RT-07-DAFNY-P04-ARENA-PROOF.md) · [P05 recursion](../../formal-verification/RT-07/RT-07-DAFNY-P05-ARENA-PROOF.md) · [Dafny transfer](../../formal-verification/RT-07/RT-07-DAFNY-NATIVE-TRANSFER.md) |
| §7.5 | All 69 released task briefs pass public shape checks. T05–T06 compares two native consumers and three replacement candidates. T33 now tests cleanup acknowledgment and sticky flags separately on the shipped local executor. [Public assignment roster](../../language-design/RT-01/RT-01-PUBLIC-ASSIGNMENT-PREFLIGHT.md) · [Pricing replacement](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md) · [T33 projection](../../language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) |
| §7.8–7.9 | Two exact tokenizer vocabularies measure 73 public packets and 16 pinned context views under three reversible renderings. Input counts, context sufficiency and live model outcomes have distinct evidence. The latest production comparison identifies the scalar source-form contribution to exact implementation identity. [Production profiles](../../language-design/RT-31/RT-31-PRODUCTION-SCALAR-PROFILES.md) [Tokenization](../../language-design/RT-31/RT-31-CONTEXT-TOKENIZATION.md) |

The [T18 checkpoint](PLAN-CONTINUATION-01/continuation-fffd7d7c.json) checks all 79 rows and 164 exact local targets at `fffd7d7cdde8715a892b42114c94769dc16e70f0`. It keeps the same 67 checked and 12 open scopes. The added public order and settlement studies from [T07](../../language-design/RT-01/RT-01-T07-NATIVE-STOCK-LEDGER.md) through [T18](../../language-design/RT-01/RT-01-T18-CURRENCY-SETTLEMENT.md) expand public qualification. The [T14–T17 audit](../RT-00/RT-00-PUBLIC-POLICY-CLAIM-AUDIT.md) independently reconciles four bounded claims, and [T16](../../language-design/RT-01/RT-01-T16-PARTIAL-REFUND.md) adds exact native and production correspondence for the scalar refund decision. The published scripts, fixtures and reports remain development evidence for the live and sealed studies.

The [T43 checkpoint](PLAN-CONTINUATION-01/continuation-5c2e84b2.json) reconciles all 79 rows with 187 exact local targets at `5c2e84b2a8c1ac81a21c18a2d2b6df30998f2e26`. The 67 checked and 12 open dispositions are unchanged. The [order and trace audit](../RT-00/RT-00-ORDER-AND-TRACE-CLAIM-AUDIT.md) separately rechecks selected T40, T41 and T43 material claims against 24 pinned blobs.

The [current readiness probe](EXTERNAL-EXECUTION-READINESS-01/run.py) makes unauthenticated HEAD requests to public model metadata endpoints and checks only declared local capabilities. The [host receipt](EXTERNAL-EXECUTION-READINESS-01/evidence.json) records proxy tunnel refusal at the Hugging Face and official Ollama endpoints, while an npm control succeeds. No CUDA, ROCm or render devices are visible. A Landlock version query returns ENOSYS, which describes the visible syscall interface. A nested bubblewrap launch cannot set up its UID map on this host. The [descriptor-based worker experiment](../../security/RT-16/RT-16-WORKER-ISOLATION-2026-11-25.md) remains a bounded native isolation control for a different launch interface. These checks leave the approved model path and isolated evaluator required for scored trials unresolved.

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

The [T69 checkpoint](PLAN-CONTINUATION-01/continuation-d1561eea.json) verifies 200 local targets across all 79 rows at `d1561eea0ea9af6dca9a6495ffbf5a521141b74a`. The 67 checked and 12 open dispositions are unchanged. The [inventory](../RT-00/RT-00-BRANCH-INVENTORY-AND-CONCEPT-REVIEW.md#t69-checkpoint) reconstructs 5,364 exact artifacts, the [anchor replay](../RT-00/RT-00-LATEST-LINK-ANCHOR-REPLAY.md#t69-checkpoint) finds zero first-party errors, and the [eleven-study claim audit](../RT-00/RT-00-FORMAL-PUBLIC-CLAIMS.md) reconciles selected formal claims against 111 Git blobs. The [organizer calibration](../../language-design/RT-01/RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md) independently evaluates all seven public task pairs. Nine matched live or sealed evidence rows remain open. To replay the plan checkpoint, use the command below with the T69 pin and receipt. Hash seeds 37 and 91 reproduce it byte for byte.

## Verification

The [reconciliation script](PLAN-RECONCILIATION-01/check.py) checks all checklist links for local target existence, the explicitly reviewed open sources, recommendation coverage of the 29 exact LL items, and the accepted states of nine cited ADRs. It now reads the named evidence sources from the synthesis publication tree, `1b131a3fe48c22c14acbe30be4007a3c86adeae5`. Later additions to linked reports therefore leave the original evidence receipt reproducible. It also verifies that the current copies of these ADRs and the RFC match their corresponding pinned inputs. ADR-014 deferrals for remaining representation, graph merge, recovery and performance work remain scoped in the recommendation. The machine receipt records bibliography and exact relevant inputs from the pinned tree. The two Python hash-seed executions matched under Git 2.56.1 and CPython 3.12.14. Mermaid source was inspected against the reporting paths. Hosted rendering and review of every linked document's entire contents remain open.

```sh
fixture=research/research-management/planning-and-synthesis/PLAN-RECONCILIATION-01
PYTHONHASHSEED=37 python3 -B "$fixture/check.py" > plan-reconciliation.json
cmp "$fixture/evidence.json" plan-reconciliation.json
```

The [continuation checker](PLAN-CONTINUATION-01/check.py) uses that exact checklist parser on the newer immutable branch pin and resolves the references through its Git tree. Runs with hash seeds 37 and 91 agree on the receipt. Use the same Git and Python versions as above.

```sh
fixture=research/research-management/planning-and-synthesis/PLAN-CONTINUATION-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```

The same checker accepts a pinned commit for the new checkpoint. It verifies that the roster and open scopes agree before recording exact targets. Hash seeds 37 and 91 reproduce the new receipt, and the default invocation continues to reproduce the prior receipt.

```sh
fixture=research/research-management/planning-and-synthesis/PLAN-CONTINUATION-01
out=$(mktemp)
pin=fffd7d7cdde8715a892b42114c94769dc16e70f0
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" --pin "$pin" > "$out"
cmp "$fixture/continuation-fffd7d7c.json" "$out"
```
