# Preregistered U135 sampled stage RSS protocol

**Study** — `unified-spg-scale`, criterion `c1` in the [research registry](../../../research-management/registry/stage-4.json).

**Status** — Proposed protocol. No new observations. The [earlier report](../ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md) and sample files retain their historical metrics.

Can read-only Linux sampling associate observed test-process resident memory with each existing U135 stage and report verifier helper observations separately?

Confirm the protocol's full Git SHA on the shared branch before collecting any control or workload observation. Publish the observation-only harness in a separate reviewed revision before collection. Publish changes to metrics, fixtures or decision rules before rerunning affected cells. Preserve `samples.json` and `package-text-samples.json`.

## Subject and roster

Use implementation commit `a5f281104e367bb13d2d644b0a1e0d1b3d683dce` and its locked dependencies. Use the existing [library chain](https://github.com/aivibeflow/LLMLang/blob/a5f281104e367bb13d2d644b0a1e0d1b3d683dce/draft/build/library/tests/large_spg_scale.rs) and [legacy migration fixture](https://github.com/aivibeflow/LLMLang/blob/a5f281104e367bb13d2d644b0a1e0d1b3d683dce/draft/build/server/tests/large_spg_migration.rs) at seed 0. Preserve the correctness assertions, production calls, binary save mode, server store and verification route. The observation code may add a boundary around the existing `commit_workspace` invocation. Record both source revisions and the executable digests.

| Suite | Sizes | Stages in program order |
| --- | --- | --- |
| Library | 100, 1,000, 5,000 functions | `fixture_authoring`, `fixture_stamp_publication`, `graph_admission`, `closure_projection`, `closure_validation`, `version_hash`, `body_index_build`, `body_index_rebuild`, `package_save`, `package_load`, `package_equality` |
| Migration | 100, 2,000, 5,000 generated functions plus one entry | `server_open`, `authoring_create`, `authoring_apply`, `verification`, `authoring_commit`, `migration`, `migrated_load` |

Run three paired rounds with fresh test processes and fixture state. A pair consists of one instrumented stage run and one control with stage markers and the external sampler disabled, using the original whole-process metric. Iterate in the listed suite and size order. Run the instrumented arm first in rounds 1 and 3 and second in round 2. Use one Linux x86-64 host and serial execution. Record ordinary OS page-cache behavior as uncontrolled. Compile and check tool availability outside the measured runs. Preserve each stage's order and live inputs within an attempt. Both arms may retain the package and emit audit counts and identities after the last memory reading.

## Measurement

```mermaid
flowchart LR
    Test[Test process] --> Marks[Stage start and end on monotonic clock]
    Test --> Children[Existing verifier descendants]
    Sampler[External read-only sampler] --> Parent[Read test PID RSS]
    Sampler --> Helper[Read observed verifier PID RSS]
    Marks --> Join[Join samples wholly inside each stage]
    Parent --> Join
    Helper --> Join
```

At the existing stage boundaries, record the stage identifier and start and end times with Linux `CLOCK_MONOTONIC` in nanoseconds. Use the same clock for the observer. Preallocate an in-process marker buffer and write the marker journal after the final stage. The test executes the original closure without contacting the observer. Boundaries include the work already inside each timed closure. Add the same exact boundary around `commit_workspace`. Report marker overhead and stage timing with the instrumented run.

Launch the test as a direct child of an external observer and sample the known test PID's `VmRSS` from `/proc/<pid>/status` at a target period of 2 ms. Record the monotonic timestamps immediately before and after each read, the RSS in Linux KiB, and the PID and start-time identity from `/proc/<pid>/stat`. Use absolute monotonic deadlines. If a deadline is missed, record the gap and skip expired deadlines. Join a reading to a stage only if its entire read bracket is strictly within that stage and the PID identity still matches. Reject a journal with overlapping stages or inconsistent times. Keep crossing and outside-stage readings in the raw record, with no stage assignment.

Report each stage's sample count, first and last readings, maximum assigned reading, and a conservative maximum interval between observations. For adjacent reads use the earlier bracket start and later bracket end. Include the intervals from the stage start to the first bracket end and from the last bracket start to the stage end. Report an interval with zero assigned samples as unsampled. Use the first reading as the first observed RSS, with its delay from the stage start. The maximum is a sampled lower bound on the maximum of the kernel-reported RSS over the interval. A stage between two readings may allocate and release pages without raising either observed value. This method also inherits Linux RSS accounting error and cannot attribute pages to an operation, measure an allocator or compute simultaneous process-tree memory. Preserve the control's original whole-process HWM as a different metric.

In the instrumented migration arm, discover descendants separately at a target period of 10 ms using read-only process-parent traversal, including each visited process's task children. Read RSS with the same bracket rule. Verify the process start time and observed parent chain around attribution. Match Boogie and Z3 roles by the expected executable or, for Boogie hosted by .NET, by both the observed host executable and exact Boogie command-line target. Record tool paths and binary identities outside the run. Keep only the role match and ancestry evidence needed in the retained record. Do not wrap verifier commands or change their arguments, environment, cache behavior or executable selection. Record a disappearing PID, inconsistent ancestry, unreadable metadata, ambiguous role or unseen expected invocation as unavailable, with the reason. Record each identified process separately by PID and start time. Descendants can start and exit between discovery passes or be reparented. This is an observational subset of verifier invocations with no reliable claim about the process tree's completeness. Keep helper results separate from test RSS and never add their sampled maxima.

## Controls and decision rule

Run the controls before workload collection. Use a separate small executable with anonymous `mmap`, a volatile write on every page and `munmap`. Save its requested sizes and page size so the checker can compute the expected resident-page increments independently. Use control-only pipe handshakes to hold mappings across confirmed reads and to arrange one complete allocation and release between reads. The workload uses the free-running observer and has no such handshakes.

| Control | Required result |
| --- | --- |
| Prior peak separation | Hold 64 MiB in the first marked parent stage until an interior sample has been taken, then release it and hold 8 MiB during a second stage until another interior sample. Relative to the pre-touch reading, the first increase must reach 56 MiB and the second 4 MiB. The second stage's sampled maximum must be at least 32 MiB below the first. Injecting the first stage's maximum as a second-stage sample must fail the independent bracket check. |
| Helper isolation | Launch a child that touches and holds 48 MiB while the parent waits. Require a recorded helper increase of at least 40 MiB from its pre-touch reading and an increase below 8 MiB in the parent. Independently read the live helper's status while it is held and require the helper sample within 4 MiB of that reading. Release and reap the child. |
| Short-lived peak | After a confirmed read, touch and release a 16 MiB mapping before the observer is allowed its next read. An independent synchronous status read while the mapping is resident must record an increase of at least 12 MiB. The observer's two bracketing readings must both miss at least 8 MiB of that increase. This falsifies any interpretation of sampled RSS as a complete per-stage peak. Mark the independent read separately and exclude it from the sampler's result. |
| Fixture match | Both arms must pass the original assertions. Independently check row counts and selected publication identity from the saved package data. Require the declared ordered stage roster in the instrumented arm and the original stage keys in the whole-process control. Match seed and sizes. Keep all valid observations regardless of time or memory. |

A checker separate from the observer must recompute assignments, maxima, coverage and control thresholds from raw marker and read brackets. It must reject a synthetic crossing bracket as well as the injected previous-stage reading. Failed controls, invalid journals and paired semantic mismatches prevent the stage-attribution claim. For each suite, stage and size, publish the number of attempts with at least one interior sample out of three. A stage with incomplete sampling remains a reported gap, without substituting another stage's RSS or a whole-process peak. Missing helper attribution limits the helper observation independently of test-process coverage.

## Execution and publication

The follow-up needs Linux with readable process status and ancestry information, Python 3, Rust/Cargo 1.85.1, Boogie 3.5.5 with its matching .NET runtime and Z3 4.13.3. Record CPU and affinity, kernel, page size, memory limit, tools and their binary identities. Use the existing release cache with one Cargo job, without retaining a second target tree. The cached library executable occupies about 11 MB and the existing historical data and charts about 0.3 MB. Reserve 32 MiB for all retained journals, compressed raw observations, logs and output artifacts. Fold each completed run's temporary package into its exact identity and structural audit record, keeping at most one run's package on disk. Cap in-flight run storage at 128 MiB inclusive of raw output. Check available disk before prebuild and each run and stop while at least 256 MiB remains free. This is a budget for extra artifacts over the cache, with build headroom determined by the real preflight and free-space guard.

Budget 30 minutes for prebuild, 180 seconds per workload attempt, 30 minutes for observations and a runner with at least 4 GiB available memory. Allow only interruption retries, once per cell and up to three total, and retain every failed and retried attempt. End an attempt as incomplete when it exhausts a budget. Changing limits requires a protocol amendment.

After protocol publication, the baseline can be built as follows. Build the reviewed observation revision with the same flags and targets. Choose the exact test executables from the Cargo `compiler-artifact` messages. Run them directly so Cargo is outside the measured process. The observation revision will supply the sampling runner and marker switch. It must preserve the baseline child command and environment except for instrumentation and output destinations.

```sh
cargo +1.85.1 test --locked --release --no-run -j 1 --message-format=json \
  --manifest-path draft/build/library/Cargo.toml --test large_spg_scale
cargo +1.85.1 test --locked --release --no-run -j 1 --message-format=json \
  --manifest-path draft/build/server/Cargo.toml --test large_spg_migration

# Set the test paths and the existing verifier environment, then apply the roster.
# Give each attempt a fresh run directory and result file.
LLMLANG_LARGE_SPG_N=100 LLMLANG_LARGE_SPG_SEED=0 \
  LLMLANG_LARGE_SPG_REVISION=a5f281104e367bb13d2d644b0a1e0d1b3d683dce \
  LLMLANG_LARGE_SPG_RESULTS="$work/library.jsonl" \
  timeout -k 10s 180s "$library_exe" --ignored --exact large_spg_scale_surfaces --test-threads=1
LLMLANG_LARGE_SPG_N=100 LLMLANG_LARGE_SPG_SEED=0 \
  LLMLANG_LARGE_SPG_REVISION=a5f281104e367bb13d2d644b0a1e0d1b3d683dce \
  LLMLANG_LARGE_SPG_RESULTS="$work/migration.jsonl" \
  timeout -k 10s 180s "$migration_exe" --ignored --exact large_spg_migration_scale --test-threads=1

# The reviewed observer supplies the marker path to the child.
LLMLANG_LARGE_SPG_N=100 LLMLANG_LARGE_SPG_SEED=0 \
  LLMLANG_LARGE_SPG_REVISION=a5f281104e367bb13d2d644b0a1e0d1b3d683dce \
  LLMLANG_LARGE_SPG_RESULTS="$work/migration-instrumented.jsonl" \
  timeout -k 10s 180s python3 "$observer" --parent-period-ms 2 --helper-period-ms 10 \
  --markers "$work/migration-markers.jsonl" --samples "$work/migration-rss.jsonl" \
  -- "$migration_exe" --ignored --exact large_spg_migration_scale --test-threads=1
```

Retain raw attempt and control records, commands, exit statuses, role and stage identities, fixture and publication identities, tool provenance and omissions. Publish compressed raw observations, the independent checker and chart script separately. Report median and observed min–max for available per-run sampled maxima with their coverage, and describe sampling gaps. Chart first observed and maximum sampled RSS against input size, mark unsampled stages, and show the original whole-process HWM in a separate panel. The control thresholds calibrate the observation mechanism and set no product performance target.

This protocol supplies partial evidence for registry criterion `c1` only where stage sampling yields coverage. Exact peaks, uncovered stages, wide graphs, other stores, concurrent runs, allocator attribution and algorithmic full rescans require separate evidence. The wider U135 acceptance criterion remains open.
