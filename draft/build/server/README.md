# Unified package server

The daemon serves MCP Streamable HTTP at `/mcp` and a browser-based SPG
inspector at `/spg`. Start it with Rust and Cargo installed. Set
`LLMLANG_MCP_TOKEN` to an operator-generated bearer token before launching.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
draft/build/server/target/debug/llmlang-server --daemon
```

It listens on loopback by default. Use `--listen IP:PORT` to select a listener.
The Python client can connect to that endpoint or bridge a stdio MCP client.
All authenticated clients have the authority of the daemon's OS user. Package
and artifact paths belong to the daemon's filesystem.

## State

Memory is the active store. Workspaces live for the lifetime of the process.
The catalog discovers current packages in `packages/<package_name>/` using
each directory's `package.pb`. Use `--packages-dir draft/packages` to select
the package directory in this checkout. If the working directory has no
`packages/` and no path is configured, the daemon uses `packages/` under
its state directory. Successful publication writes into the selected package
directory. The package name must match its directory name and contain only
printable ASCII characters. A package that
fails admission stays out of the catalog, and looking it up by name returns
the admission error. Other admitted packages remain available.

A private `--state-dir` keeps build output at a stable path. Without it the
daemon uses a temporary directory.

SQLite implementation is retained for future work. Both the command line
and the Rust server API currently reject attempts to open SQLite before
creating a state directory or database.

## Package workflow

- Use `tools/list` to obtain the live MCP schemas.
- Create an empty unified draft using `create_package` with a package name.
  Open a registered publication by `package_name` with `open_workspace`.
- Import a unified SPG directory with `import_package`. Require the current
  publication identity and imports when replacing it.
- Edit a draft with `apply_change_set` using `expected_revision` and an
  idempotency key. Use unified import slots for dependencies.
- Check the current workspace with `verify_workspace`. Following a
  successful report, `commit_workspace` verifies again before publishing.
- Use `inspect_spg` for the catalog and graph, and
  `find_functions_by_parameter_types` to search visible functions.
- Build a published package by name and target with `build_package`. The
  result provides the resolved inputs for an optional exact replay.

New functions pass through the typed scalar, floating-point, or async
projector, or declare a foreign symbol through an explicit import. The
projectors select types and resolve references from the package. Function
bodies outside those supported forms produce an authoring error.

Verification and native builds replay function bodies through the same
typed projectors used for authoring. Existing package records can still be
inspected in the catalog. Verification or a build returns
`UnsupportedProfile` if a reached function uses an unsupported body or
declares a native resource effect for which the common verifier has no model.

Publication and import identities are taken from verified input data.
Select scalar verification executables through `BOOGIE` and `Z3` or
`PATH`. The backend fingerprints the actual tools. Native compilation uses
`RUSTC` or `PATH`.

Some native operations require operator-supplied review data.
`VERILANG_PRIMITIVE_DECLARATIONS` selects a local declaration JSON file.
`LLMLANG_PRIMITIVE_AUTHORITY` selects the operator-controlled primitive
provider. For reviewed Linux operations, configure `LLMLANG_LINUX_REVIEW`
with the review manifest path, `LLMLANG_LINUX_APPROVAL_DIGEST` with the
approved evidence digest, and `LLMLANG_PRIMITIVE_REVIEW` with the primitive
review directory where needed.
The reviewed native paths also require the applicable explicit configuration
below. Missing review values leave those paths unavailable.

| Review | Configuration |
| --- | --- |
| Local task runtime | `VERILANG_REVIEW_LOCAL_TASK_RUNTIME` |
| Local task entry | `VERILANG_REVIEW_LOCAL_TASK_ENTRY` |
| Local task deferred operations | `VERILANG_REVIEW_LOCAL_TASK_DEFERRED` |
| Local task synchronization | `VERILANG_REVIEW_LOCAL_TASK_SYNCHRONIZATION` |
| Local task handoff | `VERILANG_REVIEW_LOCAL_TASK_HANDOFF` |
| Managed region runtime | `VERILANG_REVIEW_MANAGED_REGION` |
| Freestanding pipe source | `VERILANG_REVIEW_FREESTANDING_PIPE` |

Keep operator configuration and reviewed artifacts under the control of the
daemon operator. Catalog inputs supplied by MCP clients have no authority to
set server review policy.

## Tests

Run `cargo test --locked --manifest-path draft/build/server/Cargo.toml` for
the daemon and unified integration tests. The upstream inline library suites
depend on legacy profiles and fixture catalogs outside this port.
