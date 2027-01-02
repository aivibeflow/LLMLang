# LLMLang agent bootstrap

## Documentation over MCP

Read the full [documentation index](index.md) first. The MCP `initialize`
response includes it in `result.instructions`; if your client shows the
whole index, do not request it again. If the client hides or truncates the
instructions, call `resources/read` with the
[documentation index URI](llmlang://doc/index.md). The index pairs each
bundled URI with its checkout path.

Related MCP guides: [Server guide](llmlang://doc/server.md) ·
[Language reference](llmlang://doc/lang.md) · [Examples](llmlang://doc/examples.md) ·
[Native package authoring](llmlang://doc/native-package-authoring.md) ·
[Example publishing](llmlang://doc/example-publishing.md) ·
[Toolchain environment](llmlang://doc/toolchain-environment.md) ·
[Architecture RFC](llmlang://doc/rfc.md).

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
| Edit an existing scalar package over MCP | Follow [Edit an existing scalar package](edit-package.md). |
| Create and verify a new scalar workspace over MCP | Follow [Edit and verify a scalar workspace](#edit-and-verify-a-scalar-workspace). |
| Install the server and run it as a daemon | Follow [Build, install, and run the server as a daemon](#build-install-and-run-the-server-as-a-daemon). |
| Inspect a checked-in package | Import its dependencies and the package on the [conformance server](server.md#author-a-unified-profile-package), then call [`inspect_spg`](server.md#tools-and-resources) with the returned `package_name`. |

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
mkdir -p ~/.local/bin ~/.config/systemd/user ~/tmp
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

For the project default `trust` verification policy, add
`--config %h/tmp/llmlang-mcp-config.json` to `ExecStart` and put
`{"verification_policy":"trust"}` in that file. Respect explicit policies
and required fresh checks. The user unit uses the default memory store.
To keep workspaces across
restarts, select a [persistent store](server.md#choose-the-state-store)
in `ExecStart`. Enable and start the unit with the user manager.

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

With the token loaded, retrieve just the `create_package` schema over HTTP:

```sh
set -a; . ~/tmp/llmlang-server.env; set +a
python3 draft/build/server/mcp_client.py tools/list --url http://127.0.0.1:8765/mcp |
  jq '.tools[] | select(.name == "create_package") | .inputSchema'
```

Check the `create_package` input schema in `tools/list` for the `unified`
option before working with checked-in packages. The optional
[upgrade supervisor](server.md#upgrade-through-mcp) adds `upgrade_server`.
Each client invocation opens its own MCP session. Use `connect_http` for
related requests in one session.
[Sessions](toolchain-environment.md#mcp-sessions-with-the-bundled-client)

### System service

For a system-wide daemon, adapt the
[system service template](../build/server/llmlang-server.service.template)
for the dedicated account and installed executable. Follow the
[deployment instructions](../build/server/README.md#run-the-daemon-with-systemd).

## Run the Python MCP client

Build and start the daemon separately. From the repository root, use the
bundled Python 3.10+ client with the daemon's MCP URL and the same
`LLMLANG_MCP_TOKEN` in the client environment.
[Build and connection instructions](server.md#build-and-connect) · [CLI and API reference](../build/server/README.md#python-mcp-client)

Set the daemon URL for the examples below:

```sh
url=http://127.0.0.1:8765/mcp
```

If you do not have the full index from `initialize`, print it with the CLI:

```sh
python3 draft/build/server/mcp_client.py resources/read \
  '{"uri":"llmlang://doc/index.md"}' --url "$url" |
  jq -r '.contents[0].text'
```

After checking the `create_package` schema as above, use the Python API
to create a package and read the workspace.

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

Use Linux x86-64, Rust 1.85.1 with the `x86_64-unknown-linux-gnu` target,
Git, a C compiler, GNU binutils, liblz4, strace, Python 3.10 or newer,
Boogie, Z3 and its Python bindings. Set the [reference provider and review environment](../build/server/README.md#primitive-provider-policy)
before running these commands at the repository root. The
[package suite](../build/server/tests/native_build_e2e.py) takes both
the default server and the [conformance server](server.md#author-a-unified-profile-package).

```sh
manifest=draft/build/server/Cargo.toml
bin=draft/build/server/target/debug
cargo build --locked --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
cp "$bin/llmlang-server" "$bin/llmlang-server-conformance"
cargo build --locked --manifest-path "$manifest" --bin llmlang-server
python3 -B draft/build/server/tests/native_build_e2e.py "$bin/llmlang-server" \
  --conformance "$bin/llmlang-server-conformance" --suite packages
```

To run only the Balance Transfer checks, replace `--suite packages`
with `--suite balance-transfer`. The test authors the package in Memory, then
imports a clean Git copy into a second Memory session. It replays the proofs
and checks native calls and CLI behavior at O0 and O3. To build a runnable bundle, follow the
[driver instructions](../examples/0010-balance-transfer/README.md#build-on-linux-x86-64).

Each example also has a focused workflow.

| Examples | How to build |
| --- | --- |
| [Hello World, Echo, Calculator and the raw greeting](../examples/README.md#linux-x86-64-example-selection) | Import `builtin` and `syscalls`, then `stdlib` for 0001–0003. Import the selected example and build its executable. |
| [Linux syscall examples 0004–0008](../examples/README.md#linux-syscall-examples) | Import the example directly, build a C shared library and link its local `linux_main.c` driver. |
| [Balance Transfer](../examples/0010-balance-transfer/README.md) | The package's build script checks the publication and links its CLI to the shared library. |

For an individual build, connect to the conformance server and pass absolute
paths to `import_package`. Call `build_package` with the returned
`package_name`, target `linux-x86_64` and the package's `version_hash`
and `imports` as `expected_version_hash` and `expected_imports`.
Use `artifact_kind: "c_shared"` for a shared library. See the
[native build example](server.md#build-an-existing-native-program).

Build and import without a policy report `verification_status: "unchecked"`. Open a workspace
by package name and call `verify_workspace` at its exact revision.
Pass `run_process_cases: true` to exercise the entry point's recorded
cases. Report formal results, [native assumptions](server.md#read-native-primitive-assumptions)
and observations separately.

For your own programs, use `stdlib::io::stdin()`, `stdout()` and `stderr()`
to obtain owned handles. Use `stdlib::io::open` for
[regular files](native-package-authoring.md#typical-file-io-stdlibio).

## Edit and verify a scalar workspace

This workflow starts from an empty package. For an existing package, use
the [edit guide](edit-package.md).

Configure the verifier before starting the server. Set
`BOOGIE` and `Z3` as described in the
[server setup](server.md#build-and-connect).

1. Connect to the server and select each needed schema by name from
   `tools/list`. For a local session, use the [Python MCP client](#run-the-python-mcp-client).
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
Pass the returned `package_name` to `build_package` for a unified publication
or `snapshot_id` for a historical profile.
[Structured scalar syntax](lang.md#scalar-mcp-authoring) · [Complete verification example](server.md#verify-a-scalar-workspace) · [Conflict recovery](server.md#recover-from-a-conflict-or-interrupted-request)
