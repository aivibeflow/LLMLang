# ADR-077 — Pin the required contract in a callback type

- **Status** — Accepted on 2026-12-10
- **Date** — 2026-12-10
- **Scope** — Source spelling and elaboration of checked LLMLang callable types
- **Related** — [Exact direct calls](020-immutable-objects-and-implhash-calls.md), [caller evidence](029-caller-scoped-verification-obligations.md), [builtin callable families](045-generic-builtin-interfaces.md), [checked callables](064-callable-safety.md), [foreign calling conventions](061-exact-package-dependency-versions.md#unified-imports-and-foreign-declarations), [target features](076-target-profile-capability-bitset.md)

## Context

An exact direct source call already names a required contract with
`call("implementation_hash", "required_contract_hash", args...)`. A
higher-order function must state what it requires of its callback at the
parameter declaration, before the implementation is chosen. The accepted
checked-callable model stores the signature and required contract as exact
references, but does not choose a readable source spelling.

## Decision

Use `Callable<Signature, "required_contract_hash">` at a type position.
`Signature` is an explicit parenthesized function parameter list followed
by `->` and the result type, with applicable signature qualifiers handled
by the adopting edition's signature grammar. The initial profile requires
a closed, exact callable shape. The second operand is a quoted function
contract digest: exactly 64 lowercase hexadecimal digits, with no prefix,
escapes, or interpolation. It is a compile-time reference, not a runtime
argument. The arrow signature distinguishes this form from the existing
two-type-argument `Callable<T,U>` and `CallableMut<T,U>` families.
Do not infer the required digest from a selected provider.

Example signature and body fragments (the example digest stands for an
existing function contract in the pinned package closure):

```text
apply_byte(x: I32, cb: Callable<(value: I32) -> I32,
    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef">) -> I32

cb(x)
```

The quoted hash has the same role as the second operand of
`call("implementation_hash", "required_contract_hash", x)`: it says what
the caller may rely on. The direct call attaches the hash to that call;
the callback type attaches it to the value interface. In `cb(x)` there
is no second hash operand or per-call override. A different required
contract needs a separately checked conversion or binding.

### Source elaboration and identity

Elaborate the inline shape using the edition's signature rules. Resolve or
intern its canonical `FUNCTION_SIGNATURES` record. Resolve the literal
to an exact function `CONTRACTS` record through the pinned package
closure. Type-check that contract against the shape, including referenced
parameter positions, result type, and applicable rule kinds. Reject a
missing digest, non-function contract, incompatible shape, or cyclic
semantic identity dependency. Do not select an uncontracted fallback.

The source form elaborates to the existing type operand
`{"callable":{"required_contract_hash":"<Hash>","signature_hash":"<Hash>"}}`.
The outer object has only `callable`; the inner object has exactly the two
required fields shown. Both are 64-digit lowercase hexadecimal SHA-256
references. They identify the exact function `CONTRACTS` and
`FUNCTION_SIGNATURES` rows, respectively. Canonical text uses compact
sorted-key JSON. These semantic dependencies participate in the enclosing
declaration's identity and closure; whitespace in the alternate spelling
does not enter the hash independently. The spelling adds no table, column,
wire field, hash domain, or ABI representation. The enclosing function's
own contract remains separately attached.

### Binding and calling

1. **Bind.** Check the supplied function or already admissible captured
   receiver against the exact callable shape. The provider may require no
   stronger premises and must guarantee at least what the required
   contract promises under those premises. Include safety, behavior,
   and applicable effects. The digests need not match. Provider
   conformance to its own contract is a separate obligation.
2. **Preserve.** Copying, moving, storing or forwarding preserves the
   required reference and existing capture permissions. Passing a value
   already checked against a different contract needs a separate checked
   conversion, not a relabeling of the digest.
3. **Invoke.** Check the actual arguments and caller state against the
   required premises at each call and use only the required guarantees.
   If a contract accepts all inputs from 0 to 255 and guarantees a result
   in that range, a provider accepting only 0 to 127 fails binding. A call
   with 256 fails its precondition even if one provider accepts that input.

Any commitments about when or how often the enclosing function invokes,
stores or forwards the callback belong to the enclosing function's
contract. The type does not grant permission to retain a borrow, escape
a scope, or migrate a capture to another thread. This decision does not
define a new capture model, foreign callback conversion, or ABI. C
function-pointer shape and calling convention remain separately checked.

An indirect invocation contributes `lang.indirect_call` even if optimized
to a direct call. Apply a callback contract's `only_features(...)` to
the exact governed provider closure of each admissible executable binding.
The outer caller's applicable restrictions separately cover its own
closure, including reachable indirect callees. A contract reference by
itself neither selects a callee nor proves a complete feature set.

## Alternatives and validation

Repeating the hash at each indirect call allows conflicting requirements
and hides the bound from callers that supply a callback. Keeping it only
on the outer function makes it hard to preserve when stored or forwarded.
A separate `Contract_<hash>` notation adds a new reference form without
changing the object it names.

Before claiming support, gate this grammar on edition adoption and verify:

- Round-trip the type through canonical SPG and recover the same two pins.
  Confirm that whitespace preserves identity and different valid contract
  digests give different type identities.
- Accept a proven refining provider with a different digest. Refuse a
  stronger precondition, weaker postcondition, unmet safety or effect
  obligation, unresolved digest, wrong record kind, incompatible signature,
  legacy edition, and a per-invocation hash override.
- Preserve the contract through forwarding and check premises per call.
  Reject unsupported capture escape and unchecked foreign conversion.
- Preserve existing exact direct calls and builtin callable families.
  Check indirect feature closure, including a forbidden transitive feature
  and an unresolved indirect target set.

The decision specifies the source form for an adopting edition. The current
compiler does not implement this form. Legacy callable and native callback
implementations are not conformance evidence for it.
