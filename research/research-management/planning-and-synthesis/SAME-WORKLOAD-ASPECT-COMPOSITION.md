# Scope of combined aspect evidence on one parsed workload

- **Registry study:** `synthesis-aspect-coverage` · c2
- **Experiment:** `SAME-WORKLOAD-ASPECT-COMPOSITION-01`
- **Status:** Completed for four restricted profile instances. The whole-candidate criterion remains open.
- **Outcome:** Equal fixed-order typed observations coexist with different effect requirements and non-transferable profile-scoped publication evidence.
- **Baseline:** `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence type:** Bounded executable parser/interpreter replay, independent finite scope and trace comparisons, and an existing local experimental Git/SQLite gate
- **Updated:** 2026-12-20
- **Decision status:** No implementation or whole-language candidate selected.

## Problem and hypotheses

[PLAN §6.5](../../../PLAN.md#65-synthesis-status) asks which semantics,
types, ownership, effects and security evidence applies to each
integrated candidate on one workload. The [parsed publication comparison](PARSED-PROFILE-PUBLICATION-COMPARISON.md)
runs the exact bounded resource workload through four profiles.
The [two-order actor study](TWO-ORDER-ACTOR-PUBLICATION.md) shows
why one ordered view or the wrong actor roster cannot authorize a
different claim. This experiment holds the exact input, typed source
and provider fixed and compares authentic local packets from **different
profiles**, including cases with equal complete schedule observations.
It also measures differences in effect availability on the unchanged
workload. The [preregistration](SAME-WORKLOAD-ASPECT-COMPOSITION-01/protocol.json)
specifies falsifiers before calling either component.

A missing handler clause may be unused on one input and essential on
another. If an earlier operation has already occurred when a later
clause is refused, that refusal cannot establish rollback. A matching
artifact under one profile cannot establish that the existing local
gate would select it under another profile or after local authority
retires.

## Prior art and alternatives

The [common parsed source](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md)
executes two requests and one cancellation with ordered effects,
nonnegative balance and an explicit disposition for both leases.
The [normalized candidate vectors](../RESEARCH-OPTION-MATRIX-01.md)
explain the four profile meanings. The
[typed caller audit](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md)
qualifies its separately archived graph mutations. The
[owned-effect rollback study](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md)
uses a different byte-and-release-failure fixture and keeps C1 and
C3 outside that comparison. Neither separate workload supplies a
production correspondence or rollback result here. The
[exact-local-publication audit](PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md)
provides the implemented gate used unchanged in this experiment.

## Scope and aspect matrix

The exact RT-03 source, admitted domains, fixed order `axb`, six
declared actor orders, profile routes and supplied provider are
unchanged. All four use the same experimental type checker.
The semantic cohort is all 768 archived cases. The catalog cohort
uses the prior balanced selector, one case per combination of starting
balance, cancellation target, grant set and cleanup depth pair. The
48 selected cases cover all 16 job pairs. Local catalog authority
refers solely to the fixture's policy generation and expected current
selection. The source's grant values are part of its synthetic input.

| Candidate and scope | Semantics | Types | Ownership | Effects | Security and authority |
| --- | --- | --- | --- | --- | --- |
| C1 immutable, fixed `axb` | Exact scalar and full result on the fixed delivery | Shared parsed argument and return types, selected typed journal | Retained and released dispositions encoded in the immutable result | Ordered descriptions, using the same public projection as the other routes | Source grant guard checked and exact C1 local packet accepted. No external effects or authority derived from the descriptions. |
| C2 owner, fixed `axb` | Same fixed result under the mutable reference owner | Same parsed type rules and selected branches | Mutable outstanding-role set and exact returned dispositions | Owner produces the ordered events. No C4 clause roster is consulted. | Same source grant guard and exact C2 local selection. This does not establish native aliasing or authority. |
| C3 actor, six supplied orders | Complete views for the six explicitly supplied orders, including the common `axb` view | Same parsed source. Each admitted mailbox list yields its checked type journal. | One modeled mailbox owner and exact per-order lease settlement | Ordered events scoped to each delivered list | Same source grant guard and C3-specific local receipt. No scheduler fairness, authentic inter-actor authorization or roster enforcement follows. |
| C4 synchronous handler, fixed `axb` | Complete observation agrees when all reached clauses are available | Same parsed source. The additional run-time clause guard has a separate outcome. | Same returned lease disposition on success. At a refusal, earlier logical owner transitions may already have occurred. | Each used clause must be available before dispatch, with pre-refusal effects retained in the diagnostic observation | Same source grant guard and C4-specific local receipt. Clause availability does not establish external authorization or rollback. |

These are mutually scoped results from one shared parser and model.
The complete type system, general ownership obligations and security
model of any full candidate remain separate. No profile inherits native
safety or independent proof evidence by matching the fixed-order return.

```mermaid
flowchart LR
    P["Exact typed source and 768 cases"] --> R["Evaluate C1/C2/C4 fixed order and C3 six orders"]
    R --> O["Compare full typed views and lease dispositions"]
    R --> M["Omit one offered primitive clause at a time"]
    M --> D["Check refusal and prior dispatch prefix"]
    O --> G["Archive authentic packets for 48 shared cases"]
    G --> X["Try same-profile and crossed-profile packets"]
    G --> A["Check prior packets under retired local generation"]
```

## Completion criteria and evidence

| Criterion and observable test | Result | Remaining work |
| --- | --- | --- |
| c2 · Relate semantics, types, ownership, effects and security to exact common inputs | 6,912 scoped baseline evaluations match the independent finite oracle and exact historic typed-view digests. The four fixed-order views agree in every case. The existing mistyped role source still refuses. | Four independent maintained front ends and native runtime correspondence remain open. |
| c2 · Distinguish actual effects and ownership from configuration and observation projection | The C4 guard refuses before every unavailable reached primitive. All traces and outstanding logical owners before refusal match an independent control-flow and effect-prefix oracle. Unused omissions leave exactly the baseline result. | Physical ownership and effects, asynchronous interruption and rollback stay open. |
| c2 · Withhold claims based on a different candidate scope or authorization | The unchanged gate refuses all 576 authentic crossed-profile packets and all 192 old-generation retries. The matching cases and every failed comparison retain exact SQLite history. | No remote signature, production publication, scheduler identity or cross-profile authority has been supplied. |

## Experiments and method

**Fixture:** Exact [parsed source](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/workload.py),
[archived typed cases](../../language-design/RT-03/PARSED-RESOURCE-PROFILES-01/evidence.json),
[controlled runner](SAME-WORKLOAD-ASPECT-COMPOSITION-01/check.py) and
[independent recomputation](SAME-WORKLOAD-ASPECT-COMPOSITION-01/compare.py).
The runner verifies Git-pinned source and related receipts, then
independently checks the re-evaluated full typed and ordered views.
The comparator derives the expected dispatch prefix from original
public inputs, branch conditions and the selected delivery. The
handler observer records actual primitives received by the owner,
owner state at refusal and preceding observable effects.
**Tool versions:** CPython 3.12.14, Git 2.56.1 and SQLite 3.53.1 on
Linux, with the existing local Git object store and SQLite WAL fixture.
**Expected output:** Byte-identical raw receipts for seeds 37 and 91
and an independently computed summary.

Each baseline result includes the final balance, ordered trace,
retained ownership, typed journal and returned settlement. For each
of the six omitted clause values, all four routes run again on the
same fixed delivery. The clause argument is specific to the handler
and is ignored by the other three route implementations. A rejected
handler evaluation is not offered to the local selection gate.
The gate instead receives authentic packets produced by the baseline
evaluation. For each common case it publishes four exact candidates,
tests all 16 ordered producer/consumer combinations, retires the
local generation and checks the four exact prior packets again.

## Results and evidence classification

The 768 cases give 4,608 C4 omission checks and 13,824 corresponding
unchanged fixed-order observations in C1, C2 and C3. A preceding
settlement or write below is an observed logical event on a
refused C4 route.

| Omitted primitive | Refused on use | Identical if unused | Refused cases with earlier write | Refused cases with earlier settlement |
| --- | ---: | ---: | ---: | ---: |
| `can_update` | 480 | 288 | 0 | 96 |
| `has_grant` | 768 | 0 | 0 | 0 |
| `is_cancelled` | 768 | 0 | 0 | 0 |
| `request_cancel` | 768 | 0 | 288 | 768 |
| `settle` | 768 | 0 | 288 | 0 |
| `update` | 372 | 396 | 0 | 84 |

The results distinguish 3,924 reached refusals and 684 unused
omissions. In particular, refusal for absent settlement occurs after a
write in 288 cases and still leaves the unsettled role outstanding in
the observed model. A claim of automatic rollback would need different
evidence.

The local gate retains 192 exact publications and refuses every
crossed-profile packet. Of the 576 refusals, 288 have exactly equal
complete schedule-to-view dictionaries across the two fixed-order
profiles in the comparison. All comparisons have an equal fixed-order
view, including pairs where one candidate independently promises six
orders. Another 192 matched repetitions are idempotent with current
authority. All 192 repeats under a retired generation return
`authority`. Reopening the catalog preserves the exact selected
objects and one history event per subject.

### Negative results and evidence withheld

The deliberately mistyped role operand is refused before interpretation.
A valid packet for a different profile fails the scope field even if
all of its typed observations agree under the same provider.
The handler omission test discriminates a never-used clause from
a reached operation refused after earlier effects. The four profiles
retain these boundaries under the supplied execution assumptions.
No separate production profile, aliasing theorem or security authority
is inferred from the local results.

## Limitations and decision boundary

A candidate instance here comprises one scoped interpreter execution
policy plus the existing exact local evidence and selection envelope.
The data does not implement or rank full language candidates. C1's
descriptions, C2's local owner, C3's supplied order list and C4's
synchronous guard remain distinct premises. An independently
revalidated new request may build its own scoped packet. The genuine
old packet alone cannot do so. Production claims would require a
maintained source-to-artifact path for the same exact workload,
verified run-time ownership and effect correspondences, and actually
enforced scheduling and authority policies.

## Draft impact and traceability

The [synthesis aspect criterion](../registry/synthesis.json) gains
matched scope controls for all four bounded profiles.
[The plan](../../../PLAN.md#65-synthesis-status) still requires wider
aspect composition under integrated candidate assumptions. The
existing candidate choices and verifier policy remain in effect.

## Reproduction and quality-gate review

Run from the repository root with pinned Git and Python. The
[raw evidence](SAME-WORKLOAD-ASPECT-COMPOSITION-01/raw.json.gz) is shared
because the two seed outputs agree byte for byte. The
[summary](SAME-WORKLOAD-ASPECT-COMPOSITION-01/summary.json) is
recomputed from both runs and the pinned original workload.

```sh
study=research/research-management/planning-and-synthesis/SAME-WORKLOAD-ASPECT-COMPOSITION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" --raw "$out/$seed.json" || exit 1
done
cmp "$out/37.json" "$out/91.json"
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
gzip -dc "$study/raw.json.gz" | cmp "$out/37.json" -
```

Q1–Q5 checks covered exact input provenance, separate profile and
effect premises, independent replay of counts and refusal prefixes,
scope negatives and the retained decision boundary. Hosted Mermaid
rendering and separate external review were not performed.

## Coverage wave evidence and dependency matrix

This appendix reconciles the five open [synthesis registry criteria](../registry/synthesis.json)
against the evidence that is actually joinable. It records technical checks
of existing artifacts. The controls proposed below are handoffs to the teams
running new experiments.

**Revisions.** The actual remote `main` was
`153976c60f209f761da543f3a8b7e3e3760287f9`. GitHub reported
[#1090](https://github.com/aivibeflow/LLMLang/pull/1090) merged and closed
with former head `b617cd30bd2c407cb17679585d8855d7b9f540eb`.
Both refs resolve to tree `d756178ff897c5b04349465f6a0322321e14613a`
and registry blob `2f2a74ce58437153c2bcaa662d9835ef5dc6c4f0`.
The former PR head provides historical ancestry following the squash merge.
GitHub reported successful [required PR CI](https://github.com/aivibeflow/LLMLang/actions/runs/50598562173)
and [required main CI](https://github.com/aivibeflow/LLMLang/actions/runs/50601197259).
The PR discussion and review queries returned no entries.

Join evidence on the canonical typed source and input, exact candidate
and provider, target and artifact when present, ordered delivery roster,
observation fields, verifier and premises, and current authority and
predecessor when claimed. A declared weaker observation can use an
independently checked projection with a fresh request for its scope.
Profile names, scalar results, matching artifact bytes and successful
fetches leave other join fields to be checked. For the shared resource
workload, a complete view includes balance, ordered events and payloads,
retained roles, type journal, and per-request dispositions.

```mermaid
flowchart LR
    W["Typed source and exact input"] --> V["Profile, provider, target and delivery"]
    V --> O["Independent complete observation"]
    O --> E["Exact artifact and evidence subject"]
    E --> A["Current authority and predecessor"]
    A --> P["Scoped publication or withheld claim"]
    O --> C["Comparable integrated endpoints"]
    C --> R["Verified registration, weights and independent judgments"]
```

### synthesis-aspect-coverage/c2

> For each candidate map the semantics, type, ownership, effect and security requirements to the same workload and assumptions. Identify gaps and withhold claims where evidence applies to a different profile.

All rows below use the same [RT-03 parsed resource fixture and corpus](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md),
the same restricted type checker, and the same logical provider. Labels
`a`, `x` and `b` denote request A, cancellation and request B. The semantic
cohort is 768 inputs. Publication evidence covers the 48 selected cases
of the cited protocol. A cohort from another report joins per case only
when its selection and exact scope match.

| Exact profile and route | Semantics and types on the common workload | Ownership and effects | Security premise and scope outcome | Exclusion and smallest additional control |
| --- | --- | --- | --- | --- |
| C1 immutable description, fixed `axb` | Complete fixed result matches the independent finite oracle. The type journal comes from the restricted shared checker. | Both leases have an explicit disposition. Effects are ordered descriptions in the returned view. | Synthetic grants and the exact C1 packet pass at the experimental local Git/SQLite gate. | Physical effect delivery remains unmeasured. Bind this exact fixed input to an instrumented provider and compare the complete journal, with one required event omitted as the negative control. |
| C2 imperative owner, fixed `axb` | Same complete fixed result and admitted type rules. | One modeled mutable owner records outstanding roles and settlements. The order of effects appears in the full view. | Same synthetic guard and separate C2 packet. | Alias and exactly-once release evidence from the descriptor and rollback workloads stays with those subjects. Drive one retained release failure on this source through an ordinary owned caller and verify live ownership plus a subsequent exact discharge. |
| C3 isolated actor, declared six orders | Complete views checked for six supplied orders. `axb` matches the fixed profiles. Typed observations remain indexed by order. | Logical mailbox owner settles leases per supplied order. | The local gate requires the six-order receipt. Authentication, enforcement and fairness remain open. | Exercise the same cancellation cut in a maintained scheduler. Require distinct allowed-order receipts, and reject a proposal outside a separately declared narrower roster before effect entry. |
| C3 isolated actor, guarded `{axb, xab}` | Both complete views differ on all 768 cases. The guard excludes the other four proposed deliveries, with 3,072 refusals before evaluator entry. | The retained witness shares a balance with a distinct disposition. Allowed traces preserve order and settlements. | Narrow and full scopes publish separately. Crossed, changed-view and retired-generation offers refuse. Reissue is checked against the narrow request. | A guard over supplied strings leaves actual delivery enforcement unverified. Use the equal-balance witness in the maintained scheduler and independently inspect cancellation acknowledgment, settlement and publication. [Two-order replay](TWO-ORDER-ACTOR-PUBLICATION.md) |
| C3 actor adapter, fixed `axb` | The four-way timing comparison fixes the actor profile to one order. This distinct timing endpoint covers that singleton view. | Same scoped logical lease commitments and ordered observations. | The measured route reaches its exact fixed-order local gate. | Exclude its duration from the two- and six-order cost claims. Compare compiled actors only on matching declared and enforced delivery rosters. [Fixed-order publication](END-TO-END-FIXED-ORDER-PUBLICATION.md) |
| C4 synchronous handler, fixed `axb` | Same complete fixed result under all reached clauses. An unavailable reached clause returns a distinct refusal. | On success the lease disposition agrees. An absent reached clause can leave preceding logical writes and unsettled owners. | Local grant and packet scope apply. Clause availability is a separate runtime precondition. | Automatic rollback is contradicted at this model boundary. Use a reached missing settlement after a real write, an unused omission, and the fully installed handler on the same ordinary source to distinguish refusal, rollback and retained authority. |

The shared [aspect replay](#reproduction-and-quality-gate-review) gives
6,912 baseline observations and 3,924 reached plus 684 unused C4 omissions.
All 576 crossed-profile packets refuse even though the fixed-order views
agree. All 192 retired-generation retries refuse. This supports the local
typed-and-observable edges DEP-004, DEP-007 and DEP-016 and the separation
of observed scope, current authority and admission in DEP-047, DEP-048
and DEP-054. Physical ownership, maintained lowering and approved
authority remain unjoined on this workload. The
[dependency map](../RESEARCH-DEPENDENCY-MAP.md) retains their wider scope.

### synthesis-vector-compatibility/c2

> Link each normalized vector to its supporting scope and dependency edges. Recheck material interactions on integrated profiles and document compatible, conflicting and unresolved combinations with their assumptions.

C1 pure-first, C2 explicit ownership, C3 isolated concurrency and C4
handled effects refer to the [normalized candidate vectors](../RESEARCH-OPTION-MATRIX-01.md#4-integrated-candidate-vectors).
Each edge below has a named compatible projection, a contrary observation
where available, and a remaining claim boundary. Counts are specific to
each roster.

| Exact interaction and dependency edges | Compatible under stated assumptions | Conflict or withheld combination | Smallest informative missing control |
| --- | --- | --- | --- |
| Four RT-03 routes with same typed source/input and local publication. DEP-004, DEP-007, DEP-016, DEP-047, DEP-048, DEP-054. | Complete `axb` observation across all four. Exact offers match the same-profile generator and current selector. | Any direct crossed profile or retired generation refuses. Narrow and full C3 roster packets refuse in either direction. | Hold subject and artifact fixed. Change only the authorized roster or current generation and check both admission and unchanged history through the ordinary publication route. |
| Four tagged RT-24 typed caller vectors × seven mutations × three identity schemes. DEP-007, DEP-012, DEP-046, DEP-068, DEP-087, DEP-091, DEP-093. | 84 keep routes are structurally compatible if the exact old callee and required Contract remain available. | 36 proposed rebinds conflict on domain, trace or ownership. 48 rebinds and all four cross-study proof, graph or authority joins remain unresolved. Shape-only accepted labels supply no semantic evidence. | Execute one kept caller and one changed-provider request through the same typed and checked publication path. Bind caller, required Contract, provider and proof subject, then refuse the changed or stale combination. [Typed caller audit](TYPED-CALLER-PUBLICATION-COMPATIBILITY.md) |
| C2 native C++ owner and C4 synchronous handler on the same 784 byte-and-release-failure inputs. DEP-004, DEP-007, DEP-016, DEP-018, DEP-019, DEP-030, DEP-039. | Each route agrees on the full result for all 784 inputs under the fixture's common effect and failure premises. | Omitted release events differ on 392 inputs per affected route. A discarded outstanding owner differs on 196 despite equal effects. C1 and C3 and the RT-03 source are outside this fixture. | Route one failed release to the same ordinary typed continuation with a held owner. Independently observe both the external release attempt and the caller's subsequent discharge. [Rollback compatibility](OWNED-EFFECT-ROLLBACK-COMPATIBILITY.md) |
| Twelve exact scalar/backend instances linked to a bounded callback trace. DEP-007, DEP-012, DEP-016, DEP-023, DEP-024, DEP-035, DEP-039. | All 144 ordered pairs join for the finite arithmetic and ordered callback view. For the narrower warm, loaded-library and callback-origin requests, 52, 24 and 6 respectively join. | The other pairs have incompatible or missing contexts. A changed origin map can retain the exact Rust artifact. Host/guest, warm/cold and actual loader scopes stay distinct. No C1–C4 production execution, B-B implementation or physical guest result follows. | Rebind one callback location at unchanged artifact and independently check origin attachment. Add warm evidence only with the exact driver and loaded members at the required target. [Backend join receipt](MATCHED-BACKEND-VECTOR-JOINS.md#results-and-evidence-classification) |
| Native C Linux duplicating and serial move adapters, WASI move, and ordinary C2-like LLMLang `dup2`/`dup3` on matching descriptor cases. DEP-004, DEP-007, DEP-016, DEP-019, DEP-024, DEP-039. | Distinct live destination matches the normalized move trace under serial execution. Each ordinary Linux provider matches its own full oracle for 60/60 O0/O3 cases. | Vacant destination consumes the Linux source but retains WASI's source on refusal. Self transfer succeeds with `dup2` and refuses with `dup3`, flags zero. Identical bytes alone miss these differences. No atomic move, typed WASI lane or C1/C3/C4 equivalence established. | Use the same ordinary typed source under an explicit destination contract and actual target provider. Check live, vacant and self cases through returned errno, source liveness, ordered reads, alias position and close count. [Target interaction](DESCRIPTOR-RENUMBER-INTERACTIONS.md) · [Typed provider](TYPED-DESCRIPTOR-PROVIDER.md) |

The descriptor work yields a real ordinary typed counterpart only for
the stated C2-like Linux slice. The earlier rollback and caller studies
supply independent counterexamples at their own exact subjects. Moving
them into the parsed resource profiles requires a source/provider join
or checked bridge. The [feature audit](FEATURE-COMPATIBILITY-AND-FEASIBILITY-AUDIT.md)
leaves unevaluated interactions unresolved by default.

### Remaining synthesis criteria

| Open criterion and exact test | Existing contribution and exclusions | Smallest useful next comparison |
| --- | --- | --- |
| `synthesis-specification-space/c2`. Extend enumeration to the remaining language vectors. Document constraints, sampling or equivalence classes and preserve reasons for excluding each family of combinations. | [Schedule space](SCHEDULE-SPECIFICATION-SPACE.md) checks 66 exact declarations and 4,224 declared/offered roster pairs. Every multiple-order case has different complete outcomes even though 30,528 such case/scope pairs have one scalar. [Archive reuse](ARCHIVE-REUSE-SPECIFICATION.md) classifies 63 cells. Omitting the archive admits six unequal artifacts in the model. [Owned-provider cells and census](OWNED-PROVIDER-SPECIFICATION-SPACE.md#limitations-and-threats-to-validity) cover 3,360 cells and account for 59 decision rows, with 39 outside the original enumerations. [Versioned wire](VERSIONED-OWNED-WIRE-SPECIFICATION.md#findings) adds 360 foreign-interface cells, with 84 exact discharge and two exact opaque relay cases under their respective demands. Keep all other alternatives in those families open, especially typed evolution, lexical/identity equivalence, numeric profiles, budgets, module/dispatch, control flow/concurrency, and deployed authority. The census's original 39-row denominator applies to that audit and is unadjusted for the subsequent wire slice. | Run the same maintained typed open-result caller with old matcher, current matcher and opaque relay. Use one unchanged denial and one deferred outcome with a live owner, including a valid denial substituted for the deferred packet. Classify by exact tag, owner and settlement evidence. |
| `synthesis-candidate-comparison/c2`. Pin workloads and weights before scoring. Compare integrated implementations with independent checks and show how missing observations or changed weights affect any ranking. | [Fixed-order interpreter](FIXED-ORDER-PARSED-ROUTE-COSTS.md) covers only C1/C2/C4. [Fixed-order local publication](END-TO-END-FIXED-ORDER-PUBLICATION.md) adds a C3 singleton adapter and one local Git/SQLite endpoint. [Six backend paths](MATCHED-BACKEND-DECISION-COMPARISON.md) have four warm mode observations and two unavailable. [Ordinary stdout](ORDINARY-STDOUT-DELIVERY-COMPARISON.md) compares two distinct delivery forms of one native package under specific loader and stdout policies. These supply calibration and endpoint-specific comparisons only. The publication study reports no persistent sole leader across its archived replays. The available history cannot verify advance registration for the cited historical timing protocol revisions. | First independently qualify exact source, observation, delivery and authority on the same maintained production workload. Before measuring, publish the fixed workload and endpoint, resource limits, practical tie rule, weights and missingness handling on a reachable ref. Compare only eligible paired cases with independent judgments and report time, memory, sizes and unavailable costs in their own units. |
| `synthesis-recommendations/c2`. Revisit each affected question after integrated comparison. Publish supported trade-offs, conditions that reverse the recommendation and unresolved ties with the smallest distinguishing test. | The [ordered-resource reversals](SCOPED-RECOMMENDATION-REVERSALS.md#results-and-evidence-classification) revisit LL-001, LL-009, LL-014, LL-018, LL-020 and LL-023. The [native boundary audit](NATIVE-BOUNDARY-REVERSALS.md#results-and-smallest-outstanding-tests) revisits LL-014, LL-016, LL-020, LL-021, LL-023, LL-024 and LL-028. The union is ten questions with scoped deltas. The [29-question baseline](ARCHITECTURE-RECOMMENDATIONS.md) still supplies the wider inventory. | Use the existing equal-balance/unequal-disposition witness and unchanged artifact before and after a real scope/authority change. It distinguishes LL-001, LL-009, LL-014, LL-018 and LL-023 within one end-to-end fixture. Where fixed-order cost ties remain, qualify ordered native observations for LL-020 before a matched cost comparison. Reopen the associated recommendation if an independently checked equivalent projection or a contrasting admitted profile changes its premise. |

All five exact tests remain open. The scope ledger supplies no new scores
or architecture choice. Current [ownership](../../../draft/adr/052-ownership-and-memory-model.md),
[target capability](../../../draft/adr/076-target-profile-capability-bitset.md),
[native verification](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md),
and [independent proof checking](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
decisions apply to implementation work. The verified native evidence with
foreign assumptions remains scoped to those assumptions.

### Replay and registration checks

The replays used the clean main-derived checkout, CPython 3.12.14,
Git 2.56.1 and SQLite 3.53.1. Historical source pins listed by the
protocols below resolve in the former PR head's ancestry. Reproduction
reused the existing runners, auditors and controls. A byte match checks
reproducibility. Independence comes from the separately designed trace,
state, observation, enumeration or receipt checks identified in the
cited studies. No new performance collection or participant judgment was
needed for this appendix.

| Existing check | Procedure and outcome |
| --- | --- |
| Same workload and two-order actor | Used the two published commands for both seeds. The aspect raw output matched the compressed archive byte for byte and the independent comparator matched the archived summary. Both actor receipts matched the archive byte for byte. |
| Typed caller and owned-effect rollback | The published seed-37 caller command reproduced its entire receipt. Both rollback runs reproduced the raw JSONL and evidence byte for byte with `/usr/bin/g++`. The separate `audit.py` checked 784 inputs and 3,920 observation rows and recreated the SVG exactly. |
| Backend evidence joins | `MATCHED-BACKEND-VECTOR-JOINS-01/check.py --readelf /usr/bin/readelf` reproduced equal seed-37 and seed-91 outputs. Against the retained receipt, only `retained_native_probe` differed, because the prepared native Cranelift launcher was omitted. The recorded launcher has SHA-256 `0a7c60bbec7d3ca49ecd194b30b18dc48008fd1ce33edca7003a757be48a0abc`. |
| Schedule, archive and owned-provider specification | Both seeded `check.py` runs for each study reproduced the exact published JSON. Both owned-provider cell TSVs matched the decompressed original. |
| Descriptor, typed descriptor and versioned wire | Decompressed each retained raw observation and used its published `audit.py` command, including the checkout argument for typed descriptor. All three summaries matched the stored receipts byte for byte. Fresh native builds and executions for these three were outside this archive check. |
| Candidate comparison and recommendation deltas | The fixed-order interpreter and end-to-end analyzers matched both published summaries from the existing raw pairs. The stdout auditor matched its stored summary from the original replay pair. Both seeds reproduced the matched backend decision, scoped recommendation and native recommendation receipts. These are archived cost recomputations. |

Fetch `refs/pull/1090/head` and record its full SHA before checking
historical ancestry. Use `git log --diff-filter=A --format=%H <pr-head> -- <path>`
on both the protocol and the raw receipt. The aspect composition protocol
and raw receipt first appear together at
`d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`, and the two-order protocol
and receipt first appear together at
`173e7ecd67c28ca9717d7d94750e199bdf6d7bc9`. These are publication
anchors. The archive-reuse protocol at
`cc913d3d990927c74191135510c9fb376753db55` precedes its first
retained receipt at `a0e2e5931ad59b448b6a74309784f87bf279eaac` in the
reachable history. Commit order alone leaves collection timing and
publication timing to be verified.

For the three timed comparison families with first evidence in this
history, the fixed-order cost protocol and raw receipts first appear at
`5bafb4212cc153cc0f60515436aa6ee1af673a87`, the fixed-order publication
protocol and raw receipts at `51c6cc70fc15581d8652d68a9459fd76190bd47a`,
and ordinary stdout at `880badf2bbc31db96039658d7b6e9729ae80011e`.
The matched-backend analysis protocol and its receipt also first appear
together at `0bbb18f085bb698f70aa097c48a192b5d7f0ee54`. The named
fixed-order publication revisions `2238b282` and `20088427`, stdout
revision `4a252cd0e487882121914338d39dcf4b8aaf8b34` and descriptor
revision `53ca42f9` did not resolve in this checkout after the scoped
fetch. The [baseline audit](../RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090)
preserves the historical citations. The reachable copies support
retrospective checking while advance registration remains unverified.

The appendix uses bounded observations, separate source or receipt checks,
and explicit evidence exclusions. The dependency diagram was checked as
source. Hosted rendering and independent human review of the appendix
remain unverified.
