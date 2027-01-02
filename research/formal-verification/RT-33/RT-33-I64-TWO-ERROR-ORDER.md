# RT-33 — Production correspondence for two ordered arithmetic errors

The [single-error refinement study](RT-33-I64-ERROR-REFINEMENT.md) checks an I64 increment's overflow guard. The [pinned-call study](RT-33-I64-CALL-ERROR.md) distinguishes a confirmed source outcome from a failure reported by an abstract verification query. This follow-up checks the order of two errors within a single expression. The overlap matters for [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) because two implementations can agree on every successful value and on whether any error occurred while exposing different error-specific behavior.

## Subject and independent observation

Let $M=2^{63}-1$. The public function accepts every signed I64 `n` and a divisor `d` in `{0, 1}`. Its reference source computes `(n + 1) / d`. When `n == M`, the addition fails with `ArithmeticOverflow` before division. On the remaining inputs, `d == 0` yields `DivisionByZero` and `d == 1` returns `n + 1`. A result on an error has a tag and no source value. The reference and faulty bodies agree on all successful values. The designated overlap `(M, 0)` separates their errors.

```mermaid
flowchart TD
    I["Full I64 numerator and divisor 0 or 1"] --> A{"Does n + 1 fit I64?"}
    A -->|No| O["ArithmeticOverflow"]
    A -->|Yes| D{"Is the divisor zero?"}
    D -->|Yes| Z["DivisionByZero"]
    D -->|No| S["Return n + 1"]
```

The diagram follows the reference source and captured Boogie commands. At the overlap, checking zero before attempting the addition chooses the other terminal event. A broader provider declaration can permit that other event even while its exact body follows the reference order.

The experiment authors three real workspaces and captures the Boogie input sent by the Toolchain. For each captured implementation, a separate replay copies the full emitted helpers, local declarations and body commands, then supplies an independently stated precondition and expected result relation. The replay compares the emitted public and provider preconditions and postconditions over mathematical integers. It tests each behavior region with explicit inputs and uses an intentionally false postcondition at the overlap to check that the input is reachable. The opposite tag is a distinct failing control.

## Results

| Binding | Body | Public refinement | Publication and witness |
| --- | --- | --- | --- |
| Reference | Verified | Verified | Published with the exact selected implementation. |
| Check zero before evaluating the increment | Rejected | Verified | Refused. Source replay at `(M, 0)` reports `DivisionByZero` under a contract that requires `ArithmeticOverflow`. |
| Reference body with a wider provider zero guard | Verified | Rejected | Refused. At `(M, 0)`, the provided contract admits `DivisionByZero`. Source replay returns `ArithmeticOverflow`. The Toolchain marks the mismatch as confirmed by the contract. |

The independent Boogie replay checks the three complete body observations on all $2^{65}$ inputs of the declared two-argument domain, in the sense of universal solver obligations. Each replay verifies the four directed observations and the procedure comparing the two emitted declarations with the independent relations. Across the three variants there are 18 verified procedures and six expected postcondition counterexamples. The two fault designs separate an incorrect body from a weaker declaration, even though each report uses the same overlapping input and error tag.

The behavioral claim is for three exact emitted bodies and two error tags on the stated divisor domain. It does not cover other divisors, other sites of overflow, general source translation, machine-code correspondence or a change to the current language design. Native ABI behavior and live participants were not measured.

## Reproduce

Use the Toolchain server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, LanguageVersion `2.5.8.1.1`, Rust 1.85.1, Boogie 3.5.5, .NET 8.0.419, Z3 4.13.3-1 and CPython 3.12.14 on Linux x86-64. The [runner](I64-TWO-ERROR-ORDER-01/run.py), [captured and replay inputs](I64-TWO-ERROR-ORDER-01/generated/) and [receipt](I64-TWO-ERROR-ORDER-01/evidence.json) retain exact tool digests, bindings, generated sources, dispositions and witnesses. Hash seeds 37 and 91 reproduce byte-identical captures and receipts. The diagram was inspected against the capture. Hosted rendering was not exercised.

```sh
study=research/formal-verification/RT-33/I64-TWO-ERROR-ORDER-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$study/run.py" "$LLMLANG_SERVER" "$BOOGIE" "$Z3" \
  "$out/generated" > "$out/evidence.json"
cmp "$study/evidence.json" "$out/evidence.json"
diff -r "$study/generated" "$out/generated"
```
