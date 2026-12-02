# LLMLang Server MVP

This Linux server edits, verifies, publishes, imports, and compiles packages
over MCP stdio or a Unix socket. Run a
server per local OS principal with an owner-private state directory. Its
Toolchain operations are also available through the Rust `Server` API.
The service serializes operations within one process and holds an exclusive
lock on the state directory. A local MCP client uses the authority of the
process that launches it.

The Rust sources are in [draft/src/server](../../src/server).

## Build and run

Use Rust 1.85.1 or newer, Python 3.10 or newer, Boogie with its .NET runtime,
and Z3. Native Linux x86-64 executable builds also use GNU `objcopy`. Run the following from the
repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml

export BOOGIE=/path/to/boogie
export Z3=/path/to/z3

draft/build/server/target/debug/llmlang-server --state-dir /path/to/private-state
```

Configure the MCP client to launch that last command. The server creates its
state directory if it is missing. Its flags:

| Flag | Meaning |
| --- | --- |
| `--state-dir PATH` | The private state directory; required. |
| `--python PROGRAM` | Interpreter for the scalar backend; default `python3`. |
| `--backend PATH` | Scalar backend script; default [scalar.py](scalar.py) at the build's recorded checkout path, which uses the [scalar verifier](scalar_verification/verify.py). |
| `--socket ABSOLUTE_PATH` | Serve MCP on a Unix domain socket instead of stdio. |
| `--daemon` | Detach a `--socket` server into the background. |
| `--migrate-v6-copy` through `--migrate-v9-copy` | Convert an offline state copy; incompatible with `--socket` and `--daemon`. |

The MCP stream uses one JSON-RPC message per line on both transports. For
the socket transport, the socket file and the adjacent pidfile
(`<socket-path>.pid`) are created with mode `0600`; a daemon appends its
diagnostics to `<socket-path>.log`. See
[Run the server as a daemon](../../docs/server.md#run-the-server-as-a-daemon)
for the lifecycle, the loud refusal of a second server on the same state
directory or live socket, and clean `SIGTERM`/`SIGINT` shutdown.

## Python client

The bundled [client](mcp_client.py) uses the Python 3.10+ standard library.
Pass `--server unix://<socket-path>` to reach a server started with
`--socket`, or pass a server executable and its arguments after `--server`
to launch a stdio server. Either way, it inherits the toolchain environment
set above. List tools with their input and output
schemas, then pass any advertised tool name and its arguments as JSON.

```sh
python3 draft/build/server/mcp_client.py tools/list \
  --server draft/build/server/target/debug/llmlang-server --state-dir /path/to/private-state
python3 draft/build/server/mcp_client.py tools/call \
  '{"name":"create_package","arguments":{"name":"demo","language_version":"0.1.0.0.0"}}' \
  --server draft/build/server/target/debug/llmlang-server --state-dir /path/to/private-state
python3 draft/build/server/mcp_client.py resources/templates/list \
  --server unix:///path/to/private-state.sock
```

The first argument is an MCP method. Pass `-` in place of the JSON object to
read parameters from stdin. Use `resources/read` with `{"uri":"…"}` to read
a resource. The client initializes the session automatically. The `initialize`
command displays the negotiated protocol version and server capabilities.
The CLI prints complete MCP results, including tool error results, to stdout.
It prints JSON-RPC errors to stderr and exits with status 1 for either kind
of error. Set `--timeout` before `--server` to change the 180-second response
timeout.

Each CLI invocation starts a new stdio server process or opens a fresh
session. To work with scalar workspaces
or imported packages across multiple requests, keep a single connection open
with `connect` from `mcp_client.py` (with `draft/build/server` on Python's module search path).

```python
from mcp_client import connect

with connect(["draft/build/server/target/debug/llmlang-server", "--state-dir", "./private-state"]) as client:
    tools = client.request("tools/list")["tools"]
    result = client.call_tool("create_package", {
        "name": "demo", "language_version": "0.1.0.0.0",
    })
```

The same `connect` accepts a `"unix://<socket-path>"` string to open a
session against a running daemon; the daemon keeps running when the session
closes. Tool names, schemas, and resource templates come from the running
server.
New tools and argument changes are available through the same API. The
scalar and native end-to-end tests exercise this client against the server
built from the same checkout.

## Package lifecycle

Use `tools/list` to discover the input and output schemas. Start with
`create_package` using `language_version: "0.1.0.0.0"`.
With `apply_change_set`, select a package version and submit structured
contracts, implementations, interfaces, and bindings. A batch can refer to a
new object with `{"local":"its_request_id"}`. Use
`resources/templates/list` and `resources/read` to inspect a function, its
Content Hash, and its dependency links. For a complete example request, see
[the MCP integration test](tests/mcp_e2e.py).

`bind` and `unbind` take optional `arch` and `os` fields. Each defaults to `""`.
Their preconditions apply to that exact pair. All rows for a public
name in the version must refer to the same interface revision.

`apply_change_set` derives call compatibility obligations for the candidate
and validates it before advancing the revision. Each obligation records the
caller, callee, and caller-required contract. An obligation has no verification
outcome until it has been checked.
`verify_workspace` produces a preview and identifies unsupported obligations.
Pass `run_process_cases: true` to execute an entry point's finite behavioral
cases. [Executable contract verification](../../docs/server.md#verify-executable-contracts)
Workspaces persist across restart. `commit_workspace` verifies the exact
revision again. A successful commit writes a source-backed package with
per-table debug ProtoJSON to
`<state-dir>/packages/<package-name>/<version>`.

Each function row points to its canonical signature text in the
`function_signatures` table. The server stages shared signature rows in the
same Change Set as their functions and restores typed signatures for
verification and compilation.

The package contains the standard SPG manifest, table dumps and indexes, plus
`package.json` with the package name, version selection, optional entry point,
and snapshot ID used by this server. Import verifies the package, reconstructs
its identity, and registers the snapshot. Import dependencies before importing a package that uses them. A dependency
may select an imported package by its name and version or pin its snapshot ID.
Native imports validate storage, graph references and selected interfaces.
They report verification status `unchecked`.

`build_package` accepts `target: "linux-x86_64"` and resolves it to
`(arch = "x86_64", os = "linux")`. The server first tries an exact row,
then a row matching one dimension, then a row with both fields empty.
Two matching partial rows without an exact row produce `AmbiguousBinding`.
Native interface calls
retain their interface revision, version, and required contract. The server
resolves the implementation for the build target and records the selected
callee and binding context in the build's transient graph. A missing variant
for a required interface produces `MissingImplementation`. The compiler emits
only the functions reachable from the selected public bindings. For native
programs, the bound interface `<package>.main` selects an executable with
`main() -> ExitStatus` or `main(args: LaunchArgs) -> ExitStatus`. Launch
arguments retain their original Unix bytes. The native backend covers the
built-in library, native syscall package, and native examples. Supported
interface-only packages produce a Rust `rlib`.

Compiler built-ins use the `builtin__` prefix. The server returns
`ValidationFailed` for a direct reference outside the [`builtin` package](../../packages/builtin/README.md).
It checks every function body in the package and its dependencies, including
unbound implementations. The rule also covers scalar `fail` statements,
which are the canonical form of `builtin__fail`. Packages call the exported
`builtin` interfaces through bindings.

The compiler writes its Rust translation unit in a temporary directory and
removes the directory when compilation ends. Executables and libraries go
under `<state-dir>/artifacts/`. Package directories are read-only during
import and build.

The checked-in scalar packages use repository profile `llmlang.spg.tables.v10`
(language edition `1.5.7.0.0`). The structure edition packages —
[`draft/packages/builtin-classes`](../../packages/builtin-classes/README.md)
(the `builtin` 0.4.0 subset) and the ported
[0010-balance-transfer](../../examples/0010-balance-transfer/README.md) — use
`llmlang.spg.tables.v11` on edition `1.5.8.0.0`. A package pins dependencies
of its own edition: import `builtin-classes` before the structure-edition
example. The [MCP supervisor](../../docs/server.md#upgrade-through-mcp) migrates an existing
v6, v7, v8, or v9 state directory and returns the new snapshot IDs. For standalone server
use, start with a fresh state directory and reimport dependencies before
their consumers.

The native backend collects built-in calls while lowering reachable functions.
A parameterless entry point reaching `builtin__syscall` can use a Linux
`_start` and `exit_group` when the reachable code needs no Rust `std`.
Programs using `LaunchArgs` or built-ins backed by `std` use the Rust entry
point. The Linux entry point sets `SIGPIPE` to ignored so writes to closed
pipes return `EPIPE`.

For executables, `build_package` returns `debug_artifact` alongside
`artifact`. The stripped ELF uses `.gnu_debuglink` to find the adjacent
debug file. Set `OBJCOPY` to select another executable providing GNU
`objcopy` options. The native integration test also uses `readelf`.

## Verification

```sh
cargo test --locked --manifest-path draft/build/server/Cargo.toml
python3 -B -m unittest draft.build.server.scalar_verification.test_counterexamples
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/mcp_daemon_e2e.py draft/build/server/target/debug/llmlang-server
```

The end-to-end tests run the bundled Python client against the server process.
The verifier test uses Boogie and Z3 and checks publication, import, and compilation.
The native test imports packages, builds artifacts, and executes the binaries.
The daemon test starts detached and foreground socket servers and checks
shared state, parallel sessions, refusals, shutdown, and the client's
`unix://` transport.

For an upgrade test, provide the previous executable, the current executable,
and the `draft` directory from the previous source checkout. Pass
`--old-format 6`, `--old-format 7`, or `--old-format 9` for the respective
fixtures. The default is v8. For the retired unsigned spelling scenario,
use the executable and fixtures from `dbc3c978` with `--old-format 9 --ui-era`.
Install `z3-solver` in the Python interpreter used by the server for that run.

```sh
python3 -B draft/build/server/tests/mcp_upgrade_e2e.py \
  /path/to/v8/llmlang-server draft/build/server/target/debug/llmlang-server /path/to/v8/draft
```
