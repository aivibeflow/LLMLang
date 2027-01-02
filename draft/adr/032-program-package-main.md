# ADR-032 — Program entry points and process cases

- **Status** — Accepted design
- **Source decisions** — [ADR-032](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/032-program-package-main.md) · [ADR-041](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/041-entry-point-process-cases.md)
- **Scope** — Program startup modes and externally observed process cases.

## Decision

A package is a program for the selected startup mode if and only if it declares the required public interface in its own namespace with a signature permitted for that mode and the interface revision has a valid binding to a concrete implementation in the selected snapshot.

- **Ordinary program startup uses `main`.** The package declares one of the two signatures below. After any required runtime initialization, startup invokes the bound implementation according to the declared signature.
- **Direct entry uses `_entry`.** For embedding and other systems that transfer control directly, the host or platform invokes the bound `_entry` implementation without an additional LLMLang runtime initialization step. The selected startup profile specifies the exact signature, calling convention, return or termination behavior, and native symbol when required. The Toolchain checks the declaration and its binding against that profile at build time.

The two `main` signatures are shown in notation independent of the source dialect.

```text
main() -> ExitStatus
main(args: LaunchArgs) -> ExitStatus
```

`LaunchArgs` is an ordered sequence of user-supplied arguments, each represented as a byte sequence. It excludes the program name and preserves argument boundaries and the original bytes on platforms that supply byte arguments. Conversion to text is explicit. `ExitStatus` is a numeric exit status. The runtime maps it to the platform's process exit code.

In both modes the binding pins the implementation by `ImplHash` and satisfies the signature and contract checks in ADR-020. The entry interface must be public and declared by the selected package. Its implementation may come from a declared dependency. A package may declare both interfaces. The selected startup mode determines which one to resolve. The Toolchain rejects a program build with a diagnostic if the required interface is absent, its signature is incompatible with the selected mode or profile, or its binding is missing, ambiguous, or invalid.

```mermaid
flowchart LR
    P["Selected package in a pinned snapshot"] --> S{"Startup mode"}
    S -->|Ordinary| M["Public main interface revision"]
    S -->|Direct| E["Public _entry interface revision"]
    M --> V["Validate entry interface signature"]
    E --> V
    V --> B["Validated binding"]
    B --> I["Entry point implementation pinned by ImplHash"]
```

The diagram shows how the startup mode selects a public interface for signature validation and how the same binding rules resolve either interface to its implementation.

A process entry using ordinary `main` must be synchronous. Reject an `async` or `effects(suspends)` selected implementation. Startup performs no implicit executor creation or callable adaptation. The runtime reserves no process exit code for task cancellation.

## Executable process cases

### Decision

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

A harness timeout is a process-case failure. It establishes neither task cancellation nor cleanup. Keep `formal_status` and `process_status` separately in the report. Passing
cases supply finite evidence. The aggregate distinguishes process-only
results, passing independent formal proofs, and unresolved native
assumptions. Checked executions establish the recorded observations for
the tested inputs and environment.

## Validation before claiming support

- Resolve `main` and `_entry` to their pinned implementations for the corresponding startup modes, including when an implementation has a different name or comes from a declared dependency. For a package exposing both interfaces, check that each mode selects its expected implementation.
- Exercise both forms of `main` after any required runtime initialization. Check that `LaunchArgs` preserves argument order, boundaries, and non-UTF-8 bytes on Unix and that the runtime maps the numeric status to the platform's process exit code.
- Check that direct entry invokes `_entry` without an additional LLMLang runtime initialization step. Reject a signature that the selected startup mode or profile does not permit.
- Reject program builds when the selected mode's interface is absent, private, only declared by a dependency, unbound, or bound ambiguously or invalidly.
- Resolve the same package in two snapshots with different valid bindings and confirm that each snapshot selects its own pinned implementation.
