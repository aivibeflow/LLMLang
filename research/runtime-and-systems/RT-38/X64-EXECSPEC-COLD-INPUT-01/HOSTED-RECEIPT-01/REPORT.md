# RT-38 first cold hosted ExecSpec attempt stopped at PDF generation

Run [50593978041](https://github.com/aivibeflow/LLMLang/actions/runs/50593978041)
at exact PR head `ef8dd373c13216569ab910e8aab776897324e63c` reported
failure. The selected upstream X64 ExecSpec session was cancelled.
The first failure inside the pinned Isabelle2025-2 process was
`lualatex: command not found` while preparing Word_Lib's PDF
document. The language-checking portion reached the reported 100%
markers for 67 Word_Lib theories, including X64 WordSetup, before
the document step. Word_Lib has no successful final session
disposition in this run, and there is no ExecSpec heap receipt.

The independent audit binds the same-repository request, job,
exact workbench manifest/config and archived ZIP bytes. The
hosted preparation reproduces 72 exact design theory files and the
normalized X64 Kernel_Config. Both host and container validate all
76 generated/tracked proof-input manifest records. The actual
Isabelle output reports `skip_proofs=false` and
`quick_and_dirty=false` before building from the new user heap
directory. The attempted execution therefore exposes a real
prerequisite failure after provisioning and input preparation.
The full selection was listed, but Word_Lib was the only session
observed starting and ExecSpec was explicitly cancelled.

| Measurement | Observed |
| --- | ---: |
| Actions job elapsed | 246 s |
| Proof step, including provisioning | 222 s |
| Container proof interval | 165 s |
| Isabelle reported elapsed / CPU | 158 s / 138 s |
| Container cgroup peak memory | 7,810,125,824 bytes (7.27 GiB) |
| Container OOM kills | 0 |
| Docker filesystem free before / after pull | 90,980,089,856 / 87,106,879,488 bytes |
| Lowest sampled proof free space | 87,012,823,040 bytes, across 17 samples |

Disk samples report filesystem availability, not a measured peak of
proof-owned files. Cgroup memory and CPU include the entire selected
container. The runner's raw preparation and proof logs are retained in
the [verified artifact ZIP](hosted-artifact.zip) with
[recomputed evidence](verified.json) and [negative receipt controls](controls.json).

~~~mermaid
flowchart LR
  Prep["Exact X64 generation and byte checks passed"] --> Mode["Strict Isabelle options reported"]
  Mode --> Check["Word_Lib theory progress reached 100% markers"]
  Check --> Tool["PDF phase invokes missing LuaLaTeX"]
  Tool --> Failed["Word_Lib failed and ExecSpec cancelled"]
~~~

The workflow's explicit global `-o document=false` did not suppress
the PDF option in Word_Lib's selected ROOT. The next qualified test
has to change the documented presentation configuration or supply the
document tool while preserving proof checks and exact generated inputs.
The archived result contains no checked ExecSpec, theorem-object
assumption audit, or full c3 proof evidence.

The [normalizer](normalize.py) retains the public Actions fields used by
the verifier and omits unrelated account and head-commit fields.

To reproduce the receipt classification from this directory:

~~~sh
python3 -B verify.py run.json jobs.json artifact.json hosted-artifact.zip | cmp - verified.json
python3 -B check_controls.py | cmp - controls.json
~~~
