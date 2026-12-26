# RT-24 ordinary structural histories and exact caller preservation

**Study** `snapshot-mapping-recovery/c2`. **Experiment** `ORDINARY-STRUCTURAL-HISTORIES-01`. **Baseline** `e021792caf17a37c5006d9309cae531a00cdcd77`. **Status** Partial evidence. The [preregistered scope](ORDINARY-STRUCTURAL-HISTORIES-01/scope.md) records the initial scope and the name correction made before the next run.

## Problem and mechanism

The earlier [common history corpus](RT-24-COMMON-IDENTITY-HISTORIES.md) and [snapshot mapping recovery study](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) give exact Git histories and model caller decisions for independent duplication, split, merge and cross-scope move. This experiment compares their observable ordinary package projections and replays the unmodified candidate interruption harness. An ordinary named binding selects one immutable implementation. An exact call edge pins the caller implementation, callee implementation and required contract. Two logical bindings can share one implementation and a caller can retain its old callee even after a logical binding is removed. Candidate lineage also describes occurrence continuity and authority. Logical binding operations alone leave those relations unestablished.

The runner uses ordinary workspace commits and reads package rows independently of public SPG inspection. It records full direct call pins per caller. Each local Git history carries the exact before and after package exports and an external mapping. Independent Git blob reconstruction compares the committed bytes to the producer's original files. The consumer catalog begins empty and imports a fresh clone of the selected commit after the producer is removed. The shortlist of caller transitions is tested by explicitly changing the call to the new exact callee under the original required result. This distinguishes immutable pin preservation from compatibility of a requested new target.

```mermaid
flowchart LR
    A["Pinned historical bindings and caller routes"] --> B["Candidate Git interruption replay"]
    A --> C["Ordinary workspace edits and exact calls"]
    C --> D["Track exact package and mapping in Git"]
    D --> E["Cold import before and after independently"]
    B --> F["Compare recovery checkpoints"]
    E --> G["Compare bindings, pinned callers and refusals"]
```

The two paths in the diagram share history shapes. The candidate path exercises modeled mappings during real local Git process exits. The ordinary path exercises actual package creation and import through the maintained workspace API.

## Results

| Historical history | Candidate caller decisions in stable entity, explicit lineage and scoped slot order | Ordinary observed scope |
| --- | --- | --- |
| Independent duplicate | Preserve, preserve, preserve | `public_a` and new `public_b` select the same implementation returning 42 through distinct interface identities. The exact caller pin is unchanged. |
| Split | Unresolved, two successors, unresolved | `public_a` is removed from the current binding set. `public_legacy` and `public_modern` select 43 and 44. The caller retains 42. Retargeting to either successor while requiring 42 is refused. |
| Merge | Unresolved, compatibility required for both old callers, unresolved | `public_legacy` and `public_modern` are removed from the current binding set. `public_joined` selects 45. Both callers retain their original required contracts and callees returning 43 and 44. Retargeting either under its original requirement is refused. |
| Cross-scope move | Authority required, authority required, unresolved | The requested foreign namespace `other.a` is refused. A bounded in-package relabel from `public_a` to `other_a` preserves the caller and the exact 42 implementation. Cross-package move authority remains outside these observations. |

Each author run verifies all six distinct ordinary packages before publication. Reopening the before and after states in the four Git histories gives eight exact imports and 376 tracked payload blob comparisons per run. Imports report `unchecked`. Each tested crossed before/after mapping differs from the reopened observation, so all eight wrong pairings fail the exact join. All four explicit incompatible caller edits return `VerificationFailed` with a `provider-guarantee` failure. The foreign namespace edit returns `ValidationFailed` and `export must belong to the package namespace`. [Seed 37](ORDINARY-STRUCTURAL-HISTORIES-01/replay-37.json) · [Seed 91](ORDINARY-STRUCTURAL-HISTORIES-01/replay-91.json) · [Independent summary](ORDINARY-STRUCTURAL-HISTORIES-01/evidence.json)

In the first staging attempt the duplicate package's reconstructed bytes differed from the producer inventory in `package.json` and three `versions` members. The runner now rebuilds the index in each disposable repository and compares every committed payload blob to the source fingerprint before retiring the producer. The retained runs passed the exact-byte checks at both commit and recovery.

The existing candidate interruption harness reproduced its full ledger byte-for-byte. The four targeted histories cover 48 of its local process exits across three lineage policies and four checkpoints. The comparator verifies the checkpoint flags, repeat identities, target snapshots, mapping revisions and archived caller routes separately from ordinary outcomes. Those exits exercise the archived coordinator. The ordinary experiment executed zero coordinated Git and Toolchain interruption cuts. The categorical table and exact outcome counts suffice for the observed results.

## Reproduction

Use the prepared ordinary server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, executable SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`, with Boogie 3.5.5.0, .NET 8.0.419 and Z3 4.13.3 available in the verifier environment. Both routes used CPython 3.12.14, Git 2.56.1 and Linux x86-64. The candidate ledger SHA-256 is `8c6545715c716a79db5e3f52309a2270ad4de809b824eb5478c13fdaa9cf8f79`. The [ordinary runner](ORDINARY-STRUCTURAL-HISTORIES-01/check.py) pins the prior source and archived inputs. The [comparator](ORDINARY-STRUCTURAL-HISTORIES-01/compare.py) retains the file-level differences and compares semantic roles across separately authored snapshots.

```sh
rt=research/toolchain-and-collaboration/RT-24
study="$rt/ORDINARY-STRUCTURAL-HISTORIES-01"
candidate="$rt/SNAPSHOT-MAPPING-RECOVERY-01"
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$candidate/run.py" --output "$out/candidate.json"
cmp "$out/candidate.json" "$candidate/evidence.json"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --candidate-replay "$out/candidate.json" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

## Decision boundary

Criterion `snapshot-mapping-recovery/c2` remains open. The completed ordinary projections directly connect Git checkout and package evidence for three structural histories. The fourth supplies an actual denial and a narrower in-package control. The observed ordinary `commit_workspace` schema exposes `workspace_id`, `expected_revision` and `run_process_cases`. A coordinated experiment needs a mechanism to bind authorized lineage and caller decisions to the ordinary workspace revision, selected mapping, worktree generation, Git parent and exact publication result, then test all interruptions against the same histories. This experiment leaves that mechanism, cross-package authority, remote behavior and physical durability open. No change to [ADR-014](../../../draft/adr/014-git-semantic-merge.md) or its implementation deferral follows. [Stage 4 registry](../../research-management/registry/stage-4.json)
