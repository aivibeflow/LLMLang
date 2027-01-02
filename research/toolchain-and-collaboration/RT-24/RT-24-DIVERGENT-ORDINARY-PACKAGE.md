# RT-24 divergent ordinary package recovery

**Study** `snapshot-mapping-recovery/c2`. **Experiment** `DIVERGENT-ORDINARY-PACKAGE-01`. **Baseline** `49759f5d61aa5b67f3c2facf296bab3777e38148`. **Status** Partial evidence for the same-histories comparison. The [scope](DIVERGENT-ORDINARY-PACKAGE-01/scope.md) documents the divergent-package replay published at `bca03c57`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify the reported advance registration at `702d2e04`.

## Question and alternatives

The historical `divergent_edits` case has one selected occurrence with two independently changed successors. Stable entity, explicit lineage and scoped slot each report a conflict. Exact value identity leaves continuity unknown. The earlier ordinary package experiments exercised linear history. This experiment asks whether the divergent branch shape can retain two exact recoverable Toolchain snapshots and the common caller pin when native Git merge reports a conflict. It compares the two directions of a native Git merge, an identity merge and explicit checkout of each known Git commit. The historical [common corpus](RT-24-COMMON-IDENTITY-HISTORIES.md) and [interruption matrix](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) record the three model decisions. The [tracked package replay](RT-24-GIT-TRACKED-PACKAGE-RECOVERY.md) supplies the ordinary producer and import mechanism.

The ordinary projection starts with a provider returning 42. Two sibling versions rebind its public interface to providers returning 43 and 44 respectively. The pre-existing caller continues to invoke the 42 implementation and requires result 42. The caller's exact edge is its implementation ID, callee implementation ID and required contract ID. Each Git tree includes a complete native package export and a small mapping naming its selected package snapshot, version, provider and caller edge. The archived divergence establishes the shared shape and correspondence questions. The exact source bodies and snapshot IDs in the scalar projection are different from the model corpus.

```mermaid
flowchart LR
    A["Common Git package: provider 42 and caller pinned to 42"]
    A --> L["Left package selects 43, caller still pins 42"]
    A --> R["Right package selects 44, caller still pins 42"]
    L --> G["Native Git merge reports a mapping conflict"]
    R --> G
    L --> I["Explicit exact checkout imports left"]
    R --> J["Explicit exact checkout imports right"]
```

A package selection and an exact caller pin represent different effects. The two recoveries in the diagram each import one selected tree after the producer catalogs are gone. The conflicting merge preview supplies no authority to publish either successor.

## Observations and independent checks

| Check | Per replay | Interpretation |
| --- | --- | --- |
| Ordinary authoring and verification | Ancestor, left and right each report `VERIFIED` | Each sibling independently passes the ordinary gate with the original caller retained. |
| Explicit retarget of the original requirement | Refused on both successors with `VerificationFailed` and `provider-guarantee` | The two new providers cannot satisfy this caller's original required result of 42. |
| Native conflicting preview | Exit 1 and 23 reported content-conflict paths in each tip order | The mapping conflict uses the exact blob of the ancestor in stage 1, current tip in stage 2 and other tip in stage 3. The tip-stage IDs swap when the input order swaps. The ref set and worktree were preserved. |
| Identity merge control | Exit 0 and exactly the selected tip's tree | This exercises the clean path of the same Git interface. |
| Cold import after explicit checkout | Three exact imports, 47 tracked payload members each, for 141 blob checks | The ordinary importer reported `unchecked` for each recovered snapshot. Public SPG inspection and independently read export rows agree on selection and the unchanged caller. |
| Crossed mapping check | 6/6 mismatched joins fail. All 3 exact joins pass. | The mapping's snapshot, version, selected provider and caller tuple applies only to the matching import in this cohort. |

Two raw runs retain the exact Git stdout and stage records, selected native commits and package identities, checks of tracked content and public Toolchain replies. They use separate prepared producer and consumer catalogs and Git clones without local object links. Only the package manifest `package.json` and three verification-run members change across fresh authors for each role. Verification rows agree after removing author-run time and its corresponding run identity. The [independent comparator](DIVERGENT-ORDINARY-PACKAGE-01/compare.py) reconstructs the conflict paths and stage order from native stdout, checks raw Toolchain and export outcomes, and recomputes the counts in the [summary](DIVERGENT-ORDINARY-PACKAGE-01/evidence.json). A chart would add little to the categorical results and exact denominators in the table.

## Reproduction

Use Linux x86-64, CPython 3.12.14 and Git 2.56.1. The [runner](DIVERGENT-ORDINARY-PACKAGE-01/check.py) checks primary archive bytes and the exact inputs of the prior author and checkout fixture. The prepared ordinary server is built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with executable SHA-256 `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The replay uses Boogie 3.5.5.0, .NET 8.0.419 and Z3 4.13.3. Their prepared executable digests respectively are `d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82`, `d9f0b8455e9402bfbd91de629d561e3d249d747f623054df25e48a5f33bdd09f` and `c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c`. [Seed 37](DIVERGENT-ORDINARY-PACKAGE-01/replay-37.json) · [Seed 91](DIVERGENT-ORDINARY-PACKAGE-01/replay-91.json)

Set the ordinary server and verifier runtime variables for those prepared tools, then run the following from the repository.

```sh
study=research/toolchain-and-collaboration/RT-24/DIVERGENT-ORDINARY-PACKAGE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

## Remaining composition test

This result addresses one omitted ordinary history. The two successors supply concrete conflicting inputs for a future exact worktree-and-catalog reconciliation and a stable oracle for both explicit branch recoveries. Criterion `c2` remains open. The next coordinated replay needs the same history roster, explicit admitted and refused lineage/mapping decisions, separately verified caller changes, and exact RT-19, RT-20, RT-22 and RT-23 observations at each interrupted update. This experiment ran zero coordinated Git-and-Toolchain interruption cuts. The four remaining ordinary projections cover independent duplication, split, merge and cross-scope move. The existing [ADR-014](../../../draft/adr/014-git-semantic-merge.md) direction and PLAN deferral apply. Hosted diagram rendering was outside this local check. [Plan](../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle) · [Stage 4 registry](../../research-management/registry/stage-4.json)
