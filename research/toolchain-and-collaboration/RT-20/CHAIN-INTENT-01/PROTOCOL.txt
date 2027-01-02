# CHAIN-INTENT-01 · verified-caller-migration c3/c4

At 6aaa24a3bfd67723ca570aeeeb5bd7abec3413b9 can the maintained MCP
route distinguish a requested two-edge migration from a valid subset
or superset? Use the locked debug server, private SQLite daemon and fresh
Git fixture per case. Use sibling ORDINARY-CALLER-REVISION-COMMIT-01
bodies.json (caller template recursively, constants 37 and 38), its
run.py helpers and draft/build/server/tests/mcp_e2e.py first_operations
and second_operations with those values. Insert a wrapper calling main
after main in both lists, select wrapper for entry and main for public.
Use the previous wrapper and its exact content hash for the revision.
No product changes or live refs. Observe tools/list first. No invented
plan endpoint, permission override or automatic Git publication. If
approval input is absent, record that blocker and measure ordinary calls
only. Track the base export in Git and leave that ref fixed throughout.

One run per case, 90 s per request, 15 minutes total excluding build,
retain failures and disclose retries for infrastructure or harness errors.
No sampling or held-out evaluation. Cases in order

1. Full eight operations.
2. Omit wrapper and entry together.
3. Add a fresh function calling the new wrapper after the eight.
4. Omit only wrapper, keeping its local reference.
5. In the wrapper call require the old contract from new main.
6. Replace wrapper callee field with dynamic_targets listing old and
   new main (local reference for new). A shape probe only. Inspect the
   public surface for a supported closed dynamic domain separately.

Record actual apply, verification and commit where admitted, state
before/after rejection, exports and ref. Stop on permission denial.
Ordinary verified publication of 2 or 3 falsifies intent enforcement
by this route. Rejection of 4–6 alone cannot establish it. Independently
derive every expected direct function and contract identity, edge,
selector and compatibility subject from fixture and manifest. Compare
exact outputs and prerequisite order, test missing, duplicate, stale,
wrong and changed-verdict records. Leave open for missing dynamic
dispatch, proof, approved action execution or atomic Git coordination.
