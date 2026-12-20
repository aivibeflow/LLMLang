# RT-38 optional hosted Isabelle provisioning smoke

**Study** `X64-ISABELLE-HOSTED-SMOKE-01` · implementation and local validation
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
    Manual["Manual workflow selection"] --> Space["Check actual Docker and receipt filesystems"]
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
runs only by manual dispatch on the public `ubuntu-24.04` runner. It
grants `contents: read`, disables persistent checkout credentials,
uses immutable checkout and upload action references and sets a
25-minute job budget. It is a separate optional job.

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

## Validation and next evidence

Locally, Python 3.12 with PyYAML 6.0.3 parsed the manual workflow,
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

The next independent qualification is one actual manual run after
the workflow is available for dispatch. Its expected artifact name
starts with `rt38-isabelle-smoke-` and contains `host.log`,
`image-inspect.json` and `proof.log` for a provisioned image.
A hosted success would qualify only this prover package, runner and
tiny proof pair. Full c3 still needs the exact release l4v and seL4
trees, generated X64 inputs, actual session and theorem receipts,
peak resource observations, and independent assessment of all proof
paths used by the release refinement sessions.
