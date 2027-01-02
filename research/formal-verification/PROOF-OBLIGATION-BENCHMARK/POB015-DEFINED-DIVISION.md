# POB-015 defined rational division through ordinary Toolchain routes

[POB-015](cases/POB-015.json) requires exact rational quotients for numerator and denominator from −2 through 2, with a distinct error when the denominator is zero. [The corpus routing criterion](../../research-management/registry/stage-1.json) asks whether ordinary generated obligations and backend selection match an independently specified expectation. The [earlier option routing case](POB014-OPTION-ROUTING.md) tests value presence alone. Here presence separates a valid zero quotient from undefined division, while successful outcomes must also preserve sign and a reduced denominator.

## Representation and independent checks

For a successful quotient the finite ABI encodes a reduced numerator p and positive denominator q as `16 * (p + 2) + q`. The code −1 denotes the distinct division-by-zero outcome. Rational zero is the pair (0, 1), encoded by 33. The contract lists all seven reduced pairs and independently relates each pair to the original inputs with `p * d == q * n`. The input bounds ensure that the relation has exactly one admitted code on every nonzero denominator. The source uses branches and fixed-width addition and multiplication to produce the code. In particular (1, 2) and (−1, 2) yield fractions with denominator 2.

The typed candidate constructs and eliminates `Option<I64>`. It carries the code in `Some` for a defined quotient and uses `None` for a zero denominator, before projecting to the same scalar ABI. The historical mutant changes only the undefined branch to return the successful zero code. The external Python oracle computes `Fraction(n, d)` or the named error outcome, then compares the decoded tag and pair against the actual native output. It also checks that the cross-product formulation gives a unique canonical code. No use of truncating I64 division supplies these results.

```mermaid
flowchart LR
    S[Scalar, Option, and zero-as-value source] --> V[Ordinary strong contract gate]
    V --> B[Capture actual scalar body and refinement]
    B --> I[Interpret captured finite paths independently]
    V --> C[Publish the verified scalar case]
    V --> X[Decline typed and mutated strong cases]
    S --> P[Separate plain-contract native fixture]
    C --> N[Decode C ABI result at O0 and O3]
    P --> N
    O[Python Fraction and explicit error oracle] --> I
    O --> N
```

The two native paths preserve their own implementation identities. The plain-contract comparison supplies finite observations for the unsupported typed case and the intentional fault. The strong publication decision comes from the ordinary verifier.

## Routing and native results

| Candidate | Strong body | Strong public refinement | Strong publication | Native comparison |
| --- | --- | --- | --- | --- |
| Scalar normalized pair and error code | Verified | Verified | Accepted | All 25 tuples match in both optimization modes. |
| Option projection | Unsupported | Unsupported | Refused | Under the separate plain contract all 25 tuples match in both modes. |
| Zero-as-value mutation | Rejected | Verified | Refused | Under the separate plain contract exactly the five zero denominators differ in each mode. |

The [scalar query](POB015-DEFINED-DIVISION-01/captured/scalar.bpl) and [mutation query](POB015-DEFINED-DIVISION-01/captured/zero_as_value.bpl) keep language error and result slots separate. Both require the language error slot to remain zero for the declared successful scalar ABI return. The −1 code is an application-level status within that return, rather than a language-level exception. The ordinary typed route produces two unsupported obligation records and no submitted Boogie input. The mutant's refinement still verifies because the public and provided contracts agree. Its body violates both when it returns 33 at the source-confirmed counterexample (0, 0).

The independent reader checks the submitted bounded guards and evaluates the scalar and faulty procedure bodies for all 25 input pairs. It checks the emitted postcondition and reproduces the same five effect-tag differences. The generic file prelude includes an integer quotient helper. Neither body calls it. After normalizing the procedure name, the two exact captured files differ only at the zero-denominator branch. The native ledger contains 50 observations for the strongly admitted scalar body and 150 observations across the three separate plain-contract bodies. Each native build reports `unchecked`, including those built from a verified publication.

The results qualify one finite encoding and its observed legacy route. They do not establish a first-class rational type, language-level failure ABI, general typed Option verification or certified source-to-query soundness. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md) retain independent obligation and evidence requirements. Benchmark-wide routing remains open.

## Reproduction

Use CPython 3.12.14, Rust 1.85.1 and the pinned Linux x86-64 Toolchain from a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1 with Boogie 3.5.5 and Z3 4.13.3. The [preregistration](POB015-DEFINED-DIVISION-01/protocol.json), [body](POB015-DEFINED-DIVISION-01/scalar.body.json), [runner](POB015-DEFINED-DIVISION-01/check.py) and [receipt](POB015-DEFINED-DIVISION-01/results.json) record the exact inputs, source and obligation identities, solver routing, artifact hashes and outcomes. The diagram shows the two validation routes. The discrete results need no timing chart. The [replay comparison](POB015-DEFINED-DIVISION-01/replay-comparison.json) records that seeds 37 and 91 preserve the exact submitted files, decisions and values. It retains the artifact hashes per run, including three changing digests among the four build pairs.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB015-DEFINED-DIVISION-01
out=$(mktemp -d)
PYTHONDONTWRITEBYTECODE=1 PYTHONHASHSEED=37 python3 "$study/check.py" "$out/captured" > "$out/results.json"
diff -qr "$study/captured" "$out/captured"
```

The exact body text in the archived observations is preserved in the
current `canonicalBody` JSON record. The archived evidence retains the
original producer inputs.
