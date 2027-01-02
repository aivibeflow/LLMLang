# ADR-040 — Record native primitive contracts and trust at the verification boundary

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Amended** — 2026-12-14 (runtime v3 inputs and typed provider encoding)
- **Scope** — Linux x86-64 compiler primitives and draft server admission
- **Related decisions** — [Built-in names and visibility](034-built-in-function-prefix.md) · [Unified compilation and verification](037-scalar-contract-language.md#unified-compilation-and-verification)
- **Design sources** — [RT-10 runtime architecture](../../research/runtime-and-systems/RT-10/POSIX-RUNTIME-ARCHITECTURE.md) · [RT-36 trust boundaries](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md)

## Context

Native wrappers in the `builtin` package can have empty SPG contracts.
A caller can then reach native code even when the report contains zero
behavioral proof checks. The toolchain owns the implementation of each
compiler primitive and must declare the trust it places in that implementation.

## Decision

The language declares operations and their reference preimages independently
of any package. Native evidence is a distinct operator input. The operator
chooses a primitive slot under ADR-034. The [reference publication](https://github.com/aivibeflow/LLMLang-neuroslope/tree/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/primitive-review)
provides the Linux x86-64 evidence.

The operator selects an absolute directory with
`LLMLANG_PRIMITIVE_REVIEW`. The toolchain reads `primitive_contracts.json`
once per process (UTF-8, at most 4 MiB). An unset variable supplies no
native models. CI uses the checkout directly. The operator must protect
the directory from untrusted writes because its contents determine the
assumptions available to verification.

Register assembly and CPU feature queries remain explicit assumptions.
They confer no verified instruction outcome. Instruction calls use the
ordinary resolved interface, target and contract from the package graph.
The server has no separate instruction catalog or linked approval output.

The optional `floating_providers` map is keyed by exact wrapper `ImplHash`
and defaults to empty. The JSON registry has a required string `schema` with value
`llmlang-primitive-contracts/v1`, required `target` object with `arch` and
`os` strings, and required `contracts` map keyed by exact wrapper
`ImplHash`. Each entry has a string `primitive`, digest
`provided_contract_hash`, arrays `requires` and `outcomes` of tagged facts,
and string-array `effects`. Fact objects have a string `kind` and the
operands specified by that fact. Parameter references use names from the
wrapper's canonical signature. The v1 facts include historical entries. Only use facts supported by the
issuing Toolchain and the current admission route.

| Fact kind | Additional fields and meaning |
| --- | --- |
| `linux_x86_64_syscall_arguments` | `number` names the syscall number parameter and `words` lists the six ordered ABI word parameters. The caller must meet the selected syscall's kernel ABI, memory and resource requirements. |
| `raw_linux_syscall_result` | `continuation_calls` is an integer list of numbers that the generic adapter does not dispatch and `continuation_result` is its signed fallback word. The current x86-64 adapter returns `-ENOSYS` for 15, 58 and 335. Other calls follow the raw kernel ABI, including negative errno on failure. The separate syscall registry describes the declared kernel control transfers for those numbers and pins this availability fact. |
| `utf8_write_result` (historical) | `descriptor` and `bytes` name parameters. Success writes all UTF-8 bytes in order, with no added newline. Failure returns positive errno and may have written a prefix if `partial_write_on_error` is true. `retry_errno` and `no_progress_errno` specify the Linux error numbers used for interruption and a zero-length write result for nonempty input. The wrapper leaves the descriptor open. |
| `formatted_errno_bytes` | `parameter` names the value to format as signed decimal, between string `prefix` and `suffix`. The result is the UTF-8 encoding. |
| `nul_terminated_copy` | `parameter` names the input byte slice and Boolean `reject_interior_nul` requires an error on embedded NUL. Success returns a copy followed by a NUL terminator. |
| `aborts_process` | No operands. The process aborts without a normal return. |
| `ipv4_socket_address` | Integer `family`, four-byte integer list `address`, string `port_parameter`, and string `port_order` describe the returned address. |
| `exact_size_in_bytes` | String `type` identifies the queried type and nonnegative integer `value` gives its size on the declared target. |
| `floating_square_root` | String `parameter` names the floating-point operand. The result has the same type and rounds the square root once to nearest, ties to even. It preserves signed zero and positive infinity where representable. Negative nonzero inputs and NaNs yield NaN with the result format's specified encoding or allowed payloads. |
| `source_operation` | String `operation` names the registered source operation. Its builtin signature determines the operand and result families. Backend specialization occurs at the resolved call site. |

Effects are `selected_syscall`, `write_descriptor`, `allocate`,
`read_block`, `mutate_receiver`, `terminate_process`, `open_file`, `read_file`,
`write_file`, `seek_file`, and `close_file`. The five file effects identify
the corresponding synchronous operations on regular files. Opening may
create or truncate the file. Reading may modify the destination prefix
and advance the cursor. Writing may modify the file and advance the cursor.
Seeking may change the cursor. Closing consumes the file owner on every
outcome. The facts describe the native boundary on the stated
target. In particular they supply no general liveness, kernel correctness,
or isolation guarantee. The scalar failure operation already has language
semantics that the scalar verifier checks directly.

## Verification and publication

For each primitive referenced in the checked scope, resolve the exact
wrapper and its provided contract. Derive caller reachability from the
same resolved SPG call obligations as compilation, retaining the exact
direct caller and required contract in the boundary report. A matching
primitive, wrapper and provided contract at the Linux x86-64 target yields
an `ASSUMED` boundary. Changes to wrapper source, signature or provided
contract require an exact registry match. An unmatched primitive yields
`UNSUPPORTED`, including the function and contract in the failure report.

The `primitive_boundaries` report array contains `kind` with value
`primitive_conformance`, `implementation_hash`, `contract_hash` for the
wrapper's provided contract, `primitive`, `target`, `primitive_runtime_digest`,
`calls` containing the applicable SPG call-compatibility rows, and
`status`. An assumed entry adds `primitive_contract` and its
`primitive_contract_hash`. An unsupported entry adds `reason`.

For a registered primitive, hash the compact UTF-8 JSON array of registry
schema, target, wrapper implementation hash, runtime source digest, language
version, language registry digest and registry entry, in that order. Use
SHA-256 and render the computed runtime and primitive digests as `sha256:`
followed by lowercase hexadecimal. Preserve the actual manifest and wrapper
values as supplied. Sort object keys lexicographically for this primitive
entry encoding.

The runtime source digest is SHA-256 over a compact UTF-8 JSON array.
The first element is `llmlang-primitive-runtime/v3`. Each remaining element
is the exact UTF-8 source string of the corresponding file under
`draft/src/server/`, in this order.

1. `native.rs`
2. `native_runtime.rs`
3. `native_runtime_std.rs`
4. `native_small_float.rs`
5. `native_f80.rs`
6. `native_simd.rs`
7. `builtin.rs`
8. `native_atomic_runtime.rs`
9. `native_host_thread.rs`
10. `native_pthread.rs`
11. `native_local_tasks.rs`
12. `c_abi.rs`
13. `native_errno.rs`
14. `native_errno_provider.rs`
15. `native_errno_start.rs`
16. `native_start.rs`

Historical evidence under the same v3 domain used the ordered input list
`native.rs`, `native_runtime.rs`, `native_runtime_std.rs`, `native_io.rs`,
`native_small_float.rs`, `native_f80.rs`, `native_simd.rs`.
Use the issuing Toolchain revision and its exact source list to replay a
digest. The domain alone cannot distinguish the two layouts. When those
inputs cannot be established, the old evidence is inapplicable. Future
changes to the input layout or serialization require a distinct versioned
domain and replay tests. An edit to the contents of a listed file simply
changes the digest.

The legacy Boogie route does not consume these assumptions as axioms. The native VCG under [ADR-018](018-formal-verification-backends.md#native-verification-ir-and-condition-generation) must preserve this trust boundary; explicitly modeled premises remain tracked and cannot silently discharge native conformance. The floating-point
verifier can use a matched registry entry with an empty `requires` and
`effects` and a single `floating_square_root` or supported floating
`source_operation` outcome to model a call to that exact wrapper.
The resulting proof lists the used registry
contract digests in `primitive_assumptions`. Wrapper conformance still
appears as `ASSUMED`. A required proof reaching a primitive outside
its proof route's model is unsupported. For registered boundaries with
no missing required checks, the aggregate is `ASSUMPTIONS_RECORDED`
when there were no formal proof checks, or `PARTIALLY_VERIFIED` when
those checks passed.

A guarded floating provider may use a complete-provider model keyed by
its implementation hash. A `floating_providers` registry entry contains
its `provided_contract_hash`, the sorted set of native `primitives`,
the sorted set of resolved `callees` by implementation hash, and one
floating `outcome`. All four identities and the registry target must
match. The report adds a `guarded_floating_provider` assumption and
retains the individual assembly and CPU-feature boundaries. The model
digest uses `llmlang-guarded-floating-provider/v1` followed by the target,
implementation hash, runtime digest, language version, language registry
digest and complete entry. Assembly and feature queries alone supply no
floating proof model.

For the `llmlang-guarded-floating-provider/v1` digest, serialize the
final tuple element as the typed provider record in declaration order
`provided_contract_hash`, `primitives`, `callees`, `outcome`. Serialize
the two sorted sets as arrays and the tagged outcome with `kind` first,
followed by its variant fields in declaration order. Preserve this
encoding for replay. Lexicographically sorting this typed record would
produce different bytes. This exception does not change ordinary registry
entry encoding.

Explicitly requested passing process cases produce
`TESTED_WITH_ASSUMPTIONS` or `PARTIALLY_VERIFIED_AND_TESTED` respectively.
The existing statuses apply when there are no open native primitive
boundaries.

The MVP publication policy accepts the toolchain's registered assumptions
and separately requires all applicable formal proofs and requested process
cases. A missing required model or failed mandatory check blocks publication
for the affected subject. The primitive registry and its verification
report leave package record layouts and hashes unchanged. This decision
supports a toolchain-owned trust boundary. User-defined foreign
assumptions and proof discharge remain open work.

## Source proofs and execution providers

Built-in declarations and language semantics are architecture- and
OS-independent. A checked source proof may use an applicable language
rule independently of native registry coverage. For example, the fatal,
nonreturning effect of `builtin.trap` belongs to the language. Hosted
C11 may implement it with `abort()`, Rust with `std::process::abort()`,
or a platform runtime with an equivalent operation. Each realization
needs evidence of correspondence for the selected execution context.
These examples register no provider. Ordinary interface callers still
need the exact contractual guarantees they consume.

For [C11 and Rust source-only publication](076-target-profile-capability-bitset.md#source-only-publication),
the checked subject is the selected source closure under its exact
dependency contracts. Prove each call's preconditions and use only the
guarantees of the applicable contract. Include effects and failure
outcomes. An interface signature or an empty contract supplies no fatal
termination guarantee. If a proof itself needs an unmodeled primitive
or an unavailable platform fact, it remains unsupported.

A source proof may leave the external realization of a specified contract
as an explicit execution obligation. Record that dependency separately
from any assumptions the proof used. An outstanding obligation is neither
a registered `ASSUMED` primitive nor evidence of provider conformance.
The native publication rules above still apply to every claimed native
target and every native boundary actually used in a proof.

Before qualifying execution, resolve the concrete binding and check
provider conformance and refinement against the same required contract.
Match the target, ABI, runtime, wrapper, edition, registry and model
premises actually used. For example, a fatal reserve contract requires
applicable termination evidence on the selected route. A Linux x86-64
registration supplies no evidence on another target. Preserve assumed
status for a matched trusted boundary. Missing or incompatible evidence
blocks that execution claim. Recheck changed premises before reuse.
