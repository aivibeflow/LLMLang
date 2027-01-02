# RT-20 — Planned action coverage at the Git publication boundary

**Study** `verified-caller-migration`, criterion `c4`. **Baseline** `f25984aa44fd6294f31c4b1700fb23e963d99f24`. **Disposition** Partial evidence. The complete Toolchain Server workflow remains unmeasured.

[PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20) asks the Toolchain Server to reject an incomplete Change Impact Plan before mutation and to publish only the exact validated Git candidate. The [prior tree-bound experiment](../RT-24/RT-24-TREE-BOUND-CIP-PUBLICATION.md) compares source-derived caller coverage and exact Git tree identity. This study checks the gate's execution evidence boundary in source, then compares a candidate action roster and receipt boundary on the same real Git fixture. [Preregistered scope](CIP-PUBLICATION-ACTION-REVIEW-01/scope.md)

## Normal Toolchain route

The pinned [MCP tool schema](../../../draft/src/server/main.rs#L804) registers `apply_change_set`, `verify_workspace` and `commit_workspace`. The corresponding dispatch uses [strict Rust request types](../../../draft/src/server/lib.rs#L3197). Apply takes a workspace ID, expected revision, idempotency key and operations. Verify and commit take a workspace ID, expected revision and optional process-case flag. Those inputs omit a Change Impact Plan, action records and an exact Git tree or ref.

The [apply implementation](../../../draft/src/server/lib.rs#L501) clones the checked workspace, applies its structured operations, validates the edited program and advances the workspace revision. The [commit implementation](../../../draft/src/server/lib.rs#L2389) re-verifies the specified revision and [stages and publishes SPG package files](../../../draft/src/server/lib.rs#L2450) with a state journal. These are workspace revision and package guarantees. They do not exercise a complete CIP and coordinated Git worktree publication boundary. The runner reconstructs the available fields and dispatch from pinned source blobs and searches the normal Rust server sources for the named CIP and Git publication integration tokens. No composed entry was identified. No native server request was sent in this study. [Accepted workspace architecture](../../../draft/adr/015-toolchain-server-semantic-api.md)

## Disposable Git comparison

The maintained [tree-bound CIP fixture](../../PROTOTYPES/DEPENDENCY-GRAPH-01/tests/test_rt24_tree_bound_cip.py) prepares one provider change, an exact guarded caller rewrite and an approved ordinary file. Its approved plan contains one provider rebuild, one provider test action and one caller rewrite. The baseline is `86eb8a0f7a1aae29361a8276837011e43e70bc41`. The approved candidate is `ba1fd34fc00ae730906ed586ec7aaf4ba2769eaa`, with tree `e3f59520b288adff119fcca75b0d0a6e798af6cd`. Fixture construction happens before the comparison boundary. The experiment observes the detached worktree, raw live index, tracked bytes, all Git refs and operation receipt before and after each request.

~~~mermaid
flowchart LR
    P["Frozen plan, exact tree and action records"] --> A["Research adapter checks the action roster"]
    A --> R["Check exact plan, subject, candidate, tree and records"]
    R --> T["Existing source-bound semantic diff and Git candidate gate"]
    T --> G["Git transaction advances branch and exact operation receipt"]
    A -. "incomplete or extra plan" .-> X["Refuse before publication; Git state stays fixed"]
    R -. "missing, stale or substituted" .-> X
~~~

The unchanged gate consumes an already approved candidate and a plan. Its source checks source audit bindings, the planned call-site decisions, the materialized semantic diff and the exact prepared commit before invoking Git publication. It has no action execution receipts as inputs. This is a source-level boundary: the gate checks whether the tree matches the plan's structural obligations, while actual execution and evidence authenticity require the separate checks described in the [action execution audit design](RT-20-CIP-ACTION-EXECUTION-AUDIT.md).

The separate research adapter binds each supplied record to the exact action, old subject, plan, candidate commit and tree. It compares the complete authorized roster and rejects extra, missing or duplicate records. Each allowed record is a declared fixture premise. No record in this adapter constitutes proof that a compiler, semantic test or verifier executed. The fixture gate still performs the unchanged source-bound and Git publication checks.

| Disposable Git trial | Observed result |
| --- | --- |
| Exact plan, three bound fixture records and exact prepared commit | Published the approved commit and operation receipt once. Retry resolved to the same receipt and branch. |
| Remove provider tests or add an unexpected planned action | Two refusals before entering the publication gate. |
| Omit, add or duplicate an action record | Three refusals before entering the publication gate. |
| Supply a record for a stale plan or earlier candidate | Two refusals before entering the publication gate. |
| Substitute ordinary bytes with the same semantic root | Refused the different Git tree before entering the gate. |
| Supply another commit with the same tree and parents | Refused the different prepared commit before entering the gate. |

All nine refusals retained identical observed refs, raw index, tracked bytes and status. The accepted trial created precisely one first-parent advancement, retained the approved ordinary file bytes, and retried to the same Git receipt. The controls distinguish action-roster and evidence failures from changes in physical source or commit identity.

## Remaining test

Criterion `c4` remains open. To meet it, exercise a normal Toolchain entry that accepts an exact approved plan before workspace mutation, checks real execution and applicable evidence for every action, and makes the Git publication conditional on worktree generation, the candidate tree and receipt. Reuse these cases to require unchanged worktree and ref observations for refusals. The separate `c3` criterion still owns independent proof of propagation, dynamic completeness and action effects. This experiment introduces no production gate changes.

## Reproduction

CPython 3.12.14 and Git 2.56.1 on Linux x86-64. The [runner](CIP-PUBLICATION-ACTION-REVIEW-01/run.py) runs ten disposable repositories and records exact actions, simulated completion bindings, candidate identities and observed Git state in the [ledger](CIP-PUBLICATION-ACTION-REVIEW-01/evidence.json). Seeds 37 and 91 reproduce byte-identical results. The existing tree-bound CIP, tree gate, Git recovery and semantic-diff suites passed 27 tests. The diagram was checked against the experimental paths. GitHub rendering was unverified.

~~~sh
study=research/toolchain-and-collaboration/RT-20/CIP-PUBLICATION-ACTION-REVIEW-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" > /tmp/llmlang-cip-action-review.json
cmp "$study/evidence.json" /tmp/llmlang-cip-action-review.json
(cd research/PROTOTYPES/DEPENDENCY-GRAPH-01 &&   python3 -B -m unittest tests.test_rt24_tree_bound_cip tests.test_rt24_merge_tree_gate   tests.test_rt23_commit_recovery tests.test_candidate_semantic_diff_cip_v2)
~~~
