# ADR-059 — Record Linux syscall result domains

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

Contract facts are based on public Linux behavior declarations, primarily
Linux man-pages. Linux ABI declarations supply the raw errno encoding,
type widths and address ranges. The syscall number table and the exact
LLMLang pins identify the adapter to which those declarations apply.

The root object has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `schema` | String equal to `llmlang-linux-syscall-contracts/v2`. |
| `kernel_commit` | Full Linux commit ID for the native syscall catalog. |
| `assumptions` | Array of environment tags `native_linux_x86_64` and `no_return_interposition`. These require the native ABI and ordinary dispatch without syscall argument or result substitution by tracing, emulation or filtering. The model assumes conformance to the cited declarations in this environment. |
| `abi_error_sources` | Nonempty array of pinned declaration URLs for raw errno encoding. Words in `[-4095, -1]` then encode positive errno by negation. |
| `wrappers` | Object keyed by exact LLMLang wrapper implementation hash. Each value is a recorded entry or a revocation. |

Every recorded entry has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `state` | String equal to `recorded`. |
| `syscall`, `number` | Wrapper operation name and unsigned 16-bit native syscall number. |
| `provided_contract_hash` | Exact hash of the wrapper's provided SPG function contract. |
| `primitive_implementation_hash` | Exact hash of the resolved `builtin::syscall` implementation, with an assumed `builtin__syscall` contract. |
| `outcome` | Tagged object with one of the layouts below. |
| `effects` | Array of possible effects using the tags below. |
| `sources` | Nonempty array of immutable source URLs with line anchors. These identify the syscall declaration and the documented behavior. |

Each outcome object requires a string `kind` and exactly the fields listed
below. A revocation has only string fields `state` with value `revoked`
and a nonempty `reason`. Unknown fields are invalid.

| Outcome `kind` | Additional fields and interpretation |
| --- | --- |
| `byte_count` | `max_success` is a U32 cap. A normal return is an errno word or a byte count from zero through the smaller of the requested count and the cap. `count_parameter` and `buffer_parameter` name a `Usize` count and its dependent buffer. `buffer_access` is `writable` for `WriteBuffer<count>` or `readable_initialized` for `ReadBuffer<count>`, with the recorded parameter name substituted for `count`. The caller supplies the corresponding memory extent for the duration of the call. |
| `value_range` | `min_success` and `max_success` are ordered nonnegative integer endpoints that fit in I64. The Boolean `can_fail` includes the separate errno interval when true. The string `meaning` is one of `process_id`, `parent_process_id`, `thread_id`, `real_user_id`, `effective_user_id`, `real_group_id`, `effective_group_id`, `kernel_nice`, `status`, or `mapped_address`. |
| `no_normal_return` | No additional fields. The declared operation does not produce a normal return to the caller under the stated assumptions. |

Effect tags are `read_descriptor`, `write_descriptor`, `modify_user_buffer`,
`read_user_buffer`, `may_advance_file_offset`, `read_process_identity`,
`read_scheduling_priority`, `may_change_scheduling_priority`,
`may_close_descriptor`, `synchronize_file`, `synchronize_file_data`,
`may_change_file_size`, `may_change_file_mode`, `map_memory`, `unmap_memory`,
`terminate_thread`, and `terminate_thread_group`. They describe possible
effects and supply no frame, ownership, or atomicity guarantee. An admitted
interval can contain values that no conforming execution produces.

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
`syscall_contract` with the `kernel_commit`, `assumptions`, an
`abi_error` object containing signed integer `min`, signed integer
`max`, and its declaration `sources`, and the recorded `entry`.
The row also carries `syscall_contract_hash`. The latter hashes the compact
JSON tuple of schema, target, wrapper implementation hash, primitive
contract hash, and syscall contract object with lexicographically
ordered object keys. The digest is prefixed with `sha256:`.
An absent entry is `UNMODELED`. A revoked or mismatched entry is
`UNSUPPORTED` with a `reason`, and blocks publication.

For a reached wrapper with a matching assumption, the server can
check a provided, public, or caller-required contract composed solely
of the range predicate. Each target interval must contain every
interval admitted by the outcome. For byte counts, the verifier uses
the absolute success cap across requested counts. A refutation uses
a value from one of the admitted intervals. The range checker leaves
requirements on nonreturning operations unsupported. The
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
pin to the pinned behavior declaration and ABI evidence. Evidence that challenges a domain
should include the wrapper and assumption hashes, kernel revision,
input and environment, the observed raw word or relevant code path,
and any effect the observation contradicts. Corrections change the
assumption digest. Keep a revoked key as a tombstone in the registry
so re-verification of a reachable previously recorded wrapper fails
closed. Verification evidence remains tied to the toolchain and its
assumption digest. A rebuilt server rechecks on publication.

The registry covers byte counts, identity and priority values, status
returns, mapping results, and declared termination. These are recorded
premises at the boundary addressed by RT-10 L2. Proving adapter
conformance, libc behavior, state transitions or liveness requires
additional models and evidence.
