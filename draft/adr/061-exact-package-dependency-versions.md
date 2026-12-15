# ADR-061 — Select package dependencies by exact binding version

- **Status** — Accepted
- **Accepted** — 2026-12-01
- **Date** — 2026-12-01
- **Amended** — 2026-12-14 (one active version per package on each server)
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

Validate an explicit replacement in isolation with the candidate in
place of the previous state. Before switching, check that the expected
current state and the verified inputs still match. Apply the change
atomically after all applicable checks succeed. A stale or failed
replacement leaves the previous state intact. Reimport of the exact
current state is idempotent. Replay of a historical graph requires
restoring its exact inputs under the same one-version rule.

The following manifest and migration rules specify the label-based profile. In the
content-addressed profile an exact `VersionHash` in a `native_package`
import replaces a manifest label. Both profiles use the same server
rule. Interpret historical inputs under their original profile rules.
[ADR-079](079-release-only-package-migration.md) limits package migration support to released versions.
Retaining an exact pin does not require rebuilding an earlier development
revision.

### Legacy manifest pins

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

The pair `(package name, binding version)` identifies one immutable
selection. Reusing the same label for a conflicting selection fails with
`Conflict`. Earlier publications remain historical records after a
replacement. The same checks apply to transitive dependencies.
Each resolved package must use the same language component registry digest.
Language editions must match except for the registered system packages below.
A version string matches exactly. Resolution has
no snapshot-ID lookup, range matching, or latest-version fallback.

### Binding labels for new publications

For a new publication in the legacy profile, use an exact string of
ASCII digits with optional dot separators. The complete format is `[0-9]+(\.[0-9]+)*`.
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
verification. Historical profiles retain their original snapshot IDs for
workspace and build requests. In the unified profile the package
name selects the current publication. Check the exact version and
resolved build inputs independently. Exact implementation hashes continue
to identify implementations within the SPG.

```mermaid
flowchart LR
    D["Manifest package name and binding version"] --> C{"Active name and exact version match?"}
    C -->|Yes| V["Single active publication"]
    V --> B["Public interface and target binding"]
    B --> I["Exact implementation hash and required contract"]
    C -->|No| E["MissingDependency"]
```

Only after the version check can the Toolchain select a target-specific
implementation from that publication.

### MCP authoring

| Operation | Required fields | Precondition and effect |
| --- | --- | --- |
| `pin_dependency` | `name` string, `version` string, `expected_version` string or null | Null requires absence. A string must equal the current version. On success, insert or replace the entry. |
| `unpin_dependency` | `name` string, `expected_version` string | The entry must exist at the expected version. On success, remove it. |

The expected workspace revision and atomic Change Set validation apply
to both operations. This label-based workflow and its snapshot ID
responses apply only to historical profiles.

### Legacy state conversion

Server state format 12 uses version-only dependencies. On an offline
copy of a legacy catalog, migration reads each old reference and replaces
it with the selected binding version. It processes dependencies before
dependents, reconstructs the affected call obligations and snapshot IDs,
and regenerates managed package directories. Package names and published
version strings are preserved. The migration returns the old-to-new
snapshot ID map for existing workspace and build references. The
regenerated dumps for this migration use `llmlang.spg.tables.v15`.

## Validation

Check the server rule with two clients and a diamond dependency. Matching
pins must share one publication and initialize each package static once.
Conflicting pins must fail in both traversal orders. Keep the requested
older version in history and confirm it cannot satisfy an ordinary
dependency when another version is active. Race two replacements against
the same base and require the stale attempt to fail without partial
publication. These are acceptance criteria for the server rule.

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
