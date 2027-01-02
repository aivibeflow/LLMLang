# ADR-059 — Record Linux syscall result domains

- **Status** — Accepted
- **Accepted** — 2026-11-30
- **Date** — 2026-11-30
- **Scope** — Linux x86-64 syscall wrapper assumptions and interval checks
- **Related decisions** — [Builtin visibility](034-built-in-function-prefix.md) · [Native primitive contracts](040-native-primitive-contracts.md) · [Function target scopes](035-platform-specific-bindings.md#function-implementation-scopes)
- **Design source** — [RT-10 evidence ladder and I/O modeling](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md)

## Decision

The `syscalls` package stores the Linux system-call contracts in its SPG
`contracts` and `contract_rules` tables. Each syscall boundary contract is
a `function` contract with one `syscall_boundary` rule. Its Protobuf
`RulePredicate.syscall_boundary` message contains the exact
`implementation_hash`, ABI and kernel provenance, and the syscall entry.
The rule has a graph edge to that wrapper. It describes the operating-system
boundary reached by the wrapper. Calls still use the wrapper's SPG
provided and required contract identities.

The verifier reconstructs syscall facts from the selected package's SPG
rows and checks the canonical catalog digest against its trusted list.
Each fact still requires the exact resolved wrapper, provided SPG
contract, raw primitive, and target ABI. A reachable wrapper without an
approved matching fact reports `UNSUPPORTED`. Package publication
preserves the contract rows.

### Descriptor ownership boundary for 0006 and 0008

The 2026-12-26 19:43:49 MSK decision accepts only D of the
[application proposal](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/proposal-059-linux-application-roles.md)
at `fd0f47ac90991fc339db5b570c57fe9698af79f7`.
[ADR-065](065-affine-resource-contracts.md) governs the conditional
ownership consequences of independently proven pipe2, socket and accept
success. A signed raw word, copied output, modeled branch or historical
wrapper supplies no such evidence. Failure issues no owner. The decision
adds no syscall fact or provider. Each role still needs its own exact
correspondence, contracts and target evidence. Foreign memory and process
authority remain separate. No duplication or replacement operation is
authorized by this amendment.

### Conditional pipe and poll memory

The separate 2026-12-26 20:11:22 MSK decision accepts the
[ADR-052](052-ownership-and-memory-model.md) pair and pollfd axioms
only. Apply them to independently established operations and final
outcomes. They cannot establish the identity of the invoked primitive,
argument adaptations, actual kernel dispatch, result domain, effects
or a provider contract. A signed word or output value alone confers
no acquisition. No other role gains a memory premise here. Keep an
unmatched boundary unsupported even when its proposed ABI matches
the register plan.

### Conditional dispatch for 0006

On 2026-12-26 at 21:39:27 MSK the owner accepted both contracts in
the [two-call proposal](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-074-pipe-dispatch-proposal.md)
at `50287e7c7f510463bf389ef54a38ee76935686b3`. The following facts are
**ASSUMED** only for enabled native Linux v6.12
`adc218676eef25575469234709c2d87185ca223a` x86-64 LP64 operations.
Require the exact native ABI and ordinary dispatch without interposition.
Exclude x32, compat, emulation, tracing and any policy or signal mechanism
that substitutes arguments, dispatch, effects or results. Require exclusive
descriptor table access for the protected slots and the ADR-052 stable,
initialized, aligned, whole-place exclusive loans. Retain loans across
internal restarts to final synchronous return. Exclude explicit
`restart_syscall` access after release across the entire process.

* **pipe2 (293)** takes the whole two-I32 pair followed by exactly
  `O_CLOEXEC` (524288). Signed I64 zero installs two distinct fresh
  blocking close-on-exec descriptors in reader then writer order,
  possibly including descriptor zero. Apply ADR-065 D separately to
  each owner. Negative errno installs neither. Ignore even partially
  copied numbers on error and close none of them. Effects are exactly
  `allocate_descriptor`, `create_pipe`, `modify_user_buffer`.
* **poll (7)** takes one initialized pollfd for the live reader with
  POLLIN and zero revents, count one and timeout 10 then 1000 ms at
  the respective sites. Only revents may be written. Signed I64 zero
  implies zero revents, one implies nonzero revents, and negative errno
  discards output meaning. Ownership is unchanged. Effects are exactly
  `modify_user_buffer`, `suspend_calling_thread`. Error or hangup may
  produce a positive count. Check POLLIN and the subsequent read separately.

Negative errno means [-4095,-1]. Any other final word outside these
cases invalidates the premise. No fatal-path coverage, implicit retry,
error preservation, future readiness, progress, termination, durability
or offset isolation follows. No socket, process or duplication rights
change. The assumptions supply no pointer syntax or selected catalog row.
Require independent exact wrapper and primitive bindings, argument and
whole-place ABI lowering, caller, cleanup and process checks before use.
Keep unmatched providers unsupported.

### Unified Linux x86-64 return type

The active unified Linux x86-64 boundary returns ordinary LLMLang
`I64`. The toolchain converts the signed native return word to that
fixed-width type after the call. The legacy `AbiResult` shape remains
readable in its historical publications, with its historical identities
and rules. Darwin C signatures retain their platform ABI.

An `I64` result alone proves no syscall property. The verifier checks
the exact provider, target, syscall number, operand conversions, SPG
contract and approved primitive and wrapper facts. An ordinary raw
errno remains in `[-4095, -1]` where the operation reserves that
interval. A successful byte transfer returns a count in
`[0, min(requested, buffer_extent)]`. A read requires a writable buffer
of the requested extent. On success it initializes the reported prefix
and preserves the remaining bytes. A write requires an initialized
read-only prefix of the requested extent. EOF and errno remain separate
outcomes. Signal restoration, shared-stack child execution and the
uretprobe trampoline retain their separate continuation rules.
Admission of the raw builtin gives no approval to a re-keyed consumer
catalog.

For PR #1069 the owner approved the two-entry transfer catalog
`0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652` for
the general dependent-call route on native Linux x86-64 without return
interposition. It pins the exact unified `read` and `write` wrappers,
their provided contracts and the selected raw builtin. The same scope
applies to the separate descriptor catalog
`1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7`
for `open`, `openat`, `close` and the recorded `fcntl` command groups.
The exact union
`269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998`
supports one catalog containing all six. The 358-entry re-keyed catalog
has no approval. Provider correspondence, caller obligations and
publication still require their own checks. The dedicated adapter remains
a comparison representation. [Exact review packet](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-073-075-linux-transfer-review.md)

On December 26 at 08:57 MSK the owner approved the five comparison
entries in catalog
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`
for correspondence with the [exact ordinary wrappers and builtin](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/linux-x86_64/linux_scalars.json).
This assumes native Linux v6.12 x86-64 LP64 standard dispatch without
argument or result interposition, ordinary returns after restart
processing and conforming kernel, security and filesystem implementations.
The signed I64 result is an encoded errno in `[-4095,-1]` or success.
Success is in `[0,2147483647]` for `dup` and `dup3` and zero for `fsync`,
`ftruncate` and `fchmod`. Recorded effects are possible effects only.
The catalog grants no general registry admission, ownership, foreign
memory access, loan, durability or liveness guarantee. Other scalars
and File `read_exact` require separate premises.

On December 26 at 19:49:46 MSK the owner approved these **ASSUMED**
kernel premises for the admitted synchronous Linux x86-64 LP64 read only.
The exact `syscalls.read` implementation
`ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627`
uses builtin `7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`
under the approved native transfer correspondence without interposition.
Given the ADR-052 caller obligations, on every normal return including
errno, writes to caller storage stay inside the passed exclusive suffix
and no access is retained or deferred. Contents there are unspecified
on errno. The existing raw domain remains errno in `[-4095,-1]` or
success in `[0,min(extent,0x7ffff000)]`. The ramfs and 16 KiB pilot
imposes no filesystem or request bound. Exclude direct I/O, async I/O,
unidentified implementations and other syscalls. This assumes kernel
behavior without verifying kernel source. No position or content isolation,
progress, durability, descriptor rights or general foreign authority follows.

The December 26 20:29:10 MSK decision adds a separate **ASSUMED**
environment premise under ADR-052. In a closed verified process there
are no unverified external agents sharing or mutating its descriptor
table or changing relevant mode flags. Internal non-interference must
still be proved for the whole interval. No raw syscall authority,
additional kernel guarantee or permission for unverified shared-table
execution follows.

The corresponding ordinary Linux libc adapters must independently
check the selected bindings, error interval, active errno slot and
success conversion. On error they store the negated raw word as I32
and return −1. On success they return the exact I32 value and leave
errno unchanged. This conclusion depends on the wrapper and storage
assumptions and exclusive access to an unchanged current slot selection
with no interfering writer. The [original review](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-080-scalar-review.md)
records the pre-approval state. The [focused publication checks](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-080-scalar-publication.md)
cover the exact bindings and obligations.

### Registry

Contract facts are based on public Linux behavior declarations, primarily
Linux man-pages, kernel documentation, and public UAPI definitions. Linux ABI declarations supply the raw errno encoding,
type widths and address ranges. The syscall number table and the exact
LLMLang pins identify the adapter to which those declarations apply.

The verifier assembles the following logical catalog from the rules.
Each rule carries the common fields and an `entry` value indexed by the
rule's `implementation_hash`.

| Field | Type and constraint |
| --- | --- |
| `schema` | String equal to `llmlang-linux-syscall-contracts/v3`. |
| `kernel_commit` | The full Linux v6.12 commit ID `adc218676eef25575469234709c2d87185ca223a`. |
| `assumptions` | Array containing the environment tags `native_linux_x86_64` and `no_return_interposition`, in that order. These require the native ABI and ordinary dispatch without syscall argument or result substitution by tracing, emulation or filtering. The model assumes conformance to the cited declarations in this environment. |
| `abi_call_sources` | Nonempty array of immutable native register ABI declaration URLs. |
| `abi_error_sources` | Nonempty array of pinned declaration URLs for raw errno encoding. An ordinary encoded errno is a signed word in `[-4095, -1]`. Decode it by negation where the operation reserves that interval for errors. |
| `wrappers` | Object keyed by exact LLMLang wrapper implementation hash. Each value is a recorded entry or a revocation. |

The optional `legacy_builtin_implementations` object maps current raw syscall
and signal-restorer trap implementation hashes to their exact archived
`builtin` counterparts. Verification still requires the resolved primitive's
own assumed contract and the caller's pin to that contract. The stored proof
references the resolved primitive's contract identity.

Every recorded entry has the following required fields.

| Field | Type and constraint |
| --- | --- |
| `state` | String equal to `recorded`. |
| `syscall`, `number` | Wrapper operation name and unsigned 16-bit native syscall number. |
| `provided_contract_hash` | Exact hash of the wrapper's provided SPG function contract. |
| `primitive_implementation_hash` | Exact hash of the current `builtin::syscall` implementation. The selected implementation must have an assumed `builtin__syscall` contract. |
| `outcome` | Tagged object with one of the layouts below. |
| `declaration` | Source-linked behavioral clauses, as defined below. |
| `effects` | Array of possible effects using the tags below. |
| `sources` | Nonempty array of immutable source URLs with section or line anchors. These identify the syscall declaration and the documented behavior. |

Each outcome object requires a string `kind` and exactly the fields listed
below. A revocation has only string fields `state` with value `revoked`
and a nonempty `reason`. Unknown fields are invalid.

| Outcome `kind` | Additional fields and interpretation |
| --- | --- |
| `byte_count` | `max_success` is a U32 cap. A normal return is an errno word or a byte count from zero through the smaller of the requested count and the cap. `count_parameter` and `buffer_parameter` name a `USize` count and its dependent buffer. `buffer_access` is `writable` for `WriteBuffer<count>` or `readable_initialized` for `ReadBuffer<count>`, with the recorded parameter name substituted for `count`. The caller supplies the corresponding memory extent for the duration of the call. |
| `value_range` | `min_success` and `max_success` are ordered signed I64 endpoints. The Boolean `can_fail` adds the ordinary errno interval when true. String `meaning` classifies the successful word. A value encoding or interpretation can have additional qualifications. |
| `no_normal_return` | No additional fields. The declared operation does not produce a normal return to the caller under the stated assumptions. |
| `replace_process_image` | No additional fields. `execve` and `execveat` replace the image on success; an ordinary return carries an error. The declaration may also describe fatal failure after teardown. |
| `error_only` | `errno` is a nonempty, duplicate-free array of positive U16 errno numbers in 1 through 4095. Any ordinary return is one of the corresponding negative words. The error policy is `documented`. This form is used for `pause` and `rt_sigsuspend`. |
| `contextual_control` | `mode` is `clone_with_stack_and_tls_constraints` for `clone` or `clone3`, `kernel_restart_block` for `restart_syscall`, or `system_or_namespace_reboot` for `reboot`. The first mode requires a private inherited stack and unchanged TLS to continue in a generic compiled frame. The kernel can also create children with different stacks or TLS, and continuing language execution in these cases requires a dedicated adapter. The other modes describe continuation selected by kernel restart state or power-management command. The verifier draws no unconditional result interval from this form. |
| `fork_continuations` | No additional fields. Native `fork` can return zero to the child and its positive I32 PID to the parent. An ordinary failure returns errno in the parent only. |
| `profiled_commands` | String `selector` names the exact command parameter, of type `I32`, `U32` or `I64`. Nonempty array `groups` holds objects with `commands` (a nonempty map of UAPI names to U32 values) and `declaration`. Names and values are unique across groups. `outside_profile` is `unsupported_for_verification`. |
| `dedicated_continuation` | `mode` is a tagged object defined below. `availability` is `unavailable_in_generic_adapter`. `evidence` is a nonempty array of immutable correspondence-evidence URLs. |

Value meanings are `process_id`, `parent_process_id`, `thread_id`, `real_user_id`,
`effective_user_id`, `real_group_id`, `effective_group_id`, `kernel_nice`, `status`,
`file_descriptor`, `byte_length`, `watch_descriptor`, `event_count`, `group_count`,
`previous_filesystem_id`, `protection_key`, `scheduler_policy`, `scheduler_priority`,
`signal_number`, `object_count`, `array_index`, `ipc_identifier`, `ipc_control_value`,
`personality_word`, `comparison`, `signed_time`, `clock_state`, `file_offset`,
`process_group_id`, `session_id`, `remaining_seconds`, `umask`, and `mapped_address`.

The selector is `cmd` for `bpf`, `fcntl`, `ioctl` and `membarrier`,
`option` for `arch_prctl`, `keyctl` and `prctl`, `op` for `futex`
and `seccomp`, `opcode` for `io_uring_register`, and `request` for
`ptrace`. A command group can further restrict object class, argument
layout or environment. Calls outside that declared scope can still reach
the unsafe kernel entry. Verification cannot use the group's behavior
without establishing that scope and selecting the group.

A declaration object has required `conditions`, `success`, and
`observable_effects` clause objects, and an `errors` object. An optional
`qualifications` array holds source-linked scope boundaries, differences
from libc or POSIX, or discrepancies observed in the pinned kernel.
A clause has nonempty string `text` and a nonempty array `sources` of
immutable declaration links with a section or line anchor. A
qualification can also cite correspondence evidence. The errors object
has a `clause` and a string `kind`. `none` means no declared errno
outcome. `documented` records the documented error conditions.
`open` includes errors beyond the listed conditions. `exceptional`
describes a signal or context failure of the signal-restorer or
return-probe mode. The shared-stack child mode can report errno to the
parent. Conditions identify when success is applicable. A condition
whose violation produces documented errno belongs in the error clause
as well. The verifier does not infer caller preconditions from prose.

A dedicated continuation mode has required `kind` equal to
`restore_signal_context` (native syscall 15, result type `Never`),
`shared_stack_child` (58, `AbiResult`) or `return_probe_trampoline`
(335, `NativeContinuation`). Only `restore_signal_context` carries
`trap_implementation_hash`, the exact implementation pin of the
restorer's fallback. The mode's declaration covers the kernel
continuation, while the availability tag describes the LLMLang
adapter. These entries are unbound. The primitive's declared
generic fallback for these numbers is `-ENOSYS`, with a trap
after that return in the signal restorer. The generic path never
dispatches the dedicated syscall. A future executable continuation
requires a reviewed adapter and a new matching availability model.

Effect tags are `read_descriptor`, `write_descriptor`, `modify_user_buffer`,
`read_user_buffer`, `may_advance_file_offset`, `read_process_identity`,
`read_scheduling_priority`, `may_change_scheduling_priority`, `may_close_descriptor`,
`synchronize_file`, `synchronize_file_data`, `may_change_file_size`,
`may_change_file_mode`, `map_memory`, `unmap_memory`, `terminate_thread`,
`terminate_thread_group`, `allocate_descriptor`, `create_pipe`, `change_file_offset`,
`read_process_group`, `change_process_group`, `read_session`, `create_session`,
`change_umask`, `change_alarm`, `change_working_directory`, `change_directory_entry`,
`read_system_identity`, `shutdown_socket`, `restore_signal_context`, `create_process`,
`suspend_calling_thread`, `dispatch_return_probe`, `replace_process_image`,
`control_descriptor`, `control_terminal`, `change_file_owner`,
`change_extended_attribute`, `control_socket`, `observe_socket`,
`observe_file_metadata`, `create_event_counter`, `control_event_subscription`,
`change_credentials`, `observe_clock`, `change_clock`, `control_timer`,
`change_program_break`, `change_memory_protection`, `observe_memory_residency`,
`change_memory_locking`, `prefetch_file`, `yield_cpu`, `observe_resource_usage`,
`change_resource_limits`, `send_signal`, `change_signal_disposition`,
`change_signal_mask`, `change_signal_stack`, `observe_signals`,
`change_thread_exit_address`, `change_robust_list`, `observe_robust_list`,
`wait_for_child`, `seal_memory`, `change_security_context`,
`observe_security_context`, `wait_on_futex`, `change_futex_waiters`, `change_mounts`,
`observe_mounts`, `control_ipc_object`, `change_system_identity`,
`control_accounting`, `change_namespaces`, `change_port_permissions`,
`change_personality`, `observe_process_resources`, `change_process_memory`,
`change_file_times`, `control_swap`, `control_memory_policy`, `control_system_power`,
`resume_syscall`, `control_kernel_modules`, `control_async_io`, `control_kernel_log`,
`control_quota`, `control_rseq`, and `control_with_commands`.
They describe possible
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
reachable wrappers owned by `syscalls`, including unbound
implementations in a provider workspace. A recorded entry must match
the wrapper and its provided contract, the decoded syscall number
and signature, and the single resolved raw syscall call with its
required contract equal to the assumed primitive's provided contract.
For dedicated continuations, also match the mode's exact unbound
body and signature, and confirm that the raw primitive declares
`-ENOSYS` for the number. The restorer additionally matches the
resolved assumed trap and its provided contract. A matched
restorer adds `trap_primitive_contract_hash` to `syscall_contract`,
so changes to the trap assumption invalidate the outer digest.
The verification report's `syscall_boundaries` array contains rows with
`kind: syscall_conformance`, `implementation_hash`, the provided
`contract_hash`, a `target` object with `arch: x86_64` and `os: linux`,
reachable incoming SPG `calls`, and `status`. A matched row has status
`ASSUMED` and includes `primitive_contract_hash`,
`syscall_contract` with `kernel_commit`, `assumptions`, `abi_call`,
`abi_error`, and the recorded `entry`. The `abi_call` object has
integer `word_bits` equal to 64, string `number_register` and
`result_register` both equal to `rax`, string array
`argument_registers` equal to `rdi`, `rsi`, `rdx`, `r10`, `r8` and
`r9` in order, string array `clobbered_registers` equal to `rcx` and
`r11` in order, and string array `sources` taken from
`abi_call_sources`. The `abi_error` object contains signed I64 bounds
`min` and `max` and string array `sources` taken from
`abi_error_sources`.
The row also carries `syscall_contract_hash`. The latter hashes the compact
JSON tuple of schema, target, wrapper implementation hash, primitive
contract hash, and syscall contract object with lexicographically
ordered object keys. The digest is prefixed with `sha256:`.
An absent, revoked or mismatched entry reports `UNSUPPORTED` with a
`reason` and blocks publication. A generic result interval cannot
replace a required command or continuation mode.

For a reached wrapper with a matching assumption, the server can
check a provided, public, or caller-required contract composed solely
of the range predicate. Each target interval must contain every
interval admitted by the outcome. For byte counts, the verifier uses
the absolute success cap across requested counts. A refutation uses
a value from one of the admitted intervals. For image replacement
the interval covers ordinary error returns. For fork the interval
covers ordinary returns in both parent and child contexts. An
`error_only` result uses a singleton interval for each encoded errno.
The range checker leaves requirements on nonreturning operations,
unavailable continuations, contextual control and command profiles
unsupported. An unconditional
range requirement cannot select a command or establish the object
and argument conditions of a group. The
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
receive the exact reachable boundary report. Required syscall range
obligations without a matching model are unsupported.

### Review and revocation

Reviewers trace each fact from the exact wrapper and raw primitive
pin to the pinned behavior declaration and ABI evidence. Evidence that challenges a domain
should include the wrapper and assumption hashes, kernel revision,
input and environment, the observed raw word or relevant code path,
and any effect the observation contradicts. Corrections change the
assumption digest. Keep a revoked key as a tombstone in the registry
so re-verification of a reachable previously recorded wrapper fails
closed. Verification evidence remains tied to the toolchain and its
assumption digest. Publication rechecks the contracts selected by the package dependency graph.

The registry records premises at the boundary addressed by RT-10 L2.
Proving adapter conformance, libc behavior, state transitions or
liveness requires additional models and evidence.

## Catalog coverage

Run `python -B draft/build/server/tests/syscall_coverage.py` to compare the
registry with the native package's function, binding, interface and
resolved call inventories. It fails if any of the 358 current wrappers
lacks a recorded entry or if a recorded entry has a duplicate or stale
identity. A revoked current wrapper counts as missing. Revoked historical
keys can remain as tombstones. The native MCP test also resolves the
packaged SPG dumps and checks that recorded entries reach `ASSUMED` with
their original declaration and primitive pins. These checks establish
inventory and linkage. With `--kernel-table PATH` the inventory checker
also matches each number, name, and source line to the pinned native
kernel table file. The kernel behavior, platform environment and
adapter conformance remain assumed.
