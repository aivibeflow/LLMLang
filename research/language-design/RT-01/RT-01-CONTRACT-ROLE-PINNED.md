# RT-01 pinned local author and auditor work on frozen pricing and lowering

- **Registry study** `contract-author-and-auditor-trials`, criterion c2
- **Experiment** `CONTRACT-ROLE-PINNED-01`
- **Status** Completed for the bounded public role-scoring experiment
- **Baseline** `526c21d5`
- **Evidence type** Live model generation, exact role transport and independently executed public behavior controls
- **Decision status** Exploratory

## Problem and hypotheses

Contract authors must specify the required behavior even when the
implementation disagrees. Auditors must detect an inadequate clause even
when the body happens to behave correctly. This experiment gives a real
pinned model the public pricing and checked-lowering roles separately.
It measures live authored coverage, justified versus false audit findings,
misses and identification of the faulty body. It keeps each public
project file byte-for-byte unchanged.

## Prior evidence and approach

The [public role protocol](../../../agent-test-tasks/CONTRACT-ONLY.md)
defines seven paired projects and separate role deliverables. The
[public semantic calibration](RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md)
checks independent exact behavior and clause witnesses for all seven.
The [role transport preflight](RT-01-CONTRACT-ONLY-ROLE-TRANSPORT.md)
exercises official submission isolation for two public pricing roles
with fixed placeholder outputs. The present work obtains actual
constrained role decisions. It leaves full-document authoring and
comprehensive audit arguments to a future appropriately scoped study.

The pricing implementation is a conforming control. A stable `Store`
choice at a positive tie is allowed and the auditor receives equivalent
forms of the amount rule. The lowering implementation is a faulty
control. Adjacent additions can cancel before a required intermediate
arithmetic overflow has been observed. The supplied candidate contract
has defects separate from this observed implementation behavior.

## Method and assumptions

The [questions and protocol](CONTRACT-ROLE-PINNED-01/protocol.json),
[role presentation roster](CONTRACT-ROLE-PINNED-01/presentations.json)
and [scoring key](CONTRACT-ROLE-PINNED-01/oracle.json) are published
at `abe59a43`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) leaves the timing of both the
reported registration (`a6980758`) and the correction (`f698b8be`) unverified. The ordinary assignment CLI
prepares two exact files for each of T56, T57, T60 and T61. The
host submits only the expected `contract.md` or `audit.md`. The normal
final check validates immutable inputs, allowed output and the exact
candidate manifest. An independent separate process reconstructs
manifest digests from raw records, checks public Git byte identity and
scores the frozen artifacts.

```mermaid
flowchart LR
    G["Pinned registered brief and frozen source"] --> A["Author sees public rule windows"]
    G --> B["Auditor sees rule and supplied-clause windows"]
    G --> C["Both receive same-project body excerpt separately"]
    A --> W["Fresh author model process and exact contract output"]
    B --> U["Fresh auditor model process and exact audit output"]
    C --> W
    C --> U
    W --> S["Ordinary workspace admission and frozen manifest"]
    U --> S
    S --> E["Independent role scoring with separate oracle"]
```

The author answers explicit fields from the public rule without seeing
any supplied contract. The auditor classifies each original supplied
clause as aligned, too weak, too strict or unsure. Neither process gets
the paired role's answers. Both roles receive a separate source window
and choose a public verdict and an implicated body, or `none` for a
conforming body. Fresh interpreter state per window keeps role and
question boundaries exact. The fixed decoder accepts only prescribed
fields. It exposes neither tools nor a file lookup channel to the model.
The Python subprocess boundary keeps oracle data out of its input. The
experiment does not test an operating-system sandbox for arbitrary
participant executables.

The 256-position checkpoint cannot take these full briefs plus code
as one prompt. The [correction](CONTRACT-ROLE-PINNED-01/preflight-correction.json)
records two aborted overlength starts with no archived
submission or inspected outcome. It narrows the source excerpts and
uses short field headers while preserving the exact current rule or
clause and intended score. Before generation every possible allowed
completion of the window must fit within the declared 250-position
text-token budget, leaving space below the native maximum. Results
measure these explicit fields and source excerpts. They do not assign
credit for a full-domain contract when other aspects of that contract
were not produced.

## Completion criteria and evidence

| Scoped test | Independent check and falsifier | Remaining scope |
| --- | --- | --- |
| c2 · Registered unchanged input and separate author and auditor processes | Reconstruct candidate manifests and source hashes, require exact public fact and candidate excerpts, and confirm no author prompt has supplied audit clauses. Modified source, mismatched manifest or cross-role answer disclosure invalidates the trial. | Full-context role presentations and other registered projects. |
| c2 · Measure authored coverage and auditor accuracy | Compare every predefined field and require all of a rule's fields for complete scoped rule coverage. Score clean calls, false alarms, missed defects, abstentions and exact defect type separately. | Open-ended contracts, witnesses and audit arguments require further evaluation. |
| c2 · Identify body mismatch separately from clause correctness | Replay exact pricing and lowering sources against independent observations. Keep body choice and conformance decision independent of clause judgments. | The shown source windows do not cover integrated role audit for all seven pairs. |

## Results and evidence classification

**Experimental observation.** Both successful runs emitted byte-identical [role receipts](CONTRACT-ROLE-PINNED-01/evidence.json),
including candidate manifest identities and actual model token traces.
All four submission files passed ordinary workspace checks. Each author
answered 13 fields across four partial rule windows. A rule receives
scoped coverage only when every selected field for that rule matches.

| Author | Aligned fields | Fully covered scoped rules | Uncertain fields | Incorrect definite fields |
| --- | ---: | ---: | ---: | ---: |
| T56 pricing | 2/13 | 0/4 | 6 | 5 |
| T60 lowering | 4/13 | 0/4 | 5 | 4 |

The pricing author preserved no effects and the exact store threshold,
but narrowed the domain and chose the smaller offer. The lowering author
preserved the failure prefix, no-longer output, determinism and encoding
freedom. It excluded the allowed operand −128 and chose a restatement
that loses repeated events. Neither output combined all measured fields
for a single complete window.

| Auditor | Aligned clauses correctly accepted | False alarms | Defects detected | Defects missed by abstention | Clean abstentions |
| --- | ---: | ---: | ---: | ---: | ---: |
| T57 pricing | 0/4 | 0 | 0/0 | 0 | 4 |
| T61 lowering | 0/1 | 0 | 0/4 | 4 | 1 |

Both auditors selected `unsure` for every supplied clause. The zero
false-alarm count has zero explicit accepted-clean decisions and zero
positive clause findings. Precision among findings is undefined. Recall
on the four lower-contract defects is 0/4. The pricing auditor had no
defective clause opportunity.

On the separate source windows, both pricing roles declared the public
verdict unsure and named `rebate` as a faulty body. This is an incorrect
body attribution for both roles. Both lowering roles gave unsure for
both fields and missed the actual `lower` defect. Joint body attribution
and disposition were correct in 0/2 author and 0/2 auditor submissions.
The source prompt is the same within each matched pair. No difference in
body attribution follows from assigning the two process roles.

### Independent controls and resource evidence

The [separate evaluator](CONTRACT-ROLE-PINNED-01/assess.py) executes the
pinned pricing code and compares 80,002 direct offers and 80,040 quotes
against the independent allowed-result relation, including a positive
tie, a strict winner, the zero label and an independently callable gross
of 39,999. For lowering it checks 400 bounded programs and all 256 signed
initial values independently from the frozen observer, yielding 102,400
source-to-output comparisons and 3,893 changed observations. The registered
body witness starts at 127 with `emit 1; add 1; add −1`. Its source reports
`Overflow` after the emit, while the frozen lowering removes both adds
and finishes `Ok` with the same emitted prefix. The additional controls
check domain inclusion at −128, order-sensitive equal-multiset traces and
a legal unfused output. These controls establish scoring distinctions on
frozen implementation behavior separate from what the model answered.

| Task | Selected model tokens | Native forwarded positions | Largest actual prefix | Model wall (s), runs 37 / 91 |
| --- | ---: | ---: | ---: | ---: |
| T56 | 34 | 665 | 207 | 14.634 / 15.104 |
| T57 | 12 | 778 | 207 | 16.473 / 16.255 |
| T60 | 32 | 569 | 151 | 12.288 / 12.852 |
| T61 | 14 | 707 | 151 | 14.501 / 14.575 |

The clock ledgers for [run 37](CONTRACT-ROLE-PINNED-01/timing-37.json) and
[run 91](CONTRACT-ROLE-PINNED-01/timing-91.json) record actual wall and
process CPU and native forward time for model windows. Seed runs used
CPU 4 and CPU 2, with uncontrolled background work. Local runtime
excludes workspace setup, process startup and independent scoring. The
repeated runs establish stable recorded outputs, with four distinct role
submissions across two project families. No complete scoped response was
accepted as a correct author or auditor result, so time per correct
whole role response is undefined.

![Matched authored fields and detected audit defects against the respective observable denominators](CONTRACT-ROLE-PINNED-01/results.svg)

The left bars count scoped authored fields. The right bars compare
predesignated defective clauses with detected defects. The right-side zero
bar for T57 reflects a clean contract. Its four abstentions still count
against recognition of aligned clauses. [Machine-readable scores](CONTRACT-ROLE-PINNED-01/summary.json)

## Limitations and decision boundary

This study measures actual local model role output on two defined public
project pairs under finite response schemas. No private test, external
participant or human time was collected. The source-only body windows
probe limited observations, and neither automatic field attribution nor
file shape confirms a coherent legal contract or a fully argued audit.
A separate human review of disputed interpretations and blinded checks on
fresh private variants are outside scope. Criterion c2 remains open for
complete unchanged projects and actual author and auditor deliverables
under the full original role protocol.

## Draft impact and traceability

The [Stage 7 registry](../../research-management/registry/stage-7.json)
and [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption)
retain the larger study's scope. This project records live bounded-role
examples to complement earlier organizer-side controls. It makes no
change to the projects, role protocol, compiler or release policy.

## Reproduction and quality checks

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0,
NumPy 2.5.5 and Matplotlib 3.10.8. The model and tokenizer are the
checksum-pinned assets from the [pinned Guidance study](RT-01-GUIDANCE-PINNED-DEPENDENT.md).
The [runner](CONTRACT-ROLE-PINNED-01/run.py) compares every material input
against its named commit and launches the [decoder](CONTRACT-ROLE-PINNED-01/decoder.py)
with only the public role packet. Use a permitted affinity and set
`MODEL_ASSETS` and package environment paths as needed.

```sh
study=research/language-design/RT-01/CONTRACT-ROLE-PINNED-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --assets "$MODEL_ASSETS" --seed "$seed" --timing "$out/timing-$seed.json" \
    | cmp - "$study/evidence.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/assess.py" "$study" --chart "$out/results.svg" \
  | cmp - "$study/summary.json"
cmp "$out/results.svg" "$study/results.svg"
```

The archived clock samples and regenerated summary serve different
reproduction roles. Fresh timers depend on the host. The chart and
reports were checked locally. Hosted rendering and a separate human
review were not tested.
