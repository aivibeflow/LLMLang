# RT-33 — Public required CI and a clean-discovery migration pilot

[VCG-10](../../../PLAN.md#27-native-verification-ir-and-certified-vcg) requires independent review and a fresh required build, install, verification and publication run without .NET, JVM, Boogie or Why3. [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) preserves existing CI and evidence strength during migration. The [previous gate audit](RT-33-VCG-MIGRATION-GATE.md) extracted the workflow graph and exercised aggregate status predicates on synthetic job outcomes. The [state certificate study](RT-33-VCG-STATE-CERTIFICATE-DEADLINE.md) demonstrated a bounded production evidence path. This study compares the observed main revision's workflow source with public branch rules and two actual hosted runs, then exercises selected commands with a fresh local daemon and a native-only discovery environment.

## Public protection and exact hosted runs

The public rules endpoint for main reported ruleset `27574573`, strict status checks, and these three contexts from integration `15368`. The check runs on the selected PR head distinguish their outcomes. [Main branch rules](https://api.github.com/repos/aivibeflow/LLMLang/rules/branches/main) · [Selected PR head checks](https://api.github.com/repos/aivibeflow/LLMLang/commits/f7848a551848d90c0a0545075fd34c8a88347fbc/check-runs)

| Context | What it covers | Observed on the selected PR head |
| --- | --- | --- |
| `ci-required` | Aggregates the scoped build and test suites. | Failed |
| `ci-policy` | Runs the repository's workflow policy linter. | Passed |
| `external-pr-approval-policy` | Applies the repository's external contribution approval policy when applicable. | Skipped |

Main was observed at `6cde2554e638bd9cd9027eb991c2488b218580ee`. All 14 audited workflow blobs also match the earlier completed main push `3030a53f7cd86107e3a18ad0d0c2389dc8677c92` and selected PR head `f7848a551848d90c0a0545075fd34c8a88347fbc`. The PR run identifies its reusable workflow source separately as the synthetic merge `c812e784c70cef0a5109de05ac677529db0a6c01`. An independent raw GitHub read matched all 12 files in the Required CI graph at that merge revision against main. This verifies the workflow recipe bytes. It does not establish the contents of both hosted runner environments. [Completed main push](https://github.com/aivibeflow/LLMLang/actions/runs/49629777508) · [Completed PR run](https://github.com/aivibeflow/LLMLang/actions/runs/50543767009)

```mermaid
flowchart LR
    S["Required CI scope"] --> B["Rust shared server build"]
    B --> Z["One same-run binary artifact"]
    Z --> M["Five authoring and verification groups with .NET and Boogie"]
    Z --> P["Linux package and migration jobs with .NET and Boogie"]
    S --> L["Linux Rust tests with .NET and Boogie"]
    S --> N["Separate native atomics and hosted-thread workflow"]
    M --> G["Required aggregate"]
    P --> G
    L --> G
    N --> G
```

The diagram follows the artifact and verification branches. The standalone server and Linux build wrappers were skipped on both full runs because seven consuming jobs use the shared binary. The shared binary build is distinct from the native-concurrency job's own build.

| Required branch | Declared commands and reported hosted steps |
| --- | --- |
| Shared server build | Rust 1.85.1, locked Cargo build, mediated read and CPU-interval tests, and one binary upload. No managed setup step is declared in this job. |
| Native concurrency | Z3 install, separate Rust build, and the complete atomics and hosted-thread MCP suite. No managed setup step is declared in this job. |
| Server matrix | All five groups install .NET and Boogie before the ordinary MCP suite. Authoring also runs a catalog audit, Python unit tests, transport and cold package certificate replay. |
| Linux Rust | .NET and Boogie setup precedes the library and server Cargo test commands. |
| Linux packages | .NET and Boogie setup precedes the v6.12 syscall catalogue audit and native package MCP suite. |
| Linux migrations | .NET and Boogie setup precedes the v8 and v9 compatibility builds and migrations, v11 conversion, and archived square-root migration/compilation. |

In both hosted runs, job metadata reports successful execution of the explicit .NET and Boogie setup steps for all eight managed instances. The jobs then passed their configured test commands. The main run's aggregate passed. For the PR run, the aggregate failed alongside the repository-structure job's tracked-layout step. All eight managed jobs and the separate native-concurrency job passed. This distinguishes an actual full managed run from a graph prediction. A hosted step name and outcome alone do not identify every verifier invoked within that command.

GitHub's artifact records associate the shared binary ZIP and cache summaries with the exact run and head. The main-push server ZIP is artifact `16921922915` with service-reported SHA-256 `30bd5163959786545fc5e065efc37a83df25eaa82b8436841915fd9a45e2ba61`. The PR server ZIP is artifact `17331843562` with SHA-256 `b5147f7d11efbecffdad0c5534cf40066983228eb6f1dcd9aafbd61739f26340`. The public archive API returned redirects, but following them from this environment was denied with HTTP 403. These are verified metadata associations. The ZIP bytes and contained executables were outside the archive check. [Main-push artifact list](https://api.github.com/repos/aivibeflow/LLMLang/actions/runs/49629777508/artifacts) · [PR artifact list](https://api.github.com/repos/aivibeflow/LLMLang/actions/runs/50543767009/artifacts)

## Local bounded replay

The local pilots limit command discovery to an explicit list of shell, Git and compiler tools. They start with an empty inherited environment and supply pinned paths for the existing LLMLang server, Z3 and Rust where needed. The traces record executable basenames and show no .NET, Java, Boogie or Why3 invocation in the clean commands. The binaries could still exist on the host. The server was prepared at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, with source trees and locked server manifest matching the observed main revision for the relevant build inputs. The hosted ZIP and prepared local executable have separate identities.

| Actual local command or bounded comparison | Observed result |
| --- | --- |
| Required policy linter and Linux syscall catalogue command | Both passed. The catalogue recorded 358 of 358 syscall entries. |
| Exact native-concurrency suite invocation | The atomics scenario passed. Hosted-thread lifecycle and failed-start scenarios passed at optimization levels 0 and 3. The complete invocation stopped with `ENOSPC` during a later thread fixture commit. |
| Exact server authoring suite invocation with managed discovery absent | The first scalar verification fixture stopped with `ERROR` and the explicit Boogie-unavailable diagnostic. |
| Same scalar fixture with the archived Boogie shim and .NET restored | Passed with its verification and publication assertions. The trace records the actual Boogie invocation. |

The completed native atomics and thread subsets establish their bounded execution and publication behavior. The maintained cache journal for this pilot records zero direct Z3 checks across its eight entries, so the native result does not establish direct-solver coverage for the unexecuted suffix. A first attempt also exposed a missing `objcopy` in the local allowlist. Supplying that ordinary native tool advanced the unchanged workflow command to its late disk blocker.

The workspace overlay had fewer than 40 MiB available at the local storage observation. The prepared debug server alone is 212,418,440 bytes, and the large shared-memory mount is read-only. A fresh required Cargo build was outside this environment's capacity, even before counting dependency build products. The local authoring control identifies a separate current migration blocker that would remain with more storage. Managed setup is still required to satisfy the maintained scalar proof fixture. A green completed historical run used that setup and proves no clean cutover. No policy, workflow or production source was changed, and VCG-10 remains open.

## Reproduce

The [local ledger](VCG-CLEAN-CI-ACCEPTANCE-01/local.json) covers the policy and
test sources at `6cde2554e638bd9cd9027eb991c2488b218580ee`. The
[audit script](VCG-CLEAN-CI-ACCEPTANCE-01/check.py) checks their exact bytes, including
`tools/check_required_ci.py`. Neither the local result nor the
[hosted observation](VCG-CLEAN-CI-ACCEPTANCE-01/public.json) establishes the outcome of
the revised policy or workflows. Those require a fresh run.

Use CPython 3.12.14 with PyYAML 6.0.3, Git, curl, strace, Rust 1.85.1, the pinned
prepared server, Z3 4.13.3-1, Boogie 3.5.5 and .NET SDK 8.0.419. Export absolute
paths for `LLMLANG_SERVER_RESEARCH`, `Z3`, `BOOGIE` and `DOTNET_ROOT` as required by
the [local reproduction script](VCG-CLEAN-CI-ACCEPTANCE-01/run-local.sh).
From the current repository root, create a separate worktree at the observed
revision. The study scripts postdate it, so copy only those two files into their
original relative location. Keep all captures outside the worktree.

```sh
set -eu
study=research/formal-verification/RT-33/VCG-CLEAN-CI-ACCEPTANCE-01
replay=$(mktemp -d)
git worktree add --detach "$replay/source" 6cde2554e638bd9cd9027eb991c2488b218580ee
mkdir -p "$replay/source/$study"
cp "$study/check.py" "$study/run-local.sh" "$replay/source/$study/"
bash "$replay/source/$study/run-local.sh" "$replay/local"
```

The complete local suite outcome can differ on a host with enough free disk.
No timing samples are analyzed. Workflow diagram edges were checked against
the declared and recorded jobs. Hosted rendering was not exercised.

The separate public check queries live GitHub state. It requires main to still
point at the observed revision, with matching branch rules and accessible run
metadata. A changed branch or expired artifact may prevent reproduction even
from the pinned worktree. Preserve the archived observation.

```sh
python3 -B "$study/check.py" --output "$replay/public.json"
```
