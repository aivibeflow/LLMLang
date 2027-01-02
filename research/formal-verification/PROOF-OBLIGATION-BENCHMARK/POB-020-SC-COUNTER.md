# POB-020 — Ordinary bounded proof of two SeqCst increments

**Registry study ID:** contract-corpus-routing · c3

**Research item:** POB-020-SC-COUNTER

**Status:** Completed for the exact bounded model, mandatory publication checks and hosted samples

**Decision status:** Exploratory

**Baseline:** 341e984f3976185cbcd00f98bedc462025aeb7d9, with ordinary Toolchain source a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1

**Evidence type:** Executable ordinary bounded concurrency checker, exact extracted jobs, independent SC enumeration and hosted observations

**Updated:** 2026-12-20

## Problem and hypotheses

[POB-020](cases/POB-020.json) asks whether a counter initialized to zero reaches two when two increment operations complete once each. The scope is the six sequentially consistent interleavings of each thread's two slots. The positive variants place an atomic increment at opposite slots. The negative splits a load and a later store of the loaded value plus one, so two writers can overwrite the same increment.

The ordinary checker verifies both atomic variants under the selected primitive assumptions and publication succeeds. It rejects both roles for the unchanged full claim on the split variant. The rejected outcome contains two observations of one. Independent enumeration finds four lost increments in the six benchmark schedules. The native sample observed only permitted outcomes and did not encounter the split variant's failing schedule.

## Formal model and assumptions

Each participant performs its first and second slots in order. The reference uses an ordinary SeqCst load followed by SeqCst fetch-add, which linearizes at the second slot. The alternative performs fetch-add at the first slot and a SeqCst fence at the second. Its fence orders execution but does not write the counter. The mutation writes its own earlier load plus one. No other writes occur, and every update keeps or increases the counter in this two-operation zero-initialized domain.

To observe the final value through the maintained scoped-thread extractor, both participants add a SeqCst read after their second slot. At least one of these reads follows the second counter update. Because the counter is nondecreasing, the maximum of the two observed values is the exact final value in every admitted trace. The wrapper returns 4 × worker-read + parent-read after join. The base schedule is the projection that removes both added reads. Thread start failure is outside the two-completed-operations premise and has its own result −1.

```mermaid
flowchart LR
    S["Two ordered slots per thread"] --> H["6 benchmark interleavings"]
    S --> O["Append one observation per thread"]
    O --> X["20 instrumented SC interleavings"]
    X --> R["Final value is the greater observation"]
    R --> G["Ordinary required packet guarantee"]
    X --> W["Independent replay of rejected SC and RF trace"]
    H --> W
```

The direct model enumerates the two original slot lists and the separate instrumented pair. The instrumentation can change native timing, but every base schedule is still represented by an instrumented linear extension. All packet counts refer to the explicitly selected finite model or hosted sample.

## Prior art and alternatives

The [Dafny and C11 history study](../RT-07/RT-07-DAFNY-CONCURRENT-FRAME-HISTORY-2026-11-25.md) covers deliberate schedules using real C11 atomics and a separate Dafny model. This study exercises ordinary LLMLang source extraction, proof and mandatory admission for actual LLMLang scoped-thread subjects. It uses a new read-linearized alternative and preserves the exact built-in provider snapshot. The maintained [host-thread tests](../../../draft/build/server/tests/host_threads_target.py) cover related publication and atomic shapes. This experiment selects the POB-020 rule and preserves its exact lost-update witness and independently reconstructed denominator.

Observing a single local post-update read could understate the final counter after the other participant finishes. Using only the greatest of the two reads is justified by the present monotonicity and zero-initialization premises. A profile with resets or decreasing writes needs a different observation.

## Experiments and method

**Fixture:** [Preregistered protocol](POB-020-SC-COUNTER/protocol.json), [canonical bodies](POB-020-SC-COUNTER/bodies.json), [ordinary runner](POB-020-SC-COUNTER/check.py), [SC audit](POB-020-SC-COUNTER/audit.py), and the [exact hosted SPG package](POB-020-SC-COUNTER/primitive.tar.gz) with [member hashes](POB-020-SC-COUNTER/primitive-identity.json).

**Tool versions:** CPython 3.12.14 and Rust 1.85.1 on Linux x86-64. The ordinary bounded concurrency model is llmlang.adr-052.bounded.v1. Preserved tool hashes include the pinned Boogie and Z3 of the ordinary setup. The selected bounded concurrency role enumerates its extracted model within the Toolchain.

**Expected output:** Exit zero. Exact contexts and jobs repeat with the archived provider, the independent audit confirms every history, and each native sample is inside its ordinary packet domain.

The runner captures the exact extracted initial state, event kinds, order, operands, projected result and primitive bindings for both roles. The audit independently reconstructs those jobs, enumerates all order-preserving shuffles, and checks the reported result sets and rejected witness's sequential order, read-from map, modification order, observations and final counter.

## Completion criteria and observations

| Case and criterion | Exact bounded result | Ordinary role and gate |
| --- | --- | --- |
| Write-linearized atomic increment | 0/6 base and 0/20 extended histories lose an increment. Normal packets are 6, 9 and 10. | Both roles VERIFIED. Stored evidence is PROVED_UNDER_ASSUMPTION. Published. |
| Read-linearized atomic increment | 0/6 base and 0/20 extended histories lose an increment. Normal packets are 6, 9 and 10. | Both roles VERIFIED under the same conditions plus the exact fence premise. Published. |
| Split load and store | 4/6 base and 12/20 extended histories lose an increment. The additional packet is 5. | Both full roles REJECTED and the required gate returns VerificationFailed. The same body publishes under a truthful weaker packet-domain claim. |
| Exclude start failure in the reference | The explicit failed-start result is −1. | Both roles reject and the required gate fails with the distinct thread_start_failure witness. |

The ordinary mutant witness starts with both loads reading initialization. Its SC order is parent load, worker load, worker store, worker observation, parent store, parent observation. The worker and parent then observe their own write of one, respectively. This projects to the original benchmark schedule with two reads before either write and proves a violation of the bounded final-state requirement under the specified primitive assumptions.

The [seed 37](POB-020-SC-COUNTER/evidence-37.json) and [seed 91 receipts](POB-020-SC-COUNTER/evidence-91.json) preserve all exact extracted jobs, logical witnesses and scope hashes. The [independent audit output](POB-020-SC-COUNTER/audit.json) records the 18 base and 60 extended variant histories. The table conveys the exhaustive denominators without a timing chart.

## Limitations and decision boundary

Both fixed-provider runs load ordinary O0 and O3 artifacts for the two correct publications and the weaker truthful split publication, with 64 calls per artifact. Across these 768 calls, 766 returned packet 9 and two returned packet 6. No native result was 5 or −1. The observation neither forces nor covers every native schedule. Each artifact is reported unchecked. The ordinary checker separately establishes a conditional source-model result, with primitive implementation, contract and runtime digests present in every report. It supplies no machine-checked translation or full hardware memory proof.

Independently reconstructed provider publications [seed 37](POB-020-SC-COUNTER/independent-publication-37.json) and [seed 91](POB-020-SC-COUNTER/independent-publication-91.json) gave equal primitive assumptions, ordinary extracted jobs and witnesses, with different published snapshot and saved obligation context identities. Re-importing the same archived SPG package into fresh catalogs reproduced all exact ordinary IDs. Repetition relies on exact provider scope, not the textual version alone.

This comparison supports one finite ordinary route in the [Stage 1 criterion](../../research-management/registry/stage-1.json). Further profiles, general concurrency and proof-to-binary correspondence remain open under [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md) and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Reproduction and traceability

Run from the repository root. Supply the recorded tool executables and their runtime libraries. The runner validates all extracted package files before import. The audit validates each native sample against the allowed packet domain, while the comparison drops the scheduling samples and image metadata.

```sh
study=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-020-SC-COUNTER
out=$(mktemp -d)
tar -xf "$study/primitive.tar.gz" -C "$out"
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" "$RUSTC" "$BOOGIE" "$Z3" \
    --primitive "$out/primitive" > "$out/$seed.json" || exit 1
  python3 -B "$study/audit.py" "$out/$seed.json" > "$out/$seed-audit.json" || exit 1
  diff -u <(jq -S 'del(.native)' "$out/$seed.json") <(jq -S 'del(.native)' "$study/evidence-$seed.json") || exit 1
  diff -u <(jq -S 'del(.native)' "$out/$seed-audit.json") <(jq -S 'del(.native)' "$study/audit.json") || exit 1
done
```

The independent SC comparison and exact archived-provider replay reproduced the ordinary evidence. Diagram claims were checked against the resulting data. Hosted Mermaid rendering and separate human peer review were not performed.
