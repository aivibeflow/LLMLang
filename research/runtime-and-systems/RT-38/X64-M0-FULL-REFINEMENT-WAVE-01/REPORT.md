# RT-38 strict release-pinned PC99 replay checkpoint

**Criterion** `x64-m0-upstream-refinement/c3` remains open. The complete
strict replay has completed through Refine, standalone ExecSpec,
Simpl-VCG and CParser. C input generation has passed and CKernel
is building. [Protocol at
1413dd321938d2116d93df7d56411e91563ae61e](https://github.com/aivibeflow/LLMLang/blob/1413dd321938d2116d93df7d56411e91563ae61e/research/runtime-and-systems/RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/PROTOCOL.md)

The exact seL4 17.0.0 l4v and kernel trees were used on a disposable
Linux amd64 worker. The Isabelle2025-2 workbench was extracted from
the digest-verified final OCI layer. Four workbench ROOT digests and
the shipped Pure and HOL heaps were recorded. The valid HOL fixture
passed and the false fixture exited with an unsolved goal. The first
control wrapper failed to recognize the wording of that expected
diagnostic. A clean control repeat confirmed both outcomes after the
diagnostic recognition was corrected.
[Workbench receipt](workbench.log) · [Heap digests](system-heaps.sha256) ·
[Control results](controls-summary.log) · [First control trace](first-control-guard/)

The first attempt completed six regression steps before the AInvs resource failure. Isabelle completed
`Word_Lib` in 149 seconds and `Lib` in 242 seconds. The kernel
configuration, design generation and ASpec metadata preparation also
passed. `ASpec` finished in 233 seconds, including
`ASpec.Syscall_A`, with a fresh heap. `AInvs` had started.
`ExecSpec` theory names in the ASpec transcript identify imports.
The separate ExecSpec, Refine and CRefine sessions had yet to start at the first checkpoint.
[Checkpoint heap digests](replay-heaps-checkpoint.sha256)
[Raw progress](replay.log) · [Session and regression receipt](receipt.json)

The independent configuration reader found verified non-MCS PC99,
16 domains, and VT-x disabled in the generated CMake and Isabelle
inputs. All 72 selected generated design and machine theories match
the earlier byte and SHA-256 inventory. The build configuration has
fastpath enabled. The previously identified top-level X64 refinement
statements exclude the fast path.
[Generated input snapshot](generated-inputs-after-ASpec-start.log) ·
[Independent design and configuration comparison](pc99-design-coverage.json) ·
[Pinned theorem scope](../RT-38-SEL4-X64-UPSTREAM-BASELINE.md)

```mermaid
flowchart LR
    HOL["Pinned Pure and HOL heaps"] --> W["Word_Lib finished"]
    W --> L["Lib finished"]
    P["Exact PC99 input generation passed"] --> A["ASpec finished"]
    L --> A
    A --> R["AInvs and BaseRefine finished"]
```

The graph depicts the checkpoint. The raw progress log and receipt
distinguish imported theories, finished sessions and regression steps.
The tool independently rederived the expected 21 local declarations
and four external references. A separate receipt readback rejects an
omitted session, duplicated regression row, changed result, wrong
revision or wrong architecture. The launcher also rejected CRefine
when CParser was removed in the selector control.
[Source graph](source-roster.json) · [Receipt controls](receipt-controls.json) ·
[Resource samples](resource-samples.csv) · [Resource plot](resources.svg) ·
[Reproduction](REPRODUCE.md)

No result for the complete chain or for theorem-object dependencies
is available at this checkpoint. The next measurement is the verdict
of the strict upstream launcher and its selected sessions. If the
launcher succeeds, inspect the exact top-level theorem objects in
the replay heaps.

## First attempt stopped at the memory limit

The two-thread attempt finished six of the 16 regression steps.
`AInvs` ran for 480 seconds before the 16 GiB cgroup killed its
Poly/ML process. Make reported error 137 and the fail-fast launcher
exited 1. The cgroup recorded one OOM event and one OOM kill.
JUnit records `AInvs` as failed and the nine remaining tests as
cancelled or blocked by failed dependencies. The `AInvs` theory
milestones are partial processing evidence. No AInvs heap was
produced. [First attempt receipt](attempt-01/receipt.json) ·
[Raw proof log](attempt-01/replay.log) · [JUnit](attempt-01/junit.xml) ·
[Memory events](attempt-01/memory-events-after.txt)

The retry uses the same overall wall-time budget and on
the same pinned sources and strict proof options. It uses one
Isabelle thread, serial proof scheduling, and a 2 GiB Java heap.
At retry start, Word_Lib and ASpec were the only target heaps available for reuse. Both matched the recorded digests.
[Retry settings](retry-effective-options.log) ·
[Heap readback](retry-inherited-heaps.log) · [Retry launcher](run-retry.sh)


At the 2026-12-20T10:45:42+00:00 snapshot, `AInvs` has completed in 5,010 seconds
of Isabelle elapsed time with 84 completed AInvs namespace
theories, including the unconditional `AInvsToplevel_AI` entry.
The fresh AInvs heap is recorded in the [heap digest receipt](replay-heaps-checkpoint.sha256).
The first attempt's skipped-alternative diagnostics correspond to
undefined permissive ROOT conditions. The retry processed and
completed the ordinary top-level theory.

Peak sampled current cgroup memory through the retry snapshot was
16,731,066,368 bytes (15.58 GiB). The lifetime peak also
covers the first attempt. No additional cgroup OOM event was
recorded. `BaseRefine` is building. The top-level refinement
theorems remain uninspected.
[Retry raw trace](replay.log) · [Retry memory events](retry-memory-events-checkpoint.txt) ·
[First-attempt resource plot](attempt-01/resources.svg) ·
[Dependency tool versions](dependency-tool-versions.log)


## Second attempt stopped during Refine

The single-thread attempt passed eight of the 16 regression steps
and built the `AInvs` and `BaseRefine` heaps. BaseRefine finished in
468 seconds of Isabelle elapsed time. The same 16 GiB cgroup then
killed Poly/ML while Refine was checking `Refine.ArchEmptyFail`.
The Refine regression reported a failure after 710 seconds wall
time, and the fail-fast launcher exited 1. Cgroup OOM events and
kills each increased from one to two. The seven later regression
steps had yet to execute.
[Second attempt receipt](attempt-02/receipt.json) ·
[Second attempt JUnit](attempt-02/junit.xml) ·
[Heap digests](attempt-02/fresh-heaps.sha256) ·
[Resource plot](attempt-02/resources.svg)

The next attempt retains the one-thread strict settings and places
an explicit bound on Poly/ML heap growth. The amendment was published
and checked on the branch before the launcher started. All four
earlier local heaps passed the digest check. The attempt continues
within the original six-hour budget.
[Amendment at bc6bc545](https://github.com/aivibeflow/LLMLang/blob/bc6bc545d27bfea744f3bc68fc18bb64615149ff/research/runtime-and-systems/RT-38/X64-M0-FULL-REFINEMENT-WAVE-01/REFINE-RESOURCE-RETRY.md) ·
[Heap readback](refine-retry-inherited-heaps.log) ·
[Bounded launcher](run-refine-retry.sh)


## Heap-capped Refine completion

At 2026-12-20T13:55:23+00:00, Isabelle had completed `Refine` in 2 hours 46
minutes 24 seconds of Isabelle elapsed time. The regression
launcher reported Refine passed. The log contains 73 completed
Refine namespace theories, including `Refine.Refine` and the
unconditional `RefineToplevel_R`. Isabelle saved a new Refine heap.
No additional cgroup OOM event was recorded in this attempt through
the checkpoint.

Across the wave, the sessions with actual Isabelle finish markers
are `Word_Lib`, `Lib`, `ASpec`, `AInvs`, `BaseRefine`, and
`Refine`. The launcher is now building standalone `ExecSpec`.
The C-side sessions and theorem-object dependency inspection remain
pending. The completed source-level theory containing the
abstract-to-design theorem is evidence of theory processing.
The captured heap is the input to the separate theorem-object check.
[Live progress snapshot](replay.log) · [Coverage receipt](receipt.json) ·
[Heap digests](replay-heaps-checkpoint.sha256) ·
[Memory counters](refine-retry-memory-events-checkpoint.txt)

Three snapshots of the existing Poly/ML process's exported counters
span 90 seconds at the end of `CSpace_R`. User CPU time increased by
86.366 seconds outside garbage collection and by 3.085
seconds during garbage collection. The last sample straddles the
transition into `ArchCSpace_R`. These counters sample one interval
and give no overall proof or garbage collection time estimate.
[Raw Poly/ML counters](refine-polyml-counters-with-dir.csv) ·
[Read-only sampler](sample-polyml-stats.sh)


## Executable specification and C input completed

The same heap-capped run finished standalone `ExecSpec` in
616 seconds, `Simpl-VCG` in 167 seconds, and `CParser` after generating
the three StrictC grammar files with MLton. The third launcher passed
11 of 16 tests before `c-kernel` stopped in C prerequisite generation.
The host did not have xmllint, and `isabelle env` selected a Python
interpreter outside the task virtual environment that lacked Jinja2.
The launcher cancelled or blocked the four downstream proof
regression tests. No new cgroup OOM event was recorded.
[Third attempt receipt](attempt-03/receipt.json) ·
[Third attempt JUnit](attempt-03/junit.xml) ·
[StrictC generated inputs](cparser-generated-digests.log)

The fourth launcher kept the same strict and heap settings. Task-local
xmllint and the restored interpreter path passed the actual upstream
syscall XML schema control under `isabelle env`. The launcher read
back the hashes of all eight local heaps from preceding successful
builds and passed the `c-kernel` target without waiting for another
proof rebuild.
[Tool correction and control](c-kernel-remedy.log) ·
[Inherited heap check](c-kernel-retry-inherited-heaps.log)

The generated PC99 C translation unit is byte-identical to the raw
preprocessor output. Its 800,158-byte normalization has the prior
CSpec input audit's exact SHA-256. This normalization substitutes only
the two sandbox roots in preprocessor line markers. The upstream UMM
type file now exists and its raw length and digest are retained.
`CKernel` is building at this checkpoint. CSpec, CBaseRefine, CRefine
and theorem-object coverage remain pending.
[C input and UMM identities](c-input-coverage.json) ·
[Generated inputs](generated-c-inputs-checkpoint.log) ·
[Live progress checkpoint](replay.log)

## CKernel session-manager path diagnostic

The fourth invocation reached `CKernel.Kernel_C`. Isabelle's Scala
session manager reported a missing source entry with a literal
`$L4V_ARCH` path. The Poly/ML prover remained active and the launcher
had yet to report a CKernel verdict. The diagnostic concerns the
Scala source-blob lookup for a loaded theory. It is not a theorem
failure or a session-completion receipt.
[Fourth-attempt transcript](replay.log)

A separate read-only probe on the same workbench shows that
`File.symbolic_path` produces different source keys for the literal
architecture variable path and its expanded X64 path, even though
the paths read identical C bytes. Registering the existing X64
generated-input directory as an Isabelle symbolic directory makes
the two keys identical while preserving the input bytes. The probe
does not alter the active proof process or the checkout. Applicability
of the alias to a new full CKernel build awaits an executed result.
[Scala probe](c-file-symbolic-probe.scala) ·
[Unregistered directory result](c-file-symbolic-probe-none.log) ·
[Registered directory result](c-file-symbolic-probe-alias.log) ·
[Isolated probe settings](c-file-symbolic-probe-isabelle-settings)
