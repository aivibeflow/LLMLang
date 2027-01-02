# POB-036 — Strict binary64 special values through ordinary verification

**Registry study ID:** `contract-corpus-routing`, criterion c3

**Research item:** POB-036 / `POB-036-STRICT-F64`

**Status:** Completed for the seven named inputs and their ordinary direct proof and native word routes. The broader criterion remains open.

**Baseline:** `4f0908b796ada99484305135f31e53498825a714`, with exact source and artifact pins in the receipt.

**Evidence type:** Ordinary Toolchain, actual Z3 requests and counterexample, independent bounded oracle and emitted native artifact.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

The [POB-036 case](cases/POB-036.json) distinguishes an exact identity from adding positive zero. Binary64 has two zero representations even though ordinary numerical comparison treats their values as equal. The benchmark demands classification of NaN and the correct signs of infinities under O1, and exact value and sign on non-NaN inputs under O2. NaN payload equality is outside the claim.

The [registered scope](POB-036-STRICT-F64/protocol.json) fixes +0, −0, +1, −1, +∞, −∞ and one positive quiet NaN word. The three source variants are identity, an explicit bitcast round trip through U64 as a pack and reconstruct operation, and `value + 0.0f64`. A truthful O1-only arithmetic declaration is measured independently of publication under the full O1/O2 goal. A changed sign in either exact identity variant, an incorrectly accepted full arithmetic goal, or disagreement with the independent raw-word oracle would falsify the tested disposition.

## Prior art and alternatives

The [ordinary F64 query study](../RT-33/RT-33-F64-BACKEND-CORRESPONDENCE.md) already distinguishes signed zeros with an identity and a constant positive-zero body. The [integer ABI bridge](../RT-33/RT-33-F64-NATIVE-BRIDGE.md) checks a distinct exact sign-XOR control. The present case exercises the actual arithmetic operation in the named POB fixture. That operation preserves the signs of both admitted infinities and NaN classification while changing exactly one admitted signed zero, unlike the sign-flip control. The two proof clauses keep the reason for refusing the complete contract explicit.

The same bytes may be compared by numerical equality, raw representation, or an observation profile that uses class equality for NaN and exact representation elsewhere. Here the finite word oracle uses the last profile. It identifies NaN through exponent and fraction fields and computes the special signed-zero addition outcome without using the host floating-point operator. None of the routes claims F64 payload identity, arbitrary F64 arithmetic correctness, or general target portability.

## Method and assumptions

The runner authors four ordinary F64 subjects. Identity and the bitcast round trip claim O1 and O2. The arithmetic subject is tried both under the full goal and under O1 alone. Each subject has the exact seven-word domain, separate specification clauses for the observations, a body conformance role and a public refinement role. Read-back entries bind each clause to its rule and Contract and bind the source to its interface. The existing required publication gate runs unmodified.

A separate ordinary U64 ABI package contains the same three typed expressions behind equal-width bitcasts. Its two exact identity representations carry both observations. Its arithmetic export carries only the O1 claim. The production gate verifies and publishes that package before building one O3 Linux x86-64 C shared library. A C ABI probe calls each export on the same seven words. Its returned encodings are retained individually and classified independently. The native package has separate graph and proof identities from the direct typed providers.

```mermaid
flowchart LR
    D["Seven named binary64 words"] --> F["Direct F64 bodies and exact O1/O2 clauses"]
    F --> S["Ordinary Z3 roles and required publications"]
    S --> U["Full arithmetic refusal at negative zero"]
    D --> B["U64 C boundary carrying the same typed expressions"]
    B --> N["Native returned words from the ordinary O3 build"]
    O["Independent word oracle"] --> N
    O --> G["Ground exact arithmetic violation queries"]
    S --> G
```

The logger records actual direct solver input before forwarding it to Z3. The independent audit recalculates the stored obligation identifiers and compares exact role scopes. It replays the selected arithmetic violation queries with each input word pinned and checks the 42 finite corpus rows independently. The 21 strict and 21 non-strict rows describe the abstract benchmark variants. The non-strict rows stay outside the ordinary compiled profile; no alternative native floating environment is claimed.

**Fixture:** [Exact canonical body templates](POB-036-STRICT-F64/bodies.json), [ordinary authoring and ABI driver](POB-036-STRICT-F64/run.py), [word and grounding audit](POB-036-STRICT-F64/audit.py).

**Tool versions:** CPython 3.12.14, cached pinned LLMLang Toolchain, Z3 4.13.3 and Rust 1.85.1 on Linux x86-64. Exact verifier and executable digests are in the [first receipt](POB-036-STRICT-F64/evidence-37.json).

**Expected output:** Recorded exact source, verifier scopes and seven words per successful ABI export. Report required refusal for the full arithmetic goal and actual outcomes for the separate limited claim.

## Completion criteria and observations

| Scoped check | Falsifier | Observed result and independent check | Remaining scope |
| --- | --- | --- | --- |
| Ordinary complete identity and reconstruction | Wrong actual result, omitted role or spurious refusal on the admitted subjects. | Both publish under full claims with `VERIFIED` body and refinement. Read-back confirms distinct exact bodies. Their normalized direct query multisets match. The two C word exports each preserve the two signs of zero and all named classifications. | Other inputs or targets require separate evidence. |
| Ordinary arithmetic mutation under both obligations | Verified publication under the strong claim, or alleged witness outside the domain. | The full arithmetic body is `REJECTED` with source operator `+` and a verified public-refinement row. The saved counterexample is exactly the admitted raw −0 input and +0 result. Required commit fails. Grounding the exact body violation query yields six UNSAT and one SAT at −0. | No larger arithmetic correctness claim. |
| Truthful limited arithmetic publication | Rejection under the valid O1 clause or a result classified as both O1 and O2 externally solely because that limited claim passed. | Direct O1 and the separately compiled O1 word adapter both verify and publish. Seven groundings of the actual O1 violation query are UNSAT. In native observations the arithmetic export passes O1 on all seven words and fails O2 only on −0. | A caller requiring O2 cannot substitute the O1 result. |

The [detached audit ledger](POB-036-STRICT-F64/audit.json) contains case-by-case native words, 14 arithmetic grounding replies, and all 42 corpus comparisons. The ordinary native outcome is 21 calls in total, from one 3,550,368-byte artifact. Both signed infinities retain their original representations and the quiet NaN remains in the NaN class in all three native routes. The result has no performance claim. The table and flow diagram express the finite dispositions and scope distinctions without a timing plot.

## Limitations and decision boundary

This checks an exact benchmark profile, ordinary production publication and a separate native ABI observation. Raw IEEE representation equality for non-NaN values and class equivalence for NaN are the intended observation. Identity and bitcast reconstruction lowered to matching solver transports in this fixture. The direct proof records remain distinct from the ABI records. The O3 builds supply unchecked executable observations after a checked package publication. There is no source-to-target proof or separately certified SMT artifact.

A future route covering floating rewrites needs to carry the signed-zero obligation to the concrete target profile and specify whether NaN is observed by class or raw payload. A numerical equality check alone would lose the −0 distinction that drives this case. The [stage 1 registry](../../research-management/registry/stage-1.json) and [verification gate plan](../../../PLAN.md#review-and-verification-gates) retain the broader required coverage. This adds POB-036 evidence without accepting any architecture or language change.

## Reproduction and traceability

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-036-STRICT-F64
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$BOOGIE" "$RUSTC" "$out/wire-$seed" > "$out/$seed.json" || exit 1
  cmp "$study/evidence-$seed.json" "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$PWD" "$out/$seed.json" "$out/wire-$seed" "$Z3" > "$out/audit-$seed.json" || exit 1
  cmp "$study/audit.json" "$out/audit-$seed.json" || exit 1
done
```

Both seeded runs reproduce the [raw solver captures](POB-036-STRICT-F64/raw/), [seed 37 receipt](POB-036-STRICT-F64/evidence-37.json), [seed 91 receipt](POB-036-STRICT-F64/evidence-91.json) and independent audit. The diagram was checked against the actual demand and publication order. Hosted Mermaid rendering remains untested.
