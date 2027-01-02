# 0003 — Integer Calculator

[Task 0003](../../../examples/0003-calculator.md) uses the unified Linux x86-64
[entry](functions.dump). Follow the [import order and replay instructions](../README.md#linux-x86-64-example-selection).
The same package contains the four arithmetic functions. Its only direct dependency is [stdlib](../../packages/stdlib).

| Requirements | Implementation |
|---|---|
| R-0003-01, R-0003-10 | Read from `stdlib::io::stdin()` with `stdlib::io::read` through the first LF or EOF. Split the record on spaces, tabs and CR, and require exactly three tokens. |
| R-0003-02, R-0003-03 | Parse optional signs and ASCII decimal digits with checked accumulation. Dispatch only the four supported operators. |
| R-0003-04 to R-0003-07 | Use checked signed 64-bit operations. Division truncates toward zero. Zero divisors and arithmetic overflow produce distinct failures. |
| R-0003-08, R-0003-09 | Use `stdlib::io::write_all` to send the canonical decimal result and LF to stdout with status 0, or the specified diagnostic and LF to stderr with status 1. |

The four arithmetic functions are called through exact SPG pins. Their
formal contracts check signed arithmetic, truncation toward zero,
division by zero and overflow over the full input domain. The solver also
proves six public `function_case` rules without running the program.

| Function | Inputs | Expected outcome |
|---|---|---|
| `add` | `9223372036854775807`, `1` | `ArithmeticOverflow` |
| `sub` | `2`, `5` | `-3` |
| `mul` | `0`, `-9223372036854775808` | `0` |
| `div` | `-7`, `2` | `-3` |
| `div` | `1`, `0` | `DivisionByZero` |
| `div` | `-9223372036854775808`, `-1` | `ArithmeticOverflow` |

The entry's 27 [process cases](contract_rules.dump) check parsing,
decimal formatting, stream selection and exit status when execution is enabled.
[Verify the workspace](../../docs/server.md#verify-executable-contracts)
