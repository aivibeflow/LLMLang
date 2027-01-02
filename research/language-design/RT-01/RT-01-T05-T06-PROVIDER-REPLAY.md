# RT-01 — Cross-package pricing and provider replacement

The public [T05 shared pricing](../../../agent-test-tasks/examples/T05-shared-pricing-package.md) and [T06 provider replacement](../../../agent-test-tasks/examples/T06-replace-the-pricing-provider.md) tasks distinguish correct code from an adequate public contract. This technical preflight tests one exported provider and two package consumers through the production Toolchain. It uses manually authored public fixtures derived from the [T04 qualification](RT-01-T04-NATIVE-QUALIFICATION.md). Its observations apply to the harness and Toolchain.

## What the experiment tests

Both consumers accept gross zero. Checkout computes gross from unit price and quantity and returns gross minus one rebate. Receipt returns the rebate. The exact pricing contract distinguishes the ordinary threshold, member floor-division intervals, and the cap. An equivalent provider rearranges the branches. A second accepts 1–40,000 cents. A third uses a correct body and promises only a result between zero and 250 cents. Every provider publishes against the contract it declares. The compatibility test then checks what each promise establishes for both callers.

~~~mermaid
flowchart LR
    B["Published base consumers"] --> S["Open a fresh workspace for each candidate"]
    P["Candidate provider and exact contracts"] --> S
    S --> V["Check callers against the selected dependency"]
    V --> F["Refuse incompatible staged consumers"]
    V --> C["Publish both verified consumers"]
    C --> I["Import each selected graph into a clean catalog"]
    I --> N["Compare native O0 and O3 calls with the rebate oracle"]
~~~

The intended qualified call through `pricing::rebate` reaches floating-contract validation and is refused with `expected a floating-point operand` for checkout's integer arithmetic. The pinned Toolchain profile classifies qualified native calls before validating the contract. An alternate route uses the same declared dependency and encodes each call by exact implementation and required-contract hashes. Replacement changes those source operands and preserves business logic and caller contracts. The proof report shows one external call per consumer and each published consumer has one local function.

Each replacement opens a base consumer separately. It stages the exact dependency, rebinds the caller subject to the expected old row hash, and removes the superseded row from the candidate package. The original published package remains available. The runner verifies both staged consumers before publishing a compatible replacement. It commits separately, leaving multi-package atomicity, interruption recovery and concurrent activation open.

## Results

| Candidate | Checkout | Receipt | Observation |
| --- | --- | --- | --- |
| Baseline | Verified | Verified | Both call edges select the baseline provider and exact contract. |
| Equivalent body | Verified | Verified | Both consumers publish with the new exact dependency and reproduce the baseline native outputs. |
| Positive gross required | Rejected | Rejected | Each caller can supply gross zero outside the provider's declared domain. The verifier confirms both witnesses in source. |
| Weaker result guarantee | Unknown | Unknown | Both publications are refused. Replaying the reported postcondition counterexamples against the actual body leaves each unconfirmed. |

The weak contract independently permits a rebate of zero at 1,212 cents for a member. The required rebate is 101 and the required checkout net is 1,111. This witness disproves the sufficiency of the public promise, even though the provider itself calculates 101. In the positive-gross case the body would return zero for the excluded input, but callers cannot rely on that outcome under the published contract.

Both stale exact-pin edits fail validation after changing only the dependency. Both original and replacement checkout and receipt packages fail clean import with `MissingDependency` before loading the selected pricing package. With the dependency present, all 1,280,180 native calls matched the independent T04 oracle at O0 and O3. This includes 960,176 calls over the baseline and replacement three-package graphs and 320,004 direct calls over the stated domains of the incompatible providers. Each complete graph uses 80,040 checkout inputs and 80,002 inputs per rebate entry at each optimization level. The narrow provider's direct domain contains 80,000 inputs.

The Toolchain separates provider self-conformance, caller applicability and exact dependency availability in this fixture. T06 as written still requires a qualified-call route that accepts these integer contracts and preserves both caller bodies byte for byte. Its two-package transaction criterion needs an observable atomic activation route. Those routes can be checked against the same narrowing, weakening and stale-pin controls when available. No live or sealed-task outcomes were collected.

## Reproduce

Use the locked Toolchain server at revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with package LanguageVersion `2.5.8.1.1`, CPython 3.12.14, Rust 1.85.1, .NET 8.0.419, Boogie 3.5.5 and Z3 4.13.3-1 on Linux x86-64. Set `BOOGIE`, `Z3`, `DOTNET_ROOT` and any required shared-library search path. The [runner](T05-T06-PROVIDER-REPLAY-01/run.py) and [ledger](T05-T06-PROVIDER-REPLAY-01/evidence.json) preserve exact source and tool digests, proof records, diagnostics, input counts and digests of ordered native results. The native digest encodes one big-endian signed 64-bit word per result in enumeration order. Publication timestamps and fresh snapshot IDs are excluded. These are categorical observations. The diagram was inspected against the implemented flow. Hosted rendering was not tested.

~~~sh
fixture=research/language-design/RT-01/T05-T06-PROVIDER-REPLAY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > pricing.json
cmp "$fixture/evidence.json" pricing.json
~~~
