# ADR-075 — Content-addressed binding versions

- **Status** — Proposed (draft PR #1067)
- **Date** — 2026-12-10
- **Related decisions** — [ADR-027](027-scalar-spg-relational-projection.md), [ADR-036](036-canonical-platform-identifiers.md), [ADR-061](061-exact-package-dependency-versions.md), [ADR-073](073-unified-imports-and-foreign-calling-conventions.md), [ADR-074](074-bodyhash-and-duplicate-discovery.md)

## Context

Independently publishing different binding sets under the same manually selected version label creates conflicts. The current VERSIONS row contains version, versionHash (hash of the label), and bindingHash. Current binding hash projections may include versionHash in binding rows (including the bootstrap v4 binding identity fixture), so they cannot simply become the new version hash unchanged.

## Proposed decision

New publications use a content-addressed VersionHash instead of developer-selected version labels. The same canonical selected content produces the same VersionHash; different content produces different hashes subject to collision resistance and canonical-content verification. Package name remains the catalog namespace. New VERSIONS rows need only versionHash as the identity; eliminate redundant version and bindingHash columns in the new profile. Retain the selected manifest or its reconstructible membership information. Human-readable release tags, if provided by external tooling, are not dependency selectors or hash inputs.

Logical formula (domain-separated, versioned canonical serialization, not concatenation of unframed strings):

    VersionHash = Hash(
        sorted selected ImplHashes,
        sorted selected InterfaceHashes,
        sorted function binding tuples excluding versionHash,
        sorted structure binding tuples excluding versionHash,
        sorted ImportHashes,
        sorted export tuples excluding versionHash,
        other selected semantic roots not transitively committed by these inputs
    )

The user's core proposal is implementation, interface and binding content identity. EXPORTS are explicitly included by decision. The additional structure/import/semantic-root coverage is a proposed correctness requirement for review: existing structure bindings and ADR-073 snapshot-scoped imports can alter behavior without changing a function ImplHash. Include exported constants, static state, entry/root selection and other build-relevant publication selections wherever not already committed by the listed inputs. The precise root membership/codec must be enumerated in the implementation specification; do not hash the entire historical catalog or mutable verification history. Language/semantic encoding compatibility must be enforced; include any semantic profile identity not already committed by the inputs. Hash the complete published selection across targets, not the closure of a particular build.

The current EXPORTS schema has versionHash, interfaceHash and declaration, with primary key (versionHash, interfaceHash). Include each selected export as the canonical tuple (interfaceHash, declaration), preserving every semantically significant declaration field, including native symbol and ABI attributes where present. Exclude only the enclosing versionHash and other derived identity fields. Adding, removing or changing an export changes VersionHash even if all functions and bindings remain unchanged; an export-only change does not change ImplHash. Sort by canonical encoded keys and reject conflicting duplicate export keys.

For function bindings use canonical tuples (interfaceHash, arch, os, implHash); for structure bindings use all semantic selection fields except versionHash, including structure name, target selector and typeHash. Sort by canonical encoded keys, reject conflicting duplicate keys, validate all referenced immutable objects, and use distinct domains or framed fields for each collection. Do not separately hash interface/function rows if their exact validated identities already commit to their content. Select all published implementations and interfaces, including selected internal dependencies, not all historical rows retained in storage. Extra unreachable objects outside the selection do not affect its identity.

## Avoid self-reference

Compute the selected manifest before adding versionHash to any binding rows. Exclude the current versionHash, old version label, bindingHash, snapshot ID and all version-derived fields from hash inputs. After computing the digest, stamp it into BINDINGS, STRUCTURE_BINDINGS and EXPORTS foreign keys and publish atomically. Reconstruct the same unversioned projection on import and reject mismatches. Local calls must not pin their own enclosing version digest; exact internal references or local binding context provide the necessary identity. External package imports pin already published dependency version hashes. Reject cyclic content-addressed package version dependencies unless a separate nonrecursive group identity scheme is specified; never attempt iterative self-hashing.

## Resolution and independent publication

ADR-073 native_package imports retain library as the exact package name and version as the exact VersionHash encoded in the canonical digest representation for the new profile. No aliases, ranges, latest fallback or arbitrary numeric version labels. Existing historical labels are handled only by historical profiles or explicit migration mappings. A dependency upgrade changes the selected import identity and therefore the containing version even when callers retain their ImplHash. Build target selection and verification receipts remain separate. Snapshot identity may change with verification history or other nonsemantic state without changing the binding version. Identical re-publication is idempotent after checking canonical selected content. Same digest with distinct canonical content is a hard collision/integrity error. Independent different selections coexist without version-label conflict; content hashes do not impose chronological ordering or automatically merge divergent code.

## Migration and validation

- Define a new profile and exact canonical test vectors; update VERSIONS, binding foreign keys, import validation, MCP publish APIs, catalog, bootstrap, RFC and ADR index.
- Compute versions from selected content, process dependencies before dependents, regenerate foreign keys/import identities, preserve historical snapshots and emit mappings from (package, old version, old snapshot) to new identities. Do not silently reinterpret old dependency labels.
- Verify identical independent publications and reordered input rows produce the same hash; different function bodies, public contracts, target bindings, structure selections, import pins or exports produce different hashes.
- Verify export-only additions, removals and declaration changes alter VersionHash without changing ImplHash; reordering exports does not alter VersionHash. Verify export projection excludes its own enclosing versionHash.
- Verify unrelated historical objects and new proof attempts do not change the digest; verify selected semantic roots are covered.
- Verify no self-reference, exact dependency lookup, atomic concurrent publication, collision rejection, legacy replay and cross-target build compatibility.

Documentation-only proposal. Exact membership representation, full semantic-root inventory, migration codec and implementation tests remain pending.
