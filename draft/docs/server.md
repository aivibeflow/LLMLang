# LLMLang Server over MCP

The Linux MVP edits, verifies, publishes, imports, and builds LLMLang packages over MCP Streamable HTTP. It supports language versions `0.1.0.0.0`, `0.2.1.0.0` with native `F64`, `0.3.2.0.0` with native `F32` and `F64`, `0.4.3.0.0` with software `F16` and FP8, `0.4.4.0.0` with the FP8 type names `F8E4M3FN` and `F8E5M2`, `0.5.5.0.0` with x87 `F80`, `1.5.6.0.0` with canonical unsigned names `U8`, `U16`, `U32`, and `U64`, `1.5.7.0.0` with fixed-width SIMD, and `2.5.8.1.1` with callable effects (`async` and `effects(suspends)`). The server validates structured changes against the semantic graph, verifies a specific workspace revision, and registers immutable snapshots on native package import. The build target is `linux-x86_64`. [Server README](../build/server/README.md) · [MVP requirements](../adr/015-toolchain-server-semantic-api.md#workspace-and-package-authoring)

## Build and connect

Use Linux x86-64, Rust 1.85.1 or newer with Cargo, a C compiler and a native linker, Boogie with its .NET runtime, and Z3. Python 3.10 or newer is used by the bundled MCP client, the MCP supervisor, and the repository test clients. The server CI workflow uses Python 3.12, Boogie 3.5.5 on .NET 8, and Z3 4.13.3. The Boogie and Z3 executables are required for scalar verification. The native package backend compiles with `rustc`. [Server CI](../../.github/workflows/llmlang-server.yml)

To use the repository fixtures, set the [reference provider and review environment](../build/server/README.md#primitive-provider-policy)
before starting the server. Without an operator grant the server rejects all raw primitive calls.

Build and start a daemon from the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
export LLMLANG_MCP_TOKEN="$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')"
draft/build/server/target/debug/llmlang-server --daemon
```

Configure your MCP client to use Streamable HTTP at
`http://127.0.0.1:8765/mcp` with the header `Authorization: Bearer <token>`.
Supply the generated token to the client. The daemon listens on loopback by
default. Set `--listen IP:PORT` to override the address. For remote clients,
use an HTTPS reverse proxy that forwards the authorization and MCP headers,
and keep the backend listener on loopback.

Clients with the token share the authority of the server OS user. Package
and artifact paths are local to the daemon.

Pass `--config PATH` to set a [default verification policy](#contract-verification-policies)
for package imports, workspace previews and commits.

### Discover the daemon endpoint

When the daemon starts, it publishes its connection details in its state
working directory: with an explicit `--state-dir PATH`, the endpoint file is
`<state-dir>/endpoint`. Without an explicit `--state-dir` the daemon still
runs in a private temporary directory and publishes the same file there;
this is harmless because the directory disappears with the process, so hand
`--url` and the token to clients directly in that case. The file has
owner-only mode `0600` and is removed on graceful shutdown. It holds one
JSON object with the `url` of the MCP endpoint, the daemon's `pid`,
`boot_id`, and `process_start_ticks`, the `store` the daemon serves (`memory`, `json`, or `sqlite`), and the raw
bearer `token`. Launchers and clients read this file to discover a running
daemon instead of hard-coding a URL and token, and the owner-only
permissions keep the token private to the server OS user.

The server verifies scalar contracts with the Boogie and Z3 executables and
checks floating-point and state obligations through a supervised Z3 SMT-LIB
session. Set `RUSTC` or provide `rustc` on `PATH` for builds. Set `BOOGIE`
and `Z3` in the daemon's environment if the executables are outside `PATH`.
[Server CLI](../src/server/main.rs)

To start the daemon at boot, use the systemd template and adapt its paths
and service account to the host. [Run the daemon with systemd](../build/server/README.md#run-the-daemon-with-systemd)

### Choose the state store

When starting the server, use `--state-store` or set the
`LLMLANG_STATE_STORE` environment variable. The command-line flag takes
precedence.

| Store | State lifecycle |
| --- | --- |
| `memory` (default) | Workspaces, published packages, verification reports, and change-set receipts live for the lifetime of the server process. With no `--state-dir`, the server uses a temporary directory for package output and build artifacts and removes it on normal exit. Pass `--state-dir PATH` to keep those files at a stable path. |
| `file` (alias `json`) | Uses Protobuf `state.pb` and `pending.pb` for unified state and publication recovery. Historical-only stores retain `state.json` and `pending.json`. |
| `sqlite` | Uses `state.sqlite3` with Protobuf blobs for unified state and pending publications. Keep the file and SQLite stores in separate directories. |

Both persistent stores require `--state-dir PATH` and restore server state
after a restart. The server requires the matching storage mode for an
existing catalog. For example, start a daemon with SQLite using
`llmlang-server --daemon --state-store sqlite --state-dir /path/to/private/llmlang-state`.
The server creates the directory if needed. An existing directory must be
private to its owner, typically mode `0700`. One process holds an exclusive
lock on each state directory. The working directory also holds published
packages, build artifacts, and the proof cache in every mode.
The Rust API defaults to memory in `Server::open`. Use
`Server::open_with_store` to select a persistent store.

### Storage contract and integration test plan

Run the [storage tests](../src/server/state_storage.rs) from the repository root.

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib state_storage::tests::
```

The [shared contract](../src/server/state_storage_contract.rs) checks live state
and replacement and removal of the pending record. Memory keeps live state in
the server. A fresh instance starts empty. File and SQLite must preserve
exact state and journal values across reopen, including sequence, report keys
and array order. Each write replaces one record. The interface offers no
catalog deletion, iteration order or atomic two-record commit. Tests cover
failed replacement, malformed records, File reader continuity and stale
journal cleanup, and SQLite statement rollback. Keep the
[process-exit tests](../src/server/transaction_tests.rs) for journal ordering
through staging, switch, state persistence and retirement on both stores.
Keep the [server recovery tests](../src/server/lib.rs)
`unified_recovery_handles_both_sides_of_the_directory_exchange` and
`unified_exchange_recovery_distinguishes_exact_pins_at_one_version` for
active programs, import pins, disk contents, index and journal cleanup.

Run language semantics, proof and ordinary package integration tests only
in Memory. Test File and SQLite correctness separately under the storage
contract. Exporting a package and rechecking its proofs in another Memory
session exercises package exchange and requires no persistent catalog.

The [authoring job](../../.github/workflows/llmlang-server.yml) invokes each
script once. Scripts with separate persistence checks run those checks on
both File and SQLite by default. Passing `--state-store file` or
`--state-store sqlite` restricts only the persistence cases. Use private
scratch directories, specify output directories explicitly and compare
content across independent Memory sessions.
Workspace IDs are process-specific.

For [nested cleanup](../build/server/tests/unified_nested_cleanup.py),
run both the original artifact and the instrumented drop trace at O0
and O3. Check each initialization failure prefix in a fresh Memory
catalog. The [async loop checks](../build/server/tests/unified_affine_loop_e2e.py)
compare the imported rows, scheduling decisions, reused proof procedures
and exact build inputs with the original Memory publication after each
durable restart.

For [retained completions](../build/server/tests/unified_retained_completion_e2e.py),
restore the same Git snapshot in a fresh Memory process and in each
durable store. Compare the runtime and application versions, imports
and concurrency checks. After altering selected proof receipts on disk,
reopen each store and check the exact reuse count and restored bytes.
The [frame tree](../build/server/tests/unified_frame_tree_e2e.py) exercises
both a single transferred owner and a borrow followed by a transfer.
Use `--mixed` for the latter.

* [Function cases](../build/server/tests/function_cases.py) checks proof
  construction, proof reuse and publication in Memory. A fresh Memory
  session imports the digit example and checks certificate replay.
* [Composite function cases](../build/server/tests/composite_function_cases.py)
  checks nested sum values, propagation, local array updates and certificate
  reuse in Memory. It imports the published `stdlib.ok` body and checks a
  concrete specialization in a separate test package.
* [Record function cases](../build/server/tests/record_function_cases.py)
* [Records and sums in function cases](../build/server/tests/mixed_function_cases.py)
  exercises record construction, field access, deep transfers, invariants,
  certificate replay and public cases on the published implementations of
  `linux_net.sockaddr_in_loopback` and `stdlib.decimal_digits` in Memory.
* [Package contracts](../build/server/tests/package_contracts.py) imports
  every maintained library and example in dependency order in one Memory
  session. It opens each package and calls `verify_workspace` on its published
  revision. Packages with scalar obligations use `force_verify.scalar_contracts`.
  Other proof routes follow their usual reuse policy. The floating-point
  verifier starts cold for libm and retries timed-out queries while proofs advance.
  Process cases stay pending for the separate execution tests.
* [Cycle](../build/server/tests/unified_cycle_e2e.py) authors the provider and
  consumer and builds in Memory. A fresh Memory session imports both packages,
  checks publication links and exact dependency resolution, rebuilds with the
  recorded inputs and checks execution. Each durable store also runs the full
  `author()`. After shutdown, `check_storage` reads the state payload and
  checks the protobuf markers, package manifests, indexes and absence of JSON
  files. Keep this direct commit-to-storage path until the shared contract
  provides equivalent coverage.
* [Duplicates](../build/server/tests/unified_duplicates_e2e.py) checks suggested
  and direct call scopes and stricter contracts in Memory. On each durable
  store, `check_restart` stages alternate spellings, checks identity and replay,
  then commits. After restart it checks the reconstructed candidate index,
  package and interface context, rollback, variants and replay.
* [MCP schema](../build/server/tests/unified_mcp_schema_e2e.py) uses two Memory
  sessions for authoring, requirement rejection, import and publication,
  contract rebinding and native receipts. Each durable store runs
  `check_state_limits` across sessions, including rollback, and `check_recovery`
  for reopened workspaces, package records, search cursors, stale revisions,
  verification and build.
* [Parameter discovery](../build/server/tests/unified_parameter_discovery.py)
  checks record selection and constant roots in Memory. It validates
  `Option` and `Result` queries against the MCP schemas in that session.
  File and SQLite import the published packages, repeat the queries and
  reject stale cursors after a dependency update.
* [Layout and storage](../build/server/tests/unified_layout_storage_e2e.py)
  reopens a bound structure after restart before adding its first C export.
  It exchanges the export and static data packages between File and SQLite
  in both directions, checks rollback on invalid imports and runs the C
  consumer at O0 and O3.
* [Transitive imports](../build/server/tests/unified_transitive_e2e.py) checks
  repinning, stale commits and build inputs in Memory. Separate Memory sessions
  omit the leaf, middle or caller to check missing dependencies and failed
  replay. Each durable store restores the chain, replays the build and rejects
  conflicting diamond pins during verification, commit and import. After
  restart the catalog must retain the original middle version and import pins,
  and inspection of that package must report the missing leaf.

Keep both durable runs and explicit cross-store exchange tests. A focused run
on one store leaves the other store's persistence checks outstanding. Fresh
Memory sessions exercise package exchange but cannot establish restart recovery.

### Check the connection from a terminal

Start the daemon separately, then run the bundled client in a terminal
with the same `LLMLANG_MCP_TOKEN`.

```sh
url=http://127.0.0.1:8765/mcp
python3 draft/build/server/mcp_client.py initialize --url "$url"
python3 draft/build/server/mcp_client.py tools/list --url "$url" |
  jq '.tools[] | select(.name == "inspect_workspace")'
```

The client posts `initialize` as JSON-RPC, sends `notifications/initialized`,
and includes the returned `Mcp-Session-Id` and negotiated
`MCP-Protocol-Version` in subsequent requests. The server supports MCP
`2025-11-25` and `2025-06-18`. Requests receive JSON replies and notifications
receive HTTP 202. The daemon has no server-initiated stream and returns HTTP
405 for GET. A client can end a session with DELETE. An idle session expires
after one hour, and a client that receives HTTP 404 for its session should
initialize a fresh one. Workspaces remain available by ID independently of
the transport session.

### Stdio bridge

The server is a daemon-only MCP endpoint over Streamable HTTP. A client
that only speaks stdio connects through the bundled bridge, which forwards
each MCP message to the daemon over HTTP and closes the session when
stdin reaches EOF.

```json
[
  "/path/to/LLMLang/draft/build/server/mcp_client.py",
  "--stdio",
  "--url",
  "http://127.0.0.1:8765/mcp"
]
```

For `--url`, provide `LLMLANG_MCP_TOKEN` in the bridge environment.
A launcher that knows only a state directory passes `--state-dir PATH --server BIN`
instead of `--url`: the bridge then ensures the daemon for that directory,
reusing the live endpoint discovered through the endpoint file or starting
a detached daemon from BIN before forwarding stdio traffic. The bridge
reads the endpoint again before sending each request, so it can initialize a
new session after a daemon restart changes the URL or token. Several
bridges and [supervisors](#upgrade-through-mcp) can serve the same daemon
at once; each stdio peer gets its own MCP session on the shared HTTP
daemon.
[Client CLI and API](../build/server/README.md#python-mcp-client)

### Read the documentation

Read the entire [documentation index](index.md) first. The `initialize`
response includes the full index in `result.instructions`; no separate read
is needed if your client shows it in full. If the client hides or truncates
the instructions, request `llmlang://doc/index.md` with `resources/read`:

```json
{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"llmlang://doc/index.md"}}
```

Read the Markdown directly from `result.contents[0].text`. To open the page
for your task, pass its URI to the same method, or use the index's relative
links in a checkout. Documentation resources use `text/markdown`; workspace
and package resources use `application/json`.

## Upgrade through MCP

The Python upgrade supervisor is a stdio MCP endpoint backed by the shared
daemon for its `--state-dir`. It switches between releases that use JSON format 12,
keeps its MCP connection open during the upgrade, and coordinates with
every other client of the same daemon. The supervisor manages the daemon
through the bundled client's daemon manager: it reuses the live endpoint
discovered through the endpoint file or starts a detached daemon, and it
uses the file store. A switch to another format fails with `UnsupportedUpgrade`.
The supervisor also refuses a switch when `state.pb` or `pending.pb` exists.
Selecting the running release remains
a no-op. Several supervisors and HTTP bridges can serve
one daemon at the same time.

The supervisor serves daemon-capable initial releases only: a release
whose daemon publishes the endpoint file and shares it through the bundled
daemon manager. Use a current catalog. The server has no converter for older formats.
The supervisor refuses to adopt a live daemon whose
endpoint file lacks the JSON store or process identity, or whose running
executable differs from the configured release. The supervisor uses Linux
process file descriptors (Linux 5.3 or later) to stop the recorded instance.
Stop a running daemon from an older endpoint format manually before adopting
its catalog. Let the supervisor start the daemon,
or set `LLMLANG_STATE_STORE=json` when starting the configured binary through
the bundled client.

```sh
python3 /path/to/LLMLang/draft/build/server/mcp_supervisor.py \
  --state-dir /path/to/private/llmlang-state \
  --releases /path/to/releases.json
```

The release catalog must be owned by the launching OS user and writable only
by that user. Each entry points to a trusted executable already available
locally. Keep the previous executable available for recovery. A release
entry must not carry a `backend` field; the supervisor rejects such a
catalog with `InvalidRelease`. `initial_version` identifies the binary
that can open the state directory on its first managed launch.

```json
{
  "initial_version": "v12a",
  "releases": {
    "v12a": {"binary": "/opt/llmlang/v12a/llmlang-server", "state_format": 12},
    "v12": {"binary": "/opt/llmlang/v12/llmlang-server", "state_format": 12}
  }
}
```

Call `upgrade_server` with `version` and an `idempotency_key`.
Poll the same tool with the returned `operation_id`. A retry with the same
key and version returns the same operation, including after reconnecting.

```json
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"upgrade_server","arguments":{"version":"v12","idempotency_key":"switch-to-v12"}}}
```

The result has status `running`, `succeeded`, or `failed`, and includes the
active `version`. After success, use `snapshot_ids` to update exact snapshot
references and use `tools/list` to refresh the active schemas. The result
includes `backup_path`. The supervisor copies the catalog verbatim. Snapshot IDs,
workspaces and exact dependency pins are preserved.

During the dance the supervisor serializes against every other manager
through an exclusive flock on `.<state-dir-name>.upgrade/upgrade.lock`
next to the state directory, marks
the operation pending in the adjacent upgrade journal, stops the shared
daemon, copies the catalog, checks the new server through MCP,
and activates it at the same `--state-dir` path. If any step fails, it
stops any daemon the dance started, restores the previous directory and
release, and restarts their daemon. A supervisor restart recovers an
interrupted switch from the journal the same way. The retained backup
contains the previous state and its verification history. Edited workspaces survive the switch along with committed snapshots.

While an upgrade is pending or running, another supervisor's
`upgrade_server` call and its
forwarded tool traffic report `UpgradeInProgress`, and a direct HTTP
bridge sees the stopped daemon as connection errors surfaced as JSON-RPC
`-32000`. A manager that arrives during a dance is refused with
`UpgradeInProgress` before it starts or adopts a daemon, because the dance
holds the upgrade flock. After the new daemon activates, a bridge launched
with `--state-dir` discovers its URL and token and initializes a session on
the replacement. A bridge launched with `--url` can re-initialize after HTTP
404 only when the replacement keeps the same URL and token.
Other supervisors refresh their connection and tool schemas when the
endpoint changes. If a forwarded tool request loses its connection and the
supervisor cannot determine whether it completed, the tool returns
`RequestOutcomeUnknown` without replaying the request.

### Package migration support

[ADR-079](../adr/079-release-only-package-migration.md) limits migration
support to released versions. This development build has no offline state
or package converter. Keep the original data intact. Re-author outdated
inputs in the current format, publish providers before their consumers,
and check the new identities, indexes, proofs and builds. Use the
original revision to inspect historical data.

## Discovery and verification rollout

The [profile discovery decision](../adr/076-target-profile-capability-bitset.md#read-only-source-profile-discovery)
and [forced verification decision](../adr/029-caller-scoped-verification-obligations.md#scoped-mandatory-fresh-verification)
describe the target interface. Check `tools/list` for support before use.
Profile discovery is always read-only.

An ordinary `verify_workspace` preview may reuse earlier results. To require
fresh checks for specific obligations, pass a `force_verify` object whose `obligation_hashes` array
contains one or more distinct obligation hashes from the current revision.
Do not fall back to an ordinary preview if the server rejects the selection.
By default the server updates the matching publication or retains evidence
on the edited workspace. For a report without evidence updates, pass
`skip_update: true` alongside `force_verify`.

### Contract verification policies

To configure all three operations, start the daemon with an explicit
[JSON file](../build/server/mcp-server.example.json). For example, to check
certificates and search for any missing proofs, use this file.

```json
{"verification_policy":"verify"}
```

```sh
draft/build/server/target/debug/llmlang-server --daemon --config draft/build/server/mcp-server.example.json
```

The daemon reads the file once at startup. An unreadable file, invalid JSON,
a missing or unknown policy, or extra or duplicate fields stop startup
before the server opens its state store. Omit `--config` to run without a
server default. The daemon never searches package directories for settings.

| Operation | Selection order, highest priority first |
| --- | --- |
| `import_package` | Request policy, then daemon default |
| `verify_workspace` and `commit_workspace` | Named import override for that provider, then workspace policy, then daemon default |

The default is a fallback that clients can override. Restart the daemon
to change it. Restored workspaces use the new default unless they have an
explicit selection. Workspace views show only explicit settings. Successful
imports, previews and commits report the effective `verification_policy`
when one applies. Named provider overrides remain separate.

Set `verification_policy` on `create_package` or `open_workspace` to choose
how the server accepts contract obligations during both preview and commit.
Use `import_verification_policies` to override the policy by imported package
name, including transitive providers. The following workspace rechecks its
own contracts and trusts only the selected `filters` package.

```json
{"package_name":"consumer","verification_policy":"paranoid","import_verification_policies":{"filters":"trust"}}
```

Each override applies to the named package's obligations. The caller still
has to meet its own requirements. The server rejects unselected names at
verification time, so an empty workspace can declare overrides before
adding the imports. `inspect_workspace` returns the settings. They survive
a restart with File or SQLite and stay outside the SPG and VersionHash.
Open another workspace to change the selection.

| Policy | How the server accepts an obligation |
| --- | --- |
| `trust` | Accept the latest unambiguous `VERIFIED` run for the exact current obligation and context. Otherwise search for a proof. |
| `certificate_trust` | Check the certificate when the proof route produces one. If it is missing, oversized or fails verification, search again. Only a route without a certificate generator can use a matching verified verdict alone. |
| `verify` | Check certificates and search for proofs wherever valid evidence is absent. |
| `paranoid` | Recheck every obligation without using previous runs, certificates or cached verdicts. |

For example, scalar Boogie procedures have no package certificate generator.
Scalar `function_case` proofs support independently checked ground traces.
The verifier reports original run IDs under `trusted_runs` for scalar
procedures and `verification_run_reuse.trusted` for individual checks.
Certificate replay appears separately in `certificate_evidence`.
`force_verify` takes priority for the selected obligations. All modes
retain dependency resolution, validation, platform assumptions and process
case requirements. Choose `trust` only for sources whose verdicts you accept
without independent verification.

To check one package before activation, pass its path and policy to
`import_package`. The setting applies to this request only.

```json
{"path":"/absolute/path/to/filters","verification_policy":"verify"}
```

A successful checked import returns `verification_status` equal to
`accepted` and a `contract_verification` report. A failed contract check
leaves the catalog unchanged. Import never executes process cases.
When no policy applies, verification uses the ordinary proof reuse rules
and import returns `verification_status: "unchecked"`.
See [ADR-069](../adr/029-caller-scoped-verification-obligations.md#run-history-and-reuse) and the
[HTTP policy tests](../build/server/tests/verification_policy.py).

## Tools and resources

For a raw client, invoke tools with `tools/call`. This request creates an empty package and opens a workspace at revision 0.

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_package","arguments":{"name":"answer","language_version":"0.1.0.0.0"}}}
```

Before calling a tool, obtain `tools/list` and select its entry by exact
name. Check its `inputSchema` and keep its `outputSchema` for validation.
Filter in the client rather than printing the whole catalog. Check the
top-level JSON-RPC `error` and `result.isError` before reading the payload.

- On success, validate `result.structuredContent` against `outputSchema`.
  The first text block contains the same value as JSON.
- On a domain error, read `result._meta["llmlang/toolError"]` or decode
  `result.content[0].text` as JSON. Both contain the same `code`, `message`
  and any available `verification` evidence. The daemon describes this
  object at `#/$defs/ToolError` in the tool's output schema. Resolve local
  references against the full schema.
- On a protocol or resource error, read the top-level JSON-RPC `error`.

When `initialize` advertises `capabilities.prompts`, list the workflows
with `prompts/list`. Request `publish_package`, `upgrade_dependency` or
`reuse_function` for revision, provider replacement or duplicate-handling
instructions. These prompts take no arguments and leave the workspace
unchanged.

```json
{"jsonrpc":"2.0","id":5,"method":"prompts/get","params":{"name":"upgrade_dependency"}}
```

| Tool | Arguments | Use |
| --- | --- | --- |
| `boolean_session` | `action` and the fields for that action | Inspect bounded Boolean commands. Use `capabilities` to discover the supported profile and limits. This tool leaves workspaces unchanged. |
| `create_package` | `name`, `language_version`, optional `verification_policy` and `import_verification_policies` | Create a package and open an empty workspace. The [conformance build](#author-a-unified-profile-package) additionally accepts `unified` on edition `2.5.8.1.1`. |
| `import_package` | `path`, optional `expected_current` and `verification_policy` | Load and validate a package. Supply the current version hash and complete import map when replacing a unified publication. |
| `open_workspace` | `package_name` or historical `snapshot_id`, optional `verification_policy` and `import_verification_policies` | Open an isolated working revision from the selected package. |
| `inspect_workspace` | `workspace_id` | Read the revision, binding version, manifest, exports, and entry point. |
| `inspect_spg` | Optional `package_name`, historical `snapshot_id` or `workspace_id`, plus `mode`, `table`, `key` and `include_record_graph` | List publications or inspect SPG tables and calls in one scope. |
| `discover_target_profile` | `package_name`, `version_hash`, `imports` and either `target_profile` or both `arch` and `os` | Inspect [source profile metadata](#targets-and-feature-limits) for the current unified publication. |
| `find_functions_by_parameter_types` | `scope`, `parameters`, optional `target`, `runtime_profile`, `only_features`, `limit` and `cursor` | Match the whole parameter type multiset. Optionally [filter eligible functions](#targets-and-feature-limits). |
| `apply_change_set` | `workspace_id`, `expected_revision`, `idempotency_key`, `operations` | Resolve the batch and derive call compatibility obligations. Validate the complete candidate SPG before advancing the workspace revision. Returns the new revision, local-to-canonical identity mappings, affected function identities, and non-blocking `diagnostics` — currently `DuplicateFunctionBody` recommendations for staged duplicate bodies, with candidate hashes and a compatibility status (`proven`, `incompatible`, or `not_checked`) established from immutable identities only; they never reject the change set and require no waiver. On a unified candidate the same operations author unified IMPORTS rows (`put_import`, `remove_import`) and generate canonical named text and a separate semantic AST projection from braced `put_function` bodies. |
| `verify_workspace` | `workspace_id`, `expected_revision`, optional `run_process_cases`, `native_candidate`, `event_inventory`, `force_verify`, `skip_update` | Verify the exact open revision. The outer `report` has `ok` and a nested verifier `report` with proof, native assumption and process evidence. When the report produces package rows, `run_ids` lists their keys. Unified verification checks publication membership and dependency compatibility. Its response includes `publication_projection`, `dependency_upgrade` and `changed_package_pins`. |
| `commit_workspace` | `workspace_id`, `expected_revision`, optional `run_process_cases`, `native_candidate` and `event_inventory` | Recheck the exact revision. Publish the source-backed package with its verification records when it meets the evidence policy. A unified publication is content-addressed: no manual binding-version label is required, the response includes `package_name`, `version_hash` and `imports`, republishing identical content reuses the published package, and the response reports `changed_package_pins` for a unified candidate. |
| `emit_verified_scalar_unit` | `package_name`, `expected_version_hash`, `target`, `stage`, optional `expected_unit_digest` | In the Linux x86-64 `verified-scalar-host` build, recheck a published portable scalar unit and emit Rust through `stage1` or `stage2`. Set `target` to `linux-x86_64`. |
| `build_package` | `package_name` or historical `snapshot_id`, `target`, optional `artifact_kind`, `runtime_profile`, `optimize` and `expected_build_inputs` for full unified replay, or individual `expected_version_hash`, `expected_imports`, `expected_dependencies` and `expected_native_resolutions` checks | Build a committed or imported package for the [selected target](#targets-and-feature-limits). Returns an `artifact` path, `verification_status`, and an `exports` map of public names to Rust symbols. Executables also return `debug_artifact`, an adjacent file with the extracted debug information. |
| `upgrade_server` | `version` and `idempotency_key`, or `operation_id` | Start or poll an approved upgrade through the MCP supervisor. |

To start a Boolean session, set `action` to `start`, supply the advertised
`profile` and `evidence`, choose `rows` within the advertised limit and
provide either `commands` or `wire`. End the sequence with a check.
Use the returned `cursor` with `resume` or `cancel` for a pending session.

For a revision that supports the first-event inventory, pass
`"event_inventory": "inspect"` to `verify_workspace`. To require that
inventory on another verification or a commit, pass its `digest` in
`event_inventory` for the same revision. The server recomputes the
inventory and rejects a stale digest. Run process cases separately.

Call `resources/read` with a URI. Parse the JSON in `result.contents[0].text`.

| URI | Contents |
| --- | --- |
| `llmlang://workspace/{workspace_id}` | Current workspace selection and revision. |
| `llmlang://workspace/{workspace_id}/object/{table}/{id}` | Current row, `content_hash`, and incoming and outgoing graph links. |
| `llmlang://package/{package_name}/object/{table}/{id}` | A row of the current unified publication with its typed links. |
| `llmlang://snapshot/{snapshot_id}/object/{table}/{id}` | A historical profile's object view. |
| `llmlang://workspace/{workspace_id}/verification/{revision}` | The latest report saved by verification or a commit attempt for that revision. |

For a function use the `functions` table and its implementation identity as `id`. Follow the returned links to inspect signature, call, and contract references. In `put_function`, send `signature` as a string such as `() -> I64`. Optional `arch` and `os` default to the empty string in `put_function`. A binding must repeat every nonempty target field of the function and may further restrict an empty field. The build selects a binding and implementation that both match its target. The server uses the owning manifest's language definition to interpret the canonical text stored in `function_signatures`. A call compatibility obligation records the caller, callee, and caller-required contract. Its presence records an obligation to check. Use percent encoding for URI path segments where needed.

Call `inspect_spg` with `{}` to list the catalog. Unified entries carry
`name`, `version`, `version_hash` and `imports`. A missing label appears
as `version: null`. Supply the `name` as `package_name` to inspect the
current publication. For historical profiles, use `snapshot_id`. A
`workspace_id` selects an open draft. The default `raw` mode
returns the same readable rows as an optional table export. Historical
rows use ProtoJSON. For a named function, `canonicalBody` and
`canonicalTextVersion` identify the stored source and `semanticBody` shows
the reconstructed AST. The row includes the exact references and any
`scalarSignature`, `recordFieldType` or `recordConstructorTypeHash` used
to reconstruct it. The `selectedManifest` field shows the decoded selection.

In `inline` mode, function rows include their signature as text
and typed data, their provided contract with rules, and their
verification obligations with recorded runs. For unified foreign declarations,
`foreign_source` contains the named `signature`, printed `canonical_body`,
`provided_contract` hash, `arch` and `os`. Add `"op": "put_function"` and a
local `id` to replay these fields with the same imports and contracts.
The inline `canonical_body` outside this object remains the semantic envelope.

Pass `table` to narrow the
returned tables, and add `key` to select one row. The call graph follows
stored `call_compatibility` obligations from each function in the selected
package or workspace through reachable callees in pinned dependencies.
Each edge represents a distinct caller, callee and required contract.
A qualified package call can resolve at build time without a stored
obligation and therefore be absent from this graph. To inspect the
selected providers, see `dependency_upgrade.checks` in `verify_workspace`
and `build_inputs.bindings` in `build_package`.
Each node carries its package's load level. Packages with no dependencies
are at level 0. A dependent package is one level above its deepest
dependency. The webview places higher package levels above lower ones.

Every inspection of a specific unified publication checks its live files
and resolved providers against the loaded catalog, even for a single row.
The response's `manifest` is an in-memory view. Its `dependencies` map is
empty. Use `imports` for the selected dependencies. The on-disk `manifest.pb`
stores just the edition and registry digest. In a raw `versions` row,
`selectedManifest.profile` carries that edition.

Under the amended ADR-074 rule a local
rename changes ImplHash while preserving BodyHash. Reject a different
canonical record under an existing implementation key. Workspace diagnostics remain available for incomplete
drafts. Inspection grants no permission to publish, verify or build.

For a complete raw package or workspace, set `include_record_graph` to
`true` to request typed links in `record_graph.edges`. A unified
`versions` row has one outgoing `SelectedMember` link for each row named
by its selected manifest. The same link appears under `incoming` on the
member's object resource. A stamped binding also keeps its own `Version`
link back to the version. Track visited objects when following both
directions.

Membership uses the owner's selection across targets. Follow the import
slot to inspect its pin. Provider-only rows, unselected implementations
and verification history do not enter this selection. Follow the regular
semantic links to inspect transitive references such as the layout of a
selected structure type. The graph derives these links after admission,
so navigation leaves the selection and its VersionHash unchanged.

```json
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"inspect_spg","arguments":{"workspace_id":"<workspace-id>","mode":"inline","table":"functions"}}}
```

In daemon mode, open `http://127.0.0.1:8765/spg` and enter the bearer token
to browse the same data in a webview. After a successful request the
inspector remembers access for 30 days in an HttpOnly, SameSite, Secure
cookie scoped to `/spg/api`. On later visits, leave **Server token** empty
to use the cookie. The `/mcp` endpoint still requires the bearer token.

For a historical profile, declare dependencies by name and binding version in the
manifest, for example `"dependencies":{"builtin":"0.4.32"}`. The binding
version selects the published interface bindings. Each function binding
supplies the exact implementation hash. Use a Change Set
operation to add, replace, or remove a dependency.

```json
{"op":"pin_dependency","name":"builtin","version":"0.4.32","expected_version":null}
```

Pass the current version as `expected_version` to replace a dependency.
To remove one, use `unpin_dependency` with its `name` and current
`expected_version`. Importing a package returns its selected `version`.

Every Change Set validates the resulting graph, including its dependencies,
object identities, exports, entry point, and resolved calls. A rejected batch
leaves the workspace revision and graph intact. Contract proofs run in `verify_workspace` and are required by
`commit_workspace` before publication.

### Targets and feature limits

[ADR-076](../adr/076-target-profile-capability-bitset.md) identifies a
target by architecture and OS. For `build_package`, pass one `target`
string such as `"linux-x86_64"`. The server also recognizes `"linux-i686"`
for unified packages and `"macos-aarch64"` for hosted builds. Artifact
and profile restrictions still apply.

For read-only `discover_target_profile`, query `inspect_spg` with the current
unified package and `table: "versions"`. Pass its `name` as `package_name`
with the exact `version_hash` and complete `imports` map. Stale publication
inputs cause a conflict.
Choose one selector.

- Use `"arch": ""` with `"os": "c-lang"` or `"os": "rust-lang"` to
  inspect one source language. The empty architecture leaves the eventual
  processor unspecified.
- Use `"target_profile": "bootstrap"` alone for both members. The project
  allowlist must fit within the intersection of the C11 and Rust member
  features. Each member still needs independent verification of the same
  source.

Without operator configuration, discovery returns a `selection_digest`,
`members: []` and the diagnostic `missing_bootstrap_member_pair`. This digest
binds the current publication, resolved providers, edition and registries.

#### Configure discovery on the daemon

An operator can pass `--source-profiles PATH SHA256` with `--daemon`.
Keep the file outside package and state storage. Use a regular file owned by
the state directory owner with mode 0600, at most 1 MiB. Supply its lowercase
SHA-256 over the exact bytes from a trusted deployment manifest. A missing,
changed or nonprivate file fails startup. The daemon reads one snapshot before
serving requests. To rotate it, restart with the replacement path and pin.
Reusing a live managed daemon preserves its original configuration. Omitting
the option on restart disables the declarations. This keeps operator changes
independent of workspace commits and avoids a new MCP write operation.

Use one JSON object with exactly two fields. The same declaration applies
to every current publication with the matching edition and registries.
The earlier experimental package-scoped array is rejected at startup.
Review the desired scope before replacing that file and its pin.

- `declaration` contains `target_profile` set to `bootstrap`, the project
  `allowlist` and two `members`. Each member contains `arch`, `os`,
  `profile_digest`, `language_version`, `language_component_registry_digest`,
  `registry_digest` and `available_features`. Use the registered source pairs
  above, the publication edition and registries, and actual operator references
  binding the language standard, toolchain, runtime and eventual execution ABI.
  Feature lists must use unique registered names in ASCII order. Include
  `lang.type.i64` and `lang.type.u64` in the allowlist and both members.
- `metadata_digest` is the lowercase SHA-256 of the ASCII domain
  `llmlang-source-profile-declaration/v1`, one zero byte and the normalized
  declaration as compact UTF-8 JSON with sorted object keys and C before Rust.
  The [daemon test](../build/server/tests/operator_profiles_e2e.py) computes both pins.

The file pin becomes `configuration_revision`. The normalized declaration
digest and revision are reusable. The server recomputes `selection_digest`
for the requested publication and its live imports. Stale publication or
normalized declaration pins cause a conflict. An incompatible declaration returns
`invalid_bootstrap_declaration` with no usable pair. A valid pair exposes
declared metadata only. Discovery stays `incomplete` and compilation stays
`Unsupported` pending same-source evidence for both members and independent
lowering and runtime qualification. A declaration confers no execution grants.
The hosted abort checks assume standalone processes with default, unblocked
SIGABRT. The query does not run those checks.

For internal conformance runs, the `prepare_vector_source` example accepts
`--source-profiles PATH SHA256 SELECTION` before its ordinary inputs.
Use the current discovery selection digest and the verified graph digest
for the chosen member. The stage recomputes the live unit and binds its
digest, including the source proofs, to separate profile evidence. Only
the source feature subset is compared with the project allowlist here.
Never reuse that evidence across selections or interpret it as runtime
coverage or as verification of the other member.

For a paired check, replace the final member and graph arguments with
`bootstrap C_GRAPH RUST_GRAPH` and keep the same pinned configuration,
selection, workspace, version and interface. The internal stage prepares
both units afresh under the server lock. It compares reached interfaces,
body hashes, signatures, contracts, specialized calls and source requirements
across the two scopes. Member implementation identities and proof records
remain separate. The pair records exact source correspondence for this
vector slice. It cannot establish backend correctness, qualify the hosted
runtime or change the read-only discovery result.

#### Check a scoped dispatcher proposal

The unified-conformance daemon accepts an optional operator nomination
through `--source-archives PATH SHA256`. It uses the same private file and
digest requirements as discovery. Keep nominations and archived records
outside workspace storage. The daemon checks the nomination and record
digests at startup and again during authoring. Restart with the same trusted
pin to recover this context. Removing the option restores ordinary
context-free checks.

The nomination is a strict JSON object. Its values select one authoring
transaction's inputs and confer no build or execution capability.

| Fields | Meaning |
| --- | --- |
| `compiler`, `base` | Active package name and exact helper publication version |
| `original`, `validator` | Two distinct archived versions of the compiler package |
| `stdlib`, `builtin` | Exact live provider versions |
| `archives` | Four absolute snapshot directories in any order. The two compiler versions and their archived library dependencies are resolved by identity and import pins. |
| `dispatcher`, `launcher`, `renderer`, `predicate` | Exact original interface hashes |
| `records` | One object per proposed member. Each contains `os` (`c-lang` or `rust-lang`), `text_sha256` of the UTF-8 named body, absolute `path` to the private canonical function record and its `sha256`. |

Use `apply_change_set` on an unchanged revision-zero workspace with one
`put_function` creation, an empty architecture, the nominated member,
the exact prototype, the named body as `canonical_body` and the existing
contract hash as `provided_contract`. The body digest routes the proposal.
The server independently reconstructs the current grammar and bindings,
checks the proposal and canonical record against that reconstruction,
derives features and checks the privately stamped candidate.

Even a successful replay returns an **Unsupported** error with a
`verification` summary. The private version identifies the candidate only.
A publication certificate is still required. The operation stores no
caller or receipt and leaves the workspace revision unchanged. A subsequent
commit cannot publish the refused proposal. No caller-supplied features,
provider overrides or native execution follow from this check.

#### Applying feature limits

The following three uses of feature names have different effects.

- **Function requirements.** The toolchain automatically derives
  `FUNCTION_FEATURES` from typed implementations. Read `function_features`
  in the unified `apply_change_set` result or request that table with
  `inspect_spg`. Each summary identifies the `impl_hash` and
  `analysis_context_digest`. An incomplete summary has `direct_features: null`
  and diagnostics. A complete empty list means no direct optional requirements.
  Reachable calls and runtime requirements still need checking.
- **Contract limits.** In a unified Change Set, include at most one
  `{"kind":"only_features","allowed_features":[]}` rule per contract.
  Supply registered names in the array to allow those optional features.
  An empty array permits none. Omission adds no limit. The canonical set
  contributes to contract identity and cannot grant unavailable features.
  Use this rule in `put_contract` for functions or `put_state_contract` for
  structures and domains. It has no predicate, `check_boundary` or
  `error_label`. Invariants and transitions retain their own boundaries.
  The server accepts standalone restricted state declarations but refuses
  executable attachments until it can check the complete reachable operations
  at each applicable lifecycle boundary.
- **Catalog filter.** On a unified scope, `find_functions_by_parameter_types`
  accepts an optional `only_features` array with `runtime_profile: "auto"`
  and an exact native `target`. This extra upper bound only narrows the
  returned matches. It cannot override contract limits or target availability.

### Author a unified-profile package

This section describes the **conformance build**. The production server
returns `UnsupportedProfile` for unified creation, workspace opening,
editing, verification, commit, import, build and pending publication
recovery. The diagnostic cites edition coverage (AG-3). Production
adoption requires [all nine gates](../spec/unified-spg-profile.md#10-acceptance-gates).
The library reader and offline-copy rehearsal remain available. Historical
workspaces keep their existing admission rules.

Build an isolated qualification binary with the following command.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --bin llmlang-server --features unified-conformance \
  --target-dir draft/build/server/target/conformance
```

Use a dedicated state directory for this binary. The feature is off by
default. Enabling it does not qualify an edition for release.

Pass `unified: true` to `create_package` with the language version
`2.5.8.1.1`. A unified-profile package declares no manifest dependency map:
dependencies are IMPORTS rows authored through the Change Set, and the
content-addressed publication below replaces the manual binding-version
label.

Declare an import with `put_import {library, type, version?}`; it creates or
replaces the exact `(library, type)` row in place. `remove_import
{library, type}` removes the row and fails while a foreign declaration
references it. The closed import type list is `native_package`,
`shared_library_only`, `shared_library_first`, `static_library_only`, and
`static_library_first`. A `native_package` slot may omit `version` in a
workspace. Publication requires the selected provider's VersionHash.
For a native library, `version` optionally pins the exact provider version.
Historical candidates keep their provider-shaped `put_import` row, and a
unified candidate rejects that shape.

An `*_only` policy requires the named linkage. An `*_first` policy permits
the other linkage only if no eligible provider of the preferred form is
available. Once selected, a provider that fails validation or verification
blocks the build.

```json
{"op":"put_import","library":"org.pkg.io","type":"native_package","version":"<provider VersionHash>"}
```

Author functions with `put_function` and a braced source body. The server
stores generated canonical LLMLang text in the Protobuf function record
and reconstructs the typed AST on read. A qualified package call such as
`unified_provider::value()` resolves against the candidate's declared
`native_package` slots. You can declare the required interface, its
contract and the caller in one change set. The server resolves the
declarations before the body, regardless of operation order or local
ID spelling. You can also retain a requirement in an earlier change set.
In the raw `functions` table, the `package_call` node in `semanticBody`
records a `reference` with `package_slot`, `qualified_interface`,
`required_interface_hash`, `required_contract_hash` and
`function_signature_hash`. An unknown spelling, an undeclared slot or an
ambiguous requirement fails the change set. Provider versions stay
outside the function identity.

For a foreign function, set `callingConvention` on each declaration and
match the exact `(library, type)` import. Unified candidates reject
`c_import`. These operations declare two symbols of one Linux archive.
The provider implements `scale` with the target C convention and `mix`
with the Microsoft x64 convention (for example, GCC's `ms_abi`).

```json
[
  {"op":"put_contract","id":"plain","rules":[]},
  {"op":"put_import","library":"pair","type":"static_library_only"},
  {"op":"put_function","id":"scale","arch":"x86_64","os":"linux",
   "signature":"(value: I32) -> I32","provided_contract":{"local":"plain"},
   "canonical_body":{"foreign":{"library":"pair","type":"static_library_only","symbol":"scale","callingConvention":"C"}}},
  {"op":"put_function","id":"mix","arch":"x86_64","os":"linux",
   "signature":"(a: I32, b: U32, c: I64, d: U64, e: I64, f: U32) -> U64","provided_contract":{"local":"plain"},
   "canonical_body":{"foreign":{"library":"pair","type":"static_library_only","symbol":"mix","callingConvention":"Win64"}}}
]
```

`Win64` requires edition `2.5.8.1.1` and both target fields as shown.
Use a synchronous, non-generic signature of fixed arity with `I32`, `U32`,
`I64` or `U64` values. The result may also be `Unit`. Omit `foreign_effect`
and `foreign_abi` rules for `Win64`. A symbol in one staged artifact must
use the same convention even when two library names select that artifact.
A missing or incompatible convention fails without fallback.

Use `C` for `CFunction` parameters and results. For example,
`unsafe (cb: CFunction<I32,I32>, n: I32) -> I32` accepts a pointer to a
C function taking and returning an `I32`. Check the callback's own
`contract.calling_convention` in the enclosing ABI contract's `callbacks`
array. The [callback test](../build/server/tests/unified_native_callback_slots.py)
shows the receipt for both linkage forms.

After binding and exporting both functions, use `verify_workspace` to
check the native inputs before publishing. Supply the current workspace ID
and revision. The optional `native_candidate` requires all three fields
shown here. Only `optimize` can vary.

```json
{"workspace_id":"<workspace-id>","expected_revision":1,"native_candidate":{"target":"linux-x86_64","artifact_kind":"c_shared","optimize":false}}
```

Check `report.ok` and `native_candidate.status` (`INPUTS_CHECKED`).
This check emits no artifact and retains the foreign contracts as
assumptions. In
`native_candidate.build_inputs.native_resolutions`, look for the same
artifact `identity` and a separate `contract.calling_convention` per
symbol. `commit_workspace` rechecks the saved request for that revision
even when you omit `native_candidate`. If the inputs change, verify again
before committing. The [native lifecycle test](../build/server/tests/unified_native_lifecycle_e2e.py)
exercises these declarations with both static and shared providers.

Declare the prototype of a unified interface with `put_interface`. Supply
exactly one of `signature` or `function_signature_hash`. The latter selects
a staged signature. A function in the same change set can declare this
prototype, including a caller of the interface. An unknown hash rejects
the change set. Two interfaces may share their public contract and declare
different prototypes. Each binding must match its own prototype.

For a direct parameter `ReadBuffer<n>` or `WriteBuffer<n>`, `n` names
exactly one parameter in the same prototype. Its declared type must be
`USize`, `I32` or `U64`. The signature and its hash preserve that type.
A dependent buffer cannot be nested or returned.

At each call, prove that the byte count is nonnegative, fits the indexing
range without loss and stays within the buffer. For the range `[0, n)`,
prove shared access to initialized bytes for `ReadBuffer` or exclusive
write access for `WriteBuffer`. The current checker supports these proofs
only for `USize`. With `I32` or `U64` counts, `put_interface` can retain an
[unbound Linux prototype](../packages/syscalls/README.md#declared-buffer-lengths).
`put_function` rejects such a signature even for a foreign declaration.
Calls using these prototypes also fail because the range and buffer
bounds proofs are missing.

#### Closed scalar proof forms

For a synchronous, non-generic scalar function in native scope, the
following forms preserve the callable boundary in the AST and the
generated text. The expressions are self-contained and cannot depend
on callees, package slots or layout queries.

- `{ total_scalar({ return value; }) }` returns the scalar directly.
  Publication requires a proof that every input completes successfully,
  even with an empty contract. The contract cannot declare preconditions
  or errors.
- `{ return try_arithmetic((value + 1u8) - 1u8); }` with signature
  `(value: U8) -> Option<U8>` returns `None` when the intermediate sum
  overflows and `Some(value)` otherwise. This form allows fixed-width
  integer operands and the operators `+`, `-` and `*`. Verification checks
  the unwrapped success value and the `ArithmeticOverflow` outcome against
  the contract. The native function retains its `Option` result.

#### Static variables

Use `put_static_variable` with `id`, `name`, `structure` and
`canonical_initializer` to select an owner-bound static declaration.
First author the pure function with `put_function`. Use
`call("implementation_hash", "required_contract_hash")` with full pins
and no value arguments in the declaration. The constructor returns one
closed, copyable record. Select the exact layout and type for its target.
Flat records with an empty function contract and no structure invariant
support both `linux-x86_64-sysv` and `macos-aarch64-c` version 1.
Even identical field offsets do not make the layouts interchangeable.
The macOS check covers selection and startup image construction. Native
execution on Apple hardware remains deferred.

Nested records, structure invariants and constructor proofs currently
require Linux x86-64. Use the empty function contract or, for a fixed integer
record, the same provided and required contract with one unconditional
`ensures` rule such as `record_result(n = 42, other = 5)`. For example,
`n: (6u8 * 8u8) - 6u8` evaluates to 42. Each intermediate must fit.
The spelling and order of all field assignments in this guarantee must
match the complete decimal projection. Use an explicit return for a flat
record or the existing nested record tail expression with exact selected
layout bindings. A nested result can promise
`record_result(left.x = -2, right.x = 7)` with two occurrences of the
same child type. For example, `(-4i32 * 2i32) + 6i32` supplies the
first leaf. Closed signed arithmetic supports same-width addition,
subtraction and multiplication. Initialize parents then fields in declaration order with
host-order Boolean and fixed-width integer leaves. Applicable static
structure invariants must pass. Bare literals in the declaration,
allocation, cleanup and effectful or recursive bodies are unsupported.

For a selected closed signed constructor, inspect each component of
`state_construction_checks` and the separate `record_result_checks` row.
The [recovery example](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-typed-replay.md) checks each
witness against the regenerated query and distinguishes direct solver
checks, certificate rechecks and local verdict hits. Imported history
alone does not establish the result.

A flat constructor with this guarantee can call a portable helper.
For example, author `(x: U8) -> U8` with body `{ return x + 1u8; }`,
`requires` predicate `x <= 41` and `ensures` predicate `result == x + 1`.
Use `call("implementation_hash", "required_contract_hash", 41u8)` in
the field, replacing both placeholders with the exact returned hashes.
The constructor itself still takes no arguments. Each selected helper
must have no target restriction and no other clauses. Its single return
may compose checked additions of U8 literals and exact calls to other
such helpers, starting at `x`. The server rejects cycles and checks all
intermediate ranges and call preconditions over the entire declared
input range, including repeated calls to the same provider.

The owner-approved AG-1 rule identifies a variable by package and local
name. The returned object key is the canonical JSON string
`[package,name,ContentHash]`. Supply this key as `previous` and its digest
as `expected_hash` when replacing the declaration. Each publication
selects one revision per declared name. The conformance server keeps
one live version per package. Preserve previous publications separately
for exact replay. Runtime writes never update a declaration.

In the unified `2.5.8.1.1` conformance profile a package can publish
static data without an export or entry point. Its selected manifest
retains the constants, the declared slots and the implementations
reachable from their initializers. An unbound function alone does not
select storage. Every selected slot must be valid on each advertised
target, even when the package has no imports.

An exact structure binding also selects a publication root. A package
can publish its types before adding functions. The binding selects the
declaration, ABI layout and any state contract. A private declaration
alone cannot establish a root. See [imported records](../spec/canonical-semantic-ast.md#imported-records-conditional-moves-and-partial-construction)
for the checks on a consumer that uses only the type.

#### Published files and dependency selection

A unified publication occupies one live directory at
`packages/<name>/@unified`. Its authoritative files are `package.pb`,
`manifest.pb`, the Protobuf/LZ4 table dumps and `<table>.index.pb` for
each table. The package manifest contains only `language_version` and
`language_component_registry_digest`. The selected manifest in `VERSIONS`
retains `profile` equal to the edition. Its `VersionHash` stays unchanged
for an identical selection. Three-field development manifests fail import.
Use the updated package directories with a fresh conformance state directory.

Function records carry versioned canonical text. Use
`inspect_spg` to inspect the reconstructed AST and selected manifest as
JSON. A unified commit writes no JSON files.

The optional `set_version` label is for display. Both `commit_workspace`
and `import_package` return `package_name`, `version_hash` and `imports`.
The last value maps each `library:type` slot to the selected version or
null. Reimporting identical contents is idempotent.

Open a workspace with `{"package_name":"example"}` to edit the current
publication. To replace it from disk, send the previous `version_hash`
and complete `imports` map as `expected_current`. For a package with
no import slots, the request has this shape.

```json
{"path":"<package directory>","expected_current":{"version_hash":"<current VersionHash>","imports":{}}}
```

The server rejects a stale selection even when only an import pin has
changed. A successful replacement discards superseded committed copies.
An open draft keeps its edits, but a superseded base cannot be committed.
Open the current publication and reconcile the edits. If a verified
provider selection changed, verify the revised inputs before retrying.

To upgrade a dependency, replace the provider, update the import with
`put_import` using its exact VersionHash, then verify the consumer. Missing
or mismatched pins fail with `MissingDependency`. Conflicting pins identify
both paths. The verify and commit responses report `changed_package_pins`
relative to the workspace base. A slot may be unpinned during editing and
must be pinned at publication.

For an ordinary package call, `verify_workspace` can preview an unpinned
slot against the active provider. The scheduling and feature checks use
the same selection as `dependency_upgrade.providers`. Pin that version
with `put_import` before committing.

A [checked callback](../adr/077-checked-callback-contract-syntax.md)
needs its exact function contract when you declare the signature. If the
contract is absent locally, pin a provider that selects it. The server
retains the matching contract and rules from the pinned dependency graph
without copying the provider's requests or reviews. Binding a callback
then checks the supplied function against that requirement.

When two dependency chains share a caller, update one chain at a time.
After replacing a provider, repin, verify and commit its direct consumers
before replacing the other provider. If stale pins on both paths block
each update, use a fresh state directory. Import the current providers,
republish the intermediate packages with their new pins, then restore and
verify the caller against those versions. Check the full provider selection
in `dependency_upgrade.providers`, including imports unused by a build.

Inspect `publication_projection.build_closures.targets` after verification.
The `portable` view includes portable bindings and a portable entry point
when present. A platform-specific entry contributes to its own view even
without a binding. An architecture-only or OS-only scope expands to the
matching registered targets. For example, an entry restricted to
`x86_64-linux` appears in that view alongside applicable portable
functions. Check each view's `available` flag before reading its
dependencies. An explicit executable build still requires an entry
compatible with the requested target.

For unified package calls, `dependency_upgrade.providers` maps each
direct and transitive provider name to its `version_hash` and `imports`.
The server checks each call site against the selected binding on every
applicable registered target. Its `checks` and `failures` identify the
caller, target, required interface and contract, candidate revision and
implementation. Compare `previous_version` and `previous_imports` with
`candidate_version` and `candidate_imports` where available.

When a scalar `caller_contract_refinement` requires Boogie, a refused
check keeps `status = REJECTED` and `code = VerificationFailed`.
The message distinguishes an inconclusive result or exhausted limit
(`UNKNOWN`) from a missing tool, failed process or inconsistent summary
(`ERROR`). Neither establishes a contract mismatch. Check for a reported
precondition or guarantee issue only after the verifier completes with
an unambiguous assertion diagnostic. The update requires a conclusive
proof with matching tool identities.

When a replacement changes resolution inputs, the server follows incoming
imports through every package that still selects the replacement. The
optional `dependency_upgrade.affected_callers` map records each affected
package by name. Its `caller` contains the caller's publication inputs
and `providers` contains the full provider selection with the proposed
replacement. Each value records `version_hash` and `imports`. Check this
map even if an intermediate package keeps its version. The importing
call sites are rechecked in the proposed catalog. A different caller
selection at commit requires a new verification. A successful dependency
check still binds that selection, native provider receipts and the
per-target startup and cleanup digests in `dependency_upgrade.lifecycle_contexts`
while process cases are pending or a local proof fails. If a later dependency
check fails before ordinary verification starts, its diagnostics are
returned directly and the workspace retains its last report with a
checked selection.

Check `report.ok` even after a successful `verify_workspace` call.
For a failed proof, inspect `failures` and `report.report.status`. A
rejected commit may return the same evidence in the error's
`verification`. If resolution stops before the verifier runs,
`verification` may contain only `dependency_upgrade`. Use a rejected
row's `obligation`, `code` and `message` to choose a correction. For
`resolve_dependency`, compare `candidate_version` with `active_version`
and `candidate_imports` with `active_imports`. Check `dependency_path`.
A missing provider or unused import can leave provider, call or target
fields null. For `reverify_dependency_selection`, inspect the changed inputs and
verify again before retrying commit. After selection, compare
`function_signature_hash` with `candidate_function_signature_hash`.
Each verified call records `binding_scope` as an architecture and OS pair,
`verification_context_hash` and any `assumptions`. Read `refinement_proof`
and `implementation_proof` according to the call kind. An ordinary frame
can reference the checked I/O publication by `provider_inputs_hash`.
A record mutation can carry its selected types and exact contract
refinement. These two receipts omit the separate implementation proof.
For a Linux File transfer, follow the selected stdlib `impl_hash` to
the check where it is the `caller_impl_hash`. Match its `loan_frame`,
source and native query hashes and conditional catalog assumption.
The selected syscall's own call to the primitive must carry the same
loan frame and the corresponding primitive contract.

For a shared prototype containing `StructureByName`, the two signature
hashes identify the public requirement and the offered interface. The
`resolved_structures` map records each qualified name with its selected
`struct_impl_hash`, `layout_hash` and `type_hash` for the candidate version
and target. The callable boundary uses the concrete signature, including
the ownership and borrowing modes. Changing a selection requires a new
verification context even if the public signature hash stays the same.

For a by-value or borrowed record call, `selected_record_types` maps the
declaration pins in the prototype to the exact type hashes for that target.
The caller and provider must independently resolve the same representations
before linking. Lowering must use those representations as well. An explicit
binding selects one layout, even if the catalog retains others. Without
a local binding, a retained declaration needs one unambiguous layout for
the target ABI. Equal sizes and offsets alone cannot establish agreement
on nested records or field byte order.

For a Linux x86-64 mixed record and sum call, check both
`selected_record_types` and `implementation_proof.function_cases`.
The type map is empty for a scalar callee with no records at the call
boundary. A verified public case carries its role, status, implementation,
contract, rule and query hashes. The `refinement_proof` value is
`identical_public_case_contract` for an unchanged public contract or
`required_public_cases_preserved` when a new revision still supplies
every required input and outcome. The caller retains its original cases.

A Boogie refinement result includes the SHA-256 of the exact input bytes
in `query_hash` and the versions and executable SHA-256 digests of Boogie
and Z3 in `tools`. This is a fresh solver verdict for the public contract
implication. A provider body or a reusable modular caller proof has a
separate query. Neither can discharge the implication.

A compatible revision may change the provider's public contract. The
caller keeps its exact required contract and prototype. For synchronous
fixed-width integer and Boolean providers, the verifier checks that the
new public contract accepts every required input and permits only
outcomes the caller allows, including declared errors. It separately
checks the selected implementation against its provided and public
contracts. Unsupported contract properties, missing target bindings and
inconclusive proofs block publication. A failed upgrade leaves the
workspace open for correction. Re-run `verify_workspace` after correcting
the pin or provider.

A caller proof relying only on an unchanged public contract remains
applicable after a compatible replacement when the other premises hold.
The new implementation still needs conformance and refinement evidence.
Direct calls keep their exact implementation pins.

For exact replay, save the complete `build_inputs` object returned by
`build_package`. Repeat the original request with the same `package_name`,
target and build options. Pass that object unchanged as
`expected_build_inputs`. The server compares the resolved inputs before
compiling. For hosted scalar executables it also requires the recorded
`hosted_link_sha256` and checks its value after linking, before accepting
the staged executable. A mismatch blocks replay with `MissingDependency`.
To replay retired inputs, restore the original files on an isolated
server first.

| Required `build_inputs` fields | Value |
| --- | --- |
| `package_name`, `version_hash`, `imports` | Exact root name, VersionHash and complete map from slot keys to versions or null. |
| `resolved_dependencies` | Array of reached edges with `importer`, `library`, provider `version_hash` and its `imports`. |
| `bindings` | Array of selected `package_name`, `interface_hash` and `impl_hash` triples. |
| `native_resolutions` | Array of actual native provider selections. An empty array means none were used. |
| `language_version`, `language_component_registry_digest` | Root edition and registry digest. |
| `target`, `rustc` | Build target and compiler version as reported by `rustc --version`. |
| `capability_graph_digest` | Digest of the selected capability graph for this target. |
| `generated_source_sha256` | SHA-256 of the generated native source alone. |
| `artifact_kind`, `runtime_profile`, `optimize` | `native` or `c_shared`, `auto` or `independent`, and a Boolean optimization flag. |
| `pinned_heavy_loop`, `pinned_heavy_quantum_ns`, `pinned_heavy_policy` | Effective loop export, integer quantum in nanoseconds and scheduling policy. Retain null values for inapplicable fields. |

Keep array order and all fields. A `c_shared` build also records
`generated_header_sha256` and `native_compiler`. For a local managed
transaction, `managed_protocols` maps each implementation hash to its
`context_hash`, `query_digest`, `function_abi`, selected `layouts` and
runtime `protocol`. A verification timestamp alone does not change these
inputs. See the [MCP replay test](../build/server/tests/unified_mcp_schema_e2e.py)
for a round trip and rejection of a changed binding and optimization flag.

For narrower checks, pass the prior build's `version_hash`, `imports`
or `resolved_dependencies` as `expected_version_hash`, `expected_imports`
or `expected_dependencies` respectively. Each dependency row records
`importer` and `library` by package name, the provider's `version_hash`
and its `imports` map. This catches a changed transitive pin even at the
same direct version.

To check native providers, pass the saved `native_resolutions` array
unchanged as `expected_native_resolutions`. Use `[]` to require no native
artifacts when the original build omitted the field. Each row identifies
the slot (`library`, `type`), `symbol`, `abi`, selected `linkage`, artifact
SHA-256 `identity`, `provenance`, `version` (required even when null),
ABI `contract` and any aggregate `layouts`. The `owners` map associates
package names with VersionHashes. The `impl_hash` and `assumed_contract_hash` identify
the foreign declaration and the contract the caller relies on. The
build's `verification_context.native_resolutions_digest` identifies this
receipt. The `foreign_assumptions` value `ASSUMED` means verification
relies on the supplied foreign contracts. A changed
receipt fails with `MissingDependency`. Replay still runs the ordinary
build checks. For a build that stages shared libraries, keep each
`native_providers` artifact beside the build output under its reported
`soname`.

The declaring package supplies the exact import pair and any version
constraint. A dependency's private import cannot borrow the caller's
version. If two reached owners of one implementation require different
slots, resolution fails. The verifier separates scoped build plans and
on-disk proof caches by the selected native context.

On Linux x86-64 GNU, place a regular archive or ELF shared object in
`native-libraries/linux-x86_64/` under the server state directory.
The resolver also searches configured absolute `LIBRARY_PATH` entries
and compiler paths. A staged shared provider needs `readelf` and `cc`.
The build checks the selected copy's digest, target, exported functions
and link dependencies without executing its code. An invalid preferred
provider stops the build. The generated wrapper loads the digest-named
copy relative to its own location on first use. Deploy its runtime
dependencies with the normal platform loader configuration. The receipt
pins the directly selected file. It does not bundle an operating system
or certify transitive system libraries. The macOS SDK path is separate.

#### Publish and call a provider over MCP

The following JSON blocks are tool arguments. On the conformance daemon,
call `create_package` for the provider.

```json
{"name":"unified_provider","language_version":"2.5.8.1.1","unified":true}
```

In `apply_change_set`, substitute the returned workspace ID. Every
`local` reference names a declaration in this batch.

```json
{
  "workspace_id":"<provider workspace>", "expected_revision":0, "idempotency_key":"provider",
  "operations":[
    {"op":"put_contract","id":"plain","rules":[]},
    {"op":"put_function","id":"value","signature":"() -> I32","canonical_body":"{ return 2i32; }","provided_contract":{"local":"plain"}},
    {"op":"put_interface","id":"api","name":"unified_provider.value","signature":"() -> I32","public_contract":{"local":"plain"}},
    {"op":"bind","interface":{"local":"api"},"implementation":{"local":"value"},"expected_implementation":null},
    {"op":"set_entry_point","implementation":{"local":"value"},"expected_implementation":null}
  ]
}
```

Call `verify_workspace` and check `report.ok`. Call `commit_workspace`
with the same arguments, using the revision from `apply_change_set`.

```json
{"workspace_id":"<provider workspace>","expected_revision":1}
```

Save the returned `package_name`, `version_hash` and `imports`. Call `create_package`
again with the name `unified_consumer` and the same profile. In this
consumer's `apply_change_set`, supply its own workspace ID and pin the
provider by `version_hash`. The unbound interface declares the consumer's
requirement.

```json
{
  "workspace_id":"<consumer workspace>", "expected_revision":0, "idempotency_key":"consumer",
  "operations":[
    {"op":"put_import","library":"unified_provider","type":"native_package","version":"<provider version_hash>"},
    {"op":"put_contract","id":"plain","rules":[]},
    {"op":"put_interface","id":"required","name":"unified_provider.value","signature":"() -> I32","public_contract":{"local":"plain"}}
  ]
}
```

In a second change set, call the retained requirement and bind the
consumer's own entry point. Copy `identities.plain` from the first
consumer change set into both contract fields. Local names expire at the
end of a change set.

```json
{
  "workspace_id":"<consumer workspace>", "expected_revision":1, "idempotency_key":"caller",
  "operations":[
    {"op":"put_function","id":"main","signature":"() -> ExitStatus","canonical_body":"{ return unified_provider::value(); }","provided_contract":"<identities.plain>"},
    {"op":"put_interface","id":"api","name":"unified_consumer.main","signature":"() -> ExitStatus","public_contract":"<identities.plain>"},
    {"op":"bind","interface":{"local":"api"},"implementation":{"local":"main"},"expected_implementation":null},
    {"op":"set_entry_point","implementation":{"local":"main"},"expected_implementation":null}
  ]
}
```

Verify and commit the consumer at its new revision. Check that
`dependency_upgrade.providers.unified_provider` has the expected
`version_hash` and `imports`. Pass the consumer name to `build_package`.
On Linux x86-64 the executable exits with status 2.

```json
{"package_name":"unified_consumer","target":"linux-x86_64"}
```

For a provider upgrade, open the consumer by `package_name`. Submit a
fresh change set containing only the `put_import` operation above, with
the replacement VersionHash. Inspect `changed_package_pins.changed` and
the new proof rows before committing. The
[HTTP example](../build/server/tests/unified_cycle_e2e.py) also exercises
an unpinned draft, an incompatible duplicate and reimport on a fresh
server. The [schema test](../build/server/tests/unified_mcp_schema_e2e.py)
uses Python's `jsonschema` 4 package to check complete HTTP responses against
`tools/list` before comparing selected fields. Pass the conformance binary
path to either script. By default the schema test runs authoring and
build checks once in Memory and checks persistence on both File and SQLite.
Use `--state-store file` or `--state-store sqlite` to restrict the
persistence checks to one store.

Omit unused `inspect_spg` table and key selectors and the optional
`build_package` loop selector. Explicit null is invalid for those request
fields. Preserve nulls in returned receipts when replaying `expected_build_inputs`.
Workspace views include a nullable version and entry point. A unified
workspace omits historical snapshot fields. Build and import without a policy report
`verification_status: "unchecked"` even when a workspace has proof history.
Verify and commit successes include request-local `cache_stats`. A refusal
can carry a full verification response or just an early dependency report.
Use the tool's `ToolError` definition before interpreting that evidence.

### Duplicate function proposals

On a unified workspace, `apply_change_set` checks each `put_function` in
request order against the accessible catalog, retained workspace rows
and earlier proposals in this batch. The `DuplicateFunctionBody` warning
lists candidates by ImplHash. A published candidate can include its
package, version and public interface in `context`. Other workspaces'
uncommitted proposals stay private.

| Candidate | Compatibility | Action |
| --- | --- | --- |
| Exact ImplHash and identical complete canonical record | `proven` | Reuse the immutable row. Multiple eligible bindings may refer to it. |
| Same body with another signature or contract | `incompatible` | Keep the requested implementation. Direct substitution would change its contract or signature. |
| Same BodyHash, signature and contract with different canonical text or target scope | `not_checked` | Inspect each implementation's spelling, scope, binding and applicable verification evidence before reuse. |

Under the [accepted identity amendment](../adr/020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery),
inspect each implementation by its own key with `inspect_spg` in `raw` mode.
`canonicalBody` preserves names and `semanticBody` shows the projection for
BodyHash. Formatting trivia leaves both hashes unchanged. A consistent
local or parameter rename preserves BodyHash and changes ImplHash.
Parameter names also participate in the signature. Show every accessible
matching implementation, including staged variants, regardless of insertion
order. Reuse remains optional and requires compatibility. Never replace
a row or redirect a pinned call because another spelling matches BodyHash.
These requirements supersede the earlier local rename behavior. Rollout
and regression coverage are tracked in the [implementation plan](../../plan-adr.md).

A new proposal for the same ImplHash still receives the recommendation.
Retrying the identical request with its original idempotency key returns
the recorded response without advancing the revision. No waiver is
required and no candidate is substituted automatically. Normal validation,
verification and commit rules still apply. The
[HTTP regression](../build/server/tests/unified_duplicates_e2e.py) accepts
the path to a server built with `--features unified-conformance`.

## Function descriptions and caller derivations

The architecture specifies these metadata fields for an adopting profile.
Current legacy MCP methods do not accept them. When a Toolchain advertises
support, follow the [agent authoring checklist](bootstrap.md#authoring-metadata-in-supported-profiles)
and submit the description, links, or contract provenance only through the
advertised publication-scoped operations. Do not extend existing request
payloads with unknown fields or reclassify agent prose as
`user_request_texts`. Use [the bundled resource](llmlang://doc/rfc.md) or
[the repository RFC](../RFC.md#function-descriptions-and-caller-derivations-accepted-adopting-profile)
for schema and publication rules.

## Usage scenarios

The lifecycle below shows where verification, publication, and build occur. An imported package can be built immediately or used to open another workspace.

```mermaid
flowchart LR
    C["Create package"] --> W["Open workspace"]
    I["Import package"] --> S["Current publication"]
    S --> O["Open workspace from package"]
    O --> W
    W --> A["Apply Change Set"]
    A --> V["Preview verification"]
    V -->|Revise| A
    A --> P["Verify and commit"]
    V --> P
    P --> S
    S --> B["Build artifact"]
```

### Verify a scalar workspace

To change an existing package instead of creating one, follow
[Edit an existing scalar package](edit-package.md).

Create package `answer` using `language_version: "0.1.0.0.0"`. Call `apply_change_set` with the arguments below, replacing `WORKSPACE_ID` with the returned ID. The Change Set selects binding version `1` independently of language version `0.1.0.0.0`. The example exports `answer.answer` as a library function.

```json
{
  "workspace_id": "WORKSPACE_ID",
  "expected_revision": 0,
  "idempotency_key": "answer-v1",
  "operations": [
    {"op":"set_version","version":"1","expected_version":null},
    {
      "op":"put_contract","id":"spec",
      "rules":[{"kind":"ensures","predicate":"result == 42"}]
    },
    {
      "op":"put_function","id":"answer",
      "signature":"() -> I64",
      "canonical_body":"{ return 42; }",
      "provided_contract":{"local":"spec"}
    },
    {
      "op":"put_interface","id":"public","name":"answer.answer",
      "public_contract":{"local":"spec"}
    },
    {
      "op":"bind","interface":{"local":"public"},
      "implementation":{"local":"answer"},"expected_implementation":null
    }
  ]
}
```

This historical profile obtains the signature from each selected binding.
The unified design requires an explicit public prototype on the
interface. Its `function_signature_hash` is part of the interface revision.
At dependency load, the caller's retained signature must equal the selected
public prototype. Validate the bound function after resolving that prototype
for the target.

In edition `2.5.8.1.1`, a unified `put_interface` can retain a qualified
structure name. For an exclusive borrow, use the following signature text.

```text
(file: {"borrow":"exclusive","type":"StructureByName<storage.Handle>"}) -> Unit
```

The stored borrow keeps `{"structure_name":"storage.Handle"}` as its type.
Linux and macOS may select declarations with different fields. Register
each declaration, layout and type. Use `bind_structure` with the target
architecture and OS when a single registered layout type matches the
declaration on that target. The corresponding `put_function` must use a
concrete signature. For instance, replacing `StructureByName<storage.Handle>`
with `Structure<storage.Handle>` resolves the declaration at authoring.
A missing selection, an inconsistent name, target or borrow mode, or an
unresolved implementation type rejects the change set.

Under the unified design, `package_path` identifies the package's single
live directory. Commit and import replace the active contents and discard
superseded copies. A new workspace opens on the current publication.

Pass the returned `revision` as `expected_revision` to `verify_workspace` with
the workspace ID. A successful preview has `report.report.status` set to
`VERIFIED`. Change the returned literal to `41` while keeping the
postcondition to exercise a verification failure. With `json` or `sqlite`,
the workspace and its report remain available after restart.
The normalized proof input is available in `report.report.contract_ir`, keyed
first by the checked implementation hash and then by the SPG contract hash. [Scalar syntax and semantics](lang.md#scalar-mcp-authoring)

Read `result.structuredContent.failures` for confirmed failures and empty
input domains. Each entry includes the failure kind, the role and full data
of the unsatisfied contract, and the checked function with its `impl_hash`,
`canonical_body`, resolved function signature and provided contract. A
contract includes its SPG hash, rules, and typed IR when available. In a
refinement failure, `comparison_contract` supplies the other contract. For
a failed call precondition, `function` is the caller, `callee` is the selected
implementation, and `contract` is the caller-required contract at that call.
`evidence` carries available witness inputs and outcomes. The detailed
report retains inconclusive checks and unconfirmed witnesses.

`commit_workspace` evaluates verification for the exact revision. The
server reuses locally proven scalar procedures and floating-point checks
when their proof inputs and toolchain fingerprints match. Local proof cache
entries can be reused after restarting with the same working directory.
An unrelated edit can leave a proof applicable.
For static compatibility and composition, the server also checks the
saved satisfying assignment against current field domains, predicate
paths and ordered rule provenance. A miss invokes the ordinary solver.
See the [five signed state queries](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/static-state-models.md)
for local verdict and function certificate accounting.
See [ordinary record callers](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/record-model-replay.md) for
repinning, changed inputs and recovery with damaged local models.
When a projected construction checks the same eligible input repeatedly
in one verification, `cache_stats.projected_input_sat` counts lookups.
A miss asks Z3 for a fresh model. A hit validates the complete in-memory
assignment against the current predicates. These counts are separate
from local verdicts and certificate rechecks. See the
[request-local example](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/record-input-reuse.md).
Rejected or inconclusive checks remain eligible for a fresh attempt.
In the verifier report, `reused_obligations` counts reused scalar
procedures and `reused_checks` counts fully reused scalar checks.
Floating-point rows set `reused: true` when their proof came from a receipt.

Failed or inconclusive proofs return `VerificationFailed` with the
revision-bound report and failure details under `verification` in the tool
error JSON. A verified workspace can be committed, imported elsewhere, and
built through the same package pipeline. Unsupported obligations appear under
`report.report.unsupported` with their implementation and contract identities.
An unsupported obligation blocks publication. The server can still prove
supported bodies in the same revision.

The workspace records each attempt in `verification_runs`, keyed by
`run_id` and linked to its row in `verification_obligations`. Apply a
Change Set to start collecting results for the new revision. Earlier
revision reports remain available through the workspace verification
resource. A rejected commit leaves its results in the open workspace.

A published package includes the revision's run history in the standard
table dumps and indexes. Each run records its obligation, outcome status,
toolchain digest, and `checked_at`, a decimal string giving nanoseconds since
the Unix epoch. The obligation's context hash binds the result to the exact
verification inputs. Import exposes the saved rows through package resources for unified
publications and snapshot resources for historical profiles.
The workspace verification resource retains the detailed report for the
revision. See [contract verification policies](#contract-verification-policies)
for the distinction between trusted verdicts, certificate replay and proof search.

The server type-checks rules for each supported function signature during
SPG validation. A function without any behavioral obligations appears under
`report.report.no_behavioral_obligations`. Public rules, call requirements,
and proof dependencies can still bring such a function into scope. A
revision with `NO_OBLIGATIONS` can be committed after structural validation.

The native counterpart of this workflow, including batch ordering around
exact call pins and caller-side precondition obligations, is covered in
[authoring a native package over MCP](native-package-authoring.md); the
[toolchain environment notes](toolchain-environment.md) cover verifier,
runtime, and session setup.

#### Read native primitive assumptions

Read `report.report.primitive_boundaries` when verifying a native package
or a consumer of its interfaces. Each row identifies the primitive,
the exact wrapper and provided contract, the target and runtime digest,
and the direct call obligations with their required contract hashes.
An `ASSUMED` row includes the toolchain's machine-readable contract and
its digest. A wrapper revision missing from the registry produces
`UNSUPPORTED` with the resolved function and contract in `failures`.

| Formal status | Meaning |
| --- | --- |
| `VERIFIED` | All due proof checks passed with no open native primitive boundary. |
| `NO_OBLIGATIONS` | No formal proof check or native primitive boundary applied. |
| `ASSUMPTIONS_RECORDED` | Registered native assumptions applied, with no formal proof checks. |
| `PARTIALLY_VERIFIED` | Formal checks passed and registered native assumptions remain open. |
| `UNSUPPORTED` | A required check or primitive model is unavailable. Other supported checks may appear in the report. |

The publication policy permits exact registered assumptions. The
floating-point backend consumes the registered square-root outcome
when expanding a call to the associated wrapper. Each check that uses
this model lists the digest from the boundary row in
`primitive_assumptions`. A required proof that reaches a primitive
without an applicable model blocks commit. Build and import can return
unchecked results.

When an implicit integer conversion fails proof, the report uses
`narrowing-range` and gives the source line and column, the solver value
and the required contracts pinned by the caller. A contract-level witness
can describe a value allowed by the caller's assumptions. The report marks
a source-level witness when replay observes the violation. Native builds
with proof-requiring conversions check the emitted call graph before
invoking the compiler. [Narrowing syntax and policies](lang.md#fixed-width-integer-conversions)

### Verify floating-point contracts

Floating-point contracts are checked with the Z3 executable through a
supervised SMT-LIB session. The scalar Boogie workflow uses the Boogie and
Z3 executables.

Use `put_contract` with the floating-point rule predicates and bind it
to a supported native implementation. The server type-checks the rules
during `apply_change_set`. During `verify_workspace`, Z3 searches for a
counterexample to body conformance, call preconditions, and any
applicable contract refinement.
It records results in `report.report.floating_checks`. Each result
identifies the implementation, contract and obligation. A failed
postcondition includes its rule hash, predicate, and the model's input
and result bit patterns. When present, its `intermediates` array records
arithmetic operations and explicit narrowings on the model's path,
with operation name, one-based body line and column, result type,
hexadecimal bits, and classification (`finite`, `infinite`, or `nan`).
The outer `failures` array resolves the implementation and contract
against the checked SPG. These witnesses are solver models. An
unspecified NaN payload in a model is one possible encoding.
For intermediate operations in a callee, `implementation_hash`
identifies the body containing the location. A failed call precondition
includes `evidence.call` with the caller, callee, required and violated
contract hashes, call location, and evaluated arguments.

In the unified profile, a floating-point caller for Linux x86-64 can use
a qualified call such as `libm::fabsf(value)`. Pin the provider with
`put_import` and retain the exact qualified interface, signature and
public contract in the caller. Set `arch` to `x86_64` and `os` to
`linux` on the caller and its binding. The selected provider must have
a portable body and binding. This route admits ordinary `requires` and
`ensures` rules. It excludes hardware assumptions and the special
[integer conversion rules](../adr/043-versioned-binary-floating-point-formats.md#x87-extended-precision).

The verifier checks the selected body and call preconditions even when
the caller has no result predicate. Each imported alias keeps its own
required interface. Dependency verification and builds bind the call
obligation to the selected implementation, provider version and import
pins. A missing, changed or unproved requirement blocks publication.
The `floating` implementation proof reports `obligation_hash`,
`context_hash` and `toolchain_digest`. Reusing the proof for the same
inputs leaves the dependency context unchanged.

Each floating-point query gets 60 seconds, including each part of a
partitioned rule. The query and any model retrieval share that time.
There is no overall deadline for the family of obligations.

The verifier can check independent postconditions and partitions in
parallel. Nested batches share the available CPU capacity. Each worker
uses its own Z3 session with the same version and toolchain fingerprint.
Without a fingerprint the verifier runs sequentially.

The local proof cache can retain individual `UNSAT` results for partitions
and guarded rules. Reuse requires the same proof job, exact assertions,
solver strategy and toolchain context. A partitioned proof needs an
`UNSAT` result for every part. One counterexample refutes the rule even
if another part times out.

To measure a cold run and its warm replay, build the server with
`unified-conformance` and run
[`benchmark_floating.py`](../build/server/tests/benchmark_floating.py)
with the binary path. The default selects `libm.sqrt_f80` and the
providers it calls. `--full` checks the whole published package.
On Linux, use `taskset -c` to vary the CPU set for the same binary.
Each invocation creates a fresh state directory. Cold time includes
all verification requests until success, excluding import and workspace
setup. The warm run must reuse every result without starting a Z3 check.

A solver timeout is `UNKNOWN`. A required body outside the model is
`UNSUPPORTED`. Both block `commit_workspace`, as does a counterexample.
Explicit floating-point conversions retain their numeric behavior at
runtime. [Floating-point contract syntax](lang.md#floating-point-contracts)

### Prove a concrete function outcome

In a unified `2.5.8.1.1` package, a function contract can contain zero or
more `function_case` rules. For example, these rules specify two outcomes
for signed division. Include the ordinary declarations and guards for all
errors of the actual implementation, including overflow.

```json
[
  {"kind":"function_case","predicate":{"args":[-7,2],"expect":{"ok":-3}}},
  {"kind":"function_case","predicate":{"args":[1,0],"expect":{"error":"DivisionByZero"}}}
]
```

Supply arguments in signature order. Use exact integers within the declared
range and JSON Booleans. For each `Option`, use `{"some":value}` or
`{"none":true}`. For each `Result`, use `{"ok":value}` or `{"err":value}`.
Replace `value` with a Boolean, integer, record or another constructor, following
the declared type. The verifier checks each active tag and the exact leaf
value. Inactive alternatives supply no facts about the outcome.

The type limit is eight constructors along any path from the root to a
leaf. For example, `Result<Option<U64>,Result<Bool,I32>>` has depth two.
The outer contract outcome `expect.ok` does not count. The scalar-only sum
route requires at least one sum argument. Other arguments and the return
value can be scalars or sums. Generic signatures, owned buffers and array
arguments or results are outside this route.

For example, specialize the body of `stdlib.ok` to take the type above
and return `Option<Option<U64>>`. An `Ok(None)` input returns `Some(None)`.
Either kind of `Err` returns the outer `None`.

```json
[
  {"kind":"function_case","predicate":{"args":[{"ok":{"some":7}}],"expect":{"ok":{"some":{"some":7}}}}},
  {"kind":"function_case","predicate":{"args":[{"ok":{"none":true}}],"expect":{"ok":{"some":{"none":true}}}}},
  {"kind":"function_case","predicate":{"args":[{"err":{"ok":false}}],"expect":{"ok":{"none":true}}}}
]
```

Consider `{ let kept = a?; b?; Ok(kept) }` with two `Result<Bool,I32>`
arguments and a third scalar argument `minimum: I32`. The first failing
`?` determines the returned error payload.

```json
[
  {"kind":"function_case","predicate":{"args":[{"ok":true},{"err":23},1],"expect":{"ok":{"err":23}}}},
  {"kind":"function_case","predicate":{"args":[{"err":-5},{"err":23},1],"expect":{"ok":{"err":-5}}}}
]
```

The outer `expect.ok` means the function returned a value. The proof checks
the constructor and its active payload. A returned `Err` is a value.
Reserve `expect.error` for declared errors on the checked scalar route.
Existing restrictions on sum signatures, bodies and calls still apply.

Use `record` for a complete structure argument or result. The function
signature supplies the exact structure identity. For example, a function
that increments the left cell and preserves the right cell can carry
this rule.

```json
{
  "kind": "function_case",
  "predicate": {
    "args": [{"record":{"left":{"x":-1},"right":{"x":2}}}],
    "expect": {"ok":{"record":{"left.x":0,"right.x":2}}}
  }
}
```

MCP normalizes nested objects and arrays to logical paths before hashing.
Use paths such as `parent.child.x` and `samples[0]` directly to avoid JSON
parser nesting limits. Each leaf must occur exactly once. A missing,
duplicate, overlapping or extra path fails validation. The declaration
determines integer widths, signedness, Boolean fields and array lengths.
Padding bytes and storage offsets are outside this comparison.

Structure traversal uses an explicit stack. It has no fixed depth limit.
The verifier bounds total work per value to 65,536 units, counting record
occurrences, parent edges, fields, fixed array elements and sum type nodes. Cycles are
rejected. The separate limit on `Option` and `Result` nesting is unchanged.

The record route covers checked pure constructors, field reads and
whole-value transfers over Boolean and fixed-width integer fields,
including embedded structures and named parents. The original source,
ownership, layout and ordinary contract requirements still apply.
On Linux x86-64, a case-only provided contract can also describe a
parameterized scalar constructor or a field mapping between plain,
copyable records. For example, a point swap can carry this rule.

```json
{"kind":"function_case","predicate":{"args":[{"record":{"x":3,"y":7}}],"expect":{"ok":{"record":{"x":7,"y":3}}}}}
```

Retain a required `record_result` guarantee. Its universal proof runs
separately. If that proof fails, the concrete example cannot supply a
certificate. The case proof checks input invariants and compares all
actual output leaves to the expected value. A case violating an invariant cannot succeed. This route supports
Boolean combinations of field comparisons. Resource owners, mutable
borrows, variant and constant fields, floating-point values and calls
are outside this projection.

A sum can contain a record. In a signature use `Option<Record_<pin>>`,
`Result<Record_<pin>,U8>` or `Result<U8,Record_<pin>>`, replacing `<pin>`
with the full structure implementation hash. The sum can itself be nested.
A record field can declare a closed sum over Boolean and fixed-width
integer payloads, including nested sums. For example, declare these fields
in a copyable record using `put_structure`.

```json
[
  {"name":"count","type":"Option<I32>"},
  {"name":"status","type":"Result<Bool,U8>"}
]
```

An identity function on an option containing this record can carry both rules.

```json
[
  {"kind":"function_case","predicate":{"args":[{"none":true}],"expect":{"ok":{"none":true}}}},
  {"kind":"function_case","predicate":{"args":[{"some":{"record":{"count":{"none":true},"status":{"err":0}}}}],"expect":{"ok":{"some":{"record":{"count":{"none":true},"status":{"err":0}}}}}}}
]
```

A function can use `match` to select a payload and `?` to return early.
For example, take `(p: Option<Record_<pin>>, fallback: Bool) -> Result<Bool,U8>`
with the record above.

```rust
{
    match p {
        Some(answer) => Ok(answer.status?),
        None => Ok(fallback),
    }
}
```

The first rule selects the fallback. In the second, `?` extracts the
successful Boolean. In the third, `?` returns `Err(255)` before the outer
`Ok` is constructed. Write that returned value under `expect.ok`.

```json
[
  {"kind":"function_case","predicate":{"args":[{"none":true},true],"expect":{"ok":{"ok":true}}}},
  {"kind":"function_case","predicate":{"args":[{"some":{"record":{"count":{"none":true},"status":{"ok":false}}}},true],"expect":{"ok":{"ok":false}}}},
  {"kind":"function_case","predicate":{"args":[{"some":{"record":{"count":{"some":-2147483648},"status":{"err":255}}}},false],"expect":{"ok":{"err":255}}}}
]
```

A match must cover both constructors of its input. Bind a payload by
name or discard it with `_`. A final `_` arm can cover the remaining
constructor. The verifier checks both arms for type correctness. Only
the selected arm contributes to the outcome on a given input. Payload
names are local to their arm. After a match, each whole record or sum
used later must still be available on both paths.

For an `Option<I32>` return, `{ let answer = p?; Some(answer.count?) }`
propagates `None` from either the argument or the field. For a `Result`
return, the operand and return type must have the same error type.
An error can itself be a record. With `{ let first = a?; b?; Ok(first) }`,
if both inputs are errors, the proof compares the complete error record
from `a` to the expected value. Propagation between `Option` and `Result`
requires an explicit conversion via `match`.

On Linux x86-64 whole-value transfers can wrap or unwrap exact records,
including records with parents, arrays or static invariants. Direct reads
and record constructors use plain, copyable records with host-order
scalar or sum fields. A public case can have an empty provided contract.
Use `return` only in tail position. Match guards and mutable bindings are unsupported.

Mixed cases can call a pure function through a qualified interface in
the same package or a selected native package on Linux x86-64. For
example, expose the preceding
function as `mixed_cases::selected_try`. Give it a public case for
`Some` of the record with `count = None` and `status = Ok(false)`,
with fallback `true` and expected value `Ok(false)`. A caller with the
same signature can use that case in the first arm.

```rust
{
    match p {
        Some(item) => Ok(mixed_cases::selected_try(Some(item), fallback)?),
        None => Err(42u8),
    }
}
```

The caller can prove the same example and also return `Err(42u8)` for
`(None, false)` without a public case for that tuple on the callee.
Only a reached call needs a matching tuple. Every tag and active field
of every argument participates in equality, even if the callee ignores
a field. A missing tuple gives `UNKNOWN`. A different result on a
covered tuple refutes the caller's claim.

The verifier checks the selected implementation and public contract
before using the callee's cases. Private cases alone cannot supply a
result. Each required rule shares its proof with identical public uses.
For a direct local call the query includes the selected implementation, contract,
rule and checked query of each dependency. A certificate can replay
only after reconstructing those proofs, including transitive calls.
Forced verification rebuilds each distinct theorem once in the batch.
An unproved provider blocks the dependent proof. Cycles are rejected.

For an imported call, retain the qualified interface and its public
contract with `put_import` and `put_interface`. A mixed caller can use
a case-only public contract. The provider may have an empty provided
contract. Both packages must agree on the signature, structure identities
and exact layouts, including records nested in `Option` and `Result`.
For example, a public interface can accept
`Option<StructureByName<gauge.Sample>>`. Its implementation uses the
concrete record pin. The caller must retain the matching declaration
and layout so the verifier can type-check case values independently.

On Linux x86-64, `build_package` links mixed calls to the structural
sum implementation selected by the caller's import and target. It checks
the public interface, contract, signature and record layouts before
emitting the call. The same body can nest local and imported calls.
The native build records the selected provider in its build inputs.
After changing the import, rebuild the caller even if its case certificate
replays. A build with stale `expected_build_inputs` is rejected.

Suppose `measure::read` accepts an optional record with an integer
field named `reading`. Its public cases promise `Ok(12)` for
`Some({reading: 12})` and `Err(42)` for `None`. A second package can
prove both outcomes for `{ Ok(measure::read(p)?) }`. Switching from
a provider that reads the field to one that returns 12 for every
`Some` preserves these two promises.

A new public contract can add a proved case for `Some({reading: 11})`.
A caller that updates only its import still gets `UNKNOWN` for that
input. To use the new guarantee, update the retained interface and
its contract too. The verifier checks every selected public case and
requires the same outcome for each input in the caller's contract.
Dropping the `None` case breaks compatibility even if the new body
still returns `Err(42)` for that input.

Each chosen tag is part of the proof, even for zero-valued payloads.
Only the selected alternative supplies fields and requires its record
invariants. A record does not reset the eight-constructor budget of a
case literal. Inside a record value, a single-key object named `some`,
`none`, `ok` or `err` denotes a constructor. Use a flat path such as
`child.ok` for an ordinary nested field with that name.

Exact layouts of sum fields use a 32-bit discriminant and an aligned
payload union, following the declaration enum convention. The case
proof uses logical fields. For host-order sum fields in exact Linux
x86-64 records the native Rust library exposes `LlmlangTaggedOption`
and `LlmlangTaggedResult`. Their tags are zero for `None` and `Err`,
one for `Some` and `Ok`. Generated code checks size, alignment and field
offsets. The compiler converts these fields to ordinary sum values when
reading them and back when constructing records. Function arguments
and results outside record storage keep their ordinary Rust sum types.
This support does not extend the C ABI.

Inside scalar bodies, local arrays of 1 to 256 Boolean or integer elements
support reads and updates with a `USize` index. The proof checks bounds on
the path that accesses the array and tracks the selected element through
conditional updates.

Duplicate tuples are invalid. A rule participates
in contract identity. Its meaning is checked separately at every provided,
public and caller-required use. Existing exact direct-call pin restrictions
still apply. A selected package provider must retain and prove the cases on
which the importing interface depends. For ordinary synchronous scalars
the dependency check verifies each provided and public case against the
selected implementation, even if the two roles share a proof. The caller
may use only the cases visible in its pinned requirement. Two interfaces
bound to one implementation can therefore support different caller proofs.
Feature and scheduling limits still apply independently to the selected
closure. A proved value supplies no permission to use a restricted feature.

Call `verify_workspace` normally. The verifier derives a closed formula from
typed scalar IR and checks the negated goal with Z3. A separate exact-integer
reduction checks the closed formula. The proof covers both preconditions,
checked arithmetic, guarded paths and the full tagged outcome. This route
does not run or interpret the subject. Ordinary conformance and refinement
checks still apply. Calls use pinned guarantees only for matching arguments.
A declaration cannot prove itself. Multiple roles can reuse a proof within
a verification batch. Imported run history alone never establishes a case.

Successful proofs can carry a portable `llmlang-function-case/v1`
certificate in `verification_runs`. The payload contains the query identity,
the digest of the negated SMT query and an ordered trace of typed values
for the closed formula. The final byte records that the negation is false.
For a certificate of 10,000 bytes or more, the
[writer policy](../adr/029-caller-scoped-verification-obligations.md#optional-inline-certificate)
requires the available solver and generation CPU times for this run to
sum to more than 600,000 nanoseconds per byte. Without those measurements
the writer omits a large certificate. During ordinary verification the
server rebuilds the current formula and checks the entire trace against its
own exact arithmetic. A match sets `certificate_replayed` and skips the
outcome solver search. The specification diagnostic is separate. A missing,
changed or unsupported certificate falls back to proof search. Caller
conclusions still require the selected providers to pass verification.

When an import version changes, the dependency check verifies the
new binding and its implementation against the public contract. The
caller's case query uses the retained interface and its promises. It
does not include the selected provider version or implementation.
The verifier can recheck a caller certificate from the base publication
or the previous verified workspace revision even after a pin edit
clears the active run history. It records a new attempt under the
current selection. A failed provider check blocks the caller before
certificate reuse.

Compare the selected `impl_hash` and `verification_context_hash` in
`dependency_upgrade.checks` with `query_hash`, `dependencies` and
`certificate_replayed` in `report.report.function_cases`. A compatible
replacement changes the selection evidence while preserving the
caller query and certificate. A changed required interface or a different
case tuple requires checking a new query.

For a read-only scalar check, add these fields to `verify_workspace` along
with the workspace ID and revision.

```json
{"force_verify":{"scalar_contracts":true},"skip_update":true,"run_process_cases":false}
```

This mode regenerates scalar obligations and runs a direct Boogie batch
and fresh case queries. Other proof routes retain their usual reuse policy.
`fresh_obligations` identifies checked local scalar bodies and case uses.
An empty selection fails. Pending process cases remain `NOT_RUN` and keep
the overall publication gate closed. To refresh stored evidence for
specific cases, use `force_verify.obligation_hashes` with only their current
obligation IDs. Omit `skip_update` to append new attempts. This operation
does not certify pending process cases.

Inspect `report.report.function_cases`. Each row identifies the implementation,
role, contract, rule and outcome. `VERIFIED` means the goal was established.
`REFUTED` indicates an excluded input, a conflicting expectation or a proved
mismatch. `UNKNOWN` leaves a goal unresolved. Only verified cases can pass
publication. The separate `specification` diagnostic, when present, reports
whether ordinary clauses alone determine the expected outcome (`UNIQUE`),
allow alternatives (`AMBIGUOUS`), exclude it (`CONFLICT`) or give no verdict
(`UNKNOWN`). The verifier records separate obligations and runs for each use.

The scalar proof covers pure acyclic scalar calls, integer and Boolean
expressions, scalar assignments, local array operations, conditionals,
checked conversions and explicit failures. It excludes external state
and effects. A caller may need a matching example or a stronger postcondition
when the current summary cannot establish a unique outcome. Unsupported
constructs and exhausted proof budgets cannot authorize publication.

### Verify executable contracts

Open a workspace for the imported program. Call `verify_workspace` with
its ID and exact revision. If it declares process cases, pass
`run_process_cases: true` to compile the workspace revision and run the
cases on Linux x86-64. This runs candidate code with the server user's
permissions. Each invocation uses a temporary working directory, an
empty environment, and a time and output limit. It leaves the package
directory untouched.

The report gives the exact implementation, contract, rule and requirement
IDs for each case and lists the observed exit status, stdout and stderr.
A failed case appears in `failures` with its source and contract. When
execution is omitted, the report lists the cases and their pending status.
The report keeps `formal_status` and `process_status` independently.
`TESTED` and `VERIFIED_AND_TESTED` mean the process cases passed with
formal status `NO_OBLIGATIONS` or `VERIFIED`, respectively.
`TESTED_WITH_ASSUMPTIONS` and `PARTIALLY_VERIFIED_AND_TESTED` mean
the process cases passed with registered native assumptions still open.
The latter also records that the independent formal checks passed.
`commit_workspace` takes the same flag and rechecks the exact revision
before publication.

### Build an existing native program

Use the [conformance server](#author-a-unified-profile-package) on Linux
x86-64. To run [Hello World](../examples/0001-hello-world/README.md),
call `import_package` with the absolute path of each directory in order.
Import `builtin`, `syscalls` and `stdlib` from `draft/packages`, followed
by `draft/examples/0001-hello-world`.

Call `build_package` with `package_name: "0001-hello-world"` and
`target: "linux-x86_64"`. Pass the example's returned `version_hash`
and `imports` as `expected_version_hash` and `expected_imports`.
Run the executable at the returned `artifact` path.

An executable resolves `<package>.main` through the selected bindings.
The supported entry signatures are `main() -> ExitStatus` and
`main(args: LaunchArgs) -> ExitStatus`. `LaunchArgs` excludes the program
name and preserves each Unix argument's bytes.

[Syscall echo](../examples/0004-syscall-echo/README.md) has no package
imports. Build it with `artifact_kind: "c_shared"`. The
[syscall example driver](../../tools/bootstrap/check_syscall_examples.py)
compiles the package's `linux_main.c` with the returned `header`, links the
shared library and tests the executable at O0 and O3.

Build and import without a policy return `verification_status: "unchecked"`. Open a
workspace by package name and call `verify_workspace` for a fresh report.

### Recover from a conflict or interrupted request

- After a lost `apply_change_set` response, retry with the same workspace, expected revision, key, and operations. The server returns the saved receipt when the original request was applied. Reusing a key for different input produces `Conflict`.
- On `StaleRevision` or an object precondition conflict, inspect the current workspace and affected objects, reconcile the changes, and send the revised batch with a new key. A rejected batch leaves the workspace revision unchanged.
- On `MissingDependency`, import the required binding version and its transitive dependencies. On a verification failure, inspect the preview report and revise the contract or implementation according to the intended behavior. Check the Boogie and Z3 paths if the report indicates a tool error.
- After an interrupted commit with `file` or `sqlite`, restart with the same store and directory. The server recovers pending publication on startup. Inspect the committed workspace and open the current package by `package_name` for further edits. Historical profiles use `snapshot_id`.

Build the [default server](#build-and-connect) and the separate
[conformance server](#author-a-unified-profile-package). Run the tests
from the repository root with `BOOGIE` and `Z3` available. The tests cover
scalar editing, verification, publication and reload. They use the
conformance binary to import, build and run the unified examples.

```sh
server=draft/build/server/target/debug/llmlang-server
conformance=draft/build/server/target/conformance/debug/llmlang-server
python3 -B draft/build/server/tests/mcp_e2e.py "$server" --conformance "$conformance"
python3 -B draft/build/server/tests/native_build_e2e.py "$server" --conformance "$conformance"
```

[End-to-end client and fixtures](../build/server/tests/mcp_e2e.py)
