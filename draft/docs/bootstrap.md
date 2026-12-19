# LLMLang agent bootstrap

## Documentation over MCP

Use `resources/read` with one of these URIs to read the next document.

- [Documentation index](llmlang://doc/index.md) lists all bundled documents.
- [Server guide](llmlang://doc/server.md) covers MCP requests, tools, and package workflows.
- [Language reference](llmlang://doc/lang.md) covers LLMLang syntax and scalar authoring.
- [Examples](llmlang://doc/examples.md) lists packages you can build and run.
- [Native package authoring](llmlang://doc/native-package-authoring.md) walks through a native package with scalar contracts over MCP.
- [Example publishing](llmlang://doc/example-publishing.md) is the check-in checklist for an example package directory.
- [Toolchain environment](llmlang://doc/toolchain-environment.md) covers verifier executables, runtimes, and MCP session behavior.
- [Architecture RFC](llmlang://doc/rfc.md) describes the program graph and package format.

## Repository guides

Use the [MCP server guide](server.md) for client configuration, JSON-RPC
requests, tool arguments, and resource reads. Use the
[repository instructions](../../AGENTS.md) for checkout changes and the
[architecture RFC](../RFC.md) for design questions. See also
[native package authoring](native-package-authoring.md) ·
[example publishing](example-publishing.md) ·
[toolchain environment](toolchain-environment.md).

For repository storage and compiler bootstrap, see the
[SPG profile and table guide](../build/library/README.md) and the
[Stage 0 emitter](../build/server/STAGE0.md). The
[unified-profile probe](../../tools/bootstrap/README.md#qualify-the-unified-profile-publication-and-stage-0-path)
checks one library with a conformance server. The ordinary server
refuses unified publication pending AG-3.

## Choose the workflow

| Task | Start with |
| --- | --- |
| Build and run a checked-in native example | Follow [Build and run native examples](#build-and-run-native-examples). |
| Edit and verify a scalar workspace over MCP | Follow [Edit and verify a scalar workspace](#edit-and-verify-a-scalar-workspace). |
| Install the server and run it as a daemon | Follow [Build, install, and run the server as a daemon](#build-install-and-run-the-server-as-a-daemon). |
| Inspect an existing package | Import its dependencies and the package, then use [MCP resource reads](server.md#tools-and-resources) to inspect the returned snapshot's objects and links. |

## Authoring metadata in supported profiles

Use the following rules only when the Toolchain advertises support for the
accepted metadata fields. They are not parameters of the current legacy MCP tools.
See the [architecture RFC](llmlang://doc/rfc.md) for the adoption boundary.

- Link a concise purpose and applicable guarantees to a function through
  `FUNCTION_DESCRIPTION_LINKS`, even for private functions. Reuse matching
  text and add another link for a distinct use.
- Set `function_description_hash` when authoring an interface or export.
  Describe the operation at that boundary rather than creating duplicate code.
- When a helper contract derives a requirement from a caller, fill
  `caller_derivations` with the exact caller and contract references and
  explain the relationship. Include exact rule links when known. Do not
  present the explanation as a proof or a verbatim user request.

## Build, install, and run the server as a daemon

This procedure builds the server, installs it under `~/.local/bin`, and runs
it as a systemd user service on the default loopback port 8765. It was
validated end to end on Linux with a systemd user manager. The
[server guide](server.md#build-and-connect) remains the reference for every
flag; [toolchain environment](toolchain-environment.md) explains the
verifier executables and the client session model.

### Prerequisites

- A Rust toolchain with Cargo, and `rustc` on `PATH` or in `RUSTC` for
  native builds.
- For scalar verification, Boogie with its .NET runtime (`DOTNET_ROOT`) and
  Z3. [Verifier executables](toolchain-environment.md#verifier-executables)
  lists the resolution order and the pinned versions; the service receives
  them through the tools environment file described under
  [verifier toolchain environment](#verifier-toolchain-environment).
- Python 3.10 or newer for the bundled client, and a user service manager
  (`systemctl --user`).

### Build

From the repository root:

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
```

The executable is `draft/build/server/target/debug/llmlang-server`. Pass
`--release` for a build you plan to run every day; the executable then lands
in `draft/build/server/target/release/llmlang-server`.

### Install

```sh
mkdir -p ~/.local/bin
install -m 755 draft/build/server/target/debug/llmlang-server ~/.local/bin/llmlang-server
```

Keep `~/.local/bin` on `PATH` so the service and the examples below resolve
the binary by name. The checkout remains the source for rebuilds and the
home of the bundled Python client.

### Token

A daemon refuses to start without `LLMLANG_MCP_TOKEN` in its environment,
and the value must be nonempty visible ASCII. The server keeps only a digest
and removes the variable from its own environment, so build and verifier
subprocesses never see the token. Generate one and keep it in a private
file for the service; never commit it:

```sh
umask 077
printf 'LLMLANG_MCP_TOKEN=%s\n' "$(openssl rand -hex 32)" > ~/tmp/llmlang-server.env
```

The umask keeps the file owner-only (mode `0600`).

### State directory

The server creates its state directory with owner-only permissions. An
existing directory must already be private to its owner (mode `0700`);
startup otherwise fails with
`AccessDenied: state directory must be private to its owner`. The directory
also holds an exclusive lock, so a second server cannot share it. This
procedure uses `~/tmp/llmlang-server`.

### Verifier toolchain environment

The daemon resolves the verifier tools from its own environment on every
call: scalar verification refuses to run without Boogie and Z3, Boogie
receives the resolved Z3 path as its prover, the in-process SMT session
spawns the same Z3, and native builds pick the compiler from `RUSTC` or
from `PATH`. A token-only daemon therefore cannot run scalar verification
or the SMT-backed checks. Export the tool paths in a second environment
file next to the token file, using absolute paths — systemd does not
expand `$HOME` inside environment files:

```sh
umask 077
cat > ~/tmp/llmlang-server-tools.env <<'EOF'
DOTNET_ROOT=/home/you/.dotnet
BOOGIE=/home/you/.dotnet/tools/boogie
Z3=/usr/bin/z3
RUSTC=/home/you/.cargo/bin/rustc
EOF
```

A daemon that lacks these variables fails at verification time, before any
contract is checked: `verify_workspace` returns `VerificationFailed` with
message `scalar verification returned ERROR` and a diagnostic naming the
tools it could not locate, for example `Boogie was not found through the
BOOGIE environment variable or as boogie on PATH; scalar verification
requires Boogie 3.5.5 with .NET and Z3 4.13.3`, followed by the install
commands. A failed version probe reports the executable path together with
the version string the tool printed. `build_package` cannot find
`rustc`. A live MCP run on 2026-12-03 caught exactly this failure after a
daemon started with the token-only unit. The fix is to add the tools
environment file to the unit, reload, and restart:

```sh
systemctl --user daemon-reload
systemctl --user restart llmlang-mcp.service
```

### Run as a systemd user service

Create `~/.config/systemd/user/llmlang-mcp.service`:

```ini
[Unit]
Description=LLMLang MCP daemon
After=network.target

[Service]
Type=exec
UMask=0077
# The first file carries the token; the second carries the verifier and
# compiler tool paths.
EnvironmentFile=%h/tmp/llmlang-server.env
EnvironmentFile=%h/tmp/llmlang-server-tools.env
ExecStart=%h/.local/bin/llmlang-server --daemon --listen 127.0.0.1:8765 --state-dir %h/tmp/llmlang-server
Restart=on-failure
RestartSec=3s
KillMode=mixed

[Install]
WantedBy=default.target
```

The [service template](../build/server/llmlang-server.service.template)
comments out the `User`, `Group`, `StateDirectory`, and
`StateDirectoryMode` keys because they configure a system-wide deployment,
and `WantedBy=default.target` starts the unit with the user manager.
Enable and start it:

```sh
systemctl --user daemon-reload
systemctl --user enable --now llmlang-mcp.service
```

A user service stops when the user's last session ends. Run
`loginctl enable-linger` once so the daemon keeps running without an active
session. Manage it with `systemctl --user status llmlang-mcp.service`,
`systemctl --user restart llmlang-mcp.service`, and
`journalctl --user -u llmlang-mcp.service`. The daemon treats SIGTERM and
SIGINT as graceful shutdowns, so a plain `systemctl --user stop` drains
cleanly.

### Check the daemon

With the token loaded, list the tools over HTTP:

```sh
set -a; . ~/tmp/llmlang-server.env; set +a
python3 draft/build/server/mcp_client.py tools/list --url http://127.0.0.1:8765/mcp
```

The daemon advertises eight tools: `create_package`, `import_package`,
`open_workspace`, `inspect_workspace`, `apply_change_set`,
`verify_workspace`, `commit_workspace`, and `build_package`. (The
`upgrade_server` tool belongs to the optional
[upgrade supervisor](server.md#upgrade-through-mcp), not to this daemon.)
Each client invocation opens its own MCP session; for related requests in
one session, use `connect_http`.
[Sessions](toolchain-environment.md#mcp-sessions-with-the-bundled-client)

### System service

For a system-wide daemon with a dedicated account, uncomment the `User`,
`Group`, `StateDirectory`, and `StateDirectoryMode` lines in
[the service template](../build/server/llmlang-server.service.template),
switch `WantedBy` to `multi-user.target`, and move the executable and
state paths to system locations. The comment in the template spells out
the full set, and [the server README](../build/server/README.md#run-the-daemon-with-systemd)
walks through the deployment.

## Run the Python MCP client

Build and start the daemon separately. From the repository root, use the
bundled Python 3.10+ client with the daemon's MCP URL and the same
`LLMLANG_MCP_TOKEN` in the client environment.
[Build and connection instructions](server.md#build-and-connect) · [CLI and API reference](../build/server/README.md#python-mcp-client)

```sh
url=http://127.0.0.1:8765/mcp
python3 draft/build/server/mcp_client.py tools/list --url "$url"
python3 draft/build/server/mcp_client.py resources/templates/list --url "$url"
```

Use the Python API to create a package and read the workspace.

```sh
PYTHONPATH=draft/build/server python3 - "$url" <<'PY'
import json
import sys

from mcp_client import connect_http

with connect_http(sys.argv[1]) as client:
    result = client.call_tool("create_package", {
        "name": "answer", "language_version": "0.1.0.0.0",
    })
    if result.get("isError"):
        raise SystemExit(result["content"][0]["text"])
    workspace_id = result["structuredContent"]["workspace_id"]
    resource = client.request("resources/read", uri=f"llmlang://workspace/{workspace_id}")
    print(json.dumps(json.loads(resource["contents"][0]["text"]), indent=2))
PY
```

## Build and run native examples

Use a Linux x86-64 checkout with Rust 1.85.1 or newer, the
`x86_64-unknown-linux-gnu` Rust target, Cargo, a native linker, and GNU
`objcopy`. The repository test client uses Python 3.10 or newer and
`readelf`. Run these commands from
the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server
```

Use the focused deployment suite to check the checked-in Balance Transfer
executable, the managed C driver, and the relocated exact bundle at O0
and O3. This suite needs Boogie and Z3 for the managed publication checks.

```sh
python3 -B draft/build/server/tests/native_build_e2e.py \
  draft/build/server/target/debug/llmlang-server --suite balance-transfer
```

The suite runs the same argument, output and exit-status cases for each
deployment. Separate exact publications in the same toolchain must
reproduce the binary source tables, result type, and proof outcomes.
Each native build uses its own verified snapshot, which includes the
receipt timestamps. Build the exact driver bundle itself with the
[managed driver command](../examples/0010-balance-transfer/README.md#build-a-relocatable-exact-managed-driver).

The test client starts its own MCP server and builds and runs both Hello World
examples, the calculator, and all five other syscall programs. This workflow uses `rustc` on `PATH`
or from `RUSTC`. Boogie and Z3 are needed for the scalar workflow
below.

To inspect the evidence for a native example, open a workspace on the
imported snapshot and call `verify_workspace` at its exact revision.
Look for `primitive_boundaries` in the verification report. Pass
`run_process_cases: true` when you also want the server to run the
entry point's recorded cases. [Native assumptions and process evidence](server.md#read-native-primitive-assumptions)

To build one package, connect your MCP client to the running daemon. Pass
absolute package paths on the server filesystem.
[Client configuration and handshake](server.md#build-and-connect)

1. Read the example's `manifest.json`. Match each package name and binding
   version against the [package inventory](../packages/README.md).
2. Call `import_package` with each dependency's absolute directory path
   in dependency order. For the current `stdlib`, import `builtin`,
   `syscalls`, `darwin_io`, and `stdlib` under `draft/packages`.
   Syscall Echo and Copy require `libc` after those packages.
   TCP echo imports `linux_net` from `draft/packages/linux_net`.
3. Import the example directory and use its returned `snapshot_id` as the
   `snapshot_id` argument to `build_package`. Set `target` to
   `linux-x86_64`. For the Hello World package that uses `stdlib::io`,
   the same snapshot also builds with `macos-aarch64` on Apple Silicon.
4. Run the file at the returned `artifact` path. Both Hello World examples
   write `Hello, world!` followed by a newline and exit with status 0.
   For executables, the returned `debug_artifact` is the companion debug file.

| Examples | Package path |
| --- | --- |
| Hello World through `stdlib::io` | `draft/examples/0001-hello-world` |
| [Echo command-line arguments](../examples/0002-echo/README.md) | `draft/examples/0002-echo` |
| [Balance Transfer](../examples/0010-balance-transfer/README.md) | `draft/examples/0010-balance-transfer` |
| Hello World through the Linux write interface | `draft/examples/0009-syscall-hello-world` |
| [Integer Calculator](../examples/0003-calculator/README.md) | `draft/examples/0003-calculator` |
| Syscall programs for echo, copy, pipe readiness, child exit, and TCP echo | `draft/examples/0004-syscall-echo` through `draft/examples/0008-syscall-tcp-echo` |

The server builds from the SPG package tables. Native import and build return
`verification_status: "unchecked"`. Report that status separately from any
observed execution results. For a package of your own, open the standard
streams as files with `stdlib::io::open` on `/dev/stdout`, `/dev/stderr`,
and `/dev/stdin` and use `stdlib::io` for regular files;
`syscalls` is the advanced escape hatch for raw ABI work.
[Typical file I/O](native-package-authoring.md#typical-file-io-stdlibio)
· [Example catalog](../examples/README.md) · [Native build example](server.md#build-an-existing-native-program)

## Edit and verify a scalar workspace

Configure the verifier before starting the server. Set
`BOOGIE` and `Z3` as described in the
[server setup](server.md#build-and-connect).

1. Connect to the server and use `tools/list` and `resources/templates/list`
   to discover the interface. For a local session, use the [Python MCP client](#run-the-python-mcp-client).
   Call `create_package` with `language_version: "0.1.0.0.0"`. Keep the returned `workspace_id` and
   `revision`. To test the unified candidate, use the separate
   [conformance build and workflow](server.md#author-a-unified-profile-package)
   with `unified: true` and language version `2.5.8.1.1`.
2. Describe the behavior with typed signatures, contracts, and implementation
   bodies. Submit the batch with `apply_change_set`, the current
   `expected_revision`, and a fresh idempotency key. Direct calls pin the
   exact callee implementation and required contract. Unified package
   calls retain the interface, required contract and signature through
   the declared import slot.
3. Call `verify_workspace` with the returned revision. Check
   `report.report.status` and inspect diagnostics when it differs from
   `VERIFIED`. The report applies to that revision.

Call `commit_workspace` with the same revision to verify and write the package.
The returned snapshot can be passed to `build_package`.
[Structured scalar syntax](lang.md#scalar-mcp-authoring) · [Complete verification example](server.md#verify-a-scalar-workspace) · [Conflict recovery](server.md#recover-from-a-conflict-or-interrupted-request)
