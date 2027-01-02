# ADR-014 — Git repository and semantic merge

- **Status** — Accepted design
- **Source decisions** — [ADR-014](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/014-git-semantic-merge.md)
- **Scope** — Git authority, semantic review, and repository-wide merge admission.

## Repository authority and semantic merge

1. **Commit the authoritative program inputs in Git.** A clean checkout and its declared dependencies can reproduce the committed graph. Derived stores and merge caches are disposable.
2. **Review graph changes.** Reconstruct each snapshot and compare semantic objects and edges. Git identifiers address repository snapshots. Semantic identities address graph objects.

3. **Separate merge semantics from Git integration.** Implement semantic three-way merge over base/ours/theirs graph states. Git is an adapter and invocation mechanism, not the owner of semantic merge rules.
4. **Integrate incrementally with Git.** Start with a custom merge driver configured through `.gitattributes` for LLMLang files. Provide explicit local setup/doctor commands; committing attributes alone does not install the executable or local Git configuration.
5. **Fail closed.** Automatically resolve only cases where the merge rules establish a unique valid result. Report semantic conflicts, invalid merged graphs, and insufficient context instead of silently selecting a side.
6. **Validate repository-wide consistency.** A per-file merge driver is not sufficient evidence that a multi-file Semantic Program Graph is consistent. The design must provide a repository-level validation/coordinator step before accepting the merged state.

## Semantic merge validation and rollout

### Implementation plan

1. Import package snapshots through [ADR-024](024-package-directory-and-protobuf-dumps.md) and verify that representation-only changes yield an empty semantic diff.
2. Implement semantic diff over stable IDs and hash-relevant content.
3. Implement three-way merge for independent additions, update/update, delete/update, rename/move, and explicit split/merge lineage.
4. Validate graph integrity and cross-file references after merge.
5. Add a Git merge-driver prototype and end-to-end tests using real temporary repositories.
6. Benchmark merge correctness, conflict rates, runtime, and cache/store reconstruction cost.
7. Use prototype evidence to refine the merge policy.

## Research and contract ownership

### Related documents and ownership

Study this ADR together with the detailed documents below; this ADR records an accepted direction and does not replace their detailed contracts:

- [Git Representation and Semantic Merge](../../research/toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md) — semantic diff/merge rules, conflict model, Git driver/mergetool, and repository-level merge requirements.
- [RT-20](../../research/toolchain-and-collaboration/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md) — complete impact planning, caller migration/preservation, hash propagation, and verified commit gates.
- [RT-22](../../research/toolchain-and-collaboration/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md) — external Repository/Worktree MCP contract, Git operations, commit preparation, and recovery.
- [RT-23](../../research/toolchain-and-collaboration/RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md) — shared semantic state, mapping revisions, incremental worktree views, and synchronized commit runtime.
- [RT-19](../../research/toolchain-and-collaboration/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md) — transport-neutral Toolchain API and semantic Change Set/Snapshot lifecycle.

Ownership: the focused Git Representation and Semantic Merge research owns merge semantics; RT-20 owns semantic impact/hash/caller correctness; RT-22 owns the external Git/worktree operation contract; RT-23 owns runtime synchronization and commit coordination. A successful LLMLang merge must satisfy all applicable contracts, not merely Git's textual merge result.

### RT-24 relationship

[RT-24 — Canonical Semantic Representation, Diff, and Three-Way Merge](../../research/toolchain-and-collaboration/RT-24/RT-24-CANONICAL-SEMANTIC-REPRESENTATION-DIFF-AND-MERGE.md) refines the candidate import/export, semantic diff, merge/conflict, mapping-revision, and prototype contract. RT-24 remains research on the implementation of this accepted direction.
