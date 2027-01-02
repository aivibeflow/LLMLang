# Same-version worktree arbitration after Toolchain restart

**Stage 7 study** `toolchain-workspace-recovery/c3`. **Disposition** Partial.
**Toolchain source** `153976c60f209f761da543f3a8b7e3e3760287f9`.
**Preregistration** `55be8bbe84e4efaca7cd1318bdd653962e643b5e`,
confirmed reachable on `research/toolchain-workspace-recovery-wave`
before execution. [Protocol](protocol.md) · [Raw evidence](raw.json.gz) ·
[Independent audit output](summary.json)

## Question and method

An ordinary Toolchain catalog associates one snapshot with a package
name and binding version. An external editor can place a separately
verified package with that same coordinate in a Git worktree. We asked
which exact subject would win when explicit import and publication from
two edited workspaces compete after a persistent restart. The two clients
used the same stock daemon over loopback HTTP. The maintained client and
the independent standard-library MCP implementation each applied both
edits and performed the full restart sequence. Each pair started from
identical copies of its prepared store and Git checkout, with the same
request arguments and external package.

The earlier [persistent publication replay](../RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md)
covered simultaneous version candidates without a competing import from a
tracked package. The [dirty-view replay](../RT-19-DIRTY-IMPORT-VIEWS.md)
distinguished HEAD, index and worktree imports with a fresh package
version. The [Stage 4 replay](https://github.com/aivibeflow/LLMLang/blob/7baa58c1879e8c4856a618fd117e2a2f86ba4cde/research/toolchain-and-collaboration/RT-24/GIT-SPG-PUBLICATION-CUTS-01/README.md)
used the same prepared server to observe interrupted publication. This
experiment terminated the daemon after both edits were acknowledged and
persisted, then applied the external worktree edit while the daemon was
down. The ordered conflict at one package version is the new comparison.

~~~mermaid
flowchart LR
    P["Both edited workspaces at revision 1"] --> R["Kill daemon, edit tracked package, restart"]
    R --> I["Import external 44 package first"]
    R --> C["Commit workspace A with 43 first"]
    I --> IV["Catalog selects 44; both workspace commits refuse"]
    C --> CV["Catalog selects 43; import and workspace B refuse"]
~~~

Both paths retained Git's selected 42 package in HEAD and the index.
The physical worktree contained the external 44 package.

## Observed outcomes

| Order | Result across both stores and both MCP clients | Workspace state |
| --- | --- | --- |
| Import first, four cells | Exact external 44 snapshot admitted as `unchecked`. No 2.0.0 export under the daemon's package directory. Both commits returned a package-version `Conflict`. | Both workspaces stayed open at revision 1. |
| Commit first, four cells | Verified 43 package published. The external import and workspace B's commit returned a package-version `Conflict`. | Workspace A became committed at revision 1. Workspace B stayed open at revision 1. |

The 44 package had already passed verification in the separate producer
catalog. `unchecked` describes its import receipt. Even the 44
workspace could not publish its own candidate after import selected the
external 44 snapshot. Equal source, caller implementation, callee
implementation and required contract therefore did not authorize a second
publication at that coordinate. In the commit-first pairs, A's exact
snapshot ID varied between fresh publications. Their canonical functions,
call edges and dependency pins matched. In the import-first pairs,
both clients recovered the same pre-existing external snapshot ID.

All eight restarts preserved both accepted edits and the old dependency
pin. Read-only catalog checks and the public SPG reads independently
bound the selected subjects to the exported scalar bodies and exact
caller/callee/contract triples. The oracle recomputed 16 receipt digests
from the original requests and matched all 24 exact retry results. It
verified 16 stale-revision refusals, 16 same-key requests with changed
input, and 16 version conflicts. It also checked 24 HTTP 401 responses
for missing or retired owner credentials and mode 0600 endpoint files.
All four deliberately altered evidence controls were refused.

In every cell, Git's worktree had 25 changed paths after the external
replacement. No ordinary operation changed their bytes, the exact HEAD,
the index tree or the index entries. The oracle independently rehashed
the three retained HEAD fixture blobs and matched them to the tracked
index. No operation installed the external package as the local export
when import won.

## Remaining criterion

The maintained daemon authenticated the shared local owner against one
configured bearer. Rotation across restart cannot express two
simultaneously valid subjects with different authority for the same
workspace. The smallest missing access-control input is a maintained
configuration or route that accepts such principals and can independently
report each subject's allow or deny decision for the same operation before
and after restart. The [ordinary permission study](../RT-19-WORKSPACE-PERMISSION-CONTEXT.md)
already covers its separate read-only SPG observer.
[Bearer dispatch](../../../../draft/src/server/http.rs#L303)

Both clients discovered the same ordinary Toolchain schema. The smallest
missing coordination input is a maintained repository/worktree operation
that binds an authorized workspace revision and package selection to the
expected Git parent and worktree generation, with a durable receipt
readable after interruption. This experiment observed ordinary catalog
arbitration and the separate Git and filesystem facts. It does not give
an integrated publication observation, concurrent-arrival result or
power-loss guarantee. Criterion `c3` stays open.
[Criterion](../../../research-management/registry/stage-7.json) ·
[ADR-015](../../../../draft/adr/015-toolchain-server-semantic-api.md)

## Reproduce

The pinned server was the unchanged Linux x86-64 executable built with
Rust 1.85.1. The replay used Python 3.12.14, Git 2.56.1, .NET SDK
8.0.428, Boogie 3.5.5.0 and Z3 4.13.3. Use the prepared server from
the Stage 4 run with the ordinary verifier environment and a disposable
scratch directory. The runner verifies the executable digest and pinned
implementation and fixture source before starting. The compressed logs
retain exact Git/SPG observations and local disposable paths. Bearer
values are excluded.

~~~sh
study=research/toolchain-and-collaboration/RT-19/SAME-VERSION-WORKTREE-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/replay.py" --server "$LLMLANG_SERVER" \
  --scratch "$out/work" --output "$out/workspace-replay.json.gz"
python3 -B "$study/audit.py" "$out/workspace-replay.json.gz"
python3 -B "$study/audit.py" "$study/raw.json.gz" | cmp "$study/summary.json" -
~~~

Fresh runs can assign different exact snapshot and Git IDs. The audit binds each to the recorded input and resulting
selection in that run. No timing or paid-call measurement was taken.
Hosted Mermaid rendering was outside this check.
