# LLMLang Server MVP

This Linux server edits, verifies, publishes, imports, and compiles packages
over MCP Streamable HTTP. A long-running daemon serves multiple MCP sessions
from one owner-private state directory. It holds an exclusive lock on that
directory and serializes Toolchain operations. The operations are also
available through the Rust `Server` API.

The Rust sources are in [draft/src/server](../../src/server).

## Build and run the daemon

Use Rust 1.85.1 or newer, Python 3.10 or newer, Boogie with its .NET runtime,
and Z3. Native Linux x86-64 executable builds also use GNU `objcopy`. Run the following from the
repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml

export BOOGIE=/path/to/boogie
export Z3=/path/to/z3
export LLMLANG_MCP_TOKEN="$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')"

draft/build/server/target/debug/llmlang-server --daemon --state-dir /path/to/private-state
```

Connect to `http://127.0.0.1:8765/mcp` and send `Authorization: Bearer <token>`
with every request. Use the same token in the client environment. The daemon
runs in the foreground for a service manager and handles SIGTERM and SIGINT.
Use `--listen IP:PORT` to change the bind address. For remote access, terminate
HTTPS at a reverse proxy and keep the daemon on loopback. All clients with
the token share the server OS user's authority and workspace access. Package
and artifact paths refer to the server filesystem. Requests with an HTTP
`Origin` header are rejected.

The server creates its state directory if it is missing. It accepts
`--python` and `--backend` overrides for the trusted scalar toolchain.
Its default backend is [scalar.py](scalar.py), which uses the
[scalar verifier](scalar_verification/verify.py).

### Run the daemon with systemd

Use the [system service template](llmlang-server.service.template) to run the
daemon at boot. Create or select a dedicated unprivileged user and group.
The template uses `llmlang` for both. Adjust `User` and `Group` if the host
uses other names.

Copy the template to a working file named `llmlang-server.service`. Set the
absolute paths in `ExecStart` to the built server binary, Python interpreter,
and `draft/build/server/scalar.py` in the deployed checkout. The service user
must be able to traverse and read the checkout and run the toolchain.
Adjust `--listen` if needed. The template uses loopback port 8765. systemd
creates the persistent, owner-private state directory at `%S/llmlang`,
normally `/var/lib/llmlang`. If you change the directory name, update both
`StateDirectory` and `--state-dir`.

Create `/etc/llmlang-server.env` owned by root with mode `0600`. Set
`LLMLANG_MCP_TOKEN` to a generated token and give the same token to your MCP
clients. Set the tool paths explicitly if the tools are outside the service's
`PATH`. Use the host's actual values in this example.

```ini
LLMLANG_MCP_TOKEN=<generated-token>
BOOGIE=/absolute/path/to/boogie
Z3=/absolute/path/to/z3
RUSTC=/absolute/path/to/rustc
```

Install the adapted unit and start it.

```sh
sudo install -m 0644 llmlang-server.service /etc/systemd/system/llmlang-server.service
sudo systemd-analyze verify /etc/systemd/system/llmlang-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now llmlang-server.service
sudo journalctl -u llmlang-server.service -n 50
```

Confirm the MCP connection with `tools/list` as shown below.

## Python MCP client

The bundled [client](mcp_client.py) uses the Python 3.10+ standard library.
With the daemon running and its token available to the client, discover the
current schemas and call tools by their advertised names.

```sh
url=http://127.0.0.1:8765/mcp
python3 draft/build/server/mcp_client.py tools/list --url "$url"
python3 draft/build/server/mcp_client.py tools/call \
  '{"name":"create_package","arguments":{"name":"demo","language_version":"0.1.0.0.0"}}' \
  --url "$url"
python3 draft/build/server/mcp_client.py resources/templates/list --url "$url"
```

The first argument is an MCP method. Pass `-` in place of the JSON object to
read parameters from stdin. Use `resources/read` with `{"uri":"…"}` to read
a resource. The client initializes the session automatically. The `initialize`
command displays the negotiated protocol version and server capabilities.
The CLI prints complete MCP results, including tool error results, to stdout.
It prints JSON-RPC errors to stderr and exits with status 1 for either kind
of error. Use `--timeout` to change the 180-second request timeout.

Each invocation opens its own MCP session on the same daemon. For related
requests in the same session, import `connect_http` with `draft/build/server`
on Python's module search path.

```python
from mcp_client import connect_http

with connect_http("http://127.0.0.1:8765/mcp") as client:
    tools = client.request("tools/list")["tools"]
    result = client.call_tool("create_package", {
        "name": "demo", "language_version": "0.1.0.0.0",
    })
```

## Stdio compatibility

For a client that accepts only stdio MCP servers, configure it to launch the
bridge and supply the daemon's token in the bridge environment.

```sh
python3 draft/build/server/mcp_client.py --stdio --url http://127.0.0.1:8765/mcp
```

To run the compatibility server directly, launch `llmlang-server --stdio
--state-dir /path/to/private-state`. Invocations without a mode flag also use
stdio for existing launchers. The transport uses one JSON-RPC message per
line and the server exits on EOF. Use a separate state directory if the
daemon is running. The CLI's `--server` option launches that subprocess
with the supplied arguments and must come last. For the equivalent Python
API, use `connect(command)`.

```sh
python3 draft/build/server/mcp_client.py tools/list \
  --server draft/build/server/target/debug/llmlang-server --stdio --state-dir /path/to/private-state
```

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

The checked-in packages use repository profile `llmlang.spg.tables.v11`.
The [MCP supervisor](../../docs/server.md#upgrade-through-mcp) migrates state
formats 6 through 10 and returns the old-to-new snapshot ID map. For a
standalone server, run `llmlang-server --state-dir PATH --migrate-v10-copy`
on a private offline copy of a v10 state directory. The command rewrites
the copied catalog and managed packages. For standalone v10 package
directories, import them with a v10 server in dependency order and place
copies under `<state-dir>/packages/<name>/<version>/` before migrating the
offline copy. The command returns the new snapshot IDs as JSON.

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
python3 -B draft/build/server/tests/mcp_transport_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/mcp_e2e.py draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

The transport test checks the HTTP daemon, the stdio bridge, and the
compatibility subprocess without Boogie or Z3.
The verifier test uses Boogie and Z3 and checks publication, import, and compilation.
The native test imports packages, builds artifacts, and executes the binaries.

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
