# Local projection of the five Linux syscall proposals

This follow-up to the [wave 7 inventory](implementation-074-named-catalog.md)
starts at `48b7f47b3b1167b585d2d01dbf49a112e723d3ff`. The 602 labeled
rows and the current selected profiles are unchanged. **Zero of the five
complete entries produced a unified typed body.** No entry was committed,
built or run. The separately authored local checks below use temporary
stores and different contracts.

## First ordinary refusal on both stores

The [replay](../../tools/bootstrap/check_syscall_examples.py) reads each
labeled caller and its exact historical call edges, restores the available
current providers from clean Git copies, and checks their selected
bindings and retained interface hashes. It uses the existing proposed
current call spellings and, for 0004 and 0005, the bounded diagnostic
replacement. Thus these are current proposal diagnostics, not a claim
of byte-for-byte admission of the old source. Each failed change set
left its workspace revision unchanged. The replay checks the full
`ValidationFailed` messages including locations.

| Entry | Full typed body | First failure | Remaining semantic boundary |
| --- | --- | --- | --- |
| 0004 echo | No | scalar body line 2, column 22: expected 1 to 256 initialized elements | The 8192-byte buffer exceeds the existing expansion bound. Mutable I/O frames, retry and release remain open. |
| 0005 copy | No | expected ordered LaunchArgs count and byte dispatch: after the arity guard only ordered argument byte tests and a final status are supported | The next statement converts a pathname with a fallible match. Both path lifetimes, transfer effects and descriptor cleanup remain open. |
| 0006 pipe poll | No | scalar body line 3, column 8: unsupported scalar expression | The signed initializer now lowers. The unsafe pipe2 expression, pipe2 and poll providers, pollfd layout and descriptor ownership remain open. |
| 0007 child | No | scalar body line 2, column 16: expected a scalar literal | The C string is outside scalar literals. Missing fork, execve, exit and wait4 contracts include continuation, divergence, argv lifetime and wait semantics. |
| 0008 TCP echo | No | scalar body line 2, column 20: unsupported scalar expression | The unsafe socket expression precedes the address helper. Missing socket, bind, listen, getsockname, connect and accept contracts include address loans, lengths and cleanup. |

The [existing policy limits](../packages/profiles/linux-syscall-examples/README.md#why-the-five-program-packages-remain-labeled)
still apply even to proposals with no missing provider names.

## What ordinary MCP accepted

The [focused probe](../../tools/bootstrap/check_syscall_projection.py)
checks eight local rows per store. It reads the archived named Protobuf
records, checks the names against the inspected rows and recomputes
signature, semantic BodyHash and ImplHash. File and SQLite must agree
on all eight hashes and canonical texts.

* The 0005 arity rejection followed by two ordered whole-argument
  comparisons and a final status projects to the existing count match.
  Every index must be below the guarded count. Reauthoring the printed
  match retains the implementation. Swapping the overlapping guards
  changes it and fails verification and commit on the two matching
  arguments. Seven process cases per store were TESTED. Separate Linux
  x86_64 runs at O0 on File and O3 on SQLite observed all seven exits
  with empty output on each. Native artifacts remain unchecked.
* The actual 0006 initializer with a local return of `fds[0]` verifies
  `result == -1` with two successful Boogie checks per store. The
  expanded pair gives the same hash. Replacing the pair with zeroes
  stages a different body, fails verification and prevents commit.
  The repeat form only expands a checked literal. It never duplicates
  a call or evaluates a computed operand.
* The six current observation helpers echo_prefix, copy_exit,
  diagnostic_bytes, pipe_exit, wait_step and tcp_exit retain their
  exact text, BodyHash and ImplHash from syscall_entry_flow selection
  `fa962602e203f0cfd73dd1ba107de6790990bd61f28a51d2bdc83c30d3494936`.
  They passed 12 Boogie checks per store. All eight calls retain the
  slot, role, interface, signature and public contract of syscall_example_ops
  `28dce4556338c343ebfcfc9d1807c9129960c86bcdb9d25cea24c6888a82bbc7`.
  The test also retains the actual errno_message interface of libc
  `e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023`.
  Resolution considers all retained revisions before the scalar checker
  validates the used set. A missing path, incompatible overload of
  read_window and attempted scalar use of errno_message all fail.
  The helper proofs grant no authority to perform the observed operations.

| Temporary probe | BodyHash | ImplHash |
| --- | --- | --- |
| Ordered dispatch | `89f2d8416fe36af1a3baea8358cec92202f6a217801deae8cee98ffd80264f62` | `f25753ba142f7763cc9009fdcb274360a9cce5d6654d6f742bf1a3d79c6cf4b2` |
| Signed pair | `63c232fa75c0b9525019be560fce0db390044b2b682647ae1e0839af1ac10389` | `78719fac602b35f522b88b3a2a6058d6f457298a287a566b060562ea264419b5` |

U005, U008, U009 and U012 remain partial. No new foreign or presentation
policy follows from this local evidence.

## Focused reproduction

The 31 focused Rust checks passed (4 library, 15 scalar, 10 package
resolution and 2 fresh staging tests covering 132 and 308 named rows).
The unchanged inventory digest was
`291ce0a26fea183358f64a2eeb5dcc44ff553fb9cefc2d9b952bb1ae13a8a77f`.

Use fresh output directories and the normal proof tools on PATH.

```sh
(cd draft/build/server && cargo build --locked --features unified-conformance --bin llmlang-server)
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_syscall_examples.py "$server" /tmp/syscall-refusals --refusals-only
python3 -B tools/bootstrap/check_syscall_projection.py "$server" /tmp/syscall-projection
python3 -B draft/build/server/tests/named_catalog_inventory.py
(cd draft/build/library && cargo test --locked --lib -- ordered_guard_round_trip package_requirement_resolution package_calls_preserve exact_package_catalog)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib -- scalar_source::)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib -- qualified_call_authors unified_direct_and_imported unified_provider_replacement unknown_alias_and_ambiguous provider_pin_change historical_requirements_still unified_shared_contract dependency_declared_signature historical_mcp_mixes graph_rejects_dangling_package)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib named_reauthor -- --ignored)
```
