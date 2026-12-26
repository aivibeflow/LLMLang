# Local dependencies of Linux syscall examples 0004–0008

The first three packages and the copy preflight have empty imports.
Restore syscall_example_ops before syscall_entry_flow, pipe_frame, child_frame and stream_frame.
They can be restored together with the [Linux example providers](../../../examples/profiles/linux-x86_64/README.md).
Use an empty unified catalog. The bounded libc publication only exports
`errno_message`. Keep other libc selections in their own catalogs.

| Package | Functions | VersionHash |
| --- | ---: | --- |
| [syscall_example_ops](syscall_example_ops) | 8 | `28dce4556338c343ebfcfc9d1807c9129960c86bcdb9d25cea24c6888a82bbc7` |
| [libc](libc) | 1 | `e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023` |
| [linux_net](linux_net) | 2 | `e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091` |
| [syscall_entry_flow](syscall_entry_flow) | 7 | `fa962602e203f0cfd73dd1ba107de6790990bd61f28a51d2bdc83c30d3494936` |
| [copy_arity](copy_arity) | 1 | `160792bfe8f4d31bd2328f29ac6cbd32cae7ca46be68aec92834a5e389d0cd86` |
| [pipe_frame](pipe_frame) | 5 | `927a82b24b237b9dbf145595bbfd8fc35d4323c1a503f0993e03df4743b00ceb` |
| [child_frame](child_frame) | 5 | `38690e424cef1d3e7610e7d861b53e94b1074dd0e2d882d81516afce866643e8` |
| [stream_frame](stream_frame) | 7 | `3be057dae6580a764d52a8687939dc8ea7c1cbe435496a23dc26a3e09bc13019` |

## Proof boundary

The [scalar bodies and contracts](../../../../tools/bootstrap/syscall_example_steps.py)
take observations by value. The server checks eight body and eight
public refinement obligations. An error sentinel never authorizes
indexing. A caller must retain the original raw result for diagnostics.

* `read_window` distinguishes interruption, rejected counts, EOF and a
  bounded input prefix. `advance` preserves the cursor on EINTR, rejects
  zero or excess progress and bounds the addition by the remaining span.
  Neither proves that foreign code initialized a prefix.
* `diagnostic_errno` negates only words in −4095 through −1. A positive
  result fits four decimal digits. The bounded formatter needs at most
  27 bytes for this subset. The entry proposals pass only the returned
  prefix to stderr. The existing formatter retains its full I64 contract.
* `copy_result` prioritizes transfer failure, then output close failure,
  then input close. `pipe_exchange` checks readiness and byte equality.
  `pipe_result` and `tcp_result` check cleanup outcomes. A result check
  cannot establish which operations ran or who owns a descriptor.
* `wait_result` uses −1 for retry and 1 for a failed status check.
  On a matching positive child the input must fit signed I32. Adding
  2^32 preserves the low 16 bits and permits nonnegative division for
  the signal mask and exit byte. It grants no child continuation.

A TCP caller can now retain the exact by-value `SockaddrIn` prototype.
The server checks the import, selected interface, public and provided
contract, named constructor, declaration, type and Linux SysV layout.
This permits retaining a declaration only. No socket pointer conversion
or foreign call follows from it.

## Entry control flow

The [source and checks](../../../../tools/bootstrap/syscall_entry_flow.py)
compare the named identities of equivalent spellings through MCP.
A terminal scalar result can use a two-arm conditional or a labeled
block with guarded breaks to that exact label and a final value.
No statement may follow the terminal return. A Linux LaunchArgs count
guard followed by an unconditional return uses the existing count
dispatch. Only pure exit dispatch admits process cases here.

* `copy_arity` uses 0005's main signature and first guard. Two arguments
  yield 0 to indicate that conversion could start. Other counts yield 2.
  Five process cases produce TESTED status. They perform no path conversion
  or file operations. Without execution the cases remain pending.
* `syscall_entry_flow` discharges seven body and seven refinement checks.
  All eight imported calls retain the exact selected interface, signature
  and public contract. The direct local call from `diagnostic_fd` to
  `diagnostic_bytes` retains its implementation and contract obligation.
  On encoded errors −4095 through −1 the expected diagnostic has 24–27
  bytes. The fd intent is 2 only for an exact length match and −1 otherwise.
  This proves the decision given the numbers. Agreement with the actual
  formatter is sampled separately and no write is issued.
* `echo_prefix` checks a read observation and bounds a progress step.
  `copy_exit`, `pipe_exit` and `tcp_exit` map supplied operation and
  cleanup results to exit codes. `wait_step` distinguishes child dispatch
  (−2), retry (−1) and status. No marker creates a process continuation.
  These pure calls cannot establish effect order or prove cleanup ran.

For 0006 the separate [pipe frame packet](../../../reports/implementation-080-pipe-frame.md)
covers conditional storage, poll, short-circuit and close decisions.
Its driver restores pipe_frame, syscall_example_ops, builtin and syscalls.
No input number or release flag issues descriptor authority.

For 0007 the [child frame packet](../../../reports/implementation-080-child-frame.md)
covers PID narrowing, exec errors, retry, report validity and status
decoding. A status can be used only after a fresh matching report.
The old child continuation ends on successful image replacement or exit.

The [entry evidence matrix](../../../reports/implementation-080-entry-matrix.md)
links all five archived roots to the independent current selections and
the stream_frame checks for 0004, 0005 and 0008. None of those local
predicates issues permission to access a foreign buffer.

## Why the five program packages remain labeled

The [driver](../../../../tools/bootstrap/check_syscall_examples.py)
resolves the original call obligations by implementation identity,
stages exact available prototypes, and tests ordinary refusals of the
remaining wrappers and program bodies. These are distinct barriers.
A parser refusal by itself gives no evidence about kernel behavior.

| Program | Still required |
| --- | --- |
| 0004 syscall echo | Typed mutable input array, labeled retry loops and slice calls. Prove count and initialization, exclusion of conflicting access, argument confinement and release on every return for stdin, stdout and stderr. |
| 0005 syscall copy | Typed argv conversion and cleanup branches. Prove both pathname extents and lifetimes through openat, fresh descriptor and close obligations, prefix effects on failure and the transfer premises above. Arbitrary paths do not imply the bounded ramfs profile. |
| 0006 pipe poll | Selected pipe2 and poll contracts, two-slot descriptor output and ownership on success, pollfd layout, extent and revents frame, byte loans, short-circuit order and exactly-once cleanup on each path. |
| 0007 child | Selected fork, execve, exit and wait4 contracts, separate parent and child continuations, argv and environment lifetimes, failure-only return from exec, exit divergence, matching wait identity and initialized status on successful reap. |
| 0008 TCP echo | Selected socket, bind, listen, getsockname, connect and accept contracts, address conversion, in/out length bounds and nullable arguments, descriptor ownership, byte transfer frames and conditional cleanup. |

The original programs do not call File.read_exact. Its release remains
separately gated. The five approved scalar descriptor operations cover
none of the twelve missing wrappers. No new kernel or foreign assumptions
are registered here.

## Reproduce on Linux x86-64

Use a fresh work path with the normal server verification tools, Git and
Rust available. From the repository root run

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_syscall_examples.py draft/build/server/target/debug/llmlang-server /tmp/llmlang-syscall-examples
```

Regeneration compares all files except the two run-specific verification
history files. Clean Git restore checks all files, including history.
The driver restores six packages in File and SQLite, rechecks the local
proofs and builds the three new publications at O0 and O3. The native
[checks](../../../../tools/bootstrap/syscall_example_witness.rs) use separate
executables because standalone Rust libraries share a crate identity.
The scalar executable passes all 4,095 errno values to the diagnostic
executable as signed little-endian words. These runs observe examples of
the local operations. Native builds remain unchecked. No program entry
is published or executed by this driver.


Run the entry checks separately in a fresh directory.

```sh
python3 -Bu tools/bootstrap/syscall_entry_flow.py draft/build/server/target/debug/llmlang-server /tmp/llmlang-syscall-entry
```

The driver reauthors and commits both publications, compares semantic
files and restores the first five packages from clean Git checkouts on File
and SQLite. It rechecks proofs and cases and compares exact build
inputs across stores at O0 and O3. The [native witnesses](../../../../tools/bootstrap/syscall_entry_witness.rs)
check formatter output, descriptor intent and control decisions. The
driver also rejects invalid branches, a changed length calculation,
a false process expectation, an incorrect import and stale build inputs.
