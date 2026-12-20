# RT-38 exact hosted X64 ExecSpec retry succeeded

Run [50595292340](https://github.com/aivibeflow/LLMLang/actions/runs/50595292340)
successfully built fresh `Word_Lib` and `ExecSpec` heaps under
Isabelle2025-2. The job used exact LLMLang head
`9d503e45c4fcd05840e1948ef548401c15127a6b`, request 002, l4v
`12c300e75bb0ca0c82f76496fafacd7e614c0aba`, and seL4
`62e345c240a15671484530b4e6e069ce266c28d7`. It inherited the pinned
image's system HOL heap and started with a fresh user heap path.
The host and container each verified all 76 input manifest entries.
The prover reported both `skip_proofs=false` and
`quick_and_dirty=false`. The effective document-variant list was
empty and no PDF stage was observed. [Exact run and job metadata](run.json) ·
[Archive and recomputed observations](hosted-artifact.zip) ·
[Independent audit output](verified.json)

The [first attempt](../HOSTED-RECEIPT-01/REPORT.md) remains a failed
run at the LuaLaTeX document stage. The [document-only remedy](../HOSTED-DOCUMENT-RETRY-01/REPORT.md)
and updated marker identify this second run separately. The audit
checked the four exact release Isabelle ROOT verification lines,
the release-generated design theory hashes, and the normalized X64
`Kernel_Config`. The first and second run used the same proof
strictness and generated X64 subject.

## Checked execution scope

The build plan listed 20 sessions in the import closure. Actual
cold heap build starts and completions were `Word_Lib` followed
by `ExecSpec`. Isabelle reported 67 theory-completion markers
during Word_Lib and 162 during ExecSpec. Named milestones include
X64 `WordSetup`, generated `API_H`, generated
`ArchIntermediate_H`, and `Kernel_Config`. The transcript
records the SHA-256 of the new ExecSpec heap as
`bdec31c7a3f2b9f0a966186664a0eefa95001f0a6999af04dd0e9c2d6638be1c`.
The archive contains that reported hash and the exact transcript.
The heap bytes themselves were not uploaded.

~~~mermaid
flowchart LR
  HOL["Pinned system HOL heap"] --> W["Fresh Word_Lib heap"]
  W --> E["Fresh ExecSpec heap"]
  Inputs["Exact X64 generated design and config"] --> E
  E --> Report["Finished session, heap hash, and metrics"]
  E -.-> Audit["Separate theorem-object dependency inspection"]
~~~

This gives LLMLang independently auditable execution evidence for
the upstream X64 design specification prerequisite. The absence
of explicit admission warnings in the archived log gives no
theorem-object assertion about axiom dependencies or oracle use.
The [dependency method](DEPENDENCY-METHOD.md) identifies the next
named witness and the difference between heap builds, imported
theories and theorem dependencies. The full release ASpec, Refine
and CRefine obligations keep c3 open.

## Measured resource scope

| Observation | Request 002 hosted measurement |
| --- | ---: |
| Actions job | 574 s |
| Proof step including image provisioning | 550 s |
| Proof container | 500 s |
| Word_Lib Isabelle elapsed | 135 s |
| ExecSpec Isabelle elapsed | 343 s |
| Container cgroup peak memory | 11,016,855,552 bytes (10.26 GiB) |
| Container cgroup CPU time | 614,809,189 µs |
| Docker root free space before and after image pull | 90,985,066,496 and 87,111,856,128 bytes |
| Lowest proof-period sampled free disk space | 87,014,092,800 bytes across 50 samples |
| User heap tree apparent size | 242,294,112 bytes |

Disk observations are filesystem free-space samples, while the
user heap total is apparent file size. Neither identifies exact
peak proof storage. These measurements cover one run with the
configured limits. They do not establish a bound for the cold
ASpec or full proof closure.

The verifier binds the exact PR head, one-shot request blob,
job and archive metadata before reading member bytes. GitHub's
artifact digest matches the retained ZIP byte for byte. Normalized
[run](run.json), [job](jobs.json), and [artifact](artifact.json)
metadata retain only the checked public fields. Nine independent
mutations reject a different head, stale digests, permissive or
nonempty presentation settings, missing external ROOT verification,
missing session or heap evidence, and an explicit skipped-proof
diagnostic. Both hash seeds reproduce the exact verification result.

~~~sh
python3 -B verify.py . | cmp - verified.json
python3 -B check_controls.py . | cmp - controls.json
~~~
