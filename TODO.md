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
- [ ] Owner decision (carried): the format and provenance of the verifiable linkage
      evidence for `system_library` migration that item 110 requires (inventory gap 3,
      `migrate_v17_imports` fails closed without a caller-supplied `system_linkages` map).
- [ ] Owner decision (carried, D-3/O-3): how legacy structure families migrate —
      `stdlib` (5 structures, 4 types, 5 bindings incl. scoped Linux/macOS),
      `linux_net` (1/1/1) and `libc` (by dependency order) have no `structure_layouts`
      rows, so the exact projection has no data to derive layout hashes from
      (RF-24 refuses at TB-2). Either an owner-defined legacy-to-exact projection rule
      with restored layout data, or re-authoring these packages under the unified
      profile instead of migrating them. Blocks items 114/115 for stdlib/linux_net/libc.
- [ ] Owner decision (carried, blocks items 123-124): the unified-profile surface for
      syscall/primitive wrapper bodies. All four `builtin` bodies (`builtin__syscall`,
      `builtin__trap`, the two errno slots) return non-scalar surfaces (`AbiResult`,
      `Never`, `CMutPtr<I32>`) and end in raw primitive calls, which the canonical AST
      does not admit (RF-32; only registered float/boolean outcomes are admitted). The
      float-equivalence-oracle classifies them NATIVE_ROW (verified by compilation and
      execution, not the canonical AST). The migrator fails closed exactly per spec
      (`the_shipped_builtin_refuses_at_its_primitive_surface`), and `syscalls` imports
      `builtin`, so items 123-124 stay blocked until the owner defines how primitive
      wrappers exist under the unified profile (an admitted primitive-call family, a
      foreign-declaration route, or these packages remain historical beside unified
      consumers).
