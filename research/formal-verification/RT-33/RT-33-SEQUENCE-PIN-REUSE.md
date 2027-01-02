# RT-33 — Ordinary byte-sequence proof reuse under a provider rebind

**Registry study ID:** `backend-claim-correspondence`, c3 and c4

**Research item:** RT-33 / `SEQUENCE-PIN-REUSE-01`

**Status:** Completed for one ordinary byte-prefix caller and two provider versions. Both broader criteria stay open.

**Baseline:** `d398b421bec056fb77623fd530581dceac4bc60f`

**Evidence type:** Executable ordinary Toolchain, actual SMT inputs and an independent bounded sequence oracle.

**Decision status:** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

## Problem and hypotheses

When a published provider changes, an ordinary caller can retain its source and required Contract while acquiring a different exact callee and proof context. The [registered protocol](SEQUENCE-PIN-REUSE-01/protocol.json) asks whether a maintained non-scalar verification route gives the updated call its own obligation and directs proof reuse to the selected provider. A fresh matched verification must agree with the rebound one. A wrong accumulated sequence or an unchanged call obligation after rebinding would falsify the tested correspondence.

The fixture uses the maintained initialized-byte prefix example. `dst` is the storage and `prefix` the current initialized size. When the prefix is shorter than capacity, the procedure initializes the element at the prefix with the supplied byte, then returns prefix plus one. When the prefix is at capacity it preserves the storage and returns the prefix. The initial and replacement bodies arrange the same predicate in opposite branch order and use commuted addition. The separately authored control writes the constant 7 instead of the provided byte.

## Prior art and alternatives

The [initial ordinary route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) replays the maintained positive and negative [byte-prefix fixture](../../../draft/build/server/tests/byte_prefix_target.py). It identifies solver countermodels in the sequence checker. The [I64 consumed-premise experiment](RT-33-I64-CALL-PREMISE-REUSE.md) exercises a different scalar backend and changes the caller's required contract. The new case holds the caller implementation and the exact consumed rule fixed while changing the selected provider version. It compares complete fresh and reused obligation identities rather than checking only acceptance.

The maintained solver runs Z3 with a local proof receipt keyed by the query and role context. The verifier can reuse a prior successful body check for the exact replacement provider while generating a distinct saved call compatibility obligation for that provider. A generic call-site key without applicable provider or contract identity could miss this distinction. [Ordinary sequence solver](../../../draft/src/server/sequence_proof.rs) · [Verification obligation persistence](../../../draft/src/server/verification_runs.rs)

## Method and assumptions

Each provider is authored and published through the normal workspace calls. The caller initially pins A. After verification and exact repeat, an ordinary change set pins B with A as the expected predecessor. The same edited caller repeats and receives an unused local declaration. A separate empty catalog imports the two exact provider packages and authors the equivalent B consumer to force an independent check. Every positive caller has both the relevant provider body check and the call refinement row. The saved call compatibility obligation separately identifies the caller, provider, required contract and verification context.

```mermaid
flowchart LR
    P["Ordinary provider A and B publications"] --> V["Check each supplied append body"]
    S["One exact caller implementation"] --> A["Pin A"]
    A --> B["Rebind only the versioned dependency to B"]
    V --> B
    B --> W["Distinct B call compatibility obligation"]
    F["Independent clean catalog with exact B snapshot"] --> C["Fresh B body query and call validation"]
    C --> W
    M["Wrong-byte provider under same claim"] --> R["Solver countermodel and commit refusal"]
```

The diagram shows how B's already checked body can be reused at the rebound caller while its saved call scope is distinct from A. The fresh catalog emits a solver request for B. A forwarding process captures the exact input bytes before sending them to real Z3. The audit separately rechecks each stored payload and grounds the complete violation query on capacities 1 through 4, every prefix from zero through capacity, and three provided byte values 0, 7 and 17. It uses a list update to predict the initialized storage and prefix and compares the solver countermodel verdict for each grounding. A change confined to the timeout field would leave the normalized transport identity intact. The input archive preserves exact original timeout values.

**Fixture:** [Canonical JSON bodies](SEQUENCE-PIN-REUSE-01/bodies.json), [ordinary runner](SEQUENCE-PIN-REUSE-01/check.py), [exact captured requests](SEQUENCE-PIN-REUSE-01/queries/) and [bounded grounding audit](SEQUENCE-PIN-REUSE-01/audit.py).

**Tool versions:** CPython 3.12.14, Linux x86-64, the pinned Toolchain executable, and actual Z3 4.13.3. Exact server, Z3 and Boogie digests appear in the receipts. Boogie is configured for the unchanged server environment. The measured route is the sequence solver.

**Expected output:** Exit zero, preserving production scope and ordinary results plus a separate finite replay of 126 grounded checks.

## Completion criteria and observations

| Scoped test | Falsifier | Observed result and independent evidence | Remaining work |
| --- | --- | --- | --- |
| c3 exact provider and wrong-byte control | A changed provider's body uses an incorrect rule or a wrong-byte publication is accepted. | Both correct bodies produce verified ordinary body and public checks, then publish. The wrong-byte body reports `UNKNOWN` with a definite countermodel and its required commit returns `VerificationFailed`. The exact captured Z3 query replays SAT. Grounded A and B each yield 42 UNSAT. The wrong-byte control yields 20 SAT and 22 UNSAT. | Wider sequence types, native artifacts and checked solver certificates remain separate. |
| c4 rebound binding and applicable reuse | Rebinding keeps A's old obligation identity or relies on the old A proof scope. | The unchanged caller and required Contract bind a new B implementation, producing a distinct exact call obligation and context. B's already verified body receipt applies on rebinding, exact repeat and unselected edit. These three requests start zero direct solver calls. Initial A and exact A repeat likewise reuse A's prior provider check. | Repeat with the renderer and verifier changes and other supported consuming profiles. |
| c4 cold independent comparison | A fresh B check returns a different obligation, sends a mismatched query or reports a different result. | The independently imported B provider supplies the same exact call obligation and context, with one direct body verification query matching the original B provider wire. The selected call refinement does not start separate I/O. Both B consumer routes publish. | No independent proof certificate is produced for these solver-reported verdicts. |

The [first raw receipt](SEQUENCE-PIN-REUSE-01/evidence-37.json) and [second seed](SEQUENCE-PIN-REUSE-01/evidence-91.json) preserve the production role records, obligation identities, statuses, direct request counts and exact transport hashes. The [finite grounding ledger](SEQUENCE-PIN-REUSE-01/grounded.json) retains all sampled inputs and expected and actual observations. The output contains no latency data. The table and workflow explain the categorical outcomes and their denominators.

## Limitations and decision boundary

This is exact ordinary evidence for one fixed byte-sequence predicate and its two selected providers. It records SAT and UNSAT from the actual solver and independently checks finite assignments on the captured violation queries. It supplies no complete independent translation proof, arbitrary sequence coverage, soundness theorem, native-code witness or proof of general incremental soundness. In particular, zero fresh solver requests for B means the already checked B body remained applicable. The saved obligation IDs are the evidence that the call changed scope. The observed roles and contexts identify B as the proof subject after rebinding. Request counts alone cannot identify that subject.

Preserve exact call scope independently of the implementation-evidence cache when qualifying a wider backend. A future cache or verification renderer can reproduce this discriminator by keeping the A and B body receipts separate, reconstructing the exact B call obligation and checking the matched fresh route. Misapplicable premise or unsupported renderer outcomes still require their own bounded tests.

## Reproduction and traceability

```sh
study=research/formal-verification/RT-33/SEQUENCE-PIN-REUSE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$Z3" "$BOOGIE" "$out/$seed-wire" > "$out/$seed.json" || exit 1
  cmp "$study/evidence-$seed.json" "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/$seed.json" "$out/$seed-wire" "$Z3" > "$out/$seed-grounded.json" || exit 1
  cmp "$study/grounded.json" "$out/$seed-grounded.json" || exit 1
done
```

The two seeded runs reproduce the scoped records, captures and independent grounding ledger. The diagram was checked against the measured request order. Hosted Mermaid rendering remains untested. This work adds evidence to the [stage 1 backend correspondence record](../../research-management/registry/stage-1.json) and the [review and verification gate](../../../PLAN.md#review-and-verification-gates). No migration or language decision changes.
