# RT-38 strict release-pinned PC99 replay checkpoint

**Criterion** `x64-m0-upstream-refinement/c3` remains open. The complete
upstream launcher is still running at this checkpoint. [Protocol at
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

The launcher's first six regression steps passed. Isabelle completed
`Word_Lib` in 149 seconds and `Lib` in 242 seconds. The kernel
configuration, design generation and ASpec metadata preparation also
passed. `ASpec` finished in 233 seconds, including
`ASpec.Syscall_A`, with a fresh heap. `AInvs` had started.
`ExecSpec` theory names in the ASpec transcript identify imports.
The separate ExecSpec, Refine and CRefine sessions had yet to start.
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
    A --> R["AInvs in progress, later refinement and theorem inspection pending"]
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

A retry is running under the same overall wall-time budget and on
the same pinned sources and strict proof options. It uses one
Isabelle thread, serial proof scheduling, and a 2 GiB Java heap.
Only the Word_Lib and ASpec heaps built in the first attempt are
available for reuse. Both match the recorded digests.
[Retry settings](retry-effective-options.log) ·
[Heap readback](retry-inherited-heaps.log) · [Retry launcher](run-retry.sh)


The retry snapshot at 2026-12-20T09:45:53+00:00 has 38 distinct completed
`AInvs` namespace theory markers, including `ArchVSpace_AI` and
`Retype_AI`. Peak sampled current cgroup memory through the snapshot
was 10,862,604,288 bytes (10.12 GiB). The lifetime peak
retains the first attempt. No additional cgroup OOM event was recorded.
The retry still has no AInvs session finish or theorem-object verdict.
[Retry raw trace](replay.log) · [Retry memory events](retry-memory-events-checkpoint.txt) ·
[First-attempt resource plot](attempt-01/resources.svg) ·
[Dependency tool versions](dependency-tool-versions.log)
