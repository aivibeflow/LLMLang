# RT-31 — Local learned edits across three starter surfaces

**syntax-profile-trials/c2 remains open.** A specialized editor changed
behavior across surfaces on four of eight dual-offset tasks. All four had
reversed operands. This is evidence about one bounded model on research
expressions. No production dialect recommendation or change to ADR-022 follows.

## Question and method

Can a model that clears development produce the same accepted change on
each rendering of a live starter? After the [native development failure](../RT31-NATIVE-UNMASKED-01/REPORT.md)
no corresponding local LLM weights were installed here. We trained two
local statistical baselines from scratch without contacting a model service.
These are multiclass perceptrons over request words crossed with source
token context. Each learns from 96 pooled single-edit or refusal pairs
per cold run, without candidate answer choices. LocalEdit/1 handles one
request as a whole. LocalEdit/2 changes context features and composes
edits sequentially. Across versions tasks and model both change. Only
within-version contrasts isolate surface spelling.

```mermaid
flowchart LR
  A[Matched typed starter] --> B[Three pinned renderers]
  B --> C[Preflight controls]
  C --> D[Cold local editor per surface]
  D --> E[Freeze complete raw phase]
  E --> F[Parse and compile exact reply]
  F --> G[Graph plus independent value and ordered trace checks]
```

The editor sees only training pairs and the request with its rendered
starter in a fresh temporary directory. Evaluator files and golds stay
out of the input. This is data separation for inspected code, without
filesystem access enforcement. Only generated public scalar data enter
receipts. No private reasoning, user data or credentials enter the model.
Each case permits a complete replacement expression only. Preflight
checks every known valid completion, stale starter, malformed syntax and
equal-value trace reversal using the [existing backend](../RT31-NATIVE-UNMASKED-01/backend.py).
The longest correct reply took 157 of 512 byte positions including stop.
The checker uses exact compiled graph identity and separately computes
arithmetic and effect order at 14 observations per supported attempt.
This finite oracle shares fixture parameters and frontend code with the
controls. It does not establish equivalence on arbitrary programs.

## Chronology and inputs

Base `1233bb1dc2c38873df7735e62ec8f39e9300a982` pins the backend loader
and its [blob manifest](../RT31-NATIVE-UNMASKED-01/protocol.json).
Both registrations and selections were pushed and read back on
`work-1098-syntax-dec25` before the corresponding measurements.
Preserve ancestry when integrating. Shared draft integration is pending.

| Version | Protocol and split | Development freeze | Held-out receipts |
|---|---|---|---|
| 1 | [Protocol](PROTOCOL.md) · [tasks](cases.json) · `88afa4e9a6a531c232de02563b8707b847e3be2b` | [selection](selection.json) · `fe365f52ee9378a12076336faf625df1dea2d0f2` | [raw](heldout.json) · [grades](results.json) · `2b2e6533667c8bab8b6e7cb41b1fb3854571ab29` |
| 2 | [Protocol](serial/PROTOCOL.md) · [tasks](serial/cases.json) · `2f5948617a37bbd2b1d566cee329779acfebd38b` | [selection](serial/selection.json) · `6e5fe37e54f8e6b68fec1cda90ed6c39aaea67e1` | [raw](serial/heldout.json) · [grades](serial/results.json) · `b3bb89c446771560167e8f743ff15a982f372865` |

The first serial audit invocation resolved an older audit module and
stopped at argument parsing. The selection commit corrected import order
and graded the unchanged [serial development ledger](serial/development.json).
No generation or scoring rule changed. [First development ledger](development.json)
and both raw phase files per version are newline-delimited JSON.

## Results and cost

| Editor and phase | Infix | JSON tree | S-expression | Calls incl. unsupported | Wall s | Child CPU s |
|---|---:|---:|---:|---:|---:|---:|
| 1 development | 3/3 | 1/3 | 1/3 | 12 | 8.770 | 8.763 |
| 1 held out | 0/8 | 0/8 | 0/8 | 27 | 19.576 | 19.537 |
| 2 development | 3/3 | 3/3 | 3/3 | 12 | 5.669 | 5.652 |
| 2 held out | 8/8 | 4/8 | 4/8 | 27 | 12.996 | 12.956 |

All 12 unavailable operations were correctly refused and excluded from
supported denominators. All 78 slots returned in budget with no retries.
Costs include cold fitting, failures and refusals. They exclude preflight,
replay and grading (separate grading wall times in the summaries). No
service charge. Energy and host price are unknown. Held-out wall seconds
per accepted edit including refusals are undefined for version 1 and
0.567, 1.060 and 1.055 respectively for version 2.

Every failed edit was a wrong value from model output. Version 1 copied
16 of 24 held-out starters unchanged. Zero discordances leave all three
paired acceptance differences and empirical intervals at zero. For version
2 both JSON tree and S-expression lost zero-based tasks 1, 3, 4 and 6
against infix, with no gains. They retained the old fallback offset on
reversed-order starters. Both contrasts are −50 percentage points with
descriptive 95% intervals [−50, −50]. Their mutual difference is zero
[0, 0]. All 256 paired family resamples reproduce the same differences
because each family contributes the same counts. These degenerate
intervals provide no population precision. Operand order and individual
task constants vary together. No causal mechanism for the losses was tested.

## Reproduction and limits

Use Linux CPython 3.12.14 from this directory with full Git history.
Verification reconstructs the roster and controls, regenerates every raw
response and compares independently graded outcomes and recorded totals.
It cannot authenticate historical timers. The negative checks include
omission, duplication, stale request, wrong prompt, swapped output and
changed verdict. The exact counts above are in the linked JSON summaries.

```sh
set -e
python3 -B challenge.py
for phase in development heldout; do
  python3 -B audit.py "$phase" verify
  python3 -B serial/study.py "$phase" verify
done
# Optional new measurements in unused paths, preserving archived results
python3 -B run.py development fresh-dev.json
python3 -B serial/study.py development fresh-serial-dev.json
python3 -B run.py heldout fresh-held.json
python3 -B serial/study.py heldout fresh-serial-held.json
```

C1 is unchanged. C2 still needs a qualified general coding model on
independently isolated starter workspaces under the full §7.5 protocol.
These narrow transducers cannot insert arbitrary syntax, the families reuse
training primitives and the trials lack production authoring and full
agent traces. Next preregister new families with operand order crossed
against identical constants, preflight a qualified authorized model and
freeze its selection before scoring. Do not reuse these disclosed tasks.
