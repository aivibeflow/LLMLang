# ADR-086 — Prove concrete function outcomes using callee theorems

- **Status** — Accepted
- **Accepted** — 2026-12-29
- **Date** — 2026-12-29
- **Scope** — Scalar function contracts and modular source proofs in a future language profile
- **Related** — [Caller obligations](029-caller-scoped-verification-obligations.md), [Scalar contracts](037-scalar-contract-language.md), [Contract identity](039-unified-compilation-and-contract-verification.md), [Run history](069-package-verification-run-history.md), [Verification IR](082-native-verification-ir-and-vcg.md), [Checked evidence](083-self-hosted-sat-smt-and-certified-proof-checking.md)

## Context

An author may know that division of −7 by 2 must yield −3 before writing
a general rounding contract. The same expectation can later detect a
weakened specification. Running a program for each example cannot reuse
a theorem already proved for a helper. A postcondition alone can hold
vacuously when the input is excluded or the function raises an error.

## Decision

Authors may include zero or more `function_case` rules in a provided,
public or caller-required contract. Each example states an independently
chosen expectation for one tuple of arguments. Contracts without examples
retain their existing meaning. Prefer applying an existing theorem
over duplicating its coverage with tests.
The verifier must neither launch the subject nor interpret it for this
check, including on failure or timeout. A separate `process_case` retains
its own execution policy. No existing verification gate changes.

Start with deterministic, pure, loop-free functions over Boolean and
fixed-width integer scalars with checked operations and acyclic calls
within this fragment. Reject unsupported subjects, including external
effects, recursion and composed contracts. Resolve each use
against its actual signature. One contract may serve several roles.

| Role | Meaning of a declared case |
| --- | --- |
| Provided | Prove the outcome for each implementation providing the contract. |
| Public | Establish the guarantee for each provider bound to the interface. Interface callers can use it through that public contract. |
| Caller-required | Establish the guarantee for the callee selected by the pinned call. The caller can rely on it through that requirement. |

A declaration introduces a claim. A caller proof that uses the claim
remains conditional until the matching provider evidence is checked.
No case can justify itself, directly or through a dependency cycle.

### Logical records

These example rules for signed 64-bit division assume a separate
declaration of DivisionByZero.

```json
[
  {"kind":"function_case","predicate":{"args":[-7,2],"expect":{"ok":-3}}},
  {"kind":"function_case","predicate":{"args":[1,0],"expect":{"error":"DivisionByZero"}}}
]
```

Use the existing tables. All hashes below are SHA-256 digests expressed
as 64 lowercase hexadecimal digits. The complete logical rows for this
kind follow. Absent fields must carry no value.

| Table | Fields and constraints |
| --- | --- |
| CONTRACT_RULES | Composite primary key (`contract_hash`, `rule_hash`). Both hashes required. The first references CONTRACTS and must identify a function contract. Required text `kind` is `function_case`. Required object `predicate` has the shape below. Optional text `error_label` and `check_boundary` are absent. |
| VERIFICATION_OBLIGATIONS | Required primary key `obligation_hash`. Required text `kind` is `function_case`. Required `verification_context_hash` identifies the retained inputs, including the role. Required `caller_impl_hash` and conditional references follow below. Optional `struct_impl_hash` is absent. |

Implementation hashes reference FUNCTIONS and contract hashes reference
CONTRACTS. Use the following fields for each role. Omit all other
conditional references. Keep ordinary compatibility and refinement
obligations separate.

| Role | `caller_impl_hash` | Additional references |
| --- | --- | --- |
| Provided | Provider | Read the provided contract from the provider row. |
| Public | Bound provider | `public_contract_hash` identifies the interface contract. Verify the interface and binding retained in context. |
| Caller-required | Actual caller | `callee_impl_hash` identifies the provider and `caller_required_contract_hash` identifies the requirement. Verify both against the resolved call edge. |

The predicate has exactly two required fields. `args` is an ordered array
of literals, one per parameter, including an empty array for zero parameters.
`expect` is an object with exactly one field, either `ok` with a result
literal or `error` with the nonempty text label of a declared error.
Accept JSON Booleans and exact decimal integers in the resolved type's
range. Reject floating-point syntax, coercions, duplicate keys, unknown
fields and duplicate input tuples within a contract. Preserve full integer
precision. An error carries no value.

Dispatch by rule kind. Hash the kind and canonical predicate including
argument order, literal kinds, outcome tag and payload. Include the rule
hash in the contract's sorted rule identities. An edit can therefore change
contract and implementation pins. Register the versioned grammar, dedicated
predicate wire variant, canonical codec and hash domains before enabling import or authoring.
Existing profiles reject this kind. This decision allocates no wire tags.

### Claim and diagnostics

For arguments a and expected tagged outcome e, prove

```text
P_role(a) AND P_provider(a) AND wp_total(provider_body, outcome = e)(a)
```

P_role and P_provider conjoin the ordinary preconditions of the contract
in use and the provider's own contract respectively. Establish both
without assuming the case. The total weakest precondition requires every
path from that input to terminate safely with exactly e. A declared error
is a terminating outcome. A trap, divergence or different error violates
the claim. Cases leave ordinary input domains unchanged. Retain universal
body, refinement and call compatibility checks independently of cases.

Also report whether the ordinary rules of the contract in use
determine e. Let A(a) contain all representable successes satisfying
every postcondition and every
declared error whose guards hold. Check both membership of e and absence
of alternatives. An empty set or excluded expectation conflicts with the
case. If e and another outcome are allowed, report ambiguity and continue
with the body proof. A model of an alternative permitted by a weak contract
alone cannot refute the implementation.

For instance, a zero-divisor guard permits DivisionByZero. A postcondition
that allows success with zero on that input leaves two alternatives.
Requiring a nonzero divisor for success removes that ambiguity when no
other error is permitted. A proved case remains valid under an ambiguous
specification if the body proof and all other required checks succeed.

### Modular proof construction

1. Reuse a checked theorem for the same provider, arguments and outcome
   when its premises hold. Alternatively, instantiate a total conformance
   proof with A(a) = {e}, using refinement or compatibility to transfer
   the provider guarantee to the role in use. Both routes require input
   admission. Neither requires reopening the provider body.
2. Otherwise specialize the subject's typed Verification IR at a. Generate
   conditions for every path, including checked arithmetic and error
   propagation. At each call prove the pinned required precondition under
   the path condition. Introduce a fresh outcome and prove the continuation
   for every outcome allowed by that requirement. A case visible through
   the pinned contract fixes the outcome only where the path proves that
   the actual arguments equal the case tuple. Otherwise retain all
   alternatives or split the proof on equality.
3. Discharge each call premise using the exact provider's checked body
   conformance, termination and compatibility with the pinned requirement.
   For interface dispatch also check the binding and public refinement.
   Check each consumed case theorem against that provider. Ordinary
   compatibility alone cannot establish a case. Resolve dependencies
   transitively. A weak requirement may need a
   stronger proved lemma exposed through a revised call contract. Never
   silently assume private provider facts or use cyclic justification.

For example, let `twice(x) = inc(inc(x))` propagate errors. Suppose the
required contract guarantees success with x + 1 for x below I64_MAX and
the provider has a checked total proof. The same proof supports both calls.

```mermaid
flowchart TD
    L["Checked inc theorem and compatibility"] --> A["40 below maximum gives Ok 41"]
    L --> B["41 below maximum gives Ok 42"]
    A --> B
    B --> T["twice at 40 gives Ok 42"]
```

Each use has its own range check. If the contract promises only an increase,
42 no longer follows from that inequality alone. Two public cases for
40 and 41 guaranteeing Ok(41) and Ok(42) respectively would suffice
through the verified interface. They imply no exact value at 43.

### Evidence and reuse

Derive one obligation per resolved contract use and rule. Hash the kind,
applicable references and context for its identity. Bind the context to
the role, contract and rule hashes, provider contract, applicable binding
or call edge, resolved signature, language and target semantics, generator version
and consumed premises. Report by obligation hash so cases cannot overwrite
one another. Record attempts in the existing verification run history.
Keep the source, typed IR, generated goals, exact solver queries, polarity,
assumptions, dependency proofs and checker versions traceable.

Check premise consistency and independently verify each proof.
A solver verdict or historical success row alone cannot prove a case. Confirm a refutation against formal source semantics without
running the subject. Distinguish excluded inputs, proved mismatches and
unresolved goals. Missing, conditional, unsupported, stale or inconclusive
required evidence blocks admission. A timeout gives no counterexample.

Revalidate the dependency closure on reuse. A changed provider behind a
stable interface needs applicable provider and binding proofs. Reuse a
caller derivation only if its subject, context and consumed premises still
match. A changed direct pin can change the caller itself. The claim covers
one source call and conveys no executable or operating system guarantee.

## Adoption checks

Before activation, independently check generated obligations against source
semantics. Round-trip both outcome tags and integer limits. Reject malformed
records, conflicting tuples and old-profile imports. Check two cases on one
body, an excluded input, a wrong rounding result, a permitted extra error,
a missing termination premise and a reused callee with two argument checks.
Check a contract with no cases and one shared across all three roles.
Replace a public provider with one that violates the case. Reject a proof
that assumes a case on unequal arguments or relies on itself transitively.
Remove one call check, swap a rule or provider, replay a stale certificate
and force a timeout. None may yield an unsupported success. Verify that no
case path invokes a process runner or subject interpreter.
