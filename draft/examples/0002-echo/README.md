# 0002 — Echo

[Task 0002](../../../examples/0002-echo.md) uses the unified Linux x86-64
[entry](functions.dump). Follow the [import order and replay instructions](../README.md#linux-x86-64-example-selection).

| Requirements | Implementation and contract |
| --- | --- |
| R-0002-01 and R-0002-02 | `LaunchArgs` supplies opaque argument bytes in order and excludes the executable name. |
| R-0002-03, R-0002-04 and R-0002-07 | The entry joins argument positions with one space, including empty positions, and appends exactly one LF. |
| R-0002-05 and R-0002-06 | The entry obtains stdout through `stdlib::io::stdout()` and writes through `stdlib::io::write_all`, which advances after short writes and retries interruption. The entry returns zero on success and a nonzero status on failure. |

The [process cases](contract_rules.dump) check exact byte streams and exit
status, including empty arguments, embedded whitespace, non-UTF-8 bytes
and failing stdout. [Verify the workspace](../../docs/server.md#verify-executable-contracts)
