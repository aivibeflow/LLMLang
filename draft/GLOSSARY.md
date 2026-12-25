# LLMLang Draft Glossary

**Status:** Terminology proposal for the draft specification  
**Scope:** Semantic identity, type identity and representation, ABI contracts, operation calls, implementation identity, and contract-based implementation discovery.

This glossary establishes names for concepts that must remain distinct in the language model. Definitions are proposed terminology, not yet normative language semantics.

## Supporting research (non-normative)

- Structural/type identity, representation requirements, derived layout, and C ABI terms are explored in the [RT-09 structural identity and ABI proposal](../research/compiler-and-translation/RT-09/RT-09-STRUCTURAL-TYPE-IDENTITY-LAYOUT-AND-C-ABI-PROPOSAL.md), with related type-alias and layout/ABI studies in [Scenario 70](../research/language-design/RT-04/RESEARCH-SCENARIO-70-TYPE-ALIASES-NEWTYPE-AND-OPAQUE-ABSTRACTIONS.md) and [Scenario 72](../research/compiler-and-translation/RT-13/RESEARCH-SCENARIO-72-SUM-TYPE-LAYOUT-ABI-AND-INTEROPERABILITY.md). These are candidate analyses; they do not establish a canonical hash encoding or a validated production ABI.
- Contract, Operation, implementation, and conformance-class identities are cross-reconciled in [RT-20 Contract Identity and Compatibility](../research/toolchain-and-collaboration/RT-20/RT-20-CONTRACT-IDENTITY-AND-COMPATIBILITY.md), with bounded prior models in [Scenario 10](../research/packages-and-ecosystem/RT-12/RESEARCH-SCENARIO-10-CONTRACT-IMPLEMENTATION-BINDINGS.md) and [Scenario 14](../research/language-design/RT-02/RESEARCH-SCENARIO-14-FORMAL-BEHAVIORAL-CONTRACTS-AND-REFINEMENT.md). The mapping from exact Contract identity to behavioral conformance remains open.
- Public-interface terminology is proposed in [RT-05 Public Interfaces and Contract Refinement](../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md); the [receipt-rebind pilot](../research/semantic-representation/RT-05/PUBLIC-INTERFACE-VERIFICATION-REBIND-2026-11-24.md) is a bounded evidence example, not a general source proof.
- Assumption, authorization, conditional-proof, discharge, and closure terminology maps to [RT-36 Formal Verification Assumptions and Trust](../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md). The general trust and admission policy remains open. [ADR-040](adr/040-native-primitive-contracts.md) and [ADR-069](adr/069-package-verification-run-history.md) define scoped native assumptions and verification records.

These links establish research traceability only; they do not make the referenced proposals normative or validate every glossary claim.

## Type, identity, and ABI terms

### Structural Identity

The canonical, name-independent identity of a data shape. For aggregate types it commits to the aggregate kind, field count and order, and the structural identities of member types. Field names, type names, aliases, source locations, and consumer-specific meaning are excluded. The exact canonical encoding and recursive-type algorithm remain open.

### Identity Hash

The domain-separated content hash of a canonical Structural Identity. Equal Identity Hash values identify equal canonical structural descriptions; they do not establish foreign-language nominal compatibility, physical layout equality, or behavioral equivalence.

### Type

A description of the admissible representation and uses of values.
In the exact-layout structure profile, a structure type selects a
layout, which in turn selects an exact declaration. The preceding
profile starts with structural identity and representation
requirements. Behavioral expectations belong to applicable contracts.

### Type Hash

In the exact-layout structure profile, the domain-separated hash of
the selected Layout Hash. In the preceding profile, it hashes the
structural identity and canonical type requirements. Function call
classification is part of the function ABI.

### Layout

The resolved physical representation of a value, including size,
alignment, field offsets, padding, array stride, and field encodings
where supported. The layout engine uses the target ABI profile to
calculate and validate placement.

### Layout Hash

In the exact-layout structure profile, the hash of the exact
structure declaration hash, target ABI profile identity and version,
and canonical layout descriptor. In the preceding profile, the Type
Hash supplies the type input instead of the declaration hash. The
layout identifies the stored representation. The function ABI
defines how the value crosses a call boundary.

### ABI Profile

A versioned set of target-specific rules for data representation and function-call lowering, including aggregate classification and argument/result passing. A profile is selected using the compilation target and relevant toolchain configuration.

### Function ABI Contract

The resolved call-boundary contract for a function: calling convention, target ABI profile, parameter/result classification, register/stack/indirect passing, hidden parameters, and other applicable ABI rules. The source function declaration supplies the calling-convention requirement; the compiler derives the target-specific contract.

### Function ABI Hash

The domain-separated hash of the canonical function signature, calling convention, target ABI profile, and resolved parameter/result ABI description. Equal type layouts alone do not establish equal Function ABI contracts.

### Foreign Declaration Identity

The identity and provenance of a declaration in an imported foreign language, including C tags, typedef relationships, source names, qualifiers, attributes, and applicable foreign compatibility rules. It is preserved separately from LLMLang Structural Identity; equal LLMLang structural hashes do not automatically make two C declarations compatible.

### Consumer Semantic Contract

The consumer-specific interpretation and behavioral expectations applied to values of a Type, such as units, coordinate meaning, protocol role, preconditions, postconditions, effects, or ownership obligations. It is not part of Structural Identity or Type Hash unless an explicit type-system rule makes a particular constraint part of Type.

## Core terms

### Contract

An immutable semantic value that specifies caller-observable behavior promised at a boundary. Depending on the semantic profile, it may constrain admissible inputs and initial states, outcomes, state transitions, effects, failures, termination/liveness, resource bounds, and concurrency observations. A Contract is a semantic object; a declaration that an operation or callee provides it is a binding/claim, not proof of conformance.

### Contract Content Hash (generic `ContractHash`)

The content identity of one exact immutable Contract value. This generic descriptive term is used by the RT-20 prototype for caller-required and callee-provided Contract references. It is not an alias for `OpHash` or `CCHash`, and the canonical hash envelope and domain separation remain open.

### Operation

A semantically defined callable capability with an explicit interface and contract. An operation describes what a caller may rely on; it does not, by itself, identify the code that executes.

### Operation Hash (`OpHash`)

The content identity of one exact semantic version of an operation. It identifies the operation definition, including its externally relevant interface, contract, and any semantic context that changes the meaning of the call.

An `OpHash` is the semantic call target. It is not the identity of a particular implementation.

### Implementation

One concrete realization of an operation. An implementation has a specific immutable semantic body and explicit semantic dependencies. Different implementations may satisfy the same operation contract.

### Implementation Hash (`ImplHash`)

The content identity of one exact implementation artifact, including its canonical body and all hash-relevant semantic dependencies.

An `ImplHash` identifies one concrete implementation, not a family of interchangeable implementations. A change to the implementation or to a hash-relevant dependency produces a different `ImplHash`.

### Conformance Class

The semantic set of all implementations that satisfy a specified operation contract under specified compatibility constraints.

A conformance class is defined by:
- the exact `OpHash` whose contract must be satisfied;
- applicable target and environment constraints;
- any additional compatibility conditions that affect whether an implementation is admissible.

Conceptually:

`ConformanceClass(OpHash, Constraints) = { Impl | conforms(Impl, OpHash, Constraints) }`

A conformance class is not merely a list of implementations currently known to a registry. It denotes the complete set defined by its conformance predicate, including implementations that may be discovered or published later.

### Conformance Class Hash (`CCHash`)

The content identity of a conformance class definition. It is computed from the canonical, typed definition of the class: its `OpHash`, constraints, and conformance criteria.

A `CCHash` identifies the rule that determines membership in the class; it does not hash an enumeration of currently discovered implementations. It is not the hash of a Contract object alone: the class definition includes an exact `OpHash`, constraints, and conformance criteria. Therefore, discovering another conforming implementation does not change the `CCHash`.

Changing the required operation semantics, target constraints, or conformance criteria creates a different conformance class and therefore a different `CCHash`.

## Related terms

### Candidate Implementation

An implementation discovered as a possible member of a conformance class, but whose membership has not yet been established. Similar signatures, matching names, or partial contract overlap are sufficient only for candidate discovery, not for conformance.

### Conforming Implementation

An implementation whose membership in a particular conformance class has been established by the required evidence. Conformance is always relative to a specific `CCHash`; an implementation is not simply “conforming” in the abstract.

### Candidate Implementation Set

A finite result of a particular discovery operation: the implementations found by a search at a given time under a given search scope. It is an operational search result, not the conformance class itself.

If a reproducible identity for such a snapshot is needed, it may have a separate `CandidateSetHash` computed from the canonical sorted member `ImplHash` values and search-scope metadata. This hash must not be confused with `CCHash`: new discoveries can change a candidate-set snapshot without changing the conformance class.

### Conformance Evidence

Tests, proofs, refinement arguments, or other accepted evidence establishing that a particular `ImplHash` belongs to a particular `CCHash`. Evidence is bound to exact implementation, operation, constraints, assumptions, and relevant tool versions.

## Identity and substitution rules

1. `ContractHash`, `OpHash`, `ImplHash`, and `CCHash` identify different kinds of objects and must never be used interchangeably.
2. A direct implementation call or binding that pins a concrete implementation names its `ImplHash` explicitly.
3. A call that names an `OpHash` specifies the required operation semantics. An implementation may serve that call only if it is established as conforming to the corresponding conformance class and applicable constraints.
4. Contract-based search discovers candidates; it does not itself establish conformance and does not silently rewrite a pinned `ImplHash` or `OpHash`.
5. A runtime or optimizer may choose among conforming implementations only where the call/binding semantics permit such selection. The selection must preserve the exact operation semantics requested by the call.
6. A matching `ImplHash` proves content identity, not conformance. A matching `CCHash` proves identity of the membership definition, not that any particular implementation belongs to it.
7. Conformance evidence for one `CCHash` does not automatically apply to another class, even if their contracts appear similar.

## Naming summary

| Concept | Term | Hash / identity |
|---|---|---|
| One exact immutable Contract semantic value | Contract | Generic `ContractHash` |
| One exact semantic operation version | Operation | `OpHash` |
| One concrete implementation | Implementation | `ImplHash` |
| The complete set defined by conformance to an operation under constraints | Conformance Class | `CCHash` |
| A finite search result at a particular time | Candidate Implementation Set | Optional `CandidateSetHash` |
| Evidence that one implementation belongs to one class | Conformance Evidence | Evidence identity, bound to `ImplHash` and `CCHash` |

## RT-20 terminology boundary

RT-20 stores the caller-required Contract hash at each call site and resolves the callee-provided Contract through the exact callee declaration. Those are generic Contract-object identities, not `CCHash` values. Exact Contract identity does not establish behavioral compatibility between distinct Contract versions. The proposed compatibility direction and evidence requirements are documented in [RT-20 Contract Identity and Compatibility](../research/toolchain-and-collaboration/RT-20/RT-20-CONTRACT-IDENTITY-AND-COMPATIBILITY.md).

## Public interface terminology

**Public Interface:** governed, exported named semantic operation or group of operations with public contracts, independent of a concrete provider. A stable qualified name resolves in a pinned namespace/catalog to an immutable operation revision (candidate mapping to OpHash) or an explicit group revision. Stable name, logical lineage, ContractHash, OpHash, ImplHash, CCHash, provider binding revision and external ABI mapping have distinct roles. No new hash kind or mandatory nominal ID is selected.

**Provided Contract:** exact contract owned/referenced by an implementation. **Public Contract:** exact contract resolved through the public operation revision. **Contract refinement:** provided contract preserves every public guarantee for every admitted public input/state/environment, including promised progress and effects. Equality of hashes, signatures or declared links is not behavioral proof. **Public conformance evidence:** independent evidence of body correctness and refinement (or a separately scoped direct proof), plus applicable binding/profile obligations. Caller proof may remain conditional until its provider assumptions are discharged.

[ADR-020](adr/020-immutable-objects-and-implhash-calls.md) adopts named public interface binding, exact implementation pins, separate public and provided Contracts, and refinement checks at binding. The [candidate model](../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) explores further details, including the mapping to OpHash and interface groups.

## Unified SPG profile terminology

The [unified imports decision](adr/073-unified-imports-and-foreign-calling-conventions.md), the [body identity decision](adr/074-bodyhash-and-duplicate-discovery.md), and the [content-addressed version decision](adr/075-content-addressed-binding-versions.md) introduce the terms below. The [implementation design](adr/implementation-073-075-unified-profile.md) records the adopted rules and outstanding proposals.

**Unified profile.** The Protobuf manifest's `profile` equals its
`language_version`. A flat `IMPORTS` table replaces the manifest's
`dependencies` member. The historical V15, V16 and V17 formats retain
their own read rules. The [adoption gates](ARCHITECTURE-DECISIONS.md#adoption-of-the-unified-spg-profile)
remain open. Only the conformance build exercises unified authoring for
edition `2.5.8.1.1`.

**IMPORTS slot.** One row keyed by `(library, type)`. For `native_package`,
`library` names the exact provider package. A draft can omit `version`.
Publication requires the provider's exact `VersionHash`. For native
libraries the type specifies the linkage policy and `version` is an
optional constraint. A foreign declaration supplies the symbol and
calling convention. Resolution selects the artifact and actual linkage.

**Exact pin.** A direct call selects a callee by `ImplHash`. A package
call retains the slot, qualified interface, prototype and caller-required
contract. The owner selects the provider version through its own import
row. The server checks the selected target binding and contract
compatibility on verification and again on commit. Labels and aliases
cannot override a pin.

| Identity | What it covers in the unified profile |
| --- | --- |
| `BodyHash` | The canonical AST body. A match triggers advisory [duplicate discovery](docs/server.md#duplicate-function-proposals) without establishing that either implementation can replace the other. |
| `ImplHash` | The body hash, signature hash, provided contract hash and declared architecture and OS scope. |
| `VersionHash` | The canonical selected publication manifest, including import slot keys. Selected provider versions and verification history are excluded. |

Changing only a compatible package pin preserves the importer's
`BodyHash`, `ImplHash` and `VersionHash`. It changes the exact inputs
of builds reaching that import. A proof that relies only on an
unchanged contract remains applicable when all its other premises hold.
A package-local static name selects an immutable revision by [generic record ContentHash](adr/implementation-073-075-unified-profile.md#46-static_variables).

**Publication closure.** The package's own selected objects and all
required local references across supported targets. The roots include
bindings, exports, the entry point when present and declared static
variables. The server [reconstructs this selection](src/server/publication.rs)
on import. Provider implementations belong to their own publications.

**Build closure.** The implementations and dependencies reachable from
the selected roots for one build target. Each reached package resolves
calls through its own slots. A build may use only part of the publication.

**Content-addressed publication.** The catalog keeps one current unified
publication per package name. Reimporting identical contents is idempotent.
Different contents require atomic replacement even at the same
`VersionHash`. A human-readable label is optional.

**Build receipt.** The `build_inputs` object records the root, reached
dependencies, selected bindings, native providers, compiler and effective
options and the digest of generated native source. Pass it as
`expected_build_inputs` for replay. The `resolved_dependencies` rows
identify selected providers, versions and their import maps. For native libraries, `native_resolutions` records
the owners, foreign declarations, assumed contracts, artifact hashes
and ABI choices. The [replay checks](docs/server.md#author-a-unified-profile-package)
compare the actual inputs with fresh resolution. The verification context
marks foreign behavior `ASSUMED` even when the artifact matches.

**Package release.** A version the project explicitly designates as a
release. A publication, label or `VersionHash` alone does not confer
release status. Only a transition between two releases qualifies for
[supported package migration](adr/079-release-only-package-migration.md).

**Migration mapping.** The [offline converter's record](docs/server.md#the-identity-mapping)
of each source snapshot, converted identities, storage keys, new
`VersionHash` and exact dependency pins.
The historical source remains immutable.

## Open points

These questions remain open for the general operation and conformance-class model.

- How should `OpHash` and `CCHash` be encoded and separated by domain?
- What conformance relation and levels of evidence should apply?
- How should the model represent target constraints and environmental assumptions?
- Can scoped tests or refinement evidence establish class membership, or is a formal proof required?
- When may a tool select an implementation dynamically, and how should it record that choice for reproducibility?

## Assumption and conditional-proof terminology (proposed; not adopted)

**Assumption Claim:** immutable typed proposition with exact subject, context and scope. **Assumption Authorization:** separate versioned policy permission to rely on an unresolved claim. **Conditional Proof:** checked theorem under explicit open premises; not a closed executable guarantee. **Assumption Discharge:** checked evidence of the exact premise (or checked implication), retaining remaining premises. **Proof Closure:** transitive mandatory proof/correspondence dependencies relative to the declared TCB. See [RT-36](../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md).
