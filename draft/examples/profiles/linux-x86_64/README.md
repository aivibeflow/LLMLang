# Linux x86-64 example selection

Use an empty unified catalog. Import the directories below with
`import_package` in order. The [replay driver](../../../../tools/bootstrap/current_linux_examples.py)
checks every full version and direct import before building the programs.

1. Import `builtin` then `syscalls` from [linux-framing](../../../packages/profiles/linux-framing).
2. Import `stdlib`, `balance_ops` and `calculator_ops` from
   [linux-examples](../../../packages/profiles/linux-examples).
3. Import each program directory here. Build with target `linux-x86_64`,
   passing the restored version and imports as expectations.

The 44-function stdlib extends the 25-function framing selection. The
[search update](../../../reports/implementation-080-stdlib-consumers.md)
retains the fallible join and adds position_iter. The framing and bootstrap applications still select
the original stdlib. The two selections need separate catalogs. Hello
and Echo previously used different stdlib imports. A caller version
alone cannot distinguish those builds.

| Program | Direct imports | Linux checks |
| --- | --- | --- |
| [Hello](0001-hello-world) | stdlib | Five process cases, stale stdlib and build receipt refusals |
| [Echo](0002-echo) | stdlib | Nine process cases, long non-UTF-8 input and reservation failure |
| [Calculator](0003-calculator) | stdlib, calculator_ops | 27 process cases and arithmetic witnesses |
| [Raw greeting](0009-syscall-hello-world) | syscalls | Literal write loop, normal and full output, four injected results |
| [Balance Transfer](0010-balance-transfer) | stdlib, balance_ops | 14 process cases and arithmetic witnesses |

## Reproduce

From the repository root on Linux x86-64 with Git, Rust, strace and the
server verification tools available, use a fresh output directory.

```sh
cargo build --locked --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -B tools/bootstrap/current_linux_examples.py draft/build/server/target/release/llmlang-server /tmp/llmlang-examples --regenerate
```

The optional `--regenerate` step reauthors the eight new publications
with ordinary MCP changes, verification and commit. It first recreates
the prior 43-row selection, then updates the four stdlib imports. Use
`--author-store sqlite` for SQLite authoring. It compares every
package file except the two run-specific verification history files.

If caller imports fail because their call obligations have gone stale,
use `--refresh-consumers` in place of `--regenerate`. This mode imports
the active providers into an empty store and reissues Hello, Echo,
Balance Transfer and Calculator through MCP. It rejects changes outside
the verification obligations, run histories and their indexes. It keeps
the generated packages under `WORK/generated` and replays clean Git
copies of those packages. The checked-in directories stay untouched.
Use a separate work directory for each author store.

Replay clones each package with Git, checks all files, restores the
ten selections in fresh File and SQLite stores, and writes build
inputs to `file.json` and `sqlite.json` in the output directory. The SQLite
builds require the File receipts. The driver compares source and semantic
identities, transitive imports, Linux bindings and the original process
rules. It runs the programs at O0 and O3.

The standalone stdlib build reaches builtin directly and through
syscalls. The four stdlib applications reach builtin through syscalls
only. Each application receipt must retain both declared stdlib imports
even when only one edge is linked. The linked binding counts are eight
for Hello, nine for Echo, 29 for Calculator, three for the raw greeting
and 20 for Balance Transfer.

The arithmetic helper packages verify independently. The stdlib remains
partially verified. Entry proofs are conditional on their provider
contracts. Native builds remain unchecked and observed executions cover
only the cases run.

## Remaining labeled programs

The [additional Linux profile](../../../packages/profiles/linux-syscall-examples/README.md)
publishes local decisions, the diagnostic and the address helpers for
0004–0008. Its separate copy preflight tests only argument count.
The five full program entries remain gated. This ten-package
driver compares archived call obligations with selected role names.
An absent role blocks reuse. A matching name alone proves no contract.

* 0004 and 0005 use the owned result of `libc.errno_message`. The
  bounded diagnostic takes a destination slice instead. Copy has a selected
  `stdlib.cstring_from_bytes` role. General stdin, file and pathname arguments
  do not establish the bounded ramfs loan premises. Neither program calls
  `File.read_exact`, which remains gated.
* 0006 needs `pipe2` and `poll`. 0007 needs `fork`, `execve`, `exit`
  and `wait4`.
* 0008 still needs `socket`, `bind`, `listen`,
  `getsockname`, `connect` and `accept`.

The [labeled programs](../../README.md) still supply native builds,
process specifications and historical source comparisons. This profile
does not redirect those consumers.
