# RT-33 record-result claim identity and ordinary verification reuse

**Registry study ID:** `backend-claim-correspondence`, criterion c4.

**Experiment:** `RECORD-CLAIM-REUSE-01`

**Status:** Completed for the exact fixture. The original criterion remains open.

**Baseline:** `d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`

**Evidence type:** Executable Toolchain requests, published obligation records, captured solver wire and exhaustive finite replay.

## Problem and hypotheses

Can an ordinary result be reused across a differently authored contract when the record verifier renders the same arithmetic? A record constructor here returns `value = sample` and `tag = 1` for one `U8` input. A and B claim those two equalities in different field order. The record type and canonical body are fixed. Changing the predicate changes the exact provided and public contract and therefore its selected implementation and interface identities. A third claim requires `tag = 2` and is false on the entire input domain.

The [protocol](RECORD-CLAIM-REUSE-01/protocol.json) predicts independent exact proof scope for B, despite identical arithmetic, and rejection of the third claim. The [version-only control](RECORD-CLAIM-REUSE-01/version-control-protocol.json) predicts solver memo reuse when the package version changes while the implementation and claim stay fixed. Stale reuse, inconsistent freshly built obligations or a reported witness incompatible with the source would falsify the corresponding predictions.

## Prior art and alternatives

The [sequence rebinding experiment](RT-33-SEQUENCE-PIN-REUSE.md) holds the consumed rule fixed and changes the selected provider. The [F32 verifier-artifact study](RT-33-F32-VERIFIER-ARTIFACT-REUSE.md) changes the Z3 binary with the same reported version. The [consumed state build experiment](../../toolchain-and-collaboration/RT-11/RT-11-CONSUMED-STATE-BUILD-VERIFICATION.md) changes a projected mutation constraint in the native build pipeline. This study changes the consumed predicate on a literal record result and tests the ordinary preview and commit. A memo cache keyed exclusively by the rendered arithmetic would allow reuse from A on the first B check. The state cache also uses the generated job and relevant structure identities. [Record-result generator](../../../draft/src/server/record_result.rs) · [State verifier and cache](../../../draft/src/server/state_solver.rs)

## Experiments and assumptions

The ordinary workflow publishes A, reopens it and advances one draft to version 2 with no object change. It previews the version-only draft and separately reopens the original publication for the B edit. The B change set removes the old selected binding, function, interface and contract using expected identities where required. It sets version 2 and binds a newly authored implementation with the identical source body and B contract. The next edit preserves the same body and selects the wrong contract at version 3. Separate empty catalogs author each exact subject directly. Publication records are compared by obligation and toolchain digests. Whole snapshot identities can differ because the stored run includes its check timestamp.

```mermaid
flowchart LR
    A[Publish A with tag 1 claim] --> V[Reopen and advance version only]
    A --> B[Reopen and bind reordered B claim]
    V --> H[Reuse two exact state results]
    B --> C[Check B against direct fresh B]
    C --> F[Compare both saved proof roles]
    C --> D[Rebind false tag 2 claim]
    D --> X[Fresh counterexample and commit refusal]
    B --> W[Separate wire capture]
    D --> W
    W --> O[Ground against the finite U8 oracle]
```

The main comparison uses the pinned solver directly. A separate standard stream-forwarding experiment archives requests from the same edited workflow and from fresh catalogs. The checker compares exact normalized requests after removing the supervisory timeout and the response sentinel. It grounds each selected query at every input from 0 through 255 and uses the independently computed tuple `(sample, 1)` for the body. The false claim expects `(sample, 2)`. The two positive bodies share one formula, and the wrong claim generates a second. Each query runs in two proof roles. Requests are deduplicated within each subject for independent replay.

**Fixture:** The [canonical input JSON](RECORD-CLAIM-REUSE-01/bodies.json) stores the body, types and exact predicates.
**Tool versions:** CPython 3.12.14 on Linux x86-64, the LLMLang executable built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and Z3 4.13.3. The [two raw receipts](RECORD-CLAIM-REUSE-01/) record tool and source identities, obligation contexts, solver counts and captured requests.
**Expected output:** Exit zero in both runners and one audit summary per receipt, each with three exact subjects, two query shapes and 768 grounded checks.

## Results

| Preview and commit | Direct Z3 starts per request | Reused role rows per request | Ordinary result |
| --- | --- | --- | --- |
| A first / A repeat | 2 / 0 | 0 / 2 | Both verified. A publishes. |
| Version-only A preview / fresh version-only A | 0 / 2 | 2 / 0 | Exact same role rows. The warmed control remains uncommitted. |
| Edited B first / B repeat | 2 / 0 | 0 / 2 | Both verified. B publishes with two new obligation and context identities. |
| Fresh B first | 2 | 0 | Same direct role rows and same published obligations and context as edited B. |
| Wrong first / wrong repeat / fresh wrong first | 2 / 2 / 2 | 0 / 0 / 0 | Both roles reject on each preview. Both warm edited and fresh commits return `VerificationFailed`. |

The direct Z3 counts come from ordinary solver request spans within each preview. The wrapped edited and fresh requests match per role after removing supervisory fields. A and B have identical arithmetic bytes in that comparison. Both still use distinct exact contract, implementation, interface, obligation and verification-context identities. The failure model is `sample = 0` with actual `(0, 1)` and expected `(0, 2)`. Independent grounding returns 256 UNSAT for each of A and B, and 256 SAT for the wrong claim. All 768 assignments per seed, across three exact subjects and two unique formulas, match the enumerated source and contract. No latency was measured. The table records the categorical counts directly.

| Scoped criterion | Recomputed evidence | Remaining work |
| --- | --- | --- |
| c4 · Changed exact claim and local reuse | Two new B solver requests with two fresh-applicable roles, identical normalized A/B arithmetic and distinct own B proof contexts. Version-only edit retains both same-claim results. | Compare other consumed-premise forms and alternate applicable production verifier artifacts. |
| c4 · Fresh cross-check and false-claim refusal | Same matched B obligations and solver inputs across edited and fresh catalogs. Wrong tag is rejected with matching source-grounded witnesses. [Seed 37](RECORD-CLAIM-REUSE-01/evidence-37.json) · [Seed 91](RECORD-CLAIM-REUSE-01/evidence-91.json) | General record expressions, distinct provided/public semantic refinement, and alternate renderer coverage remain open. |

## Limitations

The maintained record-result generator requires equality of the provided and selected contract IDs for this native route. The experiment changes both together and establishes impact on the selected scope. It does not isolate provided contract versus public contract individually. The native state renderer is built into the prepared server. No independently loadable renderer was selected in this study, so renderer-version invalidation remains unmeasured here. A same-renderer semantic edit and an applicable verifier implementation change are different controls. The Toolchain's direct successful proof records carry trusted solver verdicts without independently checked certificates. The exhaustive replay covers this `U8` body and its exact formulas without establishing general translation soundness.

## Decision boundary, draft impact and reproduction

The evidence applies to one ordinary backend route. No change to ADR-082, ADR-083 or gate acceptance is proposed. Run from the pinned checkout with the study files and the prepared Z3 runtime library visible to the solver.

```sh
study=research/formal-verification/RT-33/RECORD-CLAIM-REUSE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json"
```

The audit checks the two archived runs and compares stable result fields. The comparison omits timestamp-derived snapshot identities, transport timeout values and the separate temporary wrapper's toolchain digest. The unwrapped toolchain digest remains in the comparison. The workflow diagram was checked against the request sequence. Hosted rendering and external review are pending.
