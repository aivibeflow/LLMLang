# Toolchain environment and MCP sessions

This page collects the environment facts an operator needs before the
[server setup](server.md#build-and-connect) works on a developer machine:
which executables the verifier resolves, how the .NET runtime for Boogie is
located, which Z3 versions are pinned where, and how MCP sessions behave
with the bundled Python client. Facts marked *observed* come from the
contract experiment [pinned to `issue-contract-experiment` at commit
`327cc798`](https://github.com/aivibeflow/LLMLang/blob/327cc79836723420e8c7099154cf1c32eeee075d/draft/examples/0011-contract-experiment/README.md).

## Build the server

Use Linux x86-64 with Rust 1.85.1 or newer and build without changing the
lockfile. The same command appears in the
[server README](../build/server/README.md#build-and-run-the-daemon) and in
[scalar CI](../../.github/workflows/llmlang-scalar-server.yml).

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
```

The build selects the compiler from `RUSTC` first and from `rustc` on
`PATH` second. A `rustc` older than 1.85.1 on `PATH` does not satisfy the
requirement even when a newer toolchain exists elsewhere: point `RUSTC` at
the newer one instead (*observed*: a checkout with system
rustc 1.75 and rustup 1.95 built only after `RUSTC` selected the rustup
toolchain). Executable builds also use a native linker and GNU `objcopy`.

## Verifier executables

Scalar verification shells out to Boogie and Z3. The server resolves each
tool from its environment variable first and from `PATH` second: `BOOGIE`
or `boogie`, `Z3` or `z3`. Boogie receives the resolved Z3 path as its
prover, so both variables affect the same proofs. Set them in the daemon's
environment when the executables are outside `PATH`; under systemd, carry
them in a second `EnvironmentFile` as shown in the
[daemon procedure](bootstrap.md#build-install-and-run-the-server-as-a-daemon).

Boogie installed as a .NET tool (for example
`dotnet tool install Boogie --version 3.5.5`, which lands the shim at
`~/.dotnet/tools/boogie`) is a framework-dependent executable: it must
locate the .NET runtime at startup. The toolchain fingerprint resolution reads
`DOTNET_ROOT_X64`, then `DOTNET_ROOT`, then a `dotnet` executable on
`PATH`, and records the runtime's `libhostfxr` and CoreCLR files as part of
the proof toolchain. Export `DOTNET_ROOT` to the runtime installation root
for the daemon's environment — for a user-local install,
`export DOTNET_ROOT="$HOME/.dotnet"` — or keep a system `dotnet` on `PATH`.
When the shim cannot find a runtime it prints the .NET host error
beginning `You must install .NET` and the proof fails as a tool error
(*observed*: the experiment needed `DOTNET_ROOT=$HOME/.dotnet` for its
`~/.dotnet/tools/boogie` shim; CI avoids the issue by running
`dotnet tool install` on a runner with .NET 8 preconfigured).

| Tool | Resolution | Pinned version |
| --- | --- | --- |
| Rust compiler | `RUSTC`, then `PATH` | 1.85.1 or newer; CI installs 1.85.1 |
| Boogie | `BOOGIE`, then `PATH` | CI installs 3.5.5; CI setup documents 3.5.5 on .NET 8 |
| Z3 CLI | `Z3`, then `PATH` | CI installs the `z3-solver==4.13.3.0` wheel, whose `z3` CLI lands on `PATH`; the server enforces no version |
| Python `z3-solver` | server interpreter | `z3-solver==4.13.3.0` for the floating-point prover |

The server itself pins no Z3 version. [Scalar CI](../../.github/workflows/llmlang-scalar-server.yml)
installs `z3-solver==4.13.3.0` through pip and its wheel supplies the `z3`
CLI used by the proofs; the
[native concurrency](../../.github/workflows/llmlang-native-concurrency.yml)
and [Linux syscalls](../../.github/workflows/llmlang-linux-syscalls.yml)
workflows pin the same wheel. Older system Z3 versions can work: the
experiment ran every scalar proof with system Z3 4.8.12 against the CI pin
of 4.13.3 (*observed*; a version gap is unsupported territory — treat a
passing older solver as an observation, not a guarantee). The floating-point
prover additionally needs the `z3-solver` Python package in the interpreter
configured for the server; see
[verify floating-point contracts](server.md#verify-floating-point-contracts).
Proofs bind to a Z3 fingerprint: a solver that changes identity during a
server's lifetime turns affected checks unknown, so keep one solver
installation per daemon for stable proof receipts.

## Start the daemon and connect

The commands below summarize [build and connect](server.md#build-and-connect);
that section remains the reference for flags, systemd, and remote access.

```sh
export LLMLANG_MCP_TOKEN="$(python3 -c 'import secrets; print(secrets.token_urlsafe(32))')"
export BOOGIE=/path/to/boogie Z3=/path/to/z3 DOTNET_ROOT="$HOME/.dotnet"
draft/build/server/target/debug/llmlang-server --daemon --state-dir /path/to/private/llmlang-state
```

The state directory is owner-private and holds an exclusive lock; clients
holding the token share the server OS user's authority. Package and
artifact paths are resolved on the server filesystem, so MCP clients pass
absolute paths.

## Shared state directories

Never remove published packages or artifacts from a state directory while
its daemon is running. The server holds its catalog in memory and persists
it to `state.json`, so deleting directories underneath a live daemon
deregisters nothing: the `(name, version)` identity still counts as
registered, a pending publication is restored from its journal, and a
re-commit keeps conflicting (*observed* across the transition between two
recorded runs of task 001 — the surviving catalog entries are visible in
the [2026-12-03T14-32-42Z report](../reports/2026-12-03T14-32-42Z/report.md)).

The clean procedure is stop, clean, start — move the directory aside
rather than deleting it in place:

```sh
systemctl --user stop llmlang-mcp.service
mv ~/tmp/llmlang-server ~/tmp/llmlang-server.bak-$(date +%s)
systemctl --user start llmlang-mcp.service
```

Starting and stopping the service is covered by the
[daemon procedure](bootstrap.md#build-install-and-run-the-server-as-a-daemon);
that section also documents the state directory's owner-private mode and
its exclusive lock.

## MCP sessions with the bundled client

Every `mcp_client.py` invocation with `--url` opens its own MCP session:
the client sends `initialize`, forwards your one method, and deletes the
session on exit. Repeated CLI calls therefore never share session state —
which is fine for stateless reads (`tools/list`,
`resources/templates/list`, one-shot `tools/call`) and invisible for
workspace work, because [workspaces persist by
ID](server.md#check-the-connection-from-a-terminal) independently of the
transport session.

For a sequence of related calls, import `connect_http` with
`draft/build/server` on the module path; the context manager keeps one
initialized session for every request inside the `with` block and deletes
it at exit. The token comes from `LLMLANG_MCP_TOKEN` in the client
environment.

```python
from mcp_client import connect_http

with connect_http("http://127.0.0.1:8765/mcp") as client:
    tools = client.request("tools/list")["tools"]
    result = client.call_tool("create_package", {
        "name": "demo", "language_version": "0.1.0.0.0",
    })
```

An idle session expires after one hour and a lost session answers HTTP 404;
initialize a fresh one. [Client CLI and API](../build/server/README.md#python-mcp-client)
documents the full CLI surface, the `--timeout` default, and the stdio
bridge.
