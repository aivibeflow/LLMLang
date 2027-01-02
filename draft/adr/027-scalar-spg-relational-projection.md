# ADR-027 — Relational SPG projection and canonical function signatures

- **Status** — Accepted design
- **Source decisions** — [ADR-027](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/027-scalar-spg-relational-projection.md) · [ADR-033](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/033-function-signature-storage.md)
- **Scope** — Logical SPG relations, signature interning, and derivation of dependency queries.

## Decision

Project immutable SPG objects into relations that resolve exact references and support dependency traversal. Canonical bodies and signatures carry call dependencies. Build indexes from those inputs so graph queries work independently of verification coverage.

## Tables and fields

PK means primary key and FK means foreign key. All fields are required unless marked optional. Collection fields can be empty. Types describe logical values. Physical SQL types and indexes are open. [Entity–relationship diagram](../../research/semantic-representation/RT-35/MVP-RELATIONAL-SCHEMA-DIAGRAM.md#entityrelationship-diagram)

### VERSIONS

Use `version_hash` as the primary key. Its canonical selection and published dependency inputs follow [ADR-061](061-exact-package-dependency-versions.md). Stage and validate the whole selection before switching the publication atomically.

### INTERFACES

| Field | Purpose |
|---|---|
| `interface_hash` | PK. Identifies the exact interface declaration, including its name and public contract under the applicable identity encoding. |
| `name` | Catalog lookup name. Use the qualified name where the profile supports one. The same name can occur on multiple historical interface rows. |
| `public_contract_hash` | FK to `CONTRACTS.contract_hash`. Identifies the behavioral guarantees published with this interface. |

At most one interface with a given name can be selected in a single version. Check this across the join with `BINDINGS` at import. Changing the public contract creates a new interface hash.

### FUNCTIONS and FUNCTION_SIGNATURES

The canonical implementation row and its exact signature, body, provided contract and target fields follow [ADR-020](020-immutable-objects-and-implhash-calls.md). Store the canonical signature once in `FUNCTION_SIGNATURES`, with the definition and exact foreign-key semantics below. Derive the typed body by validating the canonical text and its exact references.

### CONTRACTS

Use the contract kind, exact signature and normalized rules from [ADR-037](037-scalar-contract-language.md). Keep originating requests and review records independently of semantic proof validity. Verify exact review packets, signed decisions, subject identities and assumptions. Apply the separate publication projection when selecting metadata covered by VersionHash.

### CONTRACT_RULES

Use `(contract_hash, rule_hash)` as the primary key. The first component references the owning contract. Store each normalized rule including the payload that its kind allows. The contract authoring and identity rules are defined in [ADR-037](037-scalar-contract-language.md).

### BINDINGS

Use the primary key `(version_hash, interface_hash, arch, os)` and the exact selected `impl_hash`. Apply [ADR-035](035-platform-specific-bindings.md) for eligibility and precedence. Check callable signature, body conformance and refinement against the public contract before admitting a binding.

### Derived call dependencies

Read each direct callee and required-contract pin from the exact canonical caller body. For a bound interface call retain the interface and requirement from that body and read the concrete provider from the selected binding. Preserve individual occurrences and ordered arguments when returning call sites. Build a disposable reverse index keyed by the referenced identities when needed. The unified projection has no persisted `CALL_SITES` relation.

### Verification obligations and runs

Use the obligation identities, run projection and evidence admission rules of [ADR-029](029-caller-scoped-verification-obligations.md).

## Graph queries and admission

Stage exact objects by identity before publishing references to them. Resolve signatures, contracts and canonical body references against the candidate package and its pinned dependencies. Reject missing references, ambiguous public names and conflicting canonical content under one identity. Publish the validated graph as a unit.

A public-name query returns the exact interface and provider selected by [target binding resolution](035-platform-specific-bindings.md#binding-selection). Join the public and provided contracts through their distinct hashes. A direct-call query reads the callee and requirement from the canonical occurrence and returns the exact signatures and contract roles. The [obligation layer](029-caller-scoped-verification-obligations.md) consumes those references.

For impact analysis, derive incoming references from signatures and canonical bodies, and include bindings that select the changed implementation. Filter reachable callers by walking from the selected roots. Repeated calls can share a dependency key and still return distinct occurrences.

### Signed review records

Preserve the exact review packet bytes and its digest with each applicable contract. The packet captures the reviewed selection, applicable contracts, source inputs, scenarios and verbatim requests that were presented for approval. Verify the decision and signature against the configured reviewer and public key. Admission reads the matching packet by digest, trusted identity and context. Preserve identical packet bytes when a review covers several contracts.

### Projection validation

Exercise rebuild from a clean package, forward and reverse call resolution, repeated occurrences with the same pins, distinct requirements for one callee, target-selected public queries, and rollback on failed admission. An index rebuild must preserve semantic identities and exact review packets.

## Function signature records

### Decision

Replace `FUNCTIONS.typed_signature` with a required `function_signature_hash` reference to `FUNCTION_SIGNATURES`. Store the canonical textual representation of the complete signature as a string in `FUNCTION_SIGNATURES.function_signature_content`. The function row obtains its signature exclusively through this reference.

#### FUNCTION_SIGNATURES

| Column | Logical type | Constraint and meaning |
| --- | --- | --- |
| `function_signature_hash` | Digest | Required digest and primary key. SHA-256 of `llmlang-function-signature/v2`, a zero byte, the owning language version, a zero byte, the owning component registry digest, a zero byte, and the full canonical signature text. Strings use UTF-8. For these hash input bytes only, encode the registry digest as the ASCII literal `sha256:` followed by its 64 lowercase hexadecimal digits to preserve the v2 calculation. Store the resulting signature digest as 64 lowercase hexadecimal digits without a prefix. |
| `function_signature_content` | String | Canonical signature text. It encodes the ordered parameter declarations with names and types, the result type, and any exact type references, including `StructImplHash` pins. |

One signature row can serve multiple implementation rows. The provided contract is referenced independently by each implementation. The diagram shows both required references.

```mermaid
erDiagram
    FUNCTION_SIGNATURES {
        hash function_signature_hash PK
        string function_signature_content
    }
    FUNCTIONS {
        hash impl_hash PK
        hash function_signature_hash FK
        string canonical_body "source block only"
        hash provided_contract_hash FK
    }
    FUNCTION_SIGNATURES ||..o{ FUNCTIONS : "signature of"
    CONTRACTS ||..o{ FUNCTIONS : "provided by"
```

#### Write and resolve signatures

1. Render the resolved typed signature in the canonical notation for the selected profile and compute its hash. Stage the signature row before the implementation row and publish them atomically. Reuse an existing row only after its canonical text matches byte for byte. Reject conflicting content for an existing hash.
2. Resolve the hash from the selected package and its pinned dependencies. Verify the hash against the stored string, parse the text into the typed signature, and validate its exact references. Reject missing rows, invalid or noncanonical text, and unresolved pins. Validate that the stored `canonical_body` contains a source block without a function declaration. Use the recovered signature for body checking, contract attachment, and callable compatibility. For example, a scalar profile can render a one-parameter signature as `(value: I64) -> I64`. Two implementations of that signature can share one signature row and have distinct `impl_hash` values.
3. Compute `ImplHash` from the reconstructed canonical implementation using the existing semantic hash inputs. A changed semantic signature or type pin changes that identity. Type-check function rules in the exact signature of each subject or required call.

### Alternatives and consequences

Inline typed signatures give readers direct access to each signature and duplicate its representation across implementations. Shared signature rows deduplicate the text and add a lookup and parse step when loading a function. The repository profile must specify the exact text grammar, digest encoding, and physical record format before implementations can exchange these packages.

### Validation before claiming support

- Save and reload two distinct implementations with the same signature and verify that they resolve through one signature row.
- Verify deterministic text and hashes across repeated writes, and verify that a change in parameter order, a result type, or an exact structure pin yields a distinct signature hash.
- Reject missing signature rows, invalid or noncanonical signature text, hash mismatches, and conflicting content for the same hash.
- Reject a `canonical_body` payload that embeds the function signature. Accept a valid body that references parameters declared in the separately resolved signature.
- Convert a package with inline signatures and compare recovered typed signatures, implementation hashes, and bindings with the original.
