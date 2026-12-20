# RT-38 exact X64 ExecSpec cold-input qualification

**Study** `X64-EXECSPEC-COLD-INPUT-01` · `x64-m0-upstream-refinement/c3` open
**Protocol** [scope and falsifiers](protocol.md) frozen at `3b748863aec15dd4726e6cbe57e92661739ffe60`
**Evidence** [dependency and resource audit](evidence.json) ·
[fresh preparation 1](preparation-first.json) · [fresh preparation 2](preparation-second.json) ·
[upstream selector output](upstream-execspec-dry-run.log)

## First real release session with generated X64 inputs

Can the exact Isabelle2025-2 workbench attempt a useful release-pinned
upstream X64 session before the entire refinement closure? Of the four
planned named targets, `ExecSpec` has the smallest declared local
session closure. It needs seven local sessions, while ASpec needs eight,
Refine twelve, and CRefine twenty-one. Its closure comprises
Basics, Eisbach_Tools, ExecSpec, Lib, ML_Utils, Monads and Word_Lib,
with external HOL, HOL-Eisbach and HOL-Library. X64 Word_Lib includes
the exact `lib/Word_Lib/X64/WordSetup.thy`. The official warm logs
restored the Word_Lib, Lib and ExecSpec heaps on an Arm64 provider.

The actual unchanged upstream dry run selects six regression commands
for ExecSpec. It calls `isabelle` to build Word_Lib, then selects Lib,
kernel-config, haskell-translator, ASpec-files and ExecSpec itself.
ASpec-files supplies document metadata for that regression route.
The upstream Make target for ExecSpec calls `design-spec` and
`isabelle build -b -v -d <l4v> ExecSpec`. The declared theory session
closure has no ASpec or CParser. The hosted candidate preserves the
named session and makes proof and resource options explicit.

~~~mermaid
flowchart LR
  Trees["Exact l4v and seL4 sibling trees"] --> Make["make -C spec L4V_ARCH=X64 design-spec"]
  Make --> Config["Generated X64 Kernel_Config"]
  Make --> Design["Exact generated design and MachineTypes"]
  Config --> Exec["Cold ExecSpec session and fresh l4v heaps"]
  Design --> Exec
  Workbench["Pinned Isabelle2025-2 image and system HOL heap"] --> Exec
  Exec --> Later["Separate ASpec/Refine/CRefine qualification"]
~~~

The actual upstream generator now supplies the one previously
unavailable edge in the bounded ExecSpec source projection,
`spec/machine/X64/Platform.thy` importing `Kernel_Config`.
The projection identifies 70 distinct resolved generated-design import
targets. The full generated X64 design contains 72 files, including
explicit ROOT inputs and material outside the reached ExecSpec
projection. Isabelle will determine actual session coverage at runtime.

## Generation measurements

Both native runs use clean sibling checkouts of l4v
`12c300e75bb0ca0c82f76496fafacd7e614c0aba` and seL4
`62e345c240a15671484530b4e6e069ce266c28d7`. The ordinary upstream
`design-spec` target performs the default `c-config` and full shell
translator workflow, including file placement and version stamping.
Both runs reproduce all 72 earlier X64 design/machine theory byte
digests, totalling 667,617 bytes. The generated machine JSON and C
header match the exact default profile, including 16 domains and the
default fast-path flag. The normalized `Kernel_Config.thy` and all
definitions match the earlier independent receipt. The raw
machine theory digests differ by scratch path metadata in its
generator comment. The per-run manifest records the actual bytes the
hosted session must consume.

| Fresh local input generation | Wall | Child CPU total | Maximum child RSS | File-length growth across the source pair |
| --- | ---: | ---: | ---: | ---: |
| First shallow checkout | 20.589 s | 18.695 s | 26,324 KiB | 1,785,371 bytes |
| Second fresh Git worktree | 21.539 s | 19.585 s | 28,720 KiB | 1,791,125 bytes |

This is preparation resource evidence before running Isabelle.
The file-length measure sums existing source and generated file
lengths, includes Git metadata, and does not measure allocated disk
blocks or peak scratch usage. Child RSS is the maximum reported by
the local OS for a child, while the official test rows sample the
proportional set size of a process and its descendants.

| Official warm X64 arm64-provider job | ExecSpec wall / CPU / sampled PSS | Sum of six selected warm test times | Largest sampled PSS of six | Sum of sixteen full selected warm test times |
| --- | --- | ---: | --- | ---: |
| Default domain, 123874148090 | 7 s / 12 s / 2.48 GiB | 42 s | 2.92 GiB, Lib | 150 s |
| One domain, 123874148167 | 7 s / 13 s / 2.40 GiB | 40 s | 2.40 GiB, ExecSpec | 144 s |

The official memory formatter labels results GB but divides by
(1024^3). The sums use elapsed values from the separate reported
test rows and exclude runner overhead. Both official jobs restored
the target heap and use an Isabelle development revision. The table
does not estimate cold proof time or cold memory peaks on linux/amd64.
[Official log reconstruction](../RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md)

In the successful single hosted Isabelle smoke, the same image's Docker
root showed 94,523,523,072 available bytes before pull and
90,650,238,976 after, a change of 3,873,284,096 bytes. The qualification
step took 50 seconds including the pull and two tiny HOL tests.
This measures that run's disk occupancy change and step time. ExecSpec
heap growth, peak disk and memory still need measurement.
[Hosted smoke run](https://github.com/aivibeflow/LLMLang/actions/runs/50592483586)

## Reproduction and the next bounded execution

The [hosted one-shot](HOSTED.md) specifies the admitted PR request,
strict proof options, and measured resource receipts for this run.

With the two exact sibling source checkouts and native `make`,
`cmake`, `ninja`, `gcc`, `cpp`, `rsync`, `git`, and Python
available, run from the repository root:

~~~sh
study=research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01
python3 -B "$study/prepare.py" "$fresh_sibling_checkouts" "$out/prepared"
python3 -B "$study/audit.py" | cmp - "$study/evidence.json"
bash "$study/run-hosted.sh" "$fresh_sibling_checkouts" "$out/prepared" "$out/execspec"
~~~

The last command expects the verified public workbench image already
provisioned as in the [smoke study](../X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md).
It revalidates the source commits and generated bytes, requires space
on the real Docker data filesystem, disables implicit pulls and
networking in the proof container, uses empty user heaps, reports
both strict option values, and records the actual ExecSpec build
transcript. The one-thread session uses an operational 90-minute
timeout and a 12 GiB container memory maximum. These are experiment
limits. The scoped local runner refusal occurs before launching the
prover because the managed Docker data filesystem is unavailable
to the workspace. No cold ExecSpec session executed within this study.

A fresh ExecSpec result would advance the independently executable
X64 design prerequisite. Full c3 still requires ASpec, Refine, CRefine
and their complete dependencies, with actual proof options and theorem
object assumptions checked separately.
