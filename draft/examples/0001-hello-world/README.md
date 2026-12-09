# 0001 — Hello, World!

The function body for [Task 0001](../../../examples/0001-hello-world.md) is in
[`functions.json`](functions.json). Import `builtin`, `syscalls`,
`darwin_io`, and `stdlib/0.9.42` from `draft/packages` in that order.
Import this package once and pass its snapshot ID to `build_package` with
`linux-x86_64` or `macos-aarch64`.

| Requirements | Implementation |
|---|---|
| R-0001-01 to R-0001-03 | `main()` sends the exact UTF-8 greeting and line feed to `stdlib::io::stdout()` through `stdlib::io::write_all` and returns zero on success. |
| R-0001-04 | `main()` returns 1 if writing fails. |
| R-0001-05 | The entry point takes no launch arguments and reads no input. |

The entry contract in [contract_rules.json](contract_rules.json) checks the
exact greeting, stderr and exit status, including ignored input and failed
stdout. [Verify the workspace](../../docs/server.md#verify-executable-contracts)

The [native MCP test](../../build/server/tests/native_build_e2e.py) builds and
executes the package, checks the exact output with and without arguments
or input, and tests the write failure with `/dev/full`. Native imports and
builds report verification status `unchecked`.
