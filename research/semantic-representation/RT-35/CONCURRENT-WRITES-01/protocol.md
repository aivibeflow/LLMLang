# RT35-CONCURRENT-WRITES-01

Study provider-selection-races/c2 on 24d7c4f40ab8f71474a4c612d620f93cd7967720.
Interleave selection, contract edits and binding under each policy. Compare
against exhaustive resolution on the active revision and record stale,
ambiguous or incompatible selections and their diagnostics.

The [published snapshots](../PUBLISHED-RACES-01/REPORT.md) used serialized
edits. Can two independent clients both write the same draft revision
when the contract changes during a selection handoff? Does a currently
incompatible top row remain discoverable before publication?

Use the locked ordinary debug MCP daemon on local Linux x86-64. One fresh
store per memory, json and sqlite. Two HTTP sessions per store. Freeze
[provider fixture](../PROVIDER-REVISION-BINDING-01/check.py) constants,
helpers and edition 2.5.8.1.1 at baseline. Publish v1 get >=40 with
fallback 41, architecture 42 and C export. For every cell rediscover v1
and open a fresh v1 draft. Replace the contract and all bindings at a new
version. Use these three active tables (fallback, arch, optional Linux).

| Table | Bound | Providers |
| --- | --- | --- |
| shadow | 42 | 42,46 |
| tie | 42 | 46,42,43 |
| weak | 43 | 46,42 |

Inspect each current SPG and discover get. Test obsolete v1 draft bind
and wrong exact prior. Use [three policies](../RT-35-PROVIDER-POLICY-ADAPTER.md).
Fresh takes a unique target winner only if compatible, without bypassing
an incompatible top row. Candidate-only takes discovered v1 42 if still
present and compatible irrespective of priority. Retained binds its v1
choice on an independent v1 branch with a distinct version. Treat holds
as holds. For weak holds only, separately submit a forced exact 42
negative control. For fresh tie, race another discovery instead. A
candidate-only tie override is an explicit authored exact row and must
never count as a resolved tie in the preceding table.

```mermaid
sequenceDiagram
  participant A as Selecting client
  participant S as Shared daemon
  participant B as Editing client
  A->>S: Discover retained and active get
  par Same start barrier or serial controls
    A->>S: Exact bind or held tie query
  and
    B->>S: Replace public contract and target rows
  end
  A->>S: Inspect and rediscover current revision
  A->>S: Check publication and retained snapshot
```

For each table and policy run bind-first, edit-first and simultaneous
release from a barrier on separate client threads. Record monotonic call
intervals. Distinguish client overlap from daemon concurrency. Second
edit raises the bound to 44 with fallback and arch 46 and Linux 44 if
present. No retries. Check obsolete commit when revision moved, publish
the winning draft, inspect refusal state or published SPG and build tied
exports for AmbiguousBinding. Commit and inspect detached retained
branches too. Require a single winner for same-revision competing writes,
StaleRevision for the loser, both writes for distinct drafts, Conflict
for wrong prior, unchanged retained rows and VerificationFailed on weak
exact publication. Expect top 42 visible before compatibility checks on
weak drafts. Any deviation refutes that prediction. Preserve unexpected
diagnostics. No automatic policy is assumed.

Budget 27 cells per store, 90 seconds per RPC, 800 tool calls per store.
Record raw requests, replies, tool schemas, decisions and revisions.
Separate oracle enumerates every binding and recomputes ranking,
contract compatibility, actual selection, write effects and checked
publication by revision. Test omissions, duplicates, stale scope, wrong
identity and changed verdict. Retain interrupted attempts, publish any
amendment before new runs. Report descriptive counts, no timing inference.
No product changes. Keep c2 open without a maintained policy-consuming
conditional publication endpoint. Check schema and dispatch on this pin.

## Qualification correction

The first collection at 60cb03a1df175c6715760a344c79125af5d1f085
incorrectly took the first nullary discovery hit. This is a private
implementation returning 43, distinct from the qualified public get
returning 42. It also masked empty public tie results. Preserve the three
initial receipts as a wrong-subject control, exclude them from policy
comparisons and repeat all stores after publishing this correction. Filter
by exact provider_revision.get and require at most one such match at
every lookup. Keep full raw replies. No fixture, schedule or budget changes.
