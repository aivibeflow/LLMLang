# RT-33 frozen state and native admission baseline

[VCG-01](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) calls for identifying obligations that a replacement generator must preserve and freezing positive and negative cases. The [scalar baseline](RT-33-NATIVE-VCG-BASELINE.md) covers 25 exact Boogie inputs and their independent source expectations. This follow-up checks the ordinary server's route inventory and exercises its current state, sequence and native evidence boundaries with maintained test cases. It asks which failure and publication observations would disappear if the baseline tracked only scalar solver verdicts.

## Scope and method

The source pin is `313ef05789dc3d98fbfc567f73fe8e853586118f`. The runner locates the exact function that collects provided-body, public-refinement and pinned-call requirements. The server then builds jobs for scalar, float, state and concurrency checks. Other routes attach primitive assumptions, syscalls, sequence proofs, pointer-origin evidence or exact native cleanup receipts. Static route identification establishes that the specified source paths are present. It does not demonstrate that each route ran in every scenario.

```mermaid
flowchart LR
    SPG["Resolved SPG, bindings and contract rules"] --> Collector["Enumeration and per-route verification plan"]
    Collector --> Backend["Scalar, float, state and concurrency jobs"]
    Collector --> Local["Sequence, pointer and exact native evidence"]
    Backend --> Report["Typed dispositions and witness scope"]
    Local --> Report
    Report --> Gate["Normal verify and commit boundary"]
    Expected["Maintained independent scenario expectations"] --> Gate
```

The runner invokes the maintained test functions with a temporary server root per scenario. Their assertions supply the source-level oracles, including exact argument values, before/after states, field paths, proof obligations, build exports and admission failures. A wrapper records stable verify, commit and build observations. Successful edit requests retain hashes of their operation batches. Witness projections keep the implementation identity, exact caller or provider when reported, and relevant observations. The experiment excludes timing and transient workspace identifiers from the receipt and makes no throughput claim.

## Frozen cohort

| Test family | Oracle and discriminating observations |
| --- | --- |
| Composed constructor | Exact parent and nested records carry specific invariants. Constructor checks retain their field paths, and invalid record construction is refused. |
| Mutations | A permitted body preserves its stated observation boundaries. The oracle distinguishes a failed write or observation from a successful binding and compares native results where the maintained test builds an export. |
| Exclusive pinned call | With `lower = 1` and `upper = 0`, a changed caller sequence produces a pinned callee transition from `(1, 0)` to `(0, 0)`. A verified local transition is still reported when the failing callee transition blocks publication. |
| Staged observation | The maintained source asserts distinction between state at the visible observation point and state after a later update. The replay preserves the local check and any bound exact call premise. |
| Managed publication | Destination balance 50 is admitted for the exact transfer. Changing it to 51 yields an observed destination balance of 151 for amount 100. The publication invariant is rejected and the scalar body evidence remains conditional. |
| Native pointer provenance | Exact provider origins must be retained in both the body-conformance and public-refinement rows. A swapped route is refused by the ordinary commit gate. |
| Initialized byte prefix | The reference and reversed branch pass. The wrong write index, value, return length and inclusive capacity control each produce sequence countermodels and refuse publication. |

The seven fixtures yield 83 verification requests, 90 commit requests and 57 build requests, including warm queries and package setup. Forty-one commits publish and 49 refuse. Fifty-one builds succeed and six refuse. These are RPC counts. Several requests intentionally revisit a single subject, so the counts do not estimate independent function or contract coverage. The sequence cohort records an `UNKNOWN` proof disposition alongside countermodels. The state cases preserve `VERIFIED`, `REJECTED` and `UNSUPPORTED`. The receipt distinguishes both axes from RPC success.

Together with the frozen scalar replay and the [archived RT-36 verdict controls](../RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md), this completes the initial VCG-01 baseline. The archive covers F64, primitive assumptions, unsupported bodies, tool errors and timeouts. The [native ABI](../../language-design/RT-01/RT-01-T50-STEP-CORRESPONDENCE.md), [stateful joint ledger](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md) and [scheduler](../../language-design/RT-01/RT-01-T55-SCHEDULER-REFINEMENT.md) reports retain their exact separate oracles. The baseline is a frozen scope for subsequent route comparisons. Wider source correspondence, arbitrary SPG coverage and cutover remain obligations of the later stages.

## Reproduction

Use CPython 3.12.14 and the [pinned research Toolchain environment](../../language-design/RT-01/RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](NATIVE-VCG-ROUTE-INVENTORY-01/check.py) checks the corresponding source and test function identities and records the [receipt](NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json). Its report uses separate verification dispositions, RPC status and publication events. Both hash seeds reproduce the same receipt. The diagram was checked against the source routes. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/NATIVE-VCG-ROUTE-INVENTORY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" > "$out/route-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/route-$seed.json" || exit 1
done
```
