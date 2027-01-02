# Publishing an example package

A solution directory under `draft/examples/` is both a package and a
checked-in artifact: the server must import it unchanged, rebuild it, and
rerun its verification checks. This page is the check-in checklist
for such a directory. The [example catalog](../examples/README.md) states
the catalog rules and the
[native package authoring guide](native-package-authoring.md) shows how the
package is produced over MCP.

## Catalog rules

Follow the [example catalog rules](../examples/README.md#rules).
For a task with a statement in `examples/`, preserve its ID and slug
and use that statement for the requirements. Keep application functions,
contracts and drivers in the example directory. Document how to build
the program, which properties were checked and which assumptions remain.

## Check-in checklist

Publish with `commit_workspace` on the
[conformance server](server.md#author-a-unified-profile-package).
Keep the emitted binary files together and unmodified. The
[catalog attributes](../examples/.gitattributes) mark both `.pb` and
`.dump` files as binary.

| Item | Requirement |
| --- | --- |
| Directory | Use the exact package name. Include a README and any local driver and authoring files. |
| Package records | Keep `package.pb`, `manifest.pb` and the emitted `function_features.pb`. Store only the edition and registry digest in `manifest.pb`. Record dependencies in `IMPORTS`. |
| Tables | Keep each Protobuf/LZ4 `<table>.dump` with its `<table>.index.pb`, including the verification obligations and runs. |
| Entry or exports | For an executable, bind `<package>.main` and select the entry point. For a C driver, expose the library interfaces used by that driver. |
| Catalog | Record the publication's `version_hash` in the [current selection](../build/server/tests/fixtures/maintained_feature_profiles.json) and place each provider before its consumers. |

[Hello World](../examples/0001-hello-world/README.md) records process-case
outcomes. The [Calculator](../examples/0003-calculator/README.md) also
records outcomes for formal arithmetic contracts.

## Binding versions in a shared catalog

Commit and import return `package_name`, `version_hash` and `imports`.
The toolchain computes the version from the selected publication.
Reimporting identical contents reuses the publication. To replace different
contents, supply the current version and complete import map as
`expected_current`, even when the selected version stays the same.
See [unified publication](server.md#author-a-unified-profile-package)
and [shared state directories](toolchain-environment.md#shared-state-directories).

## Evidence lifecycle

A verification or commit attempt records outcomes in the workspace.
`verification_runs` rows identify the obligation, outcome status,
toolchain digest, and check time. `commit_workspace` publishes the rows
with the package tables, and `import_package` preserves those records.
Inspect the imported tables with `inspect_spg`.

```mermaid
flowchart LR
    V["Verify workspace or attempt commit"] --> R["Workspace verification runs"]
    V --> D["Detailed workspace report"]
    R --> P["Commit publishes run tables"]
    P --> I["Import preserves recorded runs"]
```

The workspace verification resource carries detailed diagnostics.
After importing a package, open a workspace and verify it to obtain a
fresh report.

## Import smoke test

Restore the providers and the package from a clean checkout in a fresh
catalog. Compare the returned version and complete import map with those
from publication. Pass both to `build_package` as `expected_version_hash`
and `expected_imports` alongside `package_name` and the target. Import and
build report `verification_status: "unchecked"`. Check the workspace
report and native execution separately.

Use the [executable replay](../examples/README.md#linux-x86-64-example-selection)
for 0001–0003 and 0009. The [syscall driver](../examples/README.md#linux-syscall-examples)
builds and links 0004–0008. [Balance Transfer](../examples/0010-balance-transfer/README.md#verification)
checks its state contract, C ABI and CLI.
