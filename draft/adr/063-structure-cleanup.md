# ADR-063 — Define automatic cleanup for owned structures

- **Status** — Accepted
- **Accepted** — 2026-12-08
- **Date** — 2026-12-02
- **Revised** — 2026-12-30
- **Scope** — Declaration, binding, and deterministic execution of synchronous cleanup for owned structures
- **Related decisions** — [Structure layout](021-structures-and-data-layout.md) · [Structure contracts](026-structure-contracts-and-invariant-verification.md) · [Structure behavior](054-structure-operations-and-object-behavior.md) · [Synchronous file I/O](060-stdlib-io-sync-files.md) · [Call-site safety obligations](064-callable-safety.md)

## Context

An owner may need to release a descriptor, lock, or other resource when its lifetime ends, including on an early return. A caller may also need to release it explicitly and observe a failure. Ownership-bound cleanup follows moves and composes through fields. A lexical defer follows the scope that registered it, so transferring a resource requires coordinating that registration separately. [Automatic disposal and lifetime](../../research/language-design/RT-04/RESEARCH-SCENARIO-75-AUTOMATIC-DISPOSAL-AND-LIFETIME.md) · [Cleanup failure and ownership transfer](../../research/language-design/RT-04/RESEARCH-SCENARIO-39-CLEANUP-FAILURE-AND-OWNERSHIP-TRANSFER.md)

## Decision

### Declaration and binding

Store the optional operation name in `STRUCTURES.canonical_declaration`. The table has primary key `struct_impl_hash: Hash`, required `type_hash: Hash` referencing the structural type, optional `contract_hash: Hash` referencing a structure contract, and required `canonical_declaration` with the following payload. The row and payload contract references must agree.

| Payload field | Type and constraints |
| --- | --- |
| `name` | Required qualified identifier selected by the binding version's structure binding. |
| `fields` | Required ordered list of `{name: Identifier, type: TypeDescriptor}`. Member types are supported scalars or exact structure references of the form `{struct_impl_hash: Hash}`. |
| `parents` | Required ordered list of `{name: Identifier, struct_impl_hash: Hash}`. Each hash resolves to an exact parent. Field and parent names are distinct, and the by-value dependency graph is acyclic. The combined member list is nonempty. |
| `copy_policy` | Required enum `copyable` or `forbidden`. Copyable records require copyable members. Cleanup requires `forbidden`. |
| `contract_hash` | Optional exact structure contract reference. |
| `cleanup` | Optional unqualified identifier naming an associated operation of this structure. MCP `put_structure` accepts the same field. Omit it for structural cleanup alone. |
| `resource` | Optional object `{field: Identifier, profile: ResourceProfile}`. The identifier names one own field. The profile `linux_file_descriptor` requires an `I32` field, `copy_policy: forbidden`, and `cleanup`. MCP `put_structure` accepts this field. |

For a structure named `pkg.Resource` and `cleanup: "dispose"`, select
`pkg.Resource.dispose` through the declaring package's ordinary version
and target binding. The binding selects the exact `ImplHash`. The
provider is a synchronous, concrete source function defined by the
declaring package, with one parameter named `self`, an exclusive
borrow of this exact structure revision, and a `Unit` result.
A unified interface can defer selection of the exclusive receiver. Its
canonical prototype is
`(self: {"borrow":"exclusive","type":{"structure_name":"pkg.Resource"}}) -> Unit`.
Select the structure by its declaring version, name
and target ABI profile. Follow the bound type and layout to the declaration.
Its hash must equal both the concrete receiver's and the value's exact
declaration hash. Require the layout and resource profile to apply on this
target. Derive the release operation and its obligations from that declaration.
Missing or conflicting selections block publication and implicit destruction.
Neither the public nor the provided contract may impose an ordinary
precondition or a `safety_requires` rule. Implicit destruction has
no additional caller-supplied premises: it supplies an exclusive
borrow of a fully initialized owner. The provider must establish
all additional premises of operations in its body, including local
`unsafe` operations, under the checked edition's rules. Any admitted
native assumption remains explicit in evidence. A lexical block does
not supply a proof. A missing or incompatible selected provider prevents
native lowering. In the adopting edition, an undischarged required
safety check also blocks publication.

In edition `2.5.8.1.1`, the provider must retain the existing safe-call
classification; a provider using low-level operations locally can
declare the legacy `safe` signature where admitted. In an edition that
adopts contract-based call safety, the signature has no `safe` or
`unsafe` prefix. The empty caller-obligation rule applies independently
of how the backend implements the provider.

The name contributes to `StructImplHash`. Structural type and target layout are derived from members and representation requirements. Keeping the implementation hash in the binding allows the provider's signature to pin the structure without a hash cycle. The operation body lives in `FUNCTIONS.canonical_body`.

### Lifetime and release

A move transfers the cleanup obligation; it does not trigger cleanup
of the moved-out owner. When destruction of a fully initialized
owner begins, invoke its selected cleanup operation once with
exclusive access, then recursively destroy its components. A type
without an operation still destroys its initialized components.

| Case | Order in the adopting edition |
| --- | --- |
| Fully initialized owner | Owner's cleanup operation, if any; then own fields in reverse declaration order; then parent subobjects in reverse parent declaration order. |
| Construction ends before the complete owner exists | No owner cleanup operation. Destroy only components that finished initialization, in reverse order of completed initialization. |

On an ordinary early construction error, first destroy initialized
local parts in reverse order of completed initialization. Then destroy
still-owned input parameters in reverse signature declaration order.
Exclude moved parameters. Each live owner is destroyed exactly once,
with its established complete-value cleanup order. The incomplete root
has no cleanup call. For parameters a, b, c, d with b staged before a,
the error order is a, b, d, c. This rule adds no unwind, panic or
foreign disposal behavior.

Parent subobjects initialize in declaration order before own fields
in declaration order. A failure during nested construction applies
the same partial-initialization rule inside the failing component
before the containing construction unwinds. The cleanup order is a
language rule; it does not depend on target offsets or on the order
in which the backend drops physical fields. A fully initialized owned
component recursively follows its own language edition's cleanup
rules when an admitted compatibility profile composes the editions.

The existing edition `2.5.8.1.1` retains native Rust drop-scope
behavior for complete owners: the cleanup operation runs first,
then members are destroyed in layout declaration order, parents
before fields. Partial construction already cleans only the
initialized prefix in reverse initialization order. Do not silently
reinterpret legacy packages, reorder their observable cleanup, or
rewrite their signatures or identities. An adopting edition must
select the new cleanup ordering explicitly.

Direct moves of owned fields out of a structure with cleanup remain
invalid. A caller may use an operation that replaces a field with a
valid value. Process abort carries no cleanup guarantee.

Automatic cleanup is synchronous and has no ordinary failure result. An explicit consuming operation can report a result and update the owner's state before release. For a Linux descriptor, take the live descriptor, set the record to an empty state, then call close once. The automatic operation sees the empty state and skips release after either explicit outcome. Resource acquisition, ownership checks, and the meaning of the empty state belong to the resource API.

A synchronous cleanup operation is not necessarily non-blocking.
Where a coroutine can reach destruction, the compiler checks the
selected cleanup and all recursively destroyed components under the
coroutine's scheduling-effect bound on every reachable exit.
Reject a potentially thread-blocking cleanup on that coroutine
path; synchronous cleanup does not gain an implicit offload.
Give a blocking cleanup obligation to a suitable native owner
through an explicit transfer and settlement protocol.

### Linux file descriptor ownership

The selected `linux_file_descriptor` profile ties the owner to the recorded
Linux x86-64 `openat`, `fcntl(F_DUPFD_CLOEXEC)`, and `close` boundaries. The native compiler checks the
selected wrapper implementation and its selected raw syscall primitive
against the syscall registry. A numeric descriptor in ordinary code is
copyable. The exact record owns the affine capability and moves it with its
value. The native representation stores the descriptor in one private
`I32` field. A hidden constructor and release operation are available only
to generated code for the declaring package. The other fields are accessible
inside that package. An arbitrary scalar or C aggregate cannot initialize a
live owner. The existing C ABI by-value checks exclude noncopyable records.

- `resource::acquire(record::pkg::Resource { ... }, unsafe { syscalls::openat(...) })` supplies all ordinary initializers and omits the resource field. Acquisition also accepts `syscalls::fcntl(fd, 1030u32, 3u64)` in the unsafe block, with a literal descriptor 0, 1, or 2. This fixed command duplicates the descriptor with close-on-exec. The compiler evaluates the other initializers before the syscall. On a nonnegative result, it creates exactly one live owner. A negative result is returned as `Err(I64)`, with no owner.
- `resource::get(&owner)` borrows the owner and returns a copy of the numeric descriptor. The copy conveys neither ownership nor authority to release the descriptor. Unsafe code that invokes descriptor operations is responsible for preserving the owner's contract.
- `resource::release(&mut owner, |fd| unsafe { linux::syscalls::close(fd) })` requires exclusive access and the authority of the declaring package. The compiler validates that the closure calls the exact close boundary on its own parameter. It clears the stored ownership state before invoking that call. An already empty owner returns zero and performs no syscall.

The resource profile requires a cleanup body consisting of an unconditional
`resource::release(self, ...)` statement or an equivalent result-discarding
`let _` statement. This associated provider is callable only by destruction.
The explicit consuming release operation can map the raw close result for
its caller. The empty state prevents its destructor from issuing a second
close, including when a close reports an error.

```mermaid
stateDiagram-v2
    [*] --> Live: Recorded acquisition succeeds
    [*] --> [*]: Recorded acquisition fails
    Live --> Live: Move owner or read descriptor
    Live --> Empty: Take descriptor and attempt recorded close
    Empty --> [*]: Drop without another close
```

The check is structural and is part of native lowering. It relies on the
recorded operating-system semantics, exact call selection, and Rust's
enforcement of field privacy and moves. The formal verifier does not yet
prove arbitrary resource predicates, track logical tokens through all
control-flow and alias paths, or model implicit resource cleanup calls.

## Example

The source implementation of `stdlib.io` uses this canonical Linux declaration. The bound operation is `stdlib.File.dispose` with an explicitly safe `(self: &mut File) -> Unit` signature.

```json
{
  "name": "stdlib.File",
  "fields": [{"name": "fd", "type": "I32"}, {"name": "access", "type": "U8"}],
  "parents": [],
  "copy_policy": "forbidden",
  "cleanup": "dispose",
  "resource": {"field": "fd", "profile": "linux_file_descriptor"}
}
```

## Implementation and limits

The adopting edition is not implemented. Before release, cover full
and partial construction with distinguishable effects from an owner,
two own fields and two parent subobjects. Check the legacy and new
traces independently, including failure in a nested initializer,
early return, moved owners, and explicit release followed by implicit
cleanup. Reject providers with caller preconditions and providers that
cannot establish their own required safety premises. Run the tests
through authoring, commit or the applicable negative check, fresh
import and native builds at O0 and O3.

The [native integration test](../build/server/tests/structure_cleanup_target.py) saves and imports a package and exercises a real Linux descriptor through an owner move, a nested owner, an early return, and explicit close on success and failure. It also checks reachability of the cleanup provider through a C ABI export. The descriptor path still lacks general verification of automatic cleanup. [Static record cleanup](https://github.com/aivibeflow/LLMLang/blob/84b80f0f8c84d7cab75d5b187603e6373fe2abd7/draft/reports/implementation-070-static-cleanup.md) checks a separate closed set of non-resource owners and associated scheduling contracts. The [resource ownership test](../build/server/tests/resource_ownership_target.py) checks that foreign callers can read the descriptor number and cannot forge, modify, or prematurely release a file owner. The earlier `stdlib.io` release retains its native owner.
