# POB-016 exact callee precondition through ordinary Toolchain routes

[POB-016](cases/POB-016.json) requires the caller to square each input from −2 through 2 while only calling a nonnegative square provider. The historical negative control still returns the correct scalar because a negative input has the same square as its magnitude. Return equality alone therefore misses the violation. This study checks the ordinary source, call and refinement route requested by [contract corpus routing c3](../../research-management/registry/stage-1.json). The [earlier two-call study](../RT-33/RT-33-VCG-TWO-CALL-SITES.md) focuses on dependent call outcomes and additional possible intermediate values. Here every execution makes one pure call and the decisive failure is the original argument.

## Candidates and independent checks

The ordinary I64 implementation returns `x * x`. The caller supplies an explicitly pinned implementation and required contract. Both the provided and required callee contracts restrict the bounded domain to 0 through 2 and require the same square. They express the range with different clause shapes and have different exact identities. The caller's public domain is −2 through 2. An exact finite table was preregistered as a fallback if multiplication or its contract failed admission. The multiplication route verified, so the fallback was unnecessary.

The positive callers recognize the negative branch first or the nonnegative branch first. Each uses checked subtraction from zero to obtain the magnitude of a negative argument. The ordinary scalar source parser refuses the direct unary spelling `-x` at authoring. Both alternate guards admit exactly one call at runtime, although their source each contains two call sites. The raw mutation forwards the original input directly.

The runner reads the stored bodies, rule predicates, call targets and binding from the ordinary SPG. It reads the named procedures from the actual submitted Boogie input independently of the lowerer. For each input the external check selects the emitted branch, evaluates its argument and required assertion, and computes the mathematical square. A distinct check compares the exact provider/refinement identities and both condition spellings over the declared domain.

```mermaid
flowchart LR
    I[Bounded signed input] --> G[Guarded source caller]
    I --> X[Raw-input control]
    G --> A[Exact required-bound assertion]
    X --> A
    A -->|Argument in 0 through 2| C[Pinned scalar square provider]
    A -->|Argument negative| D[Strong publication refused]
    C --> N[Native result checked against independent square]
    X --> U[Separate no-obligation numeric control]
    U --> N
```

The check across the upper routes observes the precondition boundary. The separate numeric-only control shows that retaining the square alone cannot distinguish the two negative inputs.

## Results and decision boundary

| Input | Both guarded forms' argument | Raw argument | Raw call satisfies required precondition | Square in every numeric observation |
| ---: | ---: | ---: | --- | ---: |
| −2 | 2 | −2 | No | 4 |
| −1 | 1 | −1 | No | 1 |
| 0 | 0 | 0 | Yes | 0 |
| 1 | 1 | 1 | Yes | 1 |
| 2 | 2 | 2 | Yes | 4 |

The [positive proof input](POB016-CALL-PRECONDITION-01/captured/multiplication_positive.bpl) contains the provider body, selected required declaration and associated refinement, plus both guarded caller bodies. The independent checker follows all ten positive input/variant cases. It confirms both ordinary body and refinement observations and both exports publish. The [raw-input proof](POB016-CALL-PRECONDITION-01/captured/multiplication_raw_negative.bpl) retains the same provider and required contract. Its caller body is rejected with an actual source-confirmed `callee-precondition` witness at input −1, argument −1 and returned scalar 1. The caller/public refinement still verifies and ordinary commit returns `VerificationFailed`. Independent inspection also identifies −2 as a failing argument. There is no native build of the declined strong package.

Twenty positive native observations at O0 and O3 and ten native observations in the separate numeric-only control match the complete finite square sequence. The latter repeats the raw calling expression with a different, empty obligation contract and consequently new exact provider and required pins. Both native routes report `unchecked`. This comparison establishes behavioral correspondence and the observed ordinary gate for these exact subjects. It does not certify compilation, unbounded signed squaring, or effectful and multistep call graphs. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) retain the distinction between solver output, independent checks and proof admission. Benchmark-wide routing remains open.

## Reproduction

The [preregistration](POB016-CALL-PRECONDITION-01/protocol.json), [runner](POB016-CALL-PRECONDITION-01/check.py) and [receipt](POB016-CALL-PRECONDITION-01/evidence.json) record exact input and executable pins, independent call and native observations, and report dispositions. The [replay comparison](POB016-CALL-PRECONDITION-01/replay-comparison.json) preserves exact artifact hashes from both seeds. Submitted proof inputs and the observation projection match. Both O0 hashes differ across runs, while both O3 hashes match. The C ABI checks use five inputs per arm. The results are categorical and the table shows them directly. Use CPython 3.12.14, Rust 1.85.1 and the ordinary Linux x86-64 LLMLang server from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1 with Boogie 3.5.5 and Z3 4.13.3.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB016-CALL-PRECONDITION-01
out=$(mktemp -d)
PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=37 python3 "$study/check.py" "$out/captured" > "$out/results.json"
diff -qr "$study/captured" "$out/captured"
```
