# Strict PC99 C-chain continuation result

**CKernel and CSpec passed. The worker hit its memory limit during
CBaseRefine.** CRefine and the four-object witness did not run, so
`x64-m0-upstream-refinement/c3` remains open.
[Terminal receipt](terminal-receipt.json)

This was one separately preregistered attempt on the existing free
worker, with one Isabelle job and one proof thread. The launch check
verified the byte-identical sources, runtime, generated inputs and
strict prefix, then copied the pinned heaps and databases into a
fresh Isabelle user home. Each no-build check identified exactly one
pending target. The only isolated settings addition was the checked
symbolic directory. The original six-hour attempt retains its own
record, including its two OOM events and missing CKernel verdict.
[Protocol](PROTOCOL.md) · [Launch verification](launch-receipt.json) ·
[Original replay](../REPORT.md)

| Stage | Observed disposition |
| --- | --- |
| CKernel | Exit 0 and an Isabelle finish marker at 1:05:40 session elapsed. The `Kernel_C` theory completed, along with its C file installation. The earlier source-index diagnostic did not recur. The new heap and successful session database were verified. |
| CSpec | Exit 0 and an Isabelle finish marker at 1:01:48 session elapsed. The strict `Substitute`, `KernelInc_C` and `KernelState_C` theories finished. The new heap and successful session database were verified. |
| CBaseRefine | Interrupted by the first new cgroup OOM event at 11,189.74 seconds cumulative elapsed. This invocation emitted 174 theory completion markers. Its final unfinished theory marker was `AInvs.ArchSchedule_AI`. The session has no completed heap or verdict row. |
| CRefine and witness | Unrun because CBaseRefine lacked a verdict. |

[CKernel verdict](ckernel-receipt.json) · [CSpec verdict](cspec-receipt.json)

The cgroup OOM and OOM-kill counters each increased from 2 to 3.
The largest periodic memory sample was 17,173,655,552 bytes against
a 17,179,869,184-byte cgroup limit. The driver terminated the active
Isabelle process group when it detected the event. Its process exit
was `-15` and the supervisor exited 1. This records a resource stop,
with no Isabelle proof failure observed. Available disk at stop was
25,289,498,624 bytes. Final checks matched the original prefix
inventory and the generated C, UMM and 72 design/machine receipts.
The underlying logs and binary artifacts stay on the worker.
[Resource samples](resources.csv) · [Original-prefix recheck](post-run-prefix-check.json)

The `CBaseRefine` dependency closure included `Refine`, `CorresK`
and `AutoCorres`. Isabelle checked import theories in the context
of the selected session. For example, the log records completion
of `AutoCorres.AutoCorres`, `Lib.CorresK_Method` and
`CBaseRefine.L4VerifiedLinks`. This represents imported theory
progress. The only new completed standalone sessions are CKernel and
CSpec. Strict ROOT alternatives were selected with permissive flags
absent. The terminal ledger keeps each theory marker separate from
its session verdict. [Terminal receipt](terminal-receipt.json)

The selected scope remains the pinned seL4 17.0.0 functional
refinement at C level for X64 verified non-MCS PC99, 16 domains,
XSAVE and VT-x disabled. The generated native input still enables
the fast path, while the active upstream theorem statements concern
the non-fast-path semantics. The remaining C-level objects are
`Refine_C.refinement2`, `Refine_C.seL4_refinement` and
`Refine_C.true_refinement`. Their retained oracle, skip and
initialization metadata remain unobserved. The unchanged prior
`Refine.refinement` object reported `skip_proof=false`, the
`Code_Generator.holds_by_evaluation` oracle and two named
initialization axioms. The earlier strict refusal remains recorded.
[Pinned upstream scope](../../RT-38-SEL4-X64-UPSTREAM-BASELINE.md) ·
[Prior theorem readback](../design-witness/verified.json) ·
[Prior strict oracle refusal](../design-witness-oracle-guard/design-witness.log)
