# ADR-075 — Content-addressed binding versions

- **Status** — Accepted
- **Accepted** — 2026-12-10
- **Date** — 2026-12-10
- **Amended** — 2026-12-14 (one active version per package on each server)
- **Related decisions** — [ADR-027](027-scalar-spg-relational-projection.md), [ADR-036](036-canonical-platform-identifiers.md), [ADR-061](061-exact-package-dependency-versions.md), [ADR-073](073-unified-imports-and-foreign-calling-conventions.md), [ADR-074](074-bodyhash-and-duplicate-discovery.md)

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

Include CONSTANTS via constantHash and STRUCTURES via structImplHash directly. Include STATIC_VARIABLES via staticVariableHash, which under ADR-062 commits to the name, structImplHash, canonicalInitializer, owning package and applicable language profile. Runtime mutable values are excluded. Include userRequestTexts for every selected contract, associated with its contractHash. This is a separate direct version input, not a change to the behavioral ContractHash; changing request text changes VersionHash even when the behavioral contract and ImplHash remain unchanged. Preserve exact request text; use the existing canonical collection semantics, and do not silently discard or rewrite requests. Review records, verification obligations and runs are excluded. The precise root membership/codec must be enumerated in the implementation specification; do not hash the entire historical catalog or mutable verification history. Include entry/root selection and any semantic profile identity not already committed by these inputs. Hash the complete published selection across targets, not the closure of a particular build.

The current EXPORTS schema has versionHash, interfaceHash and declaration, with primary key (versionHash, interfaceHash). Include each selected export as the canonical tuple (interfaceHash, declaration), preserving every semantically significant declaration field, including native symbol and ABI attributes where present. Exclude only the enclosing versionHash and other derived identity fields. Adding, removing or changing an export changes VersionHash even if all functions and bindings remain unchanged; an export-only change does not change ImplHash. Sort by canonical encoded keys and reject conflicting duplicate export keys.

For function bindings use canonical tuples (interfaceHash, arch, os, implHash); for structure bindings use all semantic selection fields except versionHash, including structure name, target selector and typeHash. Sort by canonical encoded keys, reject conflicting duplicate keys, validate all referenced immutable objects, and use distinct domains or framed fields for each collection. Do not separately hash interface/function rows if their exact validated identities already commit to their content. Select all published implementations and interfaces, including selected internal dependencies, not all historical rows retained in storage. Extra unreachable objects outside the selection do not affect its identity.

In a profile adopting [function descriptions and caller derivations](078-function-descriptions-and-caller-derivations.md), omit the description catalog, links, preferred description references and caller derivations from the VersionHash projection. The optional export description sits outside its semantic declaration. Selected metadata can change Snapshot ID, and the existing rule for selected verbatim user requests remains unchanged.

## Avoid self-reference

Compute the selected manifest before adding versionHash to any binding rows. Exclude the current versionHash, old version label, bindingHash, snapshot ID and all version-derived fields from hash inputs. After computing the digest, stamp it into BINDINGS, STRUCTURE_BINDINGS and EXPORTS foreign keys and publish atomically. Reconstruct the same unversioned projection on import and reject mismatches. Local calls must not pin their own enclosing version digest; exact internal references or local binding context provide the necessary identity. IMPORTS retains library, type and version, but only (library, type) enters VersionHash. The selected dependency version is excluded, so dependency resolution does not introduce a recursive version hash dependency. Validate graph cycles under ordinary dependency and initialization rules. Never attempt iterative self-hashing.

## Resolution and independent publication

A `native_package` import stores the exact package name in `library`
and the required provider `VersionHash` in `version`. Every import's
version contributes to Snapshot ID and the exact build and verification
receipts. All import versions are excluded from the importing package's
`VersionHash`. A compatible change to `IMPORTS.version` alone therefore
creates a new immutable snapshot with the same importing `VersionHash`.
Verification history and selected metadata can also change Snapshot ID
without changing the version.

At any instant, an `llmlang-server` instance has at most one active
version and one current immutable snapshot for each exact LLMLang package
name. This applies across clients, workspaces and targets. Resolve a
required name against that state and check the version for exact equality.
An absent package or a mismatched pin gives `MissingDependency`. Reject
conflicting required versions for one name and report both paths and pins.
No choice among historical snapshots occurs. The server needs no separate
dependency-resolution table or lockfile.

Independent publications can coexist in history. A workspace candidate
is isolated from active resolution. Reimport of the exact current snapshot
is idempotent after checking canonical content. Distinct canonical
version inputs under one digest are an integrity error. Distinct snapshots
differing only in excluded fields are valid historical states. Activating
another snapshot, even at unchanged `VersionHash`, requires explicit
replacement. Check the candidate in place of its predecessor, revalidate
affected dependencies and the applicability of evidence, and reject
incompatible or unproved changes. Switch atomically only if the expected
current state and verified inputs still match. A failed or stale attempt
leaves the active state unchanged. Hashes imply no chronological order or
automatic merge.

For example, A pins B at V. B's first snapshot pins C at X and its
replacement pins C at Y. A's pin stays V. After the switch only the
second B snapshot resolves for A, and the changed transitive selection
requires checking the affected graph. For replay, preserve both snapshots,
historical labels, exact pins and migration mappings outside the live
server, for example in Git. To replay the first
build, explicitly restore the recorded inputs under the same uniqueness
rule. Fail if they are unavailable.

### Publication storage and selection

The server keeps one current unified snapshot per package name in its
catalog and materializes it in one live directory. This is the unified
profile’s retention rule for the binding updates described in
[ADR-020](020-immutable-objects-and-implhash-calls.md). Successful
publication or import of a replacement atomically replaces the current
snapshot and removes superseded contents from the catalog, closed
workspaces, indexes, caches and transaction staging area. Open workspaces
with authors' edits are drafts. Snapshot identifiers may remain in
dependency receipts for diagnostics. A receipt alone cannot restore a
superseded snapshot. Each build admits at most one snapshot of each
package name across its dependency closure. Conflicting transitive
selections fail resolution.

## Migration and validation

The replay example above uses exact inputs in one supported format.
For changes across formats, [ADR-079](079-release-only-package-migration.md) limits migration support to
released versions. Neither a VersionHash nor an archived snapshot
creates a release or a requirement to build a previous development revision.

- Define a new profile and exact canonical test vectors; update VERSIONS, binding foreign keys, import validation, MCP publish APIs, catalog, bootstrap, RFC and ADR index.
- Compute versions from selected content, regenerate version foreign keys and import declarations, migrate selected dependency pins into IMPORTS.version, emit exact mappings from (package, old version, old snapshot) to new identities. Do not silently reinterpret old dependency labels.
- Verify identical independent publications and reordered input rows produce the same hash; different function bodies, public contracts, target bindings, structure selections, import declarations or exports produce different hashes.
- Verify changes to selected constants, structures, static initializers and userRequestTexts alter VersionHash; changes only to review records or runtime static values do not.
- Verify that compatible changes to `IMPORTS.version` alone preserve the importing `VersionHash` but change Snapshot ID and resolved build receipts. Incompatible changes must fail automatic validation. Retain independent replay inputs for distinct snapshots sharing a VersionHash, resolve only the current one and replay the other with its original inputs on a fresh server.
- Check that the live catalog discards the superseded snapshot even at unchanged VersionHash. Replay by its ID alone must fail.
- Verify export-only additions, removals and declaration changes alter VersionHash without changing ImplHash; reordering exports does not alter VersionHash. Verify export projection excludes its own enclosing versionHash.
- Verify unrelated historical objects and new proof attempts do not change the digest; verify selected semantic roots are covered.
- Verify no self-reference, exact resolved dependency replay, atomic concurrent publication, collision rejection, supported release replay and cross-target build compatibility.

Accepted architecture; implementation pending. Exact membership representation, full semantic-root inventory, migration codec and implementation tests remain pending.
