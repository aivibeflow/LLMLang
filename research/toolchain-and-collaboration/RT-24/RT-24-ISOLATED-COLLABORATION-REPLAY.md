# RT-24 — Isolated Git clients for review, upstream publication and repair

PLAN §7.3 asks whether separately acting authors, reviewers and publishers can preserve both intended changes and the acceptance invariant during local collaboration. The fixture uses four independent Git clones against one bare local upstream. Two authors edit a reservation example. The reviewer materializes the exact merge tree and checks that two reservations fit within capacity four. The publisher commits the reviewed tree only against its expected upstream parent. Git identities and a trusted review record identify fixture roles. They do not establish independent authentication.

```mermaid
sequenceDiagram
    participant A as Author clones
    participant R as Reviewer clone
    participant P as Publisher clone
    participant U as Local upstream
    A->>U: Transfer exact proposals on separate refs
    R->>U: Fetch proposal and current main
    R->>P: Approve exact tree and expected parent
    P->>P: Persist exact publication intent
    P->>U: Fast-forward main to reviewed tree
    P--xP: Exit after upstream update
    P->>U: Read exact head after recovery
    A->>R: Submit explicit amendment after refusal
```

The target is fixed before the publisher runs. A new publisher process reconciles success when the upstream is already at that target. A different upstream head invalidates a former review. The experiment uses Git's normal non-forced publication into the temporary repository. The publisher creates one commit from each approved tree. Author histories remain available separately via proposal refs.

## Outcomes

All three scenarios publish the first reviewed change and then interrupt the publisher immediately after the upstream update, before it returns an outcome. Three recoveries observe exactly the intended commit. Before that first publication, the other author has obtained approval on the old base. All three attempts to apply that saved approval after the head advances are rejected.

| Concurrent scenario | Initial second proposal | Recovery action | Final reservation values |
| --- | --- | --- | --- |
| Compatible changes to different files | Approved | No amendment | 2 and 2 |
| Different files, shared capacity exceeded | Clean text merge, rejected by whole-tree review | Preserve the original proposal, start from current upstream, amend the requested reservation, obtain a new review | 3 and 1 |
| Both authors edit the same file | Native text conflict | Preserve the original proposal, start from current upstream, explicitly submit the conflicting value for review, obtain a new approval | 2 and 0 |

The two refused proposals never advance main. Each recovery has four logical steps shown above. In the text-conflict case review explicitly accepts the second value in place of the first. The earlier value remains visible in the history and the original submissions remain retrievable. No proposal is lost without a recorded decision. Each final head has three commits including the baseline. A fresh clone checks the expected file contents and exact commit identity. The [ledger](ISOLATED-COLLABORATION-01/evidence.json) records proposal, tree and commit identities, full capacity values and review outcomes.

The archived [48-contributor merge comparison](RT-24-CONTRIBUTOR-MERGES-2026-11-25.md), [review audit chain](RT-24-SIGNED-AUDIT-CHAIN-2026-11-25.md) and [generation publication](../RT-19/RT-19-GENERATION-PUBLICATION-2026-11-25.md) also reproduced byte for byte. The [native recovery authority study](../RT-19/RT-19-RECOVERY-AUTHORITY-2026-11-25.md) repeats its 48 cases with only the host kernel field changed, from 6.18.57 to 6.18.64. Together they support review bound to an exact candidate, explicit recovery of stale work, and reconciliation against observed state.

The new scenario uses one local repository, fixed candidate paths and a trusted fixture coordinator. Its process exit does not model power loss or uncertainty after an arbitrary remote failure. The recovery predicate proves the observed exact head, with action attribution left to verified external receipts. The study makes no claims about authenticated team members, production scale, independent capacity-group discovery or participant effectiveness.

## Reproduction

Use CPython 3.12.14 and Git 2.56.1. The [runner](ISOLATED-COLLABORATION-01/run.py) uses scratch repos, creates no remote network effects and pins identity and timestamp for reproducible objects. Hash seeds 7 and 37 reproduce byte-identical results. The diagram was checked against the sequence of client actions. GitHub rendering remains unverified.

```sh
fixture=research/toolchain-and-collaboration/RT-24/ISOLATED-COLLABORATION-01
PYTHONHASHSEED=7 python3 -B "$fixture/run.py" > collaboration.json
cmp "$fixture/evidence.json" collaboration.json
```
