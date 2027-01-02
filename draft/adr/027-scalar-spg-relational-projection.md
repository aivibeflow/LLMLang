# ADR-027 — Relational SPG projection and canonical function signatures

- **Status** — Accepted design
- **Source decisions** — [ADR-027](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/027-scalar-spg-relational-projection.md) · [ADR-033](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/033-function-signature-storage.md)

## Decision

Use the nine tables described below as a relational projection. Build it from validated artifacts and use it for exact resolution, dependency navigation, and evidence lookup. Store individual call expressions and their arguments in the canonical body. Store one database edge for each distinct caller, callee, and required contract. Represent a scalar contract by its profile, signature, and set of normalized rules. Keep source texts and review records on the contract row.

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

| Field | Purpose |
|---|---|
| `contract_hash` | Part of PK and FK to `CONTRACTS`. Owns the rule. |
| `rule_hash` | Part of PK. Digest of the normalized kind, applicable error label, and typed predicate when present. |
| `kind` | `requires`, `ensures`, `error_declaration`, or `error_guard`. |
| `error_label` | Required for error declarations and guards. A guard must name a declaration in the same contract. Absent for other kinds. |
| `predicate` | Canonical typed Boolean expression for a precondition, postcondition, or error guard. Absent for an error declaration. |

Use `(contract_hash, rule_hash)` as the PK. A declared error with no guards still has a row, preserving the scalar IR's empty-conjunction behavior. Canonicalize rules independently, deduplicate identical normalized rules, and sort hash bytes before hashing the contract. The order of signature parameters and operators' operands follows the profile. Swapping top-level clauses preserves the proposed contract hash. Moving a predicate from a precondition to a postcondition changes its rule hash. Logical equivalence between different predicates would require a separate proof.

### BINDINGS

Use the primary key `(version_hash, interface_hash, arch, os)` and the exact selected `impl_hash`. Apply [ADR-035](035-platform-specific-bindings.md) for eligibility and precedence. Check callable signature, body conformance and refinement against the public contract before admitting a binding.



### CALL_SITES

| Field | Purpose |
|---|---|
| `caller_impl_hash` | Part of PK and FK to `FUNCTIONS`. Identifies the implementation whose canonical body owns the dependency. |
| `callee_impl_hash` | Part of PK and FK to `FUNCTIONS`. Identifies the pinned implementation that will be invoked. |
| `required_contract_hash` | Part of PK and FK to `CONTRACTS`. Identifies the behavioral requirement the caller relies on for this dependency. |

The three columns form the PK. Two calls from one implementation to the same callee with the same requirement give one row. A different requirement gives a distinct edge. Extract the complete edge set from the typed body and compare it with the stored projection. Runtime execution and argument-level proof obligations use the underlying call expressions.

### Verification obligations and runs

Use the obligation identities, run projection and evidence admission rules of [ADR-029](029-caller-scoped-verification-obligations.md).

## Data resolution and write sequences

### 1. Normalize, import, and publish a program version

1. Read the immutable SPG, Contract IR, and manifest. Check versions, exact digests, and the manifest's name selections. Keep original inputs for reproducibility.
2. Type-check each contract. Build rule values by kind, validate error declarations and guards, and deduplicate and sort rule hashes. Compare canonical content on hash reuse. Stage `CONTRACTS` and `CONTRACT_RULES` together and attach available original requests.
3. Stage `INTERFACES` from names and public contracts. Visit the acyclic call graph from leaves toward roots. For each function, read its provided contract and resolve the callee and required-contract pins before computing `impl_hash`. Stage the function with its canonical body.
4. Walk each canonical body and stage the unique `CALL_SITES` triples. Verify the complete outgoing edge set and reject missing targets or requirements. Check that public resolutions agree with the candidate manifest.
5. Stage `VERSIONS` and `BINDINGS` using the verified manifest digest. Check name uniqueness and run the body, binding, and dependency checks described below. Publish the version and its bindings in one transaction after applicable verification and review gates pass. On failure, the candidate version stays unpublished. Other admitted versions retain their exact selections.

The diagram shows the write order as logical stages. An implementation can share immutable rows between versions while publishing the new selection atomically.

```mermaid
flowchart LR
    A["Validate SPG, Contract IR, and manifest"] --> C["Stage contracts, rules, and interfaces"]
    C --> F["Hash functions from callees to callers"]
    F --> D["Project exact call dependencies"]
    D --> B["Stage version and bindings"]
    B --> E{"Applicable evidence and review pass?"}
    E -->|Yes| P["Publish version and bindings atomically"]
    E -->|No| R["Keep candidate unpublished"]
```

### 2. Resolve a public name

1. Look up `VERSIONS` by the selected version's hash and verify the exact version hash and resolved publication inputs. Use its manifest to establish the catalog scope.
2. Resolve the unique interface revision by qualified name and select an eligible implementation by the target binding rules. Keep both exact hashes.
3. Read the public contract from `INTERFACES` and the provided contract from the bound `FUNCTIONS` row. Load their rules from `CONTRACT_RULES` and verify their identities. Check the callable signature.
4. Resolve applicable body and public refinement evidence in `VERIFICATION_OBLIGATIONS` and `VERIFICATION_RUNS`. Return the exact interface, contracts, and implementation. A call lowered through this interface must agree with that implementation pin.

### 3. Resolve a pinned call and verify compatibility

1. Read the caller in `FUNCTIONS` by `caller_impl_hash`, examine the call expression, and read both explicit pins from the canonical body. Match its triple in `CALL_SITES`. A private direct call resolves from these pins and can use the callee's provided contract as its explicit requirement. A public call also validates the selected binding through the preceding sequence.
2. Read `FUNCTIONS[callee_impl_hash]` for the callee signature and `provided_contract_hash`. Get the required hash from the dependency edge. Load both `CONTRACTS` rows and their `CONTRACT_RULES`.
3. Check the callable signature. Then check that the provided contract accepts every input admitted by the required contract and that its admitted outcomes meet the required guarantees on those inputs, within the declared scalar profile and assumptions. Look up the exact `call_compatibility` obligation and an applicable run or obtain fresh evidence.
4. Verify the caller body using the required contract as the call assumption. Check each call expression's arguments against its precondition even when several expressions share one dependency edge. Track the callee body evidence separately. Reuse public refinement evidence for the comparison when both contract roles identify the same value and the proof covers the same subject, profile, and assumptions.

The sequence illustrates the database reads for a compatibility check. Successful public binding admission and caller compatibility can share evidence under matching inputs.

```mermaid
sequenceDiagram
    participant T as Toolchain
    participant F as FUNCTIONS
    participant D as CALL_SITES
    participant C as CONTRACTS and CONTRACT_RULES
    participant V as VERIFICATION_OBLIGATIONS and RUNS
    T->>F: Read exact caller and call pins
    T->>D: Match caller, callee, and required contract
    T->>F: Read exact callee and provided contract
    T->>C: Load and validate provided and required rules
    T->>V: Find applicable compatibility and body evidence
    V-->>T: Return evidence for exact inputs
    T->>T: Check arguments for each call expression
```

### 4. Record a verification run

1. Read the subject function and its provided contract. For public refinement, read the public contract through the exact interface and binding. For call compatibility, use the required contract from the exact dependency edge.
2. Read any dependency premises needed for the body check. Canonicalize the obligation context and find or insert its exact `VERIFICATION_OBLIGATIONS` row.
3. Run the eligible verifier and preserve the input and evidence artifacts, then append a `VERIFICATION_RUNS` row with the actual toolchain digest and status. When reading later, verify the artifact and recheck that the obligation and policy still apply. Changed inputs resolve to a different obligation or require new evidence under the applicable policy.

### 5. Record and validate a signed review

1. Resolve the version and applicable bindings, read all reviewed contracts and rules, and collect source-input digests and scenario results. Preserve the exact bytes presented to the reviewer. Include verbatim request text in those bytes when it is part of the material being approved.
2. After signing, recompute the packet digest and verify the decision against the configured reviewer and public key. Store the packet and signed decision in each applicable contract's `review_records`, with the version hash and scope retained in the packet. Preserve the same packet bytes when a packet covers multiple contracts.
3. On build admission, read the contract's records and find the applicable approval by exact packet digest, trusted identity, and context. A different request, scenario set, or binding can require a fresh packet. Check verifier evidence through the obligation and run tables.

### 6. Publish a replacement or inspect its impact

1. From a changed callee, read incoming `CALL_SITES` rows by `callee_impl_hash` and public selections from `BINDINGS` by `impl_hash`. For a particular version, start with that version's bound roots and traverse exact outgoing edges to filter reachable callers.
2. To migrate a caller, load its required contracts, check each replacement against those exact requirements, and update the intended canonical call pins. Compute new caller hashes and propagate changed callee references toward roots. Old callers and their proofs continue to address their original pins.
3. Publish revised bindings under the recomputed VersionHash. A public-contract-only change yields a new interface identity and may retain the provider hash. A caller keeps its old required contract until it explicitly adopts the new requirement. Evidence is assessed against the resulting exact subjects and contexts.

For example, if `calculate` calls the same `add` implementation twice under contract `C1`, there is one triple `(calculate_hash, add_hash, C1)`. Both argument lists remain in the body. A third call with requirement `C2` adds a second triple and a distinct compatibility obligation when applicable.

## Migration, alternatives, and validation

Storing every call occurrence would support finer database-only navigation at the cost of duplicate compatibility edges. Storing only caller and callee would lose the requirement needed for compatibility. The selected triple preserves the proof-relevant dependency and reads occurrence details from the body. Keeping exact review packets on contract rows can duplicate bytes for a multi-contract review. A physical implementation can evaluate deduplication while preserving retrieval by exact packet digest. The SQL engine, canonical byte encodings, collision handling, retention policy, and generalization beyond this scalar profile remain open.

Before claiming support, test an import and reconstruction from Calculator, rule permutation and deduplication, exact error declaration recovery, repeated calls and distinct requirements, public name ambiguity, direct internal resolution, stale evidence, and rollback on failed import. Exercise proof reuse on matching inputs and refusal after a changed premise. Check that distinct request texts survive contract deduplication and that mismatched or stale signatures fail admission.



## Function signature records

### Decision

Replace `FUNCTIONS.typed_signature` with a required `function_signature_hash` reference to `FUNCTION_SIGNATURES`. Store the canonical textual representation of the complete signature as a string in `FUNCTION_SIGNATURES.function_signature_content`. The function row obtains its signature exclusively through this reference.

#### FUNCTION_SIGNATURES

| Column | Logical type | Constraint and meaning |
| --- | --- | --- |
| `function_signature_hash` | Digest | Primary key. Hash the UTF-8 bytes of `function_signature_content` in a signature-specific domain that identifies the semantic profile and the canonical signature encoding version. |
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
