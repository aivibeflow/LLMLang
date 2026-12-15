# Audit of the 147 tasks for ADR-073, ADR-074 and ADR-075

The audit covers [933825c](https://github.com/aivibeflow/LLMLang/commit/933825c580ed74e9f4f33ac5352d17f0e99549e9)
on [PR #1069](https://github.com/aivibeflow/LLMLang/pull/1069).
Keep the PR in draft. Required CI passed, but the active packages,
equivalence checks and clean bootstrap still block adoption.

After the [implementation follow-up](#implementation-follow-up) and
[direct pin and documentation checks](#direct-pins-and-documentation),
the plan records **89 DONE, 54 PARTIAL and 4 NOT VERIFIED**.
The baseline counts below describe the
audited revision. U140 and U145 remain specific to the tested revision.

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
   Preserve the [observed version record boundary](#version-record-boundary)
   as a reproducible regression and keep the format limit unchanged.
4. **U018 and U144.** Compare additional canonical bodies, retaining
   independent identity vectors and rejection cases. Regenerate the
   inventory and inspect each changed row. Recheck proof and publication
   separately before regenerating active packages in dependency order.
5. **U126–128 and U147.** Verify the active stdlib, packages and examples,
   then restore from Git and bootstrap in a clean environment. Keep the
   release checks conditional on actual release inputs. Reassess
   readiness after all mandatory capabilities and checks are complete.

## Implementation follow-up

The [audit commit](https://github.com/aivibeflow/LLMLang/commit/1ff79e233bd488aaed58e854770b21e0893860e2)
preserves the original 64/79/4 assessment. Its
[Required CI](https://github.com/aivibeflow/LLMLang/actions/runs/49494214427)
and eight other workflows passed. The changes below are subsequent work.
The [live plan](../plan-adr.md) records the current result for each task.

| Tasks | Verified change | Limit |
| --- | --- | --- |
| U050, U054 | The chosen archive now reaches the linker staging step. The regression with two real archives puts the winning digest second in lookup order. A changed file fails before symbol rewriting. The macOS probe checks the selected SDK file and copies it outside the static library search path. | The SDK file tests ran on Linux. Native macOS execution, general shared linkage and verification-context replay remain separate. Discovery paths stay out of receipts. |
| U093, U095, U099, U100 | Retaining proposals in request order fixes missing warnings both within one batch and on a fresh proposal for an existing ImplHash. Replaying a request returns the saved result. Two public bindings share one immutable function. | The service has one principal. Equal-body tests isolate two servers and unpublished workspaces on the same server. They do not establish multi-principal authorization. |
| U106, U132 | Independent clients exercise duplicate discovery over HTTP, including a restart, rollback, renamed locals, scope and contract variants. A second test rejects an unpinned publication, commits the pinned consumer, imports both packages in a fresh daemon, checks the exact resolved provider and runs the binary. The provider returns 2 and the consumer adds 1. | The dedicated conformance build enables these tests. The default daemon still rejects unified authoring. Target-specific proof coverage is incomplete. |
| U018, U144 | The source and emitted Rust paths agree on three shared block loads in `libm`, with 16 U8 lanes, 8 I16 lanes and 4 I32 lanes. Negative controls cover value and mutable parameters, incorrect lengths, wrong bindings and constructor shadowing. | Only those three fixture rows changed. The strict check now reports 501 of 684 bodies confirmed, 160 missing comparisons and 23 unsupported by the old frontend. The 183 outstanding bodies still block adoption. |
| U117 | The [migration regression](../draft/src/server/migration/tests.rs) records a verified scalar postcondition and a checked iterator certificate. After the iterator is retired, conversion replaces the old obligations and runs. Changing the scalar result from 0 to 1 with the same historical evidence causes rejection without publication. All 59 migration tests passed with Boogie and Z3. | The positive and negative controls exercise the converter. Release eligibility is still governed by U107. |
| U137, U138 | The [server guide](../draft/docs/server.md#unified-profile-migration-of-an-offline-copy) now covers the verifier, ABI witnesses, publication replacement, mappings, recovery and release eligibility. Its commands cover 58 ordinary tests and the solver-backed proof and counterexample. | No pair of releases was designated. |

The locked suites including ignored tests passed on Linux with 332 library
and 577 server tests. The regenerated syscall report still matches the
baseline artifact byte for byte. The Stage 0 probe preserved publication
identity, produced identical emissions, executed the scalar oracle and
confirmed the normal daemon's refusal. Reproduce the additional HTTP
checks with the verifier and native build tools described in the
[toolchain guide](../draft/docs/toolchain-environment.md).

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server --features unified-conformance
server="${CARGO_TARGET_DIR:-draft/build/server/target}/debug/llmlang-server"
python3 -B draft/build/server/tests/unified_duplicates_e2e.py "$server"
python3 -B draft/build/server/tests/unified_cycle_e2e.py "$server"
```

### Publication links, generic matches and target scope

The [preceding revision](https://github.com/aivibeflow/LLMLang/commit/e179f6244929d9b5a9530505b7a87fa80ab5abdd)
passed [Required CI](https://github.com/aivibeflow/LLMLang/actions/runs/49496508808)
and the other eight workflows. The following changes bring the plan to
73 DONE, 70 PARTIAL and 4 NOT VERIFIED.

- **U034 is complete.** The [graph](../draft/src/library/graph.rs) resolves
  the owner's published members after reference admission and records
  both directions of `SelectedMember`. The [profile tests](../draft/build/library/tests/unified_profile.rs)
  cover the 17-table fixture, cache reuse, an imported provider and
  unselected rows. The [HTTP cycle](../draft/build/server/tests/unified_cycle_e2e.py)
  checks the exact edge set and reads the member resources after import
  in a second daemon. The executable still returns 3. No new links enter
  the hash inputs or call closure.
- **U018 and U144 remain partial.** The historical emitter and callable
  source projection agree on `stdlib.ok` and `stdlib.and_then`. Only these
  two [snapshot](../draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
  classifications changed. The admitted tail matches have two exhaustive
  unguarded arms returning an option. Tests reject escaping payloads,
  constructor shadowing, changed imports, a changed callable mode and
  wrong callback arguments. Of 684 executable bodies, 503 agree. The
  strict check still rejects 158 without comparisons and 23 unsupported by
  the historical frontend. Ten declarations are counted separately.
- **U132 remains partial.** The [HTTP client](../draft/build/server/tests/unified_duplicates_e2e.py)
  checks exact, architecture-only and OS-only scopes. Invalid widening
  leaves the revision unchanged. A narrower binding preserves the declared
  scope. Even a matching caller cannot pin a restricted function directly.
  Two callers of the portable implementation have distinct verified call
  obligations and exact Linux x86-64 and macOS AArch64 closures. The proof
  is linked to the scope by the caller identity. This scalar case does
  not establish proof reuse for every platform assumption. A false
  postcondition on a duplicate blocks publication.

The HTTP checks passed with JSON and SQLite storage. The locked server
suite passed all 578 tests including ignored cases. Its syscall report
matched the [prior CI artifact](https://github.com/aivibeflow/LLMLang/actions/runs/49496508808/artifacts/16858272261)
byte for byte. The Stage 0 probe reproduced the output and checked the
default daemon's refusal. The conformance profile remains opt-in.

### Membership inventory

The [U019 inventory](../plan-adr.md#publication-membership-inventory-019)
now covers the 15 common tables, IMPORTS and STATIC_VARIABLES. The
[registered table set](../draft/build/library/tests/unified_profile.rs)
matches those 17 names exactly. The five
[SemanticRoot variants](../draft/src/library/selected_manifest.rs) agree
with the manifest schema. Selected static hashes and stamped tuples are
separate inputs. An internal callee enters through a typed reference.
An unreachable implementation cannot become a root merely by appearing
in the claimed list.

U019 is complete as an inventory and membership specification. The
independent review and 12 focused tests covered the table set, explicit
roots, repeated stamps, both directions of membership, nested static
initialization, order independence and rejection of unsupported callbacks.
U035, U045 and U057 remain partial. General callback targets and cleanup
providers still need implementation and end-to-end coverage.

### Version record boundary

The [opt-in U135 regression](../draft/build/library/tests/large_spg_scale.rs)
checks the uncompressed Protobuf record size, stored header, reloaded
tables and Snapshot ID. Refusal must leave neither a destination nor a
staging directory. Seeds 0 and 4 gave the same sizes and different
snapshot identities. The counts apply to these fixture shapes only.

| Fixture | Last saved input | Bytes | First refused input | Bytes |
| --- | ---: | ---: | ---: | ---: |
| Distinct contracts | 5,952 functions | 1,048,515 | 5,953 functions | 1,048,691 |
| One shared contract | 15,634 functions | 1,048,550 | 15,635 functions | 1,048,617 |
| 5,952 distinct contracts | 61 extra symbol bytes | 1,048,576 | 62 extra symbol bytes | 1,048,577 |

```sh
for seed in 0 4
do
  LLMLANG_LARGE_SPG_SEED=$seed cargo test --locked --release --manifest-path draft/build/library/Cargo.toml --test large_spg_scale -- --ignored --exact version_record_boundary --nocapture
done
```

The timing harness selects only `large_spg_scale_surfaces`, keeping one
sample per point. The format and size limit are unchanged. More timings
and workload shapes are needed to characterize rescans.

### Repeated library measurements

The [implementation revision](https://github.com/aivibeflow/LLMLang/commit/1828917fbe4364e9e1eb2b7ccaf4e64737d42269)
ran the release harness three times with seed 4 on Linux x86-64, Rust
1.85.1. Each row gives the median of three observations. Times are in
milliseconds. RSS is the median of the process peaks in MiB. Other test
processes were active, so these numbers are diagnostic only.

| Functions | Index build | Index rebuild | VersionHash | Closure projection | Closure validation | Save | Load | Peak RSS |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 100 | 5.49 | 7.33 | 0.31 | 0.21 | 0.76 | 15.82 | 13.18 | 10.3 |
| 1000 | 54.54 | 86.31 | 2.25 | 3.25 | 7.04 | 135.12 | 146.53 | 51.2 |
| 5000 | 206.82 | 288.42 | 12.66 | 10.67 | 42.35 | 899.31 | 1049.97 | 235.4 |

For this chain the combined save and load time exceeded the two index
passes at every size. The measurements do not identify how many graph
traversals occur. Profile those operations separately before attributing
the cost to rescans.

```sh
out=$(mktemp -d)
for run in 1 2 3
do
  python3 -B draft/build/server/tests/large_spg_scale.py --library 100 1000 5000 --seed 4 --skip-migration --out "$out/run-$run.json"
done
```

### Wide publications

The [U135 fixture](../draft/build/library/tests/large_spg_scale.rs)
holds the implementation graph at two functions and varies the number
of interfaces. Each has one binding and one C export. The
[baseline](https://github.com/aivibeflow/LLMLang/commit/b1c8e7383fa243f085693523d83bdf595a7314a9)
scanned every graph object and compared each claim against the entire
corresponding table in both directions. The new
[membership check](../draft/src/library/graph_membership.rs) reads the
three relevant table indexes, restores graph order and checks full
tuples by set membership. The sets never determine diagnostic order.
The tests cover repeated stamps, omitted bindings, changed symbols,
substituted type hashes and the first reported mismatch.

The table gives medians of five release runs per revision on Linux
x86-64 with Rust 1.85.1. The order alternated between revisions.
Time covers only `validate_membership_closure` after graph admission.
Peak RSS covers the whole test process, measured via Linux `wait4`.
Other tests were running concurrently.

| Interfaces | Baseline ms | Indexed ms | Baseline MiB | Indexed MiB | Shared VersionHash prefix |
| ---: | ---: | ---: | ---: | ---: | --- |
| 100 | 1.622 | 1.997 | 7.89 | 7.84 | `7b9038357c17` |
| 1,000 | 24.730 | 23.437 | 30.50 | 30.50 | `73f55a41e458` |
| 5,000 | 349.236 | 169.598 | 131.12 | 131.20 | `7571353fe325` |

At 5,000 interfaces the median fell by 51%. At 100 interfaces the
additional cost was 0.375 ms. The full VersionHash agreed for every
run, including after reversing both tuple lists. These are in-memory
results. The independent 1 MiB record limit still applies to persistence.
U135 remains partial pending measurements of other graph passes and
workloads with different proportions of bindings, exports and layouts.

After indexing, the full locked suites passed 337 library and 578
server tests, including ignored cases. The Stage 0 probe preserved
the emitted Rust digest, snapshot and version. Both HTTP suites passed
with JSON and SQLite storage. The strict U144 check still reports 181
unconfirmed bodies.

Run the same test on each revision. The test emits the count, full hash
and elapsed nanoseconds. For memory measurements run the compiled test
directly so that Cargo and compiler memory are excluded.

```sh
for n in 100 1000 5000
do
  LLMLANG_LARGE_SPG_N=$n cargo test --locked --release --manifest-path draft/build/library/Cargo.toml --test large_spg_scale -- --ignored --exact many_version_stamped_bindings --nocapture
done
```

### Native resolution, verification and recovery

This pass adds evidence for 13 criteria. The descriptions, acceptance
criteria, dependencies and component lists of all 147 tasks still match
the audited revision after trimming table cell whitespace. U140 and
U145 refer to the last fully checked revision,
[f043e85](https://github.com/aivibeflow/LLMLang/actions/runs/49502974223).
Recheck them on any later candidate.

| Tasks | Evidence and scope |
| --- | --- |
| U017 | The [Rust test](../draft/build/library/tests/support/unified_vectors.rs) and [independent Python implementation](../tools/check_unified_vectors.py) compare seven functions, one version, three stamped records and three capture cases. The checks include both target profiles, field permutations and decompressed record bytes. The host was Linux x86-64. |
| U041, U047 | [Traversal](../draft/src/server/publication.rs) resolves a reached declaration in its owner's imports. A different package's same-named slot cannot grant eligibility. A linked foreign call still fails the scalar dependency proof gate. |
| U053, U054 | A C consumer called a real archive and a relocated Linux shared library. Negative cases cover a data export, a missing function, unresolved references, a changed provider, altered assumptions and a conflicting selection. The generated wrapper preserved errno across the first and cached calls. [Resolution](../draft/src/server/unified_native.rs) binds a path-independent receipt to the scoped verification plan and proof directory. External contracts remain assumptions. |
| U067 | [Live interruption tests](../draft/src/server/transaction_tests.rs) cover two stores, commit and import, and five exit points per combination. A concurrent import and commit contend for the same predecessor. Recovery checks the catalog, published files and old snapshot availability. |
| U088, U089 | [Upgrade tests](../draft/src/server/dependency_upgrade.rs) compare verification and commit on a supported upgrade, a stronger precondition, a weaker guarantee, an effect change, a missing interface, an unavailable proof, a counterexample and an incompatible non-host target. Diagnostics preserve a previously verified selection when available and leave unknown identities null. |
| U104, U105 | The [HTTP client](../draft/build/server/tests/unified_mcp_schema_e2e.py) checks published schemas, errors, prompts, native replay and import of an unlabelled publication. The [authoring example](../draft/docs/server.md#publish-and-call-a-provider-over-mcp) built a consumer that exited with status 2. |
| U116, U119, U120 | [Migration tests](../draft/src/server/migration/tests.rs) trace preserved and rewritten keys, interrupt nine installation and cleanup steps, and verify two migrations with real solvers in separate processes and isolated directories. Recovery validates both installed and pending data before resuming a journalled installation. |

The migration comparison uses the [DT-1 through DT-5 criteria](../draft/adr/implementation-073-075-migration-algorithm.md).
The two processes use the same toolchain build. Sixteen table dumps and
indexes must match byte for byte. The verifier retains real timestamps
in the seventeenth table. The test compares obligations, verdicts and
certificates and rederives each run and final Snapshot ID independently.
Process termination tests do not simulate power loss. These results do
not establish a released migration pair under ADR-079.

The [equivalence snapshot](../draft/build/server/tests/fixtures/package_equivalence_snapshot.json)
retains the same 694 keys. Two SIMD shuffles and `stdlib.join` now match
independent historical projections. Four bootstrap diagnostics changed
without changing classification. One framing caller now reaches five
`stdlib.to_vec` sites after byte widening. The [regression](../draft/src/server/bootstrap_calls.rs)
checks those sites separately from the prior 22 callers and 190 sites.

Of 684 executable bodies, **506 agree, 155 lack a comparison and 23
are unsupported by the historical frontend**. The ten declarations
remain separate. Strict coverage still refuses all 178 outstanding
bodies. The candidate edition stays behind the conformance build flag.

AG-1 remains open. The owner deferred the Snapshot ID framing in section
3.1 and the static-variable identity in section 4.6 for separate discussion.
Test vectors document current behavior and do not adopt either formula.
Native macOS execution, general callback lowering, full dependency proofs,
the active package chain, a clean bootstrap and final audits remain open.

#### Reproduce the follow-up

The full locked suites passed 342 library and 597 server tests on
Linux x86-64 with ignored tests included. The server total includes
64 migration and nine dependency upgrade tests. The scale case used
100 functions and seed 4. The syscall report matched the prior output
byte for byte across 358 projections and 359 call obligations. The
three HTTP checks below, production refusal and the Stage 0 probe passed.
Repository controls passed 37 tool, 51 assignment and 11 supervisor
tests. The separate `--require-complete` invocation failed as recorded
above.

Use the [server setup](../draft/docs/server.md) with the locked Rust
toolchain, Boogie, Z3, a C compiler and binutils. The HTTP schema check
requires Python with `jsonschema` 4. Set `CONFORMANCE_SERVER` to the built
server with the `unified-conformance` feature.

```sh
python3 -B tools/check_unified_vectors.py
python3 -B tools/check_unified_coverage.py
python3 -B draft/build/server/tests/unified_mcp_schema_e2e.py "$CONFORMANCE_SERVER"
python3 -B draft/build/server/tests/unified_duplicates_e2e.py "$CONFORMANCE_SERVER"
python3 -B draft/build/server/tests/unified_cycle_e2e.py "$CONFORMANCE_SERVER"
```

### Direct pins and documentation

The [independent follow-up](2026-12-15-unified-trace-follow-up.md) checks
all nine historical P1 findings and selected changed rules. The two
[direct-call tests](../draft/src/server/graph_validation.rs) confirm U072.
Replacing a provider keeps the local direct edge and caller records
unchanged. A retired provider hash and a current provider-only hash
both fail as local callees without changing the workspace. U112 still
tracks conversion limits, including historical direct pins across packages.

U137 now covers the [RFC](../draft/RFC.md#repository-package-format),
[decision index](../draft/ARCHITECTURE-DECISIONS.md#adoption-of-the-unified-spg-profile),
[glossary](../draft/GLOSSARY.md#unified-spg-profile-terminology),
[17 tables and identity inputs](../draft/build/library/README.md#unified-profile-candidate)
and [Stage 0 workflow](../tools/bootstrap/README.md#qualify-the-unified-profile-publication-and-stage-0-path).
The guides separate the ordinary server's refusal checks from the
conformance publication probe. The proposed AT-7 and AT-8 steps now
describe cleanup both before installation and after backup removal.
Both server builds returned the checked-in documentation over MCP.
With the new pin regression the locked server suite passed 598 tests
including ignored cases. The 342 library results are unchanged. The
three HTTP checks and the Stage 0 probe passed again. The syscall report
remained byte-identical. U141 still requires a full review of the final
candidate.
