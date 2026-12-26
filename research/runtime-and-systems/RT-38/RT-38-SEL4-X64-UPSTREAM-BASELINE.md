# RT-38 — Pinned seL4 x86-64 upstream proof inputs

**Status:** Source and session audit for [X64-M0](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension). The upstream replay remains open.

The [CSpec preprocessing replay](RT-38-SEL4-X64-CSPEC-INPUT.md) checks the preceding upstream C generation target in the default and one-domain PC99 configurations.
The [kernel configuration theory replay](RT-38-SEL4-X64-KERNEL-CONFIG.md) checks the separate target that generates `Kernel_Config.thy` for the abstract and design inputs.

The [X64 roadmap](RT-38-SEL4-X64-END-TO-END.md) starts by pinning and replaying the upstream PC99 abstract specification, executable design, and C refinement. The earlier [RISCV64 study](RT-38-SEL4-REFINED-LOOKUP-2026-11-24.md) supplies a release and prover baseline. This study tests which X64 sources and session definitions exist at those exact revisions, and whether their scope agrees with the upstream verified configuration. An Isabelle theorem declaration in source is a replay input. Its successfully checked theorem object would be the proof result.

The [seL4 17.0.0 manifest](https://github.com/seL4/verification-manifest/blob/f412116c93f43eb4d0726e3ddc06a5b42f2bb952/17.0.0.xml) retains the previously used l4v commit `12c300e75bb0ca0c82f76496fafacd7e614c0aba`, seL4 commit `62e345c240a15671484530b4e6e069ce266c28d7`, and the Isabelle2025-2 tag, resolved to `e64f55a6b7d0e803f73f13e346e7630f3f021dc8`. All ten source files were acquired from their exact revisions and matched to their Git blob identities obtained independently from GitHub repository metadata. The rendered configuration site returned CONNECT 403 on this host. The corresponding source was accessible at seL4/docs commit `97021d2f0b9458703d2254a34553a57f1f2ec3a1`.

```mermaid
flowchart LR
    M["Pinned release, source and prover"] --> A["ASpec and ExecSpec"]
    A --> H["Refine source states design refines abstract"]
    M --> C["CSpec and CRefine"]
    C --> F["X64 C theory states C refines design"]
    H --> S["X64 source states composition to abstract API"]
    F --> S
    D["Pinned published configuration"] --> Q["Check PC99 scope and fast-path exclusion"]
    S --> Q
```

The arrows show the source-declared layers and intended replay checks. The public documentation lists functional correctness at C level for X64, excludes the fast path and VT-x, and includes floating-point support. The PC99 platform page marks virtualization and IOMMU as supported platform features. These tags do not expand the verified configuration. [Pinned configuration source](https://github.com/seL4/docs/blob/97021d2f0b9458703d2254a34553a57f1f2ec3a1/projects/sel4/verified-configurations.md#intel-x64-x64) · [Pinned PC99 platform source](https://github.com/seL4/docs/blob/97021d2f0b9458703d2254a34553a57f1f2ec3a1/Hardware/X64.md).

The pinned regression descriptions identify ten targets across the specification and C workflows. The checker confirms that the first design proof session extends `BaseRefine`, which extends `AInvs`, and that `CRefine` extends `CBaseRefine`, which extends `CSpec`. In the theories, active source statements are:

| Declaration | Source statement |
| --- | --- |
| `refinement` | Executable design `ADT_H uop` refines abstract `ADT_A uop`. |
| `refinement2` | The X64 C view `ADT_C uop` refines `ADT_H uop`. |
| `seL4_refinement` | The same X64 C view refines `ADT_A uop` by composition. |
| `true_refinement` | An X64 kernel-global C view that takes a symbol table and `x64KSKernelVSpace_C` refines `ADT_H uop`. |

The X64 theory contains text for three fast-path declarations inside comments. Stripping nested Isabelle comments removes all three from active source. Counting names with a plain text search would accidentally include them. The [source receipt](SEL4-X64-UPSTREAM-BASELINE-01/evidence.json) retains exact propositions, lines, parent sessions, test definitions and identities. The available source statements do not establish an LLMLang implementation, a binary refinement, or additional policy guarantees.

## Replay availability

The pinned Isabelle container manifest declares 2,565,024,636 compressed bytes across its layers. The running workspace reached zero available bytes during partial download, and a concurrent verification fixture reported `ENOSPC`. The pull was interrupted and its partial download cleared. The workbench was absent from the managed Docker daemon afterward. Available workspace storage returned to about 317 MB at the follow-up check. No `ASpec`, `ExecSpec`, `Refine`, or `CRefine` X64 session was executed. The [availability record](SEL4-X64-UPSTREAM-BASELINE-01/availability.json) keeps the observed capacity, image digest, Docker version and explicit session dispositions apart from the source evidence.

A replay runner needs enough writable storage for the compressed image, extracted layers, source checkouts and proof heaps. Use the earlier [pinned workbench method](RT-38-SEL4-CAPABILITY-LOOKUP-ISABELLE-2026-11-24.md#upstream-replay-and-provenance) and generate the default non-MCS X64 configuration for PC99. Verify its actual FPU, VT-x and fast-path settings before recording the proof scope. Collect the official test results and preserve proof-checking options and failures with the exact configuration. Representative targets can be selected by running the upstream regression entry point from the pinned l4v checkout:

```sh
L4V_ARCH=X64 ./run_tests -j1 -f -v ASpec ExecSpec Refine CRefine
```

This invocation is the planned replay, separate from the source check performed in this study. Runtime work may start by reusing the upstream tools in isolation. A Lean import route would still need independently checked logic correspondence and exact artifact binding. The source survey does not change the proposed status of ADR-084 or any existing evidence policy.

The [public CI follow-up](RT-38-SEL4-X64-UPSTREAM-CI.md) binds six official successful X64 job records to the exact l4v commit and records the unavailable runtime configuration and per-session logs.

## Reproduce the source audit

Use CPython 3.12 and access to `raw.githubusercontent.com`. The [checker](SEL4-X64-UPSTREAM-BASELINE-01/check.py) independently hashes every retrieved Git blob and verifies the named declarations and platform fields. Both seed runs produced byte-identical receipts.

```sh
fixture=research/runtime-and-systems/RT-38/SEL4-X64-UPSTREAM-BASELINE-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" > "$out"
cmp "$fixture/evidence.json" "$out"
```

The diagram was checked against the pinned source scope. Hosted rendering was not checked.
