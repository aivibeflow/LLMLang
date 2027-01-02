# RT-01 — Clean scalar authoring, diagnostic repair and local rollback

PLAN §7.5 calls for a clean setup and first edit followed by a diagnostic repair and independent review. It also asks for staged deployment and rollback in an isolated study. This replay uses the documented scalar example, with a fixed contract `result == 42`, an added native export, and a seeded body returning 41. A second Toolchain daemon imports the accepted package and checks its native ABI. The rollout fixture uses an isolated SQLite route table and a synthetic health reading. It has no production effects.

```mermaid
flowchart LR
    G["Clean pinned checkout and locked server build"] --> E["Submit scalar edit"]
    E --> D["Observe source-confirmed result 41"]
    D --> R["Repair exact draft and reverify"]
    R --> I["Import in independent reviewer daemon"]
    I --> V["Check native result 42"]
    V --> S["Select isolated route for exact checked artifact"]
    S --> B["Restore baseline after seeded health failure"]
```

The native read of 42 and the failed health value play different roles. The artifact really returns 42 in the reviewed probe. The rollback harness then supplies the explicit synthetic health event and checks that the route returns to the previous selection.

## Setup, edit and reviewer observations

The source was checked out separately at `fdf47ad8a698af20c11f6d75985d2b29e3d74c6a` with a clean working tree. The server was built there with locked dependencies, a fresh target directory and the available package cache. The Cargo log records an unoptimized debug build in 3 minutes 29 seconds with seven pre-existing server library warnings. This is a setup observation on the host, not a learning-time measurement. The basic setup actions were local clone, checkout and clean-tree check, supply the pinned verifier environment and build the locked server.

The [workflow ledger](CLEAN-WORKFLOW-01/evidence.json) records 13 implementation and review actions with three deliberate failures. The legacy scalar edition rejects the additional C export with `ValidationFailed`. In LanguageVersion `2.5.8.1.1`, authoring the intended scalar export is admitted, verification rejects the seeded body with the source-confirmed value 41, and commit returns `VerificationFailed`. The repair reads the exact old object, stages the replacement, updates the binding and removes the rejected draft row in one Change Set. Rebinding alone leaves the invalid draft in scope. The corrected workspace verifies and commits. The reviewer independently imports that exact package, builds its C export and observes 42. Both reruns agree in all observations apart from the fresh publication IDs.

## Staged selection and rollback

An independently verified receipt for a different candidate is refused. An exact candidate without a passing initial health check is also refused. Matching evidence and the independent C result admit the canary selection. Repeating that selection against the old expected route is refused. The known synthetic failed health value, 41, triggers restoration of the baseline route. A separate connection confirms baseline after the database is reopened. The [independent validation study](../../security/RT-16/RT-16-INDEPENDENT-VALIDATION-2026-11-25.md) also reproduces byte for byte and its 24 underlying policy tests pass. It covers misleading success claims, an incomplete domain, missing or duplicate checks, and evidence for different candidates.

For the scalar fixture, use the exact candidate and current route, require every mandatory check and zero unresolved required observations, and verify rollback from the active canary before considering expansion. The production threshold also needs representative target coverage, authenticated authority, reproducible deployment inputs, held-out defects, approved service metrics, operational ownership and independently observed recovery. No external deployment was attempted.

The next participant protocol measures time to a first independently accepted edit from a pinned setup, number of diagnostic iterations, review accuracy against frozen seeded defects, and errors introduced by attempted repairs. Counterbalance the task order, hold instructions and checks constant, and keep starter cases separate from hidden evaluation. The existing [adoption readiness model](RT-01-ADOPTION-AND-MIGRATION-READINESS-2026-11-25.md) supplies the staged evidence boundary. Human and live agent outcomes remain unmeasured.

## Reproduction

Use CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5 and Z3 4.13.3-1 on Linux x86-64. Use equivalent verifier paths and SQLite state support. The [runner](CLEAN-WORKFLOW-01/run.py) checks the clean revision and records the server digest. Artifact and publication IDs may differ between builds. The diagnostics, count of steps, native result and final selection should match. GitHub diagram rendering remains unverified.

```sh
git clone --no-checkout /path/to/llmlang /tmp/llmlang-clean-source
git -C /tmp/llmlang-clean-source checkout --detach fdf47ad8a698af20c11f6d75985d2b29e3d74c6a
CARGO_TARGET_DIR=/tmp/llmlang-clean-build cargo build --locked \
  --manifest-path /tmp/llmlang-clean-source/draft/build/server/Cargo.toml
fixture=research/language-design/RT-01/CLEAN-WORKFLOW-01
python3 -B "$fixture/run.py" /tmp/llmlang-clean-source \
  /tmp/llmlang-clean-build/debug/llmlang-server > clean-workflow.json
```
