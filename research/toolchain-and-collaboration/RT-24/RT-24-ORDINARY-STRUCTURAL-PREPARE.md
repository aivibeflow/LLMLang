# RT-24 — Ordinary structural recovery after Git prepare

- **Registry study:** `snapshot-mapping-recovery` · c2
- **Experiment:** `ORDINARY-STRUCTURAL-PREPARE-01`
- **Status:** Partial evidence. The coordinated publication criterion remains open.
- **Outcome:** An acknowledged but uncommitted Git ref update leaves selection at its exact predecessor even though both structural snapshots are already present in the ordinary catalog. Same-coordinate divergent siblings cannot coexist in one tested persistent catalog.
- **Baseline:** `f89651be`
- **Evidence type:** Actual Git ref prepare, ordinary authenticated local Toolchain calls, persistent catalog restart and independent committed-byte recovery
- **Updated:** 2026-12-20
- **Decision status:** No identity architecture or coordination policy selected.

## Problem and hypotheses

The [ordinary two-operation cut](RT-24-ORDINARY-COMPOSITION-CUTS.md)
stops before either Git or Toolchain receives its second operation.
This study tests a later independently observable point in the same
division of responsibility. For four ordinary structural histories,
the target snapshot is already persisted and Git has acknowledged
prepare for an exact ref transaction. The command stream ends without
a commit. Recovery must distinguish a prepared branch change from the
published branch, even though both packages are visible in the catalog.

The second comparison keeps the earlier genuine Git fork and selects
one sibling per disposable catalog. Both sibling exports have the same
package name and binding version but distinct immutable snapshots.
The [ordinary import code](../../../draft/src/server/lib.rs) checks
this coordinate before updating persistent state. With one already
present, importing the other exact sibling should be refused, while
its Git object remains intact. A Git compare-and-swap expecting the
ancestor should independently fail at prepare once the local fixture
ref points at its chosen sibling. The [protocol](ORDINARY-STRUCTURAL-PREPARE-01/protocol.json)
retains the two orientations and exact falsifiers.

## Prior art and alternatives

The [candidate coordinator](RT-24-SNAPSHOT-MAPPING-RECOVERY.md) tests a
mapping revision, worktree generation and publication receipt in a joint
Git ref transaction over the complete common history corpus. Its
prepared/recovered states are separate from ordinary Toolchain import.
This experiment reuses the actual
[ordinary structural](RT-24-ORDINARY-STRUCTURAL-HISTORIES.md) and
[divergent](RT-24-DIVERGENT-ORDINARY-PACKAGE.md) producers, preserving their
caller and provider identities and their refused rewrites. It compares
the respective recorded outputs from those reports and pins the
[historical identity decision matrix](RT-24-IDENTITY-DECISION-MATRIX.md).
It also retains the exact candidate checkpoint rows relevant to the
four structural histories.

Earlier history records and fresh experiments can have different
physical addresses because authored verification history enters each
export. The source scripts, transition requests, selected providers,
retained caller edges, incompatible retarget decisions and candidate
history evidence are pinned. The fresh Git trees, export payload
and snapshot addresses are exact throughout each ordinary run.
There is no asserted equality with a historical commit object from
a different author run.

## Formal model and assumptions

The disposable fixture identifies a selected Git ref `refs/heads/selected`
separate from the checked-out detached tree used for byte inspection.
An ordinary Toolchain SQLite catalog independently stores imported
snapshots. An import result reports `unchecked`. It does not choose
which Git ref a user publishes. The recovery selector in this study
is the exact public ref in the disposable repository. It reads the
tracked package from that commit, compares every payload member with
the independently addressed Git blob, reads the committed mapping
and compares all expected provider and caller edges against public
Toolchain graph inspection.

For each structural history, import both endpoints and open one
ordinary `git update-ref --stdin` transaction with exact predecessor
and target. Read the acknowledged prepare while the input stream is
still open, then close it without sending commit. The Toolchain daemon
is then stopped abruptly and reopened on the same SQLite files. The
next recovery selects the exact existing Git head. A separately issued
ordinary compare-and-swap publishes the prepared target. Repeating the
same old-head expectation fails. Reopening the target twice must give
the same exact package and caller selection and one new reflog entry.

```mermaid
flowchart LR
    A["Persist predecessor and target Toolchain snapshots"] --> G["Git prepare acknowledges exact old and new commits"]
    G --> H["Observe old selected ref with both catalog snapshots"]
    H --> C["Close Git input without commit, then restart catalog"]
    C --> R["Recover exact Git predecessor"]
    R --> P["Issue separate exact CAS"]
    P --> T["Recover target twice, one ref advance"]
    D["Divergent same-version siblings"] --> S["Select one own disposable catalog"]
    S --> N["Second import and stale Git prepare refuse"]
```

## Experiments and method

**Fixture:** [Protocol](ORDINARY-STRUCTURAL-PREPARE-01/protocol.json),
[pinned ordinary runner](ORDINARY-STRUCTURAL-PREPARE-01/check.py),
[independent comparator](ORDINARY-STRUCTURAL-PREPARE-01/compare.py)
and the four earlier ordinary structural history definitions. Each
divergent orientation starts with its own exact ancestor and selected
sibling. Every SQLite restart uses the same files for that orientation.
No private store writes or injected server hooks are used.
**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux x86-64. The
runner pins the established ordinary server executable and the
chain of fixture inputs used to import its scalar packages.
**Expected output:** Four acknowledged prepares that end without
commit. Two failed stale prepares, each coupled with separate
ordinary same-coordinate import refusals. Independently reproducible
exact ref, tracked payload and caller observations after six restarts.

## Completion criteria and observations

| History | Git while prepared and after restart | Ordinary catalog after restart | Exact recovery and next action |
| --- | --- | --- | --- |
| Independent duplicate | Predecessor selected | Both snapshots | Recover original interface with retained caller, then recover target with two distinct interfaces sharing the implementation. |
| Split | Predecessor selected | Both snapshots | Recover predecessor, then the target with two successors and the original exact caller. Both incompatible required-contract retargets remain refused. |
| Merge | Predecessor selected | Both snapshots | Recover predecessor, then the target with one selected provider and both exact old callers. Both incompatible retargets remain refused. |
| Scoped move | Predecessor selected | Both snapshots | Recover predecessor, then the target's in-package relabel with exact preserved caller. The foreign namespace request remains refused. |
| Divergent left then right | Stale expected-ancestor prepare refuses | Ancestor and left | Recover exact left; right import remains `Conflict` and lookup `MissingReference`. |
| Divergent right then left | Stale expected-ancestor prepare refuses | Ancestor and right | Recover exact right; left import remains `Conflict` and lookup `MissingReference`. |

Per seed, four structural transactions acknowledge prepare and
exit with no commit. Neither the selected ref nor ref log advances at
that cut. The later separately issued exact update advances once
in each structural case. The subsequent stale repeat refuses and the
two normal target recoveries agree. Six daemon restarts preserve the
observed catalog and branch identities. The two divergent attempts
retain the real Git conflict, fail to prepare the stale comparison,
leave the selected reflog untouched and refuse the competing ordinary
snapshot before and after restart. The opposite order independently
recovers the sibling originally refused in the first order. Presence
of the target in the structural catalog, or its absence because of
a divergent coordinate conflict, is distinct from branch selection.

### Negative results and authority boundary

The selected branch stays at its predecessor after the acknowledged
prepare exits. Recovery selects that predecessor even with the structural
target already warm in the ordinary catalog. The diverging second import fails without replacing
or adding an exact snapshot to the corresponding SQLite catalog.
Ordinary `import_package` exposes the package path and the tested
`commit_workspace` exposes the workspace, expected revision and process
cases. These are the previously observed ordinary public interfaces.
The ordinary fixture performs no shared mapping-generation update or
integrated Git/Toolchain authority decision. The older candidate
coordinator's exact interruption results apply only in its own
local test protocol.

## Limitations and decision boundary

The test adds a real externally visible Git prepare cut and a normal
same-coordinate catalogue refusal. It does not exercise all candidate
coordinator interruption points over all histories in an ordinary
public route. In particular, these observations do not close the
authority needed for joint lineage decisions, authorized caller
retargets, or actual worktree-generation and coordinated recovery
under RT-19, RT-20, RT-22 and RT-23. Ordinary local branch selection
of either sibling in its own disposable catalog is not a resolution
of their divergence.

## Draft impact and traceability

This advances [Stage 4 snapshot-mapping-recovery/c2](../../research-management/registry/stage-4.json)
and preserves the [ADR-014 implementation deferral](../../../draft/adr/014-git-semantic-merge.md).
The implementation question remains how to coordinate exact caller
and mapping decisions, normal worktree generation and branch outcomes
across the four maintained surfaces. The same cohort and all
interruption boundaries would then need testing with the coordinated
entry point. No candidate architecture is promoted here.

## Reproduction and quality-gate review

Run from the repository root with the established pinned ordinary
server and standard verifier environment. The [seed 37](ORDINARY-STRUCTURAL-PREPARE-01/replay-37.json.gz)
and [seed 91](ORDINARY-STRUCTURAL-PREPARE-01/replay-91.json.gz) receipts
record exact addresses and process outcomes. The
[recomputed summary](ORDINARY-STRUCTURAL-PREPARE-01/summary.json)
compares stable results across both authored inputs.

```sh
study=research/toolchain-and-collaboration/RT-24/ORDINARY-STRUCTURAL-PREPARE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    > "$out/replay-$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/replay-37.json" "$out/replay-91.json" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
```

Q1–Q5 review covered pinned prior scope, exact ref and snapshot
identity, independent tracked blob and SPG comparison, negative and
refusal states, and the unchanged authority boundary. Hosted Mermaid
rendering and external review were not performed.
