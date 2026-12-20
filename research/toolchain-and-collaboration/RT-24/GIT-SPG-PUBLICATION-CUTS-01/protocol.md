# Paired Git selection and ordinary Toolchain publication cuts

**Study** `snapshot-mapping-recovery/c2`, Stage 4. **Experiment**
`GIT-SPG-PUBLICATION-CUTS-01`. **Main baseline**
`153976c60f209f761da543f3a8b7e3e3760287f9`. **PR #1090 head**
`b617cd30bd2c407cb17679585d8855d7b9f540eb`.

Can an exact Git checkout and an ordinary Toolchain catalog recover the same
scalar edit after the Toolchain loses its publication reply at either of two
existing persistence boundaries? Does recovery advance the Git ref or bind
the package publication to an expected Git parent?

## Inputs and pairs

Use the unchanged server built with the pinned lockfile and its ordinary
loopback MCP HTTP entry point. Build the existing RT-19 timing checkpoint
adapter, which pauses only the disposable daemon on the existing timing
journal event. Kill the stopped process and require an actual lost response.
The adaptation does not change Rust server code or create an endpoint.
The Git repositories and persistent daemon states are disposable and local.

Use the pinned RT-19 persistent recovery authoring fixture and the maintained
server end-to-end request helpers. The package `dependency` at `1.0.0`
contains a helper returning 11. The selected `fixture` package initially
has binding version `1.0.0`, a helper returning 42, and a caller pinned to
that helper and its required contract. The authored target at `2.0.0`
changes the helper to 43 and uses the corresponding new exact caller
and required contract. The fixture's alternate 44 workspace is retained
as an unselected sibling, with no attempted publication.

Use JSON and SQLite. Within each backend, copy the same closed, prepared
daemon state and Git repository into two independent arms. Arm A cuts
after `commit_workspace/write pending journal`. Arm B cuts after
`commit_workspace/publish package`. Both cut before state persistence
and use the same prepared `commit_workspace` payload within the pair.
Use one seed (37), four interrupted cells, 90 seconds per MCP request,
20 seconds to observe a stopped process, and 30 seconds per local Git
command. Allow one recorded retry for a setup or tooling failure after
diagnosis. No external Git or Toolchain service participates in the replay.

## Outcomes and checks

1. Record negotiated tools and the `commit_workspace` and
   `import_package` input schemas. Require ordinary predecessor and
   target packages to pass the scalar verification gate. Use Git
   plumbing to record the exact predecessor commit, tree, index and
   tracked blobs. Cut each daemon before it responds, record the pending
   selected snapshot and file inventory, then reopen the same backend.
2. Predict that arm A rolls back the staged export and needs a new
   ordinary commit with the same revision. Arm B should recover the
   published export and reject a repeated commit with `Conflict`.
   Immediately after the restart, a public lookup of the target should
   fail with `MissingReference` in A and succeed in B. Git HEAD, index and
   tracked bytes should still identify the predecessor in both arms.
3. Cold-import the Git predecessor by cloning and importing its tracked
   dependency and fixture directories into an empty catalog. After the
   target is recoverable, record its exact export in a child commit via
   ordinary Git commands, then cold-import the child in a fresh catalog.
   Compare selected views to raw Git blobs, package metadata, file
   inventory, canonical function bodies and exact emitted call edges.
   Preserve dependency coordinates and the archived predecessor.
   Test a stale Git compare-and-swap after recording the child and
   require that its refusal keep the child selected. This external Git
   step occurs after observed Toolchain recovery.
4. Test an ordinary commit request carrying `expected_git_parent`,
   which should fail argument validation. An advertised mapping or
   synchronized publication route, a binding-bearing commit accepted by
   the maintained schema, a changed Git state at restart, mismatched
   Git or SPG bytes/edges, an unrecognized failure, or different recovered
   states falsifies the corresponding prediction. A failed or missing
   probe remains a separate disposition. A missing route is unsupported,
   beyond the tested rollback, recovered publication and Git refusal.

Save exact attempts, tool identity and observed state, including RPC and
local command failures, with transient secrets excluded. Independently
recompute the roster, Git object identities, package and SPG expectations
from the recorded Git bytes and checkpoints. Exercise controls for
omitted/duplicated arms and altered state. Within each pair require the
same Git predecessor and workspace mutation request. Compare semantics
across backends. Opaque authoring identities from independently built
backend fixtures can differ. Compare physical target identity to its own
Git payload and SPG subject in each arm. No timing estimate or external
paid calls are in scope.

The paired contrast isolates the two maintained catalog recovery
boundaries. It cannot substitute for the RT-19/20/22/23 coordinated route
over the full lineage matrix. Preserve the unresolved divergent and
cross-scope cases and the [ADR-014](../../../../draft/adr/014-git-semantic-merge.md)
implementation deferral. Do not add an orchestrator, merge driver,
production hooks or an endpoint.
