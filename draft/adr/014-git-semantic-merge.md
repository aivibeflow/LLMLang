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
6. **Validate repository-wide consistency.** A per-file merge driver is not sufficient evidence that a multi-file Semantic Program Graph is consistent. The design must provide a repository-level validation/coordinator step before accepting the merged state. Required semantic checks must pass before publication.

## Semantic merge validation and rollout

### Implementation plan

1. Import package snapshots through [ADR-024](024-package-directory-and-protobuf-dumps.md) and verify that representation-only changes yield an empty semantic diff.
2. Implement semantic diff over stable IDs and hash-relevant content.
3. Implement three-way merge for independent additions, update/update, delete/update, rename/move, and explicit split/merge lineage.
4. Validate graph integrity and cross-file references after merge.
5. Add a Git merge-driver prototype and end-to-end tests using real temporary repositories.
6. Benchmark merge correctness, conflict rates, runtime, and cache/store reconstruction cost.
7. Use prototype evidence to refine the merge policy.
