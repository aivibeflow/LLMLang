# Shallow divergent Git history and ordinary package selection

**Study** `snapshot-mapping-recovery/c2` · **Experiment** `SHALLOW-DIVERGENT-LINEAGE-01` · **Baseline** `8b162e7541b5c85ab3c05909d80cb536e8c660c5` · **Status** Partial.

The [ordinary divergent replay](RT-24-DIVERGENT-ORDINARY-PACKAGE.md) recovers a complete Git fork with conflicting snapshots for the same package/version coordinate. The [structural prepare replay](RT-24-ORDINARY-STRUCTURAL-PREPARE.md) shows that catalog presence and Git ref publication are separate. This follow-up asks whether a normal depth-one Git clone preserves enough evidence for both tip imports and their lineage decision. Both ordinary tips remain available with exact callers while the first Git view cannot resolve their shared ancestry. Hydrating the exact origin changes the evidence for the ancestry and conflict, while Toolchain admissions and branch selection agree with their shallow observations. [Preregistration](SHALLOW-DIVERGENT-LINEAGE-01/scope.md)

## Exact history and comparison

Use the same earlier ordinary producer and two incompatible retarget controls. Its two verified package tips carry distinct selected provider identities and immutable snapshots for the same binding version, preserving the same old caller implementation, exact callee and caller-required Contract. The runner matches those stable fields and the two refused incompatible retargets against the archived history before selecting either branch. Fresh authoring can mint different verification-run or Git identifiers. Both measured history views use the same exact fresh parent and tips.

Clone the left tip at depth one from the disposable file origin and fetch the right tip at depth one. The common ancestor commit is absent. Under each orientation, a distinct ordinary SQLite catalog imports its exact selected package from tracked bytes and rejects the other same-coordinate snapshot. The issued unshallow fetch is explicit and authorized only against that same local origin. It does not choose a new branch, rewrite the worktree, mutate the index or change the replica's refs. Reopen the same two imports and conflicts against the inherited warm catalogs after fetching.

~~~mermaid
flowchart LR
    L["Existing shallow left tip"] --> S["Exact ordinary SPG import and caller pins"]
    R["Existing shallow right tip"] --> S
    L --> X["Git merge base unavailable"]
    R --> X
    X --> F["Explicitly hydrate from exact local origin"]
    F --> C["Recover shared ancestor and exact three conflict stages"]
    F --> S
~~~

| Test | Depth-one view | After history hydration |
| --- | --- | --- |
| Git merge-base, both tip orders | Exit 1 without a result | Exact earlier shared ancestor |
| Git merge-tree, both tip orders | Exit 128 with Git's unrelated-histories diagnostic | Actual mapping conflict with exact base, ours and theirs blobs |
| Same-tip merge-tree control | Outside the shallow trial | Exact tip tree, no conflict stages |
| Ordinary catalog in each orientation | Exact selected import and opposite same-coordinate `Conflict`. Opposite snapshot remains `MissingReference`. | Same exact source, provider and caller results, and same opposite-sibling refusals |
| Git refs, selected HEAD, index, payload during hydration | Existing snapshots and tracked artifacts | All unchanged |

The shallow diagnostic describes the available graph. It cannot establish that these actual histories are unrelated. Each observed selected SPG import independently compares 47 tracked payload members with Git objects and checks the committed mapping plus exact caller edge. Four selected imports and four crossed refusals occur per run, across both views. The retained caller edge and different selected provider distinguish the two axes a lineage policy needs to preserve. [Seed 37](SHALLOW-DIVERGENT-LINEAGE-01/replay-37.json) · [seed 91](SHALLOW-DIVERGENT-LINEAGE-01/replay-91.json) · [independent comparison](SHALLOW-DIVERGENT-LINEAGE-01/compare.py)

## Effect on the lineage alternatives

A retained-path or history policy that needs common ancestry must treat this shallow input as unavailable until the appropriate graph is obtained. An explicitly carried identity or mapping record can help distinguish tip identities with partial history. Exact records at the two tips still do not resolve the competing same-coordinate choices or supply a verified ancestor if the policy requires one. The earlier [partial reconstruction replay](RT-24-PARTIAL-SPARSE-RECONSTRUCTION-2026-11-25.md) qualified current graph bytes. This test establishes the different outcome for divergent caller mapping when the tip graph and earlier lineage have different availability.

This is an independent alternative discriminator under [ADR-014](../../../draft/adr/014-git-semantic-merge.md). No new ordinary shared worktree journal or lineage reconciliation authority is introduced. Full `c2` still requires such a supported route exercising required caller changes, synchronized commit and each interrupted update across the common history roster. The detected conflicts remain unresolved.

## Replay

Use the exact prepared server executable used by r6 and r9 and the ordinary verifier environment required to publish their fixture. The runner checks relevant source and fixture digests and reconstructs each fork without external network use. Source logs and repository commands are archived as categorical evidence. No latency estimate is made. The diagram was checked against real observed operation order. GitHub rendering was outside this check.

```sh
study=research/toolchain-and-collaboration/RT-24/SHALLOW-DIVERGENT-LINEAGE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/replay-$seed.json"
done
python3 -B "$study/compare.py"
```

The final command independently compares the committed replays. In fresh runs the physical authoring and Git identities can differ, and the before/after mappings within each run must remain exact.
