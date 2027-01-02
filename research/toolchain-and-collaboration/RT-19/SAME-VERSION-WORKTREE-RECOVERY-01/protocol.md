# Same-version worktree arbitration across persistent Toolchain restart

**Study** `toolchain-workspace-recovery/c3`, Stage 7. **Experiment**
`SAME-VERSION-WORKTREE-RECOVERY-01`. **Source**
`153976c60f209f761da543f3a8b7e3e3760287f9`. Use the same maintained server
binary as the [Stage 4 paired recovery replay](https://github.com/aivibeflow/LLMLang/blob/7baa58c1879e8c4856a618fd117e2a2f86ba4cde/research/toolchain-and-collaboration/RT-24/GIT-SPG-PUBLICATION-CUTS-01/README.md),
SHA-256 `70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8`
for the recorded runs. Its ordinary daemon and the two HTTP clients come
from the pinned source. The four previously recorded RT-24 internal
publication cuts are excluded.

## Exact workload and matched clients

Using the ordinary scalar helpers `first_operations` and
`second_operations` in `draft/build/server/tests/mcp_e2e.py` from the
source pin, publish dependency `dependency@1.0.0` (returns 11), then
`fixture@1.0.0` (returns 42, direct exact caller and required contract,
and a pin to that dependency). Open two separate workspaces on the exact
same fixture snapshot. Request `fixture@2.0.0` from both, with helper and
required contract 43 in A and 44 in B. Use the same idempotency key
`paired-edit` in both workspaces. The B request differs from the stock
second operation only at the expected result literal in the new contract
and the new helper return literal. See [expected bodies](fixture.json).

For each backend, prepare one closed seed catalog with both workspaces
at revision zero. Produce a verified external export for version 2.0.0
by applying and publishing the exact B request in a separate seed copy.
Track only the dependency and old fixture in a local Git repository.
Each run receives copies of the same seed catalog, Git repository, and
external export for its backend. Two persistent stores (JSON and SQLite)
cross two operation orders and two clients (eight cells, four pairs).
One arm uses the maintained `mcp_client.py` HTTP implementation and one
uses the independent, standard-library `http.client` MCP encoder from
`PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py`. The same client is used
on both sides of restart in each arm. Both negotiate the ordinary
loopback HTTP endpoint and use one valid local owner credential.
Use 90 seconds per exchange, 30 seconds per Git operation, seed 37,
one measured replay, and at most one recorded retry for a tooling failure.
No managed client retries an uncertain mutation in this workload.

## Order and expected state

1. Both cells in a pair execute the identical A and B edits, then a
   new-key stale request using A's revision zero and a changed request
   with A's original key and expected revision 1. Expect one accepted
   revision per workspace, `StaleRevision` for the new key, and
   `Conflict` for changed input with the original key. Check one anonymous
   `tools/list` denial. After acknowledgment and durable state read,
   terminate the daemon with SIGKILL between requests.
2. While the daemon is down, replace the tracked worktree's fixture
   files with the verified external B export. Leave HEAD and index at
   version 1.0.0, then restart on the same store with a new owner bearer.
   A probe with the retired bearer and a probe without a bearer each
   expect HTTP 401. Verify the endpoint file stays mode 0600. Reconciling
   through the ordinary API occurs only after explicit `import_package`.
   Both original workspaces should remain open, at revision 1, and
   recover their exact saved edit receipts and direct SPG pins. Require
   the exact predecessor and dependency pin to remain readable and no
   version 2.0.0 catalog entry before either ordered action.
3. In **import first**, call ordinary `import_package` on the modified
   worktree, then attempt A and B commits with their revision 1. Expect
   the exact external snapshot and two version conflicts, including B
   whose authored scalar semantics match the external package. The
   ordinary import should select the external snapshot in the catalog
   without publishing version 2.0.0 under the server's export root.
4. In **commit first**, commit A, then attempt the same external import
   and B commit. Expect a verified publication of A and two version
   conflicts. The catalog must keep only A for this coordinate and
   leave the external worktree files intact. In either order retry the
   selected edit with its exact key and re-read both workspaces. The
   selected version 2.0.0 subject differs by order.
5. Check exact HEAD, index, tracked worktree bytes, dirty status,
   package inventory, canonical function bodies, caller/callee/contract
   triples, dependencies, catalog entries, workspace state and
   permission outcomes against a separate oracle. Use raw Git objects,
   worktree files, exported SPG JSON, read-only journal and catalog queries,
   and actual MCP observations. Preserve all refusals and positive
   results. Cross-pair physical authoring and verification metadata may
   vary. Within each pair compare exact inputs, initial/reopened state,
   replies whose identities were already fixed, and semantic projections
   for a newly verified A publication.

An unexpected failure or acceptance, a mismatched request, a changed
Git ref or index, a dirty-tree overwrite, a different package subject,
or lost workspace state falsifies its corresponding prediction. Include
oracle controls for a missing cell, altered state, changed request or
misbound external snapshot. A missing production route remains a
separate unsupported outcome. Record the ordinary tool schema and
separately inspect accepted bearer configuration. Exclude simultaneous
distinct valid principals, integrated Repository/Worktree commit and
recovery, actual concurrent arrivals, power loss, and latency. The
study targets serialized order under a shared owner and a clean
persistence boundary after acknowledged work. Runtime probes are local
to disposable stores and Git worktrees, with no live secrets or external
services.
