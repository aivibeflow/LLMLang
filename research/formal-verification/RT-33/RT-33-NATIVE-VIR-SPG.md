# RT-33 — A restricted typed VIR from exact scalar SPG bodies

**Status:** Partial candidate for [VCG-02](../../../PLAN.md#27-native-verification-ir-and-certified-vcg). Bounded executable check and checked equality of three generated model programs.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) requires a versioned typed Verification IR (VIR) derived from the same resolved SPG that compilation consumes. The [checked local scalar model](RT-33-NATIVE-VCG-PATHS.md) proves complete guarded path selection within its own grammar. This follow-up checks whether three small production-stored function bodies can be bound to that grammar while an admitted legacy function outside it is explicitly rejected by the candidate decoder. The experiment reuses the [existing scalar Toolchain fixture](RT-33-SCALAR-BACKEND-CORRESPONDENCE.md) for workspace creation and exact typed-object readback.

The candidate envelope binds the exact stored source, signature, implementation, provided/public contract and interface identities, production Contract IR digest, language version, numeric profile, and target. The body decoder admits only one immutable I64 parameter `n`, return of `n`, return of one checked addition of `n` and an I64 literal, and a single conditional comparing `n` with an I64 literal using equality or strict less-than. Each typed node retains the relevant source span as a half-open offset range in the ASCII input. One compact checked-add return expands into a checked local assignment and a return of that local. Signed range failure has a separate observable outcome. The profile accepts neither nested expressions nor partial interpretations of unrecognized statements.

```mermaid
flowchart LR
    S["Exact stored source, signature, and contracts"] --> A{"Complete supported body shape?"}
    A -->|Yes| V["Versioned typed research envelope"]
    A -->|No| U["Return Unsupported without emitting an obligation"]
    V --> L["Generate three Lean model terms"]
    V --> C["Interpret bounded outcomes independently"]
    L --> Q["Kernel-check equality to named model terms"]
    S --> N["Verify and build the original ABI at O0 and O3"]
    N --> O["Compare admitted native observations and integer oracle"]
    C --> O
```

The declarations on both analysis branches bind exact SPG fields. The compiler uses its normal workspace and build entry points. The candidate parser reads the stored canonical source and signature. It still needs independently justified semantics and a checked translation from general resolved SPG. A Lean equality of generated constructor terms checks which model program was selected after decoding.

## Results

| Stored source | Typed candidate behavior | Native observations per optimization |
| --- | --- | ---: |
| Saturating increment | Branch returns the maximum unchanged or executes checked increment. | 10 |
| Increment with a narrowed contract | Checked increment with an overflow outcome outside its provided precondition. | 9 |
| Negative guard | Returns a negative input unchanged and increments other admitted inputs. | 9 |
| Division by three | The legacy Toolchain verified the exact typed body. The candidate reports Unsupported and emits no VIR for it. | 0 |

The finite check compares 30 model probes with an independently written arithmetic oracle and 56 ABI calls across O0 and O3 on source-admitted values. The two outside-contract maximum probes are model observations only. The kernel accepts all three generated equalities by reflexivity with no axioms, relating the emitted terms to the saturating, increment and separately specified negative-guard programs. It uses the earlier path-model theorem when interpreting the result of each selected modeled program. Four synthetic inputs also fail the decoder explicitly: a nonimplemented `<=` branch, an out-of-range literal, a nested addition and a different typed signature.

The existing [relational query IR and source correspondence study](../RT-07/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md) proves a distinct unbounded Int/Bool fragment with paired state observations. This prototype keeps an ordered checked arithmetic step and observable error in a single execution before any query form is chosen. A relational encoding can share common paths but must recover the same checked branches and tagged observations. A parser that accepts a prefix or silently makes the boundary comparison exclusive would undermine that relationship. The narrow decoder and separate evidence record consequently provide an admission test for these exact source shapes, with no claim that other verified LLMLang functions share the profile.

This study introduces no normative syntax, persistent identities or publication policy. It leaves general AST extraction from resolved SPG, contract-to-VIR correspondence, encoded query validation, effects/calls, and proof of the compiler correspondence open.

The [direct scalar SMT replay](RT-33-NATIVE-VCG-DIRECT-SMT.md) carries the exact three candidate envelopes into typed path-coverage, overlap, and outcome queries with independently replayed witnesses.

The [checked Lean decoder](RT-33-NATIVE-VIR-LEAN-DECODER.md) checks the exact archived signatures and canonical bodies before constructing the scalar model. It compares the decoded projections and proves semantic equivalence for the admitted shape.

The [versioned subject admission replay](RT-33-VIR-SUBJECT-BINDING.md) completes the initial VCG-02 profile by checking exact authority, typing, profile and identity mutations against freshly captured production subjects.

## Reproduction

Use Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`, CPython 3.12.14 and the [locked Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [checker](NATIVE-VIR-SPG-01/check.py) binds the exact stored object fields, generates the checked Lean terms and reads both normal ABI builds. The [receipt](NATIVE-VIR-SPG-01/evidence.json) retains the envelopes, tool identities, generated theorem text, observed and unsupported cases, with the baseline at `31a373fbef295421980d19d8aeef02a22ad869ed`.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VIR-SPG-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
        > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both seeds reproduced byte-identical receipts. The diagram was checked against the decoder and production observation paths. Hosted rendering and independent human review remain pending.
