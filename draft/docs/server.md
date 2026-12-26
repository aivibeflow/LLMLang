# LLMLang Server over MCP

The Linux MVP edits, verifies, publishes, imports, and builds LLMLang packages over MCP Streamable HTTP. It supports language versions `0.1.0.0.0`, `0.2.1.0.0` with native `F64`, `0.3.2.0.0` with native `F32` and `F64`, `0.4.3.0.0` with software `F16` and FP8, `0.4.4.0.0` with the FP8 type names `F8E4M3FN` and `F8E5M2`, `0.5.5.0.0` with x87 `F80`, `1.5.6.0.0` with canonical unsigned names `U8`, `U16`, `U32`, and `U64`, `1.5.7.0.0` with fixed-width SIMD, and `2.5.8.1.1` with callable effects (`async` and `effects(suspends)`). The server validates structured changes against the semantic graph, verifies a specific workspace revision, and registers immutable snapshots on native package import. The build target is `linux-x86_64`. [Server README](../build/server/README.md) · [MVP requirements](../adr/031-llmlang-server-mcp-package-authoring.md)

## Build and connect

Use Linux x86-64, Rust 1.85.1 or newer with Cargo, a C compiler and a native linker, Boogie with its .NET runtime, and Z3. Python 3.10 or newer is used by the bundled MCP client, the MCP supervisor, and the repository test clients. The server CI workflow uses Python 3.12, Boogie 3.5.5 on .NET 8, and Z3 4.13.3. The Boogie and Z3 executables are required for scalar verification. The native package backend compiles with `rustc`. [Server CI](../../.github/workflows/llmlang-server.yml)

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

### Check the connection from a terminal

Start the daemon separately, then run the bundled client in a terminal
with the same `LLMLANG_MCP_TOKEN`.

```sh
url=http://127.0.0.1:8765/mcp
python3 draft/build/server/mcp_client.py initialize --url "$url"
python3 draft/build/server/mcp_client.py tools/list --url "$url"
python3 draft/build/server/mcp_client.py resources/templates/list --url "$url"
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

Start with [the bootstrap guide](bootstrap.md). The initialize response points
to `llmlang://doc/bootstrap.md`, and `llmlang://doc/index.md` lists the bundled
documents. Request each page by URI using `resources/read`.

```json
{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"llmlang://doc/bootstrap.md"}}
```

Read the Markdown directly from `result.contents[0].text`. Documentation
resources use `text/markdown`, and workspace and package resources use
`application/json`.

## Upgrade through MCP

The Python upgrade supervisor is a stdio MCP endpoint backed by the shared
daemon for its `--state-dir`. It migrates historical JSON state between releases,
keeps its MCP connection open during the upgrade, and coordinates with
every other client of the same daemon. The supervisor manages the daemon
through the bundled client's daemon manager: it reuses the live endpoint
discovered through the endpoint file or starts a detached daemon, and it
uses the file store. The upgrade journal and `--migrate-vN-copy` tooling
are defined on historical JSON catalogs. An upgrade to another release
refuses `state.pb` or `pending.pb`, even for a same-format transition,
until a unified route is released. Selecting the running release remains
a no-op. Several supervisors and HTTP bridges can serve
one daemon at the same time.

The supervisor serves daemon-capable initial releases only: a release
whose daemon publishes the endpoint file and shares it through the bundled
daemon manager. Older releases whose catalogs still use state formats 6
through 11 do not satisfy this contract. Convert their catalogs offline
with `--migrate-vN-copy` on a private copy ([offline state
conversion](#offline-state-conversion)), place the converted directory at
the state path, and hand the converted state to the supervisor under the
current release. The supervisor refuses to adopt a live daemon whose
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
  "initial_version": "v11",
  "releases": {
    "v11": {"binary": "/opt/llmlang/v11/llmlang-server", "state_format": 11},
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
includes `backup_path`. During state conversion it also reports the snapshot ID
used for the smoke build when a buildable snapshot was available. Binding versions and version-based
dependency pins are preserved. Imported external directories stay at their
existing paths. Managed packages under `--state-dir` receive new dumps
and indexes.

During the dance the supervisor serializes against every other manager
through an exclusive flock on `.<state-dir-name>.upgrade/upgrade.lock`
next to the state directory, marks
the operation pending in the adjacent upgrade journal, stops the shared
daemon, migrates a copy of the catalog, checks the new server through MCP,
and activates it at the same `--state-dir` path. If any step fails, it
stops any daemon the dance started, restores the previous directory and
release, and restarts their daemon. A supervisor restart recovers an
interrupted switch from the journal the same way. The retained backup
contains the previous state and its verification history. A format
migration route is refused with `UnsavedWork` when any workspace of the
daemon — including workspaces opened by clients that never connected
through this supervisor — is edited but uncommitted. Historical same-format routes
copy the catalog verbatim, so open workspaces survive them by construction
and are not refused.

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

### Offline state conversion

The current release converts an offline copy of a state directory from
formats 6 through 11 to format 12 with
`llmlang-server --state-store json --state-dir PATH --migrate-vN-copy`.
Format 12 rewrites legacy dependency pins to their selected binding
versions. It preserves binding scopes and adds empty function target
columns for formats earlier than v10. Migration from v9 gives the Linux
syscall implementations and the raw syscall primitive Linux x86-64 scopes.
Format 11 writes textual package hashes as 64 lowercase hex digits.
Conversion updates references and dependency pins, rebuilds managed
packages, and invalidates old verification evidence. The command prints
the new snapshot IDs as JSON; update exact snapshot references from that
map.

For v9 catalogs with the retired `UI8`, `UI16`, `UI32`, or `UI64`
spellings, conversion converts the affected packages and their dependency
components to language version `1.5.6.0.0`. It updates stored source and
signatures, regenerates affected identities and call obligations, and
preserves verification evidence for the original identities in the backup.
Converted sources are validated against the current native profile before
activation.

Conversion recognizes the exact v8 and v9 `0010-balance-transfer`
implementations by their archived identities and source digests. The
converted entry point checks decimal arithmetic before computing it and
writes the same ASCII report through the Linux byte-write boundary. A
short write advances the slice, `EINTR` retries it, a negative result
returns its positive errno, and zero progress returns `EIO`.
The upgrade regression runs the original and converted executables and
compares exit status, stdout, and stderr for successful transfers,
insufficient funds, destination and parse overflow, and malformed input.

### Package migration support

Check the source and destination against the project's release records
before choosing a procedure. LLMLang supports package migration only
between released versions under [ADR-079](../adr/079-release-only-package-migration.md).
The supervisor's local `releases.json` selects server binaries. It does
not designate package releases. State recovery and package support
are separate.

For an older development snapshot, do not depend on rebuilding the old
toolchain or on a migration command. For a small format change, the
agent updates the active package in the current checkout, regenerates
dependent packages and exact pins, rechecks proofs and runs the current
build and tests. Leave the original unchanged. If a link, contract or
ABI choice is ambiguous, report it before publishing.

### Unified-profile migration of an offline copy

First check the [package support rule](#package-migration-support).
The [offline converter](../src/server/migration.rs) operates on a private
file-store copy. It checks the selected publications and their providers.
It cannot establish release status. A successful fixture run is development
evidence only. The [migration design](../adr/implementation-073-075-migration-algorithm.md)
describes the conversion rules and the remaining limits.

#### A safe migration procedure for agents

Use the project's release records to identify both package revisions,
formats and the applicable transition. A binding label, language edition,
commit or VersionHash alone cannot establish release status.

| Source | Destination | Procedure |
| --- | --- | --- |
| Released | Released | Verify both releases, the source snapshots and the exact provider closure before using the applicable release procedure below. |
| Released | Development | Regenerate active inputs for the current toolchain. |
| Development | Released | Prepare and validate the active inputs for release with the current tools. |
| Development | Development | Update the current checkout directly. |

Treat an endpoint without release evidence as unreleased. For any of the
last three cases, skip the migration command. For a small,
semantics-preserving change, regenerate the affected packages, consumers,
fixtures and examples from their authoritative inputs in the same change.
Recompute identities, exact pins and indexes. Recheck contracts and proof
applicability, then build and test using the current toolchain. Preserve
originals and report the changed packages, commands and results. If a
provider, type, ABI, default or contract would require a guess, stop that
conversion and report the ambiguity. Do not build an old development
revision or introduce a compatibility path for it.

For a **verified release pair** whose procedure uses this converter,
work through these steps before publishing anything.

1. Record both releases, source Snapshot IDs, labels, pins, target ABI
   and verification evidence. Check each transitive provider. Keep a
   consistent, untouched backup of the source state and package tree.
2. Make a separate offline copy with owner-only permissions (mode `0700`).
   Check the [prerequisites](#commands) and prepare the scoped
   [evidence document](#the-evidence-document).
3. Run the command on that copy. Save its JSON report and the
   [identity mapping](#the-identity-mapping). On any error, follow
   [recovery](#rollback-interruption-and-recovery) before retrying.
4. [Verify the destination](#verify-the-destination) on the copy, including
   the exact dependency closure, proofs, builds and tests. Retain the
   backup until the destination passes the release checks.

#### Commands

Use the server binary for the selected destination. The example assumes
a build at the path shown in [Build and connect](#build-and-connect).
Replace the paths and the example scope with the verified release inputs.

```sh
draft/build/server/target/debug/llmlang-server \
  --state-store file --state-dir /path/to/offline-copy \
  --migrate-unified-copy --migration-scope 'consumer@1' \
  --migration-evidence /path/to/evidence.json
```

- `--migrate-unified-copy` takes the exclusive state lock, works without a
  daemon and exits. Use the file store with historical `state.json` or
  current `state.pb` and its saved packages. A SQLite store, a pending commit
  (`pending.pb`, `pending.json` or `pending-package`) or an in-use directory blocks
  the run. [Offline state conversion](#offline-state-conversion) is a
  separate operation.
- `--migration-scope` selects comma-separated `name@label` pairs without
  spaces and includes their historical providers. Omitting it selects
  **all** historical publications with a binding label, including ones
  that can fail preflight. The converter admits only edition `2.5.8.1.1`.
  It refuses a dependency cycle, an ambiguous or missing dependency, a
  missing exact version mapping or an unsupported cross-edition provider.
- `--migration-evidence` supplies the witnesses required by the entire
  scope. Omit it only when no foreign ABI or system linkage needs evidence.
- Set up the [verification tools](toolchain-environment.md) before the
  run. Scalar proofs require Boogie, its .NET runtime and Z3. Set
  `BOOGIE` and `Z3` if the executables are outside `PATH`.

The command returns a nonzero exit status and a diagnostic on failure.
On success it prints a JSON report. The following example shows one
historical snapshot and its newly converted output.

```json
{"converted":["example"],"reused":[],"publications":{"<historical id>":{"package":"example","version_hash":"<VersionHash>","imports":{}}}}
```

`converted` and `reused` list package names. `publications` maps each
historical ID to the resulting name, version and import pins. A run can replace the
previous unified publication of the same name. Two historical labels can
share one identical output. Distinct outputs for one name abort the run.

#### The evidence document

The CLI reads compact canonical JSON with sorted object keys and at most
one trailing newline. Both arrays are required, even when empty. Within
each array use unique records in ascending key order. The example shows
the shape for a Linux system library with a foreign declaration. Replace
the placeholders with the actual witnesses, source digests and import hash.

```json
{"abi_proofs":[{"abi":"linux-x86_64-sysv","calling_convention":"C","source_digest":"<64 hex digits>","witness":"<source for the ABI>"}],"kind":"llmlang-unified-migration-evidence/v1","system_linkages":[{"import_hash":"<64 hex digits>","linkage":"shared","source_digest":"<64 hex digits>","witness":"<source for the linkage>"}]}
```

- Supply one `abi_proofs` record per foreign ABI, keyed by `abi`
  (`linux-x86_64-sysv` or `macos-aarch64-c`). This includes declarations
  backed by static archives. The converter requires both a witness and a
  successful check of the signature, target scope and recorded ABI rules
  before emitting `callingConvention` equal to `C`.
- Supply one `system_linkages` record per `system_library` provider, keyed
  by the V17 `import_hash` or the materialized V15 inline `c_import`
  provider identity. `shared` selects `shared_library_only` and `static`
  selects `static_library_only`. A `static_archive` already fixes the
  policy and rejects a linkage witness.
- Check each witness against the target SDK or provider and record the
  digest of its source. The converter checks record shape, digest syntax
  and scope membership. It does not retrieve the source. Missing required
  evidence, out-of-scope records and incompatible ABI classifications
  abort the run. No fallback policy is inferred.

#### Reviewed Darwin declaration migration

The [size roster runner](../../tools/bootstrap/regenerate_size_roster.py)
supplies the [reviewed evidence](../../tools/bootstrap/darwin_io_0_3_0_evidence.json)
only for a scope containing the exact shipped `darwin_io@0.3.0` snapshot.
It checks the evidence bytes, both source digests, snapshot, import hash
and provider row before invoking the offline CLI. The owner decision for
this slot selects `System:shared_library_only` on `macos-aarch64-c`.
The ABI witness supports declaration conversion only. SDK resolution and
native execution still need Darwin evidence.

From the repository root, run the historical scopes on disposable File
copies and write the admitted packages, mappings and refusal ledger to
a new directory.

```sh
python3 -B tools/bootstrap/regenerate_size_roster.py \
  draft/build/server/target/debug/llmlang-server /tmp/size-migration --migration-only
```

An unknown scope, changed evidence or changed provenance needs review.
The generic migration CLI continues to require explicit witnesses.

#### Worked examples

The dependency-chain fixture converts `fixture_builtin@1`, then
`fixture_provider@1`, then `fixture_consumer@1`. The consumer's two
`IMPORTS.native_package` rows use the exact VersionHashes of the converted
providers. The provider's `support` archive maps to `static_library_only`.
The historical snapshots keep their original IDs, labels and files.

A V15 inline C declaration with a static archive and a matching ABI
witness can produce the following canonical function body. The signature,
provided contract and target scope remain attached to the function row.

```json
{"encoding_version":1,"foreign":{"callingConvention":"C","library":"support","symbol":"read","type":"static_library_only"}}
```

A row that combines a foreign body and an inline import is ambiguous.
Other refusals include conflicting target signatures for an interface,
an unsupported legacy structure layout and a direct call pin to an
implementation outside the package's own publication.

#### The identity mapping

The swap installs the Protobuf mapping `migration-mapping.pb` alongside
`state.pb`. The following projection shows its top-level fields.

```json
{"algorithm":"llmlang-unified-migration/v3","evidence_digest":"<Hash>","kind":"llmlang-unified-migration-mapping/v2","packages":[]}
```

`packages` has one record per converted source snapshot, providers first.
Separate source records preserve the provenance of identical outputs.
An empty dependency closure leaves the state files and any prior mapping
unchanged.

| Fields | Meaning |
| --- | --- |
| `package`, `language_version`, `historical_profile` | Package name, edition and source table profile |
| `old_snapshot_id` | Historical source identity |
| `import_pins` | Exact slot key to selected version or null |
| `derived_calls` | Sorted call obligation keys before fresh verification |
| `old_version_label`, `old_version_hash`, `old_binding_hash`, `new_version_hash` | Historical replay metadata and the VersionHash computed from the converted selection |
| `package_path`, `unchanged_tables` | Current destination `packages/<name>/@unified` and tables with preserved identities |
| `row_keys.preserved` | Sorted storage keys by copied table. Each key and the complete row under it are identical in the source and output. |
| `row_keys.restamped` | Historical storage key to unified storage key, grouped by `bindings`, `exports` and `structure_bindings` |
| `row_keys.inline_imports` | Old function ImplHash to the materialized provider hash used as `imports[].old_key` for an inline C declaration |
| `row_keys.discarded` | Sorted historical obligation and run keys by table. The verifier derives new evidence separately. |
| `imports[]` | Old and new keys, the exact version for package imports and the source of each pin or linkage decision |
| `functions[]` | Old and new ImplHash and new BodyHash. Foreign records add `symbol`, `library`, `type`, `abi_proof`, `foreign_effect` and `foreign_abi`. |
| `interfaces[]` | Old and new InterfaceHash and the one `function_signature_hash` shared by all target bindings |
| `bindings[]` | `old_interface_hash`, `interface_hash`, `arch`, `os`, `old_impl_hash` and `new_impl_hash` |
| `entry_point` | Old and new ImplHash when present |

Start with `old_snapshot_id`, table and storage key. Look up an export
in `row_keys.restamped.exports` to get its exact new key, including both
the new version and the new interface. Common target rows retain every
source key. Empty tables have no entry in the corresponding group.
Inspect fresh evidence by `package_name` and compare the selected version
and pins with the mapping. Historical certificates
never establish that a converted function satisfies its contract.

Leave the mapping untouched. A repeat run checks the package name,
VersionHash, import pins and derived call keys against the prior record.
It recomputes the row mappings and compares the entire record. A mismatch
aborts the run. Archive each report and mapping separately.

#### Verify the destination

The converter discards historical verification runs and obligations,
derives new obligations and invokes the verification backend before
admitting the verified publication. A missing required verifier, a
counterexample or an unverified mandatory obligation stops publication.
Only registered primitive wrappers can receive `ASSUMED` for their exact
body-conformance obligations. The `builtin` fixture records four such
assumptions. They are not proofs. The converter can reuse current run
records only after a fresh check matches the obligations, statuses,
toolchain digests and certificates and the restored records reproduce
the current publication exactly.

After success, check the following on the isolated copy.

1. Compare every source ID and exact provider pin with the report and
   mapping. Confirm that historical files and IDs are unchanged.
2. Open the copy with the destination server using `--state-store file`
   and the copy's `--state-dir`. Call `inspect_spg` with each new
   `package_name`. The catalog also lists publications without a label.
   Check `imports`, `functions`, `interfaces`, `bindings`, `versions`,
   `verification_obligations` and `verification_runs` against the mapping
   and the expected verification results.
3. Build and test the affected packages and consumers with the destination
   toolchain. Compare resolved providers with the exact pins and verify
   the applicability of the proof and build evidence. If the destination
   lacks the required support, stop before publication. The development
   [conformance build](#author-a-unified-profile-package) exercises the
   profile without enabling production use.

#### Rollback, interruption and recovery

Before the swap the converter reloads the staged packages, checks their
identities and verifies the state and preserved historical files. It syncs
staged files and directories before writing and syncing
`migration-journal.pb`. It then moves `packages` to `packages.previous`
and installs the staged `packages`, `state.pb` and `migration-mapping.pb`
in that order. Retire the old `state.json` on this offline copy only.
Both normal completion and recovery remove the backup and
staging trees and sync the state directory before removing the journal.

- **Preflight, proof or staging refusal.** The previous catalog remains
  in place. Compare it with the backup and resolve the reported problem
  before retrying. Preserve any mapping from a previous successful run.
- **Interrupted swap.** An I/O error can occur after installation begins.
  Keep the copy offline and preserve the journal, staging tree and
  `packages.previous`. The command attempts recovery on a rename error.
  If a journal remains, normal daemon startup refuses the copy. Repeating
  the same migration command replays the journal before opening the state.
- **Replay.** With `packages.previous` present the server checks artifact
  digests and completes outstanding renames. Without it the server clears
  remaining staging and journal files. This can occur before the first
  rename or after backup cleanup. Check the installed identities after
  recovery. If replay fails, preserve the recovery inputs for diagnosis
  and start again from the untouched backup.
- **Undo a completed run.** Set aside the converted copy and restore a
  fresh copy of the complete backup. A mapping cannot restore the prior
  unified publication by itself.

#### Reproduce the migration tests

Run the [migration tests](../src/server/migration/tests.rs) from the
repository root with the [toolchain environment](toolchain-environment.md).
The native resolver fixture also needs `cc` and `ar`. List the current
cases and run the ordinary suite with the same Rust version as CI.

```sh
manifest=draft/build/server/Cargo.toml
cargo +1.85.1 test --locked --manifest-path "$manifest" --lib -- --list migration::tests::
cargo +1.85.1 test --locked --manifest-path "$manifest" --lib -- migration::tests::
```

The ordinary suite skips two cases that need Boogie and Z3. The
[Linux workflow](../../.github/workflows/llmlang-linux-syscalls.yml)
and [solver workflow](../../.github/workflows/llmlang-solver-verification.yml)
run the proof and counterexample case. Run both cases locally and check
that both names appear with `ok`. An exact filter can exit successfully
without matching a test.

```sh
case_name=migration::tests::migration_records_a_proved_call_and_refuses_a_counterexample
determinism=migration::tests::verified_migrations_in_separate_processes_preserve_deterministic_outputs
cargo +1.85.1 test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  --ignored --exact --format pretty --color never "$case_name" "$determinism"
```

The determinism case runs the same executable in two processes with
separate state, working and cache directories. It compares all sixteen
non-run dumps and indexes, the converted program, the full mapping,
and the sorted obligation, verdict and certificate triples. Each run
keeps its real timestamp. Check the recorded run identities and derive
the call obligations before adding body obligations and runs.

| Behavior | Representative ordinary cases |
| --- | --- |
| Dependency pins, original identities and one live output | `migrates_the_dependency_chain_and_preserves_historical_identities`, `a_migration_replaces_only_the_prior_live_publication`, `distinct_contents_of_one_package_refuse_the_second_output` |
| Function and interface identities | `equal_body_inputs_produce_byte_identical_conversions`, `historical_interfaces_require_one_prototype_across_targets` |
| Object provenance | `mapping_traces_preserved_and_restamped_rows_by_their_storage_keys`, `restamped_structure_key_requires_the_same_profile_and_type` |
| Foreign evidence and contracts | `v15_inline_c_import_maps_the_witness_policy_and_converts_its_recorded_abi`, `a_foreign_ownership_effect_migrates_with_its_recorded_rules`, `the_shipped_darwin_io_converts_with_its_foreign_contract_rules` |
| Verification boundaries | `the_shipped_builtin_records_exact_primitive_assumptions`, `unavailable_verifier_aborts_the_whole_run` |
| Unchanged state on refusal | `failed_reproducibility_and_destination_checks_leave_the_catalog_intact`, `staged_mismatch_and_interrupted_swap_preserve_recovery_inputs` |
| Recovery after interruption | `offline_migration_recovers_every_swap_and_cleanup_boundary`, `installed_prefix_must_match_before_replaying_the_staged_suffix`, `an_interrupted_run_replays_its_journal`, `an_interrupted_swap_rolls_forward` |

These fixtures exercise the converter in the current checkout. Release
qualification still requires both designated releases and their exact inputs.

## Tools and resources

For a raw client, invoke tools with `tools/call`. This request creates an empty package and opens a workspace at revision 0.

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_package","arguments":{"name":"answer","language_version":"0.1.0.0.0"}}}
```

Use `tools/list` to read each tool's `inputSchema` and `outputSchema`.
Check `result.isError` before reading the payload.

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
| `create_package` | `name`, `language_version` | Create a package and open an empty workspace. The [conformance build](#author-a-unified-profile-package) additionally accepts `unified` on edition `2.5.8.1.1`. |
| `import_package` | `path`, optional `expected_current` | Load and validate a package. Supply the current version hash and complete import map when replacing a unified publication. |
| `open_workspace` | `package_name` or historical `snapshot_id` | Open an isolated working revision from the selected package. |
| `inspect_workspace` | `workspace_id` | Read the revision, binding version, manifest, exports, and entry point. |
| `inspect_spg` | Optional `package_name`, historical `snapshot_id` or `workspace_id`, plus `mode`, `table` and `key` | List publications or inspect SPG tables and calls in one scope. |
| `apply_change_set` | `workspace_id`, `expected_revision`, `idempotency_key`, `operations` | Resolve the batch and derive call compatibility obligations. Validate the complete candidate SPG before advancing the workspace revision. Returns the new revision, local-to-canonical identity mappings, affected function identities, and non-blocking `diagnostics` — currently `DuplicateFunctionBody` recommendations for staged duplicate bodies, with candidate hashes and a compatibility status (`proven`, `incompatible`, or `not_checked`) established from immutable identities only; they never reject the change set and require no waiver. On a unified candidate the same operations author unified IMPORTS rows (`put_import`, `remove_import`) and generate canonical named text and a separate semantic AST projection from braced `put_function` bodies. |
| `verify_workspace` | `workspace_id`, `expected_revision`; optional `run_process_cases` | Verify the exact open revision. The outer `report` has `ok` and a nested verifier `report` with proof, native assumption and process evidence. When the report produces package rows, `run_ids` lists their keys. Unified verification checks publication membership and dependency compatibility. Its response includes `publication_projection`, `dependency_upgrade` and `changed_package_pins`. |
| `commit_workspace` | `workspace_id`, `expected_revision`; optional `run_process_cases` | Recheck the exact revision. Publish the source-backed package with its verification records when it meets the evidence policy. A unified publication is content-addressed: no manual binding-version label is required, the response includes `package_name`, `version_hash` and `imports`, republishing identical content reuses the published package, and the response reports `changed_package_pins` for a unified candidate. |
| `build_package` | `package_name` or historical `snapshot_id`, `target`, optional `expected_build_inputs` for full unified replay, or individual `expected_version_hash`, `expected_imports`, `expected_dependencies` and `expected_native_resolutions` checks | Build a committed or imported package for `linux-x86_64`. Returns an `artifact` path, `verification_status`, and an `exports` map of public names to Rust symbols. Executables also return `debug_artifact`, an adjacent file with the extracted debug information. |
| `upgrade_server` | `version` and `idempotency_key`, or `operation_id` | Start or poll an approved upgrade through the MCP supervisor. |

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
rows use ProtoJSON. Unified `canonicalBody` and `selectedManifest` show
the decoded logical values. In `inline` mode, function rows include their signature as text
and typed data, their provided contract with rules, and their
verification obligations with recorded runs. For unified foreign declarations,
`foreign_source` contains the named `signature`, printed `canonical_body`,
`provided_contract` hash, `arch` and `os`. Add `"op": "put_function"` and a
local `id` to replay these fields with the same imports and contracts.
The inline `canonical_body` outside this object remains the semantic envelope.

Pass `table` to narrow the
returned tables, and add `key` to select one row. The call graph follows
exact call compatibility obligations from each function in the selected
package or workspace through reachable callees in pinned dependencies.
Each node carries its package's load level. Packages with no dependencies
are at level 0. A dependent package is one level above its deepest
dependency. The webview places higher package levels above lower ones.

When inspecting a unified publication, full raw and function reads check
the live package against the loaded catalog. Inline and record graph
reads also check resolved publications. A changed spelling can retain
both BodyHash and ImplHash. The server rejects a different stored row
even in that case. Workspace diagnostics remain available for incomplete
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

### Author a unified-profile package

This section describes the **conformance build**. The production server
keeps unified creation, editing, import, commit and build disabled until
the first edition passes AG-3. It returns `UnsupportedProfile` for these
requests. The library reader and offline-copy rehearsal remain available.
Historical workspaces keep their existing admission rules.

Build an isolated qualification binary with the following command.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance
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
`static_library_first`; the row's own type is its linkage policy. The
optional `version` pins the exact selected version: the provider's
content-addressed VersionHash for a `native_package` slot, or the stored
native-library version for the native-library types. Historical candidates
keep their provider-shaped `put_import` row, and a unified candidate rejects
that shape.

```json
{"op":"put_import","library":"org.pkg.io","type":"native_package","version":"<provider VersionHash>"}
```

Author functions with `put_function` and a braced scalar source body. The
server lowers the body into the canonical AST and stores only the resolved
AST, so the qualified spelling is never kept as source text. A qualified
package call such as `unified_provider::value()` resolves against the candidate's declared
`native_package` slots: an unknown spelling, an undeclared slot, or an
ambiguous requirement fails the change set, and provider versions stay
outside the function identity. Declare a native-library foreign function
with the canonical foreign body
`{"foreign":{"library":"m","type":"static_library_first","symbol":"sqrt","callingConvention":"C"}}`;
the declaration resolves its exact `(library, type)` IMPORTS row, and
`c_import` is not available on a unified candidate.

Declare the prototype of a unified interface with `put_interface`. Supply
exactly one of `signature` or `function_signature_hash`. The latter selects
a staged signature. Two interfaces may share their public contract and
declare different prototypes. Each binding must match its own prototype.

Use `put_static_variable` with `id`, `name`, `structure` and
`canonical_initializer` to select an owner-bound static declaration.
First author the pure function with `put_function`. Use
`call("implementation_hash", "required_contract_hash")` with full pins
and no value arguments in the declaration. The current constructor
path requires a Linux x86-64 layout and type and one closed copyable
record result. Use the empty function contract or, for a fixed integer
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
The [recovery example](../reports/static-typed-replay.md) checks each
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
selects exact name and ContentHash pairs. The conformance server keeps
one live version per package. Preserve previous publications separately
for exact replay. Runtime writes never update a declaration.

A unified publication occupies one live directory at
`packages/<name>/@unified`. Its authoritative files are `package.pb`,
`manifest.pb`, the Protobuf/LZ4 table dumps and `<table>.index.pb` for
each table. The AST and selected manifest are nested messages. Use the
separate text export or `inspect_spg` to read them as JSON. A normal
unified commit or migration writes no JSON files.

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

For unified package calls, `dependency_upgrade.providers` maps each
direct and transitive provider name to its `version_hash` and `imports`.
The server checks each call site against the selected binding on every
applicable registered target. Its `checks` and `failures` identify the
caller, target, required interface and contract, candidate revision and
implementation. Compare `previous_version` and `previous_imports` with
`candidate_version` and `candidate_imports` where available.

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
`verification_context_hash`, `refinement_proof`, `implementation_proof`
and any `assumptions`.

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
`expected_build_inputs`. The server resolves the inputs again and
compares the complete object before compiling. A mismatch blocks replay
with `MissingDependency`.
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
| `generated_source_sha256` | SHA-256 of the generated native source alone. |
| `artifact_kind`, `runtime_profile`, `optimize` | `native` or `c_shared`, `auto` or `independent`, and a Boolean optimization flag. |
| `pinned_heavy_loop`, `pinned_heavy_quantum_ns`, `pinned_heavy_policy` | Effective loop export, integer quantum in nanoseconds and scheduling policy. Retain null values for inapplicable fields. |

Keep array order and all fields. A verification timestamp alone does
not change these inputs. See the [MCP replay test](../build/server/tests/unified_mcp_schema_e2e.py)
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
SHA-256 `identity`, `provenance`, optional version value, ABI `contract`
and any aggregate `layouts`. The `owners` map associates package names
with VersionHashes. The `impl_hash` and `assumed_contract_hash` identify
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
path to either script. Run the schema test with `--state-store file` and
`--state-store sqlite` to cover restart, stored package recovery, paged
search, verification, native build receipts and structured refusals.

Omit unused `inspect_spg` table and key selectors and the optional
`build_package` loop selector. Explicit null is invalid for those request
fields. Preserve nulls in returned receipts when replaying `expected_build_inputs`.
Workspace views include a nullable version and entry point. A unified
workspace omits historical snapshot fields. Import and build report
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
| Exact ImplHash | `proven` | Reuse the immutable row. Multiple eligible bindings may refer to it. |
| Same body with another signature or contract | `incompatible` | Keep the requested implementation. Direct substitution would change its contract or signature. |
| Only the declared target differs | `not_checked` | Check scope, binding and applicable verification evidence before reuse. |

For a local rename, inspect the retained row with `inspect_spg` in
`raw` mode. Its `canonicalBody` preserves the original binding names
and `semanticBody` shows the projection used for BodyHash. Reauthoring
an implementation in the same workspace can reuse it when both named
bodies replay and every field except the rendered text agrees. This
includes exact call references and signature context. Parameter names
remain part of the signature. Within a batch, dependency resolution
stages objects before diagnostics run. The first staged row stays in
place even if another local ID occurs earlier in the request.

An independent publication with a competing spelling cannot override
that row. Cross-catalog display selection remains open under
[ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md). The
[HTTP identity replay](../build/server/tests/unified_local_identity_e2e.py)
checks both storage backends and both import orders.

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
interface. Its `function_signature_hash` is part of the interface revision,
and every target binding uses that exact signature. At dependency load,
the caller's fixed signature must equal the selected interface prototype.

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
See the [five signed state queries](../reports/static-state-models.md)
for local verdict and function certificate accounting.
See [ordinary record callers](../reports/record-model-replay.md) for
repinning, changed inputs and recovery with damaged local models.
When a projected construction checks the same eligible input repeatedly
in one verification, `cache_stats.projected_input_sat` counts lookups.
A miss asks Z3 for a fresh model. A hit validates the complete in-memory
assignment against the current predicates. These counts are separate
from local verdicts and certificate rechecks. See the
[request-local example](../reports/record-input-reuse.md).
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
revision. Proof reuse depends on receipts in the server's local proof cache.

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

A solver timeout is `UNKNOWN`. A required body outside the model is
`UNSUPPORTED`. Both block `commit_workspace`, as does a counterexample.
Explicit floating-point conversions retain their numeric behavior at
runtime. [Floating-point contract syntax](lang.md#floating-point-contracts)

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

This example uses historical packages and their original selectors.

1. Import the dependencies of [`libc`](../packages/libc/README.md) and then `libc` itself.
2. Call `import_package` with the absolute path to `draft/examples/0004-syscall-echo`. Use its returned `snapshot_id` and `target: "linux-x86_64"` in `build_package`.
3. Run the returned `artifact` and pass input on stdin. For example, `printf '%s\n' 'hello' | /path/to/artifact` prints the input unchanged. Building the dependency snapshot itself produces a Rust `rlib`.

The native build resolves `<package>.main` through the selected version's bindings. The supported entry signatures are `main() -> ExitStatus` and `main(args: LaunchArgs) -> ExitStatus`. `LaunchArgs` excludes the program name and preserves each Unix argument's bytes. Import and build return `verification_status: "unchecked"`. Call `verify_workspace` to obtain a proof report. [Native examples](../examples/README.md#linux-syscall-program-packages) · [Native MCP test](../build/server/tests/native_build_e2e.py)

### Recover from a conflict or interrupted request

- After a lost `apply_change_set` response, retry with the same workspace, expected revision, key, and operations. The server returns the saved receipt when the original request was applied. Reusing a key for different input produces `Conflict`.
- On `StaleRevision` or an object precondition conflict, inspect the current workspace and affected objects, reconcile the changes, and send the revised batch with a new key. A rejected batch leaves the workspace revision unchanged.
- On `MissingDependency`, import the required binding version and its transitive dependencies. On a verification failure, inspect the preview report and revise the contract or implementation according to the intended behavior. Check the Boogie and Z3 paths if the report indicates a tool error.
- After an interrupted commit with `file` or `sqlite`, restart with the same store and directory. The server recovers pending publication on startup. Inspect the committed workspace and open the current package by `package_name` for further edits. Historical profiles use `snapshot_id`.

Run the repository's end-to-end check from the root with `BOOGIE` and `Z3` available to the test process. The tests cover scalar editing, verification, publication, and reload, as well as import, build, and execution of native package examples.

```sh
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

[End-to-end client and fixtures](../build/server/tests/mcp_e2e.py)
