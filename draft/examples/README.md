# Candidate Example Implementations

The packages below build and run through the native MCP server. Each function
body is available as `canonicalBody` in the package's `functions.json` debug dump.

## Rules

- Each solution directory has the same task ID and slug as its task statement.
- The task statement in `/examples/` is authoritative. Implementations must not weaken or redefine its requirements.
- Keep implementation-specific decisions here; promote any externally observable behavior change to the task statement first.
- Include a requirement-to-code mapping and test status.
- Do not label a solution compiled, tested, or verified unless the corresponding tool actually ran and produced evidence.

## Task contracts

The program packages for [Hello World](0001-hello-world/README.md),
[Echo](0002-echo/README.md), [Calculator](0003-calculator/README.md), and
[Balance Transfer](0010-balance-transfer/README.md) link each task
requirement to an executable observation stored in `contract_rules.json`.
Calculator and Balance Transfer also have formal contracts on their
computation functions. [Verify the exact workspace revision](../docs/server.md#verify-executable-contracts)

## Native package example

[0001-hello-world](0001-hello-world/README.md) writes its greeting through
[`builtin.write`](../packages/builtin/README.md).
[0009-syscall-hello-world](0009-syscall-hello-world/README.md) writes the same
greeting through `linux.syscalls.write`. Import `draft/packages/builtin` first, then import `draft/packages/linux.syscalls`
before the syscall variant.

[0003-calculator](0003-calculator/README.md) reads one integer expression
from standard input and reports its result or diagnostic. It uses the same
import order as the syscall variant.

[0010-balance-transfer](0010-balance-transfer/README.md) reconciles two
candidate balances with a journal entry before publishing the transfer. It
is the structure-edition example (`1.5.8.0.0`, SPG v11) with real `Account`
values; import `draft/packages/builtin-classes` (the structure-edition
`builtin` 0.4.0 subset) before this package. The scalar example packages
stay on edition `1.5.7.0.0` and import `draft/packages/builtin`.

See the [library package catalog](../packages/README.md) for package versions and dependencies.

## Linux syscall program packages

Each program has a public `main` interface bound to its implementation in the
package's selected version. Copy takes `LaunchArgs`. The other four programs
have a parameterless `main`. All return `ExitStatus`.

| Package | Scenario |
|---|---|
| [0004-syscall-echo](0004-syscall-echo/functions.json) | Copy standard input to standard output, including short writes and interrupted calls. |
| [0005-syscall-copy](0005-syscall-copy/functions.json) | Copy a file to a new path, close both descriptors, and report I/O errors. |
| [0006-syscall-pipe-poll](0006-syscall-pipe-poll/functions.json) | Check pipe readiness before and after writing a byte. |
| [0007-syscall-child](0007-syscall-child/functions.json) | Launch a child, wait for it, and return the child's exit status. |
| [0008-syscall-tcp-echo](0008-syscall-tcp-echo/functions.json) | Exchange a byte-exact payload on IPv4 loopback. |

The manifest of each program selects version `v6.12` of `linux.syscalls`.
A caller of the SPG graph loader registers the dependency graph for that
version under `v6.12`. A native function body contains only its source block.
The server recovers the entry signature through the function's signature-table reference.
It checks the caller, callee, and required contract in each call
compatibility obligation against the block and selected dependency bindings. Their binary and ProtoJSON dumps include all thirteen tables.

The [native MCP build test](../build/server/tests/native_build_e2e.py) imports and
builds these packages on Linux x86-64, then runs both Hello World examples,
the calculator, the balance transfer, and the five syscall programs. The scenarios check exit status, binary I/O, Linux error diagnostics,
and partial file contents after a write failure. Build artifacts are stored in
server state.
