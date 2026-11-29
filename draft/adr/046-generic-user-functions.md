# ADR-046 — Define parametric user functions

- **Status** — Proposed
- **Date** — 2026-11-29
- **Scope** — User-defined generic functions, local inference, static specialization, and contracts
- **Related decisions** — [Exact implementation calls](020-immutable-objects-and-implhash-calls.md) · [Caller-scoped obligations](029-caller-scoped-verification-obligations.md) · [Signature storage](033-function-signature-storage.md) · [Language versions](038-composite-language-version.md) · [Generic builtin interfaces](045-generic-builtin-interfaces.md)
- **Design sources** — [RT-04 generics and dispatch](../../research/language-design/RT-04/RESEARCH-SCENARIO-42-GENERICS-CONSTRAINTS-AND-DISPATCH.md) · [RT-04 inference scope](../../research/language-design/RT-04/RESEARCH-SCENARIO-60-TYPE-INFERENCE-SCOPE-AND-ANNOTATIONS.md) · [RT-04 coherence](../../research/language-design/RT-04/RESEARCH-SCENARIO-71-INTERFACE-IMPLEMENTATION-OWNERSHIP-AND-COHERENCE.md) · [RT-05 provider binding](../../research/semantic-representation/RT-05/RT-05-GENERIC-PROVIDER-BINDING-2026-11-25.md) · [RT-18 language versioning](../../research/packages-and-ecosystem/RT-18/LANGUAGE-VERSIONING.md)

## Context

Users need to write functions such as selecting a fallback for an
`Option<T>` once and call them with multiple concrete types. Keeping
type checking in LLMLang lets source programs and their proofs use the
same rules across backends. It also gives package clients a stable
declaration to check independently of the provider's body.

## Proposal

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

### Calls and inference

Resolve an ordinary interface or direct implementation pin under the
existing lookup rules. Freeze the exact selected `ImplHash` and required
contract before solving type arguments. A generic binding selects one
provider for its declared callable family on that target. Argument
types do not select a more specific binding. Providers need a compatible
quantified signature. Their preconditions and outcomes must satisfy
the attached contract obligations over the admitted instantiations.

The proposed syntax supplies explicit arguments as
`numbers::or_else::<I64>(value, fallback)` or
`call::<I64>("impl_hash", "required_contract_hash", value, fallback)`.
An explicit list supplies every argument in declaration order. Inside
another generic function, that list may contain its declared type
variables. Omitted arguments are inferred only at the current call:

1. Form type equations between the value arguments and their
   parameter types. Add the result equation if the surrounding annotation,
   argument position or return position supplies an expected type.
2. Unify by declaration identity and type structure. A repeated
   variable must resolve to one canonical type. After substitution,
   apply ordinary argument, conversion, ownership and result checks.
3. Accept one complete substitution. Reject inconsistent or incomplete
   substitutions at the call site. A complete explicit list or a
   local type annotation can resolve missing information. Contracts,
   backend coercions and unrelated statements supply no inference inputs.

For example, for a function with signature `<T>() -> Option<T>` and
body `{ None }`, a call in the initializer of
`let value: Option<I64> = options::empty();` can infer `I64`.
`options::empty::<I64>()` also fixes the argument. A call with neither
an expected type nor explicit arguments is ambiguous.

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
proposal adds context material and keeps the existing table columns.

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
unchecked runtime assertion insertion are outside this proposal.

```mermaid
flowchart LR
    D["Check the generic declaration"] --> C["Resolve a call and its contract"]
    C --> I["LLMLang resolves the type arguments"]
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

Requiring every type argument would bound inference further and add
annotations to routine calls. Cross-module inference would make API
types depend on unrelated source. Local call-site inference preserves
explicit public signatures and supports typed result contexts.
Nominal bounds and witness-based dispatch can extend the proposed
model after their coherence, ownership and proof rules are defined.

Before adoption, check canonical signature round trips, multiple
instantiations of one declaration, ambiguous result-only calls,
conflicting occurrences of `T`, and abstract operations that lack
typing rules. Check provider changes at fixed signatures, platform
binding, dependency versions, recursive specialization, and proof
isolation between concrete tuples. Compare emitted execution and
verified obligations on the same checked instances. These are
validation criteria for the proposal.
