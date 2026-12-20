# RT-19 — Recover persistent Toolchain packages and workspaces through MCP

**Study** `toolchain-workspace-recovery`, criterion `c3`. **LLMLang baseline** `ab2087a6f6c99d8c67ec77f472aad56d7433a023`. **Disposition** Native package/workspace evidence. Coordinated Git worktree recovery remains open.

[PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) asks for a persistent API comparison with an independent MCP client, including restart, competing workspaces and external edits. Prior work checks an in-memory adapter and a separate SQLite/Git coordination prototype. This study runs the ordinary Rust daemon with persistent JSON and SQLite stores. Each store serves the same workload through the bundled MCP client and an independent HTTP client that implements MCP initialization, session headers and request/response checks with Python's standard library. [Preregistered scope](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/scope.md) · [In-memory adapter](RT-19-MCP-STDIO-SCHEMA-INTEROPERABILITY-2026-11-24.md) · [Separate SQLite/Git coordinator](RT-19-SQLITE-GIT-PROCESS-RECOVERY-2026-11-24.md)

## Authorized changes and observations

A published scalar package returns 42 through a direct call and pins a separate package dependency. Two independent workspaces open that exact snapshot. They submit edits that return 43 and 44 respectively and request the same new package version, `2.0.0`. All four store/client combinations produce the same source bodies, exact caller and callee implementation pins, and caller-required Contract pins. The runner reads the exported verification obligations directly and checks that the accepted package retains the expected call edge and dependency version. The 42 and 43 packages remain separately readable after recovery. The competing 44 workspace retains its own edited state and its publication is refused.

The same authorization and request controls pass in every cell. Requests without a bearer token receive HTTP 401 before and after restart, and the endpoint descriptor is owner-only mode 0600. A stale expected revision is refused, and exact replay of an acknowledged idempotent edit returns its recorded reply without another revision increment. Authorized clients share the daemon token. These checks do not establish separate per-workspace principals or authorization at a Git ref.

A separate process creates the target package directory with a fixture marker before commit. The daemon refuses its publication attempt and leaves the marker intact. The runner moves that fixture directory aside before the interruption trials. A second external edit changes a tracked ordinary file in a neighboring disposable Git repository. The Git HEAD, index blob and edited worktree bytes remain exact throughout both restarts. The daemon's package workspace never coordinates this Git repository. This isolates an observed filesystem conflict from the unexercised Git worktree integration. [ADR-015 workspace and synchronization boundaries](../../../draft/adr/015-toolchain-server-semantic-api.md)

## Interrupted native publication

The experiment uses the existing daemon phase timings as precise stop markers in the test child. A small test-only observer pauses the process after the selected timing record has been written. The parent independently inspects the ordinary on-disk recovery record, current catalog and package paths, then kills the stopped daemon before it can return a reply. Restart launches the unchanged binary without the observer. Both checkpoints are after real operations in the normal `commit_workspace` implementation. [Commit and journal entry](../../../draft/src/server/lib.rs#L2486) · [Restart recovery](../../../draft/src/server/lib.rs#L2718)

~~~mermaid
flowchart LR
    A["Authorized revision with exact call and contract pins"] --> S["Verify and stage package"]
    S --> J["Write pending catalog record"]
    J --> P["Publish staged package directory"]
    P --> C["Advance persistent catalog"]
    J -. "Exit before package publication" .-> E["Restart discards staging and allows fresh verification"]
    P -. "Exit before catalog save" .-> R["Restart verifies published bytes and reconciles exact pending snapshot"]
    C --> V["Competing workspace is refused at the occupied version"]
~~~

| Actual checkpoint | Before exit in every cell | After restart in every cell |
| --- | --- | --- |
| After pending catalog record, before package publication | Record identifies the proposed snapshot, its 47 files are staged and the new snapshot is absent from the live catalog. | Discards staging and pending record. The old package and both edited workspaces remain exact. |
| After package publication, before state save | The exact candidate's 47 files are visible at the final path, its record is pending and the new snapshot is absent from the live catalog. | Reconciles that exact package and snapshot without changing any package file. Later commit retry is refused as already committed. |

Each replay executes four cells and two process exits per cell. The second replay confirms the same eight categorical outcomes. Within each cell, the two interrupted commit requests use the same authorized workspace revision. Fresh verification after the earlier uncommitted interruption changes the pending snapshot ID in all eight cell-runs. Exactly four files differ between the staged and later published inventories in each cell-run, namely `package.json`, `verification_runs.dump`, `verification_runs.index.json` and `verification_runs.json`. The verification-run identity includes its check time, and the program snapshot includes the verification records. The replay checks semantic identity and valid authorization across a fresh verification, and exact byte identity for the already published attempt. [Verification-run identity](../../../draft/src/server/verification_runs.rs#L678) · [Program snapshot identity](../../../draft/src/server/lib.rs#L3091)

## Remaining boundary and reproduction

This completes a native comparison of the package/revision recovery surface across both supported persistent backends and both client routes. Criterion `c3` remains partial for authorized workspace updates that coordinate an actual Git ref, SPG and external edit under one operation. The concrete follow-up is to replay this two-workspace version competition through an implemented Repository/Worktree route and require matching Git generation, authorization and receipt across both interruptions. This test also leaves physical durability, principal-separated permissions, multi-repository publication and backend performance open. Criterion `c4` owns the benchmark and configuration recommendation.

The ready binary was built on Rust 1.85.1 at `fdf47ad8a698af20c11f6d75985d2b29e3d74c6a`. The runner matches the exact server, library and Cargo lock objects to the report baseline and checks the binary digest. Run on Linux x86-64 with CPython 3.12.14, Git 2.56.1, GCC 14.2.0, .NET 8.0.419, Boogie 3.5.5 and Z3 4.13.3-1. The compiler must support the small Linux timing observer. Use the installed verifier paths and their normal runtime environment. The raw ledgers retain exact time-dependent identities and package-file digests. The independent comparison records stable semantics and recovery outcomes without requiring identical verification timestamps. The diagram was checked against the executed phase markers. GitHub rendering was unverified. [Build provenance](../../language-design/RT-01/RT-01-CLEAN-WORKFLOW-AND-ROLLBACK.md) · [Runner](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py) · [Observer](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/checkpoint.c) · [Raw seed 37](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/raw-37.json) · [Raw seed 91](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/raw-91.json) · [Stable evidence](PERSISTENT-MCP-WORKSPACE-RECOVERY-01/evidence.json)

~~~sh
study=research/toolchain-and-collaboration/RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01
PYTHONHASHSEED=37 python3 -B "$study/run.py" "$LLMLANG_SERVER" > /tmp/rt19-recovery-37.json
PYTHONHASHSEED=91 python3 -B "$study/run.py" "$LLMLANG_SERVER" > /tmp/rt19-recovery-91.json
python3 -B "$study/compare.py" /tmp/rt19-recovery-37.json /tmp/rt19-recovery-91.json > /tmp/rt19-recovery-evidence.json
cmp "$study/evidence.json" /tmp/rt19-recovery-evidence.json
~~~
