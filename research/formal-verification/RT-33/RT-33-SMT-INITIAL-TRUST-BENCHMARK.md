# RT-33 initial trust map and pinned benchmark protocol

- **Study ID:** SMT-INITIAL-TRUST-BENCHMARK-01 · RT-33 · SMT-05/06
- **Status:** Evidence audit and protocol produced; measurement and integration review open
- **Outcome:** Supported for the archived routes and declared benchmark design
- **Decision status:** Existing ADR-083 architecture; no new production decision
- **Baseline:** `811e40aa23eb8edbde2bd33dfa9c0fbe201a02a5` on `work`
- **Evidence type:** Archived executable and proof receipts, current artifact audit and planned protocol
- **Updated:** 2026-12-19
- **Normative boundary:** Research scope only

[SMT-05 and SMT-06](../../../plan-smt.md#a-research-and-formalization) require a trust and dependency map and a reproducible, independently labelled benchmark protocol. This study maps exact artifacts for the already defined [initial capabilities](RT-33-SMT-INITIAL-CAPABILITIES.md) and assigns the existing [297-case cohort](RT-33-SMT-EXACT-COHORT.md) to replay roles. The [machine manifest](SMT-INITIAL-TRUST-BENCHMARK-01/manifest.json) pins receipts and runner sources, records which dependencies are declared, and specifies a future measurement run. The timings below are limits and planned counts.

## Criteria and current applicability

The study asks whether each initial evidence route can be attached to its exact executable and named trust assumptions, and whether the sample can be replayed under an explicitly bounded protocol without changing the checked queries. The table records the criteria for any future measurement before any timed run.

| Criterion | Falsifying observation | Result and scope | Exact evidence and independent check | Remaining work and current applicability |
| --- | --- | --- | --- | --- |
| TB-01 · Exact artifacts for six trust routes | A source or executable digest differs, or a verdict loses a required dependency. | Met for the six archived route classes and ten locally available executable bytes. | The [manifest](SMT-INITIAL-TRUST-BENCHMARK-01/manifest.json) and [audit](SMT-INITIAL-TRUST-BENCHMARK-01/evidence.json) resolve pinned receipt fields and directly rehash the local binaries. The paired Z3 observations expose two byte-distinct builds with the same version string. | Applies to the exact hashes and bound statements. Reaudit each changed source, compiler, runtime or loader profile before claiming executable qualification. |
| TB-02 · Independent root and explicit foreign trust | A route established only by solver verdict is classed as independently closed, or the Logos native axiom set can disappear from the route. | Met for the mapped research roles. CPC remains conditional, and twelve independent scalar roots and two selected Nanoda roots are identified separately. | The [proof dependency graph](RT-33-VCG-CHECKER-PDG.md) and [external kernel replay](RT-33-SMT-KERNEL-EXPORT-RECHECK.md) supply independent proof routes and a refused asserted checker report. The validator checks archived closure counts, axiom boundaries and external kernel dispositions without invoking either producer. | General Lean and Nanoda compiler/runtime qualification and full production source correspondence remain open. Apply the strict scope only to the named roots and exact compiled artifacts. |
| TB-03 · Exact benchmark rosters and roles | A changed case or wire digest keeps its original roster identity, or the swapped DIMACS fixture or synthetic Sudoku control enters the reference timing split. | Met for the six defined samples. Reconstructed reference roster totals 296 timing-eligible logical queries and 78 physical units per round; the independent public submission split adds three logical cases and six units. | The [frozen cohort](RT-33-SMT-EXACT-COHORT.md) and [public source replay](RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md) carry the original labels. The validator reconstructs roster hashes and checks each unchanged public input's Git blob, SHA-256 and license marker directly. | Applies to the pinned sources. A changed engine build or release selection requires a separately named sample and fresh comparisons. Released-library membership remains unverified. |
| TB-04 · Defined and reproducible measurement protocol | Instrumentation changes archived inputs, counts one bit-vector process as 256 timed processes, drops unsupported cases, or infers internal search time from a combined process. | Protocol specified. No timing or memory run was performed for this study. | The [manifest protocol](SMT-INITIAL-TRUST-BENCHMARK-01/manifest.json) and audit capture budgets, role counts, command recipe digests and output fields. Scope and physical-unit counts are recomputed independently. | When timing is needed, implement and confirm resource enforcement, run the pinned protocol and publish raw records. Current applicability is limited to the design of the run. |

The exact archived recipe and evidence inputs are the historical reproduction baseline. The current applicability review uses `caca483f3b6f4c827556fcd5c0e981ccb2e6c29e` and the handoff rules at `312c8a8b1b0215168c98b705489e516668e9e362`. The accepted architecture remains [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). Applicability rests on unchanged fixture identities, not on the date of a receipt or on a release version string.

## Trust and artifact map

A **trust root** is the implementation that checks the exact statement independently of its producer's search. A dependency is **observed** here when an archived receipt or a local binary check verifies its exact identity or reported behavior. The **declared trusted computing base**, or TCB, also covers mechanisms that carry source statements and executable results into the check. Declared dependencies can remain open or conditional even when a checked run is reproducible.

| Route | Exact observed evidence and independent root | Declared dependency or open binding |
| --- | --- | --- |
| External solver observation | The exact Z3 and cvc5 executables and command recipes are pinned per sample. The process study distinguishes an ordinary verdict, malformed output, a signalled process and a resource-limited unknown. A search result acquires additional evidence only at model or proof validation. [Scalar process controls](RT-33-NATIVE-VCG-PROCESS.md) | Capturing the exact solver input and response depends on the host process boundary. Complete loaded library, compiler and operating-system correspondence remains open for production artifact claims. |
| Ordered LRAT | CaDiCaL supplies the proof, while Lean 4.36.0 checks the typed CNF and action array with an audited conditional soundness theorem. The inventory pins the standard parser and checker source digests, independent theorem and bounded proof policy. [LRAT baseline](RT-33-LRAT-CHECKER-BASELINE.md) · [Signed DIMACS binding](RT-33-LLMLANG-LRAT-DIMACS.md) | The exact text decoder, its runtime correspondence and source-to-CNF lowering are separate trust obligations. The conditional Lean theorem is about the bound formula and proof action array. |
| Finite and scalar oracle statements | Exact scalar, four-bit and array statements have independent Lean kernel checks or separately replayed explicit models. The manifest pins the generated scalar theorem module, bit-vector module and array theory bytes. The reported standard axiom allowance is `Classical.choice`, `Quot.sound` and `propext`, with each proof receipt recording its actual subset. [Scalar replay](RT-33-NATIVE-VCG-INDEPENDENT.md) · [Bit-vector boundary](RT-33-TINY-BV-CHECKED-BOUNDARY.md) · [Array semantics](RT-33-SMT-ARRAY-FRAME.md) | The validated statement-to-fixture match and Lean toolchain are necessary inputs. General typed lowering and executable compiler/runtime correspondence remain open. |
| Affine certificate and second kernel | The affine rule and independent arithmetic root were exported from an exact `.olean` to Rust Nanoda 0.4.17. Both roots pass under the declared standard axioms. A matched root supplied by a checker-report axiom is refused. The manifest pins both binaries, exact compiled module and proof export hashes. [Rational rule](RT-33-LINEAR-CERTIFICATE-BINDING.md) · [Second-kernel replay](RT-33-SMT-KERNEL-EXPORT-RECHECK.md) | The exact exporter, fixture handoff, Nat and String extensions and second kernel executable are trusted for this observed replay. A reproducibly justified compiler chain and production LLMLang artifact mapping remain open. |
| CPC and Logos | Twenty-four exact CPC runtime checks are attached to twelve typed queries. The pinned Logos theorem's closure contains 2,118 native-computation axioms in addition to the standard three. Independent Lean 4.36 re-derivations close the twelve exact queries under their own policy. [CPC exports](RT-33-CPC-SCALAR-CLOSURE.md) · [Checker dependency graph](RT-33-VCG-CHECKER-PDG.md) | The foreign route retains the named native-computation premise. Logos parser, compiled checker module and its Lean 4.34 runtime are separate tracked identities. Its runtime verdict supplies conditional evidence. |
| Alethe and Carcara | Carcara 1.2.0 checks the exact proof and problem in the scoped Boolean fixture. Named-discharge evidence is checked independently when the fixture requires it. Lean and Nanoda check the matching mathematical statement. [Scoped Alethe replay](RT-33-SMT-ALETHE-SUBPROOF-SCOPE.md) | Alethe parser and rule runtime are declared trust dependencies on that route. A general Alethe-to-statement correspondence and Carcara binary qualification remain open. |

```mermaid
flowchart LR
  Query[Exact typed question and scope] --> Engine[External engine observation]
  Engine --> Artifact[Bound proof or model]
  Artifact --> Check[Route-specific parser and checker]
  Query --> Oracle[Independent Lean statement or finite oracle]
  Oracle --> Admission[Scoped checked judgement]
  Check --> Admission
  Trust[Declared runtime and axiom obligations] --> Admission
  Query --> Sample[Pinned benchmark roster]
  Sample --> Future[Planned measurement and separate control replay]
```

The graph separates the checked query and result from the proposed measurement run. A fully qualified production bootstrap needs independent justification of the remaining compilation and deployment edges. SMT-05 asks to map these edges and identify an independent root and open assumptions. This map supplies those research classifications without claiming a completed bootstrap.

The same Z3 version string identifies two distinct archived executable byte sequences. The frozen SMT samples pin SHA-256 beginning `c28f5598`; the public submission sample pins `3b5dbf33`. Both identify themselves as Z3 4.13.3. The pinned cvc5 digest is the same in those strata. The validator recomputes the executable digests from ten local archived tools, so a paired comparison must use each sample's actual binary fingerprint and command recipe. Version labels alone cannot identify the exact configuration.

## Measurement sample and split

The protocol references the frozen case ledger by digest and commits to each sample roster by hashing its ordered case identity and exact input digest pairs. The bit-vector roster additionally commits to the exact whole-stream digest. The manifest's positive performance-design stratum and its qualification controls have different roles. The public submission sample is reported separately.

| Sample | Logical cases in planned timing rows | Physical unit and engine coverage | Solver wall limit |
| --- | ---: | --- | ---: |
| Frozen DIMACS | 4 | Four individual formulas with CaDiCaL, including the ordinary SAT case. The fifth ledger case, `swapped`, is used only for evidence-binding qualification. | 15 s |
| Frozen scalar QF_LIA | 23 | One unchanged formula per subprocess with Z3 and cvc5. | 10 s |
| Frozen affine QF_LRA | 5 | One unchanged formula per subprocess with Z3 and cvc5. | 10 s |
| Frozen four-bit QF_BV | 256 | One physical process per engine for the complete ordered stream. Each scope retains its checked Boolean or arithmetic observations. | 15 s per stream |
| Frozen array QF_AX | 8 | One unchanged formula per subprocess with Z3 and cvc5. | 15 s |
| Public QF_LIA submissions | 3 | Three unchanged scripts from the same public Sudoku submission family, each with Z3 and cvc5. | 30 s |

Reference timing has 296 logical cases and 78 planned subprocess units per round across its engines. The two QF_BV engine runs each account for 256 logical cases. A subprocess duration is a whole-stream measurement for this profile. The public sample adds six planned units. Its exact Git revision, original file hashes and CC BY 4.0 markers are bound by the [public submission receipt](RT-33-SMT-LIB-SUBMISSIONS-SUDOKU.md). The historical release archive hosts were unavailable to that replay, so released-corpus membership and an independently sampled distribution remain open. The derived operand swap, prior process fault cases, exact incremental scope checks and malformed certificates belong to the qualification split. Their outcomes cannot inflate solver coverage or denominator counts.

## Measurement contract

Run one worker at a time. Use a fresh solver process for each formula or whole physical stream. Start with two untimed warmups and retain all seven measured rounds, alternating engine order between paired rounds. Preserve exact within-stream command order. Here cold means a new solver context and process; OS filesystem and page caches are recorded as host context. Compare the archived incremental sequence with matched cold replays in a separate report, preserving push/pop/reset commands and the whole-stream limit. Before timing, require the exact input, command, binary and evidence-profile checks. Record the default seed when the archived command leaves it implicit.

- Pin the runner revision, CPU and core binding, architecture, OS kernel, memory, frequency policy, relevant environment and exact executable and checker identities. Apply the per-unit solver deadline in the table, a 120-second checker/oracle stage deadline and a 1 GiB per-unit cgroup memory cap. Bound captured stdout and stderr together at 1 MiB. If enforcement is unavailable, report configuration blocked for the constrained run.
- Use a monotonic clock and retain separate source-generation, encoding, solver-process, evidence-decoding, evidence-checking and full-route times when the respective boundaries can be instrumented. Record search and proof/model generation separately only if independently instrumented inside the solver. Keep them null with a reason when the pinned binary exposes only a combined process result. Replayed inputs have no new generation cost to infer. Capture peak process-tree memory with a stated accounting method and record exact input, result and receipt byte sizes.
- Store every measurement and warmup as a raw record with the sample and unit identities, exact command, repetition, limit, fingerprint, status and evidence disposition. Aggregate only within the same profile, engine and comparable mode. Report completed-run medians with counts, retain all raw replicates, and show timeouts and other censored results separately. This preserves the differences among SAT, UNSAT, unknown, unsupported, timeout, resource exhaustion, cancellation, missing or invalid evidence, execution failure and configuration failure. Report checked model/proof rates, false admissions and refusals separately from solver verdicts. No timing data were generated for this checkpoint.

SMT-06 explicitly asks for reproducibility and a measurement protocol. Numeric performance, representative benchmark claims and comparisons on an official released archive require separate evidence. Similarly, a runnable modern veriT release and whole deployment compiler correspondence are outside these specific SMT-05/06 research deliverables. The existing [readiness map](RT-33-SMT-INITIAL-RESEARCH-READINESS.md) retains the wider decisions and gaps.

## Reproduction

The [validator](SMT-INITIAL-TRUST-BENCHMARK-01/check.py) reads and verifies 21 digest-pinned receipts and original recipe sources. It checks the six trust routes, sample rosters, public Git files and separate unmatched trust condition, and optionally rehashes the ten archived executables. It refuses three controlled manifest changes: an altered roster, the wrong Z3 executable with the same version string, and a reclassification of the conditional CPC route as independently closed. It imports no original runner and executes no search or timing runs. The [audit receipt](SMT-INITIAL-TRUST-BENCHMARK-01/evidence.json) includes the local binary rehashes from this workspace.

```sh
study=research/formal-verification/RT-33/SMT-INITIAL-TRUST-BENCHMARK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --tools "$ARCHIVED_TOOL_ROOT" \
    > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```

Both runs produced byte-identical receipts. The repository claim-cohort and quality-adjudication positional validators passed on their registered historical inputs. They check Git blob or citation inventories for those inputs. The study-specific audit supplies the checks above. The diagram was compared with the mapped evidence and benchmark stages. Hosted rendering was outside local validation.

| Quality gate | Local review |
| --- | --- |
| Q1 traceability | Pass for named receipts, sources, sample membership and exact tool hashes. |
| Q2 inspectable method | Pass for the artifact replay and benchmark design. The timing implementation remains unrun. |
| Q3 claim-level evidence | Pass for the observed artifact map and the explicit separation of declared dependencies and proposed timings. |
| Q4 falsifiers | Pass for the three rejected manifest edits, archived checker-report refusal and sample exclusion checks. |
| Q5 decision-safe conclusion | Pass for the scoped research conclusion. Production adoption and checklist adjudication remain open. |

The evidence replay uses an independent manifest validator against prior raw receipts and local bytes. It shares the archived definitions of the canonical cases and tool recipes. A separate integrator repeated validation with hash seed 103, including the ten local executable digests and three refusal controls, and matched the saved receipt. Review of the complete SMT-01–06 group remains open. Registry linking and project checklist adjudication are part of the parent handoff. No timing run, hosted diagram rendering or production compiler qualification was performed.
