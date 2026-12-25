# RT-38 strict seL4 17.0.0 X64 PC99 refinement replay

**Criterion** `x64-m0-upstream-refinement/c3` remains open. The
six-hour wall budget expired while the upstream launcher was checking
`CKernel.Kernel_C`. Across the wave, nine Isabelle sessions completed
and the verified PC99 C input was generated. The C refinement chain
remains incomplete. [Final launcher receipt](receipt.json) ·
[All-attempt session dispositions](combined-sessions.json)

Later evidence: the [unsplit continuation](continuation-01/RESULT.md)
reached CBaseRefine. The [parent-heap split](split-01/RESULT.md)
built and reused the intermediate heap, but CBaseRefine ran out of
memory before a verdict. The [four-parent replay](split-02/RESULT.md)
checks the proposed boundaries against the pinned graph and records a
cold parser heap readback. Its [bounded retry](split-02/RESULT.md#bounded-retry)
verified a reusable prefix of 284 of 338 theories after CSpec and
stopped at the deadline in CNode. Criterion c3 remains open.

The [protocol](PROTOCOL.md) was published and independently read back
at [1413dd321938d2116d93df7d56411e91563ae61e](https://github.com/aivibeflow/LLMLang/commit/1413dd321938d2116d93df7d56411e91563ae61e)
before new observations. It fixes the independent replay and the
acceptance test. This wave tests the upstream functional refinement
for its declared PC99 scope. LLMLang kernel and binary correspondence
remain separate obligations. [Stage 6 criterion](../../../research-management/registry/stage-6.json) ·
[RT-38 roadmap](../RT-38-SEL4-X64-END-TO-END.md)

## Exact subject and proof controls

The release is seL4 17.0.0, with l4v
`12c300e75bb0ca0c82f76496fafacd7e614c0aba`, seL4
`62e345c240a15671484530b4e6e069ce266c28d7`, and
Isabelle2025-2 `e64f55a6b7d0e803f73f13e346e7630f3f021dc8`.
The verified amd64 OCI manifest is
`sha256:9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc`.
A digest-verified extraction of its final workbench layer supplied
the exact shipped Pure and HOL heaps. Four Isabelle ROOT hashes
matched the pinned source archive. The first launcher started
with an empty l4v user heap directory. Later invocations reused
only the fresh local heaps checked by digest.
[Release manifest](release-17.0.0.xml) · [Tree and version pins](subjects.json) ·
[Workbench diagnostics](workbench.log) · [System heap identities](system-heaps.sha256) ·
[Final l4v heap identities](replay-heaps-final.sha256)

The native profile was X64, verified non-MCS PC99, 16 domains,
XSAVE, and VT-x disabled. The actual generated configuration still
enables the fast path. The selected upstream X64 refinement statements
exclude it. All 72 selected design and machine theories matched the
previous byte inventory. The fourth launch generated the 826,461-byte
C input and the 12,180-byte UMM file. The C input matched the prior
800,158-byte normalized projection after substituting the exact
source and build root only in preprocessor line markers.
[Design and configuration identities](pc99-design-coverage.json) ·
[C and UMM identities](c-input-coverage.json) ·
[StrictC grammar digests](cparser-generated-digests.log)

The workbench checked a valid HOL proof and rejected the false one.
The first control wrapper failed to recognize the expected
unsolved-goal wording. The corrected matcher repeated both controls
in clean directories. Both strict global proof options were false,
and all permissive environment selectors were absent. The empty
document variant list suppressed presentation while the ordinary
session targets ran. The occurrences of `Skipping theories` with
undefined permissive conditions refer to the excluded ROOT
alternatives. The strict top-level entries completed for AInvs
and Refine. [Control summary](controls-summary.log) ·
[First control trace](first-control-guard/) · [Final upstream log](replay.log)

## Session coverage and resource limits

| Attempt | Passed regression steps | Terminal observation |
| --- | ---: | --- |
| 01 | 6 / 16 | Two-thread `AInvs` hit the 16 GiB cgroup limit. Poly/ML was killed. |
| 02 | 8 / 16 | One thread, serial proof scheduling, and a 2 GiB Java heap completed `AInvs` and `BaseRefine`. The cgroup killed Poly/ML during `Refine.ArchEmptyFail`. |
| 03 | 11 / 16 | With a 12,200 MB Poly/ML heap limit, `Refine`, `ExecSpec`, `Simpl-VCG` and `CParser` completed. C input generation stopped on missing xmllint and a Python path that excluded Jinja2. |
| 04 | 12 / 16 | Local tool recovery enabled C generation. The wall timer expired with `CKernel.Kernel_C` active. The launcher exited 124. |

The independently parsed regression and import graph covered all
16 preregistered test names, 21 local session declarations and four
explicit external references. The removed-CParser control rejected
CRefine. Separate receipt readback rejects an omitted session, a
duplicate step, an altered verdict, a wrong architecture, or a wrong
revision. The Isabelle transcript records additional implicit
workbench dependencies separately.
[Selector](selector.log) · [Source graph](source-roster.json) ·
[Receipt controls](receipt-controls.json)

- **Sessions with finish markers** `Word_Lib`, `Lib`, `ASpec`,
  `AInvs`, `BaseRefine`, `Refine`, `ExecSpec`, `Simpl-VCG`,
  and `CParser`.
- **Session started without a finish** `CKernel`. Its imported
  theories have separate progress markers. Its `Kernel_C` theory
  began before the timer, with no observed completion.
- **Required sessions without execution** `CSpec`, `CBaseRefine`,
  and `CRefine`.

~~~mermaid
flowchart LR
    H["Pinned Pure and HOL heaps"] --> A["ASpec and AInvs completed"]
    A --> R["BaseRefine and Refine completed"]
    R --> E["Standalone ExecSpec completed"]
    E --> P["Simpl-VCG and CParser completed"]
    P --> G["Exact PC99 C input and UMM generated"]
    G --> K["CKernel started, wall limit expired"]
    K --> C["CSpec, CBaseRefine and CRefine pending"]
~~~

The diagram follows the measured regression order. The ledger keeps
heap parents, imports and separate session builds distinct. Refine
finished in 2 hours 46 minutes 24 seconds of Isabelle elapsed time.
The fourth invocation ended at 14:58:03 UTC, six hours after the
first launcher start. The timeout did not produce JUnit. The raw
log records all 12 completed regression rows and the start of CKernel.
A surviving CKernel Poly/ML child was stopped after the configured
budget expired. Cgroup OOM and OOM-kill counts remained at two,
both from the earlier attempts. Disk remained available.
[Attempt 01](attempt-01/receipt.json) · [Attempt 02](attempt-02/receipt.json) ·
[Attempt 03](attempt-03/receipt.json) · [Attempt 04](receipt.json) ·
[Timeout cleanup](proof-timeout-cleanup.log) · [Resources](resources.svg)

The installed task-local xmllint and restored Python path passed the
upstream XML schema control and fixed the native generation failure.
The Scala session manager subsequently reported a missing source
entry for the literal `$L4V_ARCH` form of the generated C path.
The independent symbolic-path probe read identical bytes through
both paths and showed that registering the existing X64 build
directory makes the two keys match. That setting was tested only in
the probe. The active CKernel invocation continued, and its overall
result remained unobserved when the timer expired. The indexing
diagnostic and the time limit are distinct observations.
[Native tool correction](c-kernel-remedy.log) ·
[Unregistered path probe](c-file-symbolic-probe-none.log) ·
[Registered path probe](c-file-symbolic-probe-alias.log) ·
[Final memory counters](c-retry-memory-events-final.txt)

## Theorem coverage and next test

A separate read-only inspection resolved the interpreted theorem
`Refine.refinement` from the fresh Refine heap
`543611b478e1a91f4d32c6ec8b8af068f2be609fb00d2d98363b5d9a3d367ec1`.
Its proposition is the executable design `ADT_H` refining abstract
`ADT_A`. Isabelle reported `skip_proof=false` and 26 immediate named
dependencies. The retained transitive theorem nodes included the
explicit initialization axioms `KernelInit_AI.akernel_init_invs`
and `KernelInit_R.init_refinement`. Proof detail level was zero,
so this observation covers the retained theorem dependencies and
oracle information.

The object also reports one transitive oracle,
`Code_Generator.holds_by_evaluation`. It remains a trust dependency
of the checked object. The initial witness had a cartouche syntax
error. After correction, its zero-oracle acceptance check rejected
the nonzero oracle count. The readback witness then recorded the
actual oracle separately from the skip flag, preserving both the
failed acceptance check and the unchanged Refine heap.
[Structured theorem evidence](design-witness/verified.json) ·
[Raw Isabelle export](design-witness/Refine.refinement.yxml) ·
[Initial witness diagnostic](design-witness-initial/design-witness.log) ·
[Oracle rejection diagnostic](design-witness-oracle-guard/design-witness.log)

The C theorem objects `refinement2`, `seL4_refinement` and
`true_refinement` remain unavailable. The next discriminating test
is an exact CKernel invocation with the independently checked
symbolic-directory setting and enough elapsed time for CKernel to
return a session verdict. Verify the same generated C and UMM hashes
and the same strictness, then advance through CSpec, CBaseRefine
and CRefine and run the four-object witness. A fresh worker needs
either an independently reproduced strictly built prefix or verified
transfer of the corresponding exact heaps. The branch retains their
identities and the observations from this worker.
[Reproduction and independent readback](REPRODUCE.md)
