# U135 proof-bearing migration follow-up

**Study:** `unified-spg-scale` in the
[research registry](../../../research-management/registry/stage-4.json).
**Criterion:** `c1`

**Status** — Preregistration with exact release executable identities.
The [original measurement protocol](protocol.md), [helper protocol](helper-discovery-protocol.md),
[proc-stat cap amendment](helper-discovery-cap-protocol.md), and earlier
literal-only observations retain their scopes. No controls or observations
have been collected for this campaign.

## Question and subject

Can bounded read-only `proc-stat` discovery attribute interior-stage RSS
samples to the exact verifier descendants of an ordinary migration that
actually verifies a scalar contract?

The subject is commit `4891a82b66ee654329037219f0740f27458788ef`, specifically
the [migration fixture](https://github.com/aivibeflow/LLMLang/blob/4891a82b66ee654329037219f0740f27458788ef/draft/build/server/tests/large_spg_migration.rs)
and [independent package audit](https://github.com/aivibeflow/LLMLang/blob/4891a82b66ee654329037219f0740f27458788ef/draft/build/library/tests/large_spg_package_audit.rs).
The migration-only workload is `literal-shared-postcondition`, seed 0,
with 100 generated `(a: I64) -> I64` functions returning 0 through 99, one
`() -> I64` entry returning −1, one shared `ensures result >= -1` rule,
and zero imports and ordinary call edges. Both arms use the exact same
workload, JSON state store, binary package persistence, and verifier
environment. Each attempt gets a fresh test process and state. Three
paired rounds run in instrumented/control, control/instrumented, and
instrumented/control order.

One shared rule is sufficient to exercise the ordinary scalar verifier
without changing the workload's body or contract counts. A matched
literal-only cell on the same revision would address the incremental
cost of proof work and requires separate registration. The historical
literal campaign supplies context. The four-body functional smoke
exercises verifier and audit behavior without contributing observations
to this experiment.

```mermaid
flowchart LR
  Subject["Pin exact subject, release executables and tool receipts"] --> Pair["Three fresh matched pairs"]
  Pair --> Sample["Instrumented proc-stat only"]
  Pair --> Control["Ordinary uninstrumented control"]
  Sample --> Check["Independent per-arm proof, package and bracket checks"]
  Control --> Check
  Check --> Compare["Compare stable identities and report sampled coverage"]
```

## Semantic and measurement checks

The instrumented stage order is `server_open`, `authoring_create`,
`authoring_apply`, `verification`, `authoring_commit`, `migration`,
`migrated_load`. Both arms commit. The matched control omits the
diagnostic `authoring_commit` timing key. The verification report must
carry the exact generated Boogie source digest and 101 body and
refinement outcomes under the exact provided and public contract
identities, with both domains marked inhabited. Those are ordinary
backend results. Neither their count nor their existence prescribes the
number of prover invocations or samples in any stage.

For each arm, run the independent Rust audit on the actual offline
mapping and converted package. Cold load and rederive the selected
`VersionHash`. Check the exact submitted-to-migrated implementation
bijection by key and matching literal, exact rule and provided contract,
and 101 body-conformance obligations with one matching `VERIFIED` run
each. Retain the exact verification-context and run toolchain digests.
Legacy refinement outcomes do not create separate migrated refinement
obligations. Offline replay checks retained audit rows and mapping bytes.
The converted package is scratch-only, and the protocol does not claim
independent proof certification or context/VIR reconstruction.

The only cross-arm exclusions in the proof projection are:

| Projection | Excluded from equality | Per-arm binding |
| --- | --- | --- |
| `functional_proof` | `legacy_snapshot` | Exact proof subject and mapping/audit provenance agree within that arm. |
| `proof_audit` | `legacy_snapshot`, `mapping_sha256` | Snapshot joins the fixture; digest is checked against the actual retained mapping bytes. |
| Each `migrated_run` | `checked_at`, `run_id` | Retain the run fields. The selected run key and obligation link are checked on load, and one run is required per obligation. |

The rest of the projected package/audit and proof fields must match. This
includes exact query digest, procedures and submitted identities,
publication, RuleHash, migrated bodies, obligation/context, status and
toolchain digests. Retain failed or mismatched arms and exclude invalid
pairs from matched summaries.

Read both parent and helper RSS with the registered caps at
`47367616e4207f134737f23616bcd06d8aefc708`. Parent and helper target
periods are 2 ms and 10 ms. Each sweep allows 1,024 directory entries,
768 numeric PIDs, 16 ancestry edges, 16 candidate leaves and 12 ms.
Keep ancestry/role rechecks, interior brackets, expired-deadline skipping,
privacy and bounded retention. After the reviewed harness is published,
rerun the held-memory, short-pulse, isolation, same-executable off-tree
decoy, enumeration, ancestry and bracket controls and independently
validate them. A required control failure stops the campaign. No forced
cache misses, deliberate helper sleep or added proof work enter a
measured attempt.

Retain the original 30-minute prebuild, 180-second attempt, 30-minute
campaign, 128 MiB in-flight, 32 MiB retained-data, and 256 MiB free disk
limits and the minimum 4 GiB runner memory. The reviewed driver stops and
retains records upon interruption or exhaustion. Leave interrupted cells
incomplete under that driver. The original protocol permits only
interruption retries within its existing ceiling. An automated retry or
resume mode would need the same protocol review before use.

Report valid pairs and coverage by process role and stage out of three,
interior reading counts, missed deadlines and discovery limits. Keep
per-process sampled maxima, medians and observed ranges where available,
and whole-process high-water marks as separate quantities. Unobserved
cells stay unobserved even when proof records confirm a proof route.
Do not sum process RSS. Exact peaks and total process-tree memory are
outside this experiment. Retain raw records, checker outputs and the
separate summary/visualization inputs.

**Retention confounder.** The fixture constructs its compact proof
payload after the timed verification closure, drops the original
reports, and keeps the compact payload live during commit and
migration through final journaling. Its memory and allocator carry-over
affect both arms. The matched comparison controls for that
instrumentation within the proof-bearing fixture. Comparison against
the earlier literal campaign cannot isolate a prover-only effect.

## Release identity and publication order

Build the two exact release test targets from the pinned subject
with Rust and Cargo 1.85.1 and one job. The successful preregistration
builds used an isolated release cache outside the measured campaign.
Cargo selected one optimized test executable per role. The
[machine-readable registration](proof-workload-registration.json) records
both checksums. A build interruption from storage exhaustion occurred
before any workload or control observation. The serial retry completed.

```sh
cargo +1.85.1 test --locked --release --no-run -j 1 --message-format=json \
  --manifest-path draft/build/server/Cargo.toml --test large_spg_migration
cargo +1.85.1 test --locked --release --no-run -j 1 --message-format=json \
  --manifest-path draft/build/library/Cargo.toml --test large_spg_package_audit
```

Select only the two executable paths reported by Cargo. Require both
digests to match `executables.migration` and `executables.audit` in
`proof-workload-registration.json`. The subject's successful
Cargo checks and functional smoke do not supply those release identities.
Confirm local tool versions and binary SHA-256s against the registration
material. The preflight reads Boogie 3.5.5.0 at the real configured
apphost, Z3 4.13.3 at the direct executable, and the .NET host under
`DOTNET_ROOT_X64` or `DOTNET_ROOT` with the uniquely installed
`Microsoft.NETCore.App 8.0.34` runtime. Managed assembly and full runtime
closure identity are outside these executable hashes. Verify observed
Boogie/Z3 evidence against the pinned role identities and record machine,
affinity and resource configuration.

Publish the completed amendment and JSON after the subject revision
and before publishing the separately reviewed harness revision.
Use the verified revision ancestry and exact file identities for the
observer, proof checker, driver and offline replay. The legacy
`--library` argument remains a CLI input and is not a measured
workload in this mode. Run the driver with explicit `--suite migration
--helper-discovery proc-stat --workload literal-shared-postcondition`,
`--subject-revision`, `--proof-amendment`, and `--harness-revision`.
The offline recheck also requires the three exact revision flags.
Run the control collector from the reviewed harness revision and retain
the command and raw controls digest before starting a measured workload.
Retain the registration separately from raw controls and workload records.
Start collection only after the registration and harness are published.
