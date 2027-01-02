# 0001 — Hello, World!

[Task 0001](../../../examples/0001-hello-world.md) uses the unified Linux x86-64
[entry](functions.dump). Follow the [import order and replay instructions](../README.md#linux-x86-64-example-selection).

| Requirements | Implementation |
|---|---|
| R-0001-01 to R-0001-03 | `main()` sends the exact UTF-8 greeting and line feed to `stdlib::io::stdout()` through `stdlib::io::write_all` and returns zero on success. |
| R-0001-04 | `main()` returns 1 if writing fails. |
| R-0001-05 | The entry point takes no launch arguments and reads no input. |

The entry contract in [contract_rules.dump](contract_rules.dump) checks the
exact greeting, stderr and exit status, including ignored input and failed
stdout. [Verify the workspace](../../docs/server.md#verify-executable-contracts)
