# TODO

Open items and known issues. Remove entries once resolved.

- [ ] Branch protection on GitHub: the required status check was renamed by this branch
      (`llmlang-scalar-server` -> `llmlang-server`, see `.github/workflows/ci-required.yml`
      and `tools/check_required_ci.py`). After merging, update the required check name in
      the repository settings on GitHub; until then, PRs from this workflow will not
      satisfy the old required check.
- [ ] The JSON state store rewrites the entire `state.json` on every mutation, so each
      operation pays O(state): a catalog with ~200 workspaces serializes an 18 MB file
      per change, and a task-clock profile shows the cost dominated by
      `serde_json::ser::format_escaped_str_contents` and malloc churn, followed by the
      `fsync` of the rewritten file. Candidate fixes: an append-only journal with a
      periodic snapshot (the RT-19 variant B publication shape), a SQLite store, or
      lazy persistence that batches mutations. Measure again after any fix with the
      same task-clock profiling setup.
- [ ] Owner question: a static unified-profile catalog JSON (`llmlang-unified-profile-catalog/v1`,
      branch `implement/adr-073-075-catalog`, commit `ade2d6df`, unmerged) was authored per a
      coordinator brief that cited a plan row text that does not exist in `plan-adr.md`.
      It maps to no plan row and no section of the migration algorithm (which migrates
      historical snapshots from a state store, not a static catalog). Contents: unified
      manifest variants for 6 of 10 libraries with unpinned IMPORTS slots mirroring
      historical pins; gated remainder stdlib/linux_net/libc (D-3/RF-24) and darwin_io
      (RF-20 linkage evidence). Disposition pending owner review: merge, keep as
      reference material, or drop.
- [ ] Owner decisions recorded 2026-12-15 (implementation in progress, see plan rows):
      (1) a primitive-call family is admitted to the unified profile — syscall nodes
      with typed outcomes (spec work first); unblocks builtin/syscalls migration
      (items 123/124); (2) the `System` import of darwin_io is a shared library per
      owner decision — witness provenance: owner decision; unblocks item 125;
      (3) stdlib/linux_net/libc are re-authored under the unified profile from their
      main-branch content instead of migrating legacy structures; unblocks 126/127.
- [ ] Open (minor): whether a separate optional verification workflow for the Z3
      tests should exist (currently they run only locally); IM-10 mapping fields
      (provider ABI/linkage not stored in mapping records) and the unreachable RF-40 —
      recorded in the spec-sync report for owner review.
- [ ] Owner question: the self-verifying VERSIONS record carries the whole selected
      projection, so the 1 MiB `MAX_RECORD` limit rejects snapshot saves between
      N=5900 and N=6000 functions on the chain-fixture shape (measured in
      LARGE-SPG-SCALE-01, research/semantic-representation/spg-and-identity).
      Decision needed: a record layout change (externalized projection) or a limit
      raise, or document the boundary as supported-scale.
