# Git selection after an interrupted Toolchain publication

**Disposition** Partial evidence for Stage 4 `snapshot-mapping-recovery/c2`.
**Protocol commit** `e4dc1e7aa40ec24c39b644a5b9e1612216ac4585`, verified on
`research/snapshot-mapping-recovery-wave` before running the four cells.
**Toolchain source** `153976c60f209f761da543f3a8b7e3e3760287f9`.
[Protocol](protocol.md) · [Raw observations](raw.json) ·
[Independent result](summary.json) · [Registry baseline comparison](registry-baselines.json)

## Question and evidence boundary

The maintained `commit_workspace` publishes a semantic snapshot and a package
directory. A Git commit selects a tree that can contain that directory.
The question is whether an actual interruption at the Toolchain boundary
changes which Git tree or semantic subject a fresh clone can recover.
An exact snapshot ID identifies the catalog subject, including recorded
verification data. A Git commit identifies the physical selection and its
parent. The pair within each backend used copies of the same prepared catalog
and Git history, the same accepted scalar edit from 42 to 43, and the same
expected workspace revision.

Main and [PR #1090](https://github.com/aivibeflow/LLMLang/pull/1090) head
`b617cd30bd2c407cb17679585d8855d7b9f540eb` have identical criterion text,
dispositions, and report blobs for r1–r11. Those revisions also have an empty
diff across the RT-19/20/22/23/24 research directories and maintained
server and library source and server build tree. The
[local coordinator study](../RT-24-SNAPSHOT-MAPPING-RECOVERY.md) measures
the candidate lineage policies over the broader history roster.
[Ordinary composition cuts](../RT-24-ORDINARY-COMPOSITION-CUTS.md) stop
between a Git ref update and an ordinary import. Its historical advance
registration remains unverified as documented in that report.
[Ordinary structural prepare](../RT-24-ORDINARY-STRUCTURAL-PREPARE.md)
models Git preparation with separately observed catalog imports.
[Persistent MCP recovery](../../RT-19/RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md)
identifies the internal checkpoints exercised here. This replay places a
real tracked package selection in Git before interrupting the ordinary
publication and follows the exact package bytes through cold clones.

```mermaid
flowchart TD
    P["Shared predecessor Git tree and edited workspace"] --> J["Kill after pending journal"]
    P --> E["Kill after package publication"]
    J --> A["Restart rolls back staged package"]
    E --> B["Restart retains exact export"]
    A --> T["Retry publishes target"]
    B --> C["Retry returns Conflict"]
    T --> G["External Git commit records recovered package"]
    C --> G
    G --> I["Fresh clone and cold MCP import select target"]
```

Git remained at the shared predecessor through both restarts. The two paths
join only at the later explicit Git operation.

## Observations

| Actual daemon loss | JSON and SQLite result after restart | Git selection immediately after restart | Ordinary retry |
| --- | --- | --- | --- |
| After pending journal | Export absent, workspace open, pending snapshot lookup `MissingReference` | Exact predecessor commit, tree, index and bytes | Published the same authored edit with a different exact snapshot ID |
| After package publication | Recovered pending snapshot and committed workspace, package and all 47 files byte-identical | Exact predecessor commit, tree, index and bytes | `Conflict`, workspace already committed |

Each daemon exited with signal 9 and its pending RPC returned
`RemoteDisconnected`. Each restart cleared the pending record. In the two
early cells the same 47 relative paths appeared in the staged and retried
exports. Only package metadata and the three `verification_runs` representations
changed relative to the interrupted staged export. The selected caller
implementation, its exact callee and required contract, and canonical
scalar body matched the target after cold import. The recorded export
differences are consistent with
[verification runs recording a new check time](../../../../draft/src/server/verification_runs.rs#L628)
and [snapshot identity covering the full program](../../../../draft/src/server/lib.rs#L3091).
The exact restarted import in the late cells retained the interrupted
snapshot ID and all its package bytes.

The audit rehashed eight Git commit objects, walked their raw tree objects,
rehashed the included metadata and SPG blobs, and compared those records
with ordinary MCP reads. Eight fresh Git clones selected and imported
eight tracked generations, each with its fixture and pinned dependency
(16 package imports). The caller resource and exported call-compatibility
record agreed on the exact selected edge. Imports reported `unchecked`;
the producer passed `VERIFIED` before the publication experiment. Four
stale Git compare-and-swap attempts refused and left the child selected.
The independent verifier refused four evidence mutations covering missing
and duplicated arms, a flipped recovery state and an altered Git checkpoint.

The negotiated commit schema exposed only `workspace_id`,
`expected_revision` and `run_process_cases`. Adding
`expected_git_parent` returned `InvalidArguments` in four cells.
The `synchronized_commit` name returned JSON-RPC `Unknown tool` in four
probes and was absent from discovery. The discovery receipt also
contains no worktree or mapping operation. These are unsupported-route
observations. `MissingReference` and `Conflict` came from supported
ordinary operations. The recorded Git refusal came from Git directly.

## What remains open

A maintained RT-22/23 operation is still missing that accepts an
authorized repository and worktree, mapping revision, selected semantic
subject, expected Git parent and workspace revision, and an RT-20 caller
decision as one preparation. The study needs a maintained publication
and recovery receipt that ties those inputs to the exact new Git ref and
SPG view across the interruption matrix. This replay observed zero
interruption cuts on such a route. The remaining lineage alternatives,
divergent conflicts and cross-scope authority stay open. Neither remote
publication nor power-loss durability was measured. The
[Stage 4 plan](../../../../PLAN.md#45-end-to-end-semantic-merge-and-synchronized-commit-lifecycle)
and [ADR-014](../../../../draft/adr/014-git-semantic-merge.md) continue to
defer implementation and benchmarking until synthesis.

## Reproduce

The recorded run used Linux x86-64, Git 2.56.1, CPython 3.12.14,
Rust 1.85.1, .NET SDK 8.0.428, Boogie 3.5.5.0 and Z3 4.13.3.
The server executable SHA-256 is
`70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8`.
Exact input and checkpoint adapter digests are in the raw receipt.
Keep Boogie and Z3 available to the ordinary verification route.
From the repository root, with `out` pointing to a disposable directory:

```sh
study=research/toolchain-and-collaboration/RT-24/GIT-SPG-PUBLICATION-CUTS-01
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --bin llmlang-server --target-dir "$out/target"
PYTHONHASHSEED=37 python3 -B "$study/replay.py" \
  --server "$out/target/debug/llmlang-server" --scratch "$out/replay" \
  --output "$out/raw.json"
python3 -B "$study/audit.py" "$out/raw.json"
python3 -B "$study/audit.py" "$study/raw.json" | cmp "$study/summary.json" -
```

Fresh executions can produce different checked snapshot IDs and Git object
IDs. The independent audit binds each fresh result to its own exact bytes
and enforces the same paired dispositions. The receipt contains local
disposable paths and no authentication tokens. No benchmark or paid
external calls were used. Mermaid rendering was outside this check.
