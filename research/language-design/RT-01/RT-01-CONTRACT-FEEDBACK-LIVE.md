# RT-01 live A–F contract feedback on a bounded stock operation

- **Registry study** `contract-feedback-trials`, criteria c2 and c3
- **Experiment** `CONTRACT-FEEDBACK-LIVE-01`
- **Status** Completed for the bounded stock-projection trial
- **Baseline** `ef8dd373`
- **Evidence type** Live local constrained inference, ordinary Toolchain proof and exact implementation evidence, independent finite business oracle
- **Decision status** Exploratory

## Problem and hypotheses

A formal verifier can correctly accept a body against an authored
contract even when both disagree with the business rules. A diagnostic
can expose the right defect without causing the model to fix it. This
study uses the six registered treatment roles to observe both boundaries
on a single stock projection and a matched maintenance analogue. It
asks which initial defects were identified, what escaped, and what a
model actually changed after seeing the verifier's report.

## Prior evidence and experimental scope

The [A–F protocol](../../../agent-test-tasks/CONTRACT-STUDY.md) separates
requirements, frozen contract exposure, diagnostic exposure, shared and
separated authorship, and maintenance. The
[T04 retry](RT-01-T04-FEEDBACK-RETRY.md) proved the tool boundary using
seeded pricing faults and a deterministic repair function. The
[bounded live pricing workflow](RT-01-PINNED-TOOLCHAIN-WORKFLOW.md)
varied real diagnostic disclosure over scalar-body authoring. The
current trial adds live contract formation, an independent contract
judge and a real previously published maintenance baseline. It acts
on a different business operation.

The [public T07 stock assignment](../../../agent-test-tasks/examples/T07-stock-ledger.md)
requires a shortage to leave stock unchanged. This projection returns
only available stock after `hold`. For available `a` in 0–20 and
requested `q` in 1–20, the next value is `a − q` when `a − q` meets
floor `f` and `a` otherwise. New construction sets `f = 0`. The public
synthetic maintenance request changes the floor to 2 for a new versioned
entry and preserves both original exports. The original entry and an
unrelated identity entry are compiled and independently checked before
opening either maintenance candidate. This slice does not model held
or sold quantities, operation status, multi-step conservation or
migration of existing callers.

## Method and evidence boundaries

The [protocol](CONTRACT-FEEDBACK-LIVE-01/protocol.json) and
[fixtures](CONTRACT-FEEDBACK-LIVE-01/fixtures.json) are available at
`a660d4b2`. The [runner](CONTRACT-FEEDBACK-LIVE-01/run.py),
[ordinary Toolchain adapter](CONTRACT-FEEDBACK-LIVE-01/toolchain.py) and
[independent stock oracle](CONTRACT-FEEDBACK-LIVE-01/oracle.py) appear
in the same publication. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not establish that
the fixtures (`090ea86a`) and evaluation code (`f5102276`) preceded acquisition. The unchanged business inputs
are public. TinyStories 15M from the exact pinned native runner authors
individual body and contract fields under the same released Guidance
constraint policy. The candidate syntax is canonical LLMLang text
constructed deterministically from those actual field choices.

| Registered condition | Real model and tool exposure in this experiment |
| --- | --- |
| A | Produce from business rules alone. The organizer checks the independently frozen exact body against the reference clauses. |
| B | See the reviewed exact contract. The organizer withholds the verifier's report. |
| C | See the same exact contract as B. Receive one real source-confirmed witness after the first body is frozen and allow one repair. |
| D | The same model interpreter authors the contract, then the body. Freeze the contract before body generation. Check the authored and reference clauses separately and expose only eligible authored-contract feedback. |
| E | A separate fresh model interpreter for the implementer receives the requirements and immutable generated contract. Use the same total phase and field limits as D. |
| F | Open the same ordinary published snapshot for both maintenance candidates, with the reviewed prior and new contracts. F0 withholds feedback. F1 allows one repair after a real source-confirmed witness. |

```mermaid
flowchart LR
    R["Business rule and assigned formal context"] --> M["Pinned model constructs a complete body"]
    S["D or E authored contract frozen before coding"] --> M
    M --> F["Freeze exact body and ordinary workspace resource"]
    F --> V["Verify exact frozen body against assigned contract"]
    F --> I["Independent business and contract enumeration"]
    F --> B["D or E copy also checked against exact reference"]
    V -->|Eligible initial witness| G["One live same-contract repair"]
    G --> V
    V --> T["Record detections, escapes, unknowns and final revision"]
    I --> T
    B --> T
```

A first draft is written once before invoking any candidate-level
Toolchain verifier. The ordinary authoring workspace exposes the exact
canonical body, implementation/content/interface/contract identity and
current revision before `verify_workspace`. Oracle results and blinded
secondary reports never enter model context. The only returned witness
fields are the verifier's own source-confirmed arguments and result.
A changed repair uses ordinary guarded replacement, rebinding and
retirement under the frozen contract. An unchanged response incurs
model work without a redundant Toolchain revision.

The independent oracle enumerates all 420 pairs. It derives required
business behavior and the set of outcomes permitted by the contract
separately. It also determines whether any published verifier witness
actually attributes the same business fault. Unknown includes a
formal rejection accompanied by a witness that does not demonstrate
the independent business mismatch. A verified body with incorrect
business behavior is an escape. The common body endpoint is an
independent interpreter for the bounded field language. Only the
reviewed maintenance baseline is published in the disposable catalog
and compiled for native checking. No incorrect live body is published.

## Completion criteria and evidence

| Test | Independent check and falsifier | Scope |
| --- | --- | --- |
| c2 · Match A–E and paired F, preserve first complete body before feedback, independently judge actual authored contracts | Normal exact draft resource and manifest captured before verification, same-body secondary proof for D and E, matched B/C and F0/F1 initial bodies, same F baseline and unaffected content | Construction of one scalar stock projection and maintained extension. Full project and caller changes remain open. |
| c3 · Report detection, escapes, unknowns, costs, regressions and control mutations | Recompute 420-input behavior, witness correspondence, actual model and Toolchain cost and formal mutation dispositions. A rejection for unrelated behavior gains no mutation detection credit. | One actual bounded observation per condition, without a population claim. |

## Results and evidence classification

**Experimental observation.** All first model submissions preserved the
available value on both branches. This is wrong on all 210 admissible
success inputs in A–E and all 171 admissible success inputs under the
floor-2 policy. Shortage behavior remained intact. The
[raw trial ledger](CONTRACT-FEEDBACK-LIVE-01/evidence.json) records every
field, exact canonical body, model token and Toolchain receipt.

| Arm | First → final mismatches / 420 | First business defect under assigned contract | Witness shown | Model wall (s) | Toolchain wall (s) | Selected tokens / native forwards |
| --- | ---: | --- | --- | ---: | ---: | ---: |
| A | 210 → 210 | Detected in organizer copy | No | 1.885 | 0.895 | 7 / 90 |
| B | 210 → 210 | Detected | No | 3.214 | 0.926 | 7 / 141 |
| C | 210 → 210 | Detected | Yes | 4.716 | 0.926 | 14 / 197 |
| D | 210 → 210 | Escaped | No | 5.261 | 1.970 | 14 / 227 |
| E | 210 → 210 | Escaped | No | 4.889 | 2.045 | 14 / 231 |
| F0 | 171 → 171 | Detected | No | 3.602 | 0.994 | 7 / 160 |
| F1 | 171 → 171 | Detected | Yes | 5.543 | 2.046 | 14 / 216 |

Both authored contracts admit all 420 inputs and use a strict boundary,
but prescribe `result == a` on both branches. Each contract admits an
incorrect outcome and excludes the required debit on exactly 210 inputs.
For example, `a = 1, q = 1` requires 0 and the authored contract demands
1. The actual Toolchain verifies both generated bodies against their
authored contract and rejects each independently copied exact body under
the reference. Neither D nor E receives feedback from the failed
blinded check. Separating the author and implementer in E did not
eliminate this shared policy error on this task and checkpoint.

C receives the witness `a = 1, q = 1, output = 1` and generates the
same body. F1 receives `a = 3, q = 1, output = 3` and changes the floor
field from 3 to 2, retaining `a` on both branches. Its ordinary workspace
advances from revision 1 to 2. Neither retry fixes a wrong input or
regresses a previously correct input. Both maintenance paths open the
same native-checked baseline and retain the exact old hold and unaffected
function content hashes through all edits. The native baseline covers
420 hold inputs and 21 unaffected-entry inputs. The changed candidate
itself did not reach native publication.

| Distinct actual formal contract | True mutations detected | Escaped | Unknown | Independent oracle |
| --- | ---: | ---: | ---: | ---: |
| Floor 0 reference · A/B/C | 3/3 | 0 | 0 | 3/3 |
| Floor 0 authored · D/E | 1/3 | 1 | 1 | 3/3 |
| Floor 2 reference · F0/F1 | 3/3 | 0 | 0 | 3/3 |

The three mutations isolate strict cutoff, omitted debit and shortage
zeroing. Under the authored contract the omitted debit verifies. The
strict-cutoff mutation is rejected with output 19 at `a = 20, q = 1`.
That output actually satisfies the business rule at that input, so the
rejection does not demonstrate the mutation's defect. Zeroing on
shortage is correctly detected. Mutation counts use one panel per
distinct contract and floor, with aliases for arms that used it. The
[recomputed scores](CONTRACT-FEEDBACK-LIVE-01/summary.json) associate
all seven arms with their exact panel and retain independent mutation
checks separate from natural model submissions.

![Wrong stock inputs and measured workflow cost for every trial arm](CONTRACT-FEEDBACK-LIVE-01/results.svg)

The left panel compares the first and final count out of 420. The right
panel sums live model and Toolchain wall seconds per arm, including its
actual repair and any blind reference comparison. The
[clock ledger](CONTRACT-FEEDBACK-LIVE-01/timing.json) separately records
repair model and tool costs. C's unchanged retry consumed 1.672 seconds
of model time. F1 consumed 2.015 seconds of model time and 1.006 seconds
of Toolchain repair work. Pinned model logits trace actual selected and
forwarded positions. Runtime excludes installation and shared server and
baseline setup. There was one observation per condition on CPU 4 with
uncontrolled host load. Every arm has zero independently accepted live
edits, so seconds per accepted change is undefined. No monetary estimate
or comparative adoption recommendation follows from this sample.

## Limitations and decision boundary

Two relevant escaped implementations under independently incorrect
contracts are observed positive evidence for separate contract judging.
These are two executions of one shared task under two authoring-role
conditions. They do not estimate operating frequencies or support a
population confidence interval. A model field schema is smaller than
source or higher-order contract authoring. F uses actual reviewed prior
execution and exact ordinary `open_workspace` but does not migrate
existing callers. Full task rosters, stakeholder review, ordinary
multi-step contracts, actual project maintenance with caller migration,
blinded confirmatory tasks and participant costs remain outside scope.
Keep c2 and c3 open for the complete registered trial.

## Draft impact and traceability

The [Stage 7 registry](../../research-management/registry/stage-7.json)
and [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption)
record the larger contract-feedback study. This experiment supplies
scoped live evidence of failure and escape under the existing gates.
It changes no production behavior, contract doctrine or evidence policy.

## Reproduction and quality checks

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0,
NumPy 2.5.5 and Matplotlib 3.10.8. The [pinned local Guidance experiment](RT-01-GUIDANCE-PINNED-DEPENDENT.md)
identifies the model and tokenizer assets. Use the historical Toolchain
server, Boogie 3.5.5, Z3 4.13.3-1 and rustc 1.85.1 with the executable
hashes frozen in the protocol, and set `BOOGIE`, `Z3`, `DOTNET_ROOT` and
`PATH` as applicable. `LLMLANG_SERVER` selects the pinned executable.

```sh
study=research/language-design/RT-01/CONTRACT-FEEDBACK-LIVE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
  --assets "$MODEL_ASSETS" --server "$LLMLANG_SERVER" \
  --timing "$out/timing.json" > "$out/evidence.json"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/assess.py" "$out" --chart "$out/fresh.svg"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/assess.py" "$study" --chart "$out/archived.svg" \
  | cmp - "$study/summary.json"
cmp "$out/archived.svg" "$study/results.svg"
```

Compare normalized outcome and native-prefix traces independently of
fresh timing and local snapshot identities. Hosted rendering and
independent human review were not tested.
