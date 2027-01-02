# ADR-015 — Toolchain Server and semantic package authoring

- **Status** — Accepted design
- **Source decisions** — [ADR-015](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/015-toolchain-server-semantic-api.md) · [ADR-031](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/031-llmlang-server-mcp-package-authoring.md)

## Decision

1. **Introduce a transport-neutral Toolchain API.** Domain operations and error semantics are independent of MCP, JSON-RPC, CLI, IDE, or CI transports.
2. **Provide MCP as an adapter.** MCP Tools expose bounded semantic actions; Resources expose read-only semantic views and reports; Prompts are optional task templates. MCP session/connection identity is not durable workspace identity.
3. **Make structured semantic changes the normal agent authoring path.** Mutations use typed operation envelopes, explicit target identities, expected Content Hash preconditions, provenance, and idempotency keys. Raw text import remains an interoperability path and must pass through parsing, semantic diff, validation, and conflict checks.
4. **Use explicit Workspace and Change Set handles.** A Workspace is an isolated working view rooted at an immutable base snapshot. A Change Set groups proposed operations and evidence. Neither may mutate an accepted snapshot in place.
5. **Publish immutable snapshots.** Acceptance creates a new immutable semantic snapshot only after required validation, verification, and policy checks. Semantic acceptance is distinct from filesystem export, Git commit, and push.
6. **Use optimistic concurrency by default.** Mutations compare expected object/workspace hashes. Stale writes and conflicting changes fail explicitly; last-writer-wins is prohibited for semantic entities.
7. **Keep Git-visible repository inputs sufficient for reconstruction.** In line with ADR-014, local SPG databases, workflow stores, indexes, and caches are derived/reconstructible. No external database becomes the sole authoritative source of accepted program meaning.
8. **Separate logical storage responsibilities.** Immutable semantic objects, mutable workspace/change records, evidence/audit records, indexes, and disposable caches have distinct contracts even if they initially share one physical database.
9. **Start as a modular monolith.** Do not introduce a distributed server or remote shared database until measured requirements justify the operational complexity.
10. **Synchronize deterministically.** Import constructs a candidate graph and validates it before publication. Export serializes an exact snapshot canonically, detects external edits, and publishes a consistent file generation. Neither direction silently overwrites concurrent changes.
11. **Enforce authority outside the model.** Authentication, per-operation authorization, review policy, acceptance, commit, and publication are enforced by the Toolchain and policy layer, not by model-generated claims.

## Workspace and package authoring

### Decision

`llmlang-server` shall expose a transport-neutral Toolchain API for package authoring and an MCP adapter for that API. The first profile shall support scalar `Bool` and `I64`, typed functions, local bindings, branching, checked arithmetic, explicit error outcomes, and acyclic direct calls. It shall support packages that export callable interfaces and executable packages that select an entry point supported by the target profile. A package can contain private implementations referenced by exact call pins.

A **workspace** is an isolated working state based on an empty package or an existing publication. Its revision changes when a mutation succeeds. A **Change Set** groups typed semantic edits applied to one workspace revision. A package has a name. A **binding version** names a published selection of interfaces, implementations, and entry points within that package. Each function binding selects an exact provider by implementation hash. Binding version and language version are independent. The manifest holds the exact `language_version`. In the label-based MVP its `dependencies` object maps each package name to one exact published binding version string. The unified import profile uses the exact provider `VersionHash` in `IMPORTS.version`.

An `llmlang-server` instance has at most one active version and one current unified publication per exact package name across all clients, workspaces and targets. Resolve each required name against that state and reject a missing or mismatched version. The legacy profile preserves its own addressing for inspection and supported replay. Keep superseded unified inputs outside the live catalog. Neither history nor a workspace candidate provides another active provider. To replay a historical build, restore its exact inputs under the same rule.

#### MCP interface

The MCP adapter shall expose the following tools. Tool discovery shall provide input and output schemas. Successful calls shall return structured JSON. Graph references shall use identifiers with an explicit scope, and read-only Resources shall expose the corresponding views and reports. A durable workspace handle shall remain usable by an authorized caller after reconnecting. Server-side authorization shall cover each operation and the workspace, publication, or destination it acts on.

Use `package_name` to select a current unified publication. A legacy
`snapshot_id` selects historical packages only. For unified packages,
commit and import report the package name, computed `version_hash`,
and `imports` map of exact slot keys to selected versions or null.
An import replacing different live contents requires `expected_current`
with the previous `version_hash` and complete `imports` map. Replaying a
build checks the original root and resolved inputs, including transitive
dependencies. The name alone always addresses the current publication.

A unified `build_package` result includes `build_inputs`. For full
replay the caller supplies it as `expected_build_inputs` with the
original request. Before compilation compare the root, dependencies,
selected package, interface and implementation bindings, native
resolutions, language and registry, target, compiler version, runtime
and build options and generated source digest. Keep the individual
version, import, dependency and native selection checks available.

| Tool | Required input | Required result or effect |
|---|---|---|
| `create_package` | Package name, exact language version, and supported semantic profile | Open an empty draft and return the workspace handle, package scope and initial revision. |
| `import_package` | Package location and applicable dependency resolution context | Validate the manifest, table dumps, indexes, semantic references, and declared pins. Return the package scope and selected version. A compatibility response may list retained versions for inspection. Only the current version can satisfy dependencies. |
| `open_workspace` | Package scope | Return an isolated workspace handle, package scope and initial revision. |
| `inspect_workspace` | Workspace handle | Return its state, revision, manifest, dependencies, exports, entry points, and Resource references for object and diagnostic views. |
| `apply_change_set` | Workspace handle, expected revision, idempotency key, and typed operations | Return the new revision, final identities for newly created objects, and affected dependent functions. Validate the resulting candidate and apply all operations atomically only if validation succeeds. |
| Read-only target-profile discovery | Visible unified publication with expected version and imports, plus a source member or composite selector | Return configured declarations, configuration identity and completeness diagnostics using the [profile schema](076-target-profile-capability-bitset.md#read-only-source-profile-discovery). Compilation remains `Unsupported`. |
| `verify_workspace` | Workspace handle and expected revision, optional forced scope and optional Boolean `skip_update` (default false) | Preview by default. For a forced scope, execute applicable checks anew and update current package verification outcomes unless skipped. Return a revision-bound report for body conformance, public contract refinement, and call compatibility. Include exact obligation identities, outcomes, and evidence references. |
| `commit_workspace` | Workspace handle and expected revision | Run the same verification as `verify_workspace` on that exact revision and enforce the configured review and verification policy. After the required checks pass, write the package to its configured destination and publish the verified selection. Return the package scope, selected version, and package location only after both succeed. |
| `build_package` | Published package scope and a supported target profile | Build the exact selected program and return an artifact reference and diagnostics. |

Object views shall support lookup by scoped ID and navigation of direct references and dependents. Diagnostic views shall identify the publication or workspace revision, affected object or operation, and the location within that object when available. Tool failures shall have stable, machine-readable codes for malformed inputs, unsupported profiles, missing references or dependencies, stale revisions, conflicts, validation or verification failures, policy denial, and I/O failures.

A forced scope identifies the requested obligations on the exact revision.
Reject stale or unresolved selections. No reused verdict or certificate
counts as a fresh check. By default, atomically record completed outcomes
for the matching package under write authorization, retaining historical
attempts. With `skip_update = true`, return the same report without changing
package statuses or evidence. Fail closed on cancellation, error or missing
support. Neither mode publishes workspace edits or replaces commit verification.
See [verification history](029-caller-scoped-verification-obligations.md#scoped-mandatory-fresh-verification).
Advertise both modes and the separate discovery operation before use.

#### Change Set requirements

| Operation family | Required behavior |
|---|---|
| Package selection | Set or clear an executable entry point, and add, replace or remove an exact import. Derive VersionHash from the validated selection under ADR-061. |
| Contracts | Create a contract or a new revision with typed preconditions, postconditions, declared errors, and applicable error guards. |
| Implementations | Create a function with a typed signature, canonical body, and provided contract. Editing produces a new immutable implementation with a server-computed `ImplHash`. |
| Interfaces and exports | Create a named interface with a public contract. Add, replace, or remove a version-selected binding to an exact implementation. A changed declaration produces a new interface revision. |
| Calls | Specify an exact callee implementation and a required contract in each resolved call. Changing the selected implementation or public interface requires an explicit call edit to change existing pins. |
| Removal | Remove a selection or an object from the candidate package when no retained reference requires it. Return the remaining references on conflict. Removal leaves the current publication intact until commit. |

Mutations shall require the expected workspace revision and, for edits to existing objects or selections, the expected Content Hash or current binding identity. Additions shall have an explicit absence precondition where they occupy a unique key. A batch may refer to new objects through identifiers scoped to that request. The server shall resolve these references and compute canonical identities before validating the candidate. Every application attempt shall check types, references, call pins, dependencies, exports, and entry points for the complete candidate before advancing the revision. It shall reject unresolved or cyclic identity dependencies, stale preconditions, and invalid candidate references without advancing the workspace revision.

The server shall record the principal and operation provenance. The same idempotency key and request in the same workspace shall return the stored result on retry. Reusing the key with a different request shall return a conflict. An accepted package name and binding version pair identifies an immutable selection. A different selection requires a different binding version within the package. In a content-addressed profile the Toolchain computes the binding version. A change to an excluded field such as the version of an imported dependency requires atomic replacement while preserving the binding version.

#### Verification, persistence, and export

The verifier shall check the body against its provided contract, the provided contract against the public contract at each selected export, and the exact callee's provided contract against the contract required at each call. Evidence applies to its exact obligations, assumptions, profile, and object identities. A standalone `verify_workspace` call provides an early report. `commit_workspace` shall invoke verification as part of the commit even if the caller already requested a report. Before publishing a replacement, it shall check that the workspace is still at the verified revision and that the previous active state and resolved inputs still match the validated baseline. The candidate replaces the prior state atomically. A stale revision, insufficient evidence, a required obligation that is unchecked, failed, or unsupported, or a policy denial leaves the accepted catalog unchanged. The workspace commit is a semantic operation. Git commit and push are outside the MVP authoring tools.

A successful commit requires verification for the workspace profile. Durable workspace revisions, accepted publications, and their idempotency results persist across restart. Every successful `commit_workspace` shall write the exact verified selection to the configured package directory using the persistence library. The directory shall contain a manifest and one Protobuf/LZ4 dump and Content Hash index per table, including empty tables. Unified commits write only binary files, including `manifest.pb`, `package.pb` and a `<table>.index.pb` per table. The inspector and optional library exports provide readable views. The persistence library defaults to binary output. Import shall reproduce exact pins and semantic identities.

The server shall stage the package before publication and reject a destination changed since its baseline was established. A failed commit shall leave the previous package and accepted catalog intact. Following interruption the server shall recover to a consistent package and catalog before serving either as committed. The portable directory produced by the commit can be imported by another server and tracked in Git directly.

The sequence below shows the publication path for a profile with source-backed authoring and commit-time verification. A workspace revision fixes the candidate. Check the resolved build inputs separately.

```mermaid
sequenceDiagram
    participant A as MCP client
    participant S as llmlang-server
    participant P as Package directory
    A->>S: create_package
    S-->>A: workspace ID and revision
    A->>S: apply_change_set
    A->>S: commit_workspace
    S->>S: Verify the exact revision and enforce policy
    S->>P: Stage binary dumps, indexes and package metadata
    S-->>A: package scope, selected version and location
    A->>S: build_package
    Note over A,S: Start a fresh server process
    A->>S: import_package
    S->>P: Read and validate package
    S-->>A: validated package scope and selected version
    A->>S: open_workspace
```

In an adopting profile, [function descriptions and caller derivations](078-function-descriptions-and-caller-derivations.md) are publication-scoped authoring metadata subject to Change Set validation and visibility checks. Agents use advertised operations only; legacy MCP requests do not accept the added fields.

## Validation

### Implementation validation

Validate the implementation against the RT-19 exit criteria:
- typed mutations against exact baselines;
- immutable accepted snapshots;
- deterministic import/export round trips;
- stale-write and concurrent-workspace conflict tests;
- crash/restart and interrupted-export recovery;
- external IDE edit detection;
- MCP adapter tests from an independent client;
- authorization and audit tests;
- comparison against direct source-file editing for correctness, review effort, latency, and context cost.

Record evidence against these criteria before declaring the implementation complete.

### Acceptance criteria

1. Through an independent MCP client, create a package at a supported language version with no preseeded program objects. Add a private `add` function, an exported `main`, contracts, an interface, a binding, and an entry point in one Change Set. Verify the pinned call and inspect both direct dependencies and dependents.
2. For a persistable source-backed workspace, commit without a prior standalone verification call. Verify that the commit returns the package scope and a package location with binary dumps and indexes. For the historical MVP check the per-table ProtoJSON defaults. For a unified package check binary-only publication and inspect the logical AST and selection through `inspect_spg`. Build the committed package. Import the exported directory in a fresh server process. Verify that the manifest, graph identities, exports, and exact pins match. Compare the canonical package bytes with those from another write of the same publication.
3. For a persistable source-backed workspace, open a workspace after import. Change `add`, explicitly repin the call in `main`, and commit a new binding version. Verify that only the new version is active for dependency resolution. Retain the original bindings for history and round-trip each exported directory independently on a fresh server.
4. Check that stale revisions, stale object hashes, an invalid type, a dangling reference, an unresolved dependency pin, and a reused request key with different inputs fail without partial mutation. Retry a successful request within the workspace lifetime and verify that it creates no second mutation.
5. Check that a passing preview for an earlier revision cannot authorize a commit and that a failed commit-time verification leaves the accepted catalog unchanged. Check that an unauthorized caller cannot edit or commit a workspace and that an interrupted or conflicting package write leaves the prior destination and accepted catalog intact.
