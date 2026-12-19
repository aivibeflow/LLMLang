# ADR-075 — Content-addressed binding versions

- **Status** — Accepted
- **Accepted** — 2026-12-10
- **Date** — 2026-12-10
- **Amended** — 2026-12-14 (one active version per package on each server)
- **Related decisions** — [ADR-027](027-scalar-spg-relational-projection.md), [ADR-036](036-canonical-platform-identifiers.md), [ADR-061](061-exact-package-dependency-versions.md), [ADR-073](073-unified-imports-and-foreign-calling-conventions.md), [ADR-074](074-bodyhash-and-duplicate-discovery.md)
- **Amended** — 2026-12-15 (publication, build replay and proof applicability)

## Context

Independently publishing different binding sets under the same manually selected version label creates conflicts. The current VERSIONS row contains version, versionHash (hash of the label), and bindingHash. Current binding hash projections may include versionHash in binding rows (including the bootstrap v4 binding identity fixture), so they cannot simply become the new version hash unchanged.

## Decision

New publications use a content-addressed VersionHash instead of developer-selected version labels. The same canonical selected content produces the same VersionHash; different content produces different hashes subject to collision resistance and canonical-content verification. Package name remains the catalog namespace. New VERSIONS rows need only versionHash as the identity; eliminate redundant version and bindingHash columns in the new profile. Retain the selected manifest or its reconstructible membership information. Human-readable release tags, if provided by external tooling, are not dependency selectors or hash inputs.

Logical formula (domain-separated, versioned canonical serialization, not concatenation of unframed strings):

    VersionHash = Hash(
        sorted selected ImplHashes,
        sorted selected InterfaceHashes,
        sorted function binding tuples excluding versionHash,
        sorted structure binding tuples excluding versionHash,
        sorted import tuples (library, type), excluding IMPORTS.version,
        sorted export tuples excluding versionHash,
        sorted selected ConstantHashes,
        sorted selected StructImplHashes,
        sorted selected StaticVariableHashes,
        sorted contract request tuples (contractHash, canonical userRequestTexts),
        other selected semantic roots not transitively committed by these inputs
    )

Include CONSTANTS via constantHash and STRUCTURES via structImplHash directly. Include STATIC_VARIABLES via staticVariableHash, which identifies the declaration under ADR-062. The precise formula remains open under AG-1. Runtime mutable values are excluded. Include userRequestTexts for every selected contract, associated with its contractHash. This is a separate direct version input, not a change to the behavioral ContractHash; changing request text changes VersionHash even when the behavioral contract and ImplHash remain unchanged. Preserve exact request text; use the existing canonical collection semantics, and do not silently discard or rewrite requests. Review records, verification obligations and runs are excluded. The precise root membership/codec must be enumerated in the implementation specification; do not hash the entire historical catalog or mutable verification history. Include entry/root selection and any semantic profile identity not already committed by these inputs. Hash the complete published selection across targets, not the closure of a particular build.

The current EXPORTS schema has versionHash, interfaceHash and declaration, with primary key (versionHash, interfaceHash). Include each selected export as the canonical tuple (interfaceHash, declaration), preserving every semantically significant declaration field, including native symbol and ABI attributes where present. Exclude only the enclosing versionHash and other derived identity fields. Adding, removing or changing an export changes VersionHash even if all functions and bindings remain unchanged; an export-only change does not change ImplHash. Sort by canonical encoded keys and reject conflicting duplicate export keys.

For function bindings use canonical tuples (interfaceHash, arch, os, implHash); for structure bindings use all semantic selection fields except versionHash, including structure name, target selector and typeHash. Sort by canonical encoded keys, reject conflicting duplicate keys, validate all referenced immutable objects, and use distinct domains or framed fields for each collection. Do not separately hash interface/function rows if their exact validated identities already commit to their content. Select all published implementations and interfaces, including selected internal dependencies, not all historical rows retained in storage. Extra unreachable objects outside the selection do not affect its identity.

In a profile adopting [function descriptions and caller derivations](078-function-descriptions-and-caller-derivations.md), omit the description catalog, links, preferred description references and caller derivations from the VersionHash projection. The optional export description sits outside its semantic declaration. Publish changes to metadata atomically. Preserve the existing rule for selected verbatim user requests.

## Avoid self-reference

Compute the selected manifest before adding versionHash to any binding rows. Exclude the current versionHash, old version label, bindingHash and all version-derived fields from hash inputs. After computing the digest, stamp it into BINDINGS, STRUCTURE_BINDINGS and EXPORTS foreign keys and publish atomically. Reconstruct the same unversioned projection on import and reject mismatches. Local calls must not pin their own enclosing version digest; exact internal references or local binding context provide the necessary identity. IMPORTS retains library, type and version, but only (library, type) enters VersionHash. The selected dependency version is excluded, so dependency resolution does not introduce a recursive version hash dependency. Validate graph cycles under ordinary dependency and initialization rules. Never attempt iterative self-hashing.

## Resolution and independent publication

Each server holds one current publication per exact package name across
all clients, workspaces and targets. A `native_package` row names that
package in `library` and pins its `VersionHash` in `version`. Report
`MissingDependency` for an absent package or a mismatched pin. Reject
conflicting requirements for one name with both paths and pins. Never
search history for an alternative or select by arrival order.

A package name locates the live contents. The `VersionHash` checks
the selected semantic content. The unified profile has no identifier
for the complete package state. Do not introduce a digest, token or
generation number for that purpose. A compatible change confined to
`IMPORTS.version` preserves the importer's `VersionHash`. Verification
history and descriptive metadata can also change independently of it.

### Publication storage and selection

Store the manifest, indexes and table records as Protobuf, including
nested objects such as canonical bodies and selected manifests. Rebuild
each prescribed hash preimage from the validated values. MCP messages
and optional human-readable projections can use JSON. A reader must
be able to reconstruct every stored object without those projections.

A workspace candidate is isolated from ordinary resolution. Compare
canonical version inputs on hash reuse and reject different inputs under
the same digest. Reimporting identical contents is idempotent. Different
contents require explicit replacement, even at the same `VersionHash`.
Check the candidate in place of its predecessor and validate affected
dependencies and evidence. Guard against stale writes independently of
the version. Compare the expected current state and exact verified
inputs again before switching the catalog and the single live directory
atomically. On failure keep the old publication. Complete or roll back
an interrupted switch before serving it. Successful replacement removes
superseded contents from the catalog, closed workspaces, indexes, caches
and staging. An author's open edits remain drafts.

### Replay and proof reuse

Record the build's actual inputs. For each reached package keep its
name, version, relevant import pins and selected bindings. Include the
target, edition, registry, ABI, native artifacts, toolchain and other
inputs consumed by the build. Compare the full recorded selections
against fresh resolution on replay. An absent or different input fails
replay. Preserve original files separately for explicit restoration.

For example, A pins B at V. B changes its pin of C from X to Y. A's
pin still matches. A new build may use B with Y after checking the
affected graph. Replaying a build that used X must fail with Y. A
new verification timestamp alone cannot change the build selection.

A caller proof that uses only the unchanged interface contract remains
valid across a compatible implementation replacement when its other
premises hold. Establish the new body's conformance and contract
refinement separately. Recheck any evidence that relied on the previous
implementation, including direct calls and closed execution claims.

## Migration and validation

The replay example above uses exact inputs in one supported format.
For changes across formats, [ADR-079](079-release-only-package-migration.md) limits migration support to
released versions. Neither a VersionHash nor an archived snapshot
creates a release or a requirement to build a previous development revision.

- Define a new profile and exact canonical test vectors; update VERSIONS, binding foreign keys, import validation, MCP publish APIs, catalog, bootstrap, RFC and ADR index.
- Compute versions from selected content, regenerate version foreign keys and import declarations, migrate selected dependency pins into IMPORTS.version, emit exact mappings from (package, old version, old snapshot) to the package name, new VersionHash, exact import pins and rewritten object keys. Do not silently reinterpret old dependency labels.
- Verify identical independent publications and reordered input rows produce the same hash; different function bodies, public contracts, target bindings, structure selections, import declarations or exports produce different hashes.
- Verify changes to selected constants, structures, static initializers and userRequestTexts alter VersionHash; changes only to review records or runtime static values do not.
- Verify that compatible changes to `IMPORTS.version` alone preserve the importing `VersionHash` but change the resolved build receipts for reached imports. Incompatible changes must fail automatic validation. Retain independent replay inputs for publications sharing a VersionHash. Resolve only the current one and replay the other with its original inputs on a fresh server.
- Check that the live catalog discards superseded contents even at unchanged VersionHash. Reject stale replacements and receipts with mismatched inputs.
- Verify export-only additions, removals and declaration changes alter VersionHash without changing ImplHash; reordering exports does not alter VersionHash. Verify export projection excludes its own enclosing versionHash.
- Verify unrelated historical objects and new proof attempts do not change the digest; verify selected semantic roots are covered.
- Verify no self-reference, exact resolved dependency replay, atomic concurrent publication, collision rejection, supported release replay and cross-target build compatibility.

## Implementation status

The [unified profile](implementation-073-075-unified-profile.md) defines
the selected manifest, wire representation and reconstruction checks.
The conformance server supports publication, replacement and exact input
replay. The static variable identity decision, full lifecycle coverage and
production adoption remain open in the [implementation plan](../../plan-adr.md).
