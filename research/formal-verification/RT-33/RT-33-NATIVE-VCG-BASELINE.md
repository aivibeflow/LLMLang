# RT-33 — Frozen scalar baseline for native obligation generation

**Status:** Frozen scalar component of the initial [VCG-01](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) baseline.

The [state and native route inventory](RT-33-NATIVE-VCG-ROUTE-INVENTORY.md) completes the initial frozen VCG-01 cohort by adding the existing production admission and failure paths. Wider parity is assessed by the later VCG stages.

[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) adopts LLMLang-owned Verification IR and native verification-condition generation (VCG). A verification condition is a formula whose validity discharges a specific source obligation under declared premises. The [research protocol](NATIVE-VCG-RESEARCH.md) requires independently justified source expectations and a paired baseline before replacing any current backend. This study freezes a selected sequential I64 cohort and checks what the legacy route actually reports. It asks which obligations and positive or negative controls a future native route must preserve, and which apparent errors have a different purpose.

The replay reads exact inputs from `ecc29f95d1e2f01d26dbdc6d0af3b700bf82efcc`. It records the captured inputs and the rehosted independent observation inputs separately. Each file digest matches its predecessor's receipt. Running locked Boogie and Z3 rechecks the exact procedures and normalizes the disposition. Observations here include intentionally failing assertions that exhibit a witness in an admissible input domain. Such a witness is a successful non-vacuity control. The unchanged source body and each public refinement premise have separate identity and outcome.

```mermaid
flowchart LR
    S["Pinned source, contracts and intended observations"] --> C["Exact archived legacy procedure"]
    S --> O["Independent source observation and controls"]
    C --> R["Replay capture and count each procedure result"]
    O --> H["Rehost the same body with independent observations"]
    H --> R
    R --> M["Classify body, refinement, and domain witness"]
    A["Original Toolchain publication and witness report"] --> M
    M --> F["Freeze paired baseline for later native VCG"]
```

The lower input is the original Toolchain admission boundary. A raw modular solver result and the original source-replayed or contract-confirmed disposition are separate observations. The runner excludes solver times and solver resource counts from the normalized comparison.

## Baseline results

| Archived cohort | Exact Boogie inputs | Verified procedures | Raw error procedures | Among the errors, explicit input-domain witnesses |
| --- | ---: | ---: | ---: | ---: |
| [Full-range scalar correspondence](RT-33-SCALAR-WIDE-CORRESPONDENCE.md) | 6 | 6 | 9 | 0 |
| [Ordered arithmetic errors](RT-33-I64-TWO-ERROR-ORDER.md) | 6 | 24 | 8 | 0 |
| [Public implementation refinement](RT-33-I64-PUBLIC-REFINEMENT.md) | 5 | 16 | 4 | 0 |
| [Outcome-specific overflow refinement](RT-33-I64-ERROR-REFINEMENT.md) | 4 | 12 | 20 | 16 |
| [Checked call premises and error propagation](RT-33-I64-CALL-ERROR.md) | 4 | 21 | 27 | 24 |
| **Total** | **25** | **79** | **68** | **40** |

There were 147 completed procedure dispositions. The solver trace prints a count totaling 236 backend proof assertions. That count is specific to the legacy lowering and instrumentation. It cannot measure completeness of source obligations. The full-range cohort's nine expected failing postconditions include six deliberate non-vacuity checks under its own probe names. The explicit input-domain witness column counts only the legacy domain procedures tagged by their source, not every intentional failure.

The independently stated source observations distinguish successful and checked-error branches, including zero versus overflow at a shared boundary. The selected weakened-contract case contains two emitted bodies. The replay uses the declaration with the broadened provided outcome and narrower public outcome, retaining both as backend facts. The checked-call archive exposes a raw backend body error with no source-confirmed failure kind. Its original Toolchain report is `UNKNOWN` and publication was refused. The separate rejected calls have a source-confirmed caller postcondition or callee precondition failure. The archival [verdict controls](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md) also retain conditional native assumptions, unsupported coverage, an executable launch failure, and timeout and retry outcomes. Only the listed Boogie inputs were freshly executed in this study.

The [stateful SQLite and TLC replay](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md), [native ABI replay](../../language-design/RT-01/RT-01-T50-STEP-CORRESPONDENCE.md), and [scheduler refinement](../../language-design/RT-01/RT-01-T55-SCHEDULER-REFINEMENT.md) are pinned as separate candidate sources for admitting state, machine effects and temporal obligations. Their backend contracts and observation rules need distinct qualification. This baseline can be compared with a direct typed route and a checked source semantics oracle under the same bounds. A simpler procedure-count comparison would omit assertion roles and allow an unreachable-domain proof to displace a required positive witness. A later comparison needs to record per-source obligation generation, absence or wrong polarity, recognized tool errors, source witness confirmation and evidence strength. No native generator, checker migration or required CI change is part of this result.

## Reproduce

Use CPython 3.12.14, Boogie 3.5.5 with .NET 8.0.419 and Z3 4.13.3-1 from the [locked Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [checker](NATIVE-VCG-BASELINE-01/check.py) reads exact Git blobs. The [receipt](NATIVE-VCG-BASELINE-01/evidence.json) stores procedure identities, expected role outcomes, input digests, verifier tooling and original policy evidence. Boogie uses a 30-second limit and a 100-second enclosing process timeout for each exact file.

```sh
fixture=research/formal-verification/RT-33/NATIVE-VCG-BASELINE-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" "$BOOGIE" "$Z3" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produced byte-identical receipts. The diagram was checked against the archived and freshly executed paths. Hosted rendering and independent human review remain pending.
