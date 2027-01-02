# Source-blind live drafting on order and withdrawal clauses

- **Registry study ID** `source-blind-reconstruction`, criterion c2
- **Experiment** INHERITED-SOURCE-BLIND-01
- **Status** Complete for an inherited-assistant pilot. Criterion c2 remains open.
- **Baseline** `ad8b3581c1f4bf499921d878af320ab6bb0d26ca`
- **Evidence type** Two live assistant calls and finite independent replay
- **Decision status** Exploratory

## Problem and hypotheses

A readable reconstruction can faithfully reproduce a typed requirement
that differs from its source. A hybrid renderer can repair a draft
without repairing the typed model. This study asks whether an isolated
live drafter preserves both correct and incorrect typed clauses on the
two published RT-02 corpora, and whether the independent checker
keeps those outcomes distinct.

## Prior art and alternatives

The [seeded routing comparison](RT-02-SOURCE-BLIND-RECONSTRUCTION-ROUTING-2026-11-25.md)
compares checked deterministic output, draft-only checking and checked
fallback on one corpus without live generation. The [withdrawal study](RT-02-REVIEW-PACKET-AND-WITHDRAWAL-CHECKS.md)
extends deterministic decoding and source comparison to CF-006.
This pilot supplies live drafts to the same kind of gate. It keeps
deterministic and hybrid results available for identical typed input.

## Formal model and assumptions

The order fixture bounds confirmation behavior across 484 traces.
Withdrawal checks 3,402 balance, amount, success and new-balance
observations per input, using half-unit scaled integers for the
published grid. Candidate-only outcomes are admitted by the
candidate and refused by the source oracle. Source-only outcomes
have the converse disposition. All comparisons stay within these
finite domains.

```mermaid
flowchart LR
    T["Closed typed packets"] --> M["Isolated live drafter"]
    T --> D["Deterministic renderer"]
    M --> C["Decode and compare typed meaning"]
    C -->|"Unreadable or changed"| D
    C -->|"Faithful"| S["Independent source and provenance checks"]
    D --> S
    E["Evaluator-only source and outcomes"] --> S
```

The arrows show what information reaches each component. The
independent order decoder uses a fixed mapping from opaque public
clause labels A and B to the published internal IDs. It does not
modify the reconstructed expressions. Provenance belongs to
the evaluator and can remain unresolved for a faithful draft.

## Completion criteria and evidence

| Criterion and observable test | Falsifier | Result | Remaining work |
| --- | --- | --- | --- |
| c2 · Compare both typed-only corpora through an inspectable pinned model and hybrid fallback | Evaluator-only data is visible, a draft decision silently changes the typed meaning, or fallback hides a formal/source difference | Six live drafts are faithful, four faithfully describe a source disagreement, and two seeded fallback controls recover a defective draft without changing the typed input. | Actual pinned model/runner revision, inference settings and budgets, and wider samples. |

## Experiments and method

The [protocol](INHERITED-SOURCE-BLIND-01/protocol.json),
[packets](INHERITED-SOURCE-BLIND-01/packets.json) and
[prompts](INHERITED-SOURCE-BLIND-01/prompts.json) appear together
with the results at `51c6cc70`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not establish
that the packets preceded generation from the local reference `673c234f`. A separate fresh assistant child
with no inherited conversation received each packet. It was asked
to use only the supplied clauses and no tools. Each call produced
one three-item response, with no retry. The exact visible prompts
and replies are [archived](INHERITED-SOURCE-BLIND-01/live-replies.json).

The checker reads exact Git objects, invokes each historical
deterministic renderer with typed input through standard input,
and independently decodes and compares all three routes.
An evaluator-only marker and an extra packet label are each tested
as offline contamination controls on both real message shapes.
These variants never went to a live producer. The genuine packet
has only reconstructable clauses and rendering instructions.
The evaluator also reuses an identical order output with
deliberately incomplete provenance as a visibility control.

## Results and evidence classification

| Corpus | Typed case | Faithful live draft | Candidate-only | Source-only | Hybrid disposition |
| --- | --- | --- | ---: | ---: | --- |
| Order | Baseline | Yes | 0 | 0 | Eligible |
| Order | Seven-second deadline | Yes | 22 | 0 | Source disagreement |
| Order | Missing failed-reservation exception | Yes | 110 | 0 | Source disagreement |
| Withdrawal | Baseline | Yes | 0 | 0 | Eligible |
| Withdrawal | Zero amount permitted by typed bound | Yes | 7 | 7 | Source disagreement |
| Withdrawal | Missing failure frame | Yes | 1,200 | 0 | Source disagreement |

Two calls yielded 689 and 708 visible UTF-8 bytes. All six items
match their typed input. None needs fallback. A deterministic
renderer and checked hybrid give the same dispositions for these
six rows. Treat all three items in a response as one generation
batch. The table gives the exact categorical outcomes and counts
without an additional chart.

### Negative results, rejected options and UNKNOWN

The checker rejects both contaminated packet variants for each corpus.
The unchanged visible order packet is still not eligible when the
evaluator has unresolved provenance. Two separate, offline draft
defects demonstrate fallback. An order draft with the wrong deadline
admits 22 extra traces and is replaced. A malformed withdrawal draft
fails decoding and is replaced. These controls do not count as live
parse failures or model recovery events.

## Limitations and threats to validity

The inherited platform did not expose a model build, sampler seed,
token cap or billed resources. No independently pinned local live
producer was available in the inspected workspace. There are no
participant outcomes, timings or generation replicates. Packet
separation checks exact inputs and does not establish what a
provider has learned during training. Retained clauses, not a
general natural-language parser, define the reconstruction grammar.

## Decision boundary and recommendation

Evaluate typed fidelity, source agreement and provenance separately.
This pilot refutes the inference from faithful reconstruction to
source agreement on both measured corpora. It contributes live
candidate outputs and reproducible checking. To close c2, rerun the
same packets plus the sealed controls with a recorded model and
runner build, sampling settings, enforceable output budget and raw
provider receipts. Preserve the staged distinction between checked
fallback and revision of the formal input.

## Draft impact and traceability

This report contributes to the
[Stage 1 study registry](../../research-management/registry/stage-1.json)
and [PLAN §1.0](../../../PLAN.md#10-intent-requirements-and-human-validated-formalization-rt-02).
It changes no authoring or verification rule.

## Reproduction and quality-gate review

The [checker](INHERITED-SOURCE-BLIND-01/check.py) uses CPython 3.12.14
and reads the pinned Git inputs. Both seeds reproduce the
[receipt](INHERITED-SOURCE-BLIND-01/evidence.json) byte for byte.

```sh
study=research/language-design/RT-02/INHERITED-SOURCE-BLIND-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" | cmp - "$study/evidence.json" || exit 1
done
```

Q1–Q3 preserve exact provenance, replay and evidence classes. Q4
covers independent source and typed comparison, leakage and fallback
controls. Q5 preserves unavailable model and participant evidence.
Hosted rendering and separate human review remain pending.
