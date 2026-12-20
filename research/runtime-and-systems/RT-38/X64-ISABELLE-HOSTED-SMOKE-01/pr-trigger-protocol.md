# X64-ISABELLE-HOSTED-SMOKE-01 exact PR opt-in protocol

**Baseline** `baec4d49a0e241d896e93f73ed8f31bf38046674`.
**Criterion** `x64-m0-upstream-refinement/c3` remains open.

Can the optional Isabelle provisioning smoke admit one explicitly
requested same-repository PR head before its workflow exists on the
default branch, while keeping subsequent unrelated pushes outside
Docker provisioning? This qualifies trigger logic only. The existing
`workflow_dispatch` route, image pins, disk checks, proof isolation,
strict proof checks, and required CI remain unchanged in behavior.

1. Accept only a `pull_request` synchronize event with base branch
   `main`, PR number 1090 in `aivibeflow/LLMLang`, a head repository
   equal to the workflow repository, and first run attempt. Check out
   the exact event head with depth two and no persisted credential.
   The Git fixture must be able to reject a stale head or missing parent.
2. Read one fixed marker from the pinned Git tree. The sole-parent
   diff must add or modify that specific path. Require regular
   non-executable mode `100644` and one exact ASCII, LF-terminated
   line of the form `X64-ISABELLE-HOSTED-SMOKE-01 REQUEST 001`, with a
   nonzero three-digit request number. Never execute marker contents.
   Qualifying Git additions or amendments can request a run. An
   unchanged marker, a neighboring path, or removal skips provisioning.
   An unsafe path kind, malformed marker, unverified head or missing
   or multiple parent is a failed preflight.
3. Keep the job token read-only, no secrets or persisted credentials,
   no `pull_request_target`, and immutable checkout and upload action
   references. Skip both the Docker host invocation and receipt upload
   on a nonrequest. Do not put the new workflow in required CI.
4. Preserve positive and negative actual Git fixtures for additions,
   amendments, unrelated and neighboring changes, removals, symlinks,
   executable or malformed marker, wrong revision, and insufficient
   history. Independently validate workflow routing and permission
   shape, and replay the earlier proof and disk controls from the
   pinned manual workflow. No hosted dispatch or proof run is part of
   this local preflight.

The GitHub PR path filter is deliberately absent. PR 1090 had 4,558
changed paths and 408 commits at the recorded base. The documentation
snapshot confirms that public GitHub evaluates up to 3,000 paths, while
older product versions use 300. The narrow job guard and exact last-commit
test avoid depending on that list. [Pinned GitHub documentation evidence](pr-source-pins.json).
