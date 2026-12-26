# Multi-agent development protocol

**Mandatory for all agents, accounts, task dispatchers and integrators.** GitHub Issues record who may perform work; plans, accepted ADRs, and the research registry define what counts as done. A chat message, checkbox, assignee, label, branch or open PR alone does not reserve work. The normal route is:

```mermaid
flowchart LR
  A[Canonical task issue] --> B[Exclusive scoped grant]
  B --> C[Isolated agent branch]
  C --> D[Draft PR to dev]
  D --> E[Serialized review and integration]
  E --> F[Frozen dev promotion candidate]
  F --> G[Full required pre-merge CI]
  G --> H[Protected main]
  H --> I[Sync main into dev]
  I --> E
```

The diagram describes authorization and integration gates, not automated enforcement. Integration into `dev` is not delivery to `main` or a product release.

## 1. Select and reserve a task before doing work

1. Read the relevant plan/ADR, [agent instructions](AGENTS.md), [contribution rules](CONTRIBUTING.md) and research/evidence rules. Search issues (including closed ones), open PRs, the coordination journal and merged work for the deliverable, plan ID, affected interfaces and paths. Reuse the canonical issue; link duplicates to it. If different issues describe the same outcome, the coordinator chooses one and does not grant both.
2. Use one issue per **coherent independently acceptable deliverable**, not per function or commit. Include:
   - Plan, ADR, or study/criterion IDs and relevant existing issues/PRs.
   - Intended outcome, exclusions, independently checkable acceptance evidence, and implementation status.
   - Dependencies (issue plus required state); required stable inputs and exact selected identities.
   - Write scope: paths/subtrees **and semantic resources** (interfaces, contracts, schema, package identities, generated/shared outputs).
   - Proposed branch, known owners, and expected checkpoints. Split only when pieces have independent scope and acceptance; a tracking issue is not a lease for its children.
3. Request the **whole scope** in the task issue, naming GitHub login, a fresh public worker-instance nickname, unique request ID, proposed branch and expected duration. Different ChatGPT/Codex accounts may share one GitHub login: each session is a different worker and must not reuse a grant. Do not publish credentials, private session IDs or personal account details. Read-only discovery and proposing scope are allowed while waiting; implementation, costly experiments, publication and edits are not.
4. A plan item being open does not authorize spending resources. A task is ready only once its dependencies are integrated in `dev` at known revisions (or included in an explicitly ordered, inseparable integration batch with jointly reviewed acceptance). Owner approval of a language design, external axiom, release or cost is separate from claiming a task.

## 2. One authoritative project coordination journal

The project owner identifies **one canonical open GitHub coordination issue**, lists its link in repository guidance, and names **one active coordinator instance** for an epoch. A steward with repository permission may implement operations on that coordinator's behalf, but no second actor independently allocates scopes or merges. The authoritative journal is the coordinator's append-only comments in that issue. Task-specific requests, progress and PR links live in task issues; each authoritative event is linked back to its task. Assignees, labels, boards, local notes and task comments are conveniences, not locks. A request is not a grant.

This is a cooperative protocol. GitHub accounts, nicknames and comments do not provide hostile-worker isolation when credentials are shared. All participants MUST honor the owner-designated single writer. Do not claim technical enforcement that has not been installed. An automated allocator may replace, but not run alongside, the manual allocator. In case of conflicting authority, ambiguous publication or incomplete access, stop grants and merges and reconcile with the owner.

Before any state change, replay **all pages** of current authoritative comments in order, or a verified owner-approved checkpoint with its complete live reservation set and high-watermark followed by every subsequent page. Verify no gap, conflicting epoch, edited authoritative event, or unknown merge outcome. Use GitHub server UTC; issue/comment permalink, epoch, task and generation identify the immutable fencing token. Every event has a unique request/event ID and increasing sequence within its epoch. On an uncertain POST or merge result, read back by that ID and actual GitHub state before retrying. Correct a record by appending a superseding event; never edit/delete an authoritative historical event or grant retroactively. If rotating the journal, publish a checked handoff, link the prior issue, and carry forward active and unresolved reservations; never lose archived events.

### Complete scope and conflict checking

The coordinator processes **one ownership/scope change at a time across all issues**. Before granting, check all live grants, pending integration/handoffs, already integrated results, dependencies and open PRs; reserve the complete set or none of it. Path scopes can overlap by prefix; semantic scopes can overlap even when paths are disjoint. Two writes, or a write and an explicitly stable-read reservation, conflict. Ordinary reads may share. Declare a stable read when an assumption must not change during the work, or record the exact version and revalidate on integration. Uncertain scope overlaps are conflicts until narrowed.

Reserve common generated artifacts (catalogs, registry, plans, indices, SPG hashes and bindings) through a designated integrator who regenerates them from all approved inputs, or one explicit reserved writer. Do not let independent agents overwrite a shared derived artifact. Preserve required atomic changes such as ADR and RFC synchronization. Serialize interface or schema changes and dependent callers rather than letting different tasks invent competing designs. Prefer narrow semantic scopes without artificially splitting coherent deliverables.

### Lease state and records

| Event | Required behavior |
| --- | --- |
| REQUEST | Worker requests a task and full scope in its issue. Pending requests do not authorize work. |
| GRANT | Coordinator records epoch, task issue, next monotonically increasing task generation, worker ID, request ID, exact base SHA, branch, all write/stable-read reservations and expiry (UTC); link the grant in the task. Default lease: 4 hours, adjusted for the task. Only one current grant per task. |
| RENEW / AMEND | Worker requests before expiry (normally at halfway) or before changing scope; coordinator checks all conflicts and records the updated expiry/scope. An unconfirmed request or heartbeat does not extend a lease or enlarge scope. |
| HANDOFF / RELEASE / REVOKE | Worker stops editing; records last published SHA, draft PR, evidence, unresolved changes and precise next action. Coordinator records release, disables any armed auto-merge and decides whether reservations are free or held by integration. Cancellation, stop and expiry are not permission to discard work. |
| TRANSFER TO INTEGRATOR | Coordinator explicitly holds the reservations, exact approved head, and integration authority through verification and merge. No worker may keep editing under the transferred token. Never reassign during a pending or unknown merge. |
| ADOPT | Coordinator checks existing remote checkpoint, recent activity, conflicts and former worker if reachable, then grants a fresh generation to the new worker on a new branch referencing the old checkpoint. Old tokens and PRs cannot merge; the integrator may explicitly adopt an exact immutable old receipt. Never restart completed work simply because the former session is gone. |
| IN DEV / DELIVERED | Record actual integrated PR/commit and checks; release scope only after an unambiguous integration or handoff. Mark delivered only after the actual result is confirmed in main. Keep undelivered work visible; do not equate delivery with product release. |

An example authoritative grant record (illustrative values):

```text
GRANT request=R-123-alpha-01 epoch=E1 issue=#123 generation=1 seq=17
worker=@example/alpha-01 base=<full dev SHA> branch=agent/123/1-layout
writes=path:draft/src/library/structure_layout; semantic:layout/record
stable_reads=semantic:contracts/record
expires_utc=2026-12-27T02:00:00Z
```

The actual comment permalink and full base SHA are mandatory, not the illustrative placeholders. Workers check the current grant when starting, resuming, before publishing, and before requesting integration; the coordinator validates it at merge as well. At `now >= expiry`, the worker loses edit/push authority; stop and retain local work, then request authorization to publish/adopt it. Expiry does not itself transfer ownership or free an unresolved integration reservation. Renew/transfer before a merge window that might outlast the grant. If network/state verification fails, stop rather than guessing. No available quota or standing plan overrides an owner stop instruction.

Owner-confirmed coordinator turnover starts a new epoch: freeze the former writer and merge operations, reconcile active grants, all queued PRs and unknown outcomes, then explicitly carry forward valid work with fresh fenced tokens. A nickname alone cannot prove identity or confer authority.

## 3. Develop on isolated branches and integrate into dev

Use an isolated checkout from the granted `dev` SHA, for example `agent/<issue>/<generation>-<short-name>`. A fork is fine. Push only to the granted branch. Never push directly to `main` or `dev`, force-push, rewrite another worker's history, or discard evidence. If a published branch must be replaced, make a successor branch, link its predecessor, preserve the old tip and obtain a new grant/authorized branch amendment. Do not use a different branch to bypass a reservation.

Open a PR **as Draft from creation** against `dev`, referencing the task and grant permalink with `Refs #...` rather than automatic issue closure. The current repository auto-merge workflow arms squash auto-merge for initially non-draft PRs on any target. A ready PR alone MUST NOT be sufficient for automated merging into coordinated branches. Activation requires excluding **all PRs targeting dev or main**, including incorrectly targeted or misclassified PRs, from that unconditional workflow, or an equivalent technical gate requiring the valid coordinator authorization and exact head. Verify existing auto-merge requests are disabled. Converting an already-open non-draft PR is not adequate as a preventive measure. Draft status is neither a lock nor a guarantee that Actions will not run. Do not mark ready or enable auto-merge yourself. If scope expands, stop at that boundary until the coordinator grants the amendment. On conflict, identify the other task and agree integration order; do not silently choose one side's semantic change over another.

Implement universal semantic mechanisms, not per-function fixes. Do not test properties already established by applicable formal proofs; test unproved boundaries and actual compiler/verifier/integration behavior. Run focused checks during development, with broader checks when touching their underlying mechanism. Respect current package storage and proof-reuse rules. Publish useful intermediate checkpoints and report explicitly if a task is blocked. Submission includes actual head, tested base and merge tree, affected invariants, commands/results, limits, exact proof/CI links and remaining work. No unchecked "done" claims.

The coordinator serializes **merges**, not development:

1. Re-fetch `dev` and build the actual combined candidate. Check precise changed paths and semantic scopes, dependencies, resolved bindings/identities, generated outputs, and review the diff. Before IN DEV, evaluate the prospective main landing method and provenance obligations for the incoming changes and existing dev batch. If a history-sensitive result cannot survive a currently supported protected-main promotion, retain it in its own draft branch with evidence and keep it out of dev until the general provenance mechanism or an approved qualified promotion path exists. Obtain independent review if the integrator authored the change; apply the repository external-contributor approval policy at this hop as well. Two sessions under the same GitHub login do not count as two GitHub identities for any required approval.
2. Run affected checks on that exact candidate, plus every configured branch-required check. For registry/ADR/transition checks use the actual frozen target PR base SHA (dev for a task; main for promotion) and prior PR head when needed for retained-obligation validation; never substitute origin/main for a dev base. Current `ci-required` and `ci-policy` PR triggers are main-only; lack of dev automation is not a passing status. Until an appropriate dev CI path exists, accept verifiable targeted checks reviewed by the coordinator and configured required gates, or block if trustworthy evidence cannot be obtained. Do not bypass any existing correctness gate. Reuse proof evidence only when all its actual inputs and checker policy match.
3. Record reviewer, task token, exact PR head, exact dev base, candidate tree and test receipts. Verify both endpoints and the token immediately before merge. An updated head/base invalidates the integration receipt; an expected-head parameter alone does not fence the base. Keep a single authorized dev merge writer/window and enforce up-to-date/merge-queue controls as available. If the base could change concurrently, fail closed. Open only a controlled ready window, with no unattended worker auto-merge.
4. Prefer normal merge commits on `dev` so the exact published source history remains an ancestor. Do not squash/rebase history-sensitive evidence or silently discard a contributor's commits. If a merge cannot be completed while preserving declared scope and history, stage a reviewed successor or block. Record the actual `IN DEV` receipt with resulting SHA and links, close/release the grant and remove its active reservations only after unambiguous integration.
5. A successful API response is not a substitute for verifying resulting refs. If the response is lost, read PR state and actual dev/head/ancestry or retained merge mapping before retrying, releasing or reassigning. Mark unknown outcomes pending. If `dev` breaks, stop new integrations/promotions; repair or revert by PR, identify affected tasks and reopen dependencies. Never reset the shared ref.

## 4. Promote complete batches to main

The owner-designated integrator reviews `dev` for promotion once per active working day, at completed milestones, or when delaying a ready dependency blocks others. No changes means no promotion. One promotion at a time. Post a promotion issue/journal record with exact main base `M`, dev cut `D`, included task PRs/issues, reviewers, prerequisites and acceptance evidence. Freeze merges into `dev` during the cut; agents may continue work on their own branches. Bring main into dev by reviewed forward-only synchronization first if needed; `M` must be an ancestor of `D`.

Open a **draft** PR from an immutable promotion branch at `D` (not from `dev` itself), so GitHub's automatic deletion of merged head branches cannot delete `dev`. Never modify a frozen cut. Fix on dev via ordinary PR, create a fresh cut, and invalidate prior sign-off.

Require the project's **full mandatory CI suite before merging** on the actual combined candidate, every configured required status and approval, plus task-specific acceptance. A docs-fast-path-only result, red/cancelled/missing/stale result, unexpected skip, or wrong-revision receipt does not qualify. Optional suites stay optional unless part of the task's acceptance criteria. The full release/verification gate is distinct from incremental dev checks.

For a documentation-only promotion whose PR receives the fast path, run the full Required CI manual dispatch on the frozen cut and verify its SHA/tree is the proposed candidate with unchanged `M` and `D`; also require the actual PR's base/history-sensitive checks, policy and approval status. Never dispatch unreviewed workflow changes with privileged credentials. A matching tree alone does not certify history. If full pre-merge checks cannot be tied to the exact candidate, block until the proper CI workflow is available. A later push run on main is confirmation, not permission to merge beforehand.

Use only an allowed protected, linear main merge method; do not use a merge commit on main or bypass rulesets. Ordinary history-insensitive batches may squash. Verify the selected landing method will preserve applicable evidence and provenance requirements, including exact research pins for legacy records during migration. A previous successful run is not approval to knowingly land a replay manifest whose tip will be rewritten and fail on the actual main history. If compatibility with the currently supported checker/landing method is not established, keep the promotion blocked. Do not rewrite proof pins or use a case-specific waiver.

Re-read `M`, `D`, actual PR head, required checks and approvals immediately before the controlled merge. A change of main or dev invalidates sign-off; recreate the candidate on the new base and revalidate. Verify the resulting main commit/tree, correct history constraints and subsequent required branch checks. Record the mapping `M,D → landed SHA`, all included task/PR IDs and review/check links. Mark tasks DELIVERED only once their claimed result is confirmed on main, independently of release authorization.

Squash/rebase on main may yield a new main SHA not yet an ancestor of dev. Before reopening dev, use a forward-only **sync PR that actually preserves the landed main commit as an ancestor**; verify ancestry and expected tree. A squash of that sync does not restore ancestry. Configure dev to allow normal merge commits for this purpose, without relaxing main. Never reset/recreate shared dev to simulate synchronization. If landing, chronology or synchronization fails, freeze and repair/revert by reviewed PR and report the actual partial state.

## 5. Evidence identity and research chronology

Formal proof evidence and experimental publication order are different obligations.

**Formal proof identity:** use the exact canonical obligation, actually consumed premises, relevant toolchain/checker policy and certificate or evidence content identities. Hash certificate/artifact bytes where needed. Git commit hashes are not required for the identity or reuse of a formal proof and a rebase does not invalidate an otherwise applicable proof. Keep current `verification_runs` evidence and admission rules. An independent checker must still validate the exact applicable claim.

**Research chronology:** the trusted **project journal** is the intended authoritative source of publication order, independent of Git commit ancestry. Treat it as a cooperative trusted project record, not a cryptographic timestamp service or proof that an unobserved experiment actually ran at a particular time. Where preregistration/selection order is required:

- Register each exact protocol/input manifest and any subsequent selection manifest in the task issue before the corresponding experiment or held-out evaluation starts. Use repository-relative file names, lengths, SHA-256 of file bytes and a deterministic manifest hash; authoritative coordinator confirmation is a project-journal event with its permalink, sequence and GitHub server UTC. Wait for confirmed registration before running.
- Register the actual observation manifest, execution receipt and independent review afterward, linking the exact protocol/selection events and content hashes. Keep the raw files in the repository and bind the checked result to those files. A timestamp/hash is not evidence of semantic correctness or independent execution by itself.
- The verifier of journal-based chronology must verify the exact bytes and stable task/study/criterion identities, authentic coordinator events and their strict sequence, no missing/edited records, and independent observations/controls. Reject missing, superseded or mismatched records, observations registered before their required protocol, and attempts to substitute edited content. Changes to protocol or selection require a fresh registered event and rerun of affected observations. Use journal sequence for ordering even when server timestamps have the same resolution. A changed Git commit hash alone is not a change to the registered content.
- Maintain explicit, durable reachable journal history (including archived issues, checkpoint watermarks and permalinks); trust project governance and GitHub server metadata, not worker-supplied local time. Do not represent the journal as tamper-proof against an administrator or shared credential.

**Transition:** Current research-registry checks still require original published commit chronology for historical and new verdicts until a generic journal-based validator and its independent tests are accepted and enabled. Record both required kinds of evidence during migration. Preserve original reachable preregistration/selection/observation commits and exact citations before either integration hop. Use only currently supported, checked history-preserving integration/replay; an archive ref, equal tree or rewritten commit alone is not proof of chronology. Do not manually retarget historical proof pins, claim a replay commit was published before measurement, bypass existing checks or force a landing whose required replay mapping cannot survive the selected merge method. The target content+journal mechanism removes this dependency for new research only after equivalently strict migration acceptance. No proof format, language semantics or current admission gate is changed by this protocol.

## 6. Activation, existing work and exceptions

A maintainer explicitly creates `dev` from a checked main, identifies the canonical coordination issue and names the coordinator and integrator. Verify branch-update restrictions (PR-only, no deletion or force pushes), permitted dev merge methods, source-branch auto-deletion, trusted approval checks, appropriate CI routes for each target and a full mandatory promotion mode. Retain current protected-main checks. Before activation, remove or technically gate uncontrolled automatic merge for both dev and coordinated main PRs, including existing armed PRs; check that an accidentally opened ready PR cannot merge independently. The manual single-writer issue journal is acceptable for cooperative task allocation, not as a substitute for controlling automatic merge or required branch protections. Do not claim protection that does not exist.

The checkout when this protocol was drafted has **no dev branch**; required CI/CI policy PR triggers target main, and the main ruleset permits squash/rebase, not normal merge commits. The protocol does not itself create a branch, install a label, change repository settings, implement CI, or grant release authority. The owner must activate the workflow and name the coordinator; until then queue new implementation issues instead of silently sending new features directly to main. A governance PR to main can bootstrap these rules. Bootstrap, promotion and authorized incident PRs must also be opened as Draft from creation, checked for previously armed auto-merge, and made ready only in the coordinator-controlled merge window (by the owner or its explicitly designated steward before the coordinator exists).

Inventory open PRs and existing workers before new claims. In particular preserve existing #1069 with its current owner, base and branch; register its actual overlapping paths and semantic reservations, agree explicit adoption or an owner-authorized legacy exception, and avoid duplicating its tasks. Do not automatically retarget, seize, merge, rewrite or interrupt an existing owner's branch. Existing explicitly authorized work may finish within that authorization while the coordinator prepares transition; no new overlapping work is allowed.

Documentation uses the same reservations/PR flow; development checks may be small, not exempt from the full promotion gate. The coordinator prioritizes ready tasks by the owner's goals, dependency-unblocking value, and review/integration capacity. Increase parallelism only across non-overlapping useful work; do not start new tasks merely to spend quota. For urgent fixes accelerate the normal batch if possible. Only an explicit owner-authorized incident exception may use a direct-to-main PR (never a direct push): record the reason, reserve scope, freeze promotion, require full premerge checks/review, and sync the exact landed change into dev before resuming. No worker may declare an exception unilaterally.

A queue/label bot, templates, journal dashboard, history validator and merge queue are follow-up infrastructure, not evidence of existing enforcement. Any future allocator MUST have one globally serialized writer for all overlapping scopes (a per-issue concurrency group is insufficient), durable issue request log, idempotent retries, monotonically fenced generations, and exclusive merger authority. Reconcile outstanding requests after interrupted runs; do not assume GitHub Actions scheduling is FIFO or that one event always produces one run. Do not run two allocators concurrently.

## 7. Protocol acceptance controls

Before activation the coordinator must exercise or walk through these adverse scenarios, and record concrete expected behavior (not a claim of tested automated exclusion):

| Scenario | Required outcome |
| --- | --- |
| Two accounts claim the same ABI/contract or two different issues with overlapping writes | One grant, other waits or receives disjoint narrowed scope. |
| Same login, different worker sessions; grant expires or is revoked | Stale worker stops; a newly granted generation fences its old branch, including a green old PR. |
| Grant or merge response lost, or coordinator turnover | Reconcile journal and remote state before retry/release/reassignment; preserve checkpoints. |
| Worker grows scope, or two tasks edit disjoint paths with the same semantic dependency | Stop and request scope amendment or agree an ordered batch; do not silently conflict. |
| Dev/main or PR head moves while verification runs | Prior receipt is stale; rebase by safe forward integration or recut and rerun affected/full checks as required. |
| Only documentation fast path is green for a promotion | Require the full mandatory pre-merge bundle on the same exact candidate. |
| An accidentally non-draft PR opens against dev or coordinated main | Automation cannot arm or perform a merge without the current coordinator authorization; activation stays blocked until this is established. |
| A task would remove an obligation already integrated in dev but absent from main | The actual dev PR base and previous head checks detect the lost obligation. |
| A history-sensitive task has no supported path to linear main | Keep its completed work/evidence in the draft task branch; do not block the entire dev promotion queue. |
| Research receipts use old Git SHA and landing rewrites history | Preserve original history and supported provenance; block an unsupported landing. Journal-based receipts become authoritative only after validator migration. |
| Promotion branch auto-deletion or main squash | The dev branch survives; sync landed main as an ancestor before reopening. |

Approval of this protocol does not authorize new language semantics, model assumptions, proof shortcuts, or releases. Read the existing plan/ADR and evidence rules as well.
