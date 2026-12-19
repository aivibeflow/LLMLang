# RT-33 — Native F64 correspondence through a verified integer ABI

The [direct Z3 replay](RT-33-F64-BACKEND-CORRESPONDENCE.md) checks production floating-point conformance and refinement at exact IEEE words. The same Toolchain rejects direct hosted C export of an F64 signature. This follow-up tests an admitted route that preserves the internal F64 subject and exposes U64 at the ABI. It extends [PLAN §1.3.2](../../../PLAN.md#132-contract-ir-and-controlled-natural-language-rendering) with a symbolic bit-preservation obligation, native observations, and a sign-sensitive negative control.

## Subject and contract binding

The adapter bitcasts the unsigned word to F64, calls the selected public F64 operation, and bitcasts the result to U64. A bitcast reinterprets a representation of the same width. It performs no floating arithmetic or rounding. Three positive packages retain the exact provider implementation identities from the earlier source study. A fourth uses the same identity body with an unconditional raw bit guarantee covering all binary64 inputs. The binding and body reports retain the exact provider, its declared and public contracts, and the adapter body and interface subjects.

~~~mermaid
flowchart LR
    U["Unsigned word at the C ABI"] --> T["Typed U64 to F64 bitcast"]
    T --> C["Exact selected F64 provider"]
    C --> B["Typed F64 to U64 bitcast"]
    B --> O["Compare native word with exact expectation"]
    I["Provided/public float and adapter contracts"] --> V["Production Direct Z3 proof obligations"]
    C --> V
    B --> V
~~~

| Subject | Verified adapter guarantee | Native inputs per optimization |
| --- | --- | ---: |
| Archived finite exact provider | U64 result equals input | 6 |
| Archived exact provider with a public finiteness promise | Result is a finite F64 encoding | 6 |
| Archived provider admitting nonfinite bit patterns | U64 result equals input | 9 |
| Unrestricted F64 bit-preserving provider | U64 result equals input, with no input restriction | 24,576 |
| Sign-flip body under exact identity | Body rejected, callee precondition verified | 0 |
| Same zero sign-flip behavior under its own goal | Result equals input with the sign bit inverted | 2 |

The proof for the unrestricted provider establishes the adapter obligation for the submitted typed formula without enumerating input encodings. The native samples cover both signs, all 2,048 exponents and five fraction patterns, plus 4,096 distinct seeded words. This includes subnormals, infinities, quiet NaNs and signaling NaNs. Both optimization profiles match every expected word. The finite-guarantee wrapper happens to return the original word in all observations. Its checked public result clause only promises finiteness.

The sign control admits both signed zeros. Flipping positive zero violates exact bit equality while still supplying an input admitted by the F64 provider. Z3 reports the source-specific positive-to-negative zero witness and publication is refused. The same sign-changing adapter with the correct XOR result contract publishes and returns exactly the opposite sign for both zero inputs. Across the five published packages there are 49,198 native ABI observations at O0 and O3. The existing direct F64 export limit remains part of this profile.

These observations support keeping the observable boundary explicit when bit representation matters. The stronger guarantee concerns the submitted identity and bitcast subjects. It does not cover arithmetic NaN propagation, arbitrary F64 library calls, other ABIs or general source-to-machine proof preservation. No timing, latency or model behavior was measured.

## Reproduce

Use the locked Toolchain server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, CPython 3.12.14 and Z3 4.13.3-1 on Linux x86-64. The [runner](F64-NATIVE-BRIDGE-01/run.py) and [ledger](F64-NATIVE-BRIDGE-01/evidence.json) bind old provider identities, emitted proof checks, the sign witness, and native word counts and digests. Ordered input and output words are encoded as big-endian U64. The random expansion uses Python seed 537. Both hash seeds reproduce the ledger. The diagram was checked against the authoring, proof and execution paths. Hosted rendering was not tested.

~~~sh
fixture=research/formal-verification/RT-33/F64-NATIVE-BRIDGE-01
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > native-bridge.json
cmp "$fixture/evidence.json" native-bridge.json
~~~
