# Unified SPG profile

A package reader must reproduce the identities that the writer computed.
The [identity chain](#3-identity-chain) defines the inputs to those identities.
The [tables](#4-tables-of-the-profile) and [codec](#5-codec) define the
required records. Use the [publication](#6-publication-the-write-path) and
[admission](#7-admission-on-import-the-read-path) rules together.

This implementation specification supports ADR-073, ADR-074 and ADR-075.
The [open boundaries](#9-open-boundaries) and [acceptance gates](#10-acceptance-gates)
limit production use. Proposed rules require owner acceptance. The original
design baseline is `85fc2742`.

## 1. Scope

A foreign declaration names its import by `(library, type)`. The selected
manifest includes the import key and selected implementation hashes.
The exact provider version belongs to the build inputs and stays outside
`VersionHash`. Compute that hash before stamping the binding rows.
These dependencies require a single profile for imports, function bodies
and binding versions.

The manifest filename selects the reader. In `manifest.pb`,
`language_version` identifies the unified profile instance. Reject a
`dependencies` member even when empty. Unified records use Protobuf.
A named function stores versioned canonical LLMLang text. Reconstruct
the [semantic AST](canonical-semantic-ast.md) before validating its identity.
Use logical `struct_impl_hash` in concrete signatures and `type_hash` for
physical layout selection. A shared interface may defer a declaration to
the named structure binding. Check the Function ABI Contract independently.
For older package inputs, follow the [release migration rules](package-migration.md#14-assumptions).

Assumptions:

- [ADR-079](../adr/079-release-only-package-migration.md) limits supported package migration to released versions. Retained historical encodings describe how to interpret specific inputs. Earlier development revisions have no build or migration guarantee.
- The edition and the registry digest are the complete language-profile inputs; no third language input exists at the baseline.
- Canonical AST encoding version 1 remains the semantic encoding for BodyHash. Named text uses its own storage version.
- The per-record frame header and compression stay unchanged. Unified indexes and manifests use Protobuf.

| Source | Role in this document |
|---|---|
| ADR-073, ADR-074, ADR-075 | Normative. Nothing here contradicts or relaxes them. |
| ADR-062, ADR-061, ADR-050, ADR-020, ADR-036, ADR-076 | Normative for the tables and rules they govern. |
| ADR-034, ADR-040, ADR-059 | Normative for the primitive-call family of section 5.11: the operator-authorized provider rule, the primitive registration and its assumption identity, the system-call wrapper result domains. |
| Plan sections 019–022 | Publication inventory, SelectedManifest schema, identity dependencies and exact package resolution: the design inputs of the tables. |
| [Canonical semantic AST](canonical-semantic-ast.md), [sequences and loops](canonical-semantic-ast.md#sequences-loops-and-indexed-access) | Semantic rules for the body reconstructed from `FUNCTIONS`. |
| Code at the baseline | Existing behavior that the profile reuses unchanged. |

Every rule below carries its basis in brackets: `A073`–`A075` and `A0xx` for accepted decisions, `P019`–`P022` for plan sections, `baseline` for existing behavior reused unchanged, `proposed` for a rule that is new in this document and needs adoption, `Owner decision, 2026-12-12` and `Owner decision, 2026-12-15` for a rule adopted by the owner on that date.

Terminology:

- **Profile**: the registered set of tables, Protobuf messages, validators and identity framings used to store one package.
- **Edition**: the `language_version` string of a package, the composite language version of ADR-038.
- **Registry digest**: the `language_component_registry_digest` of a package.
- **Logical row**: one validated value per column. Its canonical projection enters the storage Content Hash.
- **Storage key**: the primary-key columns joined by `:`; it orders a table dump.
- **Hash**: 64 lowercase hexadecimal SHA-256 digits, the spelling accepted by `check_hash`.
- **Preimage**: the exact bytes that an identity hashes.

## 2. Profile identification

### 2.1 How a package is assigned a profile at the baseline

A historical package directory carries its profile in the `profile` member of `manifest.json`. The three registered names and their selection rules are unchanged by this document.

| Name | Selected when reading | Selected when writing |
|---|---|---|
| `llmlang.spg.tables.v15` | `profile` equals the edition-derived base name and the edition is not `2.5.9.1.1` | The package has no `imports` table and the edition is not `2.5.9.1.1` |
| `llmlang.spg.tables.v16` | `profile` equals the edition-derived base name and the edition is `2.5.9.1.1` | The package has no `imports` table and the edition is `2.5.9.1.1` |
| `llmlang.spg.tables.v17` | `profile` is exactly this name and the edition is `2.5.8.1.1` | The package contains an `imports` table and the edition is `2.5.8.1.1` |

At the baseline an in-memory package carried no profile. `Graph::from_package` derived it from the edition and included the `imports` table when one was present, and `record_proto_json` selected V17 for the `imports` table or for a row with a `foreign` body. These historical rules stay exactly as they are. Item 024 forbids reusing them for the new profile: the presence of a table or of a particular body shape is not an identity.

### 2.2 Profile identification

By owner decision of 2026-12-12 the profile is identified by the `language_version` of the manifest. No separate mark, digest or name string is introduced for it. The digest-form identifier proposed in the first revision of this document — a `llmlang.spg.tables.unified-v1:<hex64>` string derived from the edition and the registry digest — was superseded by this decision; section 2.6 keeps its assessment.

Require exactly one manifest. The filename selects the reader before
any table is opened. For `manifest.pb`, read the edition and registry
digest from the [two-field message](#52-container-and-metadata).
For `manifest.json`, apply the historical name and edition rules in
section 2.1. Recognition of an edition does not enable execution (AG-3).

The prior development encoding repeated the edition in field 1 of
`UnifiedPackageManifest`. Reject it as unsupported even when the two
values agreed. Historical V15–V17 packages retain their original codecs.
The stored selected manifest reserves field 1. Reconstruct the edition input for the canonical selection from `manifest.pb`.

| Rule | Statement | Basis |
|---|---|---|
| I-1 | The profile is identified by the manifest's `language_version`. Each supported language version corresponds to one unified profile instance. The historical profiles keep their registered names tied to their historical editions. | Owner decision, 2026-12-12 |
| I-2 | `UnifiedPackageManifest` has exactly the two fields of section 5.2. Field number 1 and the name `profile` are reserved. | ADR-030 |
| I-3 | Dispatch on the manifest filename. Validate its registered encoding before reading tables. Never infer the codec from the edition alone, table presence or record shape. | ADR-030, plan item 024 |
| I-4 | Derive the canonical version projection's `profile` member from `manifest.pb.language_version`. The Protobuf selected manifest does not store that member. Validate the registry at admission under I-5. | ADR-061 |
| I-5 | A manifest is admissible only when its `language_version` is in `SUPPORTED_LANGUAGE_VERSIONS` and its registry digest equals the reader's `language_component_registry_digest()`. Any other manifest is rejected before any table is read, so no profile instance exists for an unknown edition or registry. | Owner decision, 2026-12-12, reuses `check_manifest` |
| I-6 | A non-additive change to a released profile requires a new language-version binding and an owner decision. Keep the earlier release registered for reading. This guarantee excludes superseded development encodings. | Section 5.10, ADR-079 |

### 2.3 The registry digest and the superseded digest form

No separate profile identifier exists, so no identifier values are derived or registered. The superseded proposal derived a digest identifier from the edition and the registry digest and printed ten worked digest values for the supported editions; the owner decision of 2026-12-12 superseded that proposal, and the derived values were removed with it. They were derived values of a rejected proposal, never reference vectors; item 017 owns reference vectors.

The registry digest remains a manifest member and an admission input (I-5). The script below reproduces the helpers that the identity formulas of sections 3, 4.6 and 12 use and prints the registry digest under the current registry.

```python
import hashlib, json

def canonical(value):
    if isinstance(value, dict):
        return "{" + ",".join(json.dumps(k, ensure_ascii=False) + ":" + canonical(v)
                              for k, v in sorted(value.items())) + "}"
    if isinstance(value, list):
        return "[" + ",".join(canonical(v) for v in value) + "]"
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))

def identity(domain, value):
    return hashlib.sha256(domain.encode() + b"\0" + canonical(value).encode()).hexdigest()

registry = hashlib.sha256(b"LLMLANG\0language-component-registry\0")
for component in ["syntax", "core_semantics", "type_system", "effects_execution", "modules_packages"]:
    registry.update(len(component).to_bytes(4, "big") + component.encode())
digest = registry.hexdigest()
print(digest)
```

It prints `455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6`, the value in the ten shipped package manifests.

### 2.4 Where the profile is recorded

| Location | Role | Basis |
|---|---|---|
| `manifest.pb`, member `language_version` | The supported edition identifies the unified profile instance. | I-1, I-2 |
| The in-memory package | An explicit attribute of a unified-profile package, so that save, load and graph construction agree without inference. | Owner decision, 2026-12-12 |
| Record frames | Never. A frame is decoded by the schema that the manifest selected. | Owner decision, 2026-12-12 |

### 2.5 Admissible language-version combinations

The unified storage codec accepts every edition in `SUPPORTED_LANGUAGE_VERSIONS`. The edition determines the applicable language rules. Execution requires separate admission.

| Rule | Statement | Basis |
|---|---|---|
| C-1 | The edition governs which programs are legal; the profile governs how legal programs are stored and identified. Neither widens nor narrows the other. | proposed |
| C-2 | Every rule that is keyed on `language_version` at the baseline keeps applying with the same edition strings: signature resolution, `float_kind`, `supports_simd`, `constant::supports`, state-contract validation and structure resolution. | baseline |
| C-3 | A body, signature or declaration that its edition does not admit is rejected, whether or not the codec could represent it. Representability is not legality. | proposed |
| C-4 | Require equal registry digests and equal editions throughout the dependency graph, including system packages. | A061, A079 |
| C-5 | A provider selected through `IMPORTS.version` is selected by the `VersionHash` of a unified publication. Build active providers with the current toolchain. For a supported release transition, publish the provider through migration before converting its consumer (section 8.4). | A073, A075, A079 |
| C-6 | Enabling the profile for an edition requires that every construct the edition admits is representable and admitted (gate AG-3) and that the edition admission of AST families is written down (open boundary O-2). Until then the combination is defined but not enabled. By owner decision of 2026-12-12 the initially enabled edition is `2.5.8.1.1`; the edition-family admission matrix (O-2 to O-4) is deferred to a separate owner decision. | proposed; initial scope: Owner decision, 2026-12-12 |

**Adoption scope.** Recognition of a registered format permits inspection
and the offline-copy rehearsal. The dedicated conformance build exercises
`2.5.8.1.1` under C-6. Production adoption requires every gate in section 10, including
review of the approved static identity rule, full equivalence and
coverage, and the edition matrix. ADR-076 continues to govern
target capabilities where applicable. The expanded target capability bitset,
the callback contract pin of ADR-077 and the function descriptions and
caller derivations of ADR-078 require separate wire adoption work.

#### Edition checks for stored and executable inputs

The [registry](../src/library/language_version.rs) identifies ten editions.
Recheck the edition and registry at workspace registration, on graph
construction and before writing a publication. On read, also require
the caller's supported list to contain the edition. An empty package
exercises these checks even when there is no function signature to parse.
The following table describes the [signature reader](../src/library/signature.rs)
and [constant declarations](../src/library/constant.rs). Each row gives
the complete floating-point vocabulary for that reader. “Small” stands
for `F16`, `F8E4M3FN` and `F8E5M2`.

| Manifest edition | Floating-point names in signatures | SIMD types | Constants | Typed state declarations | Unified server |
|---|---|---|---|---|---|
| `0.1.0.0.0` | None | No | No | No | Closed |
| `0.2.1.0.0` | `F64` | No | No | No | Closed |
| `0.3.2.0.0` | `F64`, `F32` | No | No | No | Closed |
| `0.4.3.0.0` | `F64`, `F32`, `F16`, `E4M3FN`, `E5M2` | No | No | No | Closed |
| `0.4.4.0.0` | `F64`, `F32`, Small | No | No | No | Closed |
| `0.5.5.0.0` | `F80`, `F64`, `F32`, Small | No | No | No | Closed |
| `1.5.6.0.0` | `F80`, `F64`, `F32`, Small | No | No | No | Closed |
| `1.5.7.0.0` | `F80`, `F64`, `F32`, Small | Yes | Yes | No | Closed |
| `2.5.8.1.1` | `F80`, `F64`, `F32`, Small | Yes | Yes | Yes | Conformance only |
| `2.5.9.1.1` | `F80`, `F64`, `F32`, Small | Yes | No | Yes | Closed |

The exact-layout edition borrows the callable-effects **native signature**
vocabulary. Keep its own edition for type identities, [state declarations](../src/library/state_contract.rs),
constants and body checks. For example, [F16C](../src/library/named_function_text/floating.rs)
requires a feature query, the Linux x86-64 scope and `supports_simd` on
the actual edition, which excludes `2.5.9.1.1`. All unified graphs use
exact structure declarations and layouts. Only the owning signature
resolver determines whether a type occurrence may name a declaration
or requires a resolved type hash.

The [server gate](../src/server/lib.rs) applies to **every** body family.
All ten editions are closed in the production build. The conformance
build permits only `2.5.8.1.1`, subject to these additional checks for
the [AST coverage contract](canonical-semantic-ast.md#canonical-representation).

| Family | Required checks on the candidate path |
|---|---|
| Literals and constants | Resolve the declared scalar type and literal bits. Follow the exact constant and enum references in the graph. |
| Locals and parameters | Reconstruct lexical positions, scope and capture modes. Preserve the original names in the canonical text. |
| Arithmetic and conversion | Validate typed operations, widths and conversion modes. Require target features for SIMD instructions and register assembly. |
| Aggregate, field and index | Resolve the selected declaration, type and layout. Keep field order and validate initialization and bounds in the admitted projection. |
| Control | Preserve branch order, short circuiting, loop exits and match bindings. Check measures where the projection requires them. |
| Calls | Recheck the exact direct pin or package requirement. Resolve the latter against all native slots and retained spellings of the caller before linking. |
| Ownership | Check the move, borrow, partial construction and cleanup rules of the selected form. Preserve transfers across failure paths. |
| Effects | Resolve the signature, state, atomic order, suspension and callback requirements. Hosted execution also checks the selected driver and worker. |
| Foreign | Pair the exact library policy with the declaration. Select only an admitted convention and require target ABI evidence separately. |
| Proof and lifecycle | Traverse proof references and the selected initializers and cleanup edges. Bind verification history to its original subjects. |

The [record checker](../src/library/spg.rs), [semantic AST](../src/library/canonical_ast.rs),
[graph](../src/library/graph.rs) and [publication expansion](../src/server/publication/semantic.rs)
check different parts of this contract. Repeat slot resolution in the
owner's graph, including a storage restore. A linked view combines
already checked owners and cannot recover their individual namespaces.
Several revisions with one exact spelling retain their own prototype
hashes. Two slot prefixes or two distinct spellings of the same path
make a source call ambiguous. Direct implementation references do not
participate in that lookup.

These checks delimit the current admission paths. Additional constructs
still need the authoring, storage, lowering and equivalence evidence in
AG-2 and AG-3. Enabling a further edition requires the same evidence
under its own type and operation rules.

### 2.6 Alternatives considered

| Option | Description | Assessment |
|---|---|---|
| Former option A, superseded | Edition-bound digest identifier of the former section 2.2 | Was recommended in the proposal: one explicit value committed to family, revision, edition and registry, and `VersionHash` committed to the same through the existing `profile` member, without a schema change; a copied or edited identifier was detected by recomputation. Superseded by the owner decision of 2026-12-12: the value was opaque, one per edition, and required derived-and-recomputed machinery that the language-version identification removes. |
| Former option B, rejected | One static schema name, for example `llmlang.spg.tables.v18`, with the edition validated separately | Readable and stable across editions, but a newly invented string: `profile` would commit to neither the edition nor the registry, and the name continues the numbered sequence that invites the inference plan item 024 forbids. |
| Former option C, rejected | A structured string holding the edition and the registry digest in clear | Commits to the same inputs without a digest, but is about 130 characters long in every manifest and every `VersionHash` preimage, and has nothing to verify against a typo. |

The owner decision of 2026-12-12 selects identification by the manifest's `language_version`: it is explicit, readable, introduces no new string, and commits the edition to `VersionHash` through `SelectedManifest.profile` (I-4). Validate the registry digest on admission (I-5, A-2) and during the exact input checks of section 3.1.

## 3. Identity chain

The package manifest and the selected manifest serve different purposes.
The [package reader](../src/library/spg.rs) checks the edition and registry
digest before reading any table. A mismatched digest fails admission.
The [selected manifest](../src/library/selected_manifest.rs) commits to the
edition directly through `profile`. It has no separate registry digest field.

The [signature encoder](../src/library/signature.rs) includes both the edition
and the registry digest in `FunctionSignatureHash`. Each [implementation and
interface](../src/library/semantic_identity.rs) includes its signature hash.
Selecting either identity therefore binds those inputs indirectly in
`VersionHash`. For example, a leaf function can keep the same semantic
body when its signature is regenerated for another supported edition.
Its implementation key changes even if its `BodyHash` stays the same.

The diagram shows these dependencies for a selected named function.
The full selection also includes the other inputs in section 5.6.

```mermaid
flowchart TD
    subgraph obj["Object identities, ADR-074"]
        AST["Canonical semantic AST<br/>envelope v1 bytes"]
        BH["BodyHash<br/>llmlang-semantic-ast/v1"]
        LANG["Language version"]
        REG["Language component registry digest"]
        SIG["FunctionSignatureHash"]
        IFACE["InterfaceHash"]
        PC["ProvidedContractHash<br/>existing formula, unchanged"]
        IMPL["ImplHash<br/>llmlang-implementation/v3"]
    end
    subgraph pub["Publication identity, ADR-075"]
        PID["SelectedManifest.profile<br/>from the package language_version"]
        SEL["SelectedManifest v1<br/>unversioned tuples,<br/>imports as library and type only"]
        VH["VersionHash<br/>llmlang-selected-publication/v1"]
        STAMP["Stamp version_hash into BINDINGS,<br/>STRUCTURE_BINDINGS and EXPORTS,<br/>store the manifest in VERSIONS"]
    end
    subgraph build["Build and verification inputs"]
        PINS["IMPORTS rows<br/>with selected versions"]
        BIND["Target and selected bindings"]
        INPUTS["Resolved build inputs"]
        REQ["Caller requirements and proof premises"]
        EVID["Obligations and evidence"]
    end
    NAMED["Versioned canonical LLMLang text"] --> IMPL
    AST --> BH --> IMPL
    LANG --> SIG
    REG --> SIG
    LANG --> PID
    SIG --> IFACE --> SEL
    SIG --> IMPL
    PC --> IMPL
    IMPL --> SEL
    PID --> SEL
    SEL --> VH
    VH --> STAMP
    STAMP --> BIND
    PINS --> INPUTS
    BIND --> INPUTS
    REQ --> EVID
    BIND -->|provider checks| EVID
```

*Figure 1. Stamp the semantic selection before resolving a build. The version excludes selected provider versions and evidence. Provider checks can change independently of a caller proof under an unchanged contract.*

[ADR-074](../adr/074-bodyhash-and-duplicate-discovery.md) requires the exact
versioned named body in ImplHash. The [core encoder](../src/library/semantic_identity.rs)
uses `llmlang-implementation/v3` for named rows. In the canonical JSON
preimage, `canonical_body` is an object with exactly two members, `text`
(the canonical LLMLang string) and `version` (currently the integer `1`).
Apply section 5.1 to this object and the enclosing object. Preserve every
UTF-8 character in the string through JSON escaping. The semantic AST
already binds the exact references. The preimage excludes Protobuf
framing and adds no FUNCTIONS field.

Historical AST-only identities use `llmlang-implementation/v2` without
`canonical_body`. Never retry a named record under v2 or discard its
text on validation failure. Reject unsupported text versions. This
distinction does not enable a reader for superseded named packages.
Package regeneration and cross-tool validation remain open.

Every identity that the profile defines or adopts is `SHA-256(domain ‖ 0x00 ‖ preimage)`. Domains never share a tag, and no identity concatenates unframed strings. The verification identities keep their existing server framing.

| Identity | Domain tag | Preimage | Status |
|---|---|---|---|
| FunctionSignatureHash | `llmlang-function-signature/v2` | Language version, zero byte, ASCII `sha256:` followed by the manifest registry digest in lowercase hex, zero byte, canonical UTF-8 signature text | Existing signature encoding |
| BodyHash | `llmlang-semantic-ast/v1` | Canonical AST envelope v1 bytes (`encode_body`) | Existing primitive, adopted unchanged (A074) |
| ImplHash | `llmlang-implementation/v3` | Canonical JSON object with `function_signature_hash`, `body_hash`, versioned `canonical_body`, `provided_contract_hash`, plus `arch` and `os` when either is nonempty | Amended preimage (A074, A050) |
| Storage Content Hash | `llmlang-spg-content/v1` | Canonical JSON object with `key` and `content` (the logical row) | Existing, unchanged (P021) |
| VersionHash | `llmlang-selected-publication/v1` | Canonical SelectedManifest v1 projection | Existing primitive, adopted (A075, P020) |
| `SelectedManifest.profile` | No hash domain | Copy the package manifest’s `language_version` into the version projection | I-4 |
| PrimitiveContractHash | `llmlang-primitive-contract/v1` | Section 5.11: the registration schema, the primitive name and the registered entry | proposed; it enters `BodyHash` as the `reference` of a `primitive_call` |
| Verification context identity, obligation and run identities | `llmlang-verification-context/v2` and the existing obligation, input, toolchain and run tags | Versioned proof and verification inputs | See section 3.3 |

The historical identities (`llmlang-server-implementation-v1`, `llmlang-server-version-v1`, `llmlang-server-bindings-v*`, `llmlang-server-snapshot/v1` and the rest) stay in force for historical profiles and are not used by the unified profile.

### 3.1 Current publication and exact replay

Resolve the current publication by exact package name and check each
required `VersionHash`. A package has no additional whole-state identity.
Do not hash the catalog, history or full set of table entries to create
one. Compare actual content for idempotence and check the expected
current selection before atomic replacement. Keep the expected version
and the import map, with one `library:type` key per slot and a version
or null. A compatible pin change can preserve the importer's version.

Replay checks the inputs consumed by a build. Pin the root version and import map,
target and build options. Compare all reached package edges as
`(importer, library, version_hash, imports)` tuples with provider import
maps, including transitive edges. Compare native provider selections,
ABI, artifact digests and
assumptions. Resolve each binding under its owner's edition and registry
and its exact required prototype and contract. Fail on a missing, extra
or changed input. A different verification timestamp or an unrelated
catalog row alone cannot change a build selection.

The unified `build_package` response carries `build_inputs`. Supply that
object as `expected_build_inputs`. Check all resolved fields before
compilation. For hosted scalar executables, also require the recorded
`hosted_link_sha256` and check its value against the staged executable
after linking, before accepting the result.
Include the exact binding triples (`package_name`, `interface_hash`,
`impl_hash`), language version, registry digest, Rust compiler version,
artifact kind, runtime profile, optimization and effective pinned-loop
settings as well as the inputs above. `generated_source_sha256` is the
digest of generated native source only. The receipt has no catalog role.

### 3.2 Which edits move which identity

For changes to a selected function, follow the updated references through
its callers before recomputing the selection. An edit to the manifest alone
cannot substitute for regenerating the identities that depend on it.

| Edit | BodyHash | ImplHash | VersionHash | Effect on build or verification |
|---|---|---|---|---|
| Change trivia with identical canonical rendering | unchanged | unchanged | unchanged | Exact reuse requires an identical row |
| Rename a bound local or parameter without changing binding | unchanged | changes | changes if selected | Recheck applicability and any affected signature or interface |
| Add an unselected variant | unchanged for existing rows | unchanged for existing rows | unchanged | Index each distinct implementation |
| Change a statement, type or reference in a body | changes | changes | changes | Recheck affected uses |
| Change only the declared `arch` or `os` of a function | unchanged | changes | changes | Recheck scope and target bindings |
| Re-pin a direct call to another `ImplHash` | changes | changes | changes | Recheck the exact call |
| Change the registered entry referenced by a primitive | changes | changes | changes | Validate registration and provider |
| Re-verify with a different toolchain runtime, registration unchanged | unchanged | unchanged | unchanged | Recheck affected assumptions |
| Change `IMPORTS.version` to a compatible selection | unchanged | unchanged | unchanged | Recheck the selected provider. Reached pins change replay inputs |
| Add, remove or change an export | unchanged | unchanged | changes | Recompute the exported surface |
| Change selected contract request text | unchanged | unchanged | changes | Preserve the behavioral contract |
| Re-pin a static to a different existing initializer | unchanged | unchanged | changes | Recheck evidence consuming its initial value |
| Add a review record or verification run | unchanged | unchanged | unchanged | Preserve build input selection |
| Republish for another supported edition | unchanged only for identical AST bytes | changes through the signature | changes through `profile` and selected identities | Recompute signatures and dependent references. Check admission for the new edition |
| Substitute an unknown registry digest in the manifest | — | — | — | Reject before reading tables (I-5) |
| Regenerate a selected function under a different registry accepted by the new reader | unchanged only for identical AST bytes | changes through the signature | changes through the selected implementation or interface | Recompute dependent identities and recheck applicability |

### 3.3 Verification context identity

Record the exact subject, proof configuration and premises consumed by
each obligation. Preserve a caller proof relying only on an unchanged
contract when the caller, signature, target assumptions and other
premises still match. Validate the replacement's body and refinement of
that contract separately. An implementation-specific proof, direct pin
or closed execution claim requires the concrete inputs it used. A
successful preview applies to the verified candidate only. At commit
recheck all affected inputs, including selected transitive providers.
A change to those inputs can require a new preview even when a modular
caller proof remains applicable.

The conformance implementation computes a successful binding check's
`verification_context_hash` under `llmlang-dependency-verification/v3`.
It binds the edition, registry digest, selected providers and the
target-specific call check including its proof and assumptions. The
previous selection and verdict are added afterward for diagnostics.
Record and foreign-call proofs can use a nested
`llmlang-dependency-verification/v2` preimage.

Broader verification inputs use `llmlang-unified-verification-input/v1`
or, for source and mixed publications, `llmlang-scoped-verification-input/v1`.
The scalar caller's modular query uses `llmlang-boogie-query/v2`.
None of these hashes can identify a package or replace the actual replay
inputs.

## 4. Tables of the profile

### 4.1 Table set

The profile has a closed set of 17 tables: the 15 tables every profile has today, `imports` and `static_variables`. Each has a `<table>.dump` and a `<table>.index.dump`, even when empty.

| Table | Protobuf message | Status | Storage key |
|---|---|---|---|
| `bindings` | `BindingRecord` | Reused unchanged | `version_hash:interface_hash:arch:os` |
| `constants` | `ConstantRecord` | Reused unchanged | `constant_hash` |
| `contract_rules` | `ContractRuleRecord` | Reused unchanged | `contract_hash:rule_hash` |
| `contracts` | `ContractRecord` | Reused unchanged | `contract_hash` |
| `exports` | `ExportRecord` | Reused unchanged | `version_hash:interface_hash` |
| `function_signatures` | `FunctionSignatureRecord` | Reused unchanged | `function_signature_hash` |
| `functions` | `SemanticFunctionRecord` | New, proposed | `impl_hash` |
| `imports` | `UnifiedImportRecord` | Existing message, first profile use | `library:type` |
| `interfaces` | `UnifiedInterfaceRecord` | New | `interface_hash` |
| `static_variables` | `StaticVariableRecord` | New | canonical [package,name,ContentHash] |
| `structure_bindings` | `ExactStructureBindingRecord` | Reused unchanged (exact family) | `version_hash:structure_name:abi:version` |
| `structure_layouts` | `ExactStructureLayoutRecord` | Reused unchanged (exact family) | `layout_hash` |
| `structure_types` | `ExactStructureTypeRecord` | Reused unchanged (exact family) | `type_hash` |
| `structures` | `ExactStructureRecord` | Reused unchanged (exact family) | `struct_impl_hash` |
| `verification_obligations` | `VerificationObligationRecord` | Reused unchanged | `obligation_hash` |
| `verification_runs` | `VerificationRunRecord` | Reused unchanged | `run_id` |
| `versions` | `SelectedVersionRecord` | New, proposed | `version_hash` |

The unified `imports` table shares its dump filename with the V17 table. Dispatch on the validated manifest before decoding any dump.

Rules that apply to every table:

| Rule | Statement | Basis |
|---|---|---|
| T-1 | The table set is closed. A missing table, an extra table or a missing dump or index is rejected. | baseline, A062 |
| T-2 | The storage key equals the primary-key columns joined by `:`. Records are stored in strictly ascending storage-key order, one record per key. | baseline |
| T-3 | The logical row has exactly the columns of the table; an unknown column is rejected, and every column is present unless marked optional below. | baseline |
| T-4 | Every column whose name ends in `_hash` or `_digest` is a Hash. | baseline |
| T-5 | The storage Content Hash of a record is `SHA-256("llmlang-spg-content/v1" ‖ 0x00 ‖ CanonicalJSON({"key": logical storage key (section 4.6 for statics), "content": logical row}))`. It is stored in the frame header and in the index, and identifies the immutable revision in section 4.6. | baseline, P021 |
| T-6 | A record is the Protobuf encoding of the table's message. Decoding it and encoding the result again must reproduce the exact bytes, which rejects unknown fields, duplicated fields, noncanonical varints and unknown enum spellings. | baseline |
| T-7 | Repeated fields preserve sequence order or the canonical key order of their collection. A map field must be registered as a sorted map in the build configuration, as the existing map fields are, or the encoding is not canonical. | proposed, baseline build configuration |
| T-8 | A record with an embedded encoding version that the reader does not support is rejected. A reader never skips such a record or reads it partially. | A074 |

### 4.2 IMPORTS

| Column | Logical type | Protobuf field | Constraint |
|---|---|---|---|
| `library` | String | `optional string library = 1` | Nonempty logical library name or exact LLMLang package name |
| `type` | Enum | `optional string import_type = 2` (`json_name = "type"`) | One of `native_package`, `shared_library_only`, `shared_library_first`, `static_library_only`, `static_library_first` |
| `version` | Optional String | `optional string version = 3` | `native_package`: the selected provider `VersionHash`. Native-library types: an optional native-library version |

Primary key: `(library, type)`.

| Rule | Statement | Basis |
|---|---|---|
| U-IMP-1 | At most one row per `(library, type)`. For `native_package`, `library` is exactly the package name, without aliases. | A073 |
| U-IMP-2 | `type` is stored in its canonical spelling; any other value is rejected. | A073, baseline `ImportType::parse` |
| U-IMP-3 | For `native_package`, `version`, when present, is a Hash. A publication requires it. Only an unresolved workspace package may omit it, and only until selection. | A073, baseline `validate_imports` |
| U-IMP-4 | For the four native-library types, `version` is optional and, when present, a nonempty string that constrains provider resolution. The profile stores it and does not interpret it. | A073 |
| U-IMP-5 | The row stores no platform selector, ABI, calling convention, linkage, import hash or provider object. | A073 |
| U-IMP-6 | `version` is excluded from `VersionHash` and from every caller identity. Compare selected versions when replaying a reached import. | A073, A075 |
| U-IMP-7 | Resolve each reached package by exact name and require its selected version. Record the actual edge in the build receipt. | P022 |
| U-IMP-8 | The table is scoped to the publication. No row carries a version stamp. | A075 |

Relationships: a foreign declaration references a native-library row by `(library, type)` and never a `native_package` row (U-FN-10). A package call names the `library` of a `native_package` row as its package slot. The table has no outgoing reference inside the package.

Excluded: `importHash`, the historical `provider` object, and `manifest.dependencies`, which is prohibited in a unified-profile manifest (section 5.2). At the baseline the experimental projection in `selected_manifest.rs` already applies U-IMP-6: import keys are projected and versions are stripped.

### 4.3 FUNCTIONS

| Column | Logical type | Protobuf field | Constraint |
|---|---|---|---|
| `impl_hash` | Hash | `optional string impl_hash = 1` | Primary key. Equals the `ImplHash` of the other identity inputs of the row |
| `function_signature_hash` | Hash | `optional string function_signature_hash = 2` | Foreign key to `FUNCTION_SIGNATURES` |
| `canonical_text` | Canonical LLMLang text | `CanonicalFunctionText canonical_text = 8` (section 5.5) | Required, reversible representation of one local or foreign implementation |
| `body_hash` | Hash | `optional string body_hash = 4` | Equals the `BodyHash` of the validated AST reconstructed from `canonical_text` |
| `provided_contract_hash` | Hash | `optional string provided_contract_hash = 5` | Foreign key to `CONTRACTS` |
| `arch` | String | `optional string arch = 6` | Registered architecture, or the empty wildcard |
| `os` | String | `optional string os = 7` | Registered operating system, or the empty wildcard |

Primary key: `impl_hash`. Logical AST validation and both identity formulas remain the same. The reader first reconstructs the AST from the canonical text.

| Rule | Statement | Basis |
|---|---|---|
| U-FN-1 | Generate the versioned UTF-8 canonical LLMLang body from the AST retaining source parameter and variable names. Restore the same name-preserving AST semantics and canonical hash projection from the text and its exact references. Local bodies and foreign declarations use reversible canonical forms (section 5.5). | A074 |
| U-FN-2 | `body_hash` equals `SHA-256("llmlang-semantic-ast/v1" ‖ 0x00 ‖ encode_body(validated AST))`. A reader recomputes it. | A074, baseline `body_hash` |
| U-FN-3 | For a named record, `impl_hash` is computed under `llmlang-implementation/v3`. Both forms bind the signature hash, BodyHash, exact versioned named text and provided contract hash. The restricted form also binds `arch` and `os` together. Neither `arch` nor `os` enters `body_hash`. | A074, A050, baseline `implementation_hash` |
| U-FN-4 | `(arch, os)` matches at least one registered build target. Both columns are present even when empty. | A050, A036, baseline `target_scope` |
| U-FN-5 | Equal `impl_hash` requires identical complete canonical rows. Reject conflicts even if semantic projections match. Distinct named bodies coexist under one `body_hash`. Different declared scopes likewise yield distinct implementation keys. | A074 |
| U-FN-6 | The row carries generated canonical text. Authored formatting, a second serialized AST, legacy `c_import` or `import_hash`, and the selected provider version or artifact are excluded. Exact semantic references remain in canonical syntax or explicitly accompany the body. | A073, A074 |
| U-FN-7 | Duplicate bodies are permitted. `BodyHash → Set<ImplHash>` is a derived index, rebuilt from this table; it is not stored and is not part of any identity. | A074 |
| U-FN-8 | The signature hash and the provided contract hash must resolve to rows of the package or of an authorized merged dependency. | A020 |
| U-FN-9 | Parse, validate and regenerate the text before accepting it. Reject mismatched text, carried types, measures, references and identities. Restore from durable records without a stored AST cache. | A074, loop family design |
| U-FN-10 | A foreign declaration carries `library`, `type`, `symbol` and `callingConvention`. `library` is nonempty, `type` is one of the four native-library types, `symbol` is an identifier, and `callingConvention` is `C` or `Win64` subject to the restrictions below. Reject a missing, unknown or incompatible convention without fallback. | A073, `ForeignDeclaration::validate`, `function_abi_contract` |
| U-FN-11 | A `primitive_call` node is admitted only under the rules of section 5.11: its `reference` is the content hash of a registration the reader holds and re-derives at admission, it carries no verification-context input (no runtime digest, language version, registry digest or build target), its owning package is the operator-authorized primitive provider, and its result surface is one the family admits for the entry's outcome class. | Owner decision, 2026-12-15; A034, A040; details proposed |

`C` selects the target's default C convention. `CFunction` callbacks
retain `C`. Admit `Win64` only in edition `2.5.8.1.1` with explicit
`arch = "x86_64"` and `os = "linux"`. Require a synchronous, non-generic
signature of fixed arity for `Win64`. Parameters and results must be
`I32`, `U32`, `I64` or `U64`, with `Unit` also allowed as the result.
Reject `foreign_effect` and `foreign_abi` rules for `Win64`.
The [native calling rules](../RFC.md#native-interoperability) apply
per symbol. Changing the convention changes BodyHash and ImplHash
while preserving the import key and encoding version.

The Linux x86-64 ADR-032 startup dispatch uses a distinct `LaunchArgs`
body parameter and projects `ExitStatus` to I32. The reader reconstructs
one count evaluation, the ordered branches with shared argument byte
views guarded by the matched count, and the final exit status. The
named text preserves the parameter and byte literals. The canonical
body validator accepts this shape only. The native build emits it at
the selected ordinary `main` binding. This form has an empty provided
contract and no external call requirements.

A value-position startup match carries the U8 join and the named local
separately from the I32 return. An exiting fallback never binds the join.
A subsequent mode-gated argument check uses the minimum argument count
of all arms producing that mode. The selector and the ordered byte
comparisons are reconstructed from the named body and retain their
short-circuit evaluation order.

The mode-zero continuation can call a synchronous, zero-argument U8
provider under an exact unified Linux x86-64 binding and return its
result as I32. Authoring records the provider's implementation and
contract pins in the named text. Verification checks the local binding
separately, and the native build requires the same exact closure.
Other modes retain their original dispatch and guarded preflight.
A historical binding cannot supply this continuation.

A checked structural `Result` can return one of two owned plain records
in a named move body. Each payload names its exact declaration and the
body uses its verified Linux x86-64 SysV layout identity. The two locals
must move distinct parameters and the corresponding constructor must
consume the declared payload on each branch. This path requires an empty
provided contract. Resource-bearing records require verified cleanup
before they can use this form. For ordinary unified Linux x86-64 record
layouts, a field pinned to an ADR-066 unit-only enum has the geometry of
its U32 discriminant. Admission rederives that geometry from the exact
enum declaration. The C ABI continues to reject enum fields by value.

The pure generic conversion `Result<T,E> → Option<T>` consumes its input
with an exhaustive by-value match. The success arm transfers its payload
once. The error arm discards its payload according to ordinary value
destruction and returns `None`. Both variants and their order stay in
the typed body. Native compilation and cold text replay use the same
checked projection. This increment requires an empty provided contract.

A plain Linux x86-64 record can return a scalar field by value. The
source signature pins the declaration and the Protobuf text record
carries the exact resolved `TypeHash` and scalar result tag. The
canonical body commits to the field and type, and the common text printer
preserves the source parameter. Verification rederives the member type
and default SysV layout from that declaration and checks the exact
selected layout. This path excludes resource cleanup and field borrows.

The bounded decimal writer uses the same resolved type metadata for the
plain byte record and a fixed-width `USize` result. Its destination is an
exclusive byte slice for the call. It retains the length guard, ordered
field snapshot, padding scan and suffix writes in the reconstructed
body. The existing suffix verifier proves bounds, termination, the
returned offset and the frame condition over the entire destination.
The exact suffix rule requires body conformance at publication and
native build. Lowering requires the intrinsic length operation and
uses the target's checked 64-bit slice index under the exclusive loan.

The admitted local byte copy uses the same compound printer for the
reservation, shared traversal, exclusive push and consuming return.
The name-preserving reader reconstructs the existing ownership
projection. Its exact copy contract and native lowering follow the
same verification path as the AST-stored form.

The same versioned text envelope stores consuming owned `ByteVec`
moves and the bounded allocation append. The exact source signature
identifies owned, shared and exclusive parameters before graph loading.
The move checks one live owner through aliases to the single return.
The append still checks capacity before any write and preserves the
source order of the loop and the returned success or failure.
Guarded shared byte windows use that same signature context and
recheck each bound and the order of short-circuit evaluation.

The synchronous scalar reader reconstructs fixed-width integer
literals, contextual conversion policies, ordered conditionals and
declared error returns. It uses the exact names and call requirements
from the existing text context. An ordinary scalar entry carries its
exact `ExitStatus` signature in that context and uses the existing I32
body projection for verification and hashing. Diagnostic coordinates
are outside the semantic projection. Existing AST rows retain their
storage encoding.

The offline converter reuses the scalar text renderer and reader on
the checked source projection after remapping local direct callee pins.
Cross-package direct pins still fail the existing publication check. The
named context retains the required contracts and the ordered arguments
in the reconstructed body. When several source rows in the same
conversion have identical semantic identity and conflicting display
spellings, the converter checks each projection and reports every
spelling. It leaves the first staged row in deterministic conversion
order intact. Existing catalog rows retain their immutable bytes.
A checked unary application retains the forwarding parameter and
exact direct or package references. Replay checks the carried signature,
operands and pins. The unsafe pointer identity form stores the sole
bound parameter in a canonical return statement. Pointer invocations
preserve the explicit unsafe block and use the same empty-contract
check as the admitted graph. A foreign adapter retains its own closure
name and direct implementation and contract pins. Concurrent publications cannot replace one named
row with a different spelling by presenting the same version and
import pins. Explicit historical AST and named transitions still require
the exact predecessor. Independent catalogs have no spelling precedence. The fixtures
demonstrate conversion behavior under ADR-079 and carry no release
designation.

The bootstrap frame-layout scan observes the checked stride call as
`Result<I32, CheckedScalarError>` within the match. The declared
function signature remains `(index: I32) -> I32`. The checked
direct-call form commits to the exact callee and required contract,
the scalar signature, and the argument order. The ordinary success
branch receives the I32 payload. The error branch observes the
existing checked error tag and payload and rejects the frame. Only
the exact named scan with the two ordered arms can use this form in
the unified profile. The checked error type is inferred for that
match and cannot appear in a declaration. The ordinary borrowed
signed reader remains a separate direct call with its shared input
role and error propagation.


Relationships: section 4.8.

Excluded: the V15 `c_import` body and the V17 `CanonicalFunctionBody`, which remain available to their own profiles only.

### 4.4 VERSIONS

| Column | Logical type | Protobuf field | Constraint |
|---|---|---|---|
| `version_hash` | Hash | `optional string version_hash = 1` | Primary key. Equals the `VersionHash` of `selected_manifest` |
| `selected_manifest` | SelectedManifest | `SelectedManifestRecord selected_manifest = 2` | Required typed selection with all semantic members of section 5.6 |

Primary key: `version_hash`.

| Rule | Statement | Basis |
|---|---|---|
| U-VER-1 | The row has exactly the two columns. There is no version label and no `binding_hash`. | A075 |
| U-VER-2 | `version_hash` equals `SHA-256("llmlang-selected-publication/v1" ‖ 0x00 ‖ CanonicalJSON(validated projection))`. A reader recomputes it. | A075, baseline `SelectedManifest::version_hash` |
| U-VER-3 | `selected_manifest` contains the structured selection of section 5.6. Rebuild its canonical projection after validation. | A075, P020 |
| U-VER-4 | For the canonical projection only, use the `language_version` from `manifest.pb` as the value of `profile`. The stored selection omits field 1. | P020, Owner decision, 2026-12-12 |
| U-VER-5 | Stamped-table equality. The `BINDINGS`, `STRUCTURE_BINDINGS` and `EXPORTS` rows that carry this `version_hash`, projected without `version_hash`, equal the corresponding manifest collections. The `IMPORTS` rows, projected without `version`, equal the manifest `imports`. A reader reconstructs the unversioned projection and rejects any mismatch. | A075 |
| U-VER-6 | Local membership. Every hash and key that the manifest lists resolves to a row of this package under that exact identity. | A075, P019 |
| U-VER-7 | The request texts of a `contract_requests` record equal the set of `user_request_texts` of the `CONTRACTS` row with that hash. | proposed, A075 |
| U-VER-8 | The preimage excludes the version hash, version labels, `binding_hash`, `IMPORTS.version`, review records, verification obligations and runs, and runtime values. | A075 |
| U-VER-9 | The manifest describes the complete selection across all targets, not the closure of one build. | A075 |
| U-VER-10 | A published unified package holds exactly one `VERSIONS` row for its current publication. Rows outside the selection do not enter the version. | A075, P022 |

ADR-075 permits storing either the selected manifest or fully reconstructible membership. The profile stores the manifest because membership cannot be reconstructed from the stamped tables: internal implementations, interfaces, constants, structures, static variables, request texts and roots have no version-stamped rows. The stored values determine the complete version preimage (U-VER-2).

### 4.5 BINDINGS, STRUCTURE_BINDINGS and EXPORTS

The three tables keep their columns, messages and keys. What changes is the meaning of `version_hash`: it references a content-addressed `VersionHash`, and it is stamped only after that hash has been computed.

| Table | Columns | Primary key |
|---|---|---|
| `bindings` | `version_hash`, `interface_hash`, `impl_hash`, `arch`, `os` | `(version_hash, interface_hash, arch, os)` |
| `structure_bindings` | `version_hash`, `structure_name`, `target_abi_profile {abi, version}`, `type_hash` | `(version_hash, structure_name, target_abi_profile)` |
| `exports` | `version_hash`, `interface_hash`, `declaration` | `(version_hash, interface_hash)` |

| Rule | Statement | Basis |
|---|---|---|
| U-BND-1 | `version_hash` references `VERSIONS`, `interface_hash` references `INTERFACES` and `impl_hash` references `FUNCTIONS`. | baseline, A075 |
| U-BND-2 | `(arch, os)` matches at least one registered build target. | A036, baseline |
| U-BND-3 | A binding preserves every nonempty target field of its implementation and may add a restriction where the implementation leaves a field empty. | A050 |
| U-BND-4 | The table has no `platform` column and no version label. | baseline, A075 |
| U-SB-1 | The storage key is `version_hash:structure_name:abi:version`. | baseline `TargetAbiProfile::binding_key` |
| U-SB-2 | `structure_name` is nonempty and contains no colon. `abi` is nonempty and contains no colon. `version` is positive. | baseline, P020 |
| U-SB-3 | `version_hash` references `VERSIONS` and `type_hash` references an exact `STRUCTURE_TYPES` row. Graph admission checks the selected exact layout and its declared ABI profile. | P019, P020 |
| U-EXP-1 | `version_hash` references `VERSIONS` and `interface_hash` references `INTERFACES`. | baseline |
| U-EXP-2 | `declaration` is `CExportDeclaration` (ABI, symbol, optional typed C signature) under the existing native export validation. | baseline, P020 |
| U-EXP-3 | The manifest tuple is `(interface_hash, declaration)` and preserves every semantically significant declaration field. Only the enclosing `version_hash` is excluded. | A075 |

At the baseline the existing export validation admits the ABI `linux-x86_64-sysv` and symbols with the prefix `llmlang_c_`.

### 4.6 STATIC_VARIABLES

The table is specified by ADR-062 and has no production table at the baseline. The profile assigns it a message, a key and a place in the selection.

| Column | Logical type | Protobuf field | Constraint |
|---|---|---|---|
| `name` | String | `optional string name = 2` | ASCII identifier, unique in the owning package |
| `struct_impl_hash` | Hash | `optional string struct_impl_hash = 3` | Foreign key to an exact `STRUCTURES` row |
| `canonical_initializer` | String | `optional string canonical_initializer = 4` | One ASCII exact pure nullary call under ADR-062, returning `struct_impl_hash` |

| Rule | Statement | Basis |
|---|---|---|
| U-SV-1 | All three columns are required. Non-ASCII names and initializers are rejected. | A062 |
| U-SV-2 | Use the generic T-5 ContentHash of the declaration under its logical key. | A062 |
| U-SV-3 | The table carries no version stamp. A static variable enters `VersionHash` through the `static_variables` list of the selected manifest. | A062, A075 |
| U-SV-4 | A change of the initializer changes declaration ContentHash and `VersionHash` and preserves unchanged function identities. Selecting a different initializer pins its own ImplHash. | A062 |
| U-SV-5 | The owning package name is an explicit input of admission. It is not a `manifest.pb` member and it is never inferred from a directory name. | proposed, A062 |
| U-SV-6 | Recompute T-5 and resolve the exact local selection on graph admission. | A062, T-5 |

The owner approved this rule on 2026-12-25 at 22:58 MSK. Logical identity is the owning package and local name. Encode the T-5 key as the UTF-8 string of CanonicalJSON([package,name]). The logical Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. Its immutable revision is the generic record ContentHash, SHA-256 of ASCII `llmlang-spg-content/v1`, a zero byte and CanonicalJSON({"key":key,"content":row}). The key in that object is a string. The physical dump and index use the canonical JSON string [package,name,ContentHash] to retain revisions. Check the key, row and frame/index digest on read and compare canonical content on reuse. Neither the physical suffix nor any hash of this row enters its own preimage.

Each selected package version chooses one revision per declared local name. SelectedManifest commits to objects with `name` and `content_hash` sorted by name. Reject duplicate names, foreign owners, missing revisions and mismatches. Language version and registry context remain separate manifest and action or proof inputs. Neither they nor VersionHash nor runtime values enter declaration identity. Preserve historical codecs and archives without restamping. Reject obsolete experimental encodings on unified admission.

An initializer change from 0 to 1 changes ContentHash and VersionHash and rebuilds startup initialization while preserving unchanged function ImplHash. Recheck proofs that consume the initial value against the selected ContentHash. Unrelated proofs and proofs using only type or invariant facts may replay when all exact consumed premises and other proof inputs still match. A VersionHash change alone does not invalidate them.

Excluded: a version stamp, any initializer outside the closed build-time call profile of ADR-062, and any access from another package.

### 4.7 Interfaces and tables reused unchanged

The unified `interfaces` table uses `UnifiedInterfaceRecord`. All fields are
required and hash values are lowercase SHA-256 digests.

| Column | Logical type | Protobuf field | Constraint |
|---|---|---|---|
| `interface_hash` | Hash | `optional string interface_hash = 2` | Primary key. Recompute on read and write. |
| `name` | Text | `optional string name = 3` | Nonempty qualified interface name. |
| `public_contract_hash` | Hash | `optional string public_contract_hash = 4` | Foreign key to a function contract in `CONTRACTS`. |
| `function_signature_hash` | Hash | `optional string function_signature_hash = 5` | Foreign key to the canonical prototype in `FUNCTION_SIGNATURES`. |

The preimage is canonical JSON with the three fields `name`,
`public_contract_hash`, and `function_signature_hash`. Hash the domain
`llmlang-server-interface-v2`, a zero byte, and the preimage. A unified
binding must select a function whose signature equals the prototype
after resolving its named structure types for that target.
Dependency admission reads the selected interface and matches its prototype
to the importing function's immutable call pin. The historical interface
message, fields, and identity formula stay specific to their profiles.

In edition `2.5.8.1.1`, an interface may contain a type descriptor
`{"structure_name":"pkg.Record"}`. Its only member is the qualified name.
The authoring spelling is `StructureByName<pkg.Record>`. Preserve that
spelling at a leaf inside a textual sum type. The surrounding type retains
its existing representation. A concrete function uses exact declaration
hashes. The signature and interface hash domains and Protobuf columns are
unchanged.

For each binding with such a prototype, resolve the name through U-SB-1
to U-SB-3 for the selected version and target ABI profile. Verify the
declaration name, layout and exact type. Resolve all occurrences consistently,
including borrows and result alternatives. Reject missing, conflicting or
unsupported selections. During publication, use only the selected tuples
before stamping their version. Compare the whole resulting signature with
the bound function. An exact leaf is never substituted. The caller retains
the shared prototype, and the concrete dependency closure includes the
target's exact type, layout, declaration and applicable cleanup.

#### Other tables

Column sets are listed for self-containment; they are the historical definitions in `spg.proto` and are not modified.

| Table | Columns (primary key first) |
|---|---|
| `function_signatures` | `function_signature_hash`, `function_signature_content` |
| `constants` | `constant_hash`, `name`, `canonical_declaration` |
| `contracts` | `contract_hash`, `contract_kind`, optional `state_signature`, `user_request_texts`, `review_records` |
| `contract_rules` | `contract_hash`, `rule_hash`, `kind`, optional `error_label`, `predicate`, `check_boundary`, `allowed_features` |
| `structures` | `struct_impl_hash`, `identity_hash`, optional `contract_hash`, `canonical_declaration` |
| `structure_types` | `type_hash`, `layout_hash` |
| `structure_layouts` | `layout_hash`, `struct_impl_hash`, `target_abi_profile`, `layout_descriptor` |
| `verification_obligations` | `obligation_hash`, `kind`, `caller_impl_hash`, optional `callee_impl_hash`, `struct_impl_hash`, `public_contract_hash`, `caller_required_contract_hash`, `verification_context_hash` |
| `verification_runs` | `run_id`, `obligation_hash`, `status`, `toolchain_digest`, `checked_at`, optional `certificate`, `certificate_size_bytes`, `solver_cpu_ns`, `certificate_cpu_ns` ([ADR-069](../adr/069-package-verification-run-history.md)) |

Three consequences for the unified profile:

- The structure tables use the exact family for every edition, as the selected manifest schema requires (P019, P020). Which editions may own exact structure rows is open boundary O-3.
- Review records and verification rows are opaque to `VersionHash` (U-VER-8). The profile does not reinterpret a review record's version reference.
- The identities of these tables (interface, signature, contract, rule, constant, structure, type, layout, obligation and run) keep their existing formulas.

### 4.8 Relationships and cross-table invariants

The diagram is the proposed logical model of the profile. Entity names are table names, `PK` and `FK` mark key columns.

```mermaid
erDiagram
    VERSIONS {
        string version_hash PK
        SelectedManifestRecord selected_manifest
    }
    FUNCTIONS {
        string impl_hash PK
        string function_signature_hash FK
        CanonicalFunctionText canonical_text
        string body_hash
        string provided_contract_hash FK
        string arch
        string os
    }
    INTERFACES {
        string interface_hash PK
        string name
        string public_contract_hash FK
        string function_signature_hash FK
    }
    IMPORTS {
        string library PK
        string type PK
        string version
    }
    BINDINGS {
        string version_hash PK, FK
        string interface_hash PK, FK
        string arch PK
        string os PK
        string impl_hash FK
    }
    STRUCTURE_BINDINGS {
        string version_hash PK, FK
        string structure_name PK
        string target_abi_profile PK
        string type_hash FK
    }
    EXPORTS {
        string version_hash PK, FK
        string interface_hash PK, FK
        CExportDeclaration declaration
    }
    STATIC_VARIABLES {
        string physical_revision_key PK
        string name
        string struct_impl_hash FK
        string canonical_initializer
    }
    VERSIONS ||--o{ BINDINGS : version_hash
    VERSIONS ||--o{ STRUCTURE_BINDINGS : version_hash
    VERSIONS ||--o{ EXPORTS : version_hash
    INTERFACES ||--o{ BINDINGS : interface_hash
    INTERFACES ||--o{ EXPORTS : interface_hash
    FUNCTIONS ||--o{ BINDINGS : impl_hash
    FUNCTION_SIGNATURES ||--o{ FUNCTIONS : function_signature_hash
    CONTRACTS ||--o{ FUNCTIONS : provided_contract_hash
    CONTRACTS ||--o{ INTERFACES : public_contract_hash
    FUNCTION_SIGNATURES ||--o{ INTERFACES : function_signature_hash
    IMPORTS ||--o{ FUNCTIONS : "foreign declaration"
    IMPORTS ||--o{ FUNCTIONS : "package call slot"
    STRUCTURE_TYPES ||--o{ STRUCTURE_BINDINGS : type_hash
    STRUCTURES ||--o{ STATIC_VARIABLES : struct_impl_hash
    FUNCTIONS ||--o{ STATIC_VARIABLES : "initializer implementation"
    CONTRACTS ||--o{ STATIC_VARIABLES : "initializer required contract"
    FUNCTIONS ||--o{ VERIFICATION_OBLIGATIONS : caller_impl_hash
    VERIFICATION_OBLIGATIONS ||--o{ VERIFICATION_RUNS : obligation_hash
```

*Figure 2. Tables and foreign keys of the unified profile. Each line is a reference that admission resolves, labeled with the referencing column or its source in the body. `VERSIONS` is the parent of the three version-stamped tables. Function bodies reference `IMPORTS`, whose rows have no local references. Each `STATIC_VARIABLES` row references a structure, an initializer implementation and its required contract. It carries no version stamp.*

The references that admission resolves, including those that have no column because they come from a body:

| Source | Reference | Target | Basis |
|---|---|---|---|
| `FUNCTIONS` | `function_signature_hash` | `FUNCTION_SIGNATURES` | baseline |
| `FUNCTIONS` | `provided_contract_hash` | `CONTRACTS` | A020 |
| `FUNCTIONS`, foreign body | `(library, type)` | An `IMPORTS` row of a native-library type | A073 |
| `FUNCTIONS`, body | Direct call | `FUNCTIONS` by `impl_hash`, and `CONTRACTS` by the required contract | A020, A074 |
| `FUNCTIONS`, body | Package call | An `IMPORTS` `native_package` row for the package slot; the retained requirement rows `INTERFACES`, `CONTRACTS` and `FUNCTION_SIGNATURES` | A073 |
| `FUNCTIONS`, body | `primitive_call` reference | An entry of the reader's primitive registration — the toolchain's reviewed registry and scoped models, a resolver input and not a package table; the operator must authorize the owning package as the primitive provider | Section 5.11, A034, A040 |
| `FUNCTIONS`, body | Record types, record literals, field access, receiver calls, layout queries, constant references | `STRUCTURE_TYPES`, `STRUCTURE_LAYOUTS`, `STRUCTURES`, `CONSTANTS` | AST design, plan item 035 |
| `BINDINGS` | `version_hash`, `interface_hash`, `impl_hash` | `VERSIONS`, `INTERFACES`, `FUNCTIONS` | baseline |
| `STRUCTURE_BINDINGS` | `version_hash`, `type_hash` | `VERSIONS`, `STRUCTURE_TYPES` | baseline |
| `EXPORTS` | `version_hash`, `interface_hash` | `VERSIONS`, `INTERFACES` | baseline |
| `STATIC_VARIABLES` | `struct_impl_hash` | `STRUCTURES` | A062 |
| `STATIC_VARIABLES` | Exact call in `canonical_initializer` | `FUNCTIONS` by `impl_hash` and `CONTRACTS` by the required contract hash | A062 |
| `VERSIONS` | Every selected hash and key | The corresponding table of the same package | A075, P019 |
| `INTERFACES` | `public_contract_hash`, `function_signature_hash` | `CONTRACTS`, `FUNCTION_SIGNATURES` | Section 4.7 |

Extract function body references from the validated typed AST.
For a static declaration, [resolve both pins](../src/library/graph.rs)
from the exact call defined by [ADR-062](../adr/062-package-private-static-variables.md).
The table specifies the targets for the traversal in plan item 035.

### 4.9 What the profile excludes

| Excluded | Reason | Basis |
|---|---|---|
| `manifest.dependencies` | `IMPORTS` is the only source of dependencies; two sources of truth are not allowed | A073 |
| Version labels and `binding_hash` | Superseded by the content-addressed `VersionHash` | A075 |
| `importHash`, import ABI, calling convention, platform selector | Not properties of an import | A073 |
| Original author text, serialized AST body, legacy `c_import` and `CanonicalFunctionBody` | The stored body is generated canonical LLMLang text. The validated AST is reconstructed on read. | A074 |
| A stored `BodyHash` index | Derived and rebuildable | A074 |
| An additional whole-package identity | Resolve by name and check exact versions and inputs (section 3.1) | P022 |
| An opaque or unknown-node fallback | A node the codec does not represent is unsupported, not erased | A074 |
| A verification-context digest as a stored reference: the ADR-040 `primitive_contract_hash`, a guarded-provider digest, or any reference embedding a runtime source digest, a language version or a registry digest | `BodyHash` must not depend on the verifying toolchain; such digests belong to the verification context and the recorded run | A040, A074, section 5.11 |

## 5. Codec

### 5.1 Principles

- Deterministic: the same stored record produces equal table, dump and index bytes. BodyHash normalizes binding names. ImplHash binds the names retained in the text.
- Strict: unknown fields, unknown spellings, missing required fields and noncanonical bytes are rejected on both write and read.
- Persist every structured object in Protobuf. Reject JSON stored in a string or bytes field in place of a structured object. Recompute each identity from its validated logical projection.
- The canonical AST schema defines the logical body and its hash projection. Function records store generated canonical LLMLang text in Protobuf. The inspector may project the validated record for display.

Where a hash calls for canonical JSON, that preimage is produced by `canonical_json` and has these properties:

- Object members are sorted by the byte order of their names; there is no whitespace.
- Arrays keep their element order.
- Strings use the JSON escapes of `serde_json`; non-ASCII characters are not escaped.
- Integers are decimal without exponent or leading zeros, and 64-bit values are exact. No preimage contains a floating-point number: float literals are bit patterns.

### 5.2 Container and metadata

The profile reuses the per-table frame format of [spg.rs](../src/library/spg.rs).

| Artifact | Content |
|---|---|
| `manifest.pb` | `UnifiedPackageManifest` with required strings `language_version` (2) and `language_component_registry_digest` (3). Reserve field number 1 and the name `profile`. |
| `<table>.dump` | The 8-byte magic `LLSPG\x0b\r\n`, then one frame per record in storage-key order |
| Frame header, 40 bytes | `u32` little-endian compressed length, `u32` little-endian raw length, 32-byte storage Content Hash |
| Frame body | One LZ4 block of the Protobuf record |
| `<table>.index.dump` | `UnifiedTableIndex` stores repeated `UnifiedIndexEntry` messages in field 1. Each has a 32-byte `content_hash` in field 1 and a `uint64 offset` in field 2. Digests strictly increase. The offset is measured from the start of the dump and must point to the matching frame after the eight-byte magic. An empty table has a zero-byte index. |
| `<table>.json` | Optional library export of the readable rows in dump order. Unified server publication omit these exports. |
| `package.pb` | The server descriptor is a `StoredValue` object with the package `name` and its `selection`. Check its entry point against the selected manifest. |

Limits are unchanged: a record is at most 1 MiB before compression; metadata is at most 16 MiB. The index is a deterministic function of the dump, and `rebuild_index` reproduces it.

The [storage schema](../build/library/proto/storage.proto) preserves the
original field numbers. Both strings are required at admission. Reject
unknown fields, including a serialized field 1. Reserving the number and
name prevents their reuse in future schemas.

```proto
message UnifiedPackageManifest {
  reserved 1;
  reserved "profile";
  optional string language_version = 2;
  optional string language_component_registry_digest = 3;
}
```

The following readable view illustrates the two values in `manifest.pb`.
Only the Protobuf encoding is accepted for this file.

```json
{"language_version":"2.5.8.1.1","language_component_registry_digest":"455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6"}
```

The 1 MiB limit applies to each complete raw Protobuf record before compression. Reject an oversized record without splitting it (O-9).

### 5.3 Encoding versions and domain separation

| Version | Carried by | Value | Status |
|---|---|---|---|
| Container | Dump magic | `LLSPG\x0b\r\n` | Unchanged |
| Protobuf package | `spg.proto` and `storage.proto` | `llmlang.spg.storage.v7` | Unchanged; new messages are added to it |
| Canonical AST encoding | `encoding_version` in the body envelope | `1` | Specified by the AST design |
| SelectedManifest projection | Domain tag | `/v1` | Plan item 020 |
| Profile | `manifest.pb` field 2 | The edition string, supplied by the owning manifest | I-2, I-4 |
| Identity framings | Domain tags of section 3 | See section 3 | Existing or proposed |

The identities that the profile defines or adopts hash `domain ‖ 0x00 ‖ preimage` (section 3). An unsupported value of any embedded version rejects the record (T-8).

### 5.4 IMPORTS wire

The message exists and is reused unchanged:

```proto
message UnifiedImportRecord {
  optional string library = 1;
  optional string import_type = 2 [json_name = "type"];
  optional string version = 3;
}
```

The logical row is `{"library": ..., "type": ...}` with `version` added when present. The storage key is `library:type`. Worked bytes are in section 12.

### 5.5 FUNCTIONS wire

[SemanticFunctionRecord](../build/library/proto/spg.proto) carries the
implementation key (1), signature hash (2), body hash (4), provided contract
hash (5) and the declared architecture and OS (6–7). Both scope fields are
present on the wire, even when both are empty. Apply U-FN-3 separately to
the identity preimage.

A named function uses field 8, `canonical_text`. The earlier experimental
AST encoding uses field 3, `canonical_body`. Reject a record with both
fields or neither. A failed named decode cannot retry the earlier codec.
Historical V15–V17 publications retain their own schemas and exact bytes.
The logical `canonical_body` object in the v3 hash preimage is distinct
from the Protobuf field with that name.

The renderer and reader use these `CanonicalFunctionText` fields.
The admitted body form determines the required references. Reject
missing or unrelated metadata and preserve the prescribed order.

| Number | Field | Contents |
| --- | --- | --- |
| 1–2 | `version`, `text` | Required version 1 and the exact UTF-8 LLMLang text. |
| 3 | `primitive_reference` | The registered primitive identity for a wrapper that requires it. |
| 4–5 | `adapter_reference`, `vector_clone_trap` | Exact package requirements for an adapter or a vector clone trap. |
| 6 | `package_references` | Ordered package requirements. For example, a bootstrap vector caller retains `stdlib.to_vec` followed by `stdlib.extend_from_slice`. |
| 7 | `scalar_signature` | Canonical prototype with parameter names and types for bodies that need it before graph load. Recheck it against the exact signature row. |
| 8 | `scalar_references` | Typed references for scalar calls, layout queries and constant declarations, with ordered parameter types and the result when required. |
| 9 | `record_field_type` | The resolved type hash and scalar result for a record field. |
| 10 | `record_constructor_type_hash` | The resolved output type hash for a record constructor. |

A `FunctionPackageReference` contains the package slot, retained qualified
interface, required interface and contract hashes, and signature hash
(fields 1–5). `NamedScalarReference` selects one direct reference (1),
package reference (2), layout size (5) or constant hash (6). Parameters
are field 3 and the result is field 4. The direct form pins the implementation
and required contract. The layout form pins the declaration and its resolved
type. A [scalar constant](canonical-semantic-ast.md#scalar-constant-references)
has no parameters. Its result names the exact type of the literal in
`CONSTANTS`. Repeated occurrences share one retained reference.
Validate references against the typed projection, then check the exact
selected graph during admission. Keep provider versions and the chosen
package implementations in the resolution and build evidence.

Render the validated AST with its parameter and variable names intact.
The same named AST and text version produce byte-identical formatting.
The separate canonical AST projection normalizes binding references for
BodyHash. Retain each spelling under its own ImplHash. On insertion and
restore, compare the complete canonical record for equal keys, including
all carried references. Reject any difference regardless of import order.

Preserve exact types and literals, ordered operands, borrow roles and
callable forms in the text and reconstructed semantics. The text or accompanying fields carry exact direct implementation
and required contract references, plus the package slot and its required
interface, signature and contract. The selected provider stays in the
publication's imports and the build receipt. Text restoration must
recover these references without resolution by spelling against the
current catalog.

The foreign declaration carries the four fields from U-FN-10. The version 1
printer quotes the convention, library and symbol using the
[canonical string literal escaping](../src/library/named_function_text.rs).
Write the import type as an unquoted token. Separate tokens with one
space and terminate the symbol literal immediately with a semicolon.
The stored text has no trailing newline.

```text
extern "C" from "System" using shared_library_only symbol "write";
```

Validate the convention under U-FN-10 and the exact native-library import pair.
The example above has the following semantic projection for BodyHash.

```json
{"encoding_version":1,"foreign":{"callingConvention":"C","library":"System","symbol":"write","type":"shared_library_only"}}
```

On read, select the supported text encoding explicitly. Resolve the
exact signature and validate the parsed typed AST, including carried
references and derived invariants. Require a byte-for-byte match after
regenerating the text. Recompute BodyHash with `encode_body` and ImplHash with the verified text under U-FN-3.
Check both row identities
and the usual graph dependencies before enabling a build or proof.
Round-trip the Protobuf bytes under T-6. A store restored from clean Git
cannot rely on the writer's AST cache. Truncation, wrong reference,
unsupported encoding and mismatched identity fail closed.

### 5.6 VERSIONS wire and the SelectedManifest v1 projection

```proto
message SelectedVersionRecord {
  optional string version_hash = 1;
  SelectedManifestRecord selected_manifest = 2;
}

message SelectedManifestRecord {
  reserved 1, 10;
  reserved "profile";
  repeated string implementations = 2;
  repeated string interfaces = 3;
  repeated SelectedFunctionBinding bindings = 4;
  repeated SelectedStructureBinding structure_bindings = 5;
  repeated SelectedImport imports = 6;
  repeated SelectedExport exports = 7;
  repeated string constants = 8;
  repeated string structures = 9;
  repeated SelectedStatic static_variables = 13;
  repeated SelectedContractRequest contract_requests = 11;
  repeated SelectedRoot roots = 12;
}

message SelectedFunctionBinding {
  optional string interface_hash = 1;
  optional string arch = 2;
  optional string os = 3;
  optional string impl_hash = 4;
}

message SelectedStructureBinding {
  optional string structure_name = 1;
  TargetAbiProfile target_abi_profile = 2;
  optional string type_hash = 3;
}

message SelectedImport {
  optional string library = 1;
  optional string import_type = 2 [json_name = "type"];
}

message SelectedExport {
  optional string interface_hash = 1;
  CExportDeclaration declaration = 2;
}

message SelectedContractRequest {
  optional string contract_hash = 1;
  repeated string user_request_texts = 2;
}

message SelectedRoot {
  oneof role {
    string entry_point = 1;
    string structure_type = 2;
    string structure_layout = 3;
    string constant = 4;
    string contract_request = 5;
  }
}
```

The projection is the schema of plan item 020, restated for self-containment. Reconstruct it from the typed fields and hash canonical JSON with sorted object keys under `llmlang-selected-publication/v1`. All collections are required and may be empty.

| Member | Content and key |
|---|---|
| `profile` | The `language_version` of the package manifest (U-VER-4) |
| `implementations`, `interfaces`, `constants`, `structures` | Sorted arrays of hashes with identical entries collapsed |
| `static_variables` | Objects with name and content_hash sorted by unique name |
| `bindings` | Records `interface_hash`, `arch`, `os`, `impl_hash`, keyed by interface hash, architecture and OS |
| `structure_bindings` | Records `structure_name`, `target_abi_profile {abi, version}`, `type_hash`, keyed by structure name and target ABI profile |
| `imports` | Records `library`, `type`, keyed by the exact pair; no version |
| `exports` | Records `interface_hash`, `declaration`, keyed by interface hash |
| `contract_requests` | Records `contract_hash`, `user_request_texts`, keyed by contract hash; the texts are the sorted set of their occurrences, preserved exactly |
| `roots` | Tagged records `entry_point` with `impl_hash`, `structure_type` with `type_hash`, `structure_layout` with `layout_hash`, `constant` with `constant_hash`, and `contract_request` with `contract_hash`, keyed by the full record, at most one entry point, and it selects a hash of `implementations` |

Reject repeated import keys and static variable names before projection,
even for identical records. Order each collection by its canonical key.
For the other keyed collections, collapse identical records and reject
different records under one key. Project bindings, structure bindings,
exports and imports without their version fields.

### 5.7 Stamped tables wire

`BindingRecord`, `ExactStructureBindingRecord` and `ExportRecord` are reused byte for byte. The profile changes only when `version_hash` is written and what it must reference:

1. Build the unversioned tuples and compute `VersionHash` (section 6).
2. Write the `VERSIONS` row.
3. Write each binding, structure binding and export row with `version_hash` set to the computed hash.
4. On read, strip `version_hash`, rebuild the tuples and compare them with the manifest (U-VER-5).

No row ever contributes its own enclosing version to the hash that it later carries.

### 5.8 STATIC_VARIABLES wire

The [storage schema](../build/library/proto/spg.proto) uses two messages.
The selected revision refers to a row by name and ContentHash.

```proto
// Unified profile STATIC_VARIABLES row (ADR-062).
message SelectedStatic { optional string name = 1; optional string content_hash = 2; }
message StaticVariableRecord {
  reserved 1;
  optional string package = 5; // Required key metadata, excluded from logical columns.
  optional string name = 2;
  optional string struct_impl_hash = 3;
  optional string canonical_initializer = 4;
}
```

Order by the physical revision key in section 4.6.

### 5.9 Inspector projections

The inspector uses lower camelCase names such as `implHash`, `canonicalBody`, `bodyHash` and `selectedManifest`. It renders validated canonical text and logical values. AST views can be derived for diagnostics.

### 5.10 Extension slots

An extension must define a canonical text form and a reversible mapping
to the validated AST where a new construct is admitted. Add hash vectors
for new semantic nodes. An implementation may change the storage codec
independently when it preserves the logical AST and both identity formulas.
The following table records AST extension points from the baseline.

| Family of the AST coverage contract | Slot | Precedent at the baseline |
|---|---|---|
| Loops and iterators, sequence increments 2 and 3 | New statement kinds (`for`, `loop`) and expression kinds (iterator shapes) | `while`, `break`, `continue`, `slice_len`, `index`, `array_literal` |
| SIMD | New scalar and body type variants for vector types, and typed operation nodes | `ScalarType` and `BodyType` variants |
| Inline assembly and intrinsics | New statement or expression kinds carrying the exact intrinsic identity | `primitive_call`, an admitted family since the owner decision of 2026-12-15 (section 5.11), with its registered contract reference |
| Ownership | New statement kinds for move, copy, borrow, reborrow, drop and transfer; roles are identity | `BorrowRole`, the receiver ownership role, capture roles |
| Effects and concurrency | Additive envelope fields, omitted when they hold the default | `callable_form`, `callable_kind` |
| Foreign calling conventions | The value set of `foreign.callingConvention` | `C` |

Rules for every extension:

- It is a new variant or a new spelling that no historical encoding used, under the same AST encoding version, so every historical vector stays byte-identical.
- An additive envelope field is omitted when it holds its default value.
- The strict codec rejects an unknown spelling. Nothing is encoded as an opaque fallback.
- A reader that predates a variant rejects the record that carries it.
- A change to the canonical hash projection of a previously admitted body requires a new AST encoding version, new `BodyHash` values, migration and a profile revision. A change confined to Protobuf framing leaves the hash projection unchanged.

### 5.11 The primitive-call family

Status: the admission of the family is the owner decision of 2026-12-15 — option (a) of the recorded alternatives, extending the profile with an admitted `primitive_call` family that carries typed outcomes. The rules below that fix the node shape, the reference framing and the admitted outcome classes are proposed and are adopted together with the rest of this document.

#### Problem

The canonical AST has one node for a call of a compiler primitive, `primitive_call`. Before this section its registered outcomes were floating-point, Boolean and unit only: a carried operand had to be float-typed, and the result had to be `Float(_)`, `Bool` or `Unit` (`canonical_ast.rs`, `expr_type`). The four wrappers of the `builtin` package — `builtin.syscall`, `builtin.trap`, `builtin.libc_thread_errno_slot` and `builtin.libc_task_errno_slot` — have the result surfaces `AbiResult`, `Never`, `CMutPtr<I32>` and `CMutPtr<I32>`, which the body-surface types did not admit, and each stored body is one tail call to a raw `builtin__` primitive. The migration therefore refused the package fail-closed with the RF-32 diagnostic `function {old impl} uses the AbiResult type surface, which the canonical AST does not admit` (`migration/tests.rs`, `the_shipped_builtin_refuses_at_its_primitive_surface`). The profile could not re-publish its own root package, so gate AG-3 (every construct the enabled edition admits is representable) could not hold. The owner decision admits the family with typed outcomes.

#### The node

The following operand encoding applies to ordinary primitive calls.
For a [hosted wrapper](canonical-semantic-ast.md#hosted-operations-and-local-workers)
the containing `hosted_primitive` body selects a distinct encoding.
It uses an explicit binding array at every arity and the result type
of the registered signature. A consumer uses the selected package
interface and carries its own ordered execution tree.

The node is the existing `primitive_call` expression kind of the canonical AST: a call of one exact registered compiler primitive (ADR-034, ADR-040). Its identity is the registered contract reference, which commits the outcome and the effects of the call, so the node never duplicates them as fields. Platform premises stay in the verification context and never enter the node.

| Field | Wire form | Content |
|---|---|---|
| `reference` | `sha256:` followed by 64 lowercase hexadecimal digits | The PrimitiveContractHash of the reference rule below |
| `operand` | one expression; omitted when absent | The single evaluated input of a primitive with exactly one operand parameter (the historical shape) |
| `arguments` | an array of expressions; omitted when empty | The ordered evaluated inputs of a primitive with any other operand count (new) |
| `result` | a body type | The value surface the call produces when it returns |

The three shapes, in canonical member order (`arguments` < `kind` < `operand` < `reference` < `result`); the reference values are those of section 12:

```json
{"kind":"primitive_call","reference":"sha256:aa2fc70f…","result":"Unit"}
{"arguments":[{"id":0,"kind":"binding"},{"id":1,"kind":"binding"},{"id":2,"kind":"binding"},{"id":3,"kind":"binding"},{"id":4,"kind":"binding"},{"id":5,"kind":"binding"},{"id":6,"kind":"binding"}],"kind":"primitive_call","reference":"sha256:21897e19…","result":"i64"}
{"kind":"primitive_call","operand":{"id":0,"kind":"binding"},"reference":"sha256:…","result":"f64"}
```

| Rule | Statement | Basis |
|---|---|---|
| PC-1 | A node carries `operand` or `arguments`, never both. A primitive with exactly one operand parameter carries `operand`; a primitive with any other count carries `arguments` with exactly that many entries, omitted when there are none. The parameterless shape and the single-operand shape are byte-identical to the encodings before this section, and `arguments` is a spelling no historical encoding used. | proposed; section 5.10 |
| PC-2 | The operand parameters of a registration are the parameter names its facts declare: the premises of `requires` before the facts of `outcomes`, inside a premise its `number` before its `words`, arrays in order, a repeated name counted once at its first occurrence. Each argument's type equals the type of the parameter at the same position of the owning function's signature, the declared order equals ascending signature position, and the argument count equals the operand-parameter count. | proposed, A040 |
| PC-3 | Argument order is identity; the arguments are evaluated in list order before the primitive executes. | A074, baseline float increment |

#### Primitive identity: the registered contract reference

The baseline identifies a primitive in two layers, and the node takes only the first.

1. **Registration** (`primitive_contracts.rs`, ADR-040). A raw primitive such as `builtin__syscall` is identified by its registration: an entry of the toolchain's JSON registry, keyed by the historical `ImplHash` of the wrapper, with the members `primitive`, `provided_contract_hash`, `requires`, `outcomes` and `effects`; or a scoped model that the toolchain derives in code for an exact declaration, under its own schema tag (`llmlang-libc-io-primitive/v1` for the two errno slots, `builtin.rs` module `errno`). The toolchain's assumption identity `primitive_contract_hash` hashes the registration schema, the target, the wrapper hash, the runtime source digest, the language version, the registry digest and the entry.
2. **System-call wrapper** (`syscall_contracts.rs`, ADR-059). A wrapper `syscalls.<op>` is identified by its `ImplHash`. Its `syscall_boundary` rule records the system-call name, the number, `primitive_implementation_hash` (the identity of the `builtin.syscall` wrapper it calls), the outcome domain (`value_range` with its `meaning`, byte counts, command profiles, continuation modes), the effects, the declaration and the sources, and the whole catalog is trusted through a digest. The layer describes wrappers that call `builtin::syscall` as an ordinary package call with the number as a literal argument (ADR-034); it is not a property of the primitive.

The node's identity is therefore the registration of layer 1. The system-call number is an argument of the one generic primitive, not an identity; the name, the number and the result domain of a particular system call belong to the wrapper's `syscall_boundary` rule of layer 2 and never enter a `primitive_call`.

```text
PrimitiveContractHash = SHA-256(
    "llmlang-primitive-contract/v1" ‖ 0x00 ‖ CanonicalJSON({
        "schema": s,        // the registration schema tag
        "primitive": p,     // the primitive name with its builtin__ prefix (ADR-034)
        "entry": e }))      // the registered entry exactly as the toolchain registers it
```

A historical registry entry has the five members `effects`, `outcomes`,
`primitive`, `provided_contract_hash` and `requires`. For the exact
active Linux x86-64 syscall wrapper, the reader derives a registration
under `llmlang-linux-syscall-i64/v1` by adding `"result":"I64"` to its
historical entry. For a scoped model `e` is its evidence object.
The historical entry remains unchanged. Section 12 gives both syscall
references.

| Rule | Statement | Basis |
|---|---|---|
| PC-4 | `reference` equals the PrimitiveContractHash of a registration the reader holds. The reader recomputes it from its own registration — the toolchain's reviewed registry and scoped models, a resolver input of the same kind as the edition registry of I-5 and never package data — and rejects a reference that re-derives from none of its registrations. | proposed, A040, U-FN-9 |
| PC-5 | The registration's `primitive` is the node's primitive and its `provided_contract_hash` equals the `provided_contract_hash` of the `FUNCTIONS` row. A row that does not match its registration exactly is rejected; a change of the wrapper's signature or provided contract needs a matching registration, as at the baseline. | A040, baseline `primitive_contracts::resolve` |
| PC-6 | At graph admission, require the operator's designated provider slot for every implementation carrying a `primitive_call`, including unbound implementations and dependencies. Without a grant, reject every raw primitive call. The [reference configuration](../build/server/README.md#primitive-provider-policy) selects `builtin`. | A034 |
| PC-7 | A stored reference never carries a verification-context digest. A wire body whose `reference` is an ADR-040 `primitive_contract_hash`, a guarded floating-provider digest or any other identity that embeds a runtime source digest, a language version or a registry digest does not re-derive under PC-4 and is rejected. Those digests belong to the verification context and to the recorded run. | A040, A074, proposed |

**Matching reader and writer registrations (O-12).** At each admission
boundary, take the union of the primitive references and owning function
contract hashes in the bodies being admitted, including nested calls.
Repeat the check for dependencies under their own package names. For
each pair the reader derives the reference from its own schema, primitive
and entry. A raw declaration selected by name and contract must have
one semantic reference, the same one the writer stored. Repeated
identical entries have the same reference. A missing entry, conflicting
raw declarations or a different contract blocks admission. The language
trap uses its fixed declaration. Guarded models have individual provider
keys and can share a model name. The reader resolves those models by
their exact references and checks applicability to the provider at
verification.

An unrelated additional registration has no effect. This permits
different Toolchain builds to exchange a package when they agree on
all its required declarations. [Registration resolution](../src/library/primitive.rs)
uses local inputs on both write and read. The [wrapper vectors](../build/library/tests/primitive.rs)
check the four raw wrappers, the owner boundary and typed outcomes.
Verification separately checks the runtime and platform premises.

What each input reaches:

| Input | `BodyHash` | `ImplHash` | `VersionHash` | Verification context and run |
|---|---|---|---|---|
| Node kind, `reference`, `operand` or `arguments`, `result` | yes | through `BodyHash` | through the implementation list | — |
| Registration schema and entry, through `reference` | yes | through `BodyHash` | through the implementation list | — |
| Declared `arch`, `os` | no | yes | yes | yes (the exact target) |
| Runtime source digest, registration target, platform premise | no | no | no | yes |
| Language version | absent from the primitive reference | through the signature | through `profile` and selected identities (section 3.2) | yes |
| Language registry digest | absent from the primitive reference | through the signature | through selected identities (section 3.2) | yes |
| ADR-040 `primitive_contract_hash` | no | no | no | yes |

The reference excludes the runtime source digest, the language registry digest and the registration target on purpose. ADR-040 states that the primitive registry and its report leave package record layouts and hashes unchanged, and the migration inventory classifies the primitive boundaries and the runtime fingerprint as build and verification inputs. A reference that embedded them would move the `BodyHash` of every primitive wrapper — then its `ImplHash`, its callers' pins, the `VersionHash` — on every edit of the toolchain's runtime sources. The toolchain commitment is kept where it belongs: the run records the ADR-040 `primitive_contract_hash`, which commits to the runtime. This evidence stays outside the publication version.

#### Typed outcomes

The active syscall result uses the existing scalar type `I64`, encoded
as `i64` in the canonical body. `Never` and `CMutPtr<I32>` keep their
wrapper-specific spellings. The old `AbiResult` body can still be read
for historical inspection and cannot publish an active wrapper. The active
raw wrapper requires the exact `USize` parameter signature. Its lowercase
`usize` canonical body tags retain their existing bytes. The archived
`Usize` prototype is resolved using its original signature hash.
Other source and package migrations are tracked separately in U149.

| Surface | Meaning | Admitted in this section |
|---|---|---|
| `I64` | The signed Linux x86-64 return word after conversion to fixed-width `I64` (ADR-059) | For the syscall primitive only as the result of the exact registered `builtin__syscall` wrapper on Linux x86-64; ordinary scalar uses are unchanged |
| `Never` | The function never returns normally | Only as the declared result of a function whose body is one `discard` of an `aborts_process` primitive call |
| `CMutPtr<I32>` | A C mutable pointer to a 32-bit `int`: the errno slot of the current thread or task | Only as the `result` of an errno-slot node and as the declared result of a function whose body is that node |

The registrations the `builtin` wrappers use at the baseline:

| Primitive | Registration | Outcome fact | Effects | Operand parameters | Node result | Wrapper signature |
|---|---|---|---|---|---|---|
| `builtin__syscall` | `llmlang-linux-syscall-i64/v1` | `raw_linux_syscall_result` | `selected_syscall` | `number`, `arg0` to `arg5` — seven `USize` in the active raw wrapper | `I64` | `(number: USize, arg0: USize, …, arg5: USize) -> I64` |
| `builtin__trap` | registry entry | `aborts_process` | `terminate_process` | none | `Unit` | `() -> Never` |
| `builtin__libc_thread_errno_slot` | scoped model `llmlang-libc-io-primitive/v1` | the errno slot of the current OS thread, not nullable | none | none | `CMutPtr<I32>` | `() -> CMutPtr<I32>` |
| `builtin__libc_task_errno_slot` | scoped model `llmlang-libc-io-primitive/v1` | the errno slot of the active task, nullable | none | none | `CMutPtr<I32>` | `() -> CMutPtr<I32>` |
| floating-point and Boolean outcomes | registry entries and guarded providers | `floating_square_root`, floating `source_operation` | none | one float | `Float(_)`, `Bool` | unchanged |

| Rule | Statement | Basis |
|---|---|---|
| PC-8 | The `result` of a node is fixed by the outcome class of its registration: the active `raw_linux_syscall_result` gives `I64`, `aborts_process` gives `Unit`, an errno-slot scoped model gives `CMutPtr<I32>`, and the floating-point and Boolean classes keep `Float(_)`, `Bool` and `Unit`. Any other outcome class, and any other result surface, fails closed. | Owner decision, 2026-12-15; classes proposed |
| PC-9 | The exact raw syscall wrapper and the two errno-slot wrappers each have one statement returning the registered `primitive_call`; the trap wrapper discards its registered call. The special `Never` and pointer surfaces have no general expression or operand admission here. Section 5.13 describes the separate comparison codec for ordinary calls into this family. | proposed |
| PC-10 | A function whose declared result is `Never` exits on every path through the `discard` of PC-9: that discard is an exit for that function and for no other. Elsewhere a `discard` of a `Unit`-result primitive call is an ordinary observable discard whose result is dropped, which is the pinned shape of the trap inside any function. | proposed; baseline `primitive_calls_carry_the_exact_registered_reference` |
| PC-11 | The family is admitted for the enabled edition `2.5.8.1.1` (C-6). At the baseline the errno-slot scoped models are keyed to that edition and to the Linux x86-64 target; enabling another edition is gated by O-2 to O-4. | Owner decision, 2026-12-12; baseline `errno::primitive` |
| PC-12 | The registration target stays outside the reference. Admission of the active raw Linux syscall wrapper requires its declared scope to be `arch = "x86_64"` and `os = "linux"`. Build and verification check a reached primitive's availability for the selected target under ADR-050. | A050, A040 |

#### Verification

The diagram is the proposed admission and verification model of one primitive wrapper.

```mermaid
flowchart TD
    W["Historical builtin wrapper:<br/>one tail call to a raw primitive"] -->|"conversion, BD-9"| N["primitive_call node<br/>reference, operand or arguments, result"]
    N --> R{"Reference re-derives from<br/>the reader's registration?<br/>PC-4, PC-5"}
    R -- "no" --> X1["Reject: unregistered or mismatched"]
    R -- "yes" --> O{"Owner package is builtin?<br/>PC-6"}
    O -- "no" --> X2["Reject: owner package"]
    O -- "yes" --> T{"Result surface matches<br/>the outcome class and the shape?<br/>PC-1, PC-2, PC-8, PC-9"}
    T -- "no" --> X3["Reject: typed outcome"]
    T -- "yes" --> A["Admitted FUNCTIONS row<br/>BodyHash and ImplHash, U-FN-2, U-FN-3"]
    A --> V["Verification of the body_conformance obligation:<br/>primitive_conformance boundary<br/>against the build target"]
    V -- "registration matches primitive,<br/>provided contract and target" --> S["ASSUMED: run records the ADR-040<br/>primitive_contract_hash (runtime digest,<br/>language version, registry digest)"]
    V -- "no registration for this target" --> U["UNSUPPORTED: blocks publication"]
    S --> P["Publishes: ASSUMPTIONS_RECORDED<br/>or PARTIALLY_VERIFIED"]
```

*Figure 3. Admission and verification of a primitive wrapper (proposed model). Package admission depends on the registration content only, never on the verifying toolchain. Verification commits to the toolchain through the ADR-040 assumption identity, recorded in the run. The run stays outside the version.*

- A `FUNCTIONS` row that carries a `primitive_call` derives the same `body_conformance` obligation as any other body, against its provided contract. The production derivation (`validate_edit`) derives `call_compatibility` obligations from direct-call pins only; a wrapper has none, so the family adds no obligation of that kind (migration rule VF-2).
- The verifier resolves the reference to its registration and records a `primitive_conformance` boundary in the unchanged ADR-040 framing: `ASSUMED` when the registration matches the primitive, the row's provided contract and the build target, carrying `primitive_contract_hash`, `primitive_runtime_digest` and the applicable call rows; `UNSUPPORTED` with a reason otherwise.
- `ASSUMED` means that the toolchain's runtime is trusted to implement the registered contract and that conformance is not proved. The run records the ADR-040 `primitive_contract_hash`, which commits to the runtime source digest, the language version and the registry digest: this is the verification-context commitment of section 3.3, and no package identity carries it (PC-7).
- An `ASSUMED` boundary is a recorded assumption and publishes: the aggregate is `ASSUMPTIONS_RECORDED` when no formal check ran and `PARTIALLY_VERIFIED` when the applicable formal checks passed. An `UNSUPPORTED` boundary blocks publication. This is the historical semantics — the four `builtin` obligations are `ASSUMED` and the package is published — and the RFC's publication policy states it: the registered assumptions are accepted and all applicable formal checks and process cases are required. The obligations and runs are excluded from `VersionHash` (U-VER-8).
- Not established by this section: kernel conformance, runtime conformance, liveness and caller argument premises. The limitations of ADR-040 and ADR-059 stand.

#### Family boundary

The following fail closed, at projection or at admission:

- a reference that re-derives from no registration of the reader (PC-4), or a registration that does not match the row (PC-5);
- a registered primitive whose outcome class is outside PC-8, or a node whose `result` is not the surface of its class;
- `operand` and `arguments` together, an argument count or type that disagrees with the registration, an operand parameter named in no fact of the registration (PC-1, PC-2);
- a `primitive_call` in a body of any package other than `builtin` (PC-6);
- active authoring of the old `AbiResult` wrapper, other uses of the syscall primitive, and bindings, parameters, sum payloads, arguments, operands and operations of the wrapper-specific `Never` and errno-pointer surfaces (PC-9);
- a system-call number or name carried as node identity, and a `syscall_boundary` fact inside a body;
- a verification-context digest stored as a reference (PC-7);
- inline assembly and register templates, `register_asm`, `cpu_supports`, C imports and unsafe source: these are the slots of section 5.10 and the foreign family, not this family.

#### Primitive publication

- Author primitive wrappers with an explicit `primitive_call` matching the approved registration and provided contract (PC-5). The server does not convert historical wrappers.

- A body without a `primitive_call` is byte-identical before and after this section: the three spellings are new bare names, `arguments` is a new field name, and the two existing shapes keep their bytes (section 5.10). No unified function with a primitive was published before — the conversion refused — so no existing unified identity changes; a primitive wrapper receives its first unified `BodyHash` and `ImplHash` here.
- The archived V15 `builtin` and `syscalls` directories retain their
  identities, `primitive_conformance` and `syscall_conformance` reports
  and trusted catalog digests at their original revisions. The
  [current libraries](../packages/README.md) keep their original names
  in the unified profile.
- Inputs to the plan items: 017 — vectors for the three spellings, `arguments` and the reference; 026 and 030 — the validators PC-1 to PC-12 in V-12; 035 — the reference extraction of section 4.8; 036 — admission under U-FN-11; 037 and 038 — the node lowers to the registered primitive call of the target; 122 — the registration exposes the reference and the scoped models' exact-declaration checks are re-expressed over the canonical row.
- For U123 and U124, regenerate `builtin` before `syscalls`, resolve
  `builtin.syscall` with its `I64` result and check the ADR-059
  `syscall_boundary` rules against the selected pins. Section 5.13
  describes the separate `AbiResult` comparison.

#### Alternatives considered

| Option | Description | Assessment |
|---|---|---|
| ADR-040 digest as the reference | `reference` equals the `primitive_contract_hash` of the baseline, as the float channel's proof fragment uses it | Rejected: the digest embeds the runtime source digest, the language version and the registry digest, so every runtime edit would move the `BodyHash` of every primitive wrapper and with it `ImplHash` and `VersionHash`. This contradicts ADR-040's statement that the registry leaves package hashes unchanged |
| A `syscall` node with number and name as identity | One node per system call, fusing the wrapper and the primitive | Rejected: the number is an argument of the one generic primitive, the name, number and result domain are the wrapper's ADR-059 record, and ADR-034 makes `builtin::syscall` an ordinary interface call; the two-layer model of the baseline stays intact |
| A second encoding or a Protobuf field for primitives | A typed message for primitive calls beside the canonical AST | Rejected by the single-body-encoding principle (5.1) and by the foreign-declaration decision (5.5) |
| `arguments` for every shape | Replace `operand` by a one-element `arguments` | Rejected: it alters the bytes of the single-operand shape, which section 5.10 forbids under the same encoding version |
| Keep failing closed | Leave the wrappers outside the families | Rejected by the owner decision: the root package could not be re-published and AG-3 could not hold |

### 5.12 Record validation rules

The list is the input to plan item 030. Every rule applies on write and on read.

| Rule | Check |
|---|---|
| V-1 | Require exactly the two fields in `manifest.pb` and a byte-identical canonical re-encoding (R-1 of section 8). |
| V-2 | The table set is the closed set of 17 tables (T-1). |
| V-3 | Each frame has a valid magic, lengths within limits and a decompressed size equal to the raw length. |
| V-4 | The record decodes as the table's message. |
| V-5 | Re-encoding the decoded record reproduces the exact bytes (T-6). |
| V-6 | No unknown column; every required column present; permitted types only. |
| V-7 | Every hash column is a Hash (T-4). |
| V-8 | The storage key equals the primary-key columns (T-2). |
| V-9 | The recomputed storage Content Hash equals the header and index value (T-5). |
| V-10 | Keys are strictly ascending and unique; content hashes are unique within a table. |
| V-11 | The embedded encoding versions are supported (T-8). |
| V-12 | The table rules U-IMP, U-FN, U-VER, U-BND, U-SB, U-EXP and U-SV hold, the interface identity re-derives from its declared prototype, name and public contract, and a `primitive_call` satisfies PC-1 to PC-12 of section 5.11. |
| V-13 | Graph admission accepts the result: primary keys, reference closure, target scopes and contract membership (section 7). |

### 5.13 System-call adapters in canonical comparisons

**Scope.** U018 and U124 can compare bodies and derive candidate identities
before importing a package. The [codec](../src/library/canonical_ast/syscall_adapter.rs)
adds one local body variant under section 5.10. It changes no earlier bytes.
[ADR-059](../adr/059-linux-syscall-result-domains.md) already determines the
ordinary bindings and the three unavailable continuations. The primitive
in section 5.11 belongs to the authorized provider (`builtin` here). The comparison preserves the
historical consumer declarations and re-derives the exact call prototype
and interface of the converted `I64` builtin for its provider pin. This
comparison does not admit the adapters, consumer signatures or re-keyed
catalog for publication. The three dedicated continuations stay unbound. A consumer such as `syscalls.read`
calls its public wrapper through an ordinary package reference. Encoding
the consumer as another raw primitive would discard the caller's exact
requirement and violate PC-6. A general rule allowing any `AbiResult`
return would also misclassify `vfork`.

The Linux x86-64 `read` and `write` authoring experiment also projects
the single named tail call from an ordered dependent signature. It
requires `WriteBuffer<count>` for read, `ReadBuffer<count>` for write,
`count: USize` and an `I64` result. The formatted text keeps the operand
names. Its Protobuf companion carries the exact required `PackageCall`.
Decoding reconstructs the logical envelope below and checks the existing
hashes. The candidate checker also validates the selected builtin
implementation beyond its declared prototype. The
[admission check](../src/library/canonical_ast/syscall_adapter.rs)
rejects the dedicated `syscall_adapter` body for publication. The
[published `read` and `write` wrappers](../packages/syscalls/README.md)
use [ordinary scoped ABI calls](../src/library/canonical_ast/scoped_syscall.rs)
with the reviewed ADR-059 contracts.

**Dependent byte-buffer prototypes.** In unified signatures
`ReadBuffer<count>` denotes a shared initialized byte range and
`WriteBuffer<count>` denotes an exclusive writable byte range. A buffer
appears as a direct parameter. Its extent name must resolve to exactly
one parameter in the same prototype, before or after the buffer.
Declarations admit `USize`, `I32` and `U64` extents. The canonical
signature text and `FunctionSignatureHash` distinguish all three types.
Nested buffers and buffer results are invalid. On read and during
authoring, the declaration checker resolves each buffer and its named
extent to parameter positions. It returns the zero-based positions and
access modes for forwarding only when every extent has type `USize`.

At each call, prove that the actual extent is nonnegative, representable
without loss in the indexing domain and no greater than the actual
buffer length in bytes. Prove that `[0, extent)` is initialized and
readable for a shared loan or exclusively writable for a mutable loan.
The current executable path requires `USize`. The decoder checks each
dependent buffer's extent parameter even if a scoped ABI call leaves
that buffer unused. Reject calls with `I32` or `U64` extents until these
proofs can be checked. The calling ABI neither discharges these
obligations nor permits an implicit conversion to `USize`.

Direct forwarding must retain the corresponding buffer, extent and
access mode after mapping each callee position to a caller parameter.
The same exclusive buffer may occupy only one argument of a call.
Repeated forwarding of a shared initialized buffer is permitted.
A computed extent or conversion requires its own evidence.
This signature check does not authorize a memory access or change
FUNCTIONS admission.

**Ordinary dependent-call comparison.** For a synchronous, safe,
monomorphic source with scalar value parameters and result, the
authoring diagnostic can emit `canonical_candidate`, an object with
`ast`, its lowercase SHA-256 `body_hash` and `call_sites`. `ast` is the version 1
ordinary canonical body envelope. The body has `parameters`, scalar
`result` and `statements`. A buffer uses the exact spelling
`ReadBuffer<N>` or `WriteBuffer<N>`. Here `N` is the canonical
decimal representation of a zero-based unsigned 32-bit extent
parameter index. The named source declaration is still used for
FunctionSignatureHash. The positional type is a body parameter type.

Each path has one ordinary `if` with two returning arms, or one
`return` of an ordinary `package_call`. The `if` condition is a Bool
literal or parameter binding. The call contains the usual retained
`reference` and ordered `arguments` of caller parameter bindings.
Its closed `signature` object contains `dependent_parameters` and
scalar `result`. That parameter list uses callee positions.
The caller and each callee have at least one buffer. In this comparison
each buffer must reference a valid `USize` parameter position. Map the
callee's buffer and extent to caller operands and require the exact
caller borrow and access mode. Reject a repeated exclusive loan and
any differing scalar operand type or result. Validate both arms.

The authored projection builds callee parameter types from the retained
signature row. The isolated body decoder checks the shape, scope and
type correspondence. The separate prototype check re-resolves each
reference against the authorized signature rows and compares the
decoded caller and callee types to their exact prototypes. Verification
still needs the selected provider and its proof evidence. The
declared provider VersionHash and authoring site digests remain in the
diagnostic and outside BodyHash. A candidate with this comparison body
is rejected at FUNCTIONS admission until extent, result and frame
evidence can be checked. The Linux x86-64 probe below lowers staged
comparison rows without admitting them for publication.

The call-site array is derived from the decoded body in depth-first,
then-before-else order, including paths with contradictory conditions.
Its positions identify sites within the enclosing BodyHash.

| Call-site field | Type and constraints |
| --- | --- |
| `path_conditions` | Ordered array of `{condition, expected}` objects, one per enclosing branch. Each condition is `{literal: Bool}` or `{parameter: index}` for a zero-based Bool caller parameter. The Boolean `expected` is true for the then arm and false for the else arm. |
| `requirement` | Exact retained `PackageCall` from the call node. |
| `argument_parameters` | Array of zero-based caller parameter indices, in callee argument order. |
| `extent_obligations` | Array of objects ordered by callee buffer position. Their zero-based indices `callee_parameter`, `callee_extent_parameter`, `buffer_parameter` and `extent_parameter` identify the callee and substituted caller operands. `requires` is `initialized_readable_range` or `exclusive_writable_range`. |

The diagnostic checks one-to-one correspondence of these fields to
the authored calls before reporting provider selection. The decoder,
resolved prototype reader and typed traversal supply this correspondence
check. The derived obligations remain pending proof.

**Boolean guard evidence.** The diagnostic records one checked
`canonical_candidate.path_checks` entry per decoded call site in the
same order. The query asks whether the positive conjunction of the
site's guards is satisfiable for arbitrary values of the referenced
Boolean entry parameters. An assignment demonstrates satisfiability
within this fragment. A literal whose value differs from its required
value, or two opposite requirements for the same parameter, demonstrates
unsatisfiability. The local checker replays either witness against the
exact guarded site. The trust boundary is the typed decoder, guard
extraction, canonical encoding and local checker. This diagnostic
records no proof of memory access, outcomes or caller contract
refinement. Both branches still pass the static and dependency checks.

Each entry contains `query_hash` and `witness`. Compute the lowercase
SHA-256 query digest over the domain
`llmlang-dependent-path-satisfiability/v1`, a NUL and the canonical JSON
tuple `[scope, path_conditions]`. Scope is a closed object with
`caller_package`, `body_hash`, `function_signature_hash`,
`provided_contract_hash`, `arch`, `os` and zero-based `call_site`.
The three hash fields are exact digests; the contract hash identifies the
subject without supplying a premise. The profile admits at most 128
guards. Unsupported input or invalid evidence leaves the check unresolved.

| Witness `kind` | Required fields and constraints |
| --- | --- |
| `satisfying_assignment` | `assignments`, an array of `{parameter, value}` objects with one Boolean value per referenced parameter, strictly ordered by zero-based index. Every guard evaluates to its expected value. |
| `contradictory_literal` | `guard`, the zero-based position of a literal guard whose value differs from its expected value. |
| `contradictory_parameter` | `first_guard` and `second_guard`, zero-based positions in strictly increasing order. Both refer to the same Boolean parameter and require opposite values. |

**Conditional extent evidence.** The direct-return fragment performs
no memory operation before reaching its call. The comparison uses the
caller signature to state explicit entry loan premises. An entry loan
requires an initialized readable or an exclusive writable range
`[0, extent)` of the given buffer, where the extent is its parameter's
entry value. A zero extent has an empty range. At the call, substitute
the actual buffer and length operands into the callee extent
requirement. The identity rule checks the same range and access
predicate with the same caller slots against an indexed entry premise.
The checker verifies actual operand positions and checks the
substituted predicate directly. Even for a contradictory path, the
identity rule requires the premise.

| Comparison field | Type and constraints |
| --- | --- |
| `canonical_candidate.entry_loans` | Array derived from the exact caller prototype, strictly ordered by unique zero-based `buffer_parameter`. Each object also has a different zero-based `extent_parameter` and `requires` equal to `initialized_readable_range` or `exclusive_writable_range`. |
| `canonical_candidate.extent_checks` | Array in call-site order. Each element is an array of `{query_hash, entry_loan_index}` objects in that site's extent-obligation order. The index selects a premise from `entry_loans`. |
| `canonical_candidate.entry_separation` | Literal `disjoint_if_writable`. For any two distinct entry loans, their half-open byte ranges are disjoint if at least one requires exclusive writable access. A range of length zero is empty. |
| `canonical_candidate.separation_checks` | Array of objects containing only a lowercase SHA-256 `query_hash`, one per decoded call site in order. |
| `canonical_candidate.named` | Version 1 named text comparison record with UTF-8 `text`, the exact canonical caller signature in `scalar_signature`, and `package_references` as a nonempty array of exact `PackageCall` requirements sorted by unique qualified interface name. Other reference fields are absent. |

The comparison renders each direct return as a qualified tail
expression and each Boolean choice as two blocks using the ordinary
compound formatter. Qualified call names use `::` in text. Parameter
operands retain the names from the exact caller signature. Replay
requires canonical formatting, uses qualified names only to locate
carried requirements, and resolves their exact signatures against the
retained rows. Missing, unused, ambiguous or reordered requirements
fail. Replay rebuilds the Boolean branch and call tree with the original
argument order and requires equality to the decoded semantic body.
The `named` field is evidence in the authoring diagnostic.

A native Linux x86-64 comparison replays the named form against the
comparison link map keyed by exact `PackageCall`. It rechecks the
prototypes and emits the two Boolean arms with operands in the decoded
order. The comparison represents shared and exclusive buffer parameters
as Rust byte slices with matching access and passes the dependent count
separately. Its test bridges check slice length before converting the
selected operands to syscall wrapper words. The offline wrappers and
the restored builtin provide the observation route. Missing links or
a selected prototype with the wrong buffer access refuse before
emission. The comparison calls the same body lowerer as the production
native build using staged comparison rows. The lowerer requires Linux
x86-64, the caller-specific target links and matching prototype and
provided contract identities. It checks the selected target scope,
retains the selected implementation in the resolved call set and uses
the standard implementation symbol. The generated signature represents
the comparison's `USize` count as `u64`. The probe is a bounded
observation and leaves the publication and verification gates in force.

The query for separation is the positive implication from entry loans
and their separation to separation of simultaneously forwarded loans.
Use the canonical tuple `[scope, entry_separation, entry_loans, site,
extent_checks]` under domain
`llmlang-dependent-loan-separation-implication/v1`. The scope includes
the call ordinal. Replay each extent witness, require exactly one per
obligation in order, and reject repeated use of a writable entry loan.
Distinct entry loan indices inherit the explicit separation premise.
Repeated shared entry loans are allowed. A successful replay proves the
implication for the checked call and leaves actual memory separation
at function entry open.

The lowercase SHA-256 query digest covers
`llmlang-dependent-extent-implication/v1`, a NUL and the canonical
JSON tuple `[scope, entry_loans, call_site, extent_index]`. The
`scope` has the same subject fields as the guard query. The
`call_site` entry binds its exact required interface, operands,
path conditions and extent obligations. `extent_index` is the
zero-based ordinal of the conclusion in that entry. The antecedent
includes the declared entry loans and the path conditions. The rule
does not use guard satisfiability or provider assumptions. It leaves
the caller's entry premises open.

The trust boundary includes signature and canonical-body decoding,
validated call-site extraction, query identity and the extent checker.
Actual memory validity, aliasing between distinct entry capabilities,
provider conformance, outcomes and effects still require their own
evidence. This conditional check leaves the FUNCTIONS gate in force.

**Forwarded transfer premises.** The authoring diagnostic projects an
already checked historical ABI premise into the caller's parameter space
for each returning call. The selected provider must have the exact
required interface and prototype. Its public and implementation
contracts must both match the retained required contract before the
diagnostic can attribute a transfer premise. Recompute the selected
contract identities from their complete rule membership. A difference
keeps the selection visible and records a requirement for refinement
evidence. The selected provider supplies the wrapper and primitive
assumption identities. Resolve the wrapper's outgoing calls
from its package and selected dependencies. Require the resulting
compatibility rows, including their keys and verification contexts, to
equal the outgoing rows retained in the provider's own SPG snapshot.
For a byte-count wrapper the resulting premise identifies its one
primitive call. Its buffer must correspond to exactly one forwarded
loan with the same access, and its count must map to that loan's extent.
Match the decoded site's exact requirement, guards, operands and extent
obligations against the source leaf in then-before-else depth-first
order. Use those decoded operands for substitution. Keep the provider
selection visible and mark the premise unavailable if no matching
canonical site is available. Branches retain their own selected providers
and premises.
The source projection also records a path condition for each call. Each
ordered entry identifies a Boolean literal or caller parameter and the
value required to take that arm. All entries must hold to reach the
call. An empty list means the call is unconditional. The source checker
type-checks both arms, including a path with conflicting guards.
Each site has an authored-input identity. Hash the JSON tuple with
domain `llmlang-dependent-forwarding-site/v1`, followed by the origin,
path conditions, retained package requirement, declared provider
VersionHash, operand map and extent obligations. The origin has
`caller_package`, `source_hash`, `function_signature_hash`,
`provided_contract_hash`, `arch` and `os` in that order. Identifiers
are lowercase SHA-256 digests where applicable. Compute `source_hash`
from the JSON tuple containing domain
`llmlang-dependent-forwarding-source/v1` and the exact authored source
string. The diagnostic carries a different identity for corresponding
sites in different branch paths or changed exact source.

The diagnostic records these fields in the provider selection and
assumption:

| Field | Type and constraints |
| --- | --- |
| `transfer.call_site_hash` | Lowercase SHA-256 digest of the authored call origin, guards, requirement, declared version and dependent operands. |
| `transfer.path_conditions` | Ordered array of `{condition, expected}` objects. The condition is `{literal: Bool}` or `{parameter: index}` for a zero-based Boolean parameter. The expected value is Boolean. |
| `provider_selection.provider_imports` | Map from each selected provider import's structural key to its exact VersionHash or `null` when the import carries no pin. The provider's `version_hash` is recorded separately because changing import pins can preserve it. |
| `provider_selection.contract_match` | Object with `status`, `required_contract_hash` and `public_contract_hash`. The hashes are the retained caller requirement and selected public contract. Status is `EXACT` when the selected interface and both provider contract identities match, or `REFINEMENT_REQUIRED` when they differ. The selected implementation contract remains in `provided_contract_hash`. |
| `provider_premise.primitive_call` | Object with four exact digest strings: `callee_impl_hash`, `caller_required_contract_hash`, `obligation_hash` and `verification_context_hash`. Each value comes from the matching retained call-compatibility row, scoped to the selected wrapper and its primitive. |
| `transfer_premise.canonical_site` | Object containing the canonical candidate `body_hash` (lowercase SHA-256) and `call_site` (zero-based ordinal in the decoded body). Present only with an attributed premise. |
| `transfer_premise.substitution_query_hash` | Lowercase SHA-256 digest of the exact positive substitution query. Present only with a checked, conditional transfer premise. |
| `caller_result.count_parameter` | Zero-based caller parameter index of the mapped `USize` extent |
| `caller_result.success_cap` | Unsigned 32-bit cap from the selected provider fact. Success is in the inclusive interval from zero to the smaller of this cap and the mapped extent. |
| `caller_result.errno_range` | Inclusive ordered pair of signed 64-bit endpoints from the selected boundary. The Linux byte-count model uses `[-4095, -1]`. |
| `successful_read_frame` | `null` when no successful-read frame was registered. Otherwise an object containing `kind: preserve_read_suffix` and the zero-based caller `buffer_parameter` and `count_parameter`. On success, every index in `[result, count)` retains its prior byte. |

The substitution checker matches the selected implementation, retained
signature, required and provided contract, and target against the
wrapper identity recovered during ABI premise resolution. This check
also applies when the query digest has been recomputed. It reads the
buffer and count positions from the decoded argument map and checks
that the caller's count and frame use those positions and that the
conclusion preserves the provider's cap and errno interval. Hash the
compact JSON tuple containing
`llmlang-dependent-transfer-substitution/v1` followed by
`scope`, `site`, `provider_selection`, `provider_premise` and
`forwarded`. Here `scope` is the same as for the
extent check, `site` is the decoded call site, and
`provider_selection` contains the selection fields before adding
`transfer_premise`. The `forwarded` object is the transfer premise
before adding `canonical_site` and `substitution_query_hash`.
The binding identifies the selected implementation and its exact
imports, including a changed import pin under a stable VersionHash.
This check trusts the decoded tail call and the selected premises and
leaves provider conformance and caller-contract checking open.

The result domain contains the union of the success and errno intervals.
The read frame applies only to the success interval, including the empty
changed prefix at EOF. The assumption keeps its `ASSUMED` status.
The site digest binds the source diagnostic. The selected provider
evidence is recorded at that site. Caller contract refinement, proof
over the resolved SPG and publication still require separate evidence.

For U124, run the [current package checks](../packages/syscalls/README.md#checks)
on the 14 bound wrappers, the exact builtin requirement and the 341 unbound
declarations. The 358-entry adapter comparison below describes a separate
offline catalog. Development builds do not require reconstructing it.

**Wire shape for comparison.** The envelope contains only
`encoding_version` equal to 1 and `body` with the following required
fields. All objects are closed. Unknown fields, alternate spellings,
missing operands and noncanonical bytes fail the ordinary U-FN-2 codec.

| Field | Type and constraints |
| --- | --- |
| `kind` | Literal `syscall_adapter` |
| `call` | The retained `PackageCall` for `builtin.syscall` |
| `number_operand` | Unsigned 16-bit literal, widened to the first `Usize` argument |
| `words` | Six word conversions in ABI order, followed by no further arguments |
| `transfer` | Tagged control transfer as defined below |

A `PackageCall` contains the strings `package_slot` equal to `builtin` and
`qualified_interface` equal to the exact required name, plus the hashes
`required_interface_hash`, `required_contract_hash` and
`function_signature_hash`. The latter two and the name reproduce the
v2 interface hash. The comparison resolves this prototype against the
provider selected by exact VersionHash and checks its implementation,
contract, scope and registration. The provider selection stays outside
the body. A number is an argument of the one syscall interface.
No per-number primitive or catalog entry enters the AST.

Each word carries `kind`. A nonzero form also carries the unsigned
8-bit `parameter` equal to its zero-based position. Thus an argument
cannot be reordered or repeated. All slots following the last parameter
have the zero form. Bound source names disappear before comparison.

| Word kind | Other required fields and conversion |
| --- | --- |
| `zero` | No fields. Supply zero for an unused slot. |
| `integer` | `source` is one of `i32`, `i64`, `u16`, `u32`, `u64`, `usize`. Preserve the source type and apply its native cast to 64-bit `Usize`. |
| `c_string`, `c_string_array` | Boolean `nullable`. Pass the address of the string or null-terminated array of strings respectively. |
| `pointer` | Booleans `nullable` and `mutable`, and `pointee` from the codec's closed ABI spelling set. The address conversion implies no dereference or layout inference. |
| `buffer` | Boolean `writable` and unsigned 8-bit `length_parameter`. The latter names an integer slot of source `i32`, `u64` or `usize` on either side. The selected boundary may impose stricter constraints such as `Usize` for a byte count. |

| Operand | Transfer kind | Result and availability |
| --- | --- | --- |
| 15 | `restore_signal_context` | `Never`. Requires the additional `on_return` field with the exact `builtin.trap` package reference. Unbound. |
| 58 | `shared_stack_child` | `AbiResult`. Unbound. |
| 335 | `return_probe_trampoline` | `NativeContinuation`. Unbound. |
| Other | `return` | `AbiResult`. An ordinary binding still requires a matching recorded fact. |

The three dedicated shapes require six zero words. The generic adapter
retains its declared fallback and never dispatches these continuations.
No other transfer has an additional field. Only a reviewed adapter with
a corresponding availability model could enable a dedicated continuation.

**Identity and trust.** The historical channel uses the recorded
ADR-059 facts, native conversions and caller pins. The candidate parses
the stored source against the converted provider. Both must produce
the same canonical bytes and BodyHash. U-FN-3 uses the original
signature, provided contract and target scope to derive each candidate
ImplHash. The independent Python check recomputes both identities.

Rebuild each boundary fact with the new wrapper and selected primitive
pins, including the restorer's trap. Empty the historical builtin
translation map. Preserve the outcome, declaration, effects, sources
and ABI assumptions. Recompute the rule and boundary contract hashes
and reconstruct the catalog in memory. The wrapper's provided contract
is separate from this boundary contract. No candidate digest is added
to the trusted list. RF-15 still excludes replay of historical literals.

**Offline selection and linkage.** The comparison exercises the existing
ADR-075 contract request roots for all 358 boundary contracts. A rule
points to its wrapper, so a walk starting from ordinary bindings alone
would lose these facts and the three unbound continuations. The claimed
manifest preserves the contract request texts, 355 ordinary bindings,
two retained provider prototypes and one exact builtin import. Compare
its VersionHash independently of the selected provider version.

Read both the adapter call and the optional on-return trap as package
references. Resolve the 359 sites from the 358 verification roots
against the converted provider. Compare the target-specific obligations
and reverse caller sets for both primitives. The Linux x86-64 compile
test uses only the 355 ordinary bindings. It emits temporary libraries
at O0 and O3 without executing the wrappers. The scalar dependency
checker still rejects these signatures. Replaying a declared assumption
cannot establish a scalar proof.

The unified FUNCTIONS check rejects these bodies on storage, local and
linked graph paths until the exact catalog and the complete dependency
and proof closure are verified. No comparison publishes a package,
qualifies a release migration or authorizes a kernel call.

### 5.14 Additional table codecs and candidate index

The table encodings below supplement the profile's core codec. Sections marked candidate or proposed require explicit profile adoption.

### Typed table records

Table records use explicit Protobuf fields, named messages and closed `oneof` variants. Reject unknown fields and noncanonical records. The table below identifies the structured payloads. A release reader selects the precise wire schema for its registered profile.

| Table | Structured payloads |
| --- | --- |
| `exports` | Required `declaration: CExportDeclaration`. |
| `functions` | Unified records store the versioned canonical text and exact function identities. The foreign declaration is represented in the canonical text. |
| `contracts` | Optional `state_signature: StateSignature` and ordered `review_records: repeated ContractReview`. A state role shape selects a view or an exact structure implementation. |
| `contract_rules` | Optional `predicate: RulePredicate`. Its `oneof` selects a Boolean, expression, state predicate, process case, or conversion check. A state predicate selects a Boolean, signed integer, field observation, negation, or binary expression. |
| `structures` | Required `canonical_declaration: StructureDeclaration`, with named fields, parents, copy policy, and optional contract, cleanup, resource, and variants. |
| `structure_types` | An exact `type_hash` and its pinned `layout_hash`. The declaration supplies logical members. |
| `structure_layouts` | Required `target_abi_profile: TargetAbiProfile` and `layout_descriptor: LayoutDescriptor`, with byte offsets, sizes, alignment, padding, and stride. |
| `constants` | Required `canonical_declaration: ConstantDeclaration` with a literal or enumeration arm. |

`ExportRecord` has the composite primary key `(version_hash, interface_hash)`.
Its required fields are `1 version_hash: string`, `2 interface_hash: string`,
and `3 declaration: CExportDeclaration`. The hashes reference `VERSIONS` and
`INTERFACES`. The declaration has required `1 abi: string` and
`2 symbol: string`, with optional `3 signature: CSignatureDeclaration`.
The [source schema](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/build/library/proto/spg.proto) records the baseline field numbers and message types. Apply the explicit format changes in this ADR when adopting this format.
Reject unsupported profile and edition combinations before reading
any tables. The MCP inspector exposes decoded logical values for unified bodies and version selections.

#### Constant records

The typed Protobuf representation stores one declaration
arm per row. Scalar type identifiers use stable numbers, and integer
literal values use Protobuf integer encodings.

| Message | Protobuf fields |
| --- | --- |
| `ConstantRecord` | `2 constant_hash: string`, `3 name: string`, and `5 canonical_declaration: ConstantDeclaration` are required logically. Fields 1 and 4 and the name `key` are reserved. |
| `ConstantDeclaration` | Required oneof with `1 literal: ConstantLiteral` or `2 enumeration: ConstantEnum`. |
| `ConstantLiteral` | `1 type: ConstantScalar` is required. The value oneof contains `2 bool_value: bool` for `Bool`, `3 signed_value: sint64` for signed integers, or `4 unsigned_value: uint64` for unsigned integers. An explicit zero or false still selects an arm. |
| `ConstantEnum` | `1 copy_forbidden: bool`, where omitted or false means `copyable` and true means `forbidden`. `2 variants: repeated ConstantVariant` preserves declaration order and must contain at least one entry. |
| `ConstantVariant` | Required `1 name: string` and packed `2 payload: repeated ConstantScalar`. An empty payload denotes a unit variant. |

Scalar type IDs are `BOOL=1`, `I8=2`, `I16=3`, `I32=4`, `I64=5`,
`U8=6`, `U16=7`, `U32=8`, and `U64=9`. Type ID 0 is
`CONSTANT_SCALAR_UNSPECIFIED`. A declaration must use an assigned
nonzero ID. Decode to the canonical logical row before
validating the declaration and checking the record Content Hash.
Reject a missing value arm, a value arm incompatible with the scalar type,
or a numeric value outside its declared type. The textual digest encoding
remains 64 lowercase hexadecimal digits.


#### UTF-8 constant encoding

In a future repository profile, extend the typed constant record with
`ConstantScalar.UTF8 = 10` and the literal value oneof arm
`5 utf8_value: string` in `ConstantLiteral`. A UTF-8 literal uses type
`UTF8` and a present `utf8_value`, including for empty text. The UTF-8
identifier is valid for this literal arm. Enum payload types retain
their existing scalar set. All existing field numbers, hash encodings,
and framing rules carry forward. The logical row and its hashes stay
independent of the wire representation.

Assign the new repository profile before enabling the writer. Existing profiles, including v14 and
v15, retain their current meanings and accepted scalar sets. A reader selects the schema from the
repository profile and validates text and literal-arm agreement before
admitting the logical row. This decision does not register an adopting profile. Current writers
continue to use their existing profiles.

#### Fixed scalar array records

Candidate increment under [ADR-021](../adr/021-structures-and-data-layout.md).

Persist the new member as Protobuf `MemberType.fixed_array` oneof tag
6, whose `FixedScalarArray` message has `optional string element = 1`
and `optional uint64 length = 2`. Both fields must be present.
Existing oneof tags 1–5 and their encodings are unchanged. Non-array
records keep their canonical bytes and hash preimages.

#### Verification run records

In an adopting repository profile, add the optional message
`VerificationRunRecord.certificate = 8`, with `string format = 1` and
`bytes payload = 2` inside the certificate message. Use optional string
fields 9, 10 and 11 for `certificate_size_bytes`, `solver_cpu_ns` and
`certificate_cpu_ns`, respectively. Field 6 remains reserved. Existing runs require no backfill. [ADR-029](../adr/029-caller-scoped-verification-obligations.md) governs run admission, certificate selection and reuse.

#### Static variable records

The Protobuf row contains exactly `name`, `struct_impl_hash` and `canonical_initializer`. The physical dump and index use the canonical JSON string `[package,name,ContentHash]` as the record key to retain revisions. Verify the key, decoded row and frame/index digest on read. The revision suffix belongs to the physical key and does not enter the logical hash preimage. [ADR-062](../adr/062-package-private-static-variables.md) specifies the logical row and revision identity.

#### Syscall boundary rule records

The Protobuf `RulePredicate.syscall_boundary` message contains the exact `implementation_hash`, ABI and kernel provenance, and the syscall entry. Admit it as a function contract rule under [ADR-059](../adr/059-linux-syscall-result-domains.md). The contract and provenance policy come from that decision.

#### Scheduling effect rule records

Use Protobuf oneof arm `RulePredicate.scheduling_effects = 7`. Its `SchedulingEffectBound` message has one required logical member, `optional uint32 allowed_mask = 1`. The oneof arm and field presence distinguish an explicit zero bound from malformed data or absence of the rule. [ADR-070](../adr/070-scheduling-effect-contracts.md) defines the rule semantics and native catalog evidence.

#### Proposed contract composition records

This schema requires an adopting profile under [ADR-085](../adr/085-function-contract-composition.md). `StateSignature` and `ContractReview` retain their existing wire definitions.

```protobuf
message ContractRecord {
  reserved 1, 4, 5, 9;
  reserved "key", "profile", "typed_signature";
  optional string contract_hash = 2;
  optional string contract_kind = 3;
  StateSignature state_signature = 6;
  repeated string user_request_texts = 7;
  repeated ContractReview review_records = 8;
  ContractComposition composition = 10;
}

message ContractComposition {
  oneof expression {
    string ref = 1;
    ContractOperands all_of = 2;
    ContractOperands any_of = 3;
  }
}

message ContractOperands {
  repeated ContractComposition items = 1;
}
```

### Historical release reader notes

A supported release uses its registered codec. Older C imports use the schema below. Unified foreign functions use canonical text and an exact import declaration.

`CImportDeclaration` has required `1 abi: string`, `2 symbol: string`,
`3 linkage: string`, and `6 library: string`. Field 4 is reserved.
Optional fields are `5 signature: CSignatureDeclaration` and `7 effect: string`.
The library is a base name selected for the declared ABI and linkage. In
either declaration, the signature contains ordered `1 parameters: repeated CParameterSlot` and required
`2 result: CTypeAliasSlot`. Both slot types contain optional `1 type: string` for the C type alias.
`CParameterSlot` also contains optional `2 name: string`. The alias overrides
the default C type. An explicit parameter name must be a valid C identifier,
and the effective names must be unique. The C header uses the explicit name
or generates `arg_N` from its zero-based position.

#### Candidate fixed-width table index (`index-v1`)

A future repository profile must explicitly select `index-v1` before
using it. Preserve one `<table>.dump` and one `<table>.index.bin` per
table. Choose the codec through the registered repository profile for the manifest edition. Never reinterpret
an existing profile, infer a codec from available files, or fall back to
an alternate index after a validation failure. The persistent structure
uses the following required fields, with no padding or trailer. Integers
are unsigned little-endian. Byte positions are zero-based. The 16-byte
header is followed by exactly `count` 40-byte entries.

| Byte position | Field | Type | Constraint |
| --- | --- | --- | --- |
| 0 | `magic` | 4 bytes | ASCII `LLIX` (hex `4c 4c 49 58`). |
| 4 | `version` | u32 | Exactly 1. |
| 8 | `count` | u64 | Number of frames in this table's dump. Zero for an empty table. |
| `16 + 40 × i` | `content_hash` | 32 bytes | Raw SHA-256 Content Hash of the referenced frame's logical record. Unique key within this table. |
| `48 + 40 × i` | `frame_offset` | u64 | Unique start of the corresponding frame header, measured from the beginning of the companion dump. |

For `0 ≤ i < count`, entries are strictly increasing by unsigned
lexicographic order of the raw hash bytes. Dump frames remain in row
key order, so offsets need not increase in index order. Check that the
file has exactly `16 + 40 × count` bytes using checked arithmetic before
allocation or seek. An empty index contains the 16-byte header alone.
Reject unknown magic or version, arithmetic overflow, truncation,
trailing data, duplicate hashes or offsets, and out-of-order hashes.

The companion dump begins with the eight bytes `4c 4c 53 50 47 0b 0d 0a`.
A frame contains the compressed and uncompressed lengths (two u32
little-endian fields), the raw 32-byte Content Hash, then the independent
LZ4 block. Full validation scans the dump, verifies record boundaries,
lengths, decoding and recomputed hashes, and requires exact equality
with the canonical index regenerated from all frames. Reject missing
or extra entries, offsets other than exact frame starts, out-of-bounds
ranges and mismatched hashes. Explicit recovery can rebuild the index
from a verified dump. Never replace a valid generation with a partial one.

For a validated immutable generation, support binary search by hash
and parallel reads of disjoint entry ranges without materializing the
entire index. A validated cache hit skips the frame read and decode.
On a miss, validate the selected frame bounds and compare the indexed,
stored and recomputed hashes. An isolated lookup does not establish
full dump integrity. An implementation unable to address a valid file
must report a resource limit explicitly and leave the package intact.

Migration validates the source using its own profile, emits the selected
destination encoding in a new generation and checks it before publication.
Re-encoding only an index preserves logical records and semantic hashes.
Retain existing snapshots for replay. A million entries require
40,000,016 bytes, including the header. This is a size calculation.
Processing time, peak memory and Git delta costs require measurement.

## 6. Publication, the write path

The diagram is the proposed publication protocol. It shows the order that keeps `VersionHash` free of self-reference.

```mermaid
sequenceDiagram
    participant A as Authoring, ChangeSet
    participant I as Identity primitives
    participant S as SelectedManifest
    participant T as SPG tables
    participant V as Verification
    participant C as Catalog
    A->>I: canonical body bytes
    I-->>A: BodyHash, ImplHash
    A->>T: FUNCTIONS rows with validated identity
    A->>S: unversioned selection
    S-->>A: canonical projection, VersionHash
    A->>T: VERSIONS row and stamped BINDINGS, STRUCTURE_BINDINGS, EXPORTS
    A->>T: IMPORTS rows with selected versions
    A->>V: frozen candidate and selected bindings
    V-->>T: obligations and runs
    A->>C: compare base and verified inputs
    A->>C: atomic publication
```

*Figure 4. Compute the unversioned selection first. After verification, compare the publication base and all verified inputs before the atomic switch.*

| Step | Action | Basis |
|---|---|---|
| W-1 | Compute both identities from the canonical projection and render the original named AST as canonical text. Store the text in the Protobuf `FUNCTIONS` row. Require the reader to recover the same AST and verify the identities. | A074 |
| W-2 | Stage the other immutable objects under their existing identities. | A020 |
| W-3 | Determine the selected membership: explicitly published objects, bound implementations, the internal dependencies they reach, and lifecycle edges, across all targets. | P019, A075 |
| W-4 | Build the SelectedManifest v1 with unversioned tuples, imports as `(library, type)` and `profile` equal to the manifest's `language_version`. | P020, Owner decision, 2026-12-12 |
| W-5 | Compute `VersionHash` from the canonical projection. | A075 |
| W-6 | Write the `VERSIONS` row with the structured selection, then stamp `version_hash` into `BINDINGS`, `STRUCTURE_BINDINGS` and `EXPORTS`. | A075 |
| W-7 | Write `manifest.pb` with only the edition and registry digest. Write the `IMPORTS` rows with their selected versions. | I-2, A073 |
| W-8 | Freeze the staged semantic inputs and the exact provider selections, verify, and record obligations and runs. | P021 |
| W-9 | Recheck the current state and verified inputs. Atomically install the verified publication at the package's single live directory and register it under the package name. | A075, P021, P022 |

Reimporting identical contents is idempotent. Different canonical
version inputs under one digest are an integrity error. A compatible
change to a pin alone can keep the same `VersionHash`. Use explicit
replacement for different contents. A failed switch leaves the old
publication in place. A successful switch removes superseded committed
copies and staging. Preserve an author's open edits but block a commit
from a superseded base. Reject replay when any consumed input differs.

Step W-3 is implemented for the admitted graph. The
[server](../src/server/publication.rs) selects the entry point, all
function bindings, exports and exact structure bindings across targets,
and every declared static variable. A publication without functions
selects all declared constants. In `2.5.8.1.1` an exact structure binding
or a declared static also preserves all constant roots until a function
binding, export or entry point is selected. Adding a private function
alone leaves that selection unchanged. Each static selects its initializer
and reachable dependencies. Other unbound functions stay unselected.
An imported literal copied into the caller for exact replay enters the
selection through a reached expression. Its copy adds no constant root.
Explicit enum declarations keep their ordinary root status.
With a selected callable root, constants enter through reachable
references. [Startup checks](../src/server/dependency_upgrade/lifecycle.rs)
cover each target selected by a binding, entry point or structure,
including in packages without imports. For storage alone with no
structure bindings, initializer scopes select the targets. Each static
must be available on every selected target.
The [library](../src/library/graph_membership.rs)
follows typed references to a fixed point, including calls, required
contracts, signatures, structures, layouts and contract requests.
For a [private record](../src/server/publication/semantic.rs), add a
root only if no selected path already commits the required layout.
Use `structure_type` when the operation requires the exact type.
For a direct C aggregate, resolve the layout for each selected binding
target (U-BND-3). A `structure_layout` root suffices when no selected
operation requires the type.
Keep provider rows and verification history outside this membership.
Reconstruct the selection from the explicit roots and stamped rows on
import and reject missing members, orphans and mismatched projections.
Lifecycle roles beyond the admitted graph remain open under O-8.

## 7. Admission on import, the read path

The diagram is the proposed admission path of a package directory.

```mermaid
flowchart TD
    D["Package directory"] --> M["Read exactly one manifest strictly"]
    M --> P{"Manifest filename"}
    P -- "manifest.pb" --> U1
    P -- "manifest.json, historical name" --> H["Historical V15, V16 or V17 reader,<br/>unchanged rules"]
    P -- "anything else" --> X0["Reject: unsupported repository profile"]
    U1["Decode UnifiedPackageManifest"] --> U2{"Only fields 2 and 3,<br/>supported edition and<br/>current registry digest?"}
    U2 -- "no" --> X1["Reject: manifest"]
    U2 -- "yes" --> U3["Require the closed set of 17 tables,<br/>each with dump and index"]
    U3 --> U4["Per record: frame, Protobuf decode,<br/>canonical re-encode, key, storage Content Hash"]
    U4 --> U5["Per table: semantic validation,<br/>BodyHash and ImplHash, VersionHash,<br/>stamped rows, static declaration ContentHashes"]
    U5 --> U6["Graph: primary keys, reference closure,<br/>target scopes, contract membership"]
    U6 --> L["Linking and reachability,<br/>plan items 040 and later"]
    L --> G["Admitted unified-profile graph"]
    U3 -- "table missing or extra" --> X2["Reject: table set"]
    U4 -- "any failure" --> X3["Reject: record"]
    U5 -- "any failure" --> X4["Reject: semantic rule"]
    U6 -- "any failure" --> X5["Reject: graph"]
```

*Figure 5. The manifest filename selects the reader. Validate the manifest before opening tables. A failed check rejects the package without retrying another codec.*

| Step | Action | Rule |
|---|---|---|
| A-1 | Parse `manifest.pb` with exactly the two required fields. Reject the former field 1 and any other unknown fields. | R-1 |
| A-2 | Require a supported edition and the current registry digest before reading tables. Recognition alone grants no execution authority. | I-3, I-5 |
| A-3 | Require exactly the 17 tables, each with a dump and an index. | T-1 |
| A-4 | For every record: frame check, decode, canonical re-encode, key equality, storage Content Hash, ascending unique keys. | V-3 to V-11 |
| A-5 | Apply the table rules: import keys and versions; `BodyHash` and `ImplHash` recomputation and target scopes; `VersionHash` recomputation, the manifest-derived edition input and stamped-table equality; local membership; static declaration ContentHashes and name uniqueness. | V-12 |
| A-6 | Build the graph: primary-key uniqueness, rejection of conflicting payloads under one identity, reference resolution of section 4.8, binding scopes against implementation scopes, contract membership, and for a `primitive_call` the reference re-derivation and the operator-authorized provider rule of section 5.11. | V-13 |
| A-7 | Link authorized providers by package name and exact `VersionHash`. Apply edition and registry checks. For replay compare the recorded root, reached dependency edges and native selections against the resolved inputs. | P022, A061 |
| A-8 | Reject the candidate atomically on any failure, leaving the previously committed state unchanged. | A073 |

Two properties hold along the whole path:

- No stage infers the profile from data. The `Graph::from_package` of the baseline derives the profile from the edition and includes `imports` by presence; that behavior remains for historical packages and is not used for unified ones.
- A cache hit cannot bypass validation. The reader validates the manifest before any lookup, and a cached row is validated again under the selected profile, as `load_record` does today.

Target reachability, the dependency-upgrade gate and the resolver are plan items 040 and later. The profile records what they need: exact slots, selected `VersionHash` values, and receipts with the actual build inputs.

## 8. Coexistence with the historical profiles

### 8.1 What stays unchanged

- The names `llmlang.spg.tables.v15`, `llmlang.spg.tables.v16` and `llmlang.spg.tables.v17` and their selection rules of section 2.1.
- Every historical Protobuf message, field number and reserved range in `spg.proto`. The unified messages are additive.
- Every historical identity formula and domain tag, including the server Snapshot ID.
- The container, the storage Content Hash, the index format and the dump ordering.
- Archived bytes and receipts remain immutable. Exercise historical replay for supported release cases and use selected fixtures for codec checks.

### 8.2 How a reader tells the profiles apart

| Manifest and profile | Reader action |
|---|---|
| `manifest.pb` with exactly the supported edition and current registry digest | Unified profile under sections 4 to 7 |
| `manifest.pb` containing the former field 1 | Reject as an unsupported encoding |
| `manifest.json` with `llmlang.spg.tables.v15` or `llmlang.spg.tables.v16`, equal to the edition-derived base name | Historical base profile, unchanged rules |
| `manifest.json` with `llmlang.spg.tables.v17`, with edition `2.5.8.1.1` | Historical V17, unchanged rules |
| Anything else | Rejected as an unsupported repository profile |

| Rule | Statement | Basis |
|---|---|---|
| R-1 | Require exactly one manifest in its registered encoding. In `manifest.pb` require exactly `language_version` and `language_component_registry_digest`. Reject `profile` and `dependencies` even when empty. | I-2, I-3, A073 |
| R-2 | A reader built before the unified profile cannot open a unified package because the historical manifest is absent. It never reaches the unified messages. | baseline behavior |
| R-3 | A unified reader never decodes a historical package with unified messages, including a V17 package whose `imports` table has the same name. | proposed |
| R-4 | The historical presence-based inference stays confined to historical in-memory packages. | plan item 024 |
| R-5 | A historical `imports` table holds `ImportRecord` rows (`import_hash`, `provider`); a unified one holds `UnifiedImportRecord` rows. No reader converts between them implicitly. | A073 |

### 8.3 What the profile changes for new publications only

New publications under the unified profile get new identities: a function published with versioned named text and its semantic BodyHash has an `ImplHash` under `llmlang-implementation/v3`, and a version has a `VersionHash` instead of a label and a `binding_hash`. These identities never replace a historical one in place.

### 8.4 Migration contract

For small format changes during development, use the current toolchain
and the [regeneration checks](../../plan-adr.md#current-named-package-regeneration-016-036-123128-150)
for the ten libraries and ten examples in the `current` selection.
Validate the new identities and discard inapplicable evidence in both
development and release builds.

Apply the migration rules below only to release transitions under [ADR-079](../adr/079-release-only-package-migration.md).

- A historical package is re-published, not reinterpreted: new `FUNCTIONS` rows through the canonical projection, a `VERSIONS` row with its `VersionHash`, stamped tables, `IMPORTS` built from the manifest dependencies and the legacy imports, and a two-field `manifest.pb` (section 2.2).
- Migration emits the mapping from (package, old version, old snapshot) to the package name, new `VersionHash` and import pins. Archived inputs stay immutable, and stale proofs are not reused.
- In a release migration, convert providers before their consumers. Every
  `native_package` import must pin an admitted unified provider of the
  consumer's edition and registry. Reject cross-edition edges (O-10).

## 9. Open boundaries

These entries track outstanding limits and the current treatment of earlier
boundaries. The [implementation plan](../../plan-adr.md) records the
corresponding evidence and remaining acceptance criteria.

| No. | Boundary | Consequence |
|---|---|---|
| O-1 | **AST coverage.** The baseline lacked several sequence, loop, SIMD, assembly and ownership forms. The current [AST specification](canonical-semantic-ast.md) describes the admitted subsets, including SIMD and register assembly. | Reject unsupported forms. Complete frontend, codec and semantic equivalence coverage remains open under AG-2 and AG-3. |
| O-2 | **Edition admission.** The complete family-by-edition matrix remains open. | Apply existing edition checks. The ability to encode a node cannot establish its legality in an edition. |
| O-3 | **Structure family per edition.** Unified storage requires exact declarations, types, bindings and layouts. Conversion of general legacy structures is incomplete. | Refuse legacy families without an exact conversion. Additional editions require the matrix in O-2. |
| O-4 | **Foreign declarations per edition.** Edition `2.5.8.1.1` supports `C` and the restricted `Win64` declarations in U-FN-10. Callbacks retain `C`. Historical import rules retain their original edition restrictions. | Opening other editions requires O-2. |
| O-6 | **Static identity resolved.** Owner decision of 2026-12-25 in section 4.6. | Verify exact revision selection and proof applicability. |
| O-8 | **Publication closure.** The baseline deferred projection and validation. W-3 now computes membership and W-5 computes `VersionHash` across all selected targets. | Validate closure at verification, commit and import. Complete coverage of lifecycle dependencies beyond the current typed graph remains open (items 045, 057 and AG-4). |
| O-9 | **Record size.** A selected manifest or a body larger than 1 MiB is rejected by the unchanged record limit. | A large package may need a limit decision before publication. |
| O-10 | **Cross-edition system packages.** The development bridge has been removed. | Require the same edition and registry at each edge. |
| O-11 | **Verification context.** Section 3.3 distinguishes modular premises, binding evidence and exact verification inputs. | Check applicability per obligation. Coverage for all proof families remains subject to the verification criteria in the plan. |
| O-12 | **Primitive registration as a resolver input.** Section 5.11 defines the required entries per admitted body under PC-4 and PC-5. | Re-derive each reference from the local registration and check the owning contract. Runtime assumptions still require separate verification under ADR-040. |

The semantic-equivalence check of item 018 and completeness of the publication closure in O-8 remain acceptance gates (section 10).

## 10. Acceptance gates

The profile is enabled in the production wire only when every gate holds. A partial subset is not enabled.

| Gate | Must hold | Evidence |
|---|---|---|
| AG-1 | Implement and review the approved O-6 ContentHash rule. Reject field 1 in the stored selection and reconstruct the edition input from the package manifest. Verify that the same edition and selection produce the same `VersionHash`. The unified profile has no whole-package identity. | Recorded decision and conformance evidence |
| AG-2 | Semantic equivalence (item 018): compare unchanged supported programs across frontends package-wide for each edition to be enabled. For pre-release corrections, account for every retired row and verify the current implementation, contracts and dependent graph separately. Preserve rejection evidence without asserting equivalence. | Item 018 criteria met |
| AG-3 | AST family completeness for the initially enabled edition `2.5.8.1.1` (owner decision of 2026-12-12): every row of the AST coverage contract is implemented and admitted for that edition, including the families of O-1. Enabling any further edition requires the edition admission matrix of O-2 and the same completeness for that edition. | Items 005 to 017 criteria met |
| AG-4 | Publication closure: the production membership projection, closure validation and `VersionHash` computation omit no semantically significant object. | Items 019, 020, 045 and 057 criteria met |
| AG-5 | Check V15, V16 and V17 codec vectors. Reject unsupported unified editions and the superseded three-field `manifest.pb`. Require historical builds and migration replay only for supported release cases. | Items 024, 025 and 031 criteria met |
| AG-6 | Record and graph integration: strict validation, save and load, removal of `manifest.dependencies`, indexes and cache, graph, reference extraction, identity validation and the vertical test. | Items 026 to 039 criteria met |
| AG-7 | Reference vectors exist for the function record, the version record and the stamped rows, cross-checked between toolchains. | Item 017 criteria met |
| AG-8 | Every open boundary of section 9 is resolved, or its residual limit is accepted by the owner in writing. | Plan update |
| AG-9 | The RFC, schema, ADR index, glossary and MCP documentation describe the adopted profile in the same change that enables it. | ADR-073 step 4, ADR-074 |

## 11. Inputs to plan items 024–039

The table assigns responsibilities to the plan items. The plan tracks
current completion and test results.

| Item | Supplied here | Implementation responsibility |
|---|---|---|
| 024 | Profile identification by the manifest language version (2.2), rules I-1 to I-6, dispatch rules R-1 to R-5 | Registration in the Toolchain and its tests |
| 025 | `IMPORTS` table and U-IMP-1 to U-IMP-8; the message exists | Wiring the codec into the profile |
| 026 | `FUNCTIONS` table, U-FN-1 to U-FN-11, `SemanticFunctionRecord` | The Protobuf message and validators |
| 027 | The foreign semantic fields and U-FN-10 | Reversible canonical text and validation wiring. Any future convention requires its own admission. |
| 028 | `VERSIONS` table, U-VER-1 to U-VER-10, `SelectedVersionRecord` | The Protobuf message and the stamped-table check |
| 029 | The three stamped tables, `STATIC_VARIABLES` and its message | Foreign-key validators; the Protobuf message for static variables |
| 030 | Rules T-1 to T-8, V-1 to V-13 and PC-1 to PC-12 | Implementation |
| 031 | Table set, container reuse, manifest shape | Save and load integration |
| 032 | Prohibition of `manifest.dependencies` (R-1) | Authoring paths |
| 033 | Storage Content Hash reuse, index behavior, JSON projection of 5.9 | Integration |
| 034 | Object types, primary keys and the relations of 4.8 | Graph implementation |
| 035 | The reference categories of 4.8, including the primitive reference of section 5.11 | The typed-AST traversal |
| 036 | U-FN-2, U-FN-3, U-FN-5 and the admission rules of section 5.11 | Admission wiring |
| 037, 038 | The envelope as the single source of bodies; the `primitive_call` node of section 5.11 as the lowering input for a registered primitive | Compilers and verification |
| 039 | The shape of the worked example of section 12 | Execution |

## 12. Worked example

The following implementation and dependent publication examples predate the named identity amendment. They cannot validate U-FN-3 as amended. The values below come from the Rust primitives of the baseline, called through `encode_body`, `body_hash`, `implementation_hash`, `SemanticFunction::new`, `content_hash`, `Import::encode_record` and `SelectedManifest::version_hash` by a scratch program outside the repository that is not committed. They were reproduced by an independent Python script built on the `canonical` and `identity` functions of section 2.3. The inputs are illustrative dummy hashes. After the owner decision of 2026-12-12 set `SelectedManifest.profile` to the package edition, `version_hash` and the projection byte length were recomputed with the formula of U-VER-2 alone; section 13 records that this recomputation was not re-verified against the Rust primitive. These are not the reference vectors of item 017.

**A portable function.** Signature hash `abababababababababababababababababababababababababababababababab`, provided contract `cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd`, body returning the `i64` literal 42.

| Quantity | Value |
|---|---|
| Logical AST hash projection | `{"body":{"parameters":[],"result":"i64","statements":[{"kind":"return","value":{"kind":"i64","value":42}}]},"encoding_version":1}` |
| `body_hash` | `2c0a7ef6763beb63dfe827c99f26b2b257e5f45a54622321ffd69cca890b1acb` |
| `impl_hash`, portable | `c1565afcaadf2bb3c353cc500849fea78855a68496ae5952b463ab77f68c0bf1` |
| `impl_hash`, scope `x86_64` and `linux`, same `body_hash` | `881cd6a48fe4cf73f7943d0f1880803bf3b8c1c962413dd84cf6a1bbef701459` |
| Experimental AST record Storage Content Hash | `b56608139dea01be156500b98ceb1bfd11a8b1fee6127d038d6c3c0d7970a5a7` |

**A foreign function.** The body of section 5.5 has `body_hash` `d66a25a3d30b7567c4eb5b31b1d5766da2eefa4aa2105406d2720c280f38b0ae`.

**Primitive references.** The table includes the independently derived active Linux syscall reference and the historical reference computed from the archived registration. See section 5.11 for the hash inputs.

| Registration | `schema` | `primitive` | PrimitiveContractHash |
|---|---|---|---|
| active Linux `I64` registration | `llmlang-linux-syscall-i64/v1` | `builtin__syscall` | `sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7` |
| historical registry entry keyed by the `builtin.syscall` wrapper | `llmlang-primitive-contracts/v1` | `builtin__syscall` | `sha256:40df6df1fc736bb80e32fc1830a008e21531450ccf2d072af9528c5f5f37b3f2` |
| registry entry keyed by the `builtin.trap` wrapper | `llmlang-primitive-contracts/v1` | `builtin__trap` | `sha256:aa2fc70fff084b0ba8b30076da91d2a0c5e56452771ca7f77901d129ccadc3d4` |
| scoped model of the thread errno slot | `llmlang-libc-io-primitive/v1` | `builtin__libc_thread_errno_slot` | `sha256:8fbe33171c67a46861cbeef13525a0fdc69352d69715e96267eb771c73ed8536` |
| scoped model of the task errno slot | `llmlang-libc-io-primitive/v1` | `builtin__libc_task_errno_slot` | `sha256:9b253554efa56ebe1d8ad5d52bf516972bf03c91bee08ee0f4fc89aa0e309909` |

The trap and Linux syscall examples below use the active registrations.
The syscall body has BodyHash
`c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd`.
The historical reference must be rejected even when the parameter
types and result match the active syscall.

```json
{"body":{"parameters":[],"result":"Never","statements":[{"kind":"discard","value":{"kind":"primitive_call","reference":"sha256:aa2fc70fff084b0ba8b30076da91d2a0c5e56452771ca7f77901d129ccadc3d4","result":"Unit"}}]},"encoding_version":1}
```

```json
{"body":{"parameters":["usize","usize","usize","usize","usize","usize","usize"],"result":"i64","statements":[{"kind":"return","value":{"arguments":[{"id":0,"kind":"binding"},{"id":1,"kind":"binding"},{"id":2,"kind":"binding"},{"id":3,"kind":"binding"},{"id":4,"kind":"binding"},{"id":5,"kind":"binding"},{"id":6,"kind":"binding"}],"kind":"primitive_call","reference":"sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7","result":"i64"}}]},"encoding_version":1}
```

**An import.** `{"library":"builtin","type":"native_package","version":"1212…"}` with `version` the 64-digit repetition of `12`.

| Quantity | Value |
|---|---|
| Storage key | `builtin:native_package` |
| Storage Content Hash | `a4a5faea1b3254df10de946d1a23cd4f470ae4ffc599a52d59ee39a8ae4a4aca` |
| Protobuf bytes | `0a07 6275696c74696e`, `120e 6e61746976655f7061636b616765`, `1a40` followed by the 64 ASCII digits of `version` |

**A version.** One implementation (the portable function above), one interface `cdcd…`, one binding of that interface on the empty-architecture Linux scope, one structure binding, the import above, one export, two constants, one structure, one static variable, one contract request, and two roots.

| Quantity | Value |
|---|---|
| `version_hash` | `ed246d94dbad89d3ad8a6fcb99de4d9082ed37a425865598225770aeb3446030` |

<details>
<summary>Canonical SelectedManifest v1 projection, 1486 bytes, the version hash input before framing</summary>

```json
{"bindings":[{"arch":"","impl_hash":"c1565afcaadf2bb3c353cc500849fea78855a68496ae5952b463ab77f68c0bf1","interface_hash":"cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd","os":"linux"}],"constants":["1111111111111111111111111111111111111111111111111111111111111111","2222222222222222222222222222222222222222222222222222222222222222"],"contract_requests":[{"contract_hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","user_request_texts":[" two ","one"]}],"exports":[{"declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_f"},"interface_hash":"cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd"}],"implementations":["c1565afcaadf2bb3c353cc500849fea78855a68496ae5952b463ab77f68c0bf1"],"imports":[{"library":"builtin","type":"native_package"}],"interfaces":["cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd"],"profile":"2.5.9.1.1","roots":[{"impl_hash":"c1565afcaadf2bb3c353cc500849fea78855a68496ae5952b463ab77f68c0bf1","kind":"entry_point"},{"kind":"structure_layout","layout_hash":"efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef"}],"static_variables":["4444444444444444444444444444444444444444444444444444444444444444"],"structure_bindings":[{"structure_name":"Pair","target_abi_profile":{"abi":"linux-x86_64-sysv","version":1},"type_hash":"efefefefefefefefefefefefefefefefefefefefefefefefefefefefefefefef"}],"structures":["3333333333333333333333333333333333333333333333333333333333333333"]}
```

</details>

The example shows the properties the profile relies on: the binding carries no `version_hash` in the projection, the import carries no `version`, the constants are sorted although they were supplied in the other order, the roots are sorted by their full record, and `SelectedManifest.profile` equals the package’s `language_version` (owner decision of 2026-12-12, section 2.2).

## 13. Validation performed and not performed

This section records earlier checks at their original revisions. It does not validate the revised storage schema or edited diagrams.

Performed:

- The accepted decisions, the plan sections, both AST design documents and the cited code windows were read at 85fc2742.
- The registry digest computed in section 2.3 equals the value in the ten shipped package manifests.
- The worked values of section 12 were produced by the Rust primitives at 85fc2742 with Rust 1.95.0 and reproduced by the Python script. The `version_hash` and the projection byte length of section 12 were recomputed with the formula of U-VER-2 after the profile decision changed `SelectedManifest.profile`; this recomputation was not re-verified against the Rust primitive.
- The four Mermaid diagrams of the first revisions parsed with Mermaid 11.17.2 before the 2026-12-12 edits; the edited labels of Figures 1 and 5 reuse the same quoted-label syntax as the unchanged labels.
- After the 2026-12-15 edits all five Mermaid diagrams, including the new Figure 3, were parsed and rendered to SVG with Mermaid 12.4.1 through the Mermaid CLI of the local npm cache and a headless Chromium shell. The renders were not inspected visually.
- Section 5.11 was written from the code at 0975fccd: the `primitive_call` node, its validation and its projection in `canonical_ast.rs` (`PrimitiveCall`, `expr_type`, `check_primitive_reference`, the float-IR `primitive` dispatch, `primitive_calls_carry_the_exact_registered_reference`); the registration and assumption identity in `primitive_contracts.rs` and `primitive_contracts.json`; the errno-slot scoped model in `builtin.rs` (module `errno`); the system-call wrapper layer in `syscall_contracts.rs`; the shipped `builtin` package (`functions.json`, `function_signatures.json`, `verification_runs.json`); the migration refusal in `migration.rs` and `migration/tests.rs`; the publication aggregate in `lib.rs` (`ASSUMPTIONS_RECORDED`); the obligation derivation in `obligations.rs`.
- The four PrimitiveContractHash values of section 12 were computed with the Python helpers of section 2.3 from the registry file and the evidence objects read at 0975fccd. The two illustrative bodies of section 12 were written in canonical member order by the same helpers.

Not performed:

- No rendering on GitHub was checked.
- The original baseline did not provide a reference vector for static declarations. The initial assessment of the primitive-call extensions in section 5.11 was a code review at `0975fccd`.
- At `85fc2742` the proposed messages, validators and graph integration were design work. The current conformance implementation uses the [record](../build/library/proto/spg.proto) and [storage](../build/library/proto/storage.proto) schemas, [record validators](../src/library/record.rs) and [graph membership checks](../src/library/graph_membership.rs). The remaining limits are in section 9.
- The server-side framings were inspected only at the cited places.
- The owner decisions recorded in sections 2, 5.2, 5.5, 5.11, 10 and 12 are adopted; the owner has not reviewed the rest of this document.

## Sources

- [ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions](../adr/073-unified-imports-and-foreign-calling-conventions.md)
- [ADR-074 — Canonical AST body identity and advisory duplicate discovery](../adr/074-bodyhash-and-duplicate-discovery.md)
- [ADR-075 — Content-addressed binding versions](../adr/075-content-addressed-binding-versions.md)
- [ADR-062 — Package-private static variables](../adr/062-package-private-static-variables.md)
- [ADR-061 — Select package dependencies by exact binding version](../adr/061-exact-package-dependency-versions.md)
- [ADR-050 — Scope function implementations to build targets](../adr/050-function-target-scopes.md)
- [ADR-020 — Immutable semantic objects and calls pinned by ImplHash](../adr/020-immutable-objects-and-implhash-calls.md)
- [ADR-036 — Canonical platform identifiers](../adr/036-canonical-platform-identifiers.md)
- [ADR-076 — Target profile capability bitset](../adr/076-target-profile-capability-bitset.md)
- [ADR-034 — Prefix built-in function names with `builtin__`](../adr/034-built-in-function-prefix.md)
- [ADR-040 — Record native primitive contracts and trust at the verification boundary](../adr/040-native-primitive-contracts.md)
- [ADR-059 — Record Linux syscall result domains](../adr/059-linux-syscall-result-domains.md)
- [Canonical semantic AST](canonical-semantic-ast.md)
- [Sequences, loops and indexed access](canonical-semantic-ast.md#sequences-loops-and-indexed-access)
- [Implementation plan](../../plan-adr.md), items 018 to 040 and sections 019 to 022
- Code at the baseline: [record.rs](../src/library/record.rs), [spg.rs](../src/library/spg.rs), [graph.rs](../src/library/graph.rs), [language_version.rs](../src/library/language_version.rs), [selected_manifest.rs](../src/library/selected_manifest.rs), [semantic_identity.rs](../src/library/semantic_identity.rs), [canonical_ast.rs](../src/library/canonical_ast.rs), [unified_imports.rs](../src/library/unified_imports.rs), [spg.proto](../build/library/proto/spg.proto), [server lib.rs](../src/server/lib.rs)
- Code of section 5.11 at 0975fccd: [primitive_contracts.rs](../src/server/primitive_contracts.rs), [primitive_contracts.json](../spec/primitive-review/primitive_contracts.json), [syscall_contracts.rs](../src/server/syscall_contracts.rs), [builtin.rs](../src/server/builtin.rs), [obligations.rs](../src/server/obligations.rs), [builtin package](../packages/builtin/README.md)
