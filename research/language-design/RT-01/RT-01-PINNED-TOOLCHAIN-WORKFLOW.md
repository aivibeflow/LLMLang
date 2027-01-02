# RT-01 pinned live pricing edits through the ordinary Toolchain

- **Registry study** `agent-workflow-pilot`, criteria c2 and c3
- **Experiment** `PINNED-TOOLCHAIN-WORKFLOW-01`
- **Baseline** `3d06989f`
- **Status** Completed for the bounded body-authoring slice
- **Evidence type** Live local inference, ordinary Toolchain operations and independently evaluated native executables
- **Decision status** Exploratory

## Problem and hypotheses

The initial pricing assignments have production reference and seeded
defect checks. Those controls do not show what a model will author or how
it responds to a real verifier refusal. This pilot asks whether submitting
the same model-selected pricing behavior as a typed or textual body has a
different downstream result and whether a source-confirmed counterexample
improves the next live edit compared with the same refusal category alone.

This is a finite compositional body-authoring loop. The model independently
produces an operator and fee, or a comparison, threshold and rebate. These
fields form an actual scalar function through one of two deterministic
adapters. The comparison fixes the producer protocol and LLMLang source
semantics. It observes the edit transport and feedback treatment, with no
language change or claim about unconstrained source-generation ability.

## Prior work and scope

The [pricing preflight](RT-01-PRICING-PILOT-PREFLIGHT.md) independently
qualifies T01 through T03 and the [T04 native qualification](RT-01-T04-NATIVE-QUALIFICATION.md)
qualifies the capped membership condition. Both point out that verified
behavior may omit required inputs or structural edges if the contract
is weakened. The present study freezes the full input rectangle and
exact behavioral contracts outside model control. It covers only the
scalar body slice of public [T01](../../../agent-test-tasks/examples/T01-line-total.md)
and [T02](../../../agent-test-tasks/examples/T02-threshold-discount.md),
plus four distinct public synthetic pricing variations held apart from
development. Contracts, package setup, exports and native ABI are fixed.
This study does not exercise authoring a new contract or migrating the
T03 helper or T04 membership and cap conditions.

## Method and controls

The [protocol](PINNED-TOOLCHAIN-WORKFLOW-01/protocol.json),
[development and held-out tasks](PINNED-TOOLCHAIN-WORKFLOW-01/tasks.json)
and [external oracle](PINNED-TOOLCHAIN-WORKFLOW-01/oracle.json) are
available at `6a87c588`. The [live runner](PINNED-TOOLCHAIN-WORKFLOW-01/run.py),
[Toolchain adapter](PINNED-TOOLCHAIN-WORKFLOW-01/toolchain_trial.py) and
[native evaluator](PINNED-TOOLCHAIN-WORKFLOW-01/oracle.py) appear in
the same package. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) found no reachable registration
for the inputs (`2d726ff9`) or the evaluation code (`65a185e6`)
establishing their availability before acquisition. Both development assignments
ran before held-out tasks. Neither settings nor options were tuned on
measured development outcomes. The held-out fixtures are public research
artifacts and showed only the current task to the producer. They are
not the study program's sealed assignment population.

```mermaid
flowchart LR
    P["Same pricing request, slots and local model"] --> F["Generate each scalar edit field"]
    F --> S["Typed canonical body"]
    F --> T["Textual LLMLang body"]
    S --> C["Ordinary Toolchain apply, verify and commit"]
    T --> C
    C -->|Refused| R["Same refusal category with or without source witness"]
    R --> G["One live repair, same model state and fields"]
    G --> C
    C -->|Admitted| N["Build exact snapshot as native shared library"]
    N --> E["External evaluator checks all 40,020 input pairs"]
```

Each task is paired over the typed and text body forms and over generic
or source-witness feedback. The model uses the same initial prompt and
same masks for each arm. Feedback is applied only after a failure. The
witness condition adds the actual `confirmed-source` witness arguments
and the observed output when the Toolchain supplies them. Both conditions
keep the original model state and use at most one additional attempt.
The witness does not supply an expected field or the correct answer. Each
attempt starts in an isolated fresh package with the same contract and
budget. This design measures two Toolchain edit routes but does not count
retries as an additional independent task.

The held-out cases add line fees and new exact threshold rules, including
an exclusive cutoff. A different spelling can be accepted when it is
extensionally equivalent on the complete input rectangle. The independent
judge is an external process that loads exactly the Toolchain-built C ABI
artifact and compares it against a separately written decision table. The
experiment archives exact body bytes or structured values, the admitted
implementation and snapshot, artifact digest, failure reasons, masked
output token IDs, and actual model-forward prefix traces. It excludes local
paths, tokens used for session authorization and private inputs.

The preflight [controls](PINNED-TOOLCHAIN-WORKFLOW-01/controls.json) pair
both body forms for four anchored cases. They accept the correct product
and threshold definitions and independently evaluate 40,020 calls for each
successful native build. They reject a one-cent increment and a strict
threshold at 1,000 before either can publish. The independently evaluated
witnesses expose one unit at `u=0, q=1` and an unchanged total of 1,000 at
`u=1000, q=1` respectively.

## Completion criteria and evidence

| Criterion | Observable test and falsifier | Scope |
| --- | --- | --- |
| c2 · Freeze settings, tasks, budgets and evaluator and run live pairs | Four arms for every predefined task, exact frozen tools, same first prompt and model field selection, independently checked native acceptance. Changed initial task or unsupported required controls invalidate a comparison. | Public T01/T02 body production plus four separate held-out variations on one local model and real Toolchain. |
| c3 · Preserve failures, traces, paired uncertainty, per-acceptance cost and held-out intervention | Both feedback treatments execute on every held-out case, preserve terminal state and retry work, report paired sensitivities and aggregate model and Toolchain cost. Broad recommendations require more than a four-task convenience roster. | One fixed source-witness intervention under a bounded scalar authoring protocol. |

## Results and evidence classification

**Experimental observation.** All 24 first model-authored drafts passed
structural edit application and were refused by the verifier and commit
operation. All 24 repaired drafts were also refused. Every rejected proof
contained a source-confirmed witness, for 48 separately checked witnesses.
The [live receipts](PINNED-TOOLCHAIN-WORKFLOW-01/evidence.json) retain the
exact field selections, submitted bodies, state transitions and witnesses.
All 12 witness-arm retries received the exact Toolchain input coordinates
and observed result. In both representations, witness and generic feedback
produced identical repaired fields on all six tasks.

Only T02 changed any field on retry. It preserved the incorrect strict
cutoff at 1,000 and changed the discount from 100 to 110 cents across all
four arms. The actual witness was `u=1000, q=1, got 1000`. In the line
families, the model consistently selected subtraction, even with an
explicit multiplication request. The experiment measures failure on this
checkpoint and field protocol. The Toolchain refusals and independently
verified controls locate the failure in the submitted program choices.

The post-acquisition [reachability protocol](PINNED-TOOLCHAIN-WORKFLOW-01/heldout-control-protocol.json)
is included. The reported earlier `f036eaa5` is unavailable. The
[held-out controls](PINNED-TOOLCHAIN-WORKFLOW-01/heldout-controls.json)
select one valid body from the original field options for every held-out
case and route. All eight admitted, built and matched the independent
oracle on 40,020 inputs each. Together with development controls that
makes 480,240 accepted control observations. Implementation identities
for the two submissions differ. Agreement is on the verified behavior
and the native oracle. The controls are not included in live acceptance.

| Split | Body and feedback | First / final accepted | Repairs | Witnesses supplied to model | Masked selections | Native forwards | Model wall (s) | Toolchain wall (s) |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Development | Typed, generic | 0/2 · 0/2 | 2 | 0 | 18 | 238 | 5.338 | 8.536 |
| Development | Typed, witness | 0/2 · 0/2 | 2 | 2 | 18 | 275 | 6.197 | 7.658 |
| Development | Text, generic | 0/2 · 0/2 | 2 | 0 | 18 | 238 | 5.092 | 7.692 |
| Development | Text, witness | 0/2 · 0/2 | 2 | 2 | 18 | 275 | 5.988 | 7.471 |
| Held out | Typed, generic | 0/4 · 0/4 | 4 | 0 | 28 | 484 | 10.727 | 15.631 |
| Held out | Typed, witness | 0/4 · 0/4 | 4 | 4 | 28 | 554 | 11.890 | 16.136 |
| Held out | Text, generic | 0/4 · 0/4 | 4 | 0 | 28 | 484 | 10.343 | 15.650 |
| Held out | Text, witness | 0/4 · 0/4 | 4 | 4 | 28 | 554 | 11.777 | 15.029 |

The [independent analysis](PINNED-TOOLCHAIN-WORKFLOW-01/analyze.py)
recomputes witness outputs, admission, native control results, pair
integrity and cost from the exact receipts. All four matched contrasts
within each split have zero paired differences in both initial and final
acceptance. All four ordered two-task development resamples and all 256
ordered four-task held-out resamples give zero difference. This is a
property of universal refusal in this sample and cannot estimate effects
on tasks where the producer can already succeed.

![Measured model and Toolchain wall time for first and repair attempts by split](PINNED-TOOLCHAIN-WORKFLOW-01/cost.svg)

Each bar sums elapsed seconds over the indicated split and includes
both attempts. Native forwards count positions actually evaluated by the
pinned model, including prompt processing. Generated masked choices count
actual selected tokens, including decoder control tokens. The augmented
witness increased forwards by 37 in development and 70 in held-out per
body route with unchanged masked selection counts. The raw
[timing ledger](PINNED-TOOLCHAIN-WORKFLOW-01/timing.json) separates model,
Toolchain and independent native evaluator time. No live edit reached the
native evaluator. Work per accepted live edit is undefined because the
accepted denominator is zero in every arm. The study used a single
local timing acquisition on CPU 4, with uncontrolled concurrent host
load and no API invoice or estimated dollar cost. The
[summary](PINNED-TOOLCHAIN-WORKFLOW-01/summary.json) retains exact clocks,
ratios and all paired comparisons.

## Limitations and decision boundary

The admitted program fixes provenance, tools, exact contract and native
execution. It standardizes away contract authoring, broad tool discovery
and arbitrary code generation. Toolchain form and feedback treatment are
factorial within this narrow scope. The local checkpoint is not a current
instruction-following agent or an external participant. Four held-out
cases do not estimate effects for production agents and projects. The
witness intervention can be absent when the required verifier response
has no source-confirmed example. That is a treated workflow with no
specific witness exposure. This study makes no normative Toolchain change.

## Draft impact and traceability

The [Stage 7 registry](../../research-management/registry/stage-7.json)
and [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption)
separate the broader adoption pilot from preflight studies. This adds a
real local body-authoring bridge with independently accepted outcomes.
The broader c2 and c3 evidence still needs a live paired pilot over the
complete preflighted T01–T04 scopes with project and contract authoring,
including independently administered evaluation tasks. No profile or
intervention is recommended for adoption on this slice.

## Reproduction and quality review

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0,
NumPy 2.5.5 and Matplotlib 3.10.8. Use the archived
[qualification server](RT-01-T04-NATIVE-QUALIFICATION.md) from
`cb0d4a8fe10c58e0796f80296d5b7fb58d871dd8`, Boogie 3.5.5, Z3 4.13.3-1
and rustc 1.85.1. Expose those through `LLMLANG_SERVER`, `BOOGIE`, `Z3`,
`DOTNET_ROOT` and `PATH` where applicable. See the
[pinned Guidance study](RT-01-GUIDANCE-PINNED-DEPENDENT.md) for exact model
assets and checksums. The Toolchain server owns only a disposable local
catalog. Every tool executable and pinned helper has its own identity in
the protocol.

```sh
study=research/language-design/RT-01/PINNED-TOOLCHAIN-WORKFLOW-01
out=$(mktemp -d)
for phase in controls evidence heldout-controls; do
  case "$phase" in
    controls) set -- --controls-only ;;
    heldout-controls) set -- --heldout-controls ;;
    *) set -- ;;
  esac
  PYTHONHASHSEED=37 taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --assets "$MODEL_ASSETS" --server "$LLMLANG_SERVER" \
    --timing "$out/timing.json" "$@" > "$out/$phase.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$out" --chart "$out/cost.svg"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/analyze.py" "$study" --chart "$out/archived-cost.svg" \
  | cmp - "$study/summary.json"
cmp "$out/archived-cost.svg" "$study/cost.svg"
```

Compare fresh categorical outcomes and token decisions separately from
fresh clock values and publication receipts. Tool startup and static tool
installation are excluded. Hosted rendering and a separate participant
review were not performed.
