# ADR-041 — Record executable entry-point observations as process cases

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Finite process evidence for the ordinary entry point
- **Related decisions** — [Program entry point](032-program-package-main.md) · [Unified compilation and verification](039-unified-compilation-and-contract-verification.md) · [Native assumptions](040-native-primitive-contracts.md)
- **Design source** — [RT-10 conformance and differential testing](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md)

## Context

The example programs specify exact observable input and output cases.
Their finite observations can be checked through the same package API
that proves scalar function contracts.

## Decision

Store each case in the existing `CONTRACT_RULES` table. The row uses
`kind = process_case`, an object in `predicate`, and no `error_label` or
`check_boundary`. The composite key remains `(contract_hash, rule_hash)`.
The rule hash covers the kind and entire predicate using the ordinary
rule identity encoding. A case can belong to the provided or public
contract of the selected ordinary Linux x86-64 `main` binding. Callable
function contracts and exact call requirements cannot carry process cases.

| Predicate field | Type and constraint |
| --- | --- |
| `id` | Nonempty string, unique across the selected entry point's cases. |
| `requirements` | Nonempty array of distinct nonempty strings identifying the requirements exercised. |
| `args` | Ordered array of lowercase hexadecimal Unix argument bytes. Each argument excludes NUL and the executable name. |
| `stdin` | Lowercase hexadecimal input bytes. |
| `stdout_sink` | `capture`, `full` for Linux `/dev/full`, or `broken_pipe` for a pipe without a reader. |
| `stdout` | Exact lowercase hexadecimal bytes when the sink is `capture`. Omit for failing sinks. |
| `stderr` | Optional exact lowercase hexadecimal bytes, required for exit code zero. |
| `exit` | An integer code in 0–255 or `nonzero`. Failing sinks cannot expect code zero. `nonzero` also admits termination by SIGPIPE with the broken-pipe sink. |

Each byte takes two hexadecimal digits. An empty string represents an
empty input or output. Requirement IDs are traceability metadata.

Both `verify_workspace` and `commit_workspace` accept an optional Boolean
`run_process_cases` that defaults to false. Without it, applicable cases
remain pending. With permission and sufficient formal evidence under the
publication policy, the server compiles the exact workspace revision
and runs each case in a temporary working directory with an empty
environment and time and output limits. Execution uses the server user's
permissions. The report identifies the exact implementation, contract,
rule, target and observations. A mismatch or timeout prevents publication.

Keep `formal_status` and `process_status` separately in the report. Passing
cases supply finite evidence. The aggregate distinguishes process-only
results, passing independent formal proofs, and unresolved native
assumptions. Checked executions establish the recorded observations for
the tested inputs and environment.
