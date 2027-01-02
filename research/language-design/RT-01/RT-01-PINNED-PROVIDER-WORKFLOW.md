# RT-01 pinned live T03 and T04 provider and caller workflow

- **Registry study** `agent-workflow-pilot`, criteria c2 and c3
- **Experiment** `PINNED-PROVIDER-WORKFLOW-01`
- **Status** Completed for the bounded provider and caller body trial
- **Baseline** `9d503e45`
- **Evidence type** Live local model fields, ordinary resolved Toolchain artifacts, exact verifier rules and independent native outcomes
- **Decision status** Exploratory

## Problem and hypothesis

T03 requires a private rebate helper even when a duplicated inline
quote computes the same value. T04 also requires correct direct-helper
behavior at inputs that no admitted quote can reach. This trial tests
whether pinned real model generations produce both functions and their
intended dependency. It compares structured and textual Toolchain
submission of the same model fields, and a generic refusal with the
ordinary verifier's actual source-confirmed witness.

## Prior art and alternatives

The [first pricing preflight](RT-01-PRICING-PILOT-PREFLIGHT.md) establishes
T03 reference and defect controls for the exact binding and call
argument. The [T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md)
checks exact helper proofs, weaker contract escapes and actual native
outputs. The [T01/T02 live workflow](RT-01-PINNED-TOOLCHAIN-WORKFLOW.md)
uses the same pinned model over scalar bodies without private providers.
Here the two implementations, their contracts and the exact call edge
are part of each submitted candidate. A value-only test would admit
an inline equivalent. A public-quote-only check misses some direct
helper inputs. The ordinary proof and independent checks therefore
have separate acceptance roles.

## Scope and method

The [protocol](PINNED-PROVIDER-WORKFLOW-01/protocol.json) and
[task roster](PINNED-PROVIDER-WORKFLOW-01/tasks.json) are published at
`b5b2906b`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not establish the order of the
initial roster (`3384d9c7`), correction (`a1d5cf9d`) and inference. Development uses the exact public
[T03](../../../agent-test-tasks/examples/T03-extract-the-pricing-rule.md)
and [T04](../../../agent-test-tasks/examples/T04-capped-member-discount.md)
behavior and complete stated domains. One held-out public configuration
per task preserves the original parameter domains. T03 held out changes
the threshold to 900 and the offer to 75. T04 held out changes the member
divisor to 11 and cap to 225. Development finishes before held-out, with
no settings or prompt tuning on development answers. The work builds
fresh packages with the task-required structure and signatures. It does
not amend existing starter snapshots or measure contract authoring.

```mermaid
flowchart LR
    P["Exact task rule, frozen domain and pinned local model"] --> H["Generate private helper fields"]
    P --> C["Generate public caller fields"]
    H --> F["Freeze ordinary normalized helper and caller resources"]
    C --> F
    F --> V["Verify exact contracts and resolve required call edge"]
    V -->|Accepted| N["Build quote and independently add a private-helper probe"]
    N --> O["Evaluate the complete declared native domains"]
    V -->|Initial refusal| R["Generic status or real source witness, then one repair"]
    R --> F
```

Each model run uses two independent native caches for helper and caller
contexts, with the same released Guidance constraints in each matched
arm. The complete first pair is frozen through exact ordinary workspace
resource reads before any Toolchain feedback. Only the assigned
feedback reaches the model after a failure, and only one retry is
allowed. Both stages retain their own first model history for the retry.
The helper fields choose numeric parameters and threshold or rounding
and discount behavior. Caller fields choose a direct gross call, unit
price call or inline expression, and for T04 whether to pass membership.
The organizer compiles those bounded outputs to ordinary structured
scalar body or textual LLMLang. Both representations share the same
business language and tool entry point.

The [preflight correction](PINNED-PROVIDER-WORKFLOW-01/preflight-correction.json)
describes a controls-only attempt. That attempt
observed that a structured input reads back as textual canonical source.
The archived first resource now retains both the actual submitted
representation and exact Toolchain-normalized output for comparison.
The ordinary proof checks exact helper and quote contracts. The T04
contract expresses capped floor division with a disjoint interval
partition. For uncapped quotient regions the formal bound is
`d × r ≤ g < d × (r + 1)`, where `d` is the divisor, `g` the gross and
`r` the rebate amount. For the quote, the same bound concerns `g − result`.
The other intervals capture the ordinary threshold and the cap directly.
The independent native judge uses direct arithmetic with capped floor
division and `max`.

The structural evaluator requires a resolved quote-to-helper implementation
and required-contract triple. In each admitted base snapshot the helper
stays private. A separate disposable snapshot attaches an exported probe
pinned to the same exact helper and required contract. The
[native evaluator](PINNED-PROVIDER-WORKFLOW-01/oracle.py) checks every C ABI
quote and every direct helper input independently. A valid runtime
result cannot compensate for a missing private call edge.

## Completion criteria and evidence

| Criterion | Check and falsifier | Boundary |
| --- | --- | --- |
| c2 · Freeze the matched task, prompt, tools, model, budgets and separate evaluator | Identical first fields across both routes and retry treatments, correct native controls and rejection of known structural and numerical faults. Any wrong body accepted by the independent common endpoint invalidates the affected result. | Four specific pricing cases with frozen contracts and a bounded field model. |
| c3 · Actual traces, failures, costs and held-out retry comparison | Each held-out case has all four treatments, exact stage logs, actual witness exposure and independent outcomes. A rate with zero acceptance denominator stays undefined. | No combined T03/T04 success estimate or recommendation. |

## Results and evidence classification

**Experimental observation.** The [ordinary controls](PINNED-PROVIDER-WORKFLOW-01/controls.json)
verified both full helper and full quote contracts for both body forms
in all four cases. Eight correct candidates met the required call edge
and completed 960,252 independent native observations with zero
mismatches. Each T03 control checks 40,001 direct helper and 40,020 public
quote inputs. Each T04 control checks 80,002 direct helper and 80,040
public quote inputs. The summed control count covers separately built
artifacts and is not a live case denominator.

The T03 inline control passed exact verification and failed the
required binding check. The wrong-argument control still resolves the
expected exact helper, but a source-confirmed witness at `u = 50, q = 20`
returns 1,000 instead of 900. T04 early cap returns 250 at member gross
2,999, where the exact direct result is 249. The T04 rounding control
returns 1 at member gross 11, where floor division gives 0. Those are
separate source-confirmed helper witnesses. No negative control
is published as an independently accepted task solution.

The [actual model ledger](PINNED-PROVIDER-WORKFLOW-01/evidence.json)
contains four matched arms per case. All routes first generated the same
fields within each case. T03 held out alone independently accepts in all
four arms. The model generated `g > 899`, which is equivalent to
`g ≥ 900` over the integer domain. The exact binding and both independent
native checks pass. Each arm in this held-out case executes 80,021
native inputs. The four executions use one task variant and do not count
as four independent outcomes. This first-attempt success triggered no
feedback in either condition.

| Case | First → final accepted arms | Helper mismatches first → final | Quote mismatches first → generic / witness retry | Additional previously passing quote inputs lost, generic / witness |
| --- | ---: | ---: | ---: | ---: |
| Original T03 | 0/4 → 0/4 | 1 → 1 | 7 → 7 / 16,417 | 0 / 16,410 |
| Held-out T03 | 4/4 → 4/4 | 0 → 0 | 0 → 0 / 0 | 0 / 0 |
| Original T04 | 0/4 → 0/4 | 78,500 → 78,500 | 74,508 → 76,388 / 75,650 | 1,899 / 1,400 |
| Held-out T04 | 0/4 → 0/4 | 78,885 → 78,885 | 76,007 → 76,390 / 76,039 | 400 / 286 |

The mismatch table for refused live programs is from independent finite
interpretation of the submitted helper and caller fields. Those programs
were not built as successful native publications. Each formula uses its
full declared helper and quote denominators. The paired patterns happen
to agree between typed and text routes, but are kept as separate
receipts. Original T03 selected `g > 1000`. The witness retry kept that
condition and changed the quote to call the exact helper with `unit`
instead of gross. In both T04 instances the helper kept nearest rounding,
stacked offers and removed the nonmember offer. Generic retry replaced
the propagated membership flag with false, while the witness retries
changed the helper argument from gross to unit price. Both preserved the
same helper and exact implementation dependency. They corrected some
isolated quote outcomes and regressed more than they corrected. The
[assessor](PINNED-PROVIDER-WORKFLOW-01/assess.py) derives those changes
from independent before-and-after outcomes and checks the actual
source-confirmed witness outputs against the submitted fields.

The raw quote and helper proofs, structural receipts and resource reads
remain separate. No live refusal resulted from a missing exact call
edge: wrong arguments or body computations can leave the same edge
present. Every case and route yielded a zero witness-minus-generic change
in independently accepted candidates. There were only three cases with
feedback exposure. The successful T03 variant offers no comparison of
how feedback repairs an initially defective held-out T03 candidate.

### Cost and observed resource use

| Case | Model-selected tokens per arm | Native forwards, generic / witness | Elapsed seconds per independently accepted edit (typed generic / typed witness / text generic / text witness) |
| --- | ---: | ---: | --- |
| Original T03 | 18 | 171 / 201 | Undefined for all arms |
| Held-out T03 | 8 | 99 / 99 | 5.451 / 3.967 / 3.834 / 3.393 |
| Original T04 | 30 | 270 / 308 | Undefined for all arms |
| Held-out T04 | 28 | 270 / 312 | Undefined for all arms |

Model-selected tokens count actual selected IDs under the decoder.
Native-forward positions count evaluated token positions, including
prompt and repair processing. The
[clock ledger](PINNED-PROVIDER-WORKFLOW-01/timing.json) separates each
model stage, the Toolchain calls and the independent native evaluator.
The [machine summary](PINNED-PROVIDER-WORKFLOW-01/summary.json) retains
individual denominators and comparisons. The cost numerator includes
all measured attempts and the native evaluator where reached. It excludes
setup and preflight. The single run used CPU 4 with uncontrolled
background load. These observations do not establish a timing rank
between transports.

![Measured wall time by case, route and feedback condition](PINNED-PROVIDER-WORKFLOW-01/cost.svg)

Each panel keeps one case separate. Bars add model, Toolchain and
independent native evaluation wall time for the actual workflow.


## Limitations and decision boundary

Fixed contract rendering and a finite field grammar isolate helper,
caller and feedback behavior on one checkpoint. A small convenience
set cannot estimate broad participant accuracy or label an intervention
as generally preferable. Each family has one held-out variant, so its
matched result is reported separately. The work does not pool T03 and
T04 or combine them numerically with the T01/T02 study. Full ordinary
starter evolution, freely authored implementations and contracts,
sealed independent comparison and external participant outcomes remain
outside this slice. The broader c2 and c3 criteria stay open.

## Draft impact and traceability

The [Stage 7 register](../../research-management/registry/stage-7.json)
and [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption)
track the broader experiment. These results add genuine live coverage
of the exact provider and caller endpoint with a separately executable
oracle. They make no Toolchain or language rule change.

## Reproduction and quality checks

Use CPython 3.12.14, GCC 14.2.0, Guidance 0.3.1, LLGuidance 1.5.0,
NumPy 2.5.5 and Matplotlib 3.10.8. Use the archived T04 qualification
server source `cb0d4a8fe10c58e0796f80296d5b7fb58d871dd8`, Boogie 3.5.5,
Z3 4.13.3-1 and rustc 1.85.1 with executable hashes pinned by the
protocol. Set `BOOGIE`, `Z3`, `PATH`, `DOTNET_ROOT` and the optional
runtime library path as in the pinned Toolchain fixture. See the
[pinned Guidance experiment](RT-01-GUIDANCE-PINNED-DEPENDENT.md)
for the exact offline checkpoint, tokenizer and native runner assets.

```sh
study=research/language-design/RT-01/PINNED-PROVIDER-WORKFLOW-01
out=$(mktemp -d)
for phase in controls evidence; do
  if [ "$phase" = controls ]; then set -- --controls-only; else set --; fi
  PYTHONHASHSEED=37 taskset -c "$RESEARCH_CPU" python3 -B "$study/run.py" \
    --assets "$MODEL_ASSETS" --server "$LLMLANG_SERVER" \
    --timing "$out/timing.json" "$@" > "$out/$phase.json" || exit 1
done
MPLCONFIGDIR="$out/mpl" python3 -B "$study/assess.py" "$out" --chart "$out/fresh.svg"
MPLCONFIGDIR="$out/mpl" python3 -B "$study/assess.py" "$study" --chart "$out/archived.svg" \
  | cmp - "$study/summary.json"
cmp "$out/archived.svg" "$study/cost.svg"
```

Compare categorical outputs and native token traces separately from
fresh clocks and build artifacts. Hosted figure rendering and separate
human review were not tested.
