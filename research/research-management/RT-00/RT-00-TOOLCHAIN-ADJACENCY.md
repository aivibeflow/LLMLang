# RT-00 exact Toolchain relationships in the residual adjacency queue

- **Registry study:** `corpus-reconciliation`, criteria c4 and c5.
- **Experiment:** RT-00-TOOLCHAIN-ADJACENCY-01.
- **Review baseline:** `3794e115ab7bd27d3b887c9633e86ebd3e6139c8`.
- **Original source checkpoint:** `c85c8a892d035670601ee456259013083dc5a555`.
- **Evidence:** Exact source review and independently derived finite controls.
- **Decision status:** No decision requested.

## Question and completion checks

The [strong-cue study](RT-00-STRONG-CUE-QUEUE-CLOSURE.md) completed the
138 original pending strong candidate relationships. The
[Scenario follow-up](RT-00-SCENARIO-ADJACENCY.md) read 83 of 494
adjacency-only pairs. This tranche asks how a Toolchain report
relates to another report on the same subject, and whether treating
the references as a shared guarantee would transfer authority or
executable evidence across different scopes.

| Check | Observation | Limit |
| --- | --- | --- |
| Recover every eligible exact pair. A missing or duplicate ordinal, mismatch in source digest or already considered Scenario pair falsifies the selection. | 18 of 411 residual pairs have both documents directly in the same Toolchain RT directory. The two case ledgers match the prior archive digests. | 393 residual pairs remain outside this tranche. |
| Read both endpoints and nominated block. A claim incompatible with either exact endpoint or an unbound cue falsifies its written classification. | 18 independent source readings over 32 documents and 16 original cue blocks yield 13 refinements, three complements and two provenance edges. Both original and current endpoint bytes match for every document. | Qualitative scope review for the named rows. |
| Check the finite preservation and cache-count claims separately. A different exact count invalidates the relevant correspondence judgment. | Independent subset enumeration reconstructs all 12,288 three-edit schedules. Aggregation of the two raw cache ledgers recovers separate compile-only and mixed-action denominators. | No fresh benchmark timing, compiler validation or native cache guarantee. |

## Source review

The [preregistered rule](TOOLCHAIN-ADJACENCY-01/protocol.json) selects
only same-parent pairs directly under
`research/toolchain-and-collaboration/RT-*`. It preserves original
ordinals and excludes both Scenario strata. Treat refinement as an
added discriminator or a new experiment within a related question.
Treat complement as evidence for another layer or condition.
Provenance means a particular proposal cites supporting evidence
within that evidence's own scope. A link does not give the proposal
wider authority. The [written judgments](TOOLCHAIN-ADJACENCY-01/review.tsv)
describe the scope on every pair. The [receipt](TOOLCHAIN-ADJACENCY-01/evidence.json)
retains endpoint names, exact bytes, cue IDs and spans, and the
393 unreviewed ordinals. Another review may choose a disjoint tranche.

```mermaid
flowchart LR
    Queue["494 original adjacency-only pairs"] --> Scenarios["83 previously reviewed Scenario pairs"]
    Queue --> Residual["411 residual pairs"]
    Residual --> Toolchain["18 same-topic Toolchain pairs"]
    Residual --> Open["393 unreviewed pairs"]
    Toolchain --> Review["Read exact endpoints and cue"]
    Review --> Control["Recompute two RT-11 evidence distinctions"]
```

The branches give exclusive pair counts. The 16 cue blocks are a
different unit. A single proposal paragraph can cite both an observed
reader result and a separate recovery result.

Three evidence distinctions are especially important.

- **RT-11 edit composition.** An exact final-state comparison can
  justify atomic observation equivalence. Prefix equivalence under a
  specified order or all orders imposes a different requirement. Of
  2,048 truth-table and baseline profiles, the pairwise gate admitted
  32. Exactly 16 of those changed the final observation after all
  three edits. There were 736 profiles with at least one preserving
  order and 16 with every order preserving. The independent
  enumeration uses explicit sets of true input tuples and checks each
  schedule against its stable subset roster.
  [Three-edit experiment](../../toolchain-and-collaboration/RT-11/RT-11-THREE-EDIT-INTERFERENCE-2026-11-25.md)
- **RT-11 cache denominators.** The compilation-only comparison has
  105 time samples and 35 matched manifests, seven trials at five
  stages. Incremental Make and content-keyed routes perform 12, 0,
  1, 4 and 12 compiler actions at those stages. The separate
  seven-stage action graph shows 20/28 compile, 9/14 archive, 9/14
  link and 8/14 verification hits. The mixed-graph comparison checks
  whole artifact manifests against the forced route separately.
  Those hits provide no timing measure for that graph and no native
  LLMLang incremental compilation result.
  [C++ comparison](../../toolchain-and-collaboration/RT-11/RT-11-SYNTHETIC-CXX-CACHE-TIMINGS-2026-11-25.md) ·
  [Mixed action graph](../../toolchain-and-collaboration/RT-11/RT-11-MULTI-ACTION-CACHE-HITS-2026-11-25.md)
- **RT-19 API and durability.** The in-memory MCP interoperability
  study and the local SQLite/Git process crash study cover distinct
  routes. Their adjacency supplies a follow-up, not a completed
  persistent MCP claim. The newer [persistent MCP replay](../../toolchain-and-collaboration/RT-19/RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md)
  supplies native local package interruption evidence. The planned
  joint Git worktree publication and principal-separated permissions
  still require an ordinary coordinated route.

## Reproduction and remaining work

Use CPython 3.12.14 and Git 2.56.1 from the repository root. The
[runner](TOOLCHAIN-ADJACENCY-01/check.py) validates the old ledger
identities separately from the original cue text and review baseline.
Seeds 37 and 91 produce identical receipts.

```sh
study=research/research-management/RT-00/TOOLCHAIN-ADJACENCY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
```

The source review and numerical audit support Q1–Q5 for this cohort.
The diagram matches the archived counts. Hosted diagram rendering
and separate reviewer sign-off remain outstanding. The findings do
not close [the broader corpus review](../registry/stage-0.json)
or change the proof, cache, authorization or publication rules.
