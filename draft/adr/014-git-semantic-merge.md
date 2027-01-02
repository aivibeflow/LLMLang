# ADR-014 — Git repository and semantic merge

- **Status** — Accepted design
- **Source decisions** — [ADR-014](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/014-git-semantic-merge.md)

## Repository authority and semantic merge

1. **The semantic object store is a derived, content-addressed layer.** It may use KV storage and keys such as `OpHash` and `ImplHash` for lookup, deduplication, dependency traversal, and cache reuse. Its contents must be reproducible from authoritative repository inputs and pinned dependencies; a local cache is disposable.
2. **Keep identities separate.** Git blob/tree/commit IDs identify physical repository content and history. Semantic hashes identify canonical semantic content. Action keys identify computations over exact semantic inputs, tool versions, configuration, and relevant environment.
3. **Use deterministic import/export.** The toolchain imports repository source into the canonical Semantic Program Graph and exports a canonical repository representation and provides a readable view for review. Formatting, declaration order, and file placement must not change semantic identity unless explicitly defined as semantically relevant.
4. **Separate merge semantics from Git integration.** Implement semantic three-way merge over base/ours/theirs graph states. Git is an adapter and invocation mechanism, not the owner of semantic merge rules.
5. **Integrate incrementally with Git.** Start with a custom merge driver configured through `.gitattributes` for LLMLang files. Provide explicit local setup/doctor commands; committing attributes alone does not install the executable or local Git configuration.
6. **Fail closed.** Automatically resolve only cases where the merge rules establish a unique valid result. Report semantic conflicts, invalid merged graphs, and insufficient context instead of silently selecting a side.
7. **Validate repository-wide consistency.** A per-file merge driver is not sufficient evidence that a multi-file Semantic Program Graph is consistent. The design must provide a repository-level validation/coordinator step before accepting the merged state.

## Package storage

Use [ADR-024](024-package-directory-and-protobuf-dumps.md) for the canonical package format, indexes, and deterministic export. Git remains the authority for committed inputs and metadata. Build semantic diffs from reconstructed graphs.

## Semantic merge validation and rollout

### Implementation plan

1. Implement canonical import/export and review tooling for the package format defined in ADR-024.
2. Prove round-trip determinism and that formatting/file moves do not change semantic hashes.
3. Implement semantic diff over stable IDs and hash-relevant content.
4. Implement three-way merge for independent additions, update/update, delete/update, rename/move, and explicit split/merge lineage.
5. Validate graph integrity and cross-file references after merge.
6. Add a Git merge-driver prototype and end-to-end tests using real temporary repositories.
7. Benchmark merge correctness, conflict rates, runtime, and cache/store reconstruction cost.
8. Use prototype evidence to validate the selected package format and refine the merge policy.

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
