# RT-38 optional cold X64 ExecSpec one-shot

**Experiment** `X64-EXECSPEC-HOSTED-01` · successful hosted retry
**Prerequisite** [exact input qualification](REPORT.md)
**Protocol** [hosted acceptance and budgets](hosted-protocol.md) published with the first request at `ef8dd373`. The earlier local ID
`f36d7b885a457c91942c92f2dfae465fdbfedef1` is unavailable in this history.
The order of the original preparation and protocol freeze remains unverified.
**Evidence** [workflow and request controls](local-hosted-validation.json) ·
[exact selected ROOT option audit](local-root-options.json)

The [first hosted execution receipt](HOSTED-RECEIPT-01/REPORT.md) verifies
its exact inputs and the observed PDF tool failure before ExecSpec.

The [retry qualification](HOSTED-DOCUMENT-RETRY-01/REPORT.md) records
the proof-preserving presentation change for the next request.

The [verified retry](HOSTED-RETRY-RECEIPT-01/REPORT.md) completes the
selected cold ExecSpec proof and preserves the measured resource
profile and exact fresh heap identity.

## Activation

The [separate workflow](../../../../.github/workflows/rt38-execspec-hosted.yml)
runs the expensive steps only on a same-repository synchronization of
PR #1090, against `main`, on attempt 1. It checks out the exact head and
requires a new or changed regular request blob in that commit. An
unchanged request inherited from an earlier head leaves the expensive
steps skipped. The current guard skips a merge that inherits the marker
from a parent or removes it. A marker created by the merge itself fails
preflight. Use a single-parent commit to request a run.

The first attempt added
`research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/pr-1090.request`
with the ASCII line below and a single LF. The successful retry used
value `002` at `9d503e45`. Any subsequent approved request must change
the nonzero three-digit value.

~~~text
X64-EXECSPEC-HOSTED-01 REQUEST 001
~~~

This workflow uses immutable checkout and upload action references
and a repository-contents read token with credentials persistence
disabled. It has a distinct name and no branch-protection requirement
or change to the prior smoke or Required CI.

~~~mermaid
flowchart LR
    Request["Exact PR head contains a new request"] --> Clone["Fetch release l4v and seL4 commits from public sources"]
    Clone --> Prep["Generate and compare X64 theories and machine settings"]
    Prep --> Docker["Verify runner storage and provision the pinned image"]
    Docker --> Exec["Networkless strict ExecSpec with fresh l4v heap home"]
    Exec --> Artifact["Upload preparation, proof and resource observations"]
~~~

Each step has its own receipt, including partial transcripts on failure.

## Inputs, options and resources

The workflow fetches the exact commits from the input study and runs
the upstream design preparation on the standard Ubuntu runner.
The runner's published software list supplies CMake, Ninja, GCC
and rsync. The preparation step records the actually installed tools
and requires the pinned generated output comparisons. There is no
addition of required prover tooling to the project.
[Ubuntu runner software list](https://github.com/actions/runner-images/blob/ab6736e9343b4ca60ed9b56f1b08e19b70508e2b/images/ubuntu/Ubuntu2404-Readme.md)

The exact selected ROOT audit checks all seven l4v session declarations,
including those sharing a ROOT file with unrelated sessions. The
selected declaration bodies contain no `skip_proofs`,
`quick_and_dirty` or conditional theory clause. The workflow records
the ROOT blobs and resolved X64 directories, then separately demands
both effective option values be false in the actual Isabelle process.
The proof command supplies both strict values explicitly and caps
parallelism at one session job and one prover thread.
The workbench's bundled HOL heap is an input. The proof process
starts with an empty disposable user heap path and receives the
source and exact generated-input manifest through read-only mounts.
No previously built l4v heap is supplied.

| Boundary | Selected run budget or receipt |
| --- | --- |
| Runner | One public `ubuntu-24.04` job, at most 115 minutes |
| Docker storage | Require 8 GiB available on the actual data filesystem before image pull and immediately before the prover |
| Prover | 90 minute timeout, Docker maximum of 12 GiB and 2 CPUs, network disabled, image pull prohibited during proof stage |
| Memory and CPU | Record process exit and any visible cgroup peak memory and CPU statistics |
| Storage observations | Record pre/post-provision available bytes and sample the Docker filesystem every 10 seconds during the proof |
| Source and proof evidence | Preparation log, pinned output manifest, exact ROOT check, both effective options, complete session build transcript, measured heap bytes and exact ExecSpec heap hash |

Resource limits are operational budgets. The earlier actual hosted
smoke shows this image can run the strict options and check a HOL proof
on the same runner class. The [retry receipt](HOSTED-RETRY-RECEIPT-01/REPORT.md)
records the cold ExecSpec resource observations. The 10-second disk samples give observed free space
values and can miss intermediate peaks. Abrupt termination may also
leave partial cgroup and heap observations.

## Local replay and interpretation

~~~sh
study=research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01
python3 -B "$study/validate-hosted.py" | cmp - "$study/local-hosted-validation.json"
python3 -B "$study/option-audit.py" "$exact_l4v_checkout" | cmp - "$study/local-root-options.json"
~~~

Two hash seeds reproduce the local workflow and trigger tests.
Temporary Git controls cover absent, new, unchanged, removed, wrong
head, zero-valued, extra-line and symlink requests. The shell syntax,
manual request boundary, and immutable action identities were checked.
Both ordinary local generation runs are archived in the prerequisite
study. The separate hosted receipts above record the first failure
and the successful retry. The current [heap check](heap-receipt.sh)
requires exactly one nonempty regular heap for the selected session
and propagates digest failures before the script prints success.
The [offline controls](../../../../tools/test_research_hosted.py) exercise
the new guard for both ExecSpec and ASpec. These additional checks
apply to later runs and preserve both historical receipts.

Successful evidence requires an actual passing cold ExecSpec build
and a fresh heap hash on the exact prepared inputs. This session is
an executable design prerequisite. Separate work must inspect
exported theorem objects and their assumptions, then complete the
remaining exact X64 session coverage for c3.
