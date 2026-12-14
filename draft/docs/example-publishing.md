# Publishing an example package

A solution directory under `draft/examples/` is both a package and a
checked-in artifact: the server must import it unchanged, rebuild it, and
rerun its verification checks. This page is the check-in checklist
for such a directory. The [example catalog](../examples/README.md) states
the catalog rules and the
[native package authoring guide](native-package-authoring.md) shows how the
package is produced over MCP.

## Catalog rules

The [example catalog rules](../examples/README.md#rules) are authoritative;
in short:

- The directory has the same task ID and slug as its task statement, and the
  task statement in `/examples/` stays authoritative for requirements.
- The package's `README.md` maps requirements to code and records honest
  test status. Never label a solution compiled, tested, or verified unless
  the tool ran and produced the evidence.

## Check-in checklist

Produce the directory with `commit_workspace` and check in its output
unmodified. The server recomputes the package identity on import and
rejects the directory when any stored byte disagrees with it.

| Item | Requirement |
| --- | --- |
| Directory name | Equals the package name. The executable entry resolves through the public interface named `<package>.main`, and process cases select the same name. |
| `package.json` | Commit writes the package `name`, the binding version in `selection.version`, `selection.entry_point: null`, and the `snapshot_id`. Keep `entry_point` null. A native executable uses its bound `<package>.main` interface. Import compares the stored snapshot ID with the recomputed identity. |
| `manifest.json` | Commit writes the storage `profile`, the `language_version`, the language component registry digest, and the exact dependency binding versions. A unified-profile manifest instead carries exactly those three members with `profile` equal to `language_version` and no `dependencies` member; its imports live in the `IMPORTS` table. |
| Table dumps | One binary `<table>.dump` (Protobuf/LZ4 frames), one `<table>.index.json` Content Hash index, and one `<table>.json` debug ProtoJSON file per table — server commits enable the text dump by default. Add `.gitattributes` with `*.dump binary` so Git does not mangle the binary dumps. |
| Interfaces and bindings | The public interface named `<package>.main` and its binding to the entry implementation, plus any library interfaces. |
| Verification tables | Keep the `verification_obligations` and `verification_runs` tables and indexes emitted by commit. See [evidence lifecycle](#evidence-lifecycle). |
| `README.md` | The requirement-to-code mapping and honest verification status per the catalog rules. |

[Hello World](../examples/0001-hello-world/README.md) records process-case
outcomes. The [Calculator](../examples/0003-calculator/README.md) also
records outcomes for formal arithmetic contracts.

## Binding versions in a shared catalog

Publication is keyed by `(package name, binding version)`. Each binding
selects an exact implementation by hash. A commit fails with
`Conflict: binding version already identifies another snapshot for this package`
when the pair already identifies another snapshot. A pre-existing destination
can also produce `Conflict: package destination already exists`.
`import_package` returns the binding versions registered for that package
name in its `versions` array.

Use a short numeric binding label for a new publication. ASCII digits
may be separated by dots, as in `1`, `2`, or `0.9.41`. Describe the
changes in the package's documentation. Historical imports and their
dependency pins keep their original labels and match them exactly. When
publishing into a shared daemon, choose a binding version that is available
for that package. To publish against a clean state directory, stop the
service, move the state
directory aside, and start the service again
([the daemon procedure](bootstrap.md#build-install-and-run-the-server-as-a-daemon)
covers starting and stopping). Never delete directories from a state
directory under a live daemon; see
[shared state directories](toolchain-environment.md#shared-state-directories).

The label workflow above is the historical profile's publication rule. A
unified-profile publication is content-addressed instead: commit requires
no binding-version label, the response carries the content-derived
`version_hash` beside the `snapshot_id`, republishing identical content
reuses the published package, and each package name keeps one live
publication directory. The [server guide](server.md#author-a-unified-profile-package)
walks through that flow.

## Evidence lifecycle

A verification or commit attempt records outcomes in the workspace.
`verification_runs` rows identify the obligation, outcome status,
toolchain digest, and check time. `commit_workspace` publishes the rows
with the package tables, and `import_package` exposes the recorded
outcomes through snapshot resources.

```mermaid
flowchart LR
    V["Verify workspace or attempt commit"] --> R["Workspace verification runs"]
    V --> D["Detailed workspace report"]
    R --> P["Commit publishes run tables"]
    P --> I["Import exposes snapshot run rows"]
```

The workspace verification resource carries detailed diagnostics.
After importing a package, open a workspace and verify it to obtain a
fresh report.

## Import smoke test

Before committing the directory, import it against a running daemon and
confirm the round trip:

1. `import_package` with the absolute directory path returns the same
   `snapshot_id` the commit produced and `verification_status:
   "unchecked"`. Import reports that status separately from the recorded
   outcomes; open a workspace and call `verify_workspace` to recheck.
2. `build_package` with the returned `snapshot_id` and
   `target: "linux-x86_64"` reproduces the artifact, and the executable
   behaves as the README documents.

The [native build test](../build/server/tests/native_build_e2e.py)
performs this import, build, and execution cycle for every checked-in
example; the catalog's [native package section](../examples/README.md#native-package-example)
lists the dependency import order (`builtin`, then `syscalls`, then
`stdlib`, then the example).
