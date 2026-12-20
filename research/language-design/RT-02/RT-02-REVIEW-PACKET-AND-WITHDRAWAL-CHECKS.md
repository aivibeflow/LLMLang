# RT-02 — Compare review views and reconstruct a state-transition requirement

- **Research item** — [PLAN §1.0](../../../PLAN.md#10-intent-requirements-and-human-validated-formalization-rt-02), [issue #287](https://github.com/aivibeflow/LLMLang/issues/287).
- **Baseline** — `9176a0144c43833b77511af6c1c71bdcea6d6797`. The order fixture and approval source retain the separate pins below.
- **Status** — Completed for the fixed-packet information check, deterministic CF-006 reconstruction and synthetic approval replay.
- **Decision status** — Candidate workflow under study.
- **Evidence** — Bounded deterministic observations. Participant observations: 0.

## Question and assumptions

How much evidence do the four prepared review views expose, and does source-blind reconstruction transfer from a timed order rule to a state-transition requirement? RT-02 already compares the [source and the timed formal clauses](RT-02-CLAUSE-ROUNDTRIP-AND-MUTATION-2026-11-25.md), [candidate rendering routes](RT-02-SOURCE-BLIND-RECONSTRUCTION-ROUTING-2026-11-25.md) and [finite verification by requirement class](RT-02-REQUIREMENT-CLASS-AND-RISK-COVERAGE-2026-11-25.md). This study tests information hidden by a specific review packet and measures the two reconstruction checks separately for a new class.

Compare the prompt, typed model, reconstructed text and augmented review views over the same 19 cases. A claimed informational benefit fails if an augmented view still omits the difference between the named cases. Compare round-trip equivalence against an independently expressed source oracle. A renderer that recovers the input model but preserves a seeded error falsifies the proposition that rendering fidelity implies source agreement. An exact approval replay supplies a third check for changed review identity and authority.

The review view has only the visible packet content. Opaque assignment slots and private answer fields are excluded from comparison. The study models neither a participant guessing from a public dataset nor resistance to a malicious renderer. The CF-006 renderer is evaluated from a separate temporary directory containing just the renderer, with clause data on standard input. It is a deterministic program with no input path to the source text or expected outcomes. This is an input separation test in a trusted fixture, not a security sandbox.

```mermaid
flowchart LR
    O["Frozen order cases"] --> P["Four public review packets"]
    P --> I["Find identical visible content with different outcomes"]
    P --> T["Compare listed trace outcomes with the source policy"]
    C["Typed withdrawal clauses"] --> R["Render, then decode"]
    C --> F["Compare decoded clauses with the exact input"]
    R --> F
    R --> E["Compare allowed outcomes with the source oracle"]
    S["CF-006 source clauses"] --> E
    F --> A["Bind any future decision to the exact evidence and grant"]
    E --> A
```

The left path checks information available to a deterministic evaluator. The right path separates rendering accuracy, semantic agreement and approval applicability. Approval applies to a specific package. An eligible package still needs the separate formal checks required by its admission policy.

## Order review views

The existing builder checks input bytes at `b7b1d63dfcde9f3cadf5a0c8b1b8e8cdc82b12e1` using seed 28720261125. All 304 packet digests and repeated cells were verified, including four equivalent public copies per arm and case. The builder's dry-run receipt reproduced byte for byte.

**Metric.** Count a fixed case as unambiguous when every case with identical canonical visible content has the same disposition. A mixed collision makes at least one disposition wrong for any deterministic rule that sees only that view. An unambiguous case may still require a capable inference or a source comparison. The denominator is the number of cases of each disposition. It is independent of the human review protocol's participant counts or its scoring thresholds.

| View | Distinct visible content across 19 cases | Unambiguous eligible of 4 | Unambiguous differences of 9 | Unambiguous unknowns of 6 |
| --- | ---: | ---: | ---: | ---: |
| Prompt and policy card | 2 | 0 | 0 | 1 |
| Typed candidate | 12 | 1 | 8 | 2 |
| Reconstruction | 13 | 1 | 9 | 3 |
| Reconstruction, scenarios and provenance | 18 | 4 | 9 | 6 |

The prompt-only packets collapse 18 cases into one view. They expose the incomplete observation directly. The formal view collapses the rendering-only seven-second error onto the baseline. The reconstruction view separates all nine mutant dispositions from the other dispositions but gives identical text for the actual seven-second model and the inaccurate seven-second rendering. The expanded view separates these mechanisms because it shows outcomes of the actual typed model. It also separates the three provenance gaps from the baseline. No view improvement in the raw nine-mutant separation count is attributable to the expanded packet on this finite set.

For the expanded view an independently written oracle applies the source's inclusive five-second bound, failure prohibition and wholesale exclusion to each listed complete trace. The fixed panel exposes a model discrepancy for all eight semantic mutants. The renderer-only error has a source-agreeing panel. Its printed deadline still differs from the authorized policy, and the allowed outcomes reveal the difference between a faithful weaker model and a faulty explanation. The unsupported-action case contains no scenarios and requires an explicit unsupported assessment. [Raw packet classes and distinguishing traces](REVIEW-PACKET-INFORMATION-01/evidence.json)

## CF-006 source-blind reconstruction

The [withdrawal source](../../formal-verification/CONTRACT-FORMALIZATION-CORPUS/cases/CF-006-bank-withdrawal.md) supplies three sentences: an equivalence for success, a subtraction on success, and preservation on failure. The evaluator pins those sentences, the numerical abstraction and the negative controls. The renderer receives the conjunction, relation and postcondition alternatives as typed tuples, independent of these source references. The evaluator keeps the mapping to source sentence 1, 2 or 3. The unjustified nonnegative invariant has no source sentence. Omitting the failure frame removes its corresponding clause. No representation, rounding, side effect, or machine overflow policy is chosen.

Each candidate is checked over 3,402 observations, the product of nine pre-balances from −1 to 3 in half-unit steps, nine amounts in that same range, two Boolean results and 21 post-balances from −5 to 5 in half-unit steps. After independently decoding the controlled sentences, the evaluator compares the relation for both the input and decoded model against the same imperative source oracle. A difference is an observation that one relation admits and the other forbids.

| Case | Rendering matches the input model | Newly admitted by decoded model | Newly forbidden by decoded model |
| --- | --- | ---: | ---: |
| Baseline | Yes | 0 | 0 |
| NC-01, necessary condition alone | Yes | 21 | 0 |
| NC-02, sufficient condition alone | Yes | 60 | 0 |
| NC-03, allow zero request | Yes | 7 | 7 |
| NC-04, exclude full balance | Yes | 6 | 6 |
| NC-05, wrong successful balance | Yes | 18 | 18 |
| NC-06, omit failure frame | Yes | 1,200 | 0 |
| NC-07, subtract on failure | Yes | 51 | 51 |
| NC-08, require a nonnegative old balance | Yes | 0 | 18 |
| Renderer-only exclusive bound | No | 6 | 6 |

At zero balance and zero amount, NC-03 permits success instead of the required failed result. NC-08 rejects the source's otherwise valid failed operation from an old balance of −1. The renderer-only control uses the unchanged baseline typed input, so its input relation has no difference and the rendered relation differs. These observations demonstrate both ways fidelity and source agreement can diverge. This is a second source-bound, deterministic reconstruction experiment. It makes no claim for unrestricted mathematical reals, other contracts, or participant review. [Machine-readable witnesses and clause mappings](WITHDRAWAL-ROUNDTRIP-01/evidence.json)

## Approval applicability and remaining comparisons

The [28-control approval experiment](RT-02-EXACT-HUMAN-APPROVAL-2026-11-25.md) replayed byte for byte against its pinned archive `2d557b45d54aa9b2ac892ca1c3d116a937083a4f`. The receipt SHA-256 was `8268fb4d9818d1974ded7c2471cdd26b6187a0cb9663b136119a29ce3bd0e1f3`. All nine tests for the older intent prototype passed. Exact binding refused individual changes to semantic identity, reviewed analysis and assumptions, scope and round, and unavailable or mismatched grants. A fully reproduced intent record can still be blocked by a failed, unsupported or unknown formal check. This gives a replay of the synthetic scope controls and does not establish human intent or production authorization.

The strongest candidate for the bounded evidence here is controlled reconstruction checked against exact typed clauses, followed by an independent requirement comparison and explicit provenance. The expanded views help distinguish two causes of deadline discrepancies and make incomplete authority visible. They carry more material and require curation. Use a separately evaluated, narrowly scoped grant and exact package identity before applying a decision. A case with equal observations under both typed rules and unequal source meaning outside the domain would narrow any adequacy claim.

No live LLM endpoint and pinned model configuration were supplied to run a source-blind comparison. The prior [seeded routing experiment](RT-02-SOURCE-BLIND-RECONSTRUCTION-ROUTING-2026-11-25.md) was replayed byte for byte, covering checked fallback and parse-only negative controls. To measure model behavior, use the frozen typed-only payloads as the inputs to a pinned model, record sampling settings and original output, and compare structural decoding, source agreement and provenance outcomes separately on both corpora. Expected observations are per-case dispositions with explicit parse failures and unsupported outputs. Human benefit remains an open empirical question under the [controlled participant protocol](RT-02-CONTROLLED-REVIEW-PROTOCOL-2026-11-25.md).

## Reproduce and review

Use CPython 3.12.14 and Git 2.56.1. The packet check uses locale C and hash seed 1 for the packet builder and verifies its published dry-run receipt. The withdrawal runner uses no random parameters and applies a ten-second bound to the isolated renderer per case. The exact source and runner input identities are recorded in each ledger. The approval replay follows the archived-source commands in its own report.

```sh
dir=research/language-design/RT-02
out=$(mktemp -d "$PWD/.rt02-check.XXXXXX")
python3 -B "$dir/REVIEW-PACKET-INFORMATION-01/check.py" "$out/packets.json"
cmp "$dir/REVIEW-PACKET-INFORMATION-01/evidence.json" "$out/packets.json"
python3 -B "$dir/WITHDRAWAL-ROUNDTRIP-01/check.py" "$out/withdrawal.json"
cmp "$dir/WITHDRAWAL-ROUNDTRIP-01/evidence.json" "$out/withdrawal.json"
```

Q1–Q3 pass for the exact fixtures, class denominators and evidence types. Q4 passes for the seeded collisions, arithmetic boundary differences and stale approval controls. The separate source oracles share the agreed interpretations and observations with the fixture generators, while using different code paths. The admission and human interpretation limits leave Q5 satisfied for the scoped recommendation. The Mermaid diagram was inspected as source.
