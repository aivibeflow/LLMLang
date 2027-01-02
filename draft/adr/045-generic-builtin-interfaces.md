# ADR-045 — Bind and specialize generic builtin interfaces

- **Status** — Accepted
- **Accepted** — 2026-11-29
- **Date** — 2026-11-29
- **Scope** — Generic builtin signatures, call resolution, specialization, and proof evidence in the native MVP
- **Related decisions** — [Canonical signatures](027-scalar-spg-relational-projection.md#function-signature-records) · [Builtin visibility](034-built-in-function-prefix.md) · [Binding targets](035-platform-specific-bindings.md#binding-selection) · [Primitive contracts](040-native-primitive-contracts.md)
- **Design sources** — [RT-04 generics and dispatch](../../research/language-design/RT-04/RESEARCH-SCENARIO-42-GENERICS-CONSTRAINTS-AND-DISPATCH.md) · [RT-05 generic provider binding](../../research/semantic-representation/RT-05/RT-05-GENERIC-PROVIDER-BINDING-2026-11-25.md)

## Context

`len` operates on different element types. `zip` accepts two independently
typed iterators and returns pairs. A function per concrete input shape
would duplicate interfaces and require callers to choose backend-specific
variants. A Rust method call would also hide both the provider and the
contract from the LLMLang graph.

## Decision

### Signature and identity

Declare one interface with a parameterized signature on its registered
implementation. The canonical signature is UTF-8 text. A generic prefix
contains nonempty, ordered, distinct identifier names in angle brackets,
separated by comma and space. It immediately precedes the ordinary
parameter list. The types may refer to those variables. Nested type
arguments use commas with no spaces. For example:

```text
<T>(value: Sequence<T>) -> Usize
<T, U>(value: Iterator<T>, other: Iterator<U>) -> Iterator<Pair<T,U>>
```

`Sequence<T>` admits arrays, slices, and vectors of element type `T`.
`Iterator<T>` denotes an iterator yielding `T`. The exact registered
operation supplies the accepted receiver family, its borrowing convention,
effect tags and executable behavior. In the decoded signature,
`type_parameters` is an ordered array of strings present for generic
signatures. `parameters` is the ordered array of named types and
`result` is the result type. Type variables retain their written names
in the canonical form.

| Existing record field | Logical type and constraint |
| --- | --- |
| `FUNCTION_SIGNATURES.function_signature_hash` | Required digest and primary key. SHA-256 of `llmlang-function-signature/v2`, a zero byte, the owning language version, a zero byte, the owning component registry digest, a zero byte, and the full canonical signature text. Strings use UTF-8. For these hash input bytes only, encode the registry digest as the ASCII literal `sha256:` followed by its 64 lowercase hexadecimal digits to preserve the v2 calculation. Store the resulting signature digest as 64 lowercase hexadecimal digits without a prefix. |
| `FUNCTION_SIGNATURES.function_signature_content` | Required UTF-8 string, including any generic prefix. |
| `FUNCTIONS.function_signature_hash` | Required foreign key to the signature row. Resolve it under the implementation's owning package manifest. |

The function implementation identity uses the decoded typed signature as
part of its input with the canonical body and provided contract. Thus
the ordered type variables affect both signature and implementation
identity. Use the same SPG table layout for concrete and generic signatures.
Only the authorized `builtin` provider can implement primitive wrappers.
Any package can implement a supported ordinary generic body. The
`stdlib` package is one such provider. Ordinary generic bodies support type variables,
`Option<T>`, `Result<T,E>`, and native concrete types. Parameter types
also support `Sequence<T>`, `Shared<T>`, `Callable<T,U>`, and
`CallableMut<T,U>`. A sequence parameter
borrows an array, slice, or vector as a shared slice. A callable
parameter consumes a synchronous unary callable and can invoke it
by its parameter name. `CallableMut<T,U>` accepts a synchronous unary
callable that can be invoked repeatedly and can mutate its captures.
`Shared<T>` is a shared borrow and can also describe the input of a
`CallableMut`, for example `CallableMut<Shared<T>,Bool>`. The Rust
backend infers types and checks borrows and moves at each use.

`MutIterator<T>` borrows a mutable iterator for the duration of a call.
The caller supplies an iterator value or mutable place and the call
borrows that receiver exclusively. Traversing the iterator advances that
same receiver.

The checked-callable spelling with an explicit arrow signature and a quoted contract digest is distinct from the existing two-type-argument `Callable<T,U>` and `CallableMut<T,U>` families. This spelling does not add contract evidence to an ordinary legacy builtin callable. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Resolution and compilation

1. Resolve a source call such as `builtin::is_empty(bytes)` through the
   caller's selected dependency version and exact interface. Select the
   binding for the build target using the existing architecture and OS
   priority rules. Direct implementation pins to registered source
   operations are rejected.
2. Load the selected implementation. For a primitive wrapper, match its
   registration, signature, provided contract and target model. Check
   that the selected wrapper implements the registered operation and
   bind its exact `ImplHash` in the evidence. For an
   ordinary body, use its typed signature. Check arity before lowering.
3. Record the `call_compatibility` obligation with the caller
   implementation, selected callee implementation and required
   contract. The verification context identifies the target, selected
   binding and interface revision. Retain the edge when code generation
   expands the operation at the call site.
4. Apply the registered receiver convention and lower the operation.
   The current Rust backend infers concrete types and checks the
   receiver, borrowing, and result use during compilation. The source
   operation is instantiated in the caller. For an ordinary generic body,
   lower the definition to a generic Rust function and let the compiler
   instantiate it at concrete uses. Such an export is a generic Rust
   item and does not provide a C ABI entry point.

```mermaid
flowchart LR
    C["Source call and operands"] --> B["Resolve interface and target binding"]
    B --> G["Record SPG call obligation"]
    B --> R["Check primitive wrapper or ordinary signature"]
    R --> L["Lower primitive or instantiate ordinary body"]
    G --> E["Revision-bound verification evidence"]
```

The two paths retain the same provider and contract even when the
artifact contains an inline operation.

### Trust and limits

An applicable registry entry identifies the raw `builtin__*` name,
provided contract, preconditions, outcomes and effects. A source
operation uses a single `source_operation` outcome with a string
`operation` matching the primitive name after `builtin__`. The
registered implementation and contract are checked for the requested
target. The compiler rejects a call to an unregistered source
operation. Conformance to the native primitive contract is reported
as `ASSUMED`. A proof may consume the supported floating-point
models and must record their contract digests. A required proof
outside the available model blocks publication.

For a generic shared sequence call, infer type arguments from the
typed operands and retain their order in the verification context
along with the selected provider inputs. Backend-only type inference
does not contribute additional stored type arguments. A future
backend must implement the declared operation and its type, borrowing
and effect rules while preserving the same resolution boundary.
General user-defined generics and their specialization identities are
separate design work.

### Shared sequence length

Use `builtin::len(value)` to request the element count through the
retained `builtin.len` interface with signature
`<T>(value: Sequence<T>) -> USize`. Only the authorized provider can
invoke `builtin__len`. Evaluate the operand once and borrow the sequence
without moving or reading its elements. The result counts elements,
including zero-sized elements, and has the fixed 64-bit unsigned
representation of `USize`. A proof about an indexed view must establish
that the length refers to that same view. Preserve the call obligation
even when native emission inlines the operation.

A qualified `slice::len` call has no implicit primitive authority.
An ordinary interface with that path needs its own binding and contract.
Existing direct length observations in stored bodies still require their
original checks during migration. Migrate a caller by retaining the
provider declaration and import, rebuilding the typed call and renewing
the affected obligations and evidence. Replacing a spelling alone cannot
establish the provider or the validity of a borrow.

The current shared-call implementation supports a direct scalar result
or a comparison with an unsuffixed integer literal or an integer
parameter of the exact result type. The comparison accepts the call
on either side. The typed form places the call first and reverses the
ordering operator when needed. The other operand must be a literal or
an immutable input, so this cannot reorder two calls. The call borrows
shared sequence parameters. It requires a rule-free contract and a reviewed
target model without preconditions or effects. The length model on
Linux x86-64 is an explicit assumption. Other direct observations in
the existing traversal and bootstrap paths still await migration.

### Observed callback results

In LLMLang `2.5.8.1.1`, an ordinary slice traversal can declare
`first_observation(value, predicate)` in an `ensures` rule. The arguments
name its shared sequence and reusable Boolean callback parameters. The
contract observes actual callback results and their input indices. A
`Some(i)` result requires one call at each index from zero through `i`,
all earlier calls returning false and the call at `i` returning true.
A `None` result requires one false result at every index in the slice.
The contract applies when callback invocations return normally and does
not invoke the callback again to check the contract.

The supported source fragment is a counted `while` loop with a local
cursor, a fixed length read and conditional return. The verifier derives
verification conditions for bounds, cursor progress, observed index order
and the result from the source. It checks loop entry and preservation
with an invariant relating the cursor to the observed false prefix.
Verification records the implementation, contract rule and solver in
the evidence tables.

The same contract supports an exclusive iterator input and a `for` loop.
It observes each `next` event and calls the predicate once per yielded
item. Returning `None` consumes the first `next` event that yields no
item. Later calls may advance the same iterator again. If a predicate
returns false at `USize`'s maximum index, the checked increment traps.
The iterator proof treats the effects of each `next` event and predicate
call as part of that observation, including the terminal `next` event.

An exclusive iterator traversal can declare
`first_iterator_event(value)` for a `MutIterator<T>` parameter and an
`Option<T>` result. The contract requires exactly one call that advances
the borrowed iterator. On a yield, the function transfers the item from
that call into `Some`. On an empty event it returns `None` with the
iterator state left by that event. A subsequent call can yield another
item. The verifier derives the two branches from a `for` loop over the
exclusive iterator and checks that the yield branch returns its bound
item before the next iteration. This profile covers normally returning
iterator steps.

## Alternatives and validation

A concrete wrapper per type combination makes backend signatures
simple and duplicates the public API. Implicit host method resolution
would couple the source operation to a compiler backend. The bound
interface retains one declaration and gives specialization an exact
provider and contract.

The SPG round-trip test covers nested type arguments and ordered
binders. Native execution covers one `len` interface instantiated
for arrays of `F32` and `F16`. Migrated packages and examples exercise
sequence, iterator, checked integer, and float operations. The MCP
suite exercises rejected method calls, bad arity, and registered
float proof evidence. The native integration suite exercises sequence
borrowing, consuming result values, and invoking a move-only callback
in an ordinary generic body.
