# RT-33 — Phase timing with solver-issued certificates

- **Registry study ID** `vcg-08-paired-benchmark`, criterion c4
- **Experiment** VCG-CERTIFICATE-PHASE-01
- **Baseline and applicability reviewed** `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`
- **Status** Scoped timing evidence. The wider criterion remains open.
- **Decision boundary** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
- **Evidence type** Archived source/native observations, independent certificate checking and measured executions.

## Question and prior measurements

Can the matched timing benchmark measure an actual solver-produced
certificate check as a separate phase, paired with precisely scoped warm
reuse? Recomputing the [earlier phase benchmark](RT-33-VCG-PHASE-BENCHMARK.md)
from its raw data reproduces 32 pipelines. Its independent Lean phase
checks source-level theorems and receives no solver-issued proof from the
measured SMT phase. The [proof-cache benchmark](RT-33-PROOF-CACHE-BENCHMARK-2026-11-25.md)
separately records 330 measured checks in 693 rows after selecting exact
cache queries. Its timings begin with prepared queries. The datasets have
different subjects and phase boundaries.

The [preregistered follow-up](VCG-CERTIFICATE-PHASE-01/preregister.json)
uses two exact source points from the [published POB-039 comparison](../PROOF-OBLIGATION-BENCHMARK/POB-039-FINITE-JOINT-DISTRIBUTION.md).
Both pinned O3 receipts observe the identity-table result 3 at input 3
and the decision-table result 1 at input 1. A separate source reader
recognizes just those two scalar body forms and evaluates the selected
input. A typed point records the observed and required result. The
wire fixes the concrete result and asserts the negation of the required
result. The checker must validate that contradiction on the exact wire.
The syntax and values come from this limited point projection. The
ordinary Toolchain's whole-source proof remains separate.

## Criterion and controls

| Check | Falsifying observation | Observed result and independent check | Remaining scope |
| --- | --- | --- | --- |
| c4 · Measure scope-matched generation, encoding, solve/export, extraction, certificate checking, total and reuse. | Missing phase, wrong observed value, unmatched evidence, or refusal to check either positive certificate. | Twelve fresh and twelve warm pipelines completed across two points. Both exact proofs check valid. All twelve warm lookups bind to their own fresh receipt. [Raw observations](VCG-CERTIFICATE-PHASE-01/raw.json) · [Summary](VCG-CERTIFICATE-PHASE-01/summary.json) | Full obligations from the maintained generator and the wider comparison families. Search and cvc5 proof export share one process invocation. |
| c4 · Distinguish checking from solver output and bind evidence to its exact query. | Receipt admits a hole, swapped certificate, changed scope, or changed proof bytes. | The unchanged prior overflow wire returns UNSAT with a 5,207-byte certificate. Carcara returns `holey` at exit zero, so the fixture marks it ineligible for a checked receipt. The swapped proof returns `invalid`. The lookup refuses changed scope and damaged bytes. [Exact evidence pairs](VCG-CERTIFICATE-PHASE-01/archived/) · [Controls](VCG-CERTIFICATE-PHASE-01/raw.json) | The prior full-domain obligation still needs closed evidence. |

~~~mermaid
flowchart LR
    A["Exact stored source and selected native observation"] --> B["Typed point generation"]
    B --> C["Encode bounded equality and its falsifier"]
    C --> D["cvc5 search and Alethe export"]
    D --> E["Extract exact proof bytes"]
    E --> F["Carcara checks proof against exact wire"]
    F -->|valid| G["Store checked receipt in private cache"]
    F -->|holey or invalid| R["Withhold checked receipt"]
    G --> H["Warm exact-scope lookup"]
~~~

The diagram follows the measured fresh path and the later cache lookup.
The timed commands start separate processes. Total includes the enclosing
pipeline, file writes and receipt publication. The Linux `wait4` peak RSS
is per measured command and its accounted descendants. The experiment
does not sum those peaks or estimate simultaneous memory use.

## Measurements

Six blocks per point alternate subject order and use a new private cache
per cold/warm pair. The first pair per point is discarded. Warm access
reuses the checked receipt from the paired cold run and starts no solver
or checker. CPU affinity uses the lowest allowed CPU, CPU 0 in the
archived run. The OS page cache was not flushed. Timings are elapsed
milliseconds. Entries show the median and the observed minimum and
maximum in brackets. These ranges describe six samples per cell.

| Phase | Identity point, ms | Decision point, ms | Median peak RSS, KiB |
| --- | ---: | ---: | ---: |
| Cold generation | 52.53 [50.65, 66.44] | 54.30 [49.97, 70.29] | 12,544 |
| Cold encoding | 54.40 [48.75, 57.50] | 54.12 [52.85, 77.41] | 12,544 |
| Cold solve and export | 6.42 [6.22, 7.51] | 6.58 [6.20, 10.13] | 19,384 |
| Cold proof extraction | 53.20 [48.02, 55.16] | 62.70 [52.49, 130.03] | 12,544 |
| Cold certificate check | 2.35 [2.01, 3.50] | 2.79 [2.15, 6.78] | 3,872 |
| Cold total | 234.66 [230.57, 406.32] | 250.77 [233.11, 406.71] | 19,384 |
| Warm lookup | 53.81 [51.61, 59.99] | 54.14 [52.10, 116.38] | 12,544 |
| Warm total | 110.79 [104.55, 115.02] | 109.86 [106.19, 206.18] | 12,544 |

![Observed elapsed ranges and medians for both points](VCG-CERTIFICATE-PHASE-01/phase-ranges.svg)

The chart shows the observed ranges and medians by phase on a common
millisecond scale. Marker shape distinguishes the two source points.
Process launch and Python input handling contribute to measured phase
costs. The two exact wires each occupy 115 bytes and their extracted
proofs each occupy 148 bytes. Each cached receipt occupies 504 bytes.
The recorded scratch files occupied 68,644 bytes. The experiment
offers no estimate of performance on larger proofs.

## Reproduction and limitations

The [runner](VCG-CERTIFICATE-PHASE-01/check.py) pins the prior corpus sources,
raw measurements and exact stored point inputs. The [summary tool](VCG-CERTIFICATE-PHASE-01/summarize.py)
matches every row to its paired certificate and checks digests for the
archived query/proof artifacts. The [chart script](VCG-CERTIFICATE-PHASE-01/chart.py)
takes that summary as its data source.

The measured environment uses Linux 6.18.64 x86-64, CPython 3.12.14,
cvc5 1.4.2 at `282d5e0` and Carcara 1.2.0. The runner compiles the pinned
C11 timer with `cc -std=c11 -O2`. Binary digests, exact solver options and
timings are recorded in the plan and raw receipt. The experimental trust
boundary includes the fixed source reader, expected-value comparison,
wire encoder and binding code, Carcara, and the host process and filesystem.
A fresh run reproduced exact wire and proof bytes and all verdict,
refusal and cache outcomes. Timings may vary.

~~~sh
study=research/formal-verification/RT-33/VCG-CERTIFICATE-PHASE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$study/check.py" "$PWD" "$CVC5" "$CARCARA" > "$out/raw.json"
python3 -B "$study/summarize.py" "$out/raw.json" "$out/summary.json" \
  --archive "$out/archived" --checkout "$PWD" --cvc5 "$CVC5"
diff -r "$study/archived" "$out/archived"

python3 -B "$study/summarize.py" "$study/raw.json" "$out/historical-summary.json"
cmp "$study/summary.json" "$out/historical-summary.json"
python3 -B "$study/chart.py" "$out/historical-summary.json" "$out/phase-ranges.svg"
cmp "$study/phase-ranges.svg" "$out/phase-ranges.svg"
~~~

This extends [PLAN §2.7](../../../PLAN.md#27-native-verification-ir-and-certified-vcg)
and the [Stage 2 criterion](../../research-management/registry/stage-2.json).
A full c4 comparison still needs maintained generator and solver inputs
across the required families, separated solver search and proof export
where supported, and closure rates and costs for actual full obligations.
The full overflow wire gives a concrete first case. Re-run it under an
independently checkable route and record whether its unsupported proof
step closes and which costs change. The existing architecture decisions
and required verification gate govern the study. Q1–Q4 are supported
within the declared fixture by the pinned source comparison, raw timings,
separate checker and refusal controls. Q5 preserves the decision and
coverage boundaries. XML structure and chart counts were checked
locally. Hosted diagram rendering and separate human review remain pending.
