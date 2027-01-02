# RT-24 — Snapshot mapping recovery across common lineage histories

**Study** `snapshot-mapping-recovery`, criterion `c2`. **Baseline** `f65b79c82e9399439205ff004d5fdf6b956442cc`.

[PLAN §4.5](../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle) asks how each lineage alternative composes with caller decisions, snapshot mapping and interrupted publication. The completed [common history corpus](RT-24-COMMON-IDENTITY-HISTORIES.md) gives seven exact two-snapshot histories and one divergent Git history. The [RT-23 recovery study](../RT-23/RT-23-EXACT-TREE-COMMIT-RECOVERY.md) demonstrates a Git operation receipt on a different scalar fixture. Here the same historical inputs pass through a bounded caller-preserving mapping and the exact Git publication protocol. The [preregistration](SNAPSHOT-MAPPING-RECOVERY-01/scope.md) fixes the controls and the claims that would be falsified.

## Criteria and boundaries

| Test | Falsifier | Bound result |
| --- | --- | --- |
| Selection and caller decisions | An ambiguous, absent, relocated or recreated occurrence silently changes the pinned call. | All seven histories match the independently stated candidate and refusal table. The divergent history retains all proposed alternatives and no branch is published. |
| Reconstructed snapshot and combined publication | A different snapshot, mapping revision, caller pin, selected regular file or Git parent enters the proposed commit. | All 21 caller-preserving combinations reconstruct the exact archived catalog and retain its selected ordinary file. A new mapping can accompany an unchanged semantic snapshot. |
| Recovery across interrupted updates | Partial export is current, Git branch and receipt are inconsistent after the tested steps, or the same operation makes two commits. | All 84 process exits reach their declared checkpoint. Two fresh retries per exit yield the same exact commit, and 21 completed combinations reconstruct from a separate clone. |
| Negative admission | Same-snapshot stale mapping before or during transaction, independent same-tree commit, changed generation, missing retained callee or unapproved retarget is admitted. | All six controls are refused. The separate divergent history yields a native Git catalog conflict. |

The candidate uses the accepted separation of authoritative Git from derived data and immutable call pins. The tests compare local recovery protocols. Semantic merge, rebase and cherry-pick implementation remain deferred. [ADR-014](../../../draft/adr/014-git-semantic-merge.md) · [ADR-020](../../../draft/adr/020-immutable-objects-and-implhash-calls.md)

## Mapping and caller observations

A physical Git commit identifies the repository tree. The fixture's semantic snapshot identifies selected slot and value pairs. A mapping revision additionally binds the policy, exact predecessor and candidate histories, declared caller decisions, and previous revision. The operation also records a Git object for the expected local generation. The experiment stores the mapping in the committed tree and updates its dedicated Git ref together with the publication branch and operation receipt.

Each modeled caller has an exact call site, target identity, required-contract identity, callee value pin and derived caller hash. The required contract is fixed by the fixture, and is separate from the callee's declaration. Retaining a call retains its old caller and callee hashes. Selecting a proposed continuation does not modify the actual call. Choosing a different callee would need a separately authorized caller decision and evidence against the exact required contract. The fixture retains every old value in Git and tests preservation. It does not claim a behavioral proof for any new callee. [RT-19 snapshot boundary](../RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md#43-snapshot) · [RT-20 caller decisions](../RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md#stage-4--analyze-caller-compatibility-per-edge)

| Common history | Stable entity proposal | Explicit lineage proposal | Scoped slot proposal |
| --- | --- | --- | --- |
| Presentation rename | Unchanged pin | Unchanged pin | Unchanged pin |
| Independent duplicate | Unchanged continuing pin | Unchanged continuing pin | Unchanged continuing pin |
| Body edit | Compatibility required | Compatibility required | Compatibility required |
| Split | Unresolved | Two successors, unresolved | Unresolved |
| Merge | Unresolved | One successor for each old caller, compatibility required | Unresolved |
| Same-value recreation in one slot | Unresolved | Unresolved | Same slot, different lifetime |
| Move across scopes | Move authority required | Move authority required | Unresolved |
| Divergent edits | Unresolved conflict | Unresolved conflict | Unresolved conflict |

A raw match does not imply authority. In particular, the same slot and identical value do not establish continuity across recreation. Rename and recreation both preserve the witness's semantic snapshot hash while changing the historical Git tree. On these histories a snapshot-only comparison would miss a meaningful mapping revision. This supports retaining separate versions and exact concurrent preconditions, while leaving the wider choice between candidate lineage policies open.

## Interrupted worktree publication

```mermaid
flowchart LR
    A["Accepted fixture snapshot and preserved callers"] --> E["Partially staged private index"]
    E --> T["Prepared exact combined tree and commit"]
    T --> G["Transaction checks branch, mapping and generation refs"]
    G --> P["Branch, mapping and operation receipt advance"]
    P --> R["Reconstruct exact snapshot and durable reply"]
    E -. "process exit" .-> Retry["Inspect real refs and retry"]
    T -. "process exit" .-> Retry
    P -. "process exit" .-> Retry
    R -. "process exit" .-> Retry
```

The private Git index is distinct from the live worktree index. Before preparation, the test deliberately exits after staging the mapping path and before the selected regular file is present. Before publication, it exits with the exact target commit already prepared and all public fixture refs at the old state. After the Git transaction, the ref observations identify the same prepared commit even if the client receives no reply. After the durable result, repeated inspection yields the same answer. The fresh clone reconstructs the catalog, every selected value, all pinned older values and the mapping and selected regular bytes from the committed tree. The test also checks that both an unrelated staged file version and a separate unstaged version survive all replay paths. [RT-22 synchronization contract](../RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md#91-commit-means-synchronized-llmlang-and-regular-file-state) · [RT-23 sequencing](../RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md#92-commit-preparation-and-synchronization-protocol)

The native divergent `git merge-tree` attempt exits 1 on the catalog path and leaves the branch refs unchanged. The six separate controls use disposable Git copies. Two advance the mapping ref to another map over the same snapshot. The second submits the already-prepared ref transaction directly and confirms that the failed mapping comparison leaves the branch and receipt unchanged. Another control advances the generation ref while the semantic and branch snapshots stay fixed. A different operation with the same candidate tree and parent also fails recovery for the original operation. The body-edit control removes an old, unselected callee still referenced by the preserved call. A final control materializes a new, correctly readdressed mapping containing an unauthorized retarget and refuses it at the caller decision.

| Local interruption | Prepared record on disk | Branch, mapping and receipt advanced | Final result on disk | Observed per exit |
| --- | --- | --- | --- | ---: |
| Partial private export | No | No | No | 21 |
| Prepared tree | Yes | No | No | 21 |
| After ref publication | Yes | Yes | No | 21 |
| After final record | Yes | Yes | Yes | 21 |

These are process-level observations of a bounded coordinator for local test repositories. Filesystem durability under power loss, crash inside a Git transaction, an external mutable semantic database, concurrent live worktree edits, and remote authority are open. The modeled mapping and generation tokens do not constitute production Toolchain synchronization. The remaining criterion needs a real RT-19/20/22/23 exercise that materializes separately verified migrations, runs normal worktree generation changes and checks interruption/reconciliation across the actual surfaces. Criterion `c2` remains partial in this report. The completed historical fixture corpus retains its status.

## Reproduce

Use CPython 3.12.14 and Git 2.56.1 on Linux x86-64. The runner rebuilds and compares the exact archived input histories before executing the new test. It deletes archival clones that are no longer needed and performs each process/recovery case in a separate disposable local repository. It has no remote dependency. The ledger records exact input and output identities, per-checkpoint state, caller proposals and refusals. Two Python hash seeds reproduce identical bytes. The diagram was checked against the observed refs and process exits. No benchmark timings or hosted rendering are reported. [Runner](SNAPSHOT-MAPPING-RECOVERY-01/run.py) · [Ledger](SNAPSHOT-MAPPING-RECOVERY-01/evidence.json)

```sh
study=research/toolchain-and-collaboration/RT-24/SNAPSHOT-MAPPING-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" --output /tmp/snapshot-mapping-recovery.json
cmp "$study/evidence.json" /tmp/snapshot-mapping-recovery.json
```
