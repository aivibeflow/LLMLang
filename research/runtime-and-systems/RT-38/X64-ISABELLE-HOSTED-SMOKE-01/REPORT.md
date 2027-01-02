# RT-38 optional hosted Isabelle provisioning smoke

**Study** `X64-ISABELLE-HOSTED-SMOKE-01` · hosted smoke independently checked
**Criterion** [`x64-m0-upstream-refinement/c3`](../RT-38-SEL4-X64-END-TO-END.md) · open
**Protocol** [scope and falsifiers](protocol.md) at `f08ffbf8a0f25cd5a42cc6050168ca157196793e`
**Evidence** [local validation](local-validation.json) · [local host refusal](local-host-refusal.log) · [public source pins](source-pins.json)

## Question

Can a standard public Linux amd64 Actions runner provision the exact
Isabelle2025-2 workbench, execute in an empty per-run Isabelle home with
strict options, and distinguish a checked valid proof from an unfinished
proof? The [runner feasibility audit](../RT-38-SEL4-X64-FRESH-RUNNER.md)
identified the image and calculated its representation sizes. The small
proof pair allows the runner's provisioning and ordinary Isabelle CLI to
be qualified independently of the expensive release proof sessions.

~~~mermaid
flowchart LR
    Manual["Manual workflow selection"] --> Space
    PR["Same-repository PR #1090 synchronize"] --> Request["Exact PR head and changed validated marker"]
    Request -->|Requested| Space
    Request -->|Absent or unchanged| Stop["Skip provisioning and upload"]
    Request -->|Invalid| Refuse["Refuse preflight"]
    Space["Check actual Docker and receipt filesystems"]
    Space --> Pin["Pull pinned Linux amd64 image and compare config identity"]
    Pin --> Offline["Start networkless container with an empty user home"]
    Offline --> Strict["Record strict options reported by Isabelle"]
    Strict --> Valid["Build the valid HOL session"]
    Valid --> Invalid["Require the false session's exact unfinished-proof diagnosis"]
    Invalid --> Receipt["Retain transcript and image inspection"]
~~~

Any prerequisite failure stops qualification and the workflow attempts
to retain whatever evidence reached the output directory.

## Candidate and controls

The [workflow](../../../../.github/workflows/rt38-isabelle-hosted-smoke.yml)
retains manual dispatch on the public `ubuntu-24.04` runner and has
a separate explicit request route for PR #1090. It grants
`contents: read`, disables persistent checkout credentials, uses
immutable checkout and upload action references and sets a 25-minute
job budget. At the original request revision, the required CI workflow and
the provisioning and proof scripts were byte-identical to the baseline.
The current optional gate checks this historical comparison separately
from later changes to Required CI.

The host script requires an x86-64 Linux Docker daemon with a local
Unix socket and measures filesystem availability at the reported data
root. It also checks `/var/lib/containerd` when visible and present and
records the receipt filesystem. The 8 GiB pre-pull threshold is a
chosen smoke budget informed by the study's two representation sizes.
Measured peak pull disk has yet to qualify it. After the pull and
before the proof, the script requires 256 MiB free on the measured
paths. The engine resolves the exact OCI manifest and its inspected
config and platform must match. The only networked provisioning
operation in the host script is pulling that public image. The proof
container disables networking and implicit image pulls, mounts the
fixture read-only, and allocates a disposable user home under a 1 GiB
temporary filesystem.

The proof script requires version `Isabelle2025-2` and prints the
effective home path, empty user heap path and declared system heap
path. It queries `skip_proofs` and `quick_and_dirty` with
`options -b -g`, requires both to be false, and passes both values
explicitly to the two builds. The bundled system HOL heap is a declared
dependency. `system_heaps=false` directs user session outputs into
the new home. The two tiny session inputs are independently named
under [valid](valid/) and [invalid](invalid/). An ordinary successful
session must finish with the expected name. The second session states
`False` and deliberately leaves its goal unsolved. To count as the
expected negative control it must return status 1, identify the
intended theory, log `Failed to finish proof`, and show the residual
goal `False`. These conditions distinguish a rejected proof from
a missing executable, a provisioning failure or an interruption.

## Exact PR request

GitHub requires a workflow on the default branch for manual dispatch.
The [recorded PR base](pr-source-pins.json) has no copy of this
workflow. The alternative is a `pull_request` synchronize event
targeting `main`. The job guard requires the first run attempt for
PR #1090 in the same `aivibeflow/LLMLang` repository. This uses the
PR event's exact head SHA and a depth-two sparse checkout of this
study directory. The GitHub path filter is deliberately absent. The
PR had 4,558 changed paths at the baseline and the documented public
path filter checks up to 3,000. [Pinned documentation and PR input](pr-source-pins.json).

For a PR run, the [request guard](require-pr-request.sh) checks that
the checkout HEAD matches the event SHA, then compares the exact
head to its one available parent. A merge never requests a run.
A missing marker or one inherited from either side skips provisioning.
A marker introduced by the merge itself fails the guard. Only an addition or modification
of the [request marker](pr-1090.request) can request provisioning.
The marker must be a regular non-executable Git blob and consist of
the declared fixed prefix, a three-digit nonzero request number and
one LF. The guard reads the committed blob and treats it only as data.
An unchanged or removed marker skips both Docker and artifact upload.
An invalid marker, path type or commit fails before either step.
Subsequent unrelated pushes can invoke the cheap guard. They skip the
workbench pull. A later explicit marker amendment would be a separate
request. Manual dispatch retains the direct route. The original PR
[scope and falsifiers](pr-trigger-protocol.md) required refusing every
merge. The earlier local ID `eea5bf78d95a4bca35e490da5847fa92bba31025`
is unavailable in the published history. The protocol and guard appear
together at `3d06989f`. Earlier registration order remains unverified.

## Validation and next evidence

The original archived local validation is reproduced by loading the
manual-only workflow from `4139b8bb9990b3cca1e070e4db15549f38045236`.
Python 3.12 with PyYAML 6.0.3 parsed that historical workflow,
compared the expected pins and permissions, and checked both fixture
shapes. Bash parsed each shell script. The proof classifier accepted the
expected synthetic diagnosis and rejected six synthetic controls
covering unexpected success, interruption, missing executable,
different residual goal, different theory and generic build failure.
A separate local control reported one byte less than the pre-pull
minimum and verified that the host script refused without invoking a pull.
The exact release Isabelle sources cross-check the option syntax,
standard return status, pending-goal error and finished-session output.
The public action tag queries resolved to both pinned commits.
The managed executor's real host preflight refused before any pull
because Docker's reported data filesystem is unavailable to the
workspace. No container proving result or hosted run was recorded.

~~~sh
study=research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01
python3 -B "$study/validate.py" > /tmp/rt38-isabelle-smoke-local.json
cmp "$study/local-validation.json" /tmp/rt38-isabelle-smoke-local.json
~~~

A separate [PR routing receipt](pr-trigger-validation.json) records
21 local controls. Five routing cases requested a run, including the
manual route and the depth-two checkout. Three cases skipped with an
unchanged, neighboring or removed marker. Thirteen failed closed,
including wrong head, shallow depth one, merge head, unsafe marker
types and malformed marker bytes. The historical test used actual Git histories
and invokes the same request-step shell code as the workflow. Seeds
37 and 91 produced byte-identical receipts. Actionlint 1.7.12 and the
existing Required CI policy checker passed. The runner jobs and
resource guards were not executed as part of the PR routing test.

~~~sh
study=research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01
python3 -B "$study/validate-pr-trigger.py" | cmp - "$study/pr-trigger-current.json"
actionlint .github/workflows/rt38-isabelle-hosted-smoke.yml
python3 -B tools/check_required_ci.py
~~~

The [current routing receipt](pr-trigger-current.json) keeps the original
five request cases. It records four skips and twelve refusals because an
inherited merge marker now skips. Compare the original receipt using
the script at `3d06989f`. The [offline regression tests](../../../../tools/test_research_hosted.py)
also require refusal of a new marker introduced by a merge.

## Hosted observation on the exact request

The GitHub-hosted `ubuntu-24.04` job in run `50592483586`, attempt 1,
completed on exact PR head `3d06989f8f86a5c6d9a2451547894b5357827a27`.
The API names job `156109240359` and reports successful checkout,
request, qualification and artifact upload steps. The verifier checks
the marker addition against parent `c16e99a3ee56942bc41c84a97d1584f3ba864fbd`
and independently reads all ten pinned Git objects. The host log
reports the same checkout and Linux/X64. [Public Actions run](https://github.com/aivibeflow/LLMLang/actions/runs/50592483586).

~~~mermaid
flowchart LR
    Run["Actions run, job and artifact metadata"] --> Bind["Exact PR head, trigger and archive digest"]
    Git["Pinned Git objects and marker change"] --> Bind
    Zip["Three exact ZIP members"] --> Bind
    Bind --> Host["Read host disk, manifest and inspection records"]
    Host --> Proof["Check matching transcript, strict settings and two proofs"]
    Proof --> Outcome["Bounded prover provisioning qualification"]
~~~

The public API projection ties the run and job to an immutable head
and the artifact to the same run and head. The API's embedded PR
head is mutable and is excluded from the recorded projection. The
3,612-byte [archive](HOSTED-RECEIPT-01/hosted-artifact.zip) matches
artifact `17352118361` and its recorded SHA-256
`4c84f5b9ead0a7eaad74334aee2a0e9cbf818d7dbcfaa87df7caf7bf6346f301`.
It contains exactly `host.log`, `image-inspect.json` and `proof.log`.
The standalone proof log is an exact terminal byte sequence of the
host log. The Docker pull and inspection independently report the
selected manifest and inspected configuration.

| Observation on this job | Exact result |
| --- | --- |
| Docker data root and containerd free bytes sampled before pull | 94,523,523,072 for each, against an 8,589,934,592-byte minimum |
| Same paths sampled after pull | 90,650,238,976 for each, against a 268,435,456-byte minimum |
| Receipt filesystem minimum | 268,435,456 bytes, met before and after |
| Docker root available-space difference | 3,873,284,096 bytes between the two observations |
| Inspected image | Pinned Linux amd64 manifest and config, configured user `isabelle` |
| Prover and options | Isabelle2025-2, both `skip_proofs` and `quick_and_dirty` report `false` |
| Positive fixture | `LLMLang_Smoke_Valid` completes with exit 0 |
| Negative fixture | Exit 1 with an unfinished proof, residual goal `False` and the exact intended theory file in the same diagnostic block |
| Actions time | 59 seconds from job start to completion, 50 seconds in the qualification step |

The free-space difference describes two observed endpoints. Peak
pull demand remains unmeasured. Docker, containerd and receipt
paths can share one free-space pool. The table preserves these
one-run measurements without interpolation. The runner prints the
disposable user and system heap paths. The pinned proof script checks
user heap emptiness before it enters either build. Both builds print
empty `ISABELLE_BUILD_OPTIONS`, and no known l4v shortcut variable
is present in the image configuration. The system HOL heap remains
an explicit dependency.

Run the [independent verifier](HOSTED-RECEIPT-01/verify.py) against the
[normalized API provenance](HOSTED-RECEIPT-01/provenance.json) and
exact archive. The [normalizer](HOSTED-RECEIPT-01/normalize.py) records
the relevant fields of the separately retrieved public run, attempt
jobs and artifact API responses. It omits account and session fields.
The archive verifier tests association and bytes against this recorded
GitHub evidence. Public GitHub API trust is a premise. Independent
runner attestation remains outside the tested scope.
[Verification output](HOSTED-RECEIPT-01/verified.json) ·
[Archive-check preregistration](HOSTED-RECEIPT-01/protocol.json) at
`52ac2f4a017bf845ae45c8a075a06eaa6e26f822`.

~~~sh
receipt=research/runtime-and-systems/RT-38/X64-ISABELLE-HOSTED-SMOKE-01/HOSTED-RECEIPT-01
python3 -B "$receipt/verify.py" --provenance "$receipt/provenance.json" \
  --archive "$receipt/hosted-artifact.zip" | cmp - "$receipt/verified.json"
python3 -B "$receipt/check_controls.py" | cmp - "$receipt/controls.json"
~~~

The [offline controls](HOSTED-RECEIPT-01/controls.json) alter copies of
the inputs for the verifier and produce no additional hosted runs.
They cover wrong associations or digest, missing archive bytes,
unexpected members, image and proof inconsistencies, and a retained
partial low-disk result.

The result qualifies this workbench image and small proof pair on one
hosted runner. Full c3 still needs the exact release l4v and seL4 trees,
generated X64 inputs, actual session and theorem receipts, peak
resource observations and independent assessment of the proof paths
used by the release refinement sessions. The proof images and hosts
from the official build are separate observations. [Release-pinned runner feasibility](../RT-38-SEL4-X64-FRESH-RUNNER.md).
