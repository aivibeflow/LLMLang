# RT-00 — Compiling the exact REAPI reference with its pinned imports

The [external snapshot audit](RT-00-D-EXTERNAL-SNAPSHOT-PROVENANCE-AUDIT-2026-11-20.md) identifies eight direct imports in the copied [REAPI source](../../references/snapshots/REAPI/remote_execution.proto). The local snapshot intentionally omits those files. This follow-up reconstructs their transitive closure and tests whether the exact snapshot can produce a Protobuf descriptor with its upstream-locked imports. It supplies reproducible completeness evidence for [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus).

## Source and method

The copied root file is compared against the manifest for `bazelbuild/remote-apis` at `e0c0554bfc8a37abf336c3e78070684367738e1d`. The runner verifies `MODULE.bazel` and `MODULE.bazel.lock` from that revision. The former declares a direct protobuf version of 30.0. The latter records exactly one protobuf registry source descriptor, version 33.4, and pins Google APIs at `0.0.0-20260130-c0fcb356`. The text of both registry source records matches its lockfile digest. Each record supplies the source archive integrity value. The Google APIs patches change Bazel files, and the registry overlays contain no `.proto` files. The protobuf source descriptor declares neither patches nor overlays.

An import closure comprises the root `.proto` file and every distinct file reached by following its imports. The runner reads the reachable files from the two integrity-checked archives and from a same-repository SemVer source fetched at the exact REAPI commit. It uses an explicit include directory and an independently pinned `protoc` binary. The compiler emits a descriptor set, which is a machine-readable representation of files, types, services and dependency edges. A Python protobuf parser reads that output and compares its dependency graph with the independently followed source imports.

```mermaid
flowchart LR
    M["Exact REAPI file and upstream module lock"] --> I["Verify registry source pins and source archives"]
    I --> G["Follow direct and transitive proto imports"]
    G --> P["Compile descriptor with native protoc"]
    G --> O["Omit one file from each source origin"]
    P --> V["Compare descriptor dependency edges with source imports"]
    O --> V
```

The diagram follows the positive compile and the three missing-file controls. Checking only the direct imports would miss additional dependencies. Relying on a globally installed Protobuf include directory would leave the origin of well-known type definitions uncertain. This run uses the locked archives and an isolated compiler executable copied without the release bundle's include tree.

## Findings

| Source | Files in the closure |
| --- | ---: |
| Exact REAPI root and same-revision SemVer | 2 |
| Google APIs archive at `c0fcb35628690e9eb15dcefae41c651c67cd050b` | 7 |
| Protobuf 33.4 source archive for commit `edaa823d8b36a8656d7b2b9241b7d0bfe50af878` | 6 |
| Total | 15 |

The compiler produced 15 file descriptors containing exactly the 23 expected import edges. The copied root declares 56 top-level messages and the `Execution`, `ActionCache`, `ContentAddressableStorage` and `Capabilities` services. The complete descriptor set is 42,417 bytes. Its digest reproduced under two Python hash seeds. Omission of SemVer, the Google API annotation file, or the Protobuf `Any` definition independently failed and yielded the expected named missing import. The compiler's apparent success would be insufficient if the parsed edge inventory did not match the verified source graph.

The existing local snapshot remains a source reference. This experiment supplies a reproducible route to its descriptor closure using the immutable upstream inputs. It does not execute the full upstream Bazel build or any server, generate a language binding, or establish runtime remote-execution semantics. The acquisition procedure keeps third-party archives in the replay directory, with no additional upstream source copies in the research tree.

## Reproduction

Use Linux x86-64, CPython 3.12.14, the Python protobuf 6.33.4 package, Git, GitHub CLI and curl. The [acquisition script](REAPI-IMPORT-CLOSURE-01/acquire.sh) downloads only the specified metadata and archives. The [runner](REAPI-IMPORT-CLOSURE-01/check.py) checks their identities before use. The [receipt](REAPI-IMPORT-CLOSURE-01/evidence.json) records every source path, digest, dependency edge, compiler image and omission outcome. The diagram was checked against the acquisition and compilation flow. Hosted rendering was not exercised.

```sh
fixture=research/research-management/RT-00/REAPI-IMPORT-CLOSURE-01
out=$(mktemp -d)
bash "$fixture/acquire.sh" "$out"
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$out" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
```
