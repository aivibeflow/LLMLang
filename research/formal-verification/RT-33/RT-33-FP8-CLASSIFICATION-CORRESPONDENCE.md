# RT-33 — Production FP8 classification across two encoding profiles

- **Status:** Bounded production experiment reproduced at two hash seeds.
- **Baseline:** Server built at LLMLang `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Linux x86-64.

## Question

[PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) requires evidence that the translated claim still refers to the exact source semantics. This experiment asks whether the ordinary Toolchain distinguishes a different classification algorithm when the provided and public predicate text, its contract identity, and the width of the input word stay the same.

## Prior art and sources

The [binary64 correspondence](RT-33-F64-BACKEND-CORRESPONDENCE.md) relates selected 64-bit patterns to production solver queries. The maintained [FP8 widening test](../../../draft/build/server/tests/fp8_widening_target.py) compares numeric conversion to a runtime decoder. This experiment isolates classification before conversion and uses the [type-aware floating query emitter](../../../draft/src/server/floating_terms.rs) and [standard floating verification route](../../../draft/src/server/floating_native.rs).

## Hypothesis and alternatives

If type identity survives source lowering, each body verifies only with its own encoding's interpretation of the predicate. A translation that treats both as an uninterpreted eight-bit type would lose that discriminator. Comparing only published positive cases could miss that loss. Keeping the predicate constant and crossing the bodies gives a counterexample in both directions.

## Model and assumptions

Each source provider returns `0` for a finite value, `1` for infinity, or `2` for NaN (not a number). Both signatures use an eight-bit float, with either the finite-only format F8E4M3FN or the IEEE-style format F8E5M2. The first format uses four exponent bits and three fraction bits. Only an all-ones exponent together with an all-ones fraction encodes NaN under either sign. The second uses five exponent bits and two fraction bits. Its all-ones exponent encodes infinity for a zero fraction and NaN for any other fraction. All other encodings are finite in each format, including both zeros and the subnormals.

The typed provider decodes the input with an explicit bitcast and source word masks. The shared predicate expresses its cases using the Toolchain's semantic `is_finite` and `is_nan` operations rather than the body's masks. The independent exhaustive oracle drops the sign by integer remainder and extracts the exponent and fraction with integer division. Its representation is independent of both Toolchain paths. The two negative fixtures intentionally apply the other format's body logic while keeping the typed signature, shared predicate, and interface naming pattern. The checker confirms one common contract hash and four distinct implementation and captured-query identities.

```mermaid
flowchart LR
    A["Exact typed source and contract"] --> B["Production author and verify"]
    B --> C["Capture direct Z3 wire checks"]
    C --> D["Pin each of the 256 input words"]
    T["Independent exponent and fraction oracle"] --> D
    B --> E["Refuse crossed classifiers or publish matching provider"]
    E --> F["Build the published U8 ABI bridge at O0 and O3"]
    T --> F
```

The body wire check is a counterexample query. With a fixed input word it should return SAT exactly when the source algorithm's class violates its typed postcondition. The runner also replays the provider domain, precondition-inclusion and public-refinement projection checks. The published ABI bridge transports the raw byte into the chosen FP8 type, calls the verified provider and returns the class as U8. Its own contract checks the result range. Native observations then compare the actual returned value to the independent table, through the normal package build.

## Results

| Declared input | Source classifier | Finite / infinity / NaN encodings admitted by the typed reference | SAT body violations among 256 pins | Publication |
| --- | --- | --- | ---: | --- |
| F8E4M3FN | F8E4M3FN | 254 / 0 / 2 | 0 | Accepted |
| F8E4M3FN | F8E5M2 | 254 / 0 / 2 | 6 | Refused |
| F8E5M2 | F8E5M2 | 248 / 2 / 6 | 0 | Accepted |
| F8E5M2 | F8E4M3FN | 248 / 2 / 6 | 6 | Refused |

Both crossed classifiers fail at `0x7c`, `0x7d`, `0x7e`, `0xfc`, `0xfd`, and `0xfe`. The exact solver witnesses are `0x7c → 1` for F8E4M3FN and `0x7d → 0` for F8E5M2. Re-evaluating the source algorithms and typed contract reproduces the witnesses. Public refinement remains verified in all four fixtures because the provided and public claims are identical within each typed binding. That observation cannot discharge the failing body obligation. The actual publication calls returned `VerificationFailed` for both mutants.

The twenty captured Toolchain queries replayed in Z3. Both Z3 and cvc5 agreed with the oracle for all 1,024 grounded checks per solver. The default cvc5 route accepted the F8E4M3FN body queries, which the producer lowers to bitvectors, and refused the two F8E5M2 body queries at the SMT floating-point width `(5, 3)`. The separately recorded cvc5 run with `--fp-exp` accepted that input format and matched the oracle. This is an experimental wire replay and does not make cvc5 eligible for the production FP8 path.

The four native ELF artifacts (two profiles at each of O0 and O3) matched every required class, for 1,024 native calls. The receipt retains the exact artifact digest, binding, and full result table for every build. Native calls cover the two successfully verified providers. The verification refusals for the crossed source bodies are checked separately, without building those rejected packages.

## Limitations and decision boundary

The exhaustive domain is limited to classification of these two formats. The experiment supports per-profile correspondence for these authored subjects under the pinned Toolchain and target. Arithmetic, NaN propagation, other contract constructs and general source-to-wire translation remain open. The experiment collects solver verdicts and native observations. Independent proof certificates and timing measurements are outside its scope.

## Draft impact and traceability

The comparison supplies evidence for the open [production correspondence gate](../../../PLAN.md#review-and-verification-gates). It follows [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) by binding external solver evidence to the exact generated query and distinguishing a source-confirmed counterexample from publication. The unsupported cvc5 default result is a capability observation for this adapter and version only.

## Reproduction

Use the locked Toolchain from LLMLang `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, CPython 3.12.14, Rust 1.85.1, Z3 4.13.3 and cvc5 1.4.2 on Linux x86-64. The [runner](FP8-CLASSIFICATION-CORRESPONDENCE-01/run.py) checks the exact server bytes and relevant maintained sources. It preserves the production declarations and assertions in the [captured SMT-LIB files](FP8-CLASSIFICATION-CORRESPONDENCE-01/captured/), normalizes the live timeout and omits interactive echo and model-read commands. The cvc5 replay additionally selects a logic and uses its own timeout option, with assertion syntax preserved. The [receipt](FP8-CLASSIFICATION-CORRESPONDENCE-01/evidence.json) records source identities, commands implied by the runner, refusal diagnostics and native result bytes. The diagram was checked against the replay sequence. Hosted rendering was not tested.

```sh
study=research/formal-verification/RT-33/FP8-CLASSIFICATION-CORRESPONDENCE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$LLMLANG_SERVER" "$Z3" "$CVC5" \
    "$out/captured-$seed" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  diff -r "$study/captured" "$out/captured-$seed" || exit 1
done
```
