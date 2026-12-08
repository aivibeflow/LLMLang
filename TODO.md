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
