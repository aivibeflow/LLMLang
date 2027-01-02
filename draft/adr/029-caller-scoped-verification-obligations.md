# ADR-029 — Caller-scoped verification obligations

- **Status** — Accepted
- **Accepted** — 2026-11-26
- **Date** — 2026-11-26
- **Scope** — Stage 2 of the logical SPG database design
- **Related decisions** — [ADR-026](026-structure-contracts-and-invariant-verification.md) · [ADR-027](027-scalar-spg-relational-projection.md) · [ADR-028](028-structure-relational-projection.md)

## Context

The Toolchain needs to report verification status for an exact function revision and resolve dependencies even when no verification attempt exists. The canonical typed function already carries the call expressions, their callee and required contract pins, and structure references. ADR-026 also requires an obligation for a function that directly updates managed state, including a function with no outgoing calls.

## Decision

Remove the `CALL_SITES` projection. Resolve forward dependencies, version reachability, and reverse dependency queries from canonical signatures and bodies. Any reverse index can be rebuilt from those inputs. Verification coverage may be incomplete while the dependency graph is already complete.

Store verification obligations in `VERIFICATION_OBLIGATIONS` and retain attempt history in `VERIFICATION_RUNS`. This changes the call projection and obligation shape from ADR-027 and uses the structure storage defined in ADR-028.

| Field | Meaning |
|---|---|
| `obligation_hash` | Primary key. Digest of the versioned canonical obligation inputs. |
| `kind` | Required obligation kind. |
| `caller_impl_hash` | Required FK to `FUNCTIONS.impl_hash`. Identifies the function whose use or behavior is checked. For call compatibility it is the caller. For public refinement it is the selected provider. |
| `callee_impl_hash` | FK to `FUNCTIONS.impl_hash`. Exact callee pinned by the caller. |
| `struct_impl_hash` | FK to `STRUCTURES.struct_impl_hash`. Exact structure revision involved in the state check. |
| `public_contract_hash` | FK to `CONTRACTS.contract_hash`. Public contract of the selected interface. |
| `caller_required_contract_hash` | FK to `CONTRACTS.contract_hash`. Exact contract pinned by the caller for this dependency. |
| `verification_context_hash` | Required digest of the canonical verification context. Retain the context with the verification input or evidence artifact. |

| Kind | Required references in addition to `caller_impl_hash` |
|---|---|
| `body_conformance` | None |
| `public_refinement` | `public_contract_hash` |
| `call_compatibility` | `callee_impl_hash` and `caller_required_contract_hash` |
| `structure_contract_check` | `struct_impl_hash` |
| `internal_lemma` | None |

Other kind-specific references are absent. Read the provided function contract from `FUNCTIONS.provided_contract_hash` using the callee for call compatibility and the caller for the other kinds. Read a structure's directly attached contract from `STRUCTURES.contract_hash`. Include exact applicable state contract hashes, rule identities, structure bindings, and check boundaries in the verification context, including inherited and domain obligations. Derive due obligations from uses and effects as defined in ADR-026. A check deferred to an enclosing boundary must be discharged there before publication.

For a direct call, validate that the pinned callee and requirement occur together in the canonical body. For an interface call, validate that the binding selects the recorded callee and supplies the pinned public interface contract. The exact callee in a call-compatibility record identifies the checked dependency; it is not an extra premise of the caller's body proof. Individual argument checks remain part of that proof. For public refinement, validate the exact interface and binding in context. A replacement provider needs applicable compatibility and refinement evidence, not a new caller-body proof if its public contract and all consumed caller premises still match. Compute the obligation hash from its kind, applicable references, resolved contracts used in the check, and context hash. Context includes the applicable profile and assumptions. A body or
call-site obligation may use a platform assumption only when the
caller implementation's declared scope guarantees it on every permitted
target. Use concrete target facts in binding compatibility and provider
checks when applicable. Those facts do not become caller assumptions
through the binding. Read attempt outcomes by obligation hash. An obligation with no applicable result is unchecked for admission. A change to a consumed premise requires evidence applicable to the new obligation.

[ADR-076](076-target-profile-capability-bitset.md) adds contextual compile-time feature admission for every applicable `only_features` rule. Bind this check to the exact governing contract/rule, executable subject, dependency/initialization/cleanup closure, target profile, Toolchain and feature registry. The check is separate from behavioral conformance and cannot be discharged by a solver outcome from another context or a trust-only summary. A strict build or publication must reject incomplete or incompatible feature evidence. The logical `FUNCTION_FEATURES` projection is derived metadata, not a new verification outcome or a change to the historical obligation rows below; physical storage and receipt registration remain implementation work.

A checked callable supplies its required contract from the value type at each indirect call. Check provider refinement at binding and derive separate evidence for the actual invocation; sharing a type does not make different call sites interchangeable. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Supplemental internal lemmas

The current unified callable-effects repository profile MAY retain one independently checkable implication generated for a specific caller as an `internal_lemma`. All four kind-specific optional references MUST be absent. The caller MUST resolve to the exact implementation. The applicable provided contract comes from that implementation. Consumed provider, state and call assumptions MUST remain identifiable through the context. This kind creates no user-authored rule, call edge or contract syntax.

Historical profiles and closed framing grammars retain their existing kind sets. This semantic revision changes no physical field or status. Readers without support must refuse the new kind. Preserve existing rows without relabeling or inferring supplemental roles.

Only an admitted versioned typed generator may derive the complete expected set, using the current resolved candidate before examining retained evidence. The generator MUST identify the rule and revision, typed source origin, semantic role, deterministic occurrence and parent inference. Repeated formulas at distinct occurrences remain distinct obligations. Neither an arbitrary formula nor a stored identifier, supplied role, report, proof or result may register a generator or define its scope.

Retain the canonical context with the verification input or evidence artifact. Bind its hash to the generation identity, caller and exact source body, signature and applicable contracts, rule, occurrence, exact typed query including polarity and assumptions, edition and registry, declared scope and applicable profile, resolved selection, versions and imports, relevant providers and instances, derived feature closure, premise evidence, semantics, checker route and evidence policy. Include each applicable state boundary, effect, resource and termination assumption. Invalidate on a change to any consumed input. A generator unable to enumerate required inputs or obligations MUST refuse that scope.

A successful attempt discharges only the generated implication under its checked premises. It MUST NOT contribute directly to body, public refinement, call compatibility, structure or other coverage, dependency selection, issuer approval, publication, build, native eligibility or execution. Only an independently checked parent inference may consume it. That inference MUST establish all current premises, every required occurrence and all applicable continuations, including ordinary errors and terminal paths. No assumption of successful allocation or unwind follows from a terminal event.

Apply ADR-069 to retention, ordinary reuse and mandatory fresh verification. For certificate-based reuse, rederive the complete applicable set, validate the exact cited obligation and run rows including the whole certificate, and independently replay the proof for the current typed query and premises. Missing, duplicated or mismatched required citations, unsupported rules, failed replay or incomplete derivations cannot discharge an obligation. Historical attempts may coexist. An inapplicable citation may trigger fresh checking under existing policy. A mandatory fresh request always requires a new applicable check. No new success status is introduced.

## Complete logical schema

The logical schema below covers all twelve tables. PK and FK denote primary and foreign keys. Multiple PK labels form a composite key. `hash` identifies a digest, `ir` a typed intermediate representation, and collection fields hold the listed values. Fields are required unless marked optional or restricted to an obligation or rule kind.

```mermaid
erDiagram
    direction LR
    VERSIONS {
        hash version_hash PK
        string version
        hash binding_hash
    }
    INTERFACES {
        hash interface_hash PK
        text name
        hash public_contract_hash FK
    }
    FUNCTIONS {
        hash impl_hash PK
        ir typed_signature "may contain StructImplHash"
        ir canonical_body "holds exact call and structure references"
        hash provided_contract_hash FK
    }
    CONTRACTS {
        hash contract_hash PK
        text contract_kind "function, structure, or domain"
        text profile
        ir typed_signature "function contract"
        ir state_signature "structure or domain contract"
        texts user_request_texts
        records review_records
    }
    CONTRACT_RULES {
        hash contract_hash PK,FK
        hash rule_hash PK
        text kind
        text error_label "for error rules"
        ir predicate "for predicate rules"
        ir check_boundary "for state rules where applicable"
    }
    BINDINGS {
        hash version_hash PK,FK
        hash interface_hash PK,FK
        hash impl_hash FK
    }
    VERIFICATION_OBLIGATIONS {
        hash obligation_hash PK
        text kind "obligation kind"
        hash caller_impl_hash FK "required function revision"
        hash callee_impl_hash FK "call compatibility only"
        hash struct_impl_hash FK "structure contract check only"
        hash public_contract_hash FK "public refinement only"
        hash caller_required_contract_hash FK "call compatibility only"
        hash verification_context_hash "digest of exact verification context"
    }
    VERIFICATION_RUNS {
        id run_id PK
        hash obligation_hash FK
        text status
        hash toolchain_digest
        timestamp checked_at
    }
    VERSIONS ||--o{ BINDINGS : selects
    INTERFACES ||..o{ BINDINGS : "interface hash"
    FUNCTIONS ||..o{ BINDINGS : "selected implementation"
    CONTRACTS ||--o{ CONTRACT_RULES : contains
    CONTRACTS ||..o{ INTERFACES : public
    CONTRACTS ||..o{ FUNCTIONS : provided
    FUNCTIONS ||..o{ VERIFICATION_OBLIGATIONS : "caller_impl_hash"
    FUNCTIONS |o..o{ VERIFICATION_OBLIGATIONS : "callee_impl_hash"
    STRUCTURES |o..o{ VERIFICATION_OBLIGATIONS : "struct_impl_hash"
    CONTRACTS |o..o{ VERIFICATION_OBLIGATIONS : public
    CONTRACTS |o..o{ VERIFICATION_OBLIGATIONS : "caller_required_contract_hash"
    VERIFICATION_OBLIGATIONS ||..o{ VERIFICATION_RUNS : "checked by"
    STRUCTURES {
        hash struct_impl_hash PK
        hash type_hash FK
        hash contract_hash FK "optional own contract"
        ir canonical_declaration "includes ordered named fields"
    }
    STRUCTURE_TYPES {
        hash type_hash PK
        hash identity_hash
        text aggregate_kind
        list ordered_member_types
    }
    STRUCTURE_LAYOUTS {
        hash layout_hash PK
        hash type_hash FK
        ir target_abi_profile "includes profile version"
        ir layout_descriptor
    }
    STRUCTURE_BINDINGS {
        hash version_hash PK,FK
        text name PK
        hash struct_impl_hash FK
    }
    VERSIONS ||--o{ STRUCTURE_BINDINGS : selects
    STRUCTURES ||..o{ STRUCTURE_BINDINGS : resolves
    STRUCTURE_TYPES ||..o{ STRUCTURES : describes
    STRUCTURE_TYPES ||..o{ STRUCTURE_LAYOUTS : resolves
    CONTRACTS |o..o{ STRUCTURES : "own contract"
```

## Alternatives and consequences

ADR-027's call projection supports direct reverse lookups and a caller-independent compatibility obligation supports sharing one row across callers. With this design callers have distinct obligations and their statuses can be queried directly. Proof artifacts may be reused only after checking that all premises required for the new obligation match. Traversal can reconstruct dependencies from canonical bodies without waiting for verification. The cost of that traversal and any derived index remains to be measured.

## Migration and validation

Preserve original evidence and its input identities. Recompute caller-scoped obligations from canonical bodies, applicable contracts, and the exact verification context. An earlier callee-scoped result can support a new obligation only after verifying its correspondence. Keep old results traceable under their original identities.

- Reconstruct dependencies before any verification runs exist. Cover repeated calls, distinct requirements for one callee, and two callers with identical or different premises.
- Check a function that updates a structure without calling another function. Cover multiple contracted structures, domain contracts, and deferred check boundaries.
- Reject invalid field combinations and mismatched pins. Check unchecked status, multiple attempts, and stale evidence after a changed premise.

Physical SQL and implementation validation are pending.

## Static initialization under ADR-062

Use the exact initializer ImplHash as caller of its structure construction checks. No static subject or surrogate caller is admitted.
