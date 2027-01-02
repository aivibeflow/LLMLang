# Ordinary workspace permissions across restart

**Study** `toolchain-workspace-recovery/c3` · **Experiment** `WORKSPACE-PERMISSION-CONTEXT-01` · **Toolchain source review** `ee8451e2919dfa917ed6f3fb5e605456544cc9e3` · **Status** Supported local contexts reviewed, planned operational comparison open.

## Question and conclusion

[PLAN §7.6](../../../PLAN.md#76-toolchain-server-and-semantic-development-api-rt-19) asks to run the same authorized edits and failures through the persistent API and an independent MCP client and compare source, SPG, dependencies, permissions, Git and filesystem state after restart, including competing workspaces and external edits. The two ordinary routes now have matched persistent behavior for the supported local owner credential and the read-only SPG observer. The accepted [ADR-015](../../../draft/adr/015-toolchain-server-semantic-api.md#decision) calls for authority and deterministic synchronization at the operational boundary. The current native daemon exposes one configured bearer, the derived local SPG observer and ordinary package import/export. It has no native joint Git publication tool or separately recognized concurrent workspace principals. Those are the exact remaining comparisons. [Preregistration](WORKSPACE-PERMISSION-CONTEXT-01/scope.md) · [Independent audit](WORKSPACE-PERMISSION-CONTEXT-01/audit.json)

## What the preceding registered evidence compares

| Exact c3 surface | Verified evidence | Boundary |
| --- | --- | --- |
| Same authorized ordinary edits, persistent acceptance and failures | r8 compares JSON/SQLite and two clients with eight actual package-publication cuts per replay. Four staged attempts discard and four already-published attempts reconcile exact bytes. r10 compares eight lost-edit replies and both client transitions. The competing edit, stale input and changed same-key payload have distinct outcomes. [r8 report](RT-19-PERSISTENT-MCP-WORKSPACE-RECOVERY.md) · [r10 report](RT-19-APPLY-RECEIPT-RECOVERY.md) | r8's external Git change is in a neighboring repository. r10 compares exact idempotency for one owner context. |
| Source, SPG, dependencies, filesystem and Git after restart | r12 reports four frontend/fixture sequences, 16 exact Git/SPG matches and eight retained workspace comparisons. The new 64-cell r14 run jointly tests real durable catalog retention and actual Git refs following lost replies and external moves. [r12 report](RT-19-TRACKED-IMPORT-RESTART.md) · [r14 report](RT-19-TRACKED-JOINT-SYNC.md) | The r14 Git referee is the external fixture coordinator. The producer's exact Git target was published separately from the retained local draft. The native process interruptions there occur after an acknowledged draft edit while the daemon is idle. |
| Permissions before and after restart | r8 observes 401 and endpoint mode 0600. r12 observes owner-only endpoint modes and tracked file permissions. r14's 384 HTTP 401 outcomes use missing or mismatched local credentials and deliberately replaced process bearers. This follow-up adds actual state-directory refusal, scoped read-only access and exact replay under the newly configured bearer. [r14 raw](TRACKED-JOINT-SYNC-01/replay-37.json.gz) · [local replay](WORKSPACE-PERMISSION-CONTEXT-01/replay-91.json.gz) | Rotation permits one old authorization context to become invalid. It does not exercise two simultaneously valid peer subjects with distinct grants or establish authority for the fixture's local Git operations. |

## Executed permission contexts

Each new cell imports both old packages from the exact r12 fixture, opens two workspaces and stores one authorized edit. The owner uses either the maintained HTTP client or the independent SDK through the maintained stdio bridge. The four paths cross both clients with JSON and SQLite. In the HTTP view returned by the ready daemon, the owner obtains the issued SPG observer cookie from a successful read of the exact workspace. The cookie then retrieves the same SPG view on the observer route. An MCP mutation carrying precisely those edit arguments with only the observer credential is denied. The test sends ordinary HTTP requests to localhost and checks the advertised cookie scope and flags. It does not reproduce browser handling.

~~~mermaid
sequenceDiagram
  participant O as Owner MCP client
  participant S as Ordinary native daemon
  participant V as Scoped SPG observer
  participant P as Persistent owner-private state
  O->>S: Apply old-base edit and retain sibling
  S->>P: Store exact acknowledged response
  O->>S: Read SPG with owner bearer
  S-->>V: Issued read-only cookie
  V->>S: Read same workspace
  S-->>V: Same SPG
  V->>S: Cookie-only ordinary edit request
  S-->>V: HTTP 401
  Note over S,P: Clean stop; startup at mode 0750 is denied
  Note over S,P: Restore mode 0700, external Git checkout, restart
  O->>S: New authorized bearer retries exact edit
  S-->>O: Durable response at revision one
~~~

Each unauthorized startup is attempted on an already persisted mode-0750 fixture directory under its mode-0700 scratch ancestor. The normal daemon exits with `AccessDenied` before writing an endpoint. The catalog file digest and exact Git checkout remain unchanged. After restoring mode 0700 and switching to the fresh external checkout, the new daemon's bearer and freshly issued observer credential work on their respective routes. The prior bearer and prior observer are refused by the successor. The owner exact retry returns the previously stored response at revision 1, with the same stored owner-UID provenance and no catalog rewrite in the logical state. A distinct stale request still returns `StaleRevision`. The untouched sibling retains revision 0 and both workspaces keep the exact dependency pin for their old base. Explicit fresh import adds the independently observed new package and dependency snapshots.

| Actual result per complete replay | Observations |
| --- | ---: |
| Ordinary owner-private directory refusal, unchanged store and no endpoint | 4 |
| Exact SPG observer reads returning 200 | 8 |
| Cookie-only mutation requests rejected with 401 | 8 |
| Retired bearer and old observer credential rejected with 401 | 4 each |
| Authorized owner receipt retries matching stored result | 4 |
| Authorized stale-revision refusals and retained edited/sibling pairs | 4 each |

The first complete replay and the second with added runtime tool inventory reproduce the same scope, owner retry and refusal dispositions. A categorical table conveys the exact counts; no latency sample or throughput result is claimed. [Initial complete replay](WORKSPACE-PERMISSION-CONTEXT-01/replay-37.json.gz) · [Inventory replay](WORKSPACE-PERMISSION-CONTEXT-01/replay-91.json.gz)

## Exact remaining comparison

The native MCP handler authenticates against one daemon bearer before dispatch. The scope-limited observer calls only `inspect_spg`. Receipts store the catalog directory owner's UID as provenance and use the workspace and exact request digest for replay. Neither maintained client supplies a separately authenticated principal in those ordinary requests. Both live tool inventories expose the same ordinary `open_workspace`, `apply_change_set`, `commit_workspace`, `import_package` and other tools. Their source has no native Repository/Worktree publication or per-workspace grant operation. [MCP and observer HTTP boundaries](../../../draft/src/server/http.rs#L303) · [receipt scope and replay](../../../draft/src/server/lib.rs#L500) · [Tool names](../../../draft/src/server/main.rs#L804)

The registered comparison is now directly exercised within the maintained one-owner profile, including the locally available permission difference between owner and read-only transport observer. For the planned operational interpretation against ADR-015, completion still requires two explicit ordinary operations that this profile cannot represent. The first is to compare different valid authenticated subjects against the same unchanged workspace and operation, preserving an actual subject-specific allow or deny decision across restart. The second is an ordinary authorized repository operation that binds the semantic workspace publication and its exact Git generation or worktree update across the same interruption with an independently edited checkout. r14 proves the external coordination outcomes but deliberately stores no native pending record for that combined operation. Keep `c3` open at that boundary. This review leaves the completed bounded `c4` comparison and policy unchanged.

## Reproduce

Use the exact prepared server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, the existing ordinary verifier environment for fixture publications and MCP Python SDK 1.29.0. Run from a checkout with the current maintained fixtures and the archived joint replay. Both observer tokens and real owner credentials are held only in fixture memory. The stored report contains structured outcomes without endpoint URLs, token values or other private identifiers. The Git sources and held workspace edits are synthetic fixture text. Mermaid rendering was outside the executed checks.

```sh
study=research/toolchain-and-collaboration/RT-19/WORKSPACE-PERMISSION-CONTEXT-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$study/run.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/replay.json"
python3 -B "$study/audit.py" --replay "$out/replay.json" > "$out/audit.json"
```

The replay's publication histories may have new exact snapshot and Git identifiers. For each replay the authorization pattern and checked source/dependency/readback correspondence remain independently reconstructible. Omit `--replay` to independently regenerate the committed audit from the published inputs.
