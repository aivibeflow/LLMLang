# LLMLang Server over MCP

The Linux MVP edits, verifies, publishes, imports, and builds LLMLang packages over MCP. It supports language versions `0.1.0.0.0`, `0.2.1.0.0` with native `F64`, `0.3.2.0.0` with native `F32` and `F64`, `0.4.3.0.0` with software `F16` and FP8, `0.4.4.0.0` with the FP8 type names `F8E4M3FN` and `F8E5M2`, `0.5.5.0.0` with x87 `F80`, `1.5.6.0.0` with canonical unsigned names `U8`, `U16`, `U32`, and `U64`, `1.5.7.0.0` with fixed-width SIMD, and `1.5.8.0.0` with structures, state contracts, protocols, and dynamic dispatch ([syntax](lang.md#structure-declarations), [release evidence](plan-classes-release-evidence.md)). A client launches a local subprocess over stdio or connects to a Unix socket. The server validates structured changes against the semantic graph, verifies a specific workspace revision, and registers immutable snapshots on native package import. The build target is `linux-x86_64`. [Server README](../build/server/README.md) · [MVP requirements](../adr/031-llmlang-server-mcp-package-authoring.md)

## Build and connect

Use Linux x86-64, Rust 1.85.1 or newer with Cargo and a native linker, Python 3.10 or newer, Boogie with its .NET runtime, and Z3. The scalar CI setup uses Python 3.12, Boogie 3.5.8 on .NET 8, and Z3 4.13.3. The Boogie and Z3 executables are required for scalar verification. The native package backend compiles with `rustc`. [Scalar CI setup](../../.github/workflows/llmlang-scalar-server.yml)

Build the server from the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
```

Add a local stdio server in your MCP client. The example uses the common `mcpServers` JSON layout. Replace the absolute path placeholders with paths visible to the launching client.

```json
{
  "mcpServers": {
    "llmlang": {
      "command": "/path/to/LLMLang/draft/build/server/target/debug/llmlang-server",
      "args": ["--state-dir", "/path/to/private/llmlang-state"],
      "env": {
        "BOOGIE": "/path/to/boogie",
        "Z3": "/path/to/z3"
      }
    }
  }
}
```

The server can create the state directory. An existing directory must be private to its owner, typically mode `0700`. One server process holds an exclusive lock on each state directory. Use a separate directory for an independent server. The client delegates the launching OS user's authority to the server. Package paths and artifact paths are local to that process.

The default backend is `draft/build/server/scalar.py` at the checkout path recorded during the build. Pass `--backend /absolute/path/to/scalar.py` after moving a checkout, and use `--python /absolute/path/to/python3` to choose the interpreter. The command inherits the environment supplied by the client. Set `RUSTC` or provide `rustc` on `PATH` for builds. `BOOGIE` and `Z3` can be omitted if `boogie` and `z3` are on `PATH`. [CLI and stdio adapter](../src/server/main.rs) · [Scalar backend](../build/server/scalar.py)

### Check the connection from a terminal

The server reads and writes one JSON-RPC 2.0 message per line. A client sends `initialize`, accepts the negotiated version, then sends the `notifications/initialized` notification without an ID. The server accepts protocol versions `2025-11-25` and `2025-06-18` and offers `2025-11-25` for other requests. The following smoke test uses a temporary state directory and sends a fixed handshake followed by discovery.

```sh
state_dir=$(mktemp -d)
draft/build/server/target/debug/llmlang-server --state-dir "$state_dir" <<'EOF_MCP'
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"terminal","version":"1.0"}}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"resources/templates/list"}
EOF_MCP
```

The three responses contain server capabilities, tool schemas, and resource URI templates. EOF closes the process. `resources/list` lists static documentation. `resources/templates/list` describes dynamic workspace and snapshot resources.

### Read the documentation

Start with [the bootstrap guide](bootstrap.md). The initialize response points
to `llmlang://doc/bootstrap.md`, and `llmlang://doc/index.md` lists the bundled
documents. Request each page by URI using `resources/read`.

```json
{"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":"llmlang://doc/bootstrap.md"}}
```

Read the Markdown directly from `result.contents[0].text`. Documentation
resources use `text/markdown`, and workspace and snapshot resources use
`application/json`.

## Run the server as a daemon

The stdio transport ties the server's lifetime to one MCP client process.
The socket transport keeps one server process running with its in-memory
workspaces, so several independent client sessions can share the same state
directory over time. The wire protocol is unchanged: one JSON-RPC 2.0
message per line over a Unix domain socket. The socket file is created with
mode `0600`, the state directory keeps its owner-private `0700` discipline,
and a pidfile is written next to the socket at `<socket-path>.pid`.

Start the server with `--socket` and an absolute socket path. The server
then runs in the foreground; `nohup`, `systemd`, or a shell job owns the
process lifetime.

```sh
draft/build/server/target/debug/llmlang-server \
  --state-dir /path/to/private/llmlang-state \
  --socket /path/to/private/llmlang.sock
```

With `--daemon` the process detaches instead: a detached child writes the
pidfile and appends its diagnostics to `<socket-path>.log`, and the original
invocation exits successfully once the socket accepts connections. A failed
detach is loud: the parent exits nonzero and points at the log file.

```sh
draft/build/server/target/debug/llmlang-server \
  --state-dir /path/to/private/llmlang-state \
  --socket /path/to/private/llmlang.sock \
  --daemon
```

Startup refuses loudly, with a nonzero exit and a message on stderr, when
another live server already holds the state directory (one exclusive lock
per state directory, shared with stdio servers) or serves the requested
socket path. A dead socket file and its stale pidfile are removed at
startup, so a crashed daemon never blocks the next start.

Every connection is an independent MCP session with its own `initialize`
handshake. Requests from all connections are serialized through one
in-process lock, so the semantics are identical to the stdio transport,
while in-memory workspaces live as long as the daemon does.

`SIGTERM` or `SIGINT` stops the server cleanly: the listener closes first,
active connections finish their in-flight requests until they disconnect or
a 30-second grace period passes, and the socket file and pidfile are
removed.

Connect the bundled client to a running server with the `unix://` form.
The stdio forms remain unchanged.

```sh
python3 draft/build/server/mcp_client.py tools/list \
  --server unix:///path/to/private/llmlang.sock
```

```python
from mcp_client import connect

with connect("unix:///path/to/private/llmlang.sock") as client:
    tools = client.request("tools/list")["tools"]
```

The MCP supervisor does not manage socket daemons in this release.
`upgrade_server` and the supervisor's child management keep applying to
stdio servers only. To move a state directory to a new server version, stop
the daemon cleanly and start the new binary on the same `--state-dir`; the
released directory lock makes the handover safe. [Daemon end-to-end test](../build/server/tests/mcp_daemon_e2e.py)

## Upgrade through MCP

Configure the MCP client once to launch the Python supervisor with the
existing state directory. Close any direct connection to the same directory
before launching the supervisor. The supervisor owns the backend process
and keeps the MCP connection open during an upgrade.

```sh
python3 /path/to/LLMLang/draft/build/server/mcp_supervisor.py \
  --state-dir /path/to/private/llmlang-state \
  --releases /path/to/releases.json
```

The release catalog must be owned by the launching OS user and writable only
by that user. Each entry points to a trusted executable already available
locally. Keep the previous executable available for recovery. Supply an
absolute `backend` path if a release's default scalar backend is unavailable.
`initial_version` identifies the binary that can open the state directory on
its first managed launch.

```json
{
  "initial_version": "v8",
  "releases": {
    "v8": {"binary": "/opt/llmlang/v8/llmlang-server", "state_format": 8},
    "v10": {"binary": "/opt/llmlang/v10/llmlang-server", "state_format": 10}
  }
}
```

Call `upgrade_server` with `version` and an `idempotency_key`.
Poll the same tool with the returned `operation_id`. A retry with the same
key and version returns the same operation, including after reconnecting.

```json
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"upgrade_server","arguments":{"version":"v10","idempotency_key":"switch-to-v10"}}}
```

The result has status `running`, `succeeded`, or `failed`, and includes the
active `version`. After success, use `snapshot_ids` to update exact snapshot
references and use `tools/list` to refresh the active schemas. The result
includes `backup_path`. During state conversion it also reports the snapshot ID
used for the smoke build when a buildable snapshot was available. Package versions and version-based
dependency pins are preserved. Imported external directories stay at their
existing paths. Managed packages under `--state-dir` receive new dumps
and indexes.

The supervisor pauses package operations, migrates a copy of the catalog,
checks the new server through MCP, and activates it at the same
`--state-dir` path. If startup fails before package operations resume,
it restores the previous binary and directory. A supervisor restart recovers
an interrupted switch from the adjacent upgrade journal. The retained backup
contains the previous state and its verification history. An edited in-memory
scalar workspace or an uncommitted edited native workspace blocks the upgrade.
The current release migrates server state formats 6 through 9 to format 10. It preserves each old binding scope. The new function columns `arch` and `os` default to empty strings. Migration from v9 marks the Linux syscall implementations and the raw syscall primitive as Linux x86-64. Canonical function signatures remain in `function_signatures`.

For v9 catalogs with the retired `UI8`, `UI16`, `UI32`, or `UI64`
spellings, migration converts the affected packages and their dependency
components to language version `1.5.6.0.0`. It updates stored source and
signatures, regenerates affected identities and call obligations, and
preserves verification evidence for the original identities in the backup.
Converted sources are validated against the current native profile before activation.

## Tools and resources

For a raw client, invoke tools with `tools/call`. This request creates an empty package and opens a workspace at revision 0.

```json
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"create_package","arguments":{"name":"answer","language_version":"0.1.0.0.0"}}}
```

Read successful values from `result.structuredContent`. The result also includes a text rendering. For a tool error, check `result.isError` and decode the JSON in `result.content[0].text` for the domain code and message. Protocol and resource errors use the top-level JSON-RPC `error` field. Use the live schemas from `tools/list` when constructing requests.

| Tool | Arguments | Use |
| --- | --- | --- |
| `create_package` | `name`, `language_version` | Create a package and open an empty workspace. |
| `import_package` | `path` | Load and validate a source package and register its snapshot. |
| `open_workspace` | `snapshot_id` | Open an isolated working revision from a known snapshot. |
| `inspect_workspace` | `workspace_id` | Read the revision, package version, manifest, exports, and entry point. |
| `apply_change_set` | `workspace_id`, `expected_revision`, `idempotency_key`, `operations` | Resolve the batch and derive call compatibility obligations. Validate the complete candidate SPG before advancing the workspace revision. Returns the new revision, local-to-canonical identity mappings, and affected function identities. |
| `verify_workspace` | `workspace_id`, `expected_revision`; optional `run_process_cases` | Preview verification for the exact open revision. The outer `report` has `ok` and a nested verifier `report` with proof, native assumption and process evidence. |
| `commit_workspace` | `workspace_id`, `expected_revision`; optional `run_process_cases` | Recheck the exact revision and its evidence before writing any package data. Publish the source-backed package when it meets the evidence policy. |
| `build_package` | `snapshot_id`, `target` | Build a committed or imported snapshot for `linux-x86_64`. Returns an `artifact` path, `verification_status`, and an `exports` map of public names to Rust symbols. Executables also return `debug_artifact`, an adjacent file with the extracted debug information. |
| `upgrade_server` | `version` and `idempotency_key`, or `operation_id` | Start or poll an approved upgrade through the MCP supervisor. |

Call `resources/read` with a URI. Parse the JSON in `result.contents[0].text`.

| URI | Contents |
| --- | --- |
| `llmlang://workspace/{workspace_id}` | Current workspace selection and revision. |
| `llmlang://workspace/{workspace_id}/object/{table}/{id}` | Current row, `content_hash`, and incoming and outgoing graph links. |
| `llmlang://snapshot/{snapshot_id}/object/{table}/{id}` | The corresponding object view in a fixed snapshot. |
| `llmlang://workspace/{workspace_id}/verification/{revision}` | A report saved by preview or successful commit for that revision. |

For a function use the `functions` table and its implementation identity as `id`. Follow the returned links to inspect signature, call, and contract references. In `put_function`, send `signature` as a string such as `() -> I64`. Optional `arch` and `os` default to the empty string in `put_function`. A binding must repeat every nonempty target field of the function and may further restrict an empty field. The build selects a binding and implementation that both match its target. The server uses the owning manifest's language definition to interpret the canonical text stored in `function_signatures`. A call compatibility obligation records the caller, callee, and caller-required contract. Its presence records an obligation to check. Use percent encoding for URI path segments where needed.

Packages at language edition `1.5.8.0.0` also author structures and state contracts (ADR-054) through the same `apply_change_set` batch, atomically alongside ordinary function operations:

- `put_state_contract` creates a `structure` or `domain` state contract with its canonical `state_signature` (ordered roles with named-field views or exact structure references, and a `static`, `runtime`, or `disabled` compatibility mode) and ordered `invariant`/`transition` rules, each with a typed predicate and a declared `check_boundary` (`write`, `operation_exit`, or `transaction_commit`). The server computes the exact contract identity under the state-contract hash domain. Role accesses in predicates are checked against the declared shapes; obligation derivation and proving are later-stage work.
- `put_structure` stages a canonical declaration (`name`, ordered `fields` and `parents`, `field_access`, `copy_policy`, optional `contract_hash` attachment to a `structure` contract, and `representation_requirements`). Type slots accept registered scalar kinds, catalog names selected by the candidate version, exact `{"struct_impl_hash": …}` references, and `{"local": id}` references to structures created in the same batch. It stages the structure type and declaration rows and returns the exact declaration identity; it does not bind the name.
- `bind_structure` selects an exact declaration for a qualified name in the candidate version. `expected_structure` is required and nullable: `null` asserts that the name is currently unselected, a hash asserts the exact current selection. The selection enters the version selection digest.
- `unbind_structure` removes a selection while asserting its exact current hash. Existing exact pins keep addressing the declaration; new authored lookups through the name fail until the name is bound again.

Every Change Set validates the resulting graph, including its dependencies,
object identities, exports, entry point, and resolved calls. A rejected batch
leaves the workspace revision and graph intact. Contract proofs run in `verify_workspace` and are required by
`commit_workspace` before publication.

## Usage scenarios

The lifecycle below shows where verification, publication, and build occur. An imported snapshot can be built immediately or used to open another workspace.

```mermaid
flowchart LR
    C["Create package"] --> W["Open workspace"]
    I["Import package"] --> S["Known snapshot"]
    S --> O["Open workspace from snapshot"]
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

Create package `answer` using `language_version: "0.1.0.0.0"`. Call `apply_change_set` with the arguments below, replacing `WORKSPACE_ID` with the returned ID. The Change Set selects package version `1.0.0` independently of language version `0.1.0.0.0`. The example exports `answer.answer` as a library function.

```json
{
  "workspace_id": "WORKSPACE_ID",
  "expected_revision": 0,
  "idempotency_key": "answer-v1",
  "operations": [
    {"op":"set_version","version":"1.0.0","expected_version":null},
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

A public interface supplies a name and a contract. Its binding supplies the
selected function's signature. Two target bindings of the same interface
can therefore select functions with different signatures. The server
type-checks the public rules for supported signatures when applying the
binding and verifies refinement before commit.

Pass the returned `revision` as `expected_revision` to `verify_workspace` with
the workspace ID. A successful preview has `report.report.status` set to
`VERIFIED`. Change the returned literal to `41` while keeping the
postcondition to exercise a verification failure. The workspace and its report
persist in the server state directory.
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

`commit_workspace` runs the same verifier again even after a successful
preview. Failed or inconclusive proofs return `VerificationFailed` with the
revision-bound report and failure details under `verification` in the tool
error JSON. A verified workspace can be committed, imported elsewhere, and
built through the same package pipeline. Unsupported obligations appear under
`report.report.unsupported` with their implementation and contract identities.
An unsupported obligation blocks publication. The server can still prove
supported bodies in the same revision.

The server type-checks rules for each supported function signature during
SPG validation. A function without any behavioral obligations appears under
`report.report.no_behavioral_obligations`. Public rules, call requirements,
and proof dependencies can still bring such a function into scope. A
revision with `NO_OBLIGATIONS` can be committed after structural validation.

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

Install the Python package `z3-solver==4.13.3.0` in the interpreter
configured for the server. It provides the floating-point prover. The
scalar Boogie workflow continues to use the Boogie and Z3 executables.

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

1. Call `import_package` for [`draft/packages/builtin`](../packages/builtin/README.md).
2. Call `import_package` with the absolute path to the checkout's [Linux syscall package](../packages/linux.syscalls/README.md) at `draft/packages/linux.syscalls`. This registers the dependency at version `v6.12`.
3. Call `import_package` with the absolute path to `draft/examples/0004-syscall-echo`. Use its returned `snapshot_id` and `target: "linux-x86_64"` in `build_package`.
4. Run the returned `artifact` and pass input on stdin. For example, `printf '%s\n' 'hello' | /path/to/artifact` prints the input unchanged. Building the dependency snapshot itself produces a Rust `rlib`.

The native build resolves `<package>.main` through the selected version's bindings. The supported entry signatures are `main() -> ExitStatus` and `main(args: LaunchArgs) -> ExitStatus`. `LaunchArgs` excludes the program name and preserves each Unix argument's bytes. Import and build return `verification_status: "unchecked"`. Call `verify_workspace` to obtain a proof report. [Native examples](../examples/README.md#linux-syscall-program-packages) · [Native MCP test](../build/server/tests/native_build_e2e.py)

Structure-edition programs (`1.5.8.0.0`) pin the structure-edition builtin
subset: import
[`draft/packages/builtin-classes`](../packages/builtin-classes/README.md)
(`builtin` version `0.4.0`) before the example. The ported
[0010-balance-transfer](../examples/0010-balance-transfer/README.md) package
builds and runs through the same pipeline and keeps the task's command-line
interface:

```console
$ /path/to/artifact 100 50 30
committed 70 80 1
$ /path/to/artifact 20 50 30
insufficient funds 20 50 0
```

### Recover from a conflict or interrupted request

- After a lost `apply_change_set` response, retry with the same workspace, expected revision, key, and operations. The server returns the saved receipt when the original request was applied. Reusing a key for different input produces `Conflict`.
- On `StaleRevision` or an object precondition conflict, inspect the current workspace and affected objects, reconcile the changes, and send the revised batch with a new key. A rejected batch leaves the workspace revision unchanged.
- On `MissingDependency`, import the required snapshot or named version and its transitive dependencies. On a verification failure, inspect the preview report and revise the contract or implementation according to the intended behavior. Check the Boogie and Z3 paths if the report indicates a tool error.
- After an interrupted commit, reconnect to the same state directory and inspect the workspace for `state: "committed"` and its `snapshot_id`. The server recovers pending publication on startup. For further edits, open a workspace from the committed snapshot.

Run the repository's end-to-end check from the root with `BOOGIE` and `Z3` available to the test process. The tests cover scalar editing, verification, publication, and reload, as well as import, build, and execution of native package examples, and the daemon socket transport.

```sh
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/mcp_daemon_e2e.py draft/build/server/target/debug/llmlang-server
```

[End-to-end client and fixtures](../build/server/tests/mcp_e2e.py)
