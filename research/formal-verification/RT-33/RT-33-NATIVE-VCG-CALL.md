# RT-33 native VCG rule for one pinned I64 call

[VCG-04](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires a modular call rule that checks the exact provider and the caller's obligations. This study asks when one pure, direct caller can forward the result of a checked increment under a pinned required contract. The [earlier Toolchain replay](RT-33-I64-CALL-ERROR.md) captured four distinct caller outcomes. Here Lean checks the call rule and independently rederives the obligations from the corresponding frozen Boogie excerpts. The study uses signed 64-bit integers modeled as mathematical integers in their machine interval and admits the two observed result tags, success and `ArithmeticOverflow`.

## Rule and evidence binding

The entry condition describes inputs to the caller. The required precondition determines whether calling the provider is permitted. The required outcome relation specifies all value and error pairs a conforming provider may return. The provided body for the fixed provider adds one when representable and otherwise returns an overflow tag. The caller forwards a successful value. On error it forwards the tag and leaves the initialized value slot at zero.

```mermaid
flowchart TD
  Entry[Admitted caller input] --> Pre[Prove the required precondition]
  Pins[Exact provider and contract identities] --> Conforms[Prove provider conformance]
  Pre --> Post[Prove the caller promise for every required outcome]
  Post --> Compose[Prove the concrete call result satisfies the promise]
  Conforms --> Compose
  Post --> Witness[Replay any abstract failure on the exact provider]
  Witness --> Diagnosis[Distinguish confirmed failure and unconfirmed outcome]
```

The diagram separates the proof premises from diagnostic replay. `compose` combines the precondition obligation, the result obligation and provider conformance. `outcomeVC` proves that for the selected contracts the result obligation reduces to checking each admitted abstract error against the caller's promised error guard. Success is already constrained to the same increment in both contracts. `increment_matches_decoded_guard` checks the normalization of the exact two-sided overflow guard over the full I64 input interval. The runner independently extracts caller and required contract intervals and error thresholds from a deliberately narrow declaration grammar and checks both caller and provider command lists. It matches the captured bytes against the pinned Git revision and uses the archived exact identity pairs. Four controls each replace the caller's forwarded error tag by zero. All four modified bodies are refused by the decoder.

## Results

Let `M = 2^63 - 1`. The caller admits `M - 2` through `M` in every fixture. The concrete outcome column compares executions only for inputs satisfying the required precondition. The precondition column carries the separate obligation for excluded inputs.

| Archived case | Required precondition holds | Caller accepts every permitted abstract outcome | Caller accepts concrete outcomes at legal calls | Archived workspace |
| --- | --- | --- | --- | --- |
| Forward overflow | Yes | Yes | Yes | `VERIFIED` |
| Caller omits overflow | Yes | No, overflow at `M` | No, overflow at `M` | `REJECTED` |
| Required contract excludes `M` | No, illegal call at `M` | Yes | Yes | `REJECTED` |
| Required contract allows extra overflow | Yes | No, permitted overflow at `M - 1` | Yes, returns `M` there | `UNKNOWN` |

Lean checks 17 fixture theorems covering four provider conformance proofs, three obligation or counterexample theorems per case and one end-to-end application of `compose`. The five model theorems are also compiled and audited. The archived publication decision admitted only the first fixture. The exact provider succeeds on the last fixture, while the broader required contract fails to establish the caller's promise. A proof under a tighter required contract or a proof specialized to the exact provider body would express a different guarantee. Checking the broader contract preserves modularity at the cost of abstaining on this case.

The proof covers the model around one direct, pure call. The extractor is an independent executable artifact check with four exact inputs, with no general theorem about its Boogie parser or source translation. Fresh Boogie execution, production integration, multiple calls, provider substitution, frames relating pre-state and post-state, and loop or recursion termination remain open. The earlier [call premise reuse study](RT-33-I64-CALL-PREMISE-REUSE.md) separately checks changes in the exact consumed contract.

## Reproduction

Use CPython 3.12.14 and the Linux x86-64 Lean 4.36.0 release (`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`) from a checkout with the cited history. The fixture runner launches Lean only and uses a temporary directory. Both tested Python hash seeds produced identical receipts, including the Lean executable hash, model hash, generated theorem text, axiom audit and exact archived bindings.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-CALL-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LEAN" > "/tmp/llmlang-vcg-call-$seed.json"
  cmp "$study/evidence.json" "/tmp/llmlang-vcg-call-$seed.json" || exit 1
done
```

The [rule source](NATIVE-VCG-CALL-01/Call.lean), [runner](NATIVE-VCG-CALL-01/check.py) and [receipt](NATIVE-VCG-CALL-01/evidence.json) reproduce the checked scope. The diagram was compared with the two modeled obligations and the checked composition. Hosted rendering was outside the local validation.
