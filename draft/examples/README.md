# Example implementations

## Rules

For a [task](../../examples), use its ID and slug for the solution directory.
The task defines the observable behavior. Examples 0004–0008 document
their Linux behavior in their own READMEs. Example 0009 implements
[task 0001](../../examples/0001-hello-world.md) with a direct syscall.

Keep application-specific functions, drivers and contracts in the example
package. Its README explains how the implementation meets the requirements
and which parts the checks cover.

## Linux x86-64 example selection

On the [conformance server](../docs/server.md#author-a-unified-profile-package),
import [builtin](../packages/builtin/README.md), [syscalls](../packages/syscalls/README.md)
and [stdlib](../packages/stdlib/README.md) in order with `import_package`.
The [current catalog](../build/server/tests/fixtures/maintained_feature_profiles.json)
lists the expected versions. Only the first two providers are needed for 0009.

| Example | Direct import | Checks |
| --- | --- | --- |
| [0001 · Hello, World!](0001-hello-world/README.md) | stdlib | Output, error handling and stale build inputs |
| [0002 · Echo](0002-echo/README.md) | stdlib | Argument joining, binary data and allocation failure |
| [0003 · Calculator](0003-calculator/README.md) | stdlib | Integer parsing, local arithmetic and process results |
| [0009 · Syscall greeting](0009-syscall-hello-world/README.md) | syscalls | Raw writes, retries and output failure |

## Reproduce

Run these commands from the repository root on Linux x86-64 with Git,
Rust, a C compiler, GNU binutils, liblz4, strace, Boogie, Z3 and the Python Z3
bindings installed. Set the [reference provider and review environment](../build/server/README.md#primitive-provider-policy)
in the same shell. Use a fresh work directory for each run.

```sh
cargo build --locked --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/release/llmlang-server
work=$(mktemp -d)
python3 -B tools/bootstrap/current_linux_examples.py "$server" "$work/programs"
```

The [driver](../../tools/bootstrap/current_linux_examples.py) restores clean
copies of the publications in two fresh Memory sessions. It runs O0 and
O3 builds, records the first build inputs in `unconstrained.json` and
requires those exact inputs for `pinned.json`.
For 0001–0003 it also checks each `stdlib.io` call against the public
prototype and the Linux declaration, layout and type selected for
`stdlib.File` in the pinned provider.

## Linux syscall examples

Each of the five packages below owns its checked functions and a
`linux_main.c` driver. The driver performs the operating system calls.
The LLMLang contracts cover decisions about their inputs and results.
The native tests exercise the complete programs against Linux.

| Example | Behavior |
| --- | --- |
| [0004 · Syscall echo](0004-syscall-echo/README.md) | Copy binary input, retry interrupted calls and handle short writes. |
| [0005 · File copy](0005-syscall-copy/README.md) | Create an exclusive destination and close both files. |
| [0006 · Pipe readiness](0006-syscall-pipe-poll/README.md) | Poll an empty pipe, write a byte and check readiness. |
| [0007 · Child process](0007-syscall-child/README.md) | Launch a child and decode its exit status. |
| [0008 · TCP echo](0008-syscall-tcp-echo/README.md) | Exchange bytes over IPv4 loopback. |

With the server built [above](#reproduce), run the
[syscall driver](../../tools/bootstrap/check_syscall_examples.py).
It checks each package, links the native drivers and runs O0 and O3
executables after discarding the build state.

```sh
python3 -B tools/bootstrap/check_syscall_examples.py "$server" "$work/syscalls"
```

## Balance transfer

[0010 · Balance transfer](0010-balance-transfer/README.md) contains the
accounts, journal, transaction and command-line driver. Its
[build instructions](0010-balance-transfer/README.md#build-on-linux-x86-64)
include an example invocation. The [conservation proof](0010-balance-transfer/prove_transfer.py)
covers totals beyond the range of a single unsigned 64-bit integer.

## Other tasks

[0011 · Atomic publication](../../examples/0011-atomic-publication.md)
is exercised by the [hosted integration fixture](../build/server/tests/fixtures/hosted_typed/0011-atomic-publication)
and its [MCP checks](../build/server/tests/unified_hosted_e2e.py).
