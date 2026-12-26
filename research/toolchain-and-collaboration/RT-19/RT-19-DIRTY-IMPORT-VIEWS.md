# RT-19 dirty worktree import after a persistent restart

**Study** `toolchain-workspace-recovery/c3` · **Experiment** `DIRTY-IMPORT-VIEWS-01` · **Status** Complete for this local test. The broader criterion stays open.
**Baseline** `4139b8bb9990b3cca1e070e4db15549f38045236` · **Evidence type** Executable comparison with independent Git and catalog checks · **Decision status** Exploratory · **Updated** 2026-12-20.

## Which source does explicit import see?

When a human has staged a validated package and subsequently changes the working files, Git has three distinct views. HEAD names the committed tree. The index is the tree prepared for a future commit. The working directory contains the actual files addressed by the import pathname. An agent resuming an old draft needs to know whether explicit import selects the checkout, the staged tree or the current commit. It also needs to preserve the immutable base and the acknowledged edit of its existing workspace. The [protocol](DIRTY-IMPORT-VIEWS-01/protocol.json) is published at `af25f0f7`. The [revision audit](../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify advance registration at `a2372b8d92ee45645533dc787eb9939072df1153`.

The [earlier tracked replay](RT-19-TRACKED-IMPORT-RESTART.md) switched the entire clean checkout. The [joint sync benchmark](RT-19-TRACKED-JOINT-SYNC.md) then crossed both stores and clients with actual process cuts and separate Git ref coordination. Neither could tell whether ordinary import would select HEAD, the index or the worktree when all three name valid and different snapshots. The new test isolates that distinction while using the same maintained import and semantic inspection operations. The [historical external-edit study](RT-19-WORKTREE-EXTERNAL-EDITS-2026-11-25.md) further distinguishes Git-normalized source from raw checkout bytes.

## Workload and controls

One ordinary publisher per cohort verifies and commits three complete versions of a small consumer and its pinned dependency, `1.0.0`, `2.0.0` and `3.1.0`. The consumer's dependency version and its internal helper body change in every release. The consumer carries the typed dependency pin and exercises its own helper. Following the inherited workload, it makes no call into that dependency.

Each of two different constant cohorts crosses JSON and SQLite with the maintained direct HTTP client and the independent Python MCP SDK over the maintained stdio bridge. The native daemon runs on loopback with one authorized fixture owner per process. The client imports release 1 from a clean checkout, opens two workspaces on the same consumer snapshot and applies one ordinary edit to just one workspace. The harness waits for acknowledgment and readback before sending `SIGKILL`. It changes the index and then the physical checkout as the local Git operator while the daemon is down. HEAD never moves. The daemon restarts against the same store using a new disposable credential.

~~~mermaid
sequenceDiagram
    participant C as Direct HTTP or independent MCP client
    participant T as Native Toolchain daemon
    participant S as JSON or SQLite catalog
    participant G as Disposable Git checkout
    G->>C: HEAD, index and path at release 1.0.0
    C->>T: Import, open two workspaces, edit one
    T->>S: Acknowledge persisted revision 1
    Note over T: SIGKILL after acknowledged readback
    Note over G: HEAD 1.0.0, index 2.0.0, path 3.1.0
    T->>S: Restart and read exact saved state
    C->>T: Replay edit and try distinct stale edit
    Note over G: Consumer directory temporarily absent
    C->>T: Import absent path
    T-->>C: IoError, retained catalog
    Note over G: Restore exact consumer directory
    C->>T: Import physical dependency and consumer paths
    T->>S: Add release 3.1.0 snapshots
    T-->>C: Old siblings retain revisions 1 and 0
~~~

The independent observation reads Git tree and stage-0 index objects, raw checkout package rows and file hashes, POSIX file modes and the serialized catalog. It pairs each fresh snapshot's SPG source and typed dependency with all three views. The catalog recheck samples saved, reopened, refusal and post-import states. The failing path is created by a simple temporary directory rename outside the checkout, followed by exact restoration. The daemon receives ordinary authorized requests throughout. The observed checkout and index projections stay unchanged during its requests.

## Results and criterion

| Observable | Result |
| --- | ---: |
| Two source cohorts × two stores × two clients | 8 of 8 cells |
| Abrupt process exits after acknowledged apply | 8, all `SIGKILL` |
| Fresh ordinary explicit imports selecting the physical package view | 16 of 16 |
| New imports selecting the staged or committed view instead | 0 of 16 |
| Previously opened workspaces retaining base, source, graph and revision | 16 of 16 |
| Exact acknowledged edit replays at revision 1 | 8 of 8 |
| Distinct stale operations refused | 8 of 8, all `StaleRevision` |
| Absent-path imports refused with the retained catalog unchanged | 8 of 8, all `IoError` |
| HEAD, stage-0 index and present tracked bytes and modes unchanged after requests | 8 of 8 |

The stage-0 index's `2.0.0` records never appear in any of the eight restarted catalogs. The old `1.0.0` pin and call graph remain attached to both existing workspaces even after successful import of `3.1.0`. The distinct same-workspace stale edit triggers revision comparison. The exact persisted request takes its ordinary receipt path. [Fixture 37](DIRTY-IMPORT-VIEWS-01/evidence-37.json) · [Fixture 91](DIRTY-IMPORT-VIEWS-01/evidence-91.json) · [Independent summary](DIRTY-IMPORT-VIEWS-01/summary.json).

These outcomes support treating the pathname and Git history as separate inputs for this profile. A Git-tree import could deliberately choose committed or staged bytes, provided an explicit selection mechanism binds that tree identity to the semantic import. Implicit rebasing of open drafts would require a different conflict and caller-binding policy. The observed checkout route preserves the earlier explicit snapshot policy and makes a separate, visible import of the user-selected filesystem view. For publication intended to name a Git generation, an explicit tree identity still needs its own check. [ADR-014](../../../draft/adr/014-git-semantic-merge.md) · [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md).

The unavailable-path control uses discrete before and after observations. No proof of concurrent atomic file-generation reads, physical durability or in-flight catalog write recovery follows. This local scope adds the distinct dirty-view external edit to c3. Verified binding of semantic publication, Git generation and distinct native workspace principals across the same interruption still requires a maintained coordinated operation and an independent exact replay. The earlier authenticated Git activity uses separate fixture identities only at the Git boundary. [Authentication study](RT-19-AUTHENTICATED-GIT-RECEIPT.md).

## Reproduction and evidence audit

Use Linux x86-64, CPython 3.12.14, Git 2.56.1, MCP Python SDK 1.29.0, and the cached ordinary server built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks the binary digest, tracked server source scope and inherited fixture member identities. The existing ordinary verifier environment uses .NET 8.0.419, Boogie 3.5.5 and Z3 4.13.3 and is required to produce the two authored cohorts. The reported earlier revision of the canonical source bodies (`c2d44d04`) is also unavailable. Credentials, ephemeral workspace IDs and absolute fixture paths are absent from the published data. Fresh authoring can produce different artifact and Git hashes. The archived inputs preserve exact within-cohort hashes and the observed normalized relations.

~~~sh
study=research/toolchain-and-collaboration/RT-19/DIRTY-IMPORT-VIEWS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" \
    --server "$LLMLANG_SERVER_RESEARCH" --fixture "$seed" --output "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/evidence-91.json" | cmp - "$study/summary.json"
python3 -B "$study/audit.py" | cmp - "$study/summary.json"
~~~

The [audit](DIRTY-IMPORT-VIEWS-01/audit.py) reads both replay archives without importing the producer. It rejoins exact source and semantic IDs across the three views, compares store and client results, checks before and after digests, recounts every application observation, and regenerates the summary. The diagram describes the observed order. Hosted Mermaid rendering was outside the replay. Timing was outside the preregistration, so the categorical results use a table.
