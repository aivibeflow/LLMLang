# TODO

Open items and known issues. Remove entries once resolved.

- [ ] Branch protection on GitHub: the required status check was renamed by this branch
      (`llmlang-scalar-server` -> `llmlang-server`, see `.github/workflows/ci-required.yml`
      and `tools/check_required_ci.py`). After merging, update the required check name in
      the repository settings on GitHub; until then, PRs from this workflow will not
      satisfy the old required check.
