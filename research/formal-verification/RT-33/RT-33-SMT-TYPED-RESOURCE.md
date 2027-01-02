# RT-33 typed workspace recovery after a native solver resource limit

**Registry study ID:** `smt-32-37-integration`, criterion c3.

**Experiment:** `SMT-TYPED-RESOURCE-01`

**Baseline:** `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13`

**Status:** Completed for the exact typed workspace fixture and Z3 numerical budget. The original criterion remains open.

**Evidence type:** Executable Toolchain API requests, actual solver responses, independent finite replay and published verification-run summaries.

**Decision status:** No decision requested.

## Problem and hypotheses

Does an ordinary verification request treat Z3 resource exhaustion as inconclusive and recover on the same workspace and solver process? The [preregistered test](SMT-TYPED-RESOURCE-01/protocol.json) expects an authentic resource-related `UNKNOWN` under a strict numerical budget. It expects the normal typed commit to refuse both subjects at that point. The identical typed request can subsequently use a higher resource allowance and should agree with a fresh independent verification. A stale result, fabricated status or published proof based on the budget-limited result would falsify the corresponding prediction.

## Prior art and alternatives

The [typed command profile](RT-33-SMT-TYPED-COMMAND-PROFILE.md) checked a local Boolean adapter, including exact command transport and pre-dispatch byte and command caps. The [Boolean supervisor replay](RT-33-SAT-BOOLEAN-BOUNDARY.md) distinguished an expired deadline from interruption and checked recovery in a supervisor harness. The [ordinary F32 solver deadline fixture](../../../draft/build/server/tests/solver_recovery_target.py) holds a reply and tests restart. This study sends ordinary workspace requests and measures a resource refusal emitted by Z3 itself. Resource counting and elapsed deadline handling remain separate controls.

## Formal model and assumptions

A subject denotes one exact typed workspace and two selected result obligations. An arithmetic SAT response denotes a violation, UNSAT denotes no violation, and UNKNOWN carries no proposition about the subject. The internal budget influences the decision process while the effective typed claim is held fixed.

## Experiments and method

The [ordinary record-result fixture](RT-33-RECORD-CLAIM-REUSE.md) returns two U8 fields from a literal constructor with `value = sample` and `tag = 1`. A claims this exact result and the other subject claims `tag = 2` with the same body. The contract routes cover the provided body and the selected public contract. This yields two proof-role checks with the same arithmetic per request. The complete input range is 0 through 255. The independent oracle computes the literal tuple for every input and checks both normalized requests separately against an unwrapped Z3 invocation. SAT denotes a violation of the claim.

```mermaid
flowchart LR
    A[Typed verify or commit of pinned workspace] --> P[Ordinary record-result verifier]
    P --> S[Existing SMT-LIB solver supervision]
    S --> Z[Real Z3 with selected numeric budget]
    Z --> U[UNKNOWN plus backend resource reason]
    Z --> D[Definitive solver response at default budget]
    U --> R[Ordinary commit refusal]
    D --> F[Compare same-child retry with fresh wrapped and direct checks]
    F --> M[Independent finite grounding and published attempt audit]
```

The numerical budget limits internal Z3 work, with no time unit. A transparent fixture-only launcher forwards the original SMT-LIB and adds `(set-option :rlimit 1)` immediately before each actual `check-sat` for the limited requests. It returns the solver's response as received and logs both the original and effective streams. After a limited preview, repeat and commit attempt, a local fixture control switches the value to zero, which disables that numerical limit. The public request and existing server deadline stay fixed. The normal supervisor still emits its timeout setting and retrieves the reason for an UNKNOWN reply. No response is withheld.

The [additional control protocol](SMT-TYPED-RESOURCE-01/direct-control-protocol.json) compares a fresh prepared service with the transparent launcher and a separate fresh service with the actual Z3 executable directly. Local proof entries, run statuses, exact obligation identities, process continuity and the persistent status history are checked as distinct outcomes.

## Results

| Exact case, per seed | Low budget, first/repeat/commit | Retry with numerical budget disabled | Normal repeat and publication |
| --- | --- | --- | --- |
| Correct A | Six authentic Z3 UNKNOWN answers with `max. resource limit exceeded`. Ordinary previews are UNKNOWN, commit returns `VerificationFailed`, and the cache has zero proof entries. | Same live child performs two actual checks returning UNSAT. The body and public roles verify, matching both fresh services. | Repeat uses two proved rows with zero direct calls. Commit publishes with both exact verified obligation identities. |
| Wrong tag | Six authentic Z3 UNKNOWN answers with the same reason and the same inconclusive Toolchain disposition. Commit is refused and the cache remains empty. | Same live child performs two actual checks returning SAT. The returned model has sample 0, actual tag 1 and expected tag 2. Both roles reject, matching both fresh services. | Each repeat and commit performs two checks. The fault remains rejected and yields no reusable proof row. |

The two seed replays give 12 exhausted solver calls per seed, each paired with one actual request for the backend reason. Normalized solver payloads match before and after the resource change for each of the two exact subjects. The independent replay gives 256 UNSAT groundings for A and 256 SAT groundings for the wrong claim per seed. The typed role rows and published obligation identities match the corresponding direct fresh service. [Seed 37](SMT-TYPED-RESOURCE-01/evidence-37.json) · [Seed 91](SMT-TYPED-RESOURCE-01/evidence-91.json)

The recovered correct package preserves six historical `UNKNOWN` attempt records and six `VERIFIED` records over the same two obligation IDs. The fresh correct package preserves six `VERIFIED` records. None of the records contains a certificate. Historical auditability and reusable proved rows are different quantities. The first unlimited retry did fresh solver work and the following verified preview reused two rows. [Independent evidence audit](SMT-TYPED-RESOURCE-01/audit.py)

## Limitations

The observed `verify_workspace` and `commit_workspace` schemas expose workspace, expected revision and an optional process-case flag. This exercise configures the numerical budget at the local solver launch boundary. The current c3 coverage does not include a public resource negotiation command, client-requested in-flight cancellation, memory caps, or other solver profiles. The fixture tests native Z3 resource exhaustion on two small synthetically authored formulas and trusts Z3 for raw statuses, with the finite oracle independently checking both formulas and any recorded models. The wrapper belongs to the fixture and no production code or gates change. The counts and evidence are categorical, with no timing chart.

## Reproduction and decision boundary

**Fixture:** [Preregistered exact inputs and tool source pins](SMT-TYPED-RESOURCE-01/protocol.json), with the [prior canonical body](RECORD-CLAIM-REUSE-01/bodies.json).

**Tool versions:** CPython 3.12.14, the prepared LLMLang server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and Z3 4.13.3 on Linux x86-64. Exact server and solver SHA-256 values are retained in the ledgers.

**Expected output:** Six limited checks per subject with the same exact resource diagnostic, matching unwrapped fresh results after retry and 512 exhaustive checks per seed.

```sh
study=research/formal-verification/RT-33/SMT-TYPED-RESOURCE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$Z3" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json"
```

Run with the pinned Z3 runtime library visible to both solver routes. The audit pairs the exact SMT-LIB request with each raw status, confirms that only the resource option is added and verifies the expected recorded status and cache boundary. It disregards supervisory timeout differences when comparing seeds. The workflow diagram was compared to observed request order. Hosted rendering and independent human review remain pending.

## Draft impact

The result supplies ordinary typed evidence for the resource-exhaustion cell of c3. Full typed capability and evidence negotiation, in-flight cancellation, and supported transport profiles retain their open scope under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).
