# Candidate Example Implementations

Use the [current Linux x86-64 selection](profiles/linux-x86_64/README.md)
for both greetings, Echo, Calculator and Balance Transfer with the unified
MCP server. It includes the import order and clean restore checks.

The original labeled programs below remain in use by the native MCP
build suite and archival comparisons. Their `functions.json` debug dumps
include each function's `canonicalBody`.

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
`stdlib::io::stdout` and `write_all`. Import `draft/packages/builtin`,
`draft/packages/syscalls`, and `draft/packages/stdlib` before the example.
[0009-syscall-hello-world](0009-syscall-hello-world/README.md) writes the same
greeting directly through `syscalls.write`.

[0003-calculator](0003-calculator/README.md) reads one integer expression
from standard input and reports its result or diagnostic. Import
`draft/packages/builtin`, `draft/packages/syscalls`, and `draft/packages/stdlib`
before importing the calculator.

[0010-balance-transfer](0010-balance-transfer/README.md) reconciles two
candidate balances with a journal entry before publishing the transfer.
Import `draft/packages/builtin`, `draft/packages/syscalls`, and `draft/packages/stdlib`
before this v15 package. The [exact managed example](0010-balance-transfer/README.md#build-a-relocatable-exact-managed-driver)
uses the supported System V C driver on Linux x86-64. Its bundle includes
the exact publication for [replay in a fresh MCP catalog](0010-balance-transfer/README.md#replay-the-same-exact-publication).

[0011-atomic-publication](../../examples/0011-atomic-publication.md) publishes a
payload between scoped threads. Its [checked-in SPG fixture](../build/server/tests/fixtures/0011-atomic-publication/README.md)
is part of the native concurrency suite. The suite publishes the hosted-thread
`builtin` binding `1.2`, rechecks the bounded proof after fresh import, and
runs the library probe at O0 and O3.

The [completion worker package](../build/server/tests/fixtures/completion_work)
publishes two existing worker bodies and the scalar completion decisions
under the unified profile. Its [MCP replay](../build/server/tests/unified_completion_work_e2e.py)
checks the Git package and runs it on the local executor. The
[hosted program](../build/server/tests/completion_wait_e2e.py) retains
the task handles, waits and cancellation operations. The
[unified hosted selection](../build/server/tests/fixtures/hosted_typed)
publishes the same four bodies, the 0011 probe and their thirteen Linux
builtin operations. The [MCP replay](../build/server/tests/unified_hosted_e2e.py)
checks the retained assumptions and bounded atomic proof, then runs
the native witnesses with unchecked status. See the
[provider inventory and proof limits](../../plan-adr.md#live-completion-workers-and-hosted-providers-005-018-adr-052-adr-053-adr-070).
Task 0012 remains a proposed queue problem.

See the [library package catalog](../packages/README.md) for published binding versions and dependencies.

## Linux syscall program packages

Each program has a public `main` interface whose selected binding points to its
entry implementation. Copy takes `LaunchArgs`. The other four programs
have a parameterless `main`. All return `ExitStatus`.

| Package | Scenario |
|---|---|
| [0004-syscall-echo](0004-syscall-echo/functions.json) | Copy standard input to standard output, including short writes and interrupted calls. |
| [0005-syscall-copy](0005-syscall-copy/functions.json) | Copy a file to a new path, close both descriptors, and report I/O errors. |
| [0006-syscall-pipe-poll](0006-syscall-pipe-poll/functions.json) | Check pipe readiness before and after writing a byte. |
| [0007-syscall-child](0007-syscall-child/functions.json) | Launch a child, wait for it, and return the child's exit status. |
| [0008-syscall-tcp-echo](0008-syscall-tcp-echo/functions.json) | Exchange a byte-exact payload on IPv4 loopback using `linux_net` for the socket address. |

The manifest of each program selects binding version `39` from `syscalls`.
A caller of the SPG graph loader registers the dependency graph under that
exact version. A native function body contains only its source block.
The server recovers the entry signature through the function's signature-table reference.
It checks the caller, callee, and required contract in each call
compatibility obligation against the block and selected dependency bindings. Their binary and ProtoJSON dumps include all thirteen tables.

The [native MCP build test](../build/server/tests/native_build_e2e.py) imports and
builds these packages on Linux x86-64, then runs both Hello World examples,
the calculator, the balance transfer, and the five syscall programs. The scenarios check exit status, binary I/O, Linux error diagnostics,
and partial file contents after a write failure. Build artifacts are stored in
server state.
