# X64-ASPEC-HOSTED-01 one-shot protocol

Freeze against published PR #1090 head
`61966419d6d19a4ebca4a84beba93a5bbebcffd9`, after the independently
checked cold upstream ExecSpec run. The subject is the exact upstream
X64 `ASpec` session alone. Read the separate local ASpec input
qualification before freezing the actual hosted manifest.

1. Require a distinct one-line same-repository PR #1090 request at
   the exact head on attempt 1. Checkout and upload action refs stay
   immutable. No existing smoke, ExecSpec workflow event, or required
   CI configuration changes. No live dispatch from the isolated work.
2. Use unmodified clean sibling l4v/seL4 release trees and the
   upstream `make -C spec L4V_ARCH=X64 ASpec-files design-spec`
   route. Preserve and compare all prior 76 input records using the
   established Kernel_Config comment normalization. Bind every
   ASpec ROOT-listed document and direct theory, with exact VERSION,
   checkout path, and clean Git revision metadata. Keep the actual
   absolute checkout path stable across the host and read-only
   proof container.
3. Use the already qualified exact linux/amd64 Isabelle2025-2 image,
   preinstalled system HOL, and a fresh user heap home. Demand
   effective `skip_proofs=false`, `quick_and_dirty=false`, and
   empty `document_variants`. Preserve strict explicit build options
   and release ROOT digest checks. Set one Isabelle worker, Docker
   caps of 12 GiB and 2 CPUs, at least 8 GiB observed free space at
   provisioning and launch, a 90-minute prover deadline and 115-minute
   overall job limit. These are experiment limits. Prior cold
   ExecSpec memory or time cannot bound ASpec.
4. Require actual ASpec success and its heap hash. Check named
   X64 and Syscall_A theory observations, distinguish the compiled
   Word_Lib parent and ASpec from imported ExecSpec source, and record
   actual dependency plan, transcripts, peak cgroup memory and disk
   samples. Theorem-object assumptions, oracle use, physical behavior
   and full release c3 remain independently open.
5. Wrong upstream input/path, missing local ASpec input qualification,
   ineffective presentation suppression, stale user heaps, resource
   exhaustion or a failed session leaves the hosted result unmet.
