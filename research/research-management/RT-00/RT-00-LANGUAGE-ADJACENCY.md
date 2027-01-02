# RT-00 language-design evidence in the residual adjacency queue

- **Registry study** `corpus-reconciliation`, criterion c5.
- **Experiment** RT-00-LANGUAGE-ADJACENCY-01.
- **Applicability baseline** `489f4f227125481d5ae194185a82c8ef04a6b109`.
- **Original queue** `c85c8a892d035670601ee456259013083dc5a555`.
- **Evidence** Pinned source reading and independent finite reanalysis of two recorded workloads.

A report can cite a neighboring result without inheriting its claims. This tranche checks direct references within the same language-design study. It asks which links extend the same question and which provide evidence about another layer, such as organizer grading, compared with native behavior. A *refinement* adds a distinction within the same question. A *complement* measures a separate condition or evidence layer.

The [registered selection](LANGUAGE-ADJACENCY-01/protocol.json) retains the first 24 eligible ordinals after the [Scenario reviews](RT-00-SCENARIO-ADJACENCY.md) and [Toolchain review](RT-00-TOOLCHAIN-ADJACENCY.md). Their exact ledgers establish the exclusions. A missing, duplicate or previously considered ordinal, a changed cue byte, or an unbound source passage rejects the cohort. A disagreement with a preserved observation rejects the applicable numerical claim.

| Check | Observed result | Limit |
| --- | --- | --- |
| Recover each selected reference and both endpoint versions | 24 references among 25 eligible. The selected references contain 27 distinct source cue blocks and name 37 endpoint documents. Eleven endpoint files differ from their original versions. | One eligible pair, ordinal 445, and 368 pairs outside the eligible rule remain unread in this tranche. |
| Compare exact endpoint claims and applicability | 17 refinements and seven complements. The [review ledger](LANGUAGE-ADJACENCY-01/review.tsv) records the affected claim, boundary and a way to distinguish them for each row. | A documented historical relationship does not make a current profile decision or independently replay the other rows. |
| Recalculate recorded T41 reads and T51 receipts against independent finite rules | All 2,586 T41 calls and 4,608 T51 histories agree on the compared quantities. Final-sum-only checking and conservation-only checking each admit an observed counterexample to the stronger rule. | Retained raw observations are replayed. No new native timing, compiler theorem, scheduler proof or crash test follows. |

```mermaid
flowchart LR
    A["494 original adjacency-only pairs"] --> B["83 Scenario pairs reviewed"]
    A --> C["18 Toolchain pairs reviewed"]
    A --> D["393 residual pairs"]
    D --> E["25 same-topic language-design pairs"]
    D --> F["368 outside selection"]
    E --> G["24 pairs read and bound to exact sources"]
    E --> H["1 deferred eligible pair"]
    G --> I["Recompute T41 and T51 from retained observations"]
```

The diagram partitions the original pair ordinals. Source cues, unique endpoint paths and numerical workload rows are separate units. The [machine receipt](LANGUAGE-ADJACENCY-01/evidence.json) records source block digests, endpoint headings and versions, all remaining ordinals, and the underlying raw input digests.

## What crosses the reference

- **T41 ordered sum.** Independent arbitrary-precision prefix sums compare each archived projection with its required tag, payload and exact zero-based sequence of eight-byte reads. The 862 inputs include all 820 arrays of length zero through three over nine signed I64 values and 42 longer directed arrays. In 356 cases a prefix overflows. In 80 of those, the final mathematical sum fits. For example, `[I64_MAX, 1, -1]` requires `Overflow(1)`. The third element is outside the permitted read prefix even though it could restore the final value. The three projections together record 11,181 reads, 197,992 instructions and 3,852 skipped positions after overflow. The [loaded observation](../../language-design/RT-01/RT-01-T41-NATIVE-READ-ORDER.md) adds exact O3 read order to the [source and guard experiment](../../language-design/RT-01/RT-01-T41-CHECKED-ARRAY-SUM.md).
- **T51 ledger publication.** An independent serial calculation builds the exact ordered receipt pair for all 36 starting balance pairs, eight signed amounts per client and two writer orders. This yields 4,608 histories. The sequence `Posted / Posted` occurs 784 times, and `Insufficient / Insufficient` occurs 1,120 times. The archived stale control keeps a total balance of one while replacing the freshly committed `(1, 0)` with `(0, 1)` and advancing the revision incorrectly. The exact independent check is on the receipts and selected balances. The [overlapping-writer experiment](../../language-design/RT-01/RT-01-T51-OVERLAPPING-WRITERS.md) adds held-lock and reader-visibility observations to the [joint graph replay](../../language-design/RT-01/RT-01-T51-JOINT-LEDGER.md), whose earlier SQLite replay restored each model predecessor separately.
- **T33 cancellation.** The [typed transition experiment](../../language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md) compares complete finite states and requests. The [runtime projection](../../language-design/RT-01/RT-01-T33-RUNTIME-CANCELLATION-PROJECTION.md) identifies 24 hosted histories per optimization in which the raw cleanup acknowledgment and sticky flag distinguish the interfaces. The claimed equality applies to the declared reduced view. This review checks the scope and direction of that link without rerunning the hosted executor.
- **RT-03 profiles.** The [manually matched workload](../../language-design/RT-03/RT-03-FOUR-RESOURCE-PROFILES-2026-11-25.md) and [parsed workload](../../language-design/RT-03/RT-03-PARSED-RESOURCE-PROFILES.md) use 1,536 and 768 input cases respectively. The parsed comparison shares its evaluator and compares distinct semantics. Their distinct populations and shared assumptions matter for any synthesis claim about independent backends.

## Reproduction

Use CPython 3.12.14 and Git 2.56.1 with the pinned history available. The [runner](LANGUAGE-ADJACENCY-01/check.py) reads immutable Git inputs and the manually written cohort ledger. It independently checks prefixes and ordered receipts without importing either producing evaluator.

```sh
study=research/research-management/RT-00/LANGUAGE-ADJACENCY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

Both seeds produce identical receipts. The staged links and diagram labels were checked against their sources. Hosted diagram rendering and external peer review were outside this replay. The remaining 369 adjacency readings, unresolved attribution and external-source applicability remain part of [criterion c5](../registry/stage-0.json).
