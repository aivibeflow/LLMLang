# Stage-separated scalar verification and exact reuse

**Registry study ID** `vcg-08-paired-benchmark`
**Research item** RT-33 · VCG-08 · `VCG-PHASE-BENCHMARK-01`
**Status** Additional partial evidence for c4
**Historical baseline** `e279317eaba866ceb51f742d388fceec832a7ef7`
**Current applicability reviewed** `b0ae39a1fa128ba60835521341728a0e5a5d2086`, with no changes to the measured sources or generator and archive inputs
**Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
**Evidence type** Fixed paired measurements, machine-checked proof or witness, and a bounded local reuse control

## Question and profile

The [initial paired scalar comparison](RT-33-VCG-WHY3-DIFFERENTIAL.md)
measured entire Boogie, Why3 and direct SMT commands. The
[proof-cache benchmark](RT-33-PROOF-CACHE-BENCHMARK-2026-11-25.md)
measured solver, certificate checking and reuse of small preselected
requests. This experiment asks how much wall time and process peak
RSS the separately executable generation, encoding, solve, proof-assembly
and proof-replay stages take on genuine stored scalar verification
subjects, followed by an exact local reuse path.

The matched cases use an archived I64 input interval ending at maximum
I64 minus one, and source bodies adding one and adding two. The
[cold VCG and proof artifact archive](VCG-REGENERATION-CACHE-01/evidence.json)
pins both source subjects, path replays and exact obligations. This
experiment asks whether any admitted input overflows. The reference
cannot overflow on the interval. The fault has exactly one witness,
9,223,372,036,854,775,806. The independent check computes the endpoint
bound for the reference and replays the cvc5 model against I64
addition for the fault. Separate Lean proof artifacts check the exact
encoded reference refutation and the exact faulty-source witness.

The [preregistration](VCG-PHASE-BENCHMARK-01/preregister.json) fixes the
subjects, input identities, cap, solver seed, paired order, warmups,
time scopes and falsifiers. Each cold run actually generates and
encodes the query anew. Warm runs re-admit a checked local receipt from
the matched cold run. No filesystem or OS page cache was flushed.

## Measurement boundaries

```mermaid
flowchart LR
    A["Exact stored scalar subject"] --> G["Lean symbolic path generation"]
    G --> E["Typed SMT-LIB encoding"]
    E --> S["cvc5 status and optional model"]
    S --> P["Assemble matching independent Lean theorem or witness"]
    P --> K["Replay and check with Lean"]
    K --> W["Store exact local receipt"]
    W --> R["Warm: check request scope and artifact integrity"]
```

Each named phase is one fresh command. The order is sequential and the
measured phases are disjoint. The total launches a separate pipeline
orchestrator and includes phase launch costs, file handling, receipt
publication and intervening overhead. Module compilation for the
pinned generator and compilation of the existing C timing helper are
one-time setup outside the samples. The output retains those module
setup costs separately. Wall time is elapsed command time and includes
process startup. Linux `wait4` records command peak RSS for each
phase and for the pipeline command, including waited descendants as
accounted by the kernel. It measures a high-water mark, with no
summing of contemporaneous process RSS or conversion into allocation
counts. A phase skipped by the warm route has no measured sample.

The proof-assembly command validates the exact query binding and
reconstructs the fixed theorem or witness. The Lean replay measures
elaboration, tactic evaluation and kernel checking together.
cvc5 is the solving and SAT-model-producing command. The independent
Lean artifact is tied to the same exact request. The experiment
measures independent proof replay for scoped evidence. The cvc5
invocation emits a status and, when satisfiable, a model. A
separate cvc5-issued certificate replay would be another phase. The local warm
cache trusts its previous run, checks immutable query and proof
digests and rejects stale authority. Its scope is one isolated research receipt store with sequential access.

## Criteria, evidence and limitations

| Criterion | Falsifier | Observed evidence / independent check | Disposition |
| --- | --- | --- | --- |
| c4 · Same source and query bytes in the matched pairs | Any cold encoded wire or independent proof differs from the prior exact archive, the solver disagrees with the finite oracle, or a warm record changes the checked outcome. | Both 217-byte wires matched their archived request digests in every cold run. cvc5 returned UNSAT for the reference and the unique SAT input for the fault. Independent Lean replay accepted the exact historical refutation and witness bytes. Warm receipt projections agreed with their matched cold runs. [Raw samples](VCG-PHASE-BENCHMARK-01/raw.json) · [Pinned source archive](VCG-REGENERATION-CACHE-01/evidence.json) | Matched for exact admitted overflow. Narrow results do not generalize to complete source conformance or other obligation families. |
| c4 · Stage wall time and peak RSS | Missing stage records, an apparent warm solve, or summed disjoint phase time greater than the measured outer duration. | Every cold pipeline has five timed commands. Each warm pipeline has exactly one measured lookup. The analysis checks all elapsed inequalities, pair counts and time/RSS summaries. [Runner](VCG-PHASE-BENCHMARK-01/benchmark.py) · [Measurement helper](PROOF-CACHE-BENCHMARK-01/measure.c) · [Summary](VCG-PHASE-BENCHMARK-01/summary.json) | Scoped phase timing complete; c4 remains open across the required workload and actual production evidence routes. |
| c4 · Artifact sizes and diagnostic-preserving reuse | A false cache hit on a stale subject or corrupt proof, or a different evidence class after a hit. | 0 of 16 cold pipelines hit; 16 of 16 warm pipelines hit. The stale authority and corrupted proof controls were refused. Raw diagnostics preserve the cvc5 model and Lean axiom reports alongside the exact proof and wire digests. [Analysis and chart](VCG-PHASE-BENCHMARK-01/analyze.py) · [Raw outcomes](VCG-PHASE-BENCHMARK-01/raw.json) | The in-scope local cache behavior is covered. No live cache, concurrently shared store, solver session reuse or production admissibility result follows. |
| c3 · Broader required families and comparative routes | A result on the local pair is reported as if it covered composition, termination, omissions, deployment and external routes. | This sample extends measurement depth for two previous scalar subjects. The original paired comparison remains the Boogie and Why3 reference. | c3 remains open. Remaining matched profile and deployment measurements are outside this fixture. |

## Results

| Mode and phase | Reference ms | +2 fault ms | Reference peak KiB | +2 fault peak KiB |
| --- | ---: | ---: | ---: | ---: |
| Cold · generation | 386.29 | 367.11 | 755,452 | 755,682 |
| Cold · encoding | 140.51 | 129.21 | 16,256 | 16,256 |
| Cold · solving | 6.47 | 6.03 | 18,488 | 18,616 |
| Cold · proof assembly | 61.84 | 62.00 | 14,336 | 14,400 |
| Cold · Lean replay | 398.90 | 385.05 | 739,310 | 737,146 |
| Cold · entire pipeline | 1,064.71 | 1,036.79 | 755,452 | 755,682 |
| Warm · exact receipt lookup | 53.09 | 52.91 | 12,544 | 12,544 |
| Warm · entire pipeline | 112.33 | 135.55 | 12,544 | 12,544 |

All table entries are medians. The 16 cold and 16 warm pipeline
records use the same subjects and matched receipt authority within
each independent pair. The paired cold-to-warm total time ratios
had medians 9.79 and 7.50,
with observed ranges 5.90–12.90 and 4.39–10.33 for reference and fault.
Both emitted path streams are 271 bytes and both SMT-LIB files
are 217 bytes. Reference and fault Lean sources are 357 and 348
bytes, and their local receipt files are 783 and 779 bytes.
The large Lean command RSS is a process high-water observation
that includes imported runtime state. It is not attributable
solely to a 217-byte query.

![Median and observed range of wall time for each measured stage and the total, split by mode and subject](VCG-PHASE-BENCHMARK-01/elapsed.svg)

The figure shows command-wall-clock medians and observed min–max ranges
on a logarithmic scale. Each mode and subject has eight recorded
observations. A point for the whole command is measured directly.
Medians across stages are not added to obtain it. The sample contains
32 measured pipelines with 16 exact cold/warm pairs and two unrecorded
warmup pairs. These local observations state no general performance
ordering. Existing Boogie and Why3 samples have different start and end
boundaries.

## Reproduction

Run from a checkout with the pinned existing Lean and cvc5 binaries.
The runner pins the lowest logical CPU available to it, records
tool and source hashes, compiles the existing benchmark timer, and
uses fixed cvc5 options with a five-second per-query solver cap.
CPython 3.12.14, Linux 6.18.64, GCC 14.2.0, Lean 4.36.0 at
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` and cvc5 1.4.2 at
`282d5e0` supplied the measured environment. Pinning controls
placement within the shared Intel Xeon Platinum 8370C host and
cannot make the cores exclusively available. Matplotlib 3.10.8
regenerates the statistical figure.

```sh
probe=research/formal-verification/RT-33/VCG-PHASE-BENCHMARK-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$probe/benchmark.py" "$PWD" "$LEAN" "$CVC5" > "$out/raw.json"
MPLCONFIGDIR="$out/mpl" XDG_CACHE_HOME="$out/cache" python3 -B "$probe/analyze.py" \
  "$out/raw.json" "$probe/preregister.json" "$out/summary.json" "$out/elapsed.svg"
```

An exploratory run checked the setup. The retained run uses the same
parameters and includes explicit runner and protocol digests. The
exploratory sample was not pooled.

Use the archived `raw.json` as the first analysis input to regenerate
the published summary and figure. Timing a new execution produces a
new sample. The [raw data](VCG-PHASE-BENCHMARK-01/raw.json) preserve
the exact recorded phase boundaries, tool and source identities,
solver and checker diagnostics and artifact sizes.

## Quality review and boundary

| Gate | Result |
| --- | --- |
| Q1 · Traceability | Pass. Pinned archived subject, exact wire and proof identity, criterion and preregistered timing route are inspectable. |
| Q2 · Inspectable method | Pass. Actual CLI timing and Linux RSS use the pinned existing helper, and raw data and chart code expose the timing and pairing. The chart was rendered and visually inspected in Inkscape. |
| Q3 · Evidence classification | Pass. Raw solver result, independently checked proof or witness, exact local receipt and elapsed/RSS observations have distinct meanings. |
| Q4 · Falsifiers | Pass for scoped matched outcomes and cache mutation controls. Independent checking of a solver-issued certificate, a clean deployment, actual managed-adapter stage timing and the broader case families remain unrun. |
| Q5 · Boundary | Pass for the partial disposition. The [VCG-08 plan](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) still requires broader matched coverage and comparable actual certificate-admission and deployment measurements. |
