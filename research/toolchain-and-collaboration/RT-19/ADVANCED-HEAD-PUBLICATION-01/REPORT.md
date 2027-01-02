# Competing Git child after a lost workspace publication reply

**RT-19 · toolchain-workspace-recovery/c3 · 2026-12-25.** Partial executable
evidence. Criterion open. No change to [ADR-014](../../../../draft/adr/014-git-semantic-merge.md)
or [ADR-015](../../../../draft/adr/015-toolchain-server-semantic-api.md).
The source was `0d951a6fe7b2199a6d6c22ae6df9b24e09cb212b`.
Before observation, push and remote ref lookup on
`work-1098-workspace-recovery-dec25` confirmed [protocol](protocol.md)
`9376729c138c5d49b414e8bcbc716cd53dd959da` and then [runner](run.py)
`3878e5a4a1fd2f780b9fcd460807fba75a56528a`. The registration is on
that isolated branch only. [Raw observations](raw.json.gz) ·
[Independent audit](audit.py) · [Per-cell IDs and outcomes](summary.json)

## Does the same clean Git child predict the recovered selection?

No. Each store had one predecessor and one external child shared by
both clients and both interruption points. Every first import pointed
to a clean checkout of the child containing B. The result depended on
whether A's export was visible at interruption.

| Last passed stage before SIGKILL | Before explicit import | Import of B | Revision 1 retry of A | Final 2.0.0 |
| --- | --- | --- | --- | --- |
| Pending journal written, four cells | Staging cleared, both open | Accepted unchecked | Binding version conflict | Exact external B, return 44, no local export |
| Package published, four cells | Exact pending A recovered and committed | Binding version conflict | Workspace already committed | Exact A, return 43, local export retained |

The same top-level `Conflict` on A's retry covered opposite publication
outcomes. B stayed open and both B commit attempts per store per cut
returned binding version conflicts. After export, the Git child and
Toolchain catalog continued to select different packages at one version.
The [restart implementation](../../../../draft/src/server/lib.rs#L2718)
checks the local export against the journal. It does not consult Git.
The [earlier owner replay](../SAME-VERSION-WORKTREE-RECOVERY-01/REPORT.md)
changed operation order after an idle kill. The [earlier publication
cuts](../../RT-24/GIT-SPG-PUBLICATION-CUTS-01/REPORT.md) started with
a tracked predecessor. Here a competing verified package became the
Git child during downtime and import always preceded the retry.

## Evidence and checks

One pass, eight of eight interrupted calls disconnected, no tooling
retries or paid calls. The bundled maintained HTTP MCP client and the
independent standard-library HTTP MCP client used the same persistent
daemon API, JSON and SQLite. The [existing timing observer](../PERSISTENT-MCP-WORKSPACE-RECOVERY-01/checkpoint.c)
paused the process after a real stage write. The harness killed it and
ran local Git independently. No authorization or service result was
injected. The paired arms used identical edit requests across stores,
with separate seed snapshots per store. Fresh verification metadata
can change the exact pending ID. Compare it within its own run.

The audit reconstructs Git trees from index records and commit IDs
from raw commits, checks the parent, selected table blobs and physical
package inventories, and binds the import path to the recorded root.
Only retained table bytes can be independently rehashed. Other files
have recorded digests. It checks each ordered call, the journal's
workspace programs, revision 1 receipts and their request hashes,
old 42 and new function sources, caller/callee and required contract,
and dependency 1.0.0 returning 11. Both clients recovered identical
workspace SPG reads and exact edit results. Fresh stale requests and
changed same-key requests failed before and after restart. The audit
shares the sibling fixture and source-checking helpers with earlier
research, uses no runner calls, and rejected all six listed corruptions.
This is a deterministic comparison with shared seeds, not a sample
of independent failure probabilities.

## Remaining c3 scope

The [HTTP dispatch](../../../../draft/src/server/http.rs#L303) accepts
one configured owner bearer at a time. Endpoint modes were 0600.
Anonymous discovery before and after restart and retired bearer
discovery after restart yielded 24 HTTP 401s. Those checks establish
only the tested discovery boundary. No second valid principal or
per-workspace differential decision was available. The observed
commit schema takes workspace ID, expected revision and optional
process cases. Import takes a path. Neither supplies expected Git
parent and worktree generation together with a durable operation
receipt. The recorded linkage is an external observation.

Keep c3 open until supported authority permits a paired allow/deny
test for two valid principals on the same revision and a maintained
coordinated publication can be interrupted across Git selection and
catalog recovery. Repeat this child advance, then retrieve a durable
receipt bound to principal, revision, snapshot, Git parent and exact
worktree generation. No deferred repository operation was attempted.
No claim about simultaneous writers, power loss, latency or a
recommended configuration follows.

## Reproduce

Linux x86-64, Rust 1.85.1, Python 3.12.14, Git 2.56.1, .NET 8.0.428,
Boogie 3.5.5.0, Z3 4.13.3 and a C compiler. Use the ordinary verifier
environment. Recorded debug binary SHA-256
`5c21a78d87d34d4406019516a880c8c10c952f02ac57b234a0beb81aa93c3c51`.
Run from a clean checkout of this report with assertions enabled.

~~~sh
set -eu
d=research/toolchain-and-collaboration/RT-19/ADVANCED-HEAD-PUBLICATION-01
python3 -B "$d/audit.py" "$d/raw.json.gz" | cmp - "$d/summary.json"
cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$d/run.py" "$out/work" "$out/new.gz"
python3 -B "$d/audit.py" "$out/new.gz"
~~~
