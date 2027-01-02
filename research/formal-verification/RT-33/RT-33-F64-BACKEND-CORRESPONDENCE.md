# RT-33 — Production F64 contract queries at exact IEEE bit patterns

[PLAN §1.3.2](../../../PLAN.md#132-contract-ir-and-controlled-natural-language-rendering) asks how a backend verdict relates to the source contract. The [Boogie replay](RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) compares integer bodies against independently calculated values and native results. This study traces the separate direct-Z3 production path for floating-point bodies and public refinement. It uses two tiny bodies to isolate numeric equality, bit identity and the direction of provider contract implication.

## Method and scope

Seven exact workspace subjects use an identity body or a constant positive-zero body. The selected binary64 words distinguish both signed zeros, the least and greatest positive subnormals, one, the greatest finite value, both infinities and a quiet NaN with a nonzero payload. A negative subnormal falls outside every declared domain and probes accidental admission. The integer reference tests finiteness by examining the exponent and tests equality by comparing the words. For same-format finite values, `exact` requires equal value and sign. `bits` compares the entire representation, including the payload of a NaN. The reference is independent of the production renderer. The replay uses the same pinned Z3 executable to check the emitted formulas.

```mermaid
flowchart LR
    S["Exact LLMLang body and contracts"] --> V["Production Toolchain verifier"]
    V --> T["Capture the queries sent to Z3"]
    T --> P["Replay assertions with finite input and result pins"]
    O["Independent bit-pattern oracle"] --> P
    V --> C["Compare body and refinement dispositions"]
    P --> C
    C --> A["Check package publication and C export separately"]
```

Each replay preserves the emitted declarations and assertions. It first replays them without pins and then pins the existing 64-bit symbols to individual words. Some queries specialize an input to a constant. Pinning a different word tests that the specialized query cannot admit it. For a weak provided guarantee, refinement leaves the result independent of the implementation. This query is checked on all 100 input/result pairs from the ten selected words, including input and result words excluded by the contract.

Public-guarantee checks first try a Boolean projection that treats theory predicates as independent variables. A satisfiable projection triggers the theory-level query. An unsatisfiable projection suffices for the implication. The experiment replays the Boolean projections as whole queries and observes the fallback in the weak-guarantee case.

## Results

All 410 concrete pinning probes agreed with the finite oracle. All 38 emitted checks replayed with the expected solver results, including the six Boolean projections. The table records the ordinary Toolchain dispositions and counts distinguishing assignments for each failed obligation.

| Fixture | Body | Public refinement | Assignments exposing failure |
| --- | --- | --- | --- |
| Identity, finite input, exact provided and public guarantee | Verified | Verified | 0 |
| Identity, exact provided guarantee, finite public guarantee | Verified | Verified | 0 |
| Provider accepts only positive zero, public accepts all six finite inputs | Verified | Rejected | 5 public inputs |
| Provider declares only finiteness, public requires exactness | Verified | Rejected | 36 input/result pairs |
| Constant positive zero, both signed zeros admitted, exact guarantee | Rejected | Verified | 1 input, negative zero |
| Identity with exact guarantee, including nonfinite inputs | Rejected | Verified | 3 inputs, both infinities and the NaN |
| Identity with bit equality, including nonfinite inputs | Verified | Verified | 0 |

The signed-zero witness confirms that the contract distinguishes signs even though ordinary IEEE comparison equates the zeros. Identical public and provided contracts both require a finite result under `exact`, so the refinement checks succeed even when an identity body fails on an admitted nonfinite input. The bit-preservation fixture passes with the same body because the guarantee constrains raw bits. Each rejection has a reported counterexample that satisfies the oracle. Three verified subjects publish with the exact provider bindings and four failed subjects are refused. The Toolchain rejects direct `F64` hosted C exports for all three positive subjects, leaving native execution outside the observations. The [native bridge follow-up](RT-33-F64-NATIVE-BRIDGE.md) tests these exact providers through an admitted unsigned-word ABI while retaining the direct F64 export refusal.

Recording body, precondition and guarantee queries separately makes it possible to tell which obligations produced these outcomes. The results apply to the tested identity and constant bodies, contract forms and Toolchain profile. Arithmetic, rounding, NaN propagation, native execution correspondence and general translation remain open.

## Reproduce

Use the locked Toolchain server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, CPython 3.12.14 and Z3 4.13.3-1 on Linux x86-64. The [runner](F64-BACKEND-CORRESPONDENCE-01/run.py), [captured queries](F64-BACKEND-CORRESPONDENCE-01/captured/) and [evidence ledger](F64-BACKEND-CORRESPONDENCE-01/evidence.json) retain exact input patterns, tool and source digests, statuses and witnesses. The capture excludes interactive metadata and model requests and replaces the live deadlines with a fixed 10,000 ms timeout. The ledger retains the package binding and excludes the changing snapshot ID. No timing measurements were taken. The diagram was checked against the runner. Hosted rendering was not tested.

```sh
fixture=research/formal-verification/RT-33/F64-BACKEND-CORRESPONDENCE-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" "$Z3" "$out/captured" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/captured" "$out/captured"
```
