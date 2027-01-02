# Six-transition countdown traces through the ordinary Toolchain

**Registry study ID** `vcg-08-paired-benchmark`
**Research item** RT-33 · VCG-08 control and termination family · `POB023-BOUNDED-TRACE-01`
**Status** Additional partial evidence for c3
**Historical baseline** `615f369de38f4919b191ffd00b6828c0b21e1a6b`
**Current applicability reviewed** `5577e0c48a5e8e492de86bff8e63c9fb9b42de6c`, with no relevant maintained server, Toolchain, library or benchmark input changes
**Outcome** Checked scalar steps, exact bounded native observations and an ordinary linked proof refusal
**Decision status** Exploratory, under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
**Evidence type** Ordinary Toolchain, O3 native tracing and independent finite Lean replay

## Question and scope

[POB-023 revision 1](cases/POB-023.json) asks whether a countdown from
each input 0 through 5 reaches zero in exactly that many transitions
and strictly decreases on every step. The mutation repeats state 1.
The benchmark observes at most six transitions. The result must
preserve the difference between completing at zero and finding a
nondecreasing step before the observation budget expires.

The [ordinary SPG countdown study](../RT-32/RT-32-PRODUCTION-SPG-COUNTDOWN.md)
paired a general finite-source decrement model with real authoring,
but required loop conformance blocked ordinary publication. This
study tests a bounded observational native route alongside an
independently verified scalar step. It keeps real attempts on a
linked monitor and a stronger failed scalar claim visible. The
[preregistration](POB023-BOUNDED-TRACE-01/preregister.json) records the
initial plan, the ordinary linked refusal and the inline fallback
before its first native measurement.

## Completion evidence

| c3 check | Expected outcome or falsifier | Observed result | Source-bound evidence and independent comparison | Limit |
| --- | --- | --- | --- | --- |
| Reference horizon and zero completion | For each initial state, observe the exact descending prefix, report zero completion and preserve the original step count. Padding the trace, skipping states or reporting a bound stop on a true zero falsifies the fixture. | The six-step inline monitor published through the unchanged ordinary gate and all six O3 traces equal the complete reference sequence. It completes after 0–5 steps, for 15 observed transitions in total. | [Inline body](POB023-BOUNDED-TRACE-01/inline-reference.body.json), [native observations and published snapshot](POB023-BOUNDED-TRACE-01/raw-37.json), [independent exact Lean/Python traces](POB023-BOUNDED-TRACE-01/Trace.lean). | Each case is a capped finite observation. No unbounded-loop judgment. |
| Stutter and bounded exhaustion | Inputs 1–5 must exhibit an actual 1→1 transition and still end at 1 after exactly six transitions. Input 0 must complete immediately. A set completion flag on any positive input or a causal attribution to a solver deadline falsifies the observation. | The separately admitted inline stutter monitor produces exactly these six traces. The five positive cases yield 30 transitions, including 20 observed 1→1 transitions. They contradict strict descent. The recorded nonzero bound exit supplies no completion after the horizon. | [Stutter inline body](POB023-BOUNDED-TRACE-01/inline-stutter.body.json), [second replay](POB023-BOUNDED-TRACE-01/raw-91.json), the independent directly constructed expected prefix and kernel replay. | The observer's transition cap is a runtime state counter. It is neither a prover budget nor a host timeout. |
| Exact scalar claim and source-enforced negative | The honest decrement and stutter relations should respectively verify. Attaching pure decrement to the same stutter source must lead to a concrete witness at input 1 and refusal under the unchanged gate. | Both honest local step body/public roles verified through Boogie. Supplying the pure decrement claim for the exact same stutter source resulted in `REJECTED`, with source-confirmed value 1 at input 1. Mandatory commit failed and the refused package was never built. | [Boogie inputs](POB023-BOUNDED-TRACE-01/captured/), [exact distinct contract identities and source witness](POB023-BOUNDED-TRACE-01/raw-37.json), [kernel counterexample](POB023-BOUNDED-TRACE-01/Trace.lean). | A one-step proof applies to its own body and precondition, not the iterative monitor. |
| Ordinary linked loop proof availability | Preserve and attempt the exact two monitor-to-step routes with their required preconditions. If a current route can check the loop-to-step precondition, the unsupported comparison must change. | Both explicit-safe linked monitors stored and resolved their exact scalar step. The ordinary scalar proofs verified, but both monitor callee-precondition rows were `UNSUPPORTED` and mandatory commits refused with no build. The report carries the exact `the source is outside the floating-point proof fragment` diagnostic on these I64 callers. | [Linked body](POB023-BOUNDED-TRACE-01/monitor.body.json), [resolved identities, failed roles and exact diagnostic](POB023-BOUNDED-TRACE-01/raw-91.json). | The diagnostic is the actual router message. It does not indicate a floating-point source computation. The separate successful observers inline their transition and have no checked loop obligations or claim. |

Per seed, five ordinary requests give two verified publications, one
rejected local assertion and two unsupported linked-monitor refusals.
There are 12 native traces, 12 persisted verification attempts
and three finite Lean theorems with no reported axioms. The
unbounded termination verdict and independently checked verifier fuel
outcome are outside the demonstrated scope. c3 remains open across
the complete required case roster and wider backends.

## Observable trace and independent comparison

For each transition, the inline observer appends the new state to an
integer in base eight. The final integer records that base-eight
array followed by a low nibble containing twice the executed step
count plus one if execution actually reached zero. The count recovers
the exact list length even when a leading state is zero. States and
step counts fit the declared small domain. Python extracts the
nibble, decodes the ordered states and derives the expected
reference trace by writing consecutive integers down to zero.
The stutter oracle writes the consecutive prefix down to one and
then appends as many copies of one as needed to observe exactly six
transitions. Lean computes a separate recursive fuel-bounded
semantics and kernel-checks agreement with both explicit trace
specifications. The ordinary artifact is compared in full for every
admitted input. The exact source and published snapshot are retained
in the [machine-readable replay](POB023-BOUNDED-TRACE-01/raw-37.json).

```mermaid
flowchart LR
  A["POB-023 inputs 0 through 5"] --> E["Independent expected full prefixes"]
  A --> P["Ordinary scalar step with its own exact contract"]
  P --> L["Linked monitor: required call precondition unsupported"]
  A --> T["Separate inline observer: explicit six-transition cap"]
  T --> N["Normal publication, O3 build and packed native trace"]
  E --> C["Compare states, transition count and zero-completion flag"]
  N --> C
  K["Lean bounded simulation"] --> C
```

For initial input `0`, both modes return `[0]` with zero steps.
For input `1`, the reference returns `[1,0]` after one step, while
the stutter observer returns seven copies of `1` including the
initial state, after six steps. For input `5`, the reference
returns `[5,4,3,2,1,0]` after five steps. The stutter observer
returns `[5,4,3,2,1,1,1]` after six, with its completion flag clear.
The last two transitions constitute directly observed strict
descent counterexamples.

The exact source-to-observation bridge here is a bounded native
replay through the ordinary parsed package. Lean's model makes a
separate checked statement, rather than authorizing native publication.
The scalar contract proof can reject a step counterexample without
having a supported backend obligation for a caller loop. The inline
monitor opts into no loop proof and does not replace either refused
linked scope. Earlier [POB-007 composition](POB-007-TRANSFER-COMPOSITION.md)
has a different matched optional Why3 comparison. This tranche uses
ordinary Boogie and detached Lean. No Why3 loop comparison or
distribution-level release test was run.

## Reproduction

Use the prepared Toolchain, Boogie and Z3 environment and pinned
Lean 4.36.0. The [runner](POB023-BOUNDED-TRACE-01/check.py)
checks the archived server hash and source/build-input correspondence
to `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. It captures
the exact generated Boogie bytes, resolves ordinary SPG and
attempts, checks mandatory commit outcomes and reads the exact
published native observations. The unqualified scalar source,
exact safe monitor types and their contract identities are retained
separately. The figure illustrates the evidence routes, and integer
traces remain in the raw ledgers instead of a performance plot.

```sh
probe=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB023-BOUNDED-TRACE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    --captured "$out/captured-$seed" > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
diff -r "$probe/captured" "$out/captured-37"
diff -r "$probe/captured" "$out/captured-91"
```

Use CPython 3.12.14, Linux x86-64, Rust 1.85.1, Boogie 3.5.5.0,
Z3 4.13.3, .NET 8.0.419 and Lean 4.36.0 at
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. Required source and
tool hashes are in the ledgers. No automated verification route
was altered. The finite corpus and source controls are development
fixtures.

## Quality review

| Gate | Scope assessment |
| --- | --- |
| Q1 · Traceability | Pass. The benchmark identity, bounded profile, implementation identities, negative claim, linked refusal and preregistered amendment are explicit. |
| Q2 · Inspectable method | Pass. Canonical source templates, exact generated Boogie inputs, Lean model, decoder and archived actual observations are replayable. |
| Q3 · Claim classification | Pass. Scalar proof, source-confirmed counterexample, runtime trace, finite kernel model and unsupported linked route retain distinct evidence scopes. |
| Q4 · Falsifiers | Pass for the scoped finite subjects. Generalized loop termination verification, alternate candidate source using a range generator, bounded proof-engine exhaustion, an external Why3 loop route, separate reviewer and rendered Mermaid were outside this study. |
| Q5 · Decision boundary | Pass for partial c3. The [verification plan](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) still requires broader matched generation, independent evidence admission, and deployment coverage. |
