# ADR-034 — Prefix built-in function names with `builtin__`

- **Status** — Accepted
- **Accepted** — 2026-11-27
- **Date** — 2026-11-27
- **Scope** — Admission, naming, and package visibility of LLMLang built-in functions

## Context

Readers and tools need a consistent spelling convention for functions provided by the language itself. Without a common prefix, recognizing those names requires knowing each built-in separately. Direct calls to built-ins couple the calling package to primitives provided by the toolchain.

## Decision

Every LLMLang built-in function name starts with `builtin__`, spelled with two underscores after `builtin`. The system call built-in is named `builtin__syscall`.

Only code in the package named `builtin` may reference or call a built-in function directly. The toolchain checks the owning package of each implementation, including implementations reached through dependencies and unbound bodies. This restriction applies to scalar error statements that represent `builtin__fail` and to native source references.

The `builtin` library exposes typed interfaces for the primitives it wraps. A call such as `builtin::syscall` is an ordinary call through an interface pinned to an implementation and its required contract. Consumers call the `builtin` interfaces directly. The standard library may depend on them when implementing higher-level operations.

Implement an operation as an ordinary LLMLang package function when
existing types, atomics, and `syscalls` can express it with its required
checked contract. Admit a new primitive only for a language-semantic or
target operation whose required behavior and contract cannot be expressed
through those facilities. Record the effects, target assumptions, and
exact implementation identity at that boundary. Extend verification for
expressible package bodies where the proof machinery needs support.
Keep `builtin` for primitive wrappers. Put general-purpose ordinary
functions in `stdlib` and specialized ones in their library package.

The native source validator admits calls through bindings and exact
implementation pins, calls to raw primitives inside `builtin`, and
the sum-type constructors. The source operations over collections,
iterators, options, integers and floats resolve through interfaces in
`builtin`. Each selects an exact implementation and contract before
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

Native consumers declare the `builtin` dependency and pin its implementations and contracts directly. Rebinding a caller to a `builtin` interface produces a new implementation identity.
