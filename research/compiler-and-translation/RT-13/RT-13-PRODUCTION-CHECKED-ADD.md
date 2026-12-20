# RT-13 production checked-add optimization and visibility of ordered effects

**Study ID:** `RT13-PRODUCTION-CHECKED-ADD-01`

**Registry criterion:** [`optimization-preservation/c2`](../../research-management/registry/stage-2.json)

**Status:** Completed for the finite production source-to-ELF replay and the abstract observation boundary. The independent end-to-end native proof and hosted CI requirement remain open.

**Baseline:** `3970ac7ac8e7a0e2df70bf5278aca3b5629460a8`

**Evidence type:** Executable and mechanized model

**Decision status:** No production optimization, verification or CI policy change.

## Problem and hypotheses

The [previous symbolic checked-add proof](RT-13-LLVM-CHECKED-ADD-SYMBOLIC-2026-11-25.md) discharges exact LLVM predicate claims under a returning callback that does not access the output slot. It begins at a restricted LLVM path model. It does not bind a stored production LLMLang semantic program graph (SPG) and a generated Rust or linked machine artifact to that proof. This study exercises an ordinary Toolchain-authored SPG source at O0 and O3 on the [same checked-add case population](RT-13-SHARED-JIT-CONFORMANCE-2026-11-25.md). It also asks whether an observer that may read the output slot during a callback can distinguish a store moved across that callback.

The hypotheses are exact agreement on the reference inputs for the preserving source at both optimization levels, retention of the previous three policy-specific mutation distinctions, and a new distinction when the callback reads the slot. A mismatching graph binding before compilation, native observation, or missed model-level distinction would falsify the corresponding claim.

## Completion criteria

The [preregistered cases, policies and falsifiers](PRODUCTION-CHECKED-ADD-01/criteria.json) fix one Linux x86-64 ABI, two normal optimization settings, five source variants and the inherited input family.

| Check | Evidence | Boundary |
| --- | --- | --- |
| Original source, stored graph and optimized executable | The exact source body, interface, implementation, C export, generated adapter and linked symbol are bound in the receipt for each variant. | Ordinary prepared MCP Toolchain and Rust-to-ELF backend. |
| Same executable cases and effect-changing controls | Two isolated roots each checked 45,960 complete native cases. O0 and O3 agree on every full observation, including the callback slot reads. | Finite corpus, one function family and exact declared ABI. |
| Independent proof at the observation boundary | Lean proves that moving the store early preserves the earlier abstract projection and changes callback visibility when the value differs. The historical exact no-native-reflection proof also replayed locally. | Model theorem and historical LLVM predicate proof, with neither theorem asserting general correspondence of the new ELF. |
| Replay and CI | The existing optimization CI script reproduced its four checked ledgers locally. The exact historical hosted record is preserved. | Neither the existing workflow nor its archived hosted run checks the new SPG-to-ELF path. |

## Prior art and alternatives

The archived [Lean/LRAT route](RT-13-LLVM-CHECKED-ADD-LEAN-2026-11-25.md) and its symbolic successor prove exact queries from a particular direct LLVM lowering. The [initial LLVM observation study](RT-13-LLVM-CHECKED-ADD-OBSERVATIONS-2026-11-24.md) states its output-slot, defined-input and callback assumptions and admits a restricted instruction family. The [historical graph proof and CI replay](RT-13-OPTIMIZATION-REPLAY-2026-11-25.md) checks separate graph, evidence, shrinking and optimization-composition research models. The [matched backend comparison](RT-13-MATCHED-BACKEND-MODES.md) executes the same checked-add reference in several prototype backend modes. This follow-up adds that population to a normal source-package compilation and exposes a read-from relation across output and callback events.

Combining an old formula proof with positive native tests can increase confidence in the intended operation and reveal mismatches. To obtain a proof of the new native program, the compiler-produced machine behavior and exact assumptions need an independently checked relation to the same stored SPG. The new observation model makes one premise of that relation explicit.

## Formal model and assumptions

The reference sign-decodes two 32-bit operands and evaluates checked signed addition over mathematical integers. Native LLMLang widens the signed operands to 64 bits, then checks the 32-bit signed endpoints before narrowing. Enable zero bypasses addition. The ordinary preserving path invokes the callback with the first operand before the check. On success it invokes a second callback with the result, then writes that result to an aligned caller-owned output slot. Overflow returns status 1 and leaves the sentinel unchanged.

The observer supplies a synchronous, returning, non-null C callback. It records the payload and the actual slot value without mutating it. Inputs are fixed-width words, each output slot is live and writable throughout that call, and the isolated observer shares the slot only within the same thread. A policy may check status and final slot, status and ordered payloads, all three fields, or all three plus the slot at each callback. The old proof used ordered stores rather than only a final slot, and assumes that callbacks do not read it. The finite runtime projection uses the final slot and independently sampled callback-time values. It does not count unobserved intermediate stores.

The [Lean projection theorem](PRODUCTION-CHECKED-ADD-01/Projection.lean) compares two abstract event schedules. Its equality of the previous projection uses no axioms. Its generic distinction for `value ≠ initialSlot` uses `propext` and no native reflection. The extended native callback profile deliberately allows an observation excluded by the historical proof assumption.

```mermaid
flowchart LR
  source["Exact LLMLang source and control bodies"] --> graph["Published SPG functions, bindings and C exports"]
  graph --> rust["Captured Rust adapter routes to exact implementation ID"]
  rust --> elf["Ordinary O0 and O3 ELF with matching C symbols"]
  elf --> native["Status, final slot, payloads and slot at callbacks"]
  reference["Independent archived integer reference"] --> native
  projection["Lean callback-visibility theorem"] --> policies["Separate final state and callback-time policies"]
  native --> policies
  old["Historical direct LLVM predicate proof"] --> boundary["Separate proof boundary and hosted CI scope"]
```

The five exports execute the same case matrix independently. The C ABI adapter and source symbol names make the graph-to-compiler inputs explicit. ELF export presence and native behavior supply finite observations after the ordinary compiler and linker have run.

## Experiments and method

**Fixture:** [Preserving body](PRODUCTION-CHECKED-ADD-01/preserving.body.json), [deterministic controls and replay](PRODUCTION-CHECKED-ADD-01/run.py), [pass-through Rust capture](PRODUCTION-CHECKED-ADD-01/rustc_trace.py) and [exact generated Rust input](PRODUCTION-CHECKED-ADD-01/generated-rust.rs). The [first](PRODUCTION-CHECKED-ADD-01/evidence.json) and [second](PRODUCTION-CHECKED-ADD-01/replay.json) receipts retain exact graph, artifact, compiler input, tool identities and trace summaries.

**Tool versions:** Prepared Toolchain server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, selected language profile `2.5.8.1.1`, Rust 1.85.1 with LLVM 19.1.7, Debian LLVM opt 19.1.7, Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, CPython 3.12.14 and Linux x86-64 kernel 6.18.64.

**Expected output:** Each isolated replay has 4,596 inputs × five variants × two optimizer levels, for 45,960 native comparisons. The exact proof transcript and known symbolic proof ledger are independently checked with Lean.

The ordinary `verify_workspace` route reports `unsafe_source` as assumed. Both ordinary `build_package` calls return `unchecked` and produce C-shared artifacts. The compiler receives the same exact 31,337-byte Rust input at both levels. The pass-through wrapper records arguments and source bytes before invoking the original compiler. The runner checks the generated export adapter's implementation hash against the original selected SPG row. It separately checks the linked dynamic function symbol and executes the actual artifact through the declared C ABI. Each case compares the full native record against the independent interpreter and the explicit control model.

## Results and evidence classification

Counts below are the exact number rejected out of 4,596 cases at each optimizer level. Both independently authored replays reproduce the same matrix. All 9,192 preserving observations per replay agree with the reference.

| Source variant | Status and final slot | Status and callbacks | Prior-shaped full projection | Plus slot at callback time |
| --- | ---: | ---: | ---: | ---: |
| Preserving | 0 | 0 | 0 | 0 |
| Reverse callbacks on success | 0 | 3,661 | 3,661 | 3,661 |
| Store zero on overflow | 885 | 0 | 885 | 885 |
| Drop overflow guard | 885 | 885 | 885 | 885 |
| Store before final callback | 0 | 0 | 0 | 3,711 |

![Rejection counts for four observation policies and five source variants at both optimizer levels.](PRODUCTION-CHECKED-ADD-01/policies.svg)

The first early-store witness is `(a, b, enabled) = (0, 0, 0)`. The result is status 0, final slot 0 and payloads `[0, 0]` in both runs. The preserving callback reads the sentinel twice. The early-store variant's second callback reads zero. Each policy misses or detects the control exactly as its observation vocabulary permits.

The [two-root comparison](PRODUCTION-CHECKED-ADD-01/comparison.json) finds matching selected graph entries, source, signatures, bindings, compiler input and all oracle observations. Outer snapshot IDs differ, as do the package and verification-run JSON table identities. The O3 ELF has the same SHA-256 digest in both roots. The O0 ELF retains identical size but differs in SHA-256. These identities establish the exact per-run artifacts and the repeated behavior within the case scope.

## Trusted steps, limitations and remaining CI evidence

| Evidence boundary | Trusted steps or assumptions |
| --- | --- |
| Stored graph and generated input | MCP author/import selection, exact table and source readers, compiler trace wrapper, and correct correspondence of interface/export names and implementation identities. |
| Executed artifacts | Rust code generation and linker correctness remain outside the independent proof. This experiment checks their outputs on the finite native corpus through ELF loading, the C ABI and an independent Python observer. |
| Historical symbolic LLVM proof | The restricted LLVM text reader, translator to exact Lean propositions, and modeled scalar and callback assumptions precede the Lean kernel. The [replayed ledger](PRODUCTION-CHECKED-ADD-01/exact-symbolic-replay.json) has 20 claims, three refused false whole-domain claims, and no extra native solver reflection axioms. |
| New projection theorem | The Lean kernel checks an abstract model with the [reported dependencies](PRODUCTION-CHECKED-ADD-01/projection-axioms.txt). Distinct binding and execution checks connect its motivating counterexample to native evidence. It has no theorem about Rust or ELF instruction semantics. |
| CI | The [existing optimization workflow](../../../.github/workflows/rt13-optimization-research-replay.yml) replays graph occurrence, exhaustive evidence, differential shrinking and pass composition on matching pushes to `research/all`. Its archived successful run is 45609190644 at `f4d6de046d0294a7611e1e1546069f90131c162c`. The [local transcript](PRODUCTION-CHECKED-ADD-01/local-ci-replay.txt) replays those exact tracked ledgers without changing that workflow. |

The [native reproduction workflow](../../../.github/workflows/rt04-native-reproduction.yml) separately invokes integer and byte-view LLVM prototype checks. Neither workflow establishes independent proof of the stored production SPG and generated native machine semantics on this artifact. The source safety premise, exact callback effects and production compiler correctness still need an explicit independently checkable relation and a hosted run for the same revision. The availability of a local Lean replay and success of previous hosted fixtures preserve that gate.

The corpus excludes null callbacks, faulty or reentrant callbacks, invalid output storage, races, other architectures and all-domain machine semantics. It does not measure compiler performance or justify removing an existing verifier.

## Decision boundary and draft impact

This advances [PLAN §2.5](../../../PLAN.md#25-correctness-of-optimization-and-translation) with exact normal source, graph, code generation and optimized native observations on the same reference population. The early-store control separates two observation profiles in both the model and executable. `optimization-preservation/c2` remains partial until the missing independent native correspondence is checked in hosted CI. No accepted draft or gate changes are proposed.

## Reproduction and quality-gate review

Use the prepared server and Rust toolchain with the same verifier environment normally used to publish a workspace. The experiment pins the exact server. The archived comparison and chart are reproducible from the two retained receipt files. Fresh roots can produce different outer snapshot IDs and different native bytes within the observed O0 variability.

```sh
root=research/compiler-and-translation/RT-13
study="$root/PRODUCTION-CHECKED-ADD-01"
lean -DwarningAsError=true "$study/Projection.lean" > /tmp/rt13-projection-axioms.txt
cmp "$study/projection-axioms.txt" /tmp/rt13-projection-axioms.txt
python3 -B "$root/LLVM-CHECKED-ADD-SYMBOLIC-01/run.py" --lean "$(command -v lean)" \
  --opt "$LLVM19_BIN/opt" > /tmp/rt13-symbolic.json
cmp "$study/exact-symbolic-replay.json" /tmp/rt13-symbolic.json
bash "$root/OPTIMIZATION-REPLAY-01/replay.sh"
for run in evidence replay; do
  python3 -B "$study/run.py" --server "$LLMLANG_SERVER" --rustc "$RUSTC_1851" \
    --readelf /usr/bin/readelf --generated-output "/tmp/rt13-generated-$run.rs" \
    > "/tmp/rt13-checked-add-$run.json"
  cmp "$study/generated-rust.rs" "/tmp/rt13-generated-$run.rs"
done
python3 -B "$study/compare.py" /tmp/rt13-checked-add-evidence.json /tmp/rt13-checked-add-replay.json
python3 -B "$study/compare.py" --chart > /tmp/rt13-policies.svg
```

Q1–Q5 were self-reviewed for traceability, reproducible methods, evidence classes, falsifiers and decision scope. The native observer and abstract proof independently discriminate the projected effect difference. Separate researcher review remains pending.

The body templates now use `canonicalBody` JSON records. Decoding the
records reproduces the original template bytes and their recorded
digests. The archived receipts preserve the original file names and
runner identities. A fresh replay records the current packaging and
runner identities separately.
