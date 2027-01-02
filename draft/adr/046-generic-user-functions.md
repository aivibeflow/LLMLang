# ADR-046 — Define parametric user functions

- **Status** — Accepted on 2026-12-08
- **Date** — 2026-11-29
- **Scope** — User-defined generic functions, explicit type arguments, static specialization, and contracts
- **Related decisions** — [Exact implementation calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Signature storage](027-scalar-spg-relational-projection.md#function-signature-records) · [Language versions](038-composite-language-version.md) · [Generic builtin interfaces](045-generic-builtin-interfaces.md)
- **Design sources** — [RT-04 generics and dispatch](../../research/language-design/RT-04/RESEARCH-SCENARIO-42-GENERICS-CONSTRAINTS-AND-DISPATCH.md) · [RT-04 inference scope](../../research/language-design/RT-04/RESEARCH-SCENARIO-60-TYPE-INFERENCE-SCOPE-AND-ANNOTATIONS.md) · [RT-04 coherence](../../research/language-design/RT-04/RESEARCH-SCENARIO-71-INTERFACE-IMPLEMENTATION-OWNERSHIP-AND-COHERENCE.md) · [RT-05 provider binding](../../research/semantic-representation/RT-05/RT-05-GENERIC-PROVIDER-BINDING-2026-11-25.md) · [RT-18 language versioning](../../research/packages-and-ecosystem/RT-18/LANGUAGE-VERSIONING.md)

## Context

Users need to write functions such as selecting a fallback for an
`Option<T>` once and call them with multiple concrete types. Keeping
type checking in LLMLang lets source programs and their proofs use the
same rules across backends. It also gives package clients a stable
declaration to check independently of the provider's body.

## Decision

### Declarations and type checking

The first edition supports first-order type parameters on functions.
Every generic function declares its ordered type parameters, named
value parameters and result. A type parameter denotes a proper type,
such as `I64` or `Option<I64>`, and is scoped to that declaration,
its body and contracts instantiated against it. Its name is unique
among the type parameters. A type expression can use the bound variable
or apply a supported type constructor to it.

Use the canonical signature syntax already used for builtin signatures.
Persist only the signature text in `FUNCTION_SIGNATURES` and the body
block in `FUNCTIONS.canonical_body`. For example:

```text
<T>(value: Option<T>, fallback: T) -> T
```

```text
{
    match value {
        Some(item) => item,
        None => fallback,
    }
}
```

Check the declaration once under its own manifest, treating each
parameter type as abstract. Repeated occurrences of a type variable
have one identity. A generic body may move or borrow values under
ordinary ownership rules and use operations justified by declared
type structure. For example, it may match on `Option<T>`, but adding
two values of unconstrained type `T` is a type error. A type that
happens to work at one call site supplies no capability to the generic
body. The first edition has unconstrained type parameters and equalities
expressed by repeated variables. Trait bounds, associated types,
polymorphic callable values, and implicit instance lookup require
additional decisions.

The exact signature text includes the ordered binder names in
`function_signature_hash`. The decoded signature, body, provided
contract and existing exact dependencies contribute to `ImplHash`.
Renaming a binder can change those hashes. Compare quantified callable
types for compatibility by binder position after resolving exact type
references. Type variables are independent of interface names and
platform binding selection.

### Calls and explicit type arguments

Resolve an ordinary interface or direct implementation pin under the
existing lookup rules. Freeze the exact selected `ImplHash` and required
contract before solving type arguments. A generic binding selects one
provider for its declared callable family on that target. Argument
types do not select a more specific binding. Providers need a compatible
quantified signature. Their preconditions and outcomes must satisfy
the attached contract obligations over the admitted instantiations.

Supply type arguments explicitly as
`numbers::or_else::<I64>(value, fallback)` or
`call::<I64>("impl_hash", "required_contract_hash", value, fallback)`.
Every call to a user-defined generic function supplies a complete
type-argument list in declaration order. Inside another generic
function, the list may refer to that function's declared type
parameters. Resolve each listed argument in the caller's exact type
environment and substitute it in the chosen provider's checked
signature, body, and contracts. After substitution, apply the
ordinary argument, conversion, ownership, and result checks.

Reject a missing, partial, excess, or unresolved list. Do not infer
type arguments from value arguments, an expected result type, a
surrounding annotation, a contract, or the backend. A mismatch with
the explicit substitution is an error, not a reason to select a
different substitution or provider. This rule does not change the
separate typing or calling rules of builtins.

For example, with signature `<T>() -> Option<T>` and body `{ None }`,
`options::empty::<I64>()` is valid.
`let value: Option<I64> = options::empty();` is rejected even though
the annotation identifies a compatible result type.

The initial checked-callable source form requires an exact closed signature and an exact function contract. It does not introduce polymorphic callable values or inference of a required contract from a provider. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Specialization and evidence

The first backend route statically specializes reachable concrete
instantiations after LLMLang type checking. The specialized body
substitutes the ordered argument list into the checked declaration.
Preserve the original evaluation and ownership semantics. Recursive
calls that propagate different type arguments within a recursive group
are outside the first edition. Check same-instantiation recursion
under the ordinary termination and verification rules.

An instantiation identity contains the selected `ImplHash` and the
ordered list of canonical type identities under the owning language
definition. Resolve named type references to their exact package and
implementation pins before computing this identity. Reuse the existing
call-compatibility record with its caller, callee, required contract,
and verification context hash. Add the ordered resolved type arguments
to the canonical material for that context hash. Include the existing
language, target, binding and contract provenance. Distinct argument
tuples at the same callee produce distinguishable obligations. This
decision adds context material and keeps the existing table columns.

Build and verification reuse must be scoped to the exact instantiation.
When a build specializes or inlines provider code, the result depends
on that provider implementation and the selected dependencies used by
its body. An unchanged printed signature alone gives no compatibility
claim for an old proof or generated artifact.

Instantiate the required and provided contract predicates with the same
type substitution used for the body. Type-check the rule set against the
quantified signature before proving any instance. Check the actual
caller's precondition obligations and the selected provider's body and
refinement obligations. A proof over one concrete tuple applies to that
tuple. A public generic guarantee across all admitted tuples requires
parametric evidence or a separately justified exhaustive domain.
An unsupported mandatory proof blocks publication under the existing
verification policy. Generic native ABI exports, dynamic dispatch and
unchecked runtime assertion insertion are outside this decision.

```mermaid
flowchart LR
    D["Check the generic declaration"] --> C["Resolve a call and its contract"]
    C --> I["Resolve the complete explicit type list"]
    I --> S["Specialize the checked body"]
    I --> V["Instantiate the proof obligations"]
```

The type substitution is shared by specialization and verification.
The backend receives the checked instantiation.

### Versioning and rollout

Register an explicit language definition before enabling user generics.
The release must record the applicable syntax and type-system component
revisions in the existing manifest tuple. Validate dependencies under
their owning definitions and the toolchain's compatibility rules. Keep
existing signature text and semantic hashes for monomorphic functions.
The first rollout can check private generic functions and their concrete
calls before enabling public generic exports with parametric proofs.

## Alternatives and validation

Explicit arguments add annotations to routine calls, but make the
specialization inspectable at the call site and independent of an
enclosing type annotation. Local and cross-module inference are not
admitted. Nominal bounds and witness-based dispatch remain separate
work, subject to coherence, ownership, and proof rules.

Before claiming support, check canonical signature and explicit call
round trips, multiple concrete instantiations of one declaration,
missing and incomplete type lists even with a fully expected result,
excess and unresolved arguments, type mismatches after substitution,
and abstract operations without typing rules. Check provider changes
at fixed signatures, platform binding, dependency versions, recursive
specialization, and proof isolation between concrete tuples. Compare
execution and verification on the same checked instances. Acceptance
of this decision does not register an adopting edition or claim native
implementation or verification support.
