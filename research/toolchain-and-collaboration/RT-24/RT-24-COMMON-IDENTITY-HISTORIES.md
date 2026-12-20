# RT-24 — Common histories for semantic value, lineage and occurrence identity

PLAN §4.5 compares three candidate models on shared Git histories. The [identity decision matrix](RT-24-IDENTITY-DECISION-MATRIX.md) supplies the alternatives. A **semantic value** is one immutable typed declaration in this fixture. A **managed occurrence** is one independently governed selection of a value. **Lineage** is an explicit relation between old and new selections, including splits and merges. This study checks which facts can support a continuity decision before validation or migration of a caller. The accepted repository and exact pin rules remain [ADR-014](../../../draft/adr/014-git-semantic-merge.md) and [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md).

```mermaid
flowchart LR
    D["Typed declaration fields"] --> V["Immutable value hash"]
    V --> S["Value selected in a scoped occurrence"]
    E["Stable entity or scoped slot"] --> S
    L["Pinned continuation, split or merge"] --> C["Propose exact caller transition"]
    S --> C
    C --> P["Check contracts, effects and authority"]
```

The diagram separates a value address from the management key and the transition relation. Reaching the proposal node gives a potential caller transition, with compatibility still depending on exact obligations and authority.

## Common histories

Seven two-snapshot scenarios create real Git catalogs and content objects. The diverging history forks two independent edits from one exact parent. The runner reconstructs all seven target snapshots and their value blobs from fresh clones. It checks the candidate selection hash independently of Git's physical tree identity. For each scenario it enumerates possible destinations under stable entity, explicit lineage and scoped slot matching. A value-only baseline attempts to infer continuity from hash equality.

| History | Stable entity | Explicit lineage | Scoped slot | Value-only discriminator |
| --- | --- | --- | --- | --- |
| Presentation rename | Same entity | One recorded successor | Same slot | Same value and semantic snapshot, changed physical Git tree |
| Independent duplicate | Same continuing entity | One recorded successor | Same slot | Two matches share one value hash |
| Body edit | Same entity | One recorded successor | Same slot | Old value no longer matches |
| Split | No same entity key | Two successors | No same slot | Neither value alone gives the intended route |
| Merge | No same entity key | One shared successor for each input | No same slot | New value hash establishes no parent relation |
| Same-value recreation in one slot | New entity lifetime | No relation | Same address unless lifetime is also checked | Equal value and projection can hide a new lifetime |
| Move across scopes | Same entity | One recorded successor | New slot | Equal output hash supplies no authority for the move |
| Divergent edits | Same entity, different values | Two incompatible branch continuations from one source | Same slot, different values | Branch relationship is unknown from values alone |

The native divergent history reports a catalog merge conflict. Three candidate models independently classify the divergent state as a conflict once their management key or explicit lineage is supplied. The output [ledger](COMMON-IDENTITY-HISTORIES-01/evidence.json) preserves commit, tree, snapshot and proposed match identities. Archived [caller-lineage checks](RT-24-IDENTITY-LINEAGE-AND-REBIND-2026-11-25.md) and [pure merge checks](RT-24-PURE-MERGE-CORE-2026-11-25.md) also reproduce exactly, with 704 caller transition cases and 4,096 candidate selection pairs.

## Typed projection and proof applicability

The candidate declaration projection stores string-valued signature, normalized body identity, observable effect order, ownership convention, public contract, required callee contract, and representation. The fixture hashes them in a versioned domain with the selected C1 pure, C2 mutable, C3 actor, or C4 handler profile tag. The two graph records relevant to the comparison are a value record keyed by `ValueHash` and a selection record keyed by snapshot and scoped slot. A caller edge in the associated [RT-06 model](../../semantic-representation/RT-06/SEMANTIC-DEPENDENCY-INDEX.md) links an exact callee implementation and required contract under its source context. A continuation relation must bind exact old and new selections to that context.

Changing one field at a time yields 28 distinct proof-input changes, seven per profile tag. Omitting effect order and ownership from the comparison key makes eight of those changes look reusable. The presentation-rename control changes neither value nor occurrence hash. This tests hash and context boundaries in named projections. It does not independently prove profile semantics or that the seven fields suffice for arbitrary LLMLang. The [observed ordered-effect publication controls](../../research-management/planning-and-synthesis/PROFILE-PUBLICATION-COMPATIBILITY-AUDIT.md) separately demonstrate why an admitted scalar projection can miss observable resource behavior.

For this bounded comparison, use explicit authorized lineage at split, merge, move and lifetime changes. Keep value hashes for sharing exact immutable declarations, and use stable entities or scoped slots when independent management warrants them. A scoped slot should include a declared lifetime or change authorization before it can support continuity. The sample cannot rank global IDs against scoped slots for production governance. Results on migration cost, cross-repository authority, general hash-bearing fields and arbitrary recursion still need evidence.

## Integration and reproduction

A candidate continuity decision fits the RT-19 workspace boundary as a new exact snapshot. RT-20 impact planning still requires per-caller compatibility and change evidence. RT-22 worktree operations must retain the exact physical checkout state. RT-23 synchronized commits need a current semantic selection, head check and recoverable coordinated publication. The [isolated collaboration rehearsal](RT-24-ISOLATED-COLLABORATION-REPLAY.md) supplies Git rejection, repair and publisher exit/recovery controls. Those controls and the new clone reconstructions are native observations. General semantic merge implementation remains deferred to synthesis.

Run the [fixture](COMMON-IDENTITY-HISTORIES-01/run.py) with CPython 3.12.14 and Git 2.56.1 on Linux x86-64. It contains eight isolated histories with fixed timestamps, two or three snapshots per history, and a fixed set of exact field mutations. Hash seeds 7 and 37 produce byte-identical results. For later benchmarks, vary objects per occurrence, number of impacted callers and history length while retaining the exact before and after oracles. This fixture records identities and dispositions without timing claims. The diagram was checked against the modeled stages. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-24/COMMON-IDENTITY-HISTORIES-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > identity-histories.json
cmp "$fixture/evidence.json" identity-histories.json
```
