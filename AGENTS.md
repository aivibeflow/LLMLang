# Agent instructions

These repository-wide instructions apply to agents working on LLMLang. Follow existing repository contribution requirements and applicable scoped instructions. The research documentation and evidence rules do not adopt any candidate language semantics or research conclusion.

## Multi-agent development

The [multi-agent development protocol](MULTI-AGENT-DEVELOPMENT.md) is mandatory for every agent, account, task dispatcher and integrator. Before starting, resuming, handing off or merging work, obtain and validate a current scoped coordinator grant in the canonical GitHub project journal. Agent PRs target `dev`; only a fully checked promotion may enter `main`, subject to the protocol’s explicit exceptions. An issue assignment, label or draft PR is not a reservation. Follow the protocol's evidence-identity and research-chronology distinction; preserve existing provenance checks until the journal-based migration is accepted.

## Universal mechanisms, not case-specific implementations

Implement general semantic mechanisms rather than solutions tailored to the current examples, package catalog or regression suite. This rule applies to the entire Toolchain: parsing and typed AST/IR, compilation and lowering, ABI/layout, verification and obligation generation, ownership, effects, runtime, persistence and admission.

- Implement each supported semantic operation or rule once, parameterized by actual typed input, declared constraints, resolved identities and the applicable target/profile. The same implementation MUST work for every valid instance of the supported rule, including previously unseen functions and packages.
- Do not add production dispatch, special acceptance, proof shortcuts, refusal exceptions, source or emitted-code templates, or hand-written per-function verification logic keyed to a particular function, body, hash, package, example, syscall or test in place of the general mechanism. Exact identities may bind dependencies or evidence; they must not substitute for implementing general semantics.
- ABI and lowering MUST derive argument placement, representation, layout, address/borrow validity and applicable effects from typed IR, target ABI rules and declarative operation contracts. A new syscall or equivalent primitive using existing semantics must require only its declaration and explicit contract/assumptions, not a new checker or an expected Rust/C/LLVM function template. Target-specific semantic rules and primitive implementations are legitimate; arbitrary per-caller exceptions are not.
- Individual examples, fixed inputs, expected emission and negative controls belong in tests or explicitly isolated research, never as the production mechanism or evidence of general coverage. Exercise the same generic path on structurally different and previously unseen inputs, plus invalid variants. A successful case does not demonstrate completeness.
- If an encountered case cannot be expressed by existing general mechanisms, identify the missing semantic rule and implement that rule for its complete admitted scope. If that cannot be completed safely, keep the unsupported scope explicitly refused and open. Do not add a temporary production special case to make a test or migration pass.
- When replacing existing specialized production paths, preserve existing correctness gates until the general mechanism supplies equivalent or stronger evidence. Keep historical test/research evidence with its original scope; do not claim that removed or legacy special cases establish general verification. Reviewers MUST reject new case-specific production mechanisms and require an explanation of the general rule and its coverage before claiming completion.

## Do not duplicate formal proofs with tests

Do not write or maintain tests whose only purpose is to recheck a property already established by an applicable formal proof. A universally quantified proof over the admitted input domain is stronger than sampling inputs in a unit, property-based, exhaustive bounded or integration test. Reuse the applicable proof evidence rather than repeatedly testing the proven property.

- Identify the exact property, subject, input domain, assumptions, target/profile and evidence policy. A proof discharges only what it actually establishes. A weaker, partial, conditional, bounded, stale or unverified result is not a reason to drop tests for the uncovered scope.
- Tests remain necessary for unproved properties and boundaries: correctness of the compiler and verifier themselves (including obligation completeness, lowering and negative admission controls), source-to-executable correspondence until proved, external systems and trusted assumptions, integration behavior and non-functional requirements not covered by formal verification. Tests must have an explicit purpose distinct from rechecking a proven property.
- For a function whose behavior is already formally verified, prefer verifying its contract and reusing its valid evidence. Do not add a separate suite of input/output examples merely to repeat that contract. For example, a proof of sorting and permutation for every admissible array obviates sampling the same properties on many arrays; a compiler conformance test or independent external ABI test checks a different claim.
- When reviewing existing tests, remove redundant coverage only after establishing matching proof scope and valid evidence for the actual implementation. Preserve all necessary correctness gates and independent positive/negative controls. Do not replace missing proof with testing or remove an existing required check simply because a related property was proved.

## Research review before changes

Before making any project change, including adding or modifying functionality, read the relevant materials in `research/`. Start with the [research index](research/README.md) and follow the relevant studies, prototypes, and evidence. Use what applies to the proposed change and distinguish accepted decisions from research proposals and experimental results.

## Research execution priorities

Apply the [practical research execution plan](research/research-management/registry/PRACTICAL-EXECUTION.md) before proposing, scheduling, or continuing any research, including previously published protocols. A study MUST identify a concrete reusable implementation, integrated acceptance test, independently checked theorem tied to actual semantics, or a decision that materially affects a planned product deliverable. State the unresolved question, prior evidence, consuming code or decision, required artifacts, independent controls and bounded cost before measurement. Prefer real compiler, verifier, package, runtime, kernel and toolchain routes over stand-alone simulations. A minimal model or fixture is justified only as a necessary and reusable step tied to that route, a checked abstraction, or a discriminating regression. Do not repeatedly expand toy models, disconnected microbenchmarks, synthetic trials or proxy observations to consume quota or close checklist rows. If a prerequisite is unavailable, implement it when authorized and feasible, or record the blocker and defer; keep all original criteria and evidence intact. No research status, available quota or prior protocol authorizes a new run after the owner has stopped work. These execution priorities do not change language decisions or grant permission to release artifacts.

## Research handoff and completion

Before running a study, read [the completion rules](PLAN.md#autonomous-research)
and the [registry guide](research/research-management/registry/README.md).
Use the [report template](research/templates/REPORT-TEMPLATE.md). Work from
a named commit and check the current plan, research register, applicable ADRs
and other agents' recent changes. Use an isolated task branch/worktree under
the current coordinator grant. A shared branch is allowed only under an
explicit, recorded transitional exception; stage only your files and fetch
again before publishing. Integrate concurrent changes and rerun affected checks. Never force-push or discard someone
else's work. Keep updates local to your study.

Do not create plan snapshots, replay old checklists or audit the history of
checkbox counts. Work on the scientific question. Review the live registry
for lost criteria and keep experimental inputs reproducible independently
of the evolving plan, registry, indexes and branch history.

1. Give each study a stable ID, a question, scope, independently checkable
   completion criteria and a falsifying outcome **before** measuring it.
   Preserve these when moving or splitting a task. Keep the original ID and
   explicitly track any remaining obligation. Reuse a parent study for a
   follow-up only when its criteria cover the new question.
   Publish the protocol, fixtures, budgets, controls and decision rule in a
   separate, reachable commit before collecting observations. Record its full
   SHA and input paths. Verify it on the shared branch. Preserve the commit
   when integrating parallel work. A local-only SHA or a protocol first
   published with results cannot establish prior registration. Disclose any
   protocol change and repeat the affected cases after publishing it.
2. For each criterion record the result, exact supporting report or section,
   input versions, independent check and remaining limitations. Separate
   observations, negative findings, unavailable evidence and decisions.
   A passing parser, mock, emulator, finite proof or historical replay only
   covers the tested scope. Keep missing integration, live evaluation or
   broader coverage visible as open work with a concrete next test.
   Freeze a selection on development data before any held-out evaluation.
   Keep held-out answers outside the producer context. Prove one accepted
   control fits each actual prompt, grammar, token and time budget. Account
   for malformed responses, refusals, missing attempts and retries. Compare
   matched cases with paired uncertainty at the independent task level.
   State denominators, total cost including failures and unavailable units.
   Attribute human observations only to documented human participation.
3. Recompute numerical claims from raw evidence, including denominators,
   direction, units and extrema. Check prose, tables and figures against the
   same data. Pin all inputs of historical replays. Check current applicability
   separately after changes to the architecture, source or assumptions.
   Recompute verdicts from raw attempts using a separate oracle. Bind the
   actual request, response, revision, inputs and tool result. Check the
   exact roster and order where relevant. Test omission, duplicate, stale
   and wrong-subject evidence as well as a changed verdict with identical
   inputs. Comparing two copies of a producer summary cannot establish
   correctness. Exercise the documented command in a clean checkout.
4. Publish the report in its research direction. Link it from the study,
   the research index and [RESEARCH.md](RESEARCH.md). Keep the machine-readable
   study record, checklist and report synchronized. Preserve evidence for
   partial results. Leave the checkbox open while any required check remains.
   A negative answer can complete a question if the planned test was performed.
   Reopen unsupported criteria, retaining prior reports and specifying the
   smallest discriminating rerun. Record the independent check, evidence
   and remaining limits in the report when changing a criterion to met.
   For each newly met criterion put one
   [research-verdict block](research/research-management/registry/README.md#closing-a-criterion)
   in a cited report. Preserve the original test. Cite a fresh observation
   and a distinct independent check. Keep selection and held-out work separate.
5. Run `python3 -B tools/check_research_registry.py --write-index` after
   updating the JSON. Keep manual text outside the generated block. Stage
   new reports and use the exact current PR target base SHA as `BASE_SHA`
   (dev for a task PR, main for promotion or a legacy main PR). Run
   `python3 -B tools/check_research_registry.py --base "$BASE_SHA"` and
   `python3 -B tools/check_research_transitions.py --base "$BASE_SHA"`;
   add `--previous <full previous PR head SHA>` when checking a synchronized
   PR with a previous head. Fetch the actual SHA and keep full history. Never
   substitute origin/main when the PR targets dev. After integrating
   parallel changes, regenerate from both sets of records. Run the study's
   own reproduction and applicable repository checks. Describe blocked checks and what remains.
   Review the evidence behind each verdict separately from document structure.
   Count checklist rows only as tracking data. Report work added, reopened
   and completed separately, including the scope and revision of any totals.

Keep experimental body templates in JSON records with a `canonicalBody`
field. Preserve the exact text and line endings used for the experiment.
Never commit standalone `.llmlang` files. Store package sources in SPG records
as specified by [the source storage rule](CONTRIBUTING.md#package-source-storage).

## Project language

Write project files in English. Follow the [project language rule](CONTRIBUTING.md#project-language).

## Package format changes

Support package migration only between explicitly released versions
([ADR-079](draft/adr/079-release-only-package-migration.md)). Build active
packages with the current toolchain. Do not maintain builds or migrations
for older unreleased revisions.

For small, unambiguous format changes, update the affected packages,
dependencies, fixtures and examples yourself in the same change. Use
current tools, regenerate derived identities and exact pins, recheck
contracts and proofs, then build and test. Preserve immutable originals.
Do not introduce a legacy reader or converter just for a development
revision. If the mapping could change semantics, report the specific
ambiguity before publishing.

## ADR and RFC maintenance

When adding or changing an ADR under `draft/adr/`, follow the [contribution rule for updating the RFC in the same change](CONTRIBUTING.md#keep-the-rfc-in-sync-with-adrs). Make each ADR and the RFC self-contained within its scope. Include the complete design information in the document, including columns, types, keys, and constraints for any schema it defines. Keep ADR links in the RFC's Sources section.

## Verification architecture independence

Apply [ADR-082](draft/adr/082-native-verification-ir-and-vcg.md) to every verification change. LLMLang MUST own its formal semantics, derived typed Verification IR and VCG; external verifiers and solver-specific formats MUST NOT become canonical or mandatory. New core work MUST NOT introduce .NET, JVM, Boogie, Why3 or other mandatory external VCG dependencies. Keep the current legacy verification and CI gates until documented migration acceptance; never bypass evidence to remove a dependency. Optional tools MUST be isolated and explicit.

Preserve the correspondence between source, VIR, generated obligations and exact solver query. Distinguish solver verdicts from independently checked evidence, explicit conditional premises and bounded observations. Record TCB and exact dependency/assumption identities; fail closed on missing, unsupported, stale or inconclusive required evidence. Design toward machine-checked VCG soundness, including correspondence to the implementation, and require independent semantic oracles and negative cases for changes to obligation generation or admission.

## Native solver and independently checked evidence

Apply [ADR-083](draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) to solver, checker and theory code. Keep search and checking separate. Bind proof/model evidence to exact canonical query, polarity, scope, assumptions and versions. Reject invalid or unsupported rules and unresolved evidence under strict policy; never accept a theorem solely because the new solver proves its own correctness. Include independent semantic oracles, malformed certificates, scope/cache mutations, resource-limit checks, and source-to-artifact correspondence when claiming executable guarantees. Use external solvers as optional alternatives and comparison routes; no existing verification gate may be bypassed to promote the native solver.

## Kernel verification evidence

For RT-38 work, follow the [X64 research roadmap](research/runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) and distinguish the proposed [ADR-084](draft/adr/084-sel4-x64-end-to-end-verification.md) from accepted decisions. Do not treat the host architecture, supported platform, bounded model, upstream proof or source contract as proof of an LLMLang kernel binary. Pin upstream revision/theorems, resolved SPG, target profile, exact linked and loaded artifact, policy, machine model and TCB. Keep source, translation, security, SMP, virtualization, DMA, boot and physical observations separate; compose only matching scopes. Require independent positive and negative controls, reject missing or stale required evidence, and retain open gates until checked. No mandatory Isabelle/JVM/.NET dependency or relaxed verification gate is introduced.

## Function descriptions and contract provenance

When the repository profile and authoring API support the fields described
in [the function-description design](draft/adr/078-function-descriptions-and-caller-derivations.md):

- Attach a concise description to each function you author for a new purpose,
  including private helpers. Reuse matching description text; link different
  purposes separately rather than duplicating a function for the description.
- Set `function_description_hash` on new interfaces and exports to describe
  the role exposed at that boundary. Reuse the same description when it is
  accurate; use a different one when the audience or purpose differs.
- Populate `caller_derivations` on a helper contract when a requirement
  comes from a caller. Explain what you take from the caller, pin the exact
  caller and its contract, and link specific rules when known. Do not invent
  a derivation for an independently designed contract.
- Keep approved verbatim user requests in `user_request_texts`, separate
  from agent-authored prose. Do not use prose as proof. Do not publish private
  source text or provenance, or send unsupported fields to legacy Toolchains.

## Research deliverables: explanations and visual evidence

Research deliverables MUST be self-contained in the repository. Do not leave material explanations, diagrams, comparisons, or experimental charts exclusively in a chat response, PR description, or issue comment.

For every new or materially revised research document:

1. Explain the problem, objective, assumptions, scope, proposed mechanism, alternatives and trade-offs, findings, limitations, and unresolved questions, as applicable. Explain why the result matters to LLMLang. Define non-obvious terminology and notation.
2. Include diagrams wherever they materially clarify architecture, dependencies, data/control flow, algorithms, state transitions, interactions, semantics, or proof structure. Diagrams are part of the research deliverable, not optional chat decoration. If a document is genuinely text-only or a diagram would add no information, briefly explain that choice.
3. Prefer GitHub-renderable Mermaid diagrams embedded in Markdown. Use:
   - Mermaid flowcharts for architecture, pipelines, dependency graphs, algorithms, verification workflows and decision paths.
   - Mermaid state diagrams for state machines and lifecycle transitions.
   - Mermaid sequence diagrams for component interactions, message exchanges, concurrency and protocols.
   - Mermaid class or entity-relationship diagrams where useful for structural models.
   - SVG for mathematical, semantic or other complex illustrations that Mermaid cannot represent clearly. Keep editable source or a reproducible generation script in the repository.
   - Markdown text, tables and LaTeX-compatible mathematics for precise explanations, formulas, comparisons and definitions.
4. For measured experimental results, preserve the underlying machine-readable data (prefer JSON or CSV) and a reproducible chart-generation script (prefer Python), with exact source revisions, tool versions, commands, parameters/seeds and output paths. Include or link the resulting chart when it improves interpretation. Show units, denominators, sample sizes, bounds and uncertainty when applicable. Distinguish measured results from illustrative or proposed values. Never fabricate measurements or present an illustrative diagram as empirical evidence.
5. Place each diagram near the relevant explanation. Provide a caption or surrounding prose explaining its purpose, labels, assumptions and key takeaway. Ensure the substantive meaning remains understandable without rendering the diagram. Use consistent terminology, stable identifiers, readable labels and accessible distinctions that do not depend on color alone.
6. Keep diagrams and explanations synchronized with code, schemas, contracts, proof obligations, experiment configuration and reported results. Link source artifacts and reproducible evidence using stable relative paths or pinned revisions where appropriate. Verify paths, syntax, rendering where feasible, and agreement with the implemented or proposed behavior before submitting a PR. Record any validation not performed.
7. Distinguish candidate architecture, hypothesis, bounded experimental observation, checked proof, independent review and accepted decision. Label illustrative diagrams and proposed models accordingly. Successful tests or attractive visualizations do not establish universal correctness, semantic completeness, or normative status.
8. When revisiting earlier research, backfill missing material explanations and diagrams relevant to the revision. Preserve historical evidence and its provenance; do not silently rewrite prior results. Do not make unrelated bulk changes solely to satisfy presentation requirements.

If an agent presents a substantive research diagram or explanation in a chat or PR summary, it MUST ensure that the corresponding durable research material includes an equivalent representation or a link to it. A summary may be shorter than the repository version. Do not claim that a visualization is committed when it exists only in a conversation.

See [research index](research/README.md), [research quality review protocol](research/research-management/QUALITY-REVIEW-PROTOCOL.md), [research report template](research/templates/REPORT-TEMPLATE.md), and [contributing guide](CONTRIBUTING.md) for existing context. These documentation instructions do not themselves adopt any separate proposed quality protocol or change a research decision's status.

## Research directory organization

Organize research by broad subject direction under `research/<direction>/`. Keep RT identifiers and study names as subdirectories or filenames, not top-level research directions. Place dedicated reports, corpora, prototypes, benchmarks and reproducible evidence in their primary thematic directory; use cross-links for multi-direction work, preserve shared infrastructure and historical pinned paths, and update live links and CI paths after moves. See the [research index](research/README.md) for the direction map.
