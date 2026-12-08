# ADR-061 — Select package dependencies by exact binding version

- **Status** — Accepted
- **Accepted** — 2026-12-01
- **Date** — 2026-12-01
- **Scope** — Published binding labels, dependency declarations and resolution, and legacy state conversion
- **Related decisions** — [Package directories](024-package-directory-and-protobuf-dumps.md) · [SPG version bindings](027-scalar-spg-relational-projection.md) · [MCP package authoring](031-llmlang-server-mcp-package-authoring.md) · [Target-specific bindings](035-platform-specific-bindings.md)
- **Design sources** — [Public interface refinement](../../research/semantic-representation/RT-05/PUBLIC-INTERFACES-AND-CONTRACT-REFINEMENT.md) · [Contract and implementation binding snapshots](../../research/packages-and-ecosystem/RT-12/RESEARCH-SCENARIO-10-CONTRACT-IMPLEMENTATION-BINDINGS.md)

## Context

A package can retain multiple implementations. A binding version selects a
published set of interface bindings and their exact implementations within
that package. Previous server releases also accepted snapshot IDs in
dependency declarations. The ID identified a full catalog record and
changed when the record's representation changed during migration.

## Decision

The `dependencies` manifest field is a JSON object. Each key is a package
name string and each value is one exact published binding version string
within that package. The object can be empty, and each package name has at most one
entry in a manifest.

```json
{
  "dependencies": {
    "builtin": "0.3.1",
    "stdlib": "0.4.1"
  }
}
```

The pair `(package name, binding version)` is the only dependency selector. The
Toolchain resolves it in the imported package catalog and uses that
version's interface bindings. A published pair has one immutable
selection. Under ordinary import and publication, a conflicting selection
under the same pair is rejected with `Conflict`. Publishing a newer version leaves
previously imported versions available. If a required version is absent,
resolution fails with `MissingDependency`, even when a different version
contains all of the required function bodies. The same rules apply to
transitive dependencies. Each resolved package must use the same language component registry digest.
Language editions must match except for the registered system packages below.
A version string matches exactly. Resolution has
no snapshot-ID lookup, range matching, or latest-version fallback.

### Binding labels for new publications

Use an exact string of ASCII digits with optional dot separators for a
new binding publication in the repository catalog. The complete format is `[0-9]+(\.[0-9]+)*`.
Examples are `1`, `2`, and `0.9.41`. Each label identifies one immutable
selection per package name. Keep feature and platform descriptions in
documentation or in the relevant binding fields. Historical package
imports and dependency pins retain their original labels as opaque
strings and match them exactly.

### System packages across the two supported editions

A package in edition `2.5.8.1.1` may depend on the registered
`builtin` versions `0.3.1` and `0.3.4`, and `linux.syscalls` versions
`v6.12-2` and `v6.12-5` from edition `1.5.7.0.0` with the same language
component registry. The server checks the shipped snapshot identities. The reference
still uses the exact package name and version. The linked graph validates
each legacy signature under its original language edition and preserves its
hash. The compatibility profile carries function contracts and ordinary call
obligations. Structure declarations and bindings, state contracts, foreign
declarations, and stored proof runs require their native edition. Local functions
use their own edition for signatures. A consumer of
a new-edition package can reach the same legacy system packages through
its dependencies. Other cross-edition edges require a separate profile.

The registered system packages have since been consolidated: the
historical `linux.syscalls` `v6.12-6` package from edition `1.5.7.0.0`
and the `linux.syscalls.constants` `1.0.0` package from edition
`2.5.8.1.1` were merged into `syscalls` `v6.12-6` published in edition
`2.5.8.1.1`, combining the `syscalls.<op>` interfaces with the
`syscalls.LINUX_*` constants. `stdlib` `0.9.2` pins `builtin` `0.3.5`
and `syscalls` `v6.12-6`. The server continues to resolve the
historical `linux.syscalls` name for the whitelisted legacy pins
`v6.12-2`, `v6.12-5`, and `v6.12-6` as the upgrade path.


After version resolution, qualified calls select an interface, its
required contract, and an implementation binding for the build target.
The Toolchain retains these resolved identities for compilation and
verification. Internal snapshot IDs identify immutable program states
for workspace and build requests. Exact implementation hashes continue
to identify implementations within the SPG.

```mermaid
flowchart LR
    D["Manifest entry: package name and binding version"] --> C["Imported catalog"]
    C --> V["Exact published binding version"]
    V --> B["Public interface and target binding"]
    B --> I["Exact implementation hash and required contract"]
    C -->|"No matching pair"| E["MissingDependency"]
```

The catalog lookup must find the requested version before the Toolchain
can select an implementation for the target.

### MCP authoring

| Operation | Required fields | Precondition and effect |
| --- | --- | --- |
| `pin_dependency` | `name` string, `version` string, `expected_version` string or null | Null requires absence. A string must equal the current version. On success, insert or replace the entry. |
| `unpin_dependency` | `name` string, `expected_version` string | The entry must exist at the expected version. On success, remove it. |

The expected workspace revision and atomic Change Set validation apply
to both operations. Import and commit return the selected version
alongside the snapshot ID.

### Legacy state conversion

Server state format 12 uses version-only dependencies. On an offline
copy of a legacy catalog, migration reads each old reference and replaces
it with the selected binding version. It processes dependencies before
dependents, reconstructs the affected call obligations and snapshot IDs,
and regenerates managed package directories. Package names and published
version strings are preserved. The migration returns the old-to-new
snapshot ID map for existing workspace and build references. The
regenerated dumps use the current repository profile, `llmlang.spg.tables.v15`.

## Validation

The [native integration suite](../build/server/tests/native_build_e2e.py)
checks version-based authoring and rejects both the former MCP fields
and a known snapshot ID supplied as a version. The linked graph tests
check legacy signature validation, including a transitive link and rejection
of local functions that reference the legacy signature hash. The
[file syscall ABI fixture](../build/server/tests/syscall_file_abi_target.py)
builds a callable-effects package against the registered system snapshots
and exercises their unchanged target bindings. The
[upgrade harness](../build/server/tests/mcp_upgrade_e2e.py) checks legacy
conversion, builds from the converted state, and exercises rollback and
interruption recovery.
