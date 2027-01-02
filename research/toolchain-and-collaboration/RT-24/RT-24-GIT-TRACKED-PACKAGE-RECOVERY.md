# RT-24 — Recover an exact Toolchain package from tracked Git bytes

- **Registry study:** `snapshot-mapping-recovery`, criterion c2.
- **Experiment:** GIT-TRACKED-PACKAGE-RECOVERY-01.
- **Status:** Executed for five ordered local Git generations.
- **Baseline:** `d398b421bec056fb77623fd530581dceac4bc60f`.
- **Evidence:** Ordinary Git object reconstruction and ordinary Toolchain import.
- **Decision status:** Existing ADR-014 direction. No implementation decision requested.

## Problem and hypotheses

A Git alias can name a package snapshot and a caller while the tracked
checkout lacks the inputs needed to reconstruct them. The
[previous ordinary boundary study](RT-24-ORDINARY-WORKTREE-MAPPING-BOUNDARY.md)
cloned the external alias and reimported the original export from its
producer path. This study asks whether tracked Git can supply the
complete exact input after the producer catalog is removed.

The [preregistered protocol](GIT-TRACKED-PACKAGE-RECOVERY-01/protocol.json)
fixes the generations, observations and falsifiers. The hypothesis
fails if an exact import changes snapshot or call pins, if a
presentation-only rename changes the package, or if the alias of a
missing package can still resolve its named snapshot.

## Prior art and alternatives

[ADR-014](../../../draft/adr/014-git-semantic-merge.md) keeps Git
inputs authoritative and derived catalogs reconstructible. The
[RT-24 lineage histories](RT-24-SNAPSHOT-MAPPING-RECOVERY.md)
compare three candidate identity schemes, and
[RT-23](../RT-23/RT-23-EXACT-TREE-COMMIT-RECOVERY.md) observes
publication receipts for exact trees in a research coordinator.
A persistent catalog could supply its already loaded snapshot,
leaving checkout sufficiency untested. The present replay uses
a new catalog per selected commit and imports the clone directly.

## Formal model and assumptions

The fixture first publishes a scalar provider returning 42 and an
exact caller to it. The second version binds the public provider
interface to a different implementation returning 43. The caller
retains its original callee and required contract. An external alias
records snapshot, binding and call identities. It is tracked alongside
a complete ordinary package export with no external dependencies.

The producer commits the export and alias to a disposable Git
repository. The producer catalog is removed. A fresh independent clone
checks out each nominated generation. An independent Git object reader
compares the tracked payload with checkout and original export bytes.
The ordinary Toolchain imports the clone path, then public SPG inspection
and separately read exported JSON connect the exact caller and binding
to that snapshot.

```mermaid
flowchart LR
    A["Ordinary package publication"] --> B["Git tracks full export and alias"]
    B --> C["Retire producer catalog"]
    C --> D["Fresh clone selects nominated Git commit"]
    D --> E["Compare blob, checkout and original export"]
    E --> F["Import into a fresh Toolchain catalog"]
    F --> G["Check exact snapshot, caller and provider"]
    E --> H["Alias survives without tracked payload"]
    H --> I["Import and snapshot lookup refuse"]
```

## Observations

| Git generation | Payload files | Logical payload bytes | Ordinary disposition | Selected provider |
| --- | ---: | ---: | --- | --- |
| Initial | 47 | 16,159 | Exact snapshot imported | 42 |
| Presentation rename | 47 | 16,159 | Same exact snapshot imported | 42 |
| Provider edit | 47 | 19,503 | New exact snapshot imported | 43 |
| Missing tracked package | 0 | 0 | Import refused | Unavailable |
| Same-value recreation | 47 | 19,503 | Exact edited snapshot imported | 43 |

Per replay, four imports match their producer inventories across 188
tracked payload blob checks. Both package versions retain the same
caller, its original callee and required contract. The recreated
generation has the exact tree and recovered SPG of the edited generation
under a different commit. This leaves occurrence continuity unresolved.
Both ledgers also retain the ordinary fixture's `VerificationFailed`
refusal of explicitly retargeting the old caller to 43 under its
unchanged requirement.

All four imports report `unchecked`. The experiment establishes
reconstruction and identity in this fixture. Fresh verification of
every recovered subject remains a separate operation.

### Rejected case and archival controls

The missing generation retains the alias of the edited and recreated
package. Its absent tracked payload gives `IoError` on ordinary import
and `MissingReference` on fresh snapshot inspection. The earlier
three matched histories each contribute three lineage alternatives
with four recorded cuts. The checker reads those 36 archived outcomes
at their exact pin. The new ordinary replay executes zero coordinated
Git and Toolchain interruption cuts.

## Reproduction

Use Linux x86-64, CPython 3.12.14, Git 2.56.1 and the pinned ordinary
server built from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.
The [runner](GIT-TRACKED-PACKAGE-RECOVERY-01/check.py) checks executable
identity and the earlier authoring, inspection and protocol inputs.
The [seed 37 receipt](GIT-TRACKED-PACKAGE-RECOVERY-01/replay-37.json)
and [seed 91 receipt](GIT-TRACKED-PACKAGE-RECOVERY-01/replay-91.json)
retain exact Git and snapshot identities. Across independent authors,
the byte variation in every successful generation is confined to
`package.json` and the three `verification_runs` files. The
[comparison](GIT-TRACKED-PACKAGE-RECOVERY-01/compare.py)
recomputes the [summary](GIT-TRACKED-PACKAGE-RECOVERY-01/evidence.json).
It checks all other verification-row fields after removing the
check-time and corresponding run-ID fields. Each within-run recovery
preserves the exact prior export, including these four files.

```sh
study=research/toolchain-and-collaboration/RT-24/GIT-TRACKED-PACKAGE-RECOVERY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json"
python3 -B "$study/compare.py" "$study/replay-37.json" "$study/replay-91.json" | cmp "$study/evidence.json" -
```

## Limitations and decision boundary

The table conveys the bounded categorical observations and exact
file counts without a chart. Hosted diagram rendering and separate
human review remain pending. The synchronized-worktree study still
requires authentic approval, an exact ref and mapping revision, real
external and competing edits, and recovery at each coordinated
interruption. The deferral of semantic merge, rebase and lineage
implementation remains in effect. The same-tree recreation supplies
a concrete case that any future continuity rule must explain.

## Traceability

[PLAN §4.5](../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle) · [Stage 4 registry](../../research-management/registry/stage-4.json)
