# Contract IR and exact review presentations for three finite slices

- **Tracking** — [PLAN §1.3.2](../../PLAN.md#contract-ir-and-controlled-natural-language-rendering), RT-02, RT-07 and RT-33.
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`.
- **Status** — Completed for the finite CNL grammar and replay below. The wider contract-family roadmap remains open.
- **Decision boundary** — Candidate research IR. [ADR-018](../../draft/adr/018-formal-verification-backends.md) and [ADR-020](../../draft/adr/020-immutable-objects-and-implhash-calls.md) retain their current checker and binding scopes.

## Question and candidate semantics

Can one versioned typed contract fragment support exact reconstruction in both controlled sentences and a mixed presentation with explicit trace rows? Can a separate source comparison distinguish logically changed contracts that still render correctly? A parser accepting a changed or incomplete revision as the original would falsify the first claim. A bad model that faithfully round-trips and survives source equivalence assessment would weaken the second. Interpret these questions on the declared finite populations.

Each record in `finite-contract-v1` contains a unique clause identifier, role (`assume` or `ensure`), quantifier (`every` or `some` observation), polarity, one admitted predicate and its typed argument. `indexed-result` accepts only the pre- or post-state selector. Deadline predicates accept an exact tick bound between one and three. Array preservation and exactly-once release take no argument. IDs are sorted canonically. Source citations are registered outside the typed clause. `some` applies over observations admitted by the given assumption set. An existential premise is unsupported. The bounded evaluator records out-of-scope observations as abstentions.

Both renderers cover the full admitted grammar. The sentences profile expresses all atoms and quantifiers inline. The hybrid profile leaves the array state clauses inline and represents temporal and ownership predicates as labeled, typed table rows. The parser checks known headings and scope, exact grammar and typed arguments without reading the renderer's phrase table. Each presentation is versioned, and an exact review gate compares normalized IR with the reviewed revision. This gate checks structural identity. Intent comparison and implementation verification remain separate.

```mermaid
flowchart LR
  R["CF and POB source + independent finite oracle"] --> O["Expected observations"]
  I["Typed clauses and assumptions"] --> P["Sentences or hybrid trace table"]
  P --> T["Parse, type-check and normalize"]
  I --> E["Compare exact reviewed revision"]
  T --> E
  T --> J["Evaluate clauses over common observations"]
  O --> J
  J --> B["Keep bounded, refuted and out-of-scope cases separate"]
```

A larger grammar would need structured terms, explicit types, binders and nested scopes, declared projection semantics, and separate backend preservation evidence. The existing [withdrawal and order study](../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md) supplies source-blind comparisons and exact approval replay. This study adds typed presentation and negative comparisons. It uses no live model or human judgment.

## Corpus and results

[CF-002](CONTRACT-FORMALIZATION-CORPUS/cases/CF-002-safe-array-lookup.md) supplies the exact result and unchanged array. [POB-006](PROOF-OBLIGATION-BENCHMARK/cases/POB-006.json) supplies exactly-once releases, including failure, and [POB-009](PROOF-OBLIGATION-BENCHMARK/cases/POB-009.json) supplies a finite opportunity assumption and completion by tick two. The bounded fixtures use arrays of length 0–2 over −1 and 1 and five index values; 0–3 resources with unique IDs and a Boolean failure flag; and all eight three-tick scheduler choice words. The implementation variants are explicit in the [executable source](CONTRACT-CNL-01/run.py).

| Slice | Complete observations across candidates | Source accepts | Source refutes | Outside premise |
| --- | ---: | ---: | ---: | ---: |
| Lookup with frame | 140 | 100 | 40 | 0 |
| Exactly-once release | 24 | 15 | 9 | 0 |
| Bounded progress | 16 | 6 | 6 | 4 |

Both presentations restore all three exact baseline IRs. They distinguish all ten structural mutations, producing 20 exact mutated round trips. The 14 damaged presentations are refused by the parser or differ from the reviewed revision. The unchanged IR matches every source disposition under both renderers. Nine of ten structural semantic edits change an admission or observation-scope result on these inputs. Removing the lookup frame admits ten corrupt observations. Weakening exactly-once release from universal to existential admits nine corrupt observations. Shifting the deadline admits three traces that fail the intended property; swapping assumption and guarantee changes the admitted scope on six cases.

The pre-state/post-state substitution in lookup is structurally visible but observationally indistinguishable when the unchanged-array clause still holds. Changing the phase and dropping the frame allows six corrupt observations. This explains why coverage needs a relevant negative context, and why exact revision checks and observed equivalence have different roles. [Raw case results, rendered packets and distinguishing observations](CONTRACT-CNL-01/evidence.json)

The [proof obligation benchmark smoke](PROOF-OBLIGATION-BENCHMARK/README.md) separately replayed 108 reference, alternative and incorrect variants. It retained 68 bounded passes, 40 refutations and 80 covered finite witness cells. This benchmark validates selected finite oracle outcomes. It does not prove that CNL translation generates the correct obligations for all 40 cases. Existing [provider body and refinement evidence](../semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md#plan-baseline-check-of-public-profiles-and-exact-binding) replays the strengthened precondition, changed effects and stale binding cases separately. Existing [approval binding](../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md#approval-applicability-and-remaining-comparisons) compares changed evidence, scope and grant identity. This CNL evaluator uses finite checks and does not produce unconditional proof receipts or integrate those other gates into the Toolchain.

## Cost and representation trade-offs

The graph shows median round-trip time and the range of seven sampled batches of 300 round trips. Each family and presentation received 30 untimed warm-up calls. A pseudorandom order seeded with 13 rearranges the six groups per repetition. CPython 3.12.14 ran on Linux 6.18.64 x86-64 with an affinity set of five logical CPUs. These short shared-host measurements time the renderer and parser only. They do not measure human reading, actual LLM authoring, proof checking or running case oracles.

![Range and median from seven batches for each controlled sentence and hybrid table round-trip profile](CONTRACT-CNL-01/timing.svg)

The median lookup measurements were 11.24 µs for sentences and 10.92 µs for hybrid. Lookup uses the same path under both profiles, providing a noise control. Release medians were 6.64 and 9.30 µs, and progress medians were 11.76 and 14.09 µs. The small and variable differences support no broad performance ranking. The hybrid route exposes trace predicate names, quantified scope and explicit units in distinct columns. Sentences give a shorter one-clause presentation. A language implementation should preserve one formal meaning independent of the chosen display. [Raw timing batches](CONTRACT-CNL-01/timing.json) · [Measurement script](CONTRACT-CNL-01/measure.py) · [Chart script](CONTRACT-CNL-01/plot.py)

## Coverage and recommendation

| PLAN family | Tested here or explicitly outside this profile |
| --- | --- |
| Preconditions and admissibility | Progress opportunity premise with a finite domain. General argument constraints, caller admission and precondition proof use the separate provider study. |
| Functional postconditions | Exact indexed option result in CF-002. The [CF-006 comparison](../language-design/RT-02/RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md#cf-006-source-blind-reconstruction) covers exact relational before/after balance and distinct failure. Collection quantifiers remain open. |
| Invariants and algebraic laws | No loop invariant or induction grammar tested here. |
| Machine arithmetic and representation | Exact small integers in fixture parameters only. No width, floating point, overflow or ABI semantics supplied by this grammar. |
| Frames, effects and order | Closed unchanged-array frame and acquisition/release ordering. General write sets and alias-aware observations remain open. |
| Ownership, aliasing and lifetimes | Exactly-once cleanup for unique fixture resource IDs. Borrows, resource transfer and aliasing are outside this language slice. |
| Errors, cancellation, cleanup and failure atomicity | POB-006 includes failure-caused missing release. The separate [native cancellation study](../language-design/RT-04/RT-04-CANCELLATION-VISIBILITY.md) checks intermediate visibility, without a CNL route here. |
| Termination of loops and recursion | No well-founded measure or general termination translation. |
| Protocols and state transitions | Three finite observation predicates with limited state selectors. Unbounded state invariants and protocol composition are outside the slice. |
| Time, concurrency and progress | A three-tick bounded fairness premise and finite completion observation. No arbitrary liveness, real time, weak memory, general FRETISH translation or TLA+ composition. |
| Authority and information flow | No language support claimed for capability flow, cross-run confidentiality or noninterference. |
| Cost and resource budgets | Outside the grammar. See the [typed cost obligations](RT-34/RT-34-RESOURCE-CONTRACT-IR-2026-11-25.md) and [CX-19 adjudication](RT-34/RT-34-CX19-INDEPENDENT-ADJUDICATION.md). |
| Refinement, equivalence and preservation | Exact presentation structure preserved. Modular body/refinement and backend correspondence carry distinct gates in the related reports. |
| Modular and foreign contracts | No foreign runtime evidence format in the CNL grammar. Pinned binding and provider proof checks remain independent. |
| Evidence applicability and assumption closure | Exact reviewed IR and a finite premise are represented here. Evidence dependency closure, trusted checker versions and approval admission need their separate artifacts. |

The bounded recommendation is to retain exact clause IDs and add typed rows when they improve review of trace and temporal structure, with a normalized IR comparison for either display. An alternate observation family with an admitted clause that fails lossless rendering should block any claim that the presentation is complete. Prefer expanding frame and failure-path forms with independent source traces before claiming partial asynchronous or concurrent coverage. No CNL front-end adoption or operator policy is decided.

## Reproduce

```sh
fixture=research/formal-verification/CONTRACT-CNL-01
out=$(mktemp -d "$PWD/.contract-cnl.XXXXXX")
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
PYTHONHASHSEED=1 python3 -B "$fixture/measure.py" > "$out/timing.json"
MPLCONFIGDIR="$out" python3 -B "$fixture/plot.py" "$out/timing.svg"
```

The deterministic receipt records the exact corpus blob digests, CPython 3.12.14 and all cases analyzed by the script. Hash seeds 1 and 37 agree. Timing is a fresh stochastic observation; the chart always reads the committed timing series and uses Matplotlib 3.10.8. Q1–Q3 pass for the stated finite forms and measured method; Q4 passes within the independent source comparison and 14 presentation controls. Q5 passes with the unimplemented family, backend and human comparisons kept open. Mermaid syntax was inspected as source.
