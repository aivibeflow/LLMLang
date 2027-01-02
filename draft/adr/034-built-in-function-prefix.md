# ADR-034 — Prefix built-in function names with `builtin__`

- **Status** — Accepted
- **Accepted** — 2026-11-27
- **Date** — 2026-11-27
- **Scope** — The namespace reserved for builtin declarations and callable builtin interfaces.

## Context

Readers and tools need a consistent spelling convention for functions provided by the language itself. Without a common prefix, recognizing those names requires knowing each built-in separately. Direct calls to built-ins couple the calling package to primitives provided by the toolchain.

## Decision

Every LLMLang built-in function name starts with `builtin__`, spelled with two underscores after `builtin`. The system call built-in is named `builtin__syscall`.

Only an operator-authorized primitive provider may reference or call a built-in function directly. The toolchain checks the owning package of each implementation, including implementations reached through dependencies and unbound bodies. This restriction applies to scalar error statements that represent `builtin__fail` and to native source references.

Built-in declarations and their language semantics are independent of
architecture and OS. Target-specific wrapper selection and evidence for
a backend or runtime implementation do not change the language identity
or grant direct access outside the owning package.

The host selects a single provider slot through `LLMLANG_PRIMITIVE_AUTHORITY`.
The process reads it once. An absent, empty or invalid setting grants
no access. The reference distribution uses the value `builtin`.
An operator deploying a renamed provider sets its actual slot and
restarts the tool. Treat write access to this slot as privileged.
Never derive this setting from package contents, a client request or a
saved workspace. Loading a workspace under a new policy requires fresh
admission of every local and dependency body. An authorized slot grants
no exemption from primitive registrations, proof obligations, ABI checks
or verification of selected versions and implementations.

The reference `builtin` library exposes typed interfaces for the primitives it wraps. A call such as `builtin::syscall` is an ordinary call through an interface pinned to an implementation and its required contract. Consumers retain the selected provider’s interfaces. The standard library may depend on them when implementing higher-level operations.

Implement an operation as an ordinary LLMLang package function when
existing types, atomics, and `syscalls` can express it with its required
checked contract. Admit a new primitive only for a language-semantic or
target operation whose required behavior and contract cannot be expressed
through those facilities. Record the effects, target assumptions, and
exact implementation identity at that boundary. Extend verification for
expressible package bodies where the proof machinery needs support.
Keep the authorized slot for primitive wrappers. Put general-purpose ordinary
functions in `stdlib` and specialized ones in their library package.

The native source validator admits calls through bindings and exact
implementation pins, calls to raw primitives inside the authorized provider, and
the sum-type constructors. The source operations over collections,
iterators, options, integers and floats resolve through interfaces in
the selected provider. Each selects an exact implementation and contract before
native specialization. Source method calls, arbitrary Rust function
paths, and direct implementation pins to these registered source
operations are invalid. Apply the boundary during ChangeSet validation
and package import, before code generation.

The generic interface signature quantifies its type variables and
declares the operation's admissible argument and result families.
The current edition restricts generic implementations to registered
compiler primitive wrappers. The backend infers the concrete types
from the arguments and the use of the result. It implements implicit
receiver borrows as declared by each operation. An inlined operation
retains its exact binding and contract in the SPG call obligation.
Generic source operations are instantiated in the caller and have no
standalone native ABI export. [Source operations](../docs/lang.md#native-source-operations)

The [builtin specialization decision](045-generic-builtin-interfaces.md)
defines the signature identity, resolution order and verification
provenance in more detail.

## Consequences

Built-in function names share a visible marker in source text. Existing built-ins with names that lack the prefix need to adopt the new spelling. A convention based on a list of individual names would avoid renaming existing built-ins but would require readers and tools to consult that list.

Native consumers declare the selected dependency and pin its implementations and contracts directly. Rebinding a caller to a different primitive interface produces a new implementation identity.
