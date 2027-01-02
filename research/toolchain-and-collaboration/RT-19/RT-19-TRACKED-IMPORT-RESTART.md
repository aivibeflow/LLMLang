# Git-tracked package import across a persistent Toolchain restart

- **Registry study ID** `toolchain-workspace-recovery/c3`
- **Experiment** RT-19 / PLAN §7.6 / `TRACKED-IMPORT-RESTART-01`
- **Status** Completed for the preregistered tracked-import scenario
- **Outcome** Supported within scope
- **Decision status** No decision requested
- **Baseline** `4c68f734ce46ed8c4e7f8761e33cede5190d83d8`
- **Evidence type** Executable comparison with independent Git-object and catalog checks
- **Updated** 2026-12-20
- **Normative boundary** Exploratory

## Research question and criteria

When an authorized user checks out a different valid release at a path previously passed to `import_package`, does the persistent Toolchain recover the original semantic state and distinguish it from an explicit fresh import? Can an independent MCP client exercise the same authorized operations and failures as the direct API? This matters when an agent resumes work after a human changes the checked-out source. A stable imported snapshot gives the agent a precise base for optimistic revision checks even if its original path now contains a different valid version.

The [preregistered protocol](TRACKED-IMPORT-RESTART-01/protocol.json) was committed as `16c604c1` before execution and the expected function bodies were committed as `6fcb7be4`. It would be falsified by an unintended rebase, an old workspace accepting a stale operation, a divergent frontend result, daemon mutation of the checkout, or an inability to import and tell apart the two valid versions.

| Criterion and observable test | Result | Evidence and independent check | Remaining scope |
| --- | --- | --- | --- |
| c3 · Run the same authorized edits and failures through the persistent API and an independent MCP client. Compare source, SPG, dependencies, permissions, Git and filesystem state after restart, including competing workspaces and external edits. | Both frontends recovered the initial import and both sibling workspaces after the foreign checkout. Each edited sibling kept revision 1 and each untouched sibling kept revision 0. Each stale request was refused. Each fresh import exposed the new versions at the same filesystem paths. | [Fixture 37](TRACKED-IMPORT-RESTART-01/evidence-37.json), [fixture 91](TRACKED-IMPORT-RESTART-01/evidence-91.json), and [audit](TRACKED-IMPORT-RESTART-01/audit.json). The runner matches Git blob source with the SPG resource and reads SQLite directly. The separate [audit program](TRACKED-IMPORT-RESTART-01/audit.py) recomputes all report counts from the archives. | The comparison covers a clean restart on SQLite with one shared authorized principal. Coordinated recovery during Git/filesystem publication and principal-separated permission policies remain open. |

## Workload and comparison

The publisher uses ordinary `create_package`, `apply_change_set`, `verify_workspace`, and `commit_workspace` to produce two releases each of a consumer and a dependency. Each consumer uses its own helper and pins the corresponding dependency version. This tests the typed package pin and admission of its separately identified dependency snapshot. The consumer does not invoke a function from that dependency. Fixtures 37 and 91 vary the authored constants and produce separate package identities. The publisher stays outside the consumer Git checkout.

The runner commits the full two valid exports into a local disposable Git repository, once per version. Both the package and dependency paths are literally the same on each checkout. A distinct daemon and empty SQLite catalog then import the first checkout and open two workspaces on the consumer snapshot. A valid source edit sets a new candidate version on one workspace. The other workspace stays open and unchanged. After stopping the consumer daemon, the runner checks out the second Git commit and restarts the daemon on the same catalog. It then reads the old import, attempts a stale request with a fresh receipt key, and explicitly imports the now-current checkout. The before/after workspace reads bracket both the stale request and the explicit import.

The direct frontend uses the maintained HTTP client. The second frontend uses the independent Python MCP SDK's `ClientSession` and stdio transport and the maintained LLMLang stdio-to-HTTP adapter. It independently initializes, lists tools, calls tools and reads resources. The native daemon serves HTTP on loopback in both cases, with one disposable authorized credential. The runner compares parsed tool and resource results and never archives the credential.

```mermaid
sequenceDiagram
    participant G as Disposable Git checkout
    participant F as Direct HTTP or MCP stdio bridge
    participant D as Native Toolchain daemon
    participant S as SQLite catalog
    G->>F: Old tracked consumer and dependency paths
    F->>D: Import and open two workspaces
    F->>D: Edit one workspace
    D->>S: Store snapshot identities and workspace revision
    Note over D,S: Clean daemon stop
    G->>G: Check out fresh release at the same paths
    D->>S: Restart and read persisted state
    F->>D: Read old snapshot and submit stale edit
    D-->>F: Retained old snapshot and StaleRevision
    F->>D: Explicitly import both fresh tracked paths
    D->>S: Store fresh snapshots alongside old snapshots
```

The sequence shows why the external checkout does not rebase a workspace. At the pinned source, `load_snapshot` reads and validates package metadata and tables, while `import_snapshot` stores a `Program` under its snapshot ID. The path is an import input. `open_workspace` clones the program associated with the specified ID. An alternative that automatically refreshes live paths would make a checkout visible sooner but would need a separate explicit conflict model for in-flight workspace revisions. This experiment compares two frontends to the implemented snapshot strategy.

## Observations

| Observable | Result |
| --- | ---: |
| Frontend × fixture sequences | 4 of 4 with paired equality |
| Exact Git-to-SPG matches | 16 of 16 across two package names and two releases per sequence |
| Restarted workspace comparisons | 8 of 8, with matching revision, base, source, manifest and call-graph digest |
| Stale requests | 4 of 4 returned `StaleRevision` with current revision 1 |
| Endpoint descriptors | 8 of 8 had POSIX mode `0600` |
| Tracked blob observations | 752 across two checkout states per sequence, 94 files per state |

The runner reads exact Git objects, hashes the working-tree bytes, and compares tracked blob IDs and executable bits. It observes the external Git changes in each clean worktree and verifies the daemon did not mutate its HEAD, index tree, files, or modes on either side. Each consumer kept its original dependency version and exact source after restart, while new imports resolved their own distinct snapshot identities. The runner also checks SQLite read-only, comparing the exact serialized catalog before and immediately after restart, then confirming identical workspace records and growth from two to four snapshots after explicit fresh import.

All 752 tracked file observations had POSIX mode `0600` and Git mode `100644`. The initial harness assumed a Git blob's mode encodes all Unix access bits and stopped before exercising restart. The corrected harness compares Git's executable bit and records the POSIX mode separately. Both fixtures passed after that correction. Git mode and POSIX permission therefore supply different observations here. The archived numbers count repeated file checks, not distinct files or storage devices. A chart would add little to the table of exact agreement counts.

## Prior evidence and limitations

[ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md) separates semantic acceptance, filesystem export, and Git publication. The [prior persistent replay](RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md) applied process cuts to native HTTP clients on JSON and SQLite and preserved an unrelated Git edit. This study checks a checkout containing the actual package passed to the import tool. The [prior stdio schema experiment](RT-19-MCP-STDIO-SCHEMA-INTEROPERABILITY-2026-11-24.md) used an independent client on a prototype. Here the independent SDK runs against the maintained adapter and a native persisted catalog. The [apply receipt study](RT-19-APPLY-RECEIPT-RECOVERY.md) measures lost responses and replay, which are outside this clean-stop sequence. The [tracked package strategy comparison](RT-19-TRACKED-PACKAGE-SYNC-COST.md) examines explicit Git publication strategies and recovery receipts separately.

This test does not exercise per-role or per-path permissions, a crash during Git checkout or publication, other SQLite durability settings, JSON through the independent stdio SDK, or a dependency call across a changed package. Permission observations are passive and made under the same OS user and daemon authorization. A remaining operational test is a documented coordinated Git/Toolchain publication path with a recoverable interruption and verifiably separate authorization scopes, once such a maintained profile is available.

## Reproduction

The cached server was built at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. Its SHA-256 was `407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9`. The tracked `draft/src/server`, `draft/src/library`, and `draft/build/server/Cargo.lock` inputs matched between that build commit and the report baseline. The replay used Python 3.12.14, MCP Python SDK 1.29.0, Git 2.56.1, and the pinned maintained test fixture helpers from the baseline. The source for the wrapper is unchanged. The runner requires an existing verifier environment that can ordinarily verify fixture publications.

```sh
study=research/toolchain-and-collaboration/RT-19/TRACKED-IMPORT-RESTART-01
python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" --fixture 37 --output "$study/evidence-37.json"
python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" --fixture 91 --output "$study/evidence-91.json"
python3 -B "$study/audit.py"
```

Each fixture shares publisher exports across the two fronts to compare exact raw artifact identities. Independent repetitions can generate different verification-run artifact bytes and Git commit IDs. The falsifiers compare values within each paired sequence, and the audit recomputes counts from the archived runs. Mermaid source was reviewed against the runner sequence. Rendered output was not separately inspected.
