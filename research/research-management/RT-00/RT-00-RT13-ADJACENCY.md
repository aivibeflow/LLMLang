# RT-00 residual RT-13 evidence relationships

- **Study** \`corpus-reconciliation/c5\`
- **Experiment** [RT13-ADJACENCY-01](RT13-ADJACENCY-01/protocol.json)
- **Applicability revision** \`4d0f9605659a1007f75e8860123c98142083918d\`
- **Original queue** \`c85c8a892d035670601ee456259013083dc5a555\`
- **Evidence** Exact source readings, archived receipt recomputation and a fresh finite binary64 oracle.
- **Decision status** No change to backend selection or proof policy.

## Question and scope

A common source can support different claims about one-run process cost, time to materialize code, semantic fidelity and exact proof admission. A reference between the reports carries only the identifiable evidence it cites. The [previous language-design review](RT-00-LANGUAGE-ADJACENCY.md) left 369 uninterpreted adjacency-only links. This experiment reads the complete subset with both endpoints directly inside RT-13. An *adjacency-only* link in the frozen queue refers to another report without an explicit conflict or replacement cue.

The [claim ledger](RT13-ADJACENCY-01/evidence.json) finds 12 previously unread direct pairs and 18 distinct endpoint reports. All endpoint blobs match their original queued versions. Every cue was rebuilt from its original line block and digest. Both current affected passages have exact Git line URLs and archived Git identities. The [individual readings](RT13-ADJACENCY-01/review.tsv) distinguish six refinements of an earlier evidence boundary and six complementary checks. This leaves 357 other original adjacency-only pairs and preserves gaps for other source categories.

~~~mermaid
flowchart LR
    Q["494 original adjacency-only pairs"] --> P["125 previous readings"]
    Q --> R["369 remaining pairs at r43"]
    R --> A["12 direct RT-13 pairs"]
    R --> U["357 still outside reviewed strata"]
    A --> T["Bind cue and both endpoint claims"]
    T --> C["Recompute applicable archived evidence"]
~~~

The diagram follows the fixed historical selection. Scope counts track reviewed pairs. Supporting source hashes, observation populations and several explicit incompatible transfers are the evidence for each reading.

## Independent comparisons

| Relationship | Checked result and retained boundary |
| --- | --- |
| JIT benchmark protocol, ready-to-call and fresh process | Recomputed all 240 fresh-process observations, 60 per profile, with four reported callback checks per process. The later study includes launch through exit and separately records an inner timer. The older study gives 5,952 inner timing samples in each of its two conditions, 11,904 total. Per condition each profile has 48 first modules and 1,440 subsequent new modules. Both studies share the exact checked-add IR hash. Their AMD and Intel host contexts and ORC and Cranelift probe hashes differ. Joining or subtracting the timing series across studies would mix unlike artifact and timing boundaries. The earlier concurrent-build intervals have 49 and 50 throttled periods. The fresh and paused cohorts each report zero. See the [fresh-process distributions](../../compiler-and-translation/RT-13/RT-13-JIT-FRESH-PROCESS-2026-11-25.md#results) and [materialization distributions](../../compiler-and-translation/RT-13/RT-13-JIT-MATERIALIZATION-LATENCY-2026-11-24.md#measurements). |
| Binary64 source expressions | Independently enumerated all 6,859 ordered triples of the same 19 exact words. CPython's separate operations and glibc's explicit FMA distinguish 77 fused cases from separate evaluation. The add-first expression differs in 2,120 cases, matching the archived typed LLMLang digests at both optimizations. In particular \`(1+2^-27)*(1-2^-27)-1\` gives positive zero in separate evaluation and \`-2^-54\` under FMA. That result also follows by exact fraction arithmetic. Raw NaN bits and exception flags remain outside this oracle. The matched finite digests do not transfer the typed proof status to unrestricted floating point. See the [contraction comparison](../../compiler-and-translation/RT-13/RT-13-BINARY64-CONTRACTION-2026-11-25.md#results) and [typed arithmetic checks](../../compiler-and-translation/RT-13/RT-13-LLMLANG-F64-ROUNDING.md#native-comparison). |
| Exact LLVM checked-add, CPC and Lean | Rejoined both preserving O0/O3 mismatch formula and exact IR hashes across all three archived ledgers. Verified the 12 LRAT archive byte identities and the 12 native-reflection and eight normalization theorem classifications. The trusted IR-to-formula and formula-rendering boundaries remain in scope for each distinct checker. This audit verifies attribution and archived proof identities. It does not execute a fresh proof replay. See the [CPC binding](../../compiler-and-translation/RT-13/RT-13-LLVM-CHECKED-ADD-CPC-BINDING-2026-11-24.md) and [Lean trust audit](../../compiler-and-translation/RT-13/RT-13-LLVM-CHECKED-ADD-LEAN-2026-11-25.md#results-and-trust-boundary). |
| Hosted FFI matrix and link closure | The exact matrix digest and sixteen target IDs join the broad bidirectional receipt. The eight BSD/Android rechecks join the same matrix and keep identical shared-consumer bytes with changed actual providers. FFI checked artifact closure and 16 missing/wrong-provider refusal controls remain distinct from executed ABI conformance and actual SDK closure. Six default builds link, one fails in compile and one fails at link. The 96 direct native observations belong to the declared Linux bidirectional fixture. See the [hosted closure results](../../compiler-and-translation/RT-13/RT-13-FFI-HOSTED-CLOSURE-RECHECK.md#what-is-measured). |
| Go scalar and deferred owner capture | Reconstructed the exact close order and post-scope live set in all 40 saved handle cases. Six Go 1.21 cases and three Go 1.22 cases leave a live descriptor, with capture shape determining the difference. The scalar emitter's integer/callback workload covers separate layouts and values. A successful shared scalar call supplies no ownership trace for a changed language mode. See the [deferred close evidence](../../compiler-and-translation/RT-13/RT-13-GO-DEFERRED-RESOURCE-CAPTURE-2026-11-25.md). |

The endpoint ledger separately records how the unchanged checked-add dispatcher evidence relates to the later affine provider edit and to unwind registration. Code generation, exact live bindings, callable-frame registration and source origin must each retain their own observations. The review leaves concurrent retirement and debugger stepping to their expected future tests. The [common-subset receipts](../../compiler-and-translation/RT-13/RT-13-COMMON-SUBSET-BACKEND-RECEIPTS-2026-11-25.md) instantiate an implementation gate only for the saved common scalar subset.

## Reproduction and remaining work

The [checker](RT13-ADJACENCY-01/check.py) reads historical Git objects, reconstructs the trace-specific timing distributions and binds archived proofs and calls. It uses CPython 3.12.14, Git 2.56.1 and local glibc `libm.so.6` for FMA. The witnesses reject substituting the reassociated results for fused results and joining the fresh timing series to the older distinct process population. Both Python hash seeds yield identical ledgers. No new timing, hosted rendering, FFI deployment, or verification execution was performed.

The [registry criterion](../registry/stage-0.json) remains open for unreconciled adjacency, translation, citation and upstream evidence gaps. The archived results continue to support only their pinned subjects and stated premises.

~~~sh
study=research/research-management/RT-00/RT13-ADJACENCY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
~~~
