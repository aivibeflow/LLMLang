# RT-33 paired state composition and verification phases

**Registry study ID:** `vcg-08-paired-benchmark`
**Research item:** VCG-08 c3 and c4 · VCG-COMPOSITION-PHASE-01
**Status:** Completed for the exact composition fixture
**Outcome:** Matched static consistency decisions, independently checked conflict evidence and an open solver-issued certificate gap
**Decision status:** No decision requested
**Baseline:** `4c68f734ce46ed8c4e7f8761e33cede5190d83d8`
**Evidence type:** Mixed executable and independently checked proof
**Normative boundary:** Exploratory only

## Question and scope

Do ordinary LLMLang verification and a legacy Boogie encoding agree on when a containing structure and its component can satisfy both invariants? The [mandatory suite](NATIVE-VCG-RESEARCH.md) includes composition. The [prior differential](RT-33-VCG-WHY3-DIFFERENTIAL.md) measured three scalar pairs, and the [previous phase study](RT-33-VCG-PHASE-BENCHMARK.md) covered scalar obligations. Composition uses a distinct production path and cache. The current benchmark measures that path and distinguishes a deferred obligation from a checked one.

## Hypotheses and alternatives

The fixture predicts that a compatible pair admits a model, opposing inequalities yield a conflict, and runtime deferral emits no joint static result. The full admitted domain can be checked independently by signs. A generic source translator for multiple rules and nested paths would cover more cases but introduce a new semantic translation outside this study.

## Prior art and sources

The production [composition evaluator](../../../draft/src/server/state_solver.rs) checks satisfiability and maps named solver premises back to rule origins. The [initial paired study](RT-33-NATIVE-VCG-PAIRED.md) captures the existing scalar legacy route, and the [certificate phase study](RT-33-VCG-CERTIFICATE-PHASE.md) distinguishes checker acceptance from solver output. The exact composition adapter reuses that distinction for a state job.

The component declares `amount ≥ 0` on a signed I64 field. The enclosing structure reaches the same field through the exact parent or embedded path `part.amount`. Its static predicate is either `part.amount ≥ 0` or `part.amount < 0`. The runtime-mode control uses the second predicate with deferred enforcement. Because both predicates compare against zero, the independent oracle partitions all I64 into negative, zero and positive values. It evaluates both interior signs, the boundary and both extrema. Zero witnesses consistency when both invariants require nonnegativity. The opposing inequalities exclude every class.

```mermaid
flowchart LR
    D[Exact authored invariants and component pin] --> N[Ordinary MCP state composition]
    D --> B[Separate Boogie feasibility adapter]
    N --> W[Captured joint query and rule origins]
    N --> M[SAT model, UNSAT core, or runtime deferral]
    B --> X[Assertion failure means feasible]
    W --> C[cvc5 proof export]
    W --> A[Independent arithmetic contradiction]
    C --> K[Carcara checks completeness]
    A --> K
    M --> O[Compare with I64 sign partition]
    X --> O
```

Native verification checks for a model of the conjunction. The legacy adapter directly encodes the authored predicates and bounds as preconditions of a Boogie procedure with a false postcondition. A proved postcondition corresponds to inconsistent preconditions. A failed postcondition corresponds to consistent preconditions. Both decision routes use Z3. The adapter tests the same mathematical condition and leaves LLMLang's legacy source translation outside scope. A separate cvc5 replay and Carcara checks address conflict evidence.

## Completion criteria and evidence

| Criterion | Preregistered check and falsifier | Observation and independent check | Remaining work |
| --- | --- | --- | --- |
| c3 matched required families | Cross two paths with compatible and conflicting static inputs, plus explicit deferral. A mismatched decision, wrong origin or disguised omission falsifies the cohort claim. | Four matched static decisions per run with two witness rows and two conflict diagnoses. One deliberate omission in each route per run. Zero unexpected omissions, unsupported static cases, disagreements or false decisions. The [case checker](VCG-COMPOSITION-PHASE-01/benchmark.py) verifies the reported rows, sign partition and wire predicates. | c3 remains open for coverage of other composition profiles, termination, missing obligations, evidence admission, incremental edits and deployment. Why3 state composition remains unmeasured. |
| c4 matched phases | Compare first requests and identical repeats, describing each boundary and unavailable phase explicitly. A mislabeled cache hit or overlap charged twice falsifies the timing claim. | The [raw journal and samples](VCG-COMPOSITION-PHASE-01/timings-37.json) establish the phases below. The [separate diagnostic lane](VCG-COMPOSITION-PHASE-01/direct-proof.json) independently checks the two conflict formulas. | c4 remains open for native encoding, native certificate admission for this family, internal Boogie phase partition and matched warm checker behavior. |

The [original protocol](VCG-COMPOSITION-PHASE-01/protocol.json) fixed the sample plan, seed pair, scope and falsifiers before measurement.

## Results and cache behavior

| Input per run | Ordinary MCP | Named Boogie obligation | Identical native repeat |
| --- | --- | --- | --- |
| Parent, compatible | Joint `VERIFIED` with witness | Failed postcondition, consistent | Three reused rows, zero solver calls |
| Parent, conflicting | Joint `REJECTED` with both rule origins | Verified obligation, inconsistent | Two reused rows, one solver call |
| Embedded, compatible | Joint `VERIFIED` with witness | Failed postcondition, consistent | Three reused rows, zero solver calls |
| Embedded, conflicting | Joint `REJECTED` with both rule origins | Verified obligation, inconsistent | Two reused rows, one solver call |
| Embedded, runtime-deferred | One `DEFERRED` individual row and no joint row | Excluded by adapter, no joint claim | One reused row, zero solver calls |

The two individual invariants are satisfiable even when their conjunction is inconsistent. The static cold requests issued three Z3 calls each. The deferred cold request issued one. Exact structure, contract and rule pins distinguish root and component provenance even where two arithmetic queries coincide. The [seed-91 run](VCG-COMPOSITION-PHASE-01/timings-91.json) reproduced the [seed-37](VCG-COMPOSITION-PHASE-01/timings-37.json) decisions, identities, diagnostics and selected formula terms. Supervisory timeout values may vary. The test establishes consistency without testing invariant preservation by a function body.

## Timing and memory boundaries

Cold means the first verification in a fresh memory daemon after authoring the fixture. Warm means the immediately repeated request against the exact same daemon and workspace. No OS cache flush was used. Each Boogie command starts a new process, including on repeat. This exposes repeated process startup under the same input without enabling a Boogie proof cache.

![Minima, medians and maxima of elapsed command time for four inputs](VCG-COMPOSITION-PHASE-01/latency.svg)

At seed 37, median native request latency was 525.12 ms cold and 18.26 ms on repeat. Fresh Boogie process medians were 845.34 ms on first input and 995.49 ms on repeat. Each bar has four samples and the chart shows observed ranges on one executor. The native RPC and Boogie CLI have different setup and verification responsibilities, so these times do not rank the architectures.

| Instrument at seed 37 | Boundary and observed range |
| --- | --- |
| Native generation | The production journal records whole-workspace generation at 32.87–61.49 ms and composition job generation at 0.073–0.130 ms on four cold static cases. Neither event was emitted on repeat. |
| Native encoding | A separate diagnostic replay archives the actual joint query blocks at 350–351 bytes including transport. Native encoding has no isolated instrumentation. |
| Native solving | Summed Z3 request and response intervals include pipe and protocol time. The four cold static requests spent 27.63–77.01 ms in these intervals. The two conflicting repeats spent 4.29–4.35 ms each on one call. Compatible repeats made no solver calls. Model and core retrieval occur outside the specific timer. |
| Native peak RSS | The four daemon lifetime `VmHWM` snapshots were 30,592–31,444 KiB after cold and 30,704–31,492 KiB after repeat. They exclude separate solver processes. |
| Legacy generation and encoding | Python adapter predicate derivation took 8.93–14.93 μs and Boogie serialization took 8.86–11.95 μs across four samples per phase. File sizes were 178–179 bytes. Boogie's internal generation, encoding and solving share the CLI boundary. |
| Legacy peak RSS | Linux `wait4` for the launched Boogie command reported 63,676–65,292 KiB over eight observations. This is no simultaneous total across the command and its solver process. |
| Independent receipt checking | Five runs took 23.67–1,047.88 μs to check receipt correspondence and apply the finite oracle. Separate certificate timing is below. |

Spans can overlap or nest inside the full request. A separate unmeasured Z3 launch wrapper copies bytes to the wire archive and its reported composition rows are checked against the unwrapped run. It has no role in measuring cache behavior.

## Independent conflict checks

The [cvc5 replay protocol](VCG-COMPOSITION-PHASE-01/certificate-protocol.json) preserves both conflict query origins. They have one distinct 231-byte normalized arithmetic formula. Each cvc5 solve returned UNSAT and each proof-export command produced a 523-byte proof. Both had an untranslated rewrite hole and Carcara reported `holey`. Both emitted proofs were refused against the corresponding consistent problem. The [solver-issued archive](VCG-COMPOSITION-PHASE-01/certificates.json) includes separate solve, proof-export and checker measurements.

The [follow-up protocol](VCG-COMPOSITION-PHASE-01/direct-proof-protocol.json) tests separately assembled certificates against each exact normalized conflict query. Unit coefficients combine the opposed inequalities and resolution discharges both named premises. Carcara accepted both 309-byte proofs and rejected both changed-query and both changed-proof controls. The two fresh valid checks took 3.54–4.65 ms at 3,872 KiB peak each under `wait4`. Assembly took 4.82–6.45 μs. The checker time includes startup and parsing. This closes the contradiction for one arithmetic formula with two exact source origins. The certificates are diagnostic artifacts outside the ordinary admission path. [Raw independent checks](VCG-COMPOSITION-PHASE-01/direct-proof.json)

## Reproduction

**Fixture:** The maintained [composition target](../../../draft/build/server/tests/state_composition_target.py) provides the invariant construction. Exact authoring operations and structural identities are in the timing records.
**Tool versions:** CPython 3.12.14, LLMLang server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Z3 4.13.3, Boogie 3.5.5, cvc5 1.4.2 and Carcara 1.2.0 on Linux x86-64. Tool and fixture digests are in the records. The loaded `libz3.so.4` resolves to SHA-256 `e26d720018b47bf8551eaadb9570c828ae96c9898a46463d05c924ab30948795`. The [measurement helper](PROOF-CACHE-BENCHMARK-01/measure.c) uses Linux `wait4`.
**Expected output:** Both timing files pass the same semantic audit and reproduce the chart from seed 37. Solver-issued proof checks remain holey on the pinned tools and independent proofs are valid with all specified controls refused. New durations will vary.

From the pinned checkout with the study files, set the named paths to the prepared tools and make the Z3 library and Boogie .NET host visible to their existing launchers.

```sh
study=research/formal-verification/RT-33/VCG-COMPOSITION-PHASE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/benchmark.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$BOOGIE" "$out/timings-$seed.json"
done
python3 -B "$study/analyze.py" "$out/timings-37.json" --compare "$out/timings-91.json"
python3 -B "$study/analyze.py" "$study/timings-37.json" --svg "$out/latency.svg"
cmp "$study/latency.svg" "$out/latency.svg"
python3 -B "$study/certificates.py" "$study/timings-37.json" "$out/certificates.json" --root "$PWD" --cvc5 "$CVC5" --carcara "$CARCARA"
python3 -B "$study/direct_proof.py" "$out/certificates.json" "$out/direct-proof.json" --root "$PWD" --carcara "$CARCARA"
```

The chart was exported in Inkscape and visually checked locally. The Mermaid text was checked against the measured routes. Hosted rendering and external review remain pending.

## Limitations

The sign oracle applies to comparison against zero over the declared I64 field. Shared Z3 and a single executor limit independence of the timing and verdict comparisons. Independent certificate checking covers one contradictory arithmetic formula with two source origins. Instrumented process peaks belong to different measurement boundaries and give no combined daemon-plus-solver peak.

## Draft impact and decision boundary

Coverage applies to the five exact inputs and available instrumented boundaries. Remaining work includes matched coverage of the other required families, live certificate integration and matched solver-internal phase and memory instrumentation. Existing verification gates and the architecture in [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) remain in force.
