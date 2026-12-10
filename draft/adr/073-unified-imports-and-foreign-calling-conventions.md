# ADR-073 — Unified imports, target-reachable package dependencies and foreign calling conventions

- **Status** — Proposed (draft PR; design agreed in discussion, repository review pending)
- **Date** — 2026-12-10
- **Scope** — SPG imports, dependency resolution, foreign declarations, ABI lowering and migration
- **Related decisions** — [ADR-019](019-bidirectional-native-library-abi.md), [ADR-020](020-immutable-objects-and-implhash-calls.md), [ADR-035](035-platform-specific-bindings.md), [ADR-061](061-exact-package-dependency-versions.md)
- **Motivating example** — [PR #1066](https://github.com/aivibeflow/LLMLang/pull/1066), unified stdlib 0.9.42 for Linux and macOS.

## Context

The manifest currently pins package dependencies independently of the existing IMPORTS table, which identifies native providers. A multi-target stdlib declares both syscalls and darwin_io even when only one backend is needed. Native imports currently contain a concrete ABI, although calling conventions are properties of callable declarations and one library can expose multiple conventions.

## Decision proposed for repository review

### Unified IMPORTS

Replace the nested provider object with a flat relational schema:

| Column | Logical type | Constraint |
| --- | --- | --- |
| importHash | Hash | Primary key |
| library | String | Nonempty logical library or exact LLMLang package name |
| type | Enum | native_package, shared_library_only, shared_library_first, static_library_only, static_library_first |
| version | Optional<String> | Required for native_package; optional otherwise |

The type determines how the import is resolved. native_package denotes a LLMLang package; the other four values express the native linkage selection policy.

| type | Both forms available | Shared only available | Static only available | Neither available |
| --- | --- | --- | --- | --- |
| shared_library_only | Shared | Shared | Error | Error |
| shared_library_first | Shared | Shared | Static | Error |
| static_library_only | Static | Error | Static | Error |
| static_library_first | Static | Shared | Static | Error |

Availability means a candidate satisfies the target profile, version constraint, ABI and other mandatory eligibility requirements. Resolve deterministically within each eligible linkage class. The first policies permit fallback only when no eligible preferred-form candidate exists during resolution; the only policies never fall back. Do not retry with the alternative linkage form after a selected provider fails contract verification or another mandatory post-selection validation. Ambiguous candidate selection must fail unless resolved by explicit deterministic toolchain rules. Record the selected artifact and actual linkage in the build receipt and verification context. The importHash commits to the requested policy, not the selected linkage; selection alone does not change the foreign declaration's ImplHash. System-provided libraries are not a separate type: they can be static or shared. The target toolchain configuration selects the appropriate SDK/system or third-party artifact deterministically. A declared native-library version, when present, constrains resolution; neither name nor version alone establishes binary identity. Record the resolved artifact identity and provenance in the build context.

For native_package, library is the exact package name and is itself the import slot. There are no aliases, no separate slot field and no platform selector on import rows. Within a selected package snapshot, at most one native_package row may have a given library value. Its version is the exact binding version, retaining ADR-061's rules, including historical opaque labels and no fallback. Remove manifest dependencies in the new profile. Compute importHash from the canonical tuple (library, type, version), using a versioned encoding and one canonical representation of an absent version; preserve old profiles and their identities.

Example stdlib imports (symbolic hashes, not valid serialized digests):

```json
[
  {"importHash":"H1","library":"builtin","type":"native_package","version":"0.4.32"},
  {"importHash":"H2","library":"syscalls","type":"native_package","version":"39"},
  {"importHash":"H3","library":"darwin_io","type":"native_package","version":"0.3.0"}
]
```

Example darwin_io import (version absent):

```json
{"importHash":"H4","library":"System","type":"shared_library_only"}
```

A snapshot commits to the complete import set; editing an import creates a new immutable row and snapshot, never mutates an old row. Deterministic serialization is mandatory. A catalog may retain historical rows, but lookup must be scoped to the selected snapshot, not the entire catalog.

### Package call references and resolution

Preserve qualified source paths, e.g. syscalls::write and darwin_io::write. The package component is the exact package name, not an alias. Resolve against the caller's own snapshot. A semantic external interface call retains the package name, exact interface identity, arguments and caller-required contract. Example conceptual projection (not a new source grammar):

```json
{"call":{"packageName":"syscalls","interfaceHash":"<exact interface hash>"}}
```

Do not include the package importHash or binding version in the canonical caller solely to select a version. Record the selected importHash, exact package version/snapshot, interface revision, contract and concrete implementation in the resolved build/verification context. Direct ImplHash pins remain exact under ADR-020; do not silently substitute by name. An import upgrade alone need not change caller ImplHash if its canonical body and hash-relevant dependencies are unchanged; revalidate affected bindings and evidence. A changed interface or hash-relevant dependency follows ADR-020.

Resolve dotted package names and nested namespace paths unambiguously; reject ambiguous source paths rather than guessing. The precise parser representation and canonical projection must be specified during implementation. Internal calls and language intrinsics do not imply an external package import.

### Reachability and target selection

Select BINDINGS and structure bindings using the existing target rules before following their implementation dependencies. Starting at the requested roots (entry points or exported build roots, required initialization, cleanup and verification roots), traverse selected functions, types, constants, contracts, layouts, foreign declarations, callbacks and all required semantic/proof dependencies to a fixed point. Include indirect call targets conservatively according to the existing callable model. Do not equate reachability with optimizer dead-code elimination.

Resolve a native_package row only when required by this closure; resolve the four native-library policy types only for reachable foreign declarations. Foreign declarations must reference one of these four types by importHash, never a native_package row. Reject missing reachable imports, missing exact versions, incompatible editions, ambiguous slots, unavailable target bindings and incompatible contracts. Preserve ADR-061 edition compatibility and authorization rules. A declared but unused package need not be present for a target build. Publication validates the full declared import set and all supported target roots; it must not claim support for an unverified target. Static initializers and destructors must be included according to their lifecycle semantics; a dependency needed only for initialization cannot be silently omitted. Define cycle diagnostics and initialization order consistently with existing graph rules.

PR #1066 example (actual names, shortened implementation hashes):

| Interface | Linux x86_64 | macOS aarch64 |
| --- | --- | --- |
| stdlib.io.open | 3ee9d60d… → syscalls::openat | cc0f94e2… → darwin_io::open |
| stdlib.io.read | b128be45… → syscalls::read | c17397ab… → darwin_io::read |
| stdlib.io.write | 76aa5e88… → syscalls::write | 5ae4ba06… → darwin_io::write |

These are principal calls, not exhaustive dependency lists. Linux selects syscalls@39; macOS selects darwin_io@0.3.0 and its native System provider. Both can require builtin@0.4.32. The opposite backend is not required merely because it exists in the same stdlib snapshot.

### Calling convention belongs to the foreign declaration

Do not store abi or callingConvention in IMPORTS. Require callingConvention on every foreign function declaration; include it in canonical implementation identity.

```json
{"canonicalBody":{"foreign":{"importHash":"H4","symbol":"write","callingConvention":"C"}}}
```

C means the target's default C calling convention. Other explicitly supported conventions may be added with precise semantics; unsupported or incompatible conventions must fail rather than fall back. The initial supported set beyond C is not decided by this ADR. Different symbols in the same library can use different conventions. Function pointers and callbacks crossing the native boundary must retain compatible convention information in their ABI/type representation.

Compute the concrete Function ABI Contract during build from the full target profile, calling convention, exact signature and target-selected layouts. Account for argument/result passing, alignment, data model, variadic rules where supported, and ABI attributes; do not treat OS and architecture alone as a sufficient ABI specification. The logical library name resolves to a target-compatible provider through deterministic toolchain configuration; no silent host substitution. Identical library names do not prove ABI or behavioral compatibility. Record the resolved provider identity, ABI, symbol and relevant assumptions in build receipts and verification evidence. Foreign implementation claims remain external assumptions unless established by applicable evidence.

## Migration and implementation plan

1. Introduce a new SPG profile and canonical flat import encoding, including protobuf/table dumps, JSON projections, indexes and snapshot hashing. Preserve historical readers.
2. Convert manifest dependency pairs into native_package imports. Convert legacy native imports to static_library_only or shared_library_only according to proven linkage; resolve legacy system_library records using the target SDK and provider metadata, rejecting ambiguous mappings. Do not introduce fallback during migration unless explicitly requested as a new import policy. Update foreign declarations to explicit callingConvention only when the legacy ABI mapping is proven lossless for its target; reject ambiguous mappings. Recompute affected hashes, references, snapshots, obligations and receipts. Keep archived inputs immutable and emit identity mapping. Do not reuse stale proofs.
3. Update Toolchain, MCP authoring, package publication, catalog validation and bootstrap readers/builders; preserve expected-revision and atomic ChangeSet validation. Replace manifest dependency mutation with snapshot-scoped import operations or compatibility adapters.
4. Regenerate shipped packages and fixtures after PR #1066 or adapt to its final merged version. Update RFC, schema, glossary, ADR index and affected ADRs; document profile migration and rollback.
5. Implement and test target-reachable dependency closure and deterministic ABI resolution across supported targets.

## Acceptance tests

- Round-trip all five import types, including absent native-library versions; reject duplicate native_package slots, missing package versions, unknown types, invalid foreign import types, missing conventions and unresolved/ambiguous paths. Verify that system-provided static and shared libraries need no separate import type.
- Exercise every cell of the native linkage selection matrix, version/target eligibility, deterministic selection among candidates, and rejection of fallback after post-selection verification failure. Confirm that receipts record actual linkage and artifact identity, import hashes distinguish policies, and choosing a permitted alternative alone preserves foreign declaration identity.
- Build the same stdlib consumer for Linux x86_64 and macOS aarch64; each build succeeds with the opposite backend absent and fails with its own required backend absent. Verify native System linkage only on the macOS path in this fixture.
- Exercise open, read, write, close, cleanup and error handling; include type/contract-only imports and initialization roots.
- Verify transitive closure, cycles, callbacks, exact version enforcement, immutable snapshot replay and deterministic dumps.
- Change a dependency version without changing semantic references; confirm snapshot/receipt changes, preserve caller identity where allowed and revalidate evidence. Reject incompatible rebinding.
- Use two foreign symbols with different supported conventions in one library import; check target ABI lowering and reject unsupported conventions. Cross-build rather than use host ABI.
- Migrate old profiles and verify historical replay, hash mapping, rollback, MCP transport and bootstrap regression suites.

## Scope of this draft

This is a documentation-only proposal. No schema, production package, implementation or generated fixture has been modified. Implementation details, supported convention registry and canonical qualified-path grammar require follow-up specification and validation before implementation acceptance.
