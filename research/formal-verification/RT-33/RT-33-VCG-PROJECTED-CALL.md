# RT-33 ordered effects of a pinned projected call

VCG-04 needs distinct obligations for provider conformance, caller refinement, frames and termination. In the initial scalar call, the [required contract and public outcome](RT-33-NATIVE-VCG-CALL.md) already have separately checked value and error rules. A stateful call also needs to account for each write and the exact receiver path. This study checks one exclusive call on a nested leaf in the existing Toolchain. It pairs the ordinary verification and native build route with an independent Lean model covering the projected writes.

## Rule and admitted fixture

The owner contains the leaf at `left.base` and a disjoint I64 field `reserve`. The exact provider stores 2 in `upper` and then 1 in `lower`. Its boundary checks include the observation invariant `0 ≤ lower ≤ upper`, the leaf write cap `upper ≤ 2` and the leaf exit condition that `upper` does not decrease. The caller additionally imposes a cap on the projected `lower` at writes and a distinct nondecreasing `lower` exit condition. The positive direct route assumes the matching entry invariant and both caps. The source adapter here is an artifact check over the fixed two-write body and scalar contract grammar. The Lean model uses mathematical integers with only constant writes, so intermediate arithmetic overflow does not arise.

```mermaid
flowchart LR
  Identity["Exact provider, required contract and component path"] --> Observe["Check leaf invariant at receiver observation"]
  Observe --> Upper["Write projected upper = 2"]
  Upper --> Lower["Write projected lower = 1"]
  Lower --> CalleeExit["Check the callee exit conditions"]
  CalleeExit --> CallerExit["Check caller obligations at their own boundaries"]
  Upper --> Frame["Preserve fields absent from the write sequence"]
  Lower --> Frame
```

Each write retains its index and fully qualified path. The frame theorem preserves any modeled field absent from the ordered sequence and composes sequences without deduplicating writes. It preserves `reserve` at the two provider write boundaries. A final-state summary could express the same leaf result but would lose the call observation and first-store obligation. The full ordered trace retains those checks and the distinction between callee and caller exit.

## Findings

| Check | Observation |
| --- | --- |
| Exact binding | The runner matches 39 state verification rows across the valid direct, aliased and staged callers and the invalid direct caller. Every matched row uses the exact callee, required contract and two-step receiver projection. There are 12 observation, 16 write and 11 operation-exit rows. |
| Independent model | Lean checks 12 theorem reports, including field preservation, ordered composition, the two write obligations, the callee and caller exit clauses and their composition for the positive direct call. |
| Lower write cap of zero | The first callee write leaves `lower = 0`. The second changes `lower` from 0 to 1 with `upper = 2`, and publication rejects it at that write. |
| Observation and exit controls | A prior write creates receiver state `(1, 0)` at observation even though the call reaches a valid exit. A later write takes `upper` from 2 to 1 and fails the enclosing caller result despite a verified callee transition. |
| Sibling frame control | A modeled extra write changes `reserve` and leaves both leaf fields intact. The native direct, aliased and staged functions each retain `reserve = 7` and yield leaf `(1, 2)` in the maintained probe at O0 and O3. |
| Unsupported routes | Staged alias, repeated direct call, repeated alias and guarded call remain explicitly refused by the maintained route. |

The [pinned scalar call rule](RT-33-NATIVE-VCG-CALL.md) checks required-call preconditions, result refinement and concrete provider conformance. This study adds a scoped projected frame and ordered effects. The [loop study](RT-33-NATIVE-VCG-LOOP.md) checks progress and decreasing rank independently of the event frame, and the [recursion study](RT-33-NATIVE-VCG-RECURSION.md) binds ranks and functional obligations to distinct source occurrences. Together they complete the initial modular VCG-04 studies across these profiles. A general source-to-VCG correspondence theorem, reusable effects for arbitrary calls and projections, alias analysis, mutual recursion and a production migration remain open. The fresh Toolchain route and independent checked model have a fixed-fixture correspondence. They do not establish a general theorem about server verification.

## Reproduction

Use CPython 3.12.14, Lean 4.36.0 and the existing Linux x86-64 research server with Boogie 3.5.5, Z3 4.13.3-1 and the repository's Rust 1.85.1 setup. The [runner](VCG-PROJECTED-CALL-01/check.py) pins its maintained test and archive inputs at LLMLang revision `dcdb667327fd19914d3e0f3a929a5a4e5680d604` and checks the server and solver binaries against the prior route receipt. The [Lean source](VCG-PROJECTED-CALL-01/Projection.lean) and [receipt](VCG-PROJECTED-CALL-01/evidence.json) preserve the rule, executable hashes, complete operation batches, verifier reports and completed native builds. Diagram stages were checked against the operation sequence and report boundaries. Hosted rendering was outside local validation.

```sh
study=research/formal-verification/RT-33/VCG-PROJECTED-CALL-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" > "$out/projected-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/projected-$seed.json" || exit 1
done
```
