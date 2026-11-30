# ADR-051 — Record Linux syscall result domains

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-30
- **Scope** — Linux x86-64 syscall wrapper assumptions and interval checks
- **Related decisions** — [Builtin visibility](034-built-in-function-prefix.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Function target scopes](050-function-target-scopes.md)
- **Design source** — [RT-10 evidence ladder and I/O modeling](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md)

## Decision

The toolchain embeds a syscall contract registry alongside the
compiler primitive registry. The syscall registry describes selected
operations in the `linux.syscalls` package after resolution of their
ordinary call to `builtin::syscall`. A package cannot authorize its own
boundary facts. Existing provider and consumer SPG identities keep
their meaning and remain usable. The native source boundary is the
one established for calls through `builtin`.

### Registry

The root object has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `schema` | String equal to `llmlang-linux-syscall-contracts/v1`. |
| `kernel_commit` | Full Linux source commit ID. |
| `assumptions` | Array of environment tags `native_linux_x86_64`, `no_return_interposition`, and `conforming_kernel_io`. The tags require the native ABI, absence of syscall argument or result substitution by tracing, emulation or filtering, and Linux file operations that honor the transfer size and errno convention. |
| `wrappers` | Object keyed by exact LLMLang wrapper implementation hash. Each value is a recorded entry or a revocation. |

Every recorded entry has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `state` | String equal to `recorded`. |
| `syscall`, `number` | Wrapper operation name and unsigned 16-bit native syscall number. |
| `provided_contract_hash` | Exact hash of the wrapper's provided SPG function contract. |
| `primitive_implementation_hash` | Exact hash of the resolved `builtin::syscall` implementation, with an assumed `builtin__syscall` contract. |
| `max_errno` | Unsigned 16-bit integer equal to 4095. A returned raw word between its negation and -1 encodes positive errno by negation. |
| `max_success` | Unsigned 32-bit absolute cap on the returned byte count. |
| `count_parameter`, `buffer_parameter` | Signature parameter names. The count has type `Usize` and the buffer type refers to that count. |
| `buffer_access` | `writable` for `WriteBuffer<count>` or `readable_initialized` for `ReadBuffer<count>`, using the recorded parameter name in place of `count`. The caller supplies the corresponding memory extent for the duration of the call. |
| `effects` | Array of possible effects using `read_descriptor`, `write_descriptor`, `modify_user_buffer`, `read_user_buffer`, and `may_advance_file_offset`. These tags describe I/O and data access. They supply no frame, ownership, or atomicity guarantee. |
| `sources` | Array of source paths and line anchors in the selected Linux commit. |

A revocation has only string fields `state` with value `revoked` and
`reason` with the explanation. Unknown fields are invalid.

For this schema, success is a count from zero through the lesser of the
requested count and `max_success`. The model admits any word in the
errno interval as failure. Registry sources establish an envelope and
record the size limit; a call-specific errno list and the attainability
of individual interval values are outside its scope.

### Contract and verification

An `ensures` rule can use the canonical predicate string
`abi_result_range(min, max)` for a callable returning `AbiResult`.
The endpoints are signed decimal I64 integers with one space after
the comma, no redundant zeros or plus sign, and `min <= max`.
This predicate checks the signed ABI word on any normal return,
including a word encoding errno. Applicable predicates form a
conjunction. This adds a predicate form and keeps the existing rule
kind, fields, key, and hashing. It does not add integer operations
on `AbiResult` to either scalar proof backend.

The server follows the resolved call compatibility graph. It collects
reachable wrappers owned by `linux.syscalls`, including unbound
implementations in a provider workspace. A recorded entry must match
the wrapper and its provided contract, the decoded syscall number
and signature, and the single resolved raw syscall call with its
required contract equal to the assumed primitive's provided contract.
The verification report's `syscall_boundaries` array contains rows with
`kind: syscall_conformance`, `implementation_hash`, the provided
`contract_hash`, a `target` object with `arch: x86_64` and `os: linux`,
reachable incoming SPG `calls`, and `status`. A matched row has status
`ASSUMED` and includes `primitive_contract_hash`,
`syscall_contract` with the `kernel_commit`, `assumptions` and recorded
`entry`, and `syscall_contract_hash`. The latter hashes the compact
JSON tuple of schema, target, wrapper implementation hash, primitive
contract hash, and syscall contract object with lexicographically
ordered object keys. The digest is prefixed with `sha256:`.
An absent entry is `UNMODELED`. A revoked or mismatched entry is
`UNSUPPORTED` with a `reason`, and blocks publication.

For a reached wrapper with a matching assumption, the server can
check a provided, public, or caller-required contract composed solely
of the new predicate. It checks each target interval contains the
recorded interval `[-max_errno, max_success]`, which is a uniform
overapproximation across requested counts. A narrower interval
excludes a value allowed by the model and is rejected. The
`syscall_checks` array retains the original obligation kind
(`body_conformance`, `public_refinement`, or `call_refinement`),
its `contract_hash`, applicable `interface_hash` or
`caller_impl_hash`, `implementation_hash`, `syscall_contract_hash`,
and status `PROVED_UNDER_ASSUMPTION` or `REJECTED`. Rejections also
carry `rule_hash` and signed integer `counterexample.result`.
A rejected required check blocks publication through the existing
gate. Other behavioral requirements still need their applicable
verification routes. Caller bodies, buffer premises, effects, and
kernel conformance are outside the interval checker.

The wrapper domain and its uses remain assumptions under the native
publication policy. The interval checker alone preserves the
`ASSUMPTIONS_RECORDED` aggregate. Passing independent formal checks
can yield `PARTIALLY_VERIFIED`. Legacy pins to empty SPG contracts
receive the exact reachable boundary report. Unmodeled wrappers
continue to use the raw primitive policy with no per-operation
guarantee. Required syscall range obligations without a matching
model are unsupported.

### Review and revocation

Reviewers trace each fact from the exact wrapper and raw primitive
pin to the pinned Linux source. Evidence that challenges a domain
should include the wrapper and assumption hashes, kernel revision,
input and environment, the observed raw word or relevant code path,
and any effect the observation contradicts. Corrections change the
assumption digest. Keep a revoked key as a tombstone in the registry
so re-verification of a reachable previously recorded wrapper fails
closed. Verification evidence remains tied to the toolchain and its
assumption digest. A rebuilt server rechecks on publication.

The initial model covers only `read` and `write`. This is a recorded
kernel premise at the boundary addressed by RT-10 L2. Proving that
the adapter conforms or that a libc read loop handles partial progress,
EOF, interruption, descriptor state, memory or liveness requires
additional models and evidence.
