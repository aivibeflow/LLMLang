# ADR-061 — Exact package dependencies, foreign imports and publication identity

- **Status** — Accepted design
- **Source decisions** — [ADR-061](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/061-exact-package-dependency-versions.md) · [ADR-073](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/073-unified-imports-and-foreign-calling-conventions.md) · [ADR-075](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/075-content-addressed-binding-versions.md)

## Dependency resolution

### One active version per package on a server

At any instant, an `llmlang-server` instance has at most one active binding
version and one current publication for each exact LLMLang package
name. The rule applies across clients, workspaces and targets on that
server. A single version may contain multiple implementations and target
bindings. A workspace candidate, archived package, or historical snapshot
does not provide an additional active version.

For each required dependency, look up its name and check the pinned
version against the single active version. A missing package or a
different version gives `MissingDependency`, even if the required bodies
exist elsewhere. If two required paths pin different versions of the same
package, reject the conflict and identify both paths and pins. Matching
paths share the same package instance. Never search history for an
alternative, select by import order, or substitute a newer version.



Require the same edition and language component registry digest throughout the selected graph. Matching paths share initialization; confirm it runs once for each relevant package static. Apply the publication and replay rules below to atomic replacement and historical replay.

## Unified imports and foreign declarations

### Decision

#### Unified IMPORTS

Use a flat relational schema without importHash:

| Column | Logical type | Constraint |
| --- | --- | --- |
| library | String | Nonempty logical library or exact LLMLang package name |
| type | Enum | native_package, shared_library_only, shared_library_first, static_library_only, static_library_first |
| version | Optional<String> | Exact selected binding VersionHash for native_package; optional native-library version otherwise |

Primary key: (library, type). A native_package slot is exactly its library name, with no aliases. Native declarations reference the exact (library, type) tuple; this avoids ambiguity if the same name is used with different policies. No platform selector is stored in IMPORTS. The version column records the selected dependency version, but is not part of the import key, caller implementation identity, or importing package VersionHash (ADR-061). For native_package a selected version is required in a publication; an unresolved workspace may omit it only until selection. For native libraries version remains optional and constrains provider resolution when present.

| type | Both forms available | Shared only available | Static only available | Neither available |
| --- | --- | --- | --- | --- |
| shared_library_only | Shared | Shared | Error | Error |
| shared_library_first | Shared | Shared | Static | Error |
| static_library_only | Static | Error | Static | Error |
| static_library_first | Static | Shared | Static | Error |

Availability means target-compatible and eligible under mandatory ABI and provider constraints. Resolve deterministically within each eligible class. The first policies permit fallback only when no eligible preferred-form candidate exists during resolution; only policies never fall back. Do not retry with another linkage form after contract verification or mandatory post-selection validation fails. System libraries require no separate type. Record selected artifact identity, actual linkage and provenance in the build receipt and verification context.

Example stdlib imports:

```json
[
  {"library":"builtin","type":"native_package","version":"<builtin VersionHash>"},
  {"library":"syscalls","type":"native_package","version":"<syscalls VersionHash>"},
  {"library":"darwin_io","type":"native_package","version":"<darwin_io VersionHash>"}
]
```

Example darwin_io import:

```json
{"library":"System","type":"shared_library_only"}
```

Declare every package dependency in `IMPORTS` and omit `dependencies`
from the unified manifest. Store complete import rows, including selected
versions, in Protobuf. The JSON examples above show logical values for
authoring and inspection. Updating only `IMPORTS.version` preserves the
importing package's VersionHash. Preserve exact historical pins for
supported replay.

#### Package call references and resolution

Preserve qualified source paths, e.g. syscalls::write and darwin_io::write. The package component is the exact package name, not an alias. Resolve the import in the caller's own publication. External calls retain the required interface/contract identity and signature; a stable qualified interface name identifies the candidate in a newly selected provider version. Do not require the provider's interface revision hash to remain identical when its public contract changes compatibly. The exact required interface revision remains immutable, and the resolved candidate revision and ImplHash are recorded separately. Direct ImplHash pins remain exact under ADR-020; do not silently substitute by name.

A `native_package` import checks an exact version against the server's
only active version of that LLMLang package. At any time, each
`llmlang-server` instance has at most one active version and one current
publication for an exact package name, shared across clients, workspaces
and targets. Read the required pin from the caller's publication. Look up
the name and require equality with `IMPORTS.version`. A missing package
or mismatched pin gives `MissingDependency`. If required paths disagree
on the pin, reject the conflict with both paths and versions. Matching
paths share one package instance. Never search history, use
an implicit latest version, or load a second active version to satisfy
a different caller. These checks follow the reachability rules below.
The four foreign-library linkage policies retain their own selection
rules.

A direct call instead pins the exact named implementation under
[ADR-020](020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery). Replacing that pin,
even with a differently named implementation sharing the same BodyHash,
changes both caller hashes and requires rechecking dependent callers.

Update `IMPORTS.version` through an atomic workspace change. A compatible
change to the dependency version alone preserves the importing package's
`VersionHash` and the caller's `ImplHash`. Rebuild and revalidate affected
graphs. For replay, record the selected package name, version, import pins,
interface revision, contract and concrete implementation in the build
and verification receipts.

Resolve dotted package names and nested namespace paths unambiguously; reject ambiguous source paths rather than guessing. The precise parser representation and canonical projection must be specified during implementation. Internal calls and language intrinsics do not imply an external package import.

The unified `INTERFACES` schema identifies the public prototype explicitly:

| Column | Type | Constraints |
|---|---|---|
| `interface_hash` | Hash | Required primary key. Recompute from the qualified name, public contract hash and function signature hash. |
| `name` | Text | Required qualified interface name. |
| `public_contract_hash` | Hash | Required foreign key to a function contract in `CONTRACTS`. |
| `function_signature_hash` | Hash | Required foreign key to the canonical function prototype in `FUNCTION_SIGNATURES`. |

A hash is 64 lowercase hexadecimal SHA-256 digits. The interface preimage is canonical JSON with `name`, `public_contract_hash`, and `function_signature_hash`, framed as the domain `llmlang-server-interface-v2` followed by a zero byte and the JSON. When loading a dependency, compare the selected interface's prototype with the exact public prototype pinned by the caller. A missing interface or prototype, or a mismatch, rejects the resolution. Contracts contain behavior rules. Historical interface codecs and identities retain their original meaning.

#### Shared prototypes and target-specific structures

An interface can use `StructureByName<pkg.Record>` to select a structure
through its qualified name. Its signature hashes the name descriptor
`{"structure_name":"pkg.Record"}` in place of an exact declaration.
An existing `{"struct_impl_hash":"…"}` stays pinned. Parameter order, names,
wrappers, modes and all other signature data participate in both comparisons.

1. Keep one public prototype and interface revision across the target
   bindings. Retain that prototype and the required contract at each
   package call. Direct calls continue to pin exact implementations.
2. For each binding with a name reference, determine its target ABI profile.
   Use the exact selected publication of the structure owner. The primary key
   in `STRUCTURE_BINDINGS` is `(version_hash, structure_name, target_abi_profile)`.
   Its `type_hash` references a structure type, which references a layout by
   `layout_hash`. The layout pins the declaration by `struct_impl_hash`.
   Require the declared name, ABI and ABI version to match the lookup.
   Pre-stamp validation uses the corresponding selected tuples for this
   publication. Reject missing, ambiguous, unsupported and conflicting choices.
3. Resolve each occurrence at its original type position. Require the resulting
   concrete prototype to equal the selected implementation signature exactly.
   Check all uses in the caller, including nested records, ownership, effects
   and cleanup, with the same selection. Distinct platforms can use different
   fields under one name. Recheck the public contract and the concrete ABI
   on each platform. A matching name or byte size proves neither.
4. Record the target and selected declaration, type, layout, interface and
   implementation in the dependency closure. Bind affected proofs and builds
   to the exact selection and applicable assumptions. A replacement can keep
   the same public prototype while changing the concrete type. Re-resolve
   and recheck every affected use before accepting that replacement.

#### Mandatory verify and workspace.commit dependency-upgrade gate

Whenever `IMPORTS.version` changes or a provider replacement changes
the resolved dependency graph, both verify and workspace.commit MUST
perform the same compatibility validation on the candidate workspace
graph. This includes changes to transitive selections when a direct
provider's `VersionHash` stays the same. Validate a staged replacement
in place of its predecessor, with one state per package in the candidate.
A workspace candidate is invisible to ordinary resolution. Before
publication, compare the expected current state and the verified inputs
again. Reject a stale replacement. Each verification and build must use
one consistent set of resolved inputs throughout. Publish the verified
replacement atomically.

Verify must report the resulting proof obligations and failures without
publishing the candidate. `workspace.commit` must enforce the same checks
before committing or publishing. It may rely on a previous successful
verify only if the complete verified inputs and exact resolved context
are unchanged and the evidence remains applicable.

For each affected call site across all supported target bindings of the importing package, resolve the candidate interface and implementation from the proposed dependency version. Check signature, type/layout and effect compatibility. Establish that the new public interface contract satisfies the caller's exact required contract, not merely that the new implementation satisfies its own contract or that the new and old interface hashes match. In a simple pre/post model, prove RequiredPre implies NewPublicPre and RequiredPre AND NewPublicPost implies RequiredPost, with the appropriate input, old/new state, outcome and effect quantification. Separately establish the selected implementation's conformance to its provided contract and refinement of the new public interface contract. Reuse applicable evidence only. A changed interface revision may be accepted if all caller-specific obligations hold. Do not silently replace or weaken caller requirements; explicit caller requirement changes remain separate semantic edits subject to normal verification.

Compute the affected closure from the changed import, including internal callers, callbacks, type/contract references and transitively affected proof dependencies. Do not restrict the full workspace gate to the currently selected host or build target. Recheck affected obligations or establish applicability of existing evidence to the exact candidate resolution. Preserve direct ImplHash pins. Record the exact provider package, version, transitive pins, interface revision, implementation, target, required contract and verification assumptions so that commit admits precisely the verified selection. Scoped verification, if supported, must not claim full-workspace success or bypass this gate.

A caller proof that depends only on the unchanged public contract
remains valid after a compatible implementation replacement when its
other premises hold. Check the new implementation against that contract.
Evidence for a direct pin or for the previously resolved execution must
still match the exact inputs it consumed. A reusable caller proof alone
cannot authorize a different binding or a replay with changed inputs.

If an interface is missing, compatibility is disproved, a required proof is absent/inconclusive/unsupported, or verification fails, verify must report failure and workspace.commit must reject the candidate atomically without changing the active publication. Return actionable diagnostics identifying the changed import, previous and candidate versions, selections, affected caller and call site, target, required and candidate contract identities, and failed obligations. Preserve the workspace for correction and the previous publication unchanged. Both operations must use the same compatibility rules and proof acceptance policy.

#### Reachability and target selection

[ADR-076](076-target-profile-capability-bitset.md) separates a source-emission request (`arch = ""`) from its independently pinned execution target and ABI. Resolve and verify exact imports and native providers for the eventual artifact separately; do not make a native architecture row eligible for source selection by treating the empty request architecture as a wildcard. Include the same target-reachable providers, initialization, callbacks and cleanup in any applicable `only_features` closure. Feature admission neither permits a missing import nor grants access to a native resource.

Select BINDINGS and structure bindings using the existing target rules before following their implementation dependencies. Starting at the requested roots (entry points or exported build roots, required initialization, cleanup and verification roots), traverse selected functions, types, constants, contracts, layouts, foreign declarations, callbacks and all required semantic/proof dependencies to a fixed point. Include indirect call targets conservatively according to the existing callable model. Do not equate reachability with optimizer dead-code elimination.

Resolve a native_package row only when required by this closure; resolve the four native-library policy types only for reachable foreign declarations. Foreign declarations reference a native-library import by (library, type), never a native_package row. Reject missing reachable imports, missing compatible selected providers, incompatible editions, ambiguous slots, unavailable target bindings and incompatible contracts. Preserve ADR-061 edition compatibility and authorization rules; retain exact selected versions in IMPORTS but exclude them from the importing VersionHash in the new profile. A declared but unused package need not be present for a target build. Publication validates the full declared import set and all supported target roots; it must not claim support for an unverified target. Static initializers and destructors must be included according to their lifecycle semantics; a dependency needed only for initialization cannot be silently omitted. Define cycle diagnostics and initialization order consistently with existing graph rules.

PR #1066 example (actual names, shortened implementation hashes):

| Interface | Linux x86_64 | macOS aarch64 |
| --- | --- | --- |
| stdlib.io.open | 3ee9d60d… → syscalls::openat | cc0f94e2… → darwin_io::open |
| stdlib.io.read | b128be45… → syscalls::read | c17397ab… → darwin_io::read |
| stdlib.io.write | 76aa5e88… → syscalls::write | 5ae4ba06… → darwin_io::write |

These are principal calls, not exhaustive dependency lists. In the motivating historical fixture Linux selects syscalls@39; macOS selects darwin_io@0.3.0 and its native System provider. Both can require builtin@0.4.32. These historical labels illustrate the selections now represented by IMPORTS.version; new native_package selections use the provider VersionHash. The opposite backend is not required merely because it exists in the same stdlib snapshot.

#### Calling convention belongs to the foreign declaration

Do not store abi or callingConvention in IMPORTS. Require callingConvention on every foreign function declaration; include it in canonical implementation identity.

```json
{"canonicalBody":{"foreign":{"library":"System","type":"shared_library_only","symbol":"write","callingConvention":"C"}}}
```

`C` means the target's default C calling convention. Define precise
semantics for each additional convention. The
[unified profile](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/unified-spg-profile.md#43-functions) specifies
the supported conventions and restrictions by edition.
Reject unsupported or incompatible conventions without fallback.
Different symbols in the same library can use different conventions.
Function pointers and callbacks crossing the native boundary must retain
compatible convention information in their ABI/type representation.

Compute the concrete Function ABI Contract during build from the full target profile, calling convention, exact signature and target-selected layouts. Account for argument/result passing, alignment, data model, variadic rules where supported, and ABI attributes; do not treat OS and architecture alone as a sufficient ABI specification. The logical library name resolves to a target-compatible provider through deterministic toolchain configuration; no silent host substitution. Identical library names do not prove ABI or behavioral compatibility. Record the resolved provider identity, ABI, symbol and relevant assumptions in build receipts and verification evidence. Foreign implementation claims remain external assumptions unless established by applicable evidence.

Express each external ABI guarantee used by a source proof in the contract
of the corresponding function declared in the LLMLang package. Keep OS
and architecture specifics out of universal built-in semantics. For the
declared scope, treat the guarantee as an explicit `ASSUMED` axiom after
checking the callee's preconditions at the call site. Carry the exact
assumption into the proof result. This conditional proof leaves the
external implementation unproved. Derive the concrete Function ABI
Contract at build time and retain all separate provider and execution
checks.

Version the classification formula per target in each Function ABI Contract. For `macos-aarch64-c` formula 2, `variadic_after` splits the named signature prefix from the anonymous arguments. Apply the ordinary Darwin register and spill rules to the prefix. Put each admitted, explicitly promoted anonymous scalar or pointer in an eight-byte, eight-aligned slot after the named argument spills, even when registers are free. Record each anonymous slot's offset from the outgoing argument area and its size separately from the argument's own size and alignment. Linux x86-64 System V keeps formula 1. Historical receipts retain their recorded data. Active builds compare the resolved ABI contract with the expected receipt and reject a stale formula or placement.

A checked LLMLang callable contract does not supply or change a native callback's ABI, calling convention, or capture lifetime. Resolve the signature and contract references through the pinned closure, and validate any foreign adaptation at its own boundary. See [the checked callback source syntax](077-checked-callback-contract-syntax.md).

### Migration and implementation plan

Apply [ADR-079](079-release-only-package-migration.md) to these steps. Only release-to-release transitions
require supported migration. Agents adapt active development packages to
the current format for small unambiguous changes.

1. Introduce a new SPG profile and canonical flat import encoding, including Protobuf table dumps and indexes, optional JSON projections and exact build receipts. Keep the readers needed for supported release inputs.
2. Convert manifest dependency pairs into native_package imports; migrate exact historical pins to IMPORTS.version using the old-to-new version mapping and retain historical replay metadata. Convert legacy native imports to static_library_only or shared_library_only according to proven linkage; resolve legacy system_library records using the target SDK and provider metadata, rejecting ambiguous mappings. Do not introduce fallback during migration unless explicitly requested as a new import policy. Update foreign declarations to explicit callingConvention only when the legacy ABI mapping is proven lossless for its target; reject ambiguous mappings. Recompute affected hashes, references, obligations and receipts. Keep archived inputs immutable and emit identity mapping. Do not reuse stale proofs.
3. Update Toolchain, MCP authoring, package publication, catalog validation and bootstrap readers/builders; preserve expected-revision and atomic ChangeSet validation. Replace manifest dependency mutation with package-scoped import operations or compatibility adapters.
4. Implement and test target-reachable dependency closure and deterministic ABI resolution across supported targets.

### Acceptance tests

- Round-trip all five import types, with the version column and without importHash; reject duplicate import keys, missing selected package versions in publications, unknown types, invalid foreign import types, missing conventions and unresolved/ambiguous paths. Verify that system-provided static and shared libraries need no separate import type.
- Exercise every cell of the native linkage selection matrix, target/provider eligibility, deterministic selection among candidates, and rejection of fallback after post-selection verification failure. Confirm that receipts record actual linkage and artifact identity, import declaration tuples distinguish policies, and choosing a permitted alternative alone preserves foreign declaration identity.
- Build the same stdlib consumer for Linux x86_64 and macOS aarch64; each build succeeds with the opposite backend absent and fails with its own required backend absent. Verify native System linkage only on the macOS path in this fixture.
- Exercise open, read, write, close, cleanup and error handling; include type/contract-only imports and initialization roots.
- Verify transitive closure, cycles, callbacks, automatic compatibility validation on selected version changes, exact input replay and deterministic dumps.
- For A importing B, replace B's selected C while B retains its VersionHash. Verify A against the new resolved graph and reject a stale commit prepared against the earlier selection of C. Keep old inputs outside the live catalog. Check a diamond with two incompatible pins to C and require the same conflict in either traversal order.
- Test verify and workspace.commit against the same candidate dependency upgrade: compatible changed interface accepted, strengthened precondition or weakened caller-required guarantee rejected, missing interface and inconclusive proof rejected, and an incompatible non-host target rejected. Verify is non-publishing; failed commit leaves the prior publication unchanged. Change the candidate or resolved dependency after successful verify and require revalidation before commit. Test reuse of unchanged applicable evidence and consistent diagnostics.
- Change a resolved dependency version without changing semantic references; confirm the import row and affected resolution receipt change while importing VersionHash and caller identity remain unchanged. Automatically revalidate affected compatibility and evidence; reject incompatible rebinding. Test compatible changed interface revisions, not just identical hashes.
- Use two foreign symbols with different supported conventions in one library import; check target ABI lowering and reject unsupported conventions. Cross-build rather than use host ABI.
- Migrate released inputs and verify scoped replay, hash mapping, rollback, MCP transport and bootstrap regression suites.

### Implementation status

The [unified profile](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/unified-spg-profile.md) specifies
the import rows and target walk. The conformance server checks publication,
replay and selected ABI cases. Production adoption still requires the
remaining convention, cross-target and migration evidence in the
[implementation plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-adr.md).

## Content-addressed versions and replay

### Decision

New publications use a content-addressed VersionHash instead of developer-selected version labels. The same canonical selected content produces the same VersionHash; different content produces different hashes subject to collision resistance and canonical-content verification. Package name remains the catalog namespace. New VERSIONS rows need only versionHash as the identity; eliminate redundant version and bindingHash columns in the new profile. Retain the selected manifest or its reconstructible membership information. Human-readable release tags, if provided by external tooling, are not dependency selectors or hash inputs.

Hash the versioned, domain-separated canonical projection of the selected manifest.

    VersionHash = Hash(
        profile = language_version,
        sorted selected ImplHashes,
        sorted selected InterfaceHashes,
        sorted function binding tuples excluding versionHash,
        sorted structure binding tuples excluding versionHash,
        sorted import tuples (library, type), excluding IMPORTS.version,
        sorted export tuples excluding versionHash,
        sorted selected ConstantHashes,
        sorted selected StructImplHashes,
        sorted selected (name, ContentHash) pairs,
        sorted contract request tuples (contractHash, canonical userRequestTexts),
        sorted tagged semantic roots
    )

The `SelectedManifest.profile` field commits directly to the package’s language edition.
The registry digest has no separate field in this projection. It enters
`FunctionSignatureHash` together with the edition and signature text.
Consequently a change to the registry can affect `VersionHash` through
selected `ImplHash` and `InterfaceHash` values.

Each explicit root pairs a role with an exact local identity. The roles
are entry point, structure type, structure layout, constant and contract
request. An entry point selects one implementation. Preserve the role
even if another selected object already references the same identity.

Under [ADR-020](020-immutable-objects-and-implhash-calls.md#canonical-bodies-and-duplicate-discovery), selecting a
renamed implementation changes VersionHash even when its BodyHash is
unchanged. Include the new exact ImplHash in every affected selected
tuple. Propagate direct pin edits through callers before stamping the
selection. Merely storing an unselected variant leaves VersionHash intact.
The manifest needs no separate copy of the named text.

Include CONSTANTS via constantHash and STRUCTURES via structImplHash
directly. Include STATIC_VARIABLES via exact local name and generic
record ContentHash pairs under ADR-062. Exclude runtime mutable values,
review records, verification obligations and runs.

Associate each selected contract’s exact userRequestTexts with its
contractHash. Preserve the canonical set of texts verbatim. Editing
that set changes VersionHash even when the behavioral ContractHash and
ImplHash remain unchanged.

Hash the complete published selection across all targets. A particular
build can reach only part of that selection. The historical catalog
and mutable verification history remain outside the projection.

The current EXPORTS schema has versionHash, interfaceHash and declaration, with primary key (versionHash, interfaceHash). Include each selected export as the canonical tuple (interfaceHash, declaration), preserving every semantically significant declaration field, including native symbol and ABI attributes where present. Exclude only the enclosing versionHash and other derived identity fields. Adding, removing or changing an export changes VersionHash even if all functions and bindings remain unchanged; an export-only change does not change ImplHash. Sort by canonical encoded keys and reject conflicting duplicate export keys.

For function bindings use canonical tuples (interfaceHash, arch, os, implHash); for structure bindings use all semantic selection fields except versionHash, including structure name, target selector and typeHash. Sort by canonical encoded keys, reject conflicting duplicate keys, validate all referenced immutable objects, and use distinct domains or framed fields for each collection. Do not separately hash interface/function rows if their exact validated identities already commit to their content. Select all published implementations and interfaces, including selected internal dependencies, not all historical rows retained in storage. Extra unreachable objects outside the selection do not affect its identity.

In a profile adopting [function descriptions and caller derivations](078-function-descriptions-and-caller-derivations.md), omit the description catalog, links, preferred description references and caller derivations from the VersionHash projection. The optional export description sits outside its semantic declaration. Publish changes to metadata atomically. Preserve the existing rule for selected verbatim user requests.

### Avoid self-reference

Compute the selected manifest before adding versionHash to any binding rows. Exclude the current versionHash, old version label, bindingHash and all version-derived fields from hash inputs. After computing the digest, stamp it into BINDINGS, STRUCTURE_BINDINGS and EXPORTS foreign keys and publish atomically. Reconstruct the same unversioned projection on import and reject mismatches. Local calls must not pin their own enclosing version digest; exact internal references or local binding context provide the necessary identity. IMPORTS retains library, type and version, but only (library, type) enters VersionHash. The selected dependency version is excluded, so dependency resolution does not introduce a recursive version hash dependency. Validate graph cycles under ordinary dependency and initialization rules. Never attempt iterative self-hashing.

### Resolution and independent publication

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

#### Profile identification and reconstruction

The unified [package manifest](014-git-semantic-merge.md#unified-storage-format)
identifies the profile by `language_version` alone. Require a supported
edition and a recognized registry digest before reading the tables.
Recognition alone does not enable execution.

Derive `SelectedManifest.profile` from the package’s `language_version`
and reject a stored selection that disagrees. The canonical projection
keeps this value. Removing the duplicate from the package manifest
preserves `VersionHash` for an identical selection.

A published unified package has one `VERSIONS` row for the current
selection. Recompute its `VersionHash` and resolve each selected local
identity. Removing the version stamp from all function bindings,
structure bindings and exports must reproduce the corresponding
manifest collections exactly. Require the same equality for import
keys after removing the provider pins. Validate the pins separately.
Reject any mismatch before publishing.

#### Publication storage and selection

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

#### Replay and proof reuse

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

### Migration and validation

The replay example above uses exact inputs in one supported format.
[ADR-079](079-release-only-package-migration.md) limits support for
[migration across formats](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/package-migration.md) to released
versions. Neither a VersionHash nor an archived snapshot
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

### Implementation status

The unified profile specifies the [package manifest](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/unified-spg-profile.md#52-container-and-metadata),
[version row and reconstruction checks](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/unified-spg-profile.md#44-versions)
and [selected manifest encoding](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/draft/spec/unified-spg-profile.md#56-versions-wire-and-the-selectedmanifest-v1-projection).
The conformance server supports publication, replacement and exact input
replay. Full lifecycle coverage and
production adoption remain open in the [implementation plan](https://github.com/aivibeflow/LLMLang-neuroslope/blob/fa48200a20f0bf6462a2052d66670275467b5ea9/plan-adr.md).
