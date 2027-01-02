# RT-38 optional cold X64 ASpec one-shot

**Study** `X64-ASPEC-HOSTED-01` · `x64-m0-upstream-refinement/c3` open
**Protocol** [scope, resource budgets and falsifiers](protocol.md) published with the runner in `f16dbc26`. The earlier local ID `5146729427df01f7622b48e8512e006a2299452c` is unavailable here, so the original freeze order remains unverified.
**Prerequisites** [paired exact ASpec input runs](../X64-ASPEC-COLD-INPUT-01/REPORT.md) ·
[qualified cold ExecSpec build](../X64-EXECSPEC-COLD-INPUT-01/HOSTED-RETRY-RECEIPT-01/REPORT.md)
**Local checks** [workflow and input controls](local-validation.json) · [eight selected ROOT declarations](local-root-options.json)

## What the one-shot qualifies

The direct upstream X64 `ASpec` session has Word_Lib as its
heap parent and imports ExecSpec, Lib and HOL-Library. The successful
cold ExecSpec run now supplies measured guidance for the same runner,
image and parent heap path. The ASpec job starts with fresh l4v heaps.
The image's system HOL heap is a pinned dependency. The proof step
uses the unchanged release declarations for ASpec and its imports,
so the transcript must identify the actual heap build order and
distinguish any imported theory milestones from separately built heaps.

~~~mermaid
flowchart LR
  Request["Separate explicit ASpec request"] --> Native["Exact ordinary ASpec-files and design-spec"]
  Native --> Inputs["Verify generated and tracked bytes and Git metadata"]
  Inputs --> Mount["Same absolute l4v path in read-only container"]
  Mount --> Strict["Fresh user heaps, strict options and empty PDF variants"]
  Strict --> ASpec["Cold ASpec and new heap receipt"]
~~~

The [optional workflow](../../../../.github/workflows/rt38-aspec-hosted.yml)
uses the existing sealed PR mechanism and shared strict executor.
It runs the expensive stages only when the exact same-repository PR
#1090 head adds or modifies an ASpec request on attempt 1. The existing
ExecSpec marker does not activate ASpec. The ExecSpec option and
launch scripts retain their original defaults. The first ASpec marker
was published at `f16dbc26`. The shared guard skips markers inherited by
a merge and rejects a newly created merge request. Only a separate
single-parent marker change can trigger the expensive stages.

## Exact generated input and run scope

The native preparation calls
`make -C spec L4V_ARCH=X64 ASpec-files design-spec` on clean exact
release checkouts. A disposable unused `ISABELLE_OUTPUT` and
an executable guard expose a future unexpected prover call during
generation. Preparation uses the already published ASpec input
inventory rather than repeating its two local production runs.
The wrapper compares 75 exact prior design/config input paths and
uses the previously checked Kernel_Config comment normalization for
the remaining one. It separately verifies 14 directly named
ROOT document files, three direct theories, and the indirect
`gitrev.tex` metadata. Both generated version files other than
`git-root.tex` must match the retained local exact entries.
The tracked document/theory files are compared to their recorded
Git identities as well as byte digests.

The upstream Make target writes the real checkout location into
`git-root.tex`. Its digest changes when the build directory changes.
The manifest binds the raw current file and the proof container mounts
the checkout at the same absolute path. The inner script compares
`git-root.tex` directly with that working directory, checks the entire
manifest again, and keeps the input mount read-only. This preserves
the actual metadata ABI even though the PDF variant list is empty.
The ASpec ROOT option audit covers its eight local declarations.
The runtime also checks the four pinned Isabelle ROOT files and
both false proof options, supplies both values explicitly, and
checks that the presentation variant list is empty. Success requires
a completed `ASpec`, a 100% theory progress line for `ASpec.Syscall_A`,
and a reported SHA-256 of the resulting fresh ASpec heap. Current runs
use the [shared heap check](../X64-EXECSPEC-COLD-INPUT-01/heap-receipt.sh)
to require one nonempty regular heap and a successful digest operation.
This control applies to future runs, independently of the first request.

The job uses one standard `ubuntu-24.04` runner, with the same 12 GiB
container memory maximum, two logical CPUs, one Isabelle worker,
8 GiB free-space prerequisite, 90-minute proof timer and
115-minute workflow deadline as ExecSpec. The earlier cold ExecSpec
measurement was 11,016,855,552 bytes of cgroup peak memory
(10.26 GiB) and 500 seconds in the container. That is a useful
reference below the selected cap, not a prediction of the ASpec peak or runtime measured below. The job uploads the preparation and proof
logs, per-run input hashes and preparation metrics, actual session
logs and cgroup/time/disk samples. The prover has no network and
cannot pull another image.

## Validation and activation

Both hash seeds reproduced the local shape and input controls.
One control rejects a changed generated Git revision, another a
missing X64 architecture document, and a third an altered generated
API digest. The request tests exercise both workflow families
independently, plus staleness, incorrect head, malformed family and
symlink handling. The underlying local ASpec input study completed
both ordinary generator runs. These local checks launch no hosted
computation and establish no verdict for the requested run.

~~~sh
study=research/runtime-and-systems/RT-38/X64-ASPEC-HOSTED-01
python3 -B "$study/validate.py" | cmp - "$study/local-validation.json"
~~~

The first [request](pr-1090.request) used the following ASCII line with
one LF terminator. Any subsequent authorized run requires a different
nonzero three-digit value in a separate commit.

~~~text
X64-ASPEC-HOSTED-01 REQUEST 001
~~~

A successful build would check the exact upstream ASpec session
for this selected release profile. Theorem-object oracle and axiom
inspection and the complete Refine/CRefine replay remain separate
obligations for c3.

## Archived hosted outcome: ASpec completed

[Run 50597192200](https://github.com/aivibeflow/LLMLang/actions/runs/50597192200/job/156123784094)
executed request 001 at `f16dbc26e1de24a0c590e2d2b812e6625c178f5f`.
The [preserved ZIP](hosted-artifact.zip) is the exact 28,499-byte
[Actions artifact 17354167914](https://github.com/aivibeflow/LLMLang/actions/runs/50597192200/artifacts/17354167914),
SHA-256 `c7b9b134edc021fdc3cda99465e80908cdf6d76a36e9b18eeb04880043a48868`.
The hosted job ran once. This retrospective check at PR baseline
`bc31783af0a3a690fe7b2d70046ba52172c9eb74` examined that output;
it did not rerun Isabelle or dispatch a job.

The verifier reconstructs all 96 manifest entries from the preparation
receipt, checks the source revisions and trees, and compares prepared
inputs to the separately archived local qualification. It checks the
host and proof transcripts against the roster, including four Isabelle
ROOT checks in the proof transcript. The two transcripts include the
same prover output, not two independent proof runs. In the generated
configuration, `numDomains` is 16 and `CONFIG_FASTPATH` is True;
this ASpec result must not be substituted for a non-fast-path C proof.

| Observation | Result |
| --- | --- |
| Strict runtime options | `skip_proofs=false`, `quick_and_dirty=false`, empty document variants |
| Actual session builds | Word_Lib (2m17s), then ASpec (3m11s); both finished |
| Completed theory log rows | 67 for Word_Lib; 111 for ASpec, including ArchDecode_A and Syscall_A |
| Container | exit 0; cgroup peak 8,566,112,256 bytes |
| ASpec heap SHA-256 reported by the runner | `f719a4b013365dc5144b84e3819ecd81dae9e164eb923d2686ac0e4d6d51b346` |

Fifteen completed theory rows inside ASpec are in the ExecSpec namespace;
there is **no fresh ExecSpec session build** in this run. The ZIP contains
transcripts, not heap bytes. It cannot independently establish the heap
digest by rehashing the heap, inspect theorem objects, or establish the
remaining c3 refinement obligations. No criterion or adopted semantics changes.

From the repository root, replay the independent transcript/manifest checks
and three negative controls (weakened option, substituted session start,
missing completion marker):

```sh
python3 -B research/runtime-and-systems/RT-38/X64-ASPEC-HOSTED-01/verify_hosted.py
```
