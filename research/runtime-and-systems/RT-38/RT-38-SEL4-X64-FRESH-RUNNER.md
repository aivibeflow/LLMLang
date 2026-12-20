# RT-38 X64 release-pinned Isabelle runner feasibility

**Study** `X64-FRESH-RUNNER-FEASIBILITY-01`
**Criterion** [`x64-m0-upstream-refinement/c3`](RT-38-SEL4-X64-END-TO-END.md) · open
**Evidence** [protocol](X64-FRESH-RUNNER-FEASIBILITY-01/protocol.md) ·
[raw inputs](X64-FRESH-RUNNER-FEASIBILITY-01/raw/) ·
[recomputed results](X64-FRESH-RUNNER-FEASIBILITY-01/summary.json)

## Question

Can an independent run rebuild the seL4 17.0.0 X64 refinement sessions
from the release's inputs on a fresh standard public GitHub Actions
runner or this executor? A session is Isabelle's named build and
dependency unit. Its heap is saved prover state that later sessions can
load. Beginning with the workbench's base HOL heap is a practical
candidate. It requires naming that heap as a dependency and starting
with a separate, empty home for target-session state. The
[official X64 jobs](RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md) restored named
l4v heaps and used a different Isabelle revision.

~~~mermaid
flowchart LR
    R["seL4 17.0.0 manifest"] --> S["Exact sibling l4v and seL4 trees"]
    R --> I["Isabelle2025-2 Linux amd64 workbench"]
    I --> H["System HOL heap declared by image history"]
    S --> B["Prepare verified X64 C and design inputs"]
    H --> T["Fresh l4v user heaps and strict options"]
    B --> T
    T --> O["Session and theorem receipts required for c3"]
~~~

The proposed replay starts from the manifest and package metadata, then
builds generated inputs and runs the prover in a fresh session home.
This study stops before executing the target sessions.

## Pinned inputs and prerequisite recipe

| Input or step | Pinned observation or action to qualify |
| --- | --- |
| Kernel and proof sources | Release manifest revision `f412116c93f43eb4d0726e3ddc06a5b42f2bb952`, entry `17.0.0.xml`. Place l4v `12c300e75bb0ca0c82f76496fafacd7e614c0aba` beside seL4 `62e345c240a15671484530b4e6e069ce266c28d7`. Validate both clean trees before generation. Link `l4v/isabelle` to the pinned distribution, as the release permits for a prebuilt bundle. |
| Isabelle distribution | The release tag `Isabelle2025-2` resolves to `e64f55a6b7d0e803f73f13e346e7630f3f021dc8` in the [prior source comparison](RT-38-SEL4-X64-OFFICIAL-JOB-LOGS.md). The workbench input is `docker.io/makarius/isabelle@sha256:9bd33b183c399327c5d554fc8cde27c29b5d2b20cdc6fe7a604caa3f951018fc`. Its digest-bound config reports Linux amd64, user `isabelle` and entrypoint `Isabelle/bin/isabelle`. History records extracting `Isabelle2025-2` and building the system HOL heap. Unpacked Isabelle bytes were outside the metadata check. |
| Exact X64 selection | Set `L4V_ARCH=X64` explicitly. The upstream make defaults can select ARM when the variable is absent. The default X64 proof input uses the sibling tree's `configs/X64_verified.cmake`. Leave `L4V_FEATURES`, `L4V_PLAT`, `CONFIG`, and domain overrides absent for this profile. With an empty tool prefix it uses host `gcc` and binutils and the X64 recipe omits the non-X64 device-tree overlay. Host amd64 is one prerequisite for this target choice. |
| Generated inputs | Use upstream kernel C generation and its CMake, Ninja and Python dependencies. Upstream lists `sel4-deps` and the regression runner imports `psutil`. The proof dependency guide covers Ubuntu 20.04 and 22.04. Qualify the Ubuntu 24.04 tool set, including MLton, before committing a hosted workflow. Record exact GCC, binutils, CMake, Ninja, and Python versions and measure generated input digests from the [prior X64 recipe](RT-38-SEL4-X64-PROOF-INPUT-READY.md). The C parser grammars default to MLton. The `SML_COMPILER=poly` branch requires compatible Poly/ML libraries and a separately qualified tool setup. The design generation command `tools/haskell-translator/make_spec.sh` invokes `python3 pars_skl.py` over checked-in Haskell material. That generation step uses the Python translator. |
| Strict build entry | Use a new writable home and verify effective home and heap paths inside the executable before running the [pinned entry point](RT-38-SEL4-X64-PROOF-RUNNER-PREFLIGHT.md), `./run_tests -j1 -f -v --junit-report /path/to/receipt.xml ASpec ExecSpec Refine CRefine` from l4v. The `-j1` flag serializes regression tests while `-f` selects fail-fast. Isabelle worker options still require explicit verification. Retain the command and environment. Archive phase and theorem receipts for the dependency closure, including AInvs, BaseRefine, CSpec and CBaseRefine. Begin with no restored l4v session heaps. |

The [recipe index](X64-FRESH-RUNNER-FEASIBILITY-01/raw/sources.json)
pins raw URLs and file hashes. The manifest also contains HOL4,
graph-refine, and a HOL4-side Poly/ML checkout. Further checking would
be needed to identify any dependencies on these sources.

Require actual `isabelle options -b -g skip_proofs` and
`isabelle options -b -g quick_and_dirty` to report `false`
before building and record the effective settings for each selected
session. Reject the presence of `QUICK_AND_DIRTY`,
`AINVS_QUICK_AND_DIRTY`, `CREFINE_QUICK_AND_DIRTY`,
`REFINE_QUICK_AND_DIRTY`, `SKIP_AINVS_PROOFS`,
`SKIP_DUPLICATED_PROOFS`, `SKIP_REFINE_PROOFS`,
`SORRY_BITFIELD_PROOFS`, and `SORRY_MODIFIES_PROOFS`, including empty
or zero values. The earlier pinned preflight observed that presence can
activate a shortcut. Inspect the actual selected session and theory
closure for admitted proof paths as part of the run.

## Resource comparison

The six OCI layer descriptors total **2,565,024,636 compressed bytes**
(2.39 GiB). Bounded requests for the last eight bytes of each layer
retrieved 48 bytes across six HTTP 206 responses. The gzip trailer
last-member uncompressed size residues sum to **3,802,319,872 bytes**
(3.54 GiB). Gzip stores this count modulo 2^32. Each residue bounds
that member's stream size from below. If compressed and expanded
representations coexist, their size arithmetic gives
**6,367,344,508 bytes** (5.93 GiB). Actual installed disk use, file
allocation, and pull-time peaks were unmeasured. Suffix requests bind
public responses to exact descriptor byte ranges. A digest check of
the layer requires reading all its bytes. The immutable image history
shows the distribution tarball and extracted files in separate layers.

| Route | Established resource facts | Qualification |
| --- | --- | --- |
| Standard public GitHub `ubuntu-24.04` | 4 CPUs, 16 GB RAM, 14 GB SSD as documented. Hosted jobs have a 6-hour wall limit. | At the feasibility checkpoint the image metadata and host architecture fit a candidate route. The later hosted smoke observes setup on one actual runner. Full generated-input and refinement-session resource evidence remains open. |
| Local executor | Linux x86_64, cgroup limit 16 GiB, 363,200,512 available workspace bytes in the snapshot, no Isabelle on PATH, and an empty managed Docker image catalog. | No qualified local prover entry point. The compressed image size is seven times available workspace bytes. The separate managed Docker data root's free space was unmeasured. Shared memory uses the same memory budget and does not relocate that root. |
| Self-hosted GitHub or separately provisioned local x64 | Self-hosted Actions allows five days per job. | A route with independently confirmed disk and memory headroom, a pinned tool environment, and per-phase measurement still needs a run. |

The exact upstream regression CPU abort budgets are four hours each
for AInvs and CSpec, eight each for Refine, CKernel and CBaseRefine,
and ten for CRefine. These are CPU-time limits while GitHub's hosted
limit describes wall time. The duration of a fresh run remains
unmeasured. Splitting work across hosted jobs would add publication
and verification of the intermediate heaps. Preparing the exact
Isabelle release bundle directly could avoid keeping duplicate
representations in immutable image layers. That route requires its
own bundle and HOL heap identities and disk accounting. The later [hosted provisioning smoke](X64-ISABELLE-HOSTED-SMOKE-01/REPORT.md)
qualifies setup and two strict control proofs on one runner. Docker
root free bytes changed from 94,523,523,072 to 90,650,238,976 across
that setup. These are before-and-after observations. Peak resources
for pulling the image and running the complete release stack remain
unmeasured. The [cold ExecSpec retry](X64-EXECSPEC-COLD-INPUT-01/HOSTED-RETRY-RECEIPT-01/REPORT.md)
now measures the selected ExecSpec portion, with container peak memory
of 11,016,855,552 bytes on the exact hosted run.

## Reproduction and remaining evidence

~~~sh
study=research/runtime-and-systems/RT-38/X64-FRESH-RUNNER-FEASIBILITY-01
python3 -B "$study/audit.py" > /tmp/rt38-x64-runner-summary.json
diff -u "$study/summary.json" /tmp/rt38-x64-runner-summary.json
~~~

The offline audit checks content digests, the release and package
identities, and the public runner row and hosted limit. It independently
reconstructs gzip trailer counts and rejects three controls with a
wrong release, wrong package architecture, or wrong HTTP byte range.
`refetch-ranges.py` repeats the public registry probes for comparison
with the retained receipts. The historical local capacity snapshot
stays separate from the resources a new run actually receives.

LLMLang now has an exact candidate package, source recipe, and a
resource comparison for choosing a runner that can attempt c3.
The smoke now supplies actual host setup observations and effective
proof options. The next test binds exact generated release inputs and
runs selected upstream sessions with peak memory, disk and wall
measurements. Retain full session results and theorem coverage,
including which dependencies were checked and which heaps were
consumed. Criterion c3 remains open. This study contributes zero
independent X64 Isabelle session runs. The network refetch matched
all six archived responses byte for byte.
