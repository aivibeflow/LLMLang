# Audit of the 147 tasks for ADR-073, ADR-074 and ADR-075

The audit covers [933825c](https://github.com/aivibeflow/LLMLang/commit/933825c580ed74e9f4f33ac5352d17f0e99549e9)
on [PR #1069](https://github.com/aivibeflow/LLMLang/pull/1069).
Keep the PR in draft. Required CI passed, but the active packages,
equivalence checks and clean bootstrap still block adoption.

## Method and result

For each row of [the plan](../plan-adr.md) we checked the stated outcome
against its implementation, integration tests, fixtures or design artifact.
We distinguished a schema or test fixture from an active package, a
computed identity from proof of compatibility, and a development
rehearsal from release qualification. Evidence for the conformance profile
counts only where the task allows it. The audit changes no task,
acceptance criterion, dependency, component scope or accepted decision.

| Recorded status | Before | Audited | Change |
| --- | ---: | ---: | --- |
| DONE | 17 | 64 | 48 previously partial criteria verified, U107 reopened |
| PARTIAL | 126 | 79 | Some behavior is demonstrated and a gap remains |
| NOT VERIFIED | 4 | 4 | U126, U127, U128 and U147 |

For the original entries use `git show 933825c:plan-adr.md`. The 48
promotions are U001, U003, U006–007, U010, U013, U015–016, U020, U024–029,
U031, U033, U036–037, U039–040, U048–049, U051, U056, U058–064, U069–070,
U091–092, U094, U096–098, U101, U103, U108, U111, U115, U131, U140 and
U145. U107 requires two identified releases under
[ADR-079](../draft/adr/079-release-only-package-migration.md). The existing
inventory covers development inputs. It cannot certify that transition
and does not require adding a historical development builder.

## Reproduction and limits

The audited branch contained [main at be347c58](https://github.com/aivibeflow/LLMLang/commit/be347c582717020759c73394784dc86ec78c85f4)
with 197 commits ahead and zero behind. All nine workflows passed, including
[Required CI](https://github.com/aivibeflow/LLMLang/actions/runs/49489682284)
and [solver validation](https://github.com/aivibeflow/LLMLang/actions/runs/49489682286).
U140 and U145 describe this revision only. Check both again before marking
any later head ready.

Local Linux runs used Rust 1.85.1, the hosted test fixtures, Boogie 3.5.5
and Z3 4.13.3. We ran both locked suites including ignored cases with
100 functions and seed 4 for the configurable scale test. All 331 library
and 571 server tests passed. The syscall report matched
[CI artifact 16855098071](https://github.com/aivibeflow/LLMLang/actions/runs/49489682284/artifacts/16855098071)
byte for byte. The independent checker verified 358 projections, 355
bound interfaces and 359 call obligations. Matching reports establish
reproducibility. They do not prove all non-scalar obligations.

With the [CI prerequisites](../.github/workflows/ci-required.yml) available,
run the following from the repository root. The final command is expected
to fail on this baseline.

```sh
export LLMLANG_LARGE_SPG_N=100 LLMLANG_LARGE_SPG_SEED=4
report=$(mktemp)
cargo test --locked --manifest-path draft/build/library/Cargo.toml -- --include-ignored
LLMLANG_SYSCALL_PROJECTION_REPORT="$report" cargo test --locked --manifest-path draft/build/server/Cargo.toml -- --include-ignored --test-threads 5
python3 -B tools/check_syscall_projections.py "$report"
python3 -B tools/check_plans.py
python3 -B tools/check_unified_coverage.py --bootstrap-gaps
python3 -B tools/check_unified_coverage.py --require-complete
```

Of 694 inventoried rows, 10 are bodyless declarations with separate ABI
obligations. Of 684 executable bodies, 498 have matching validated hashes,
163 lack a comparison and 23 are unsupported by the historical frontend.
The strict check therefore reports **186** unresolved bodies. The old
figure of 564 in U144 was stale. The active manifests still include nine
V15 packages, one V17 package and ten V15 examples.

## Findings and work order

1. **U050 and U054.** Two same-name static archives in the state root and
   library search path have different symbols. When the selected digest
   belongs to the second path, the staging step opens the first and
   reports a missing selected symbol. Carry the selected input through
   staging and check the copied bytes before rewriting symbols. Retain
   the existing rule that failed validation ends the build.
2. **U093, U099, U100 and U132.** An exact new function proposal can
   disappear during deduplication before the staged index sees it.
   Preserve proposal multiplicity for warnings and keep storage keyed by
   ImplHash. Replaying a request with the same idempotency key must return
   its recorded response. Separate servers cover only part of U095.
3. **U138 and U135.** The offline guide conflicts with the verifier path
   and existing solver test. Correct its prerequisites and commands.
   Preserve the [observed version record boundary](2026-12-15-pr-1069-follow-up.md)
   as a reproducible regression and keep the format limit unchanged.
4. **U018 and U144.** Compare additional canonical bodies, retaining
   independent identity vectors and rejection cases. Regenerate the
   inventory and inspect each changed row. Recheck proof and publication
   separately before regenerating active packages in dependency order.
5. **U126–128 and U147.** Verify the active stdlib, packages and examples,
   then restore from Git and bootstrap in a clean environment. Keep the
   release checks conditional on actual release inputs. Reassess
   readiness after all mandatory capabilities and checks are complete.
