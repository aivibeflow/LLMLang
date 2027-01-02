# OS-07-ENTRY-01 — Can UnknownSyscall mediate every Linux entry?

Preregistration for [OS-07](../README.md#os-07-compatibility-environments),
`os-linux-abi/c1`, PLAN §6.5, LLMLang main
`aa6074dbf2ea2333acca53531f2267a66abe8d3c`. Exploratory, no decision.
[ADR-084](../../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
is proposed. No verification dependency or language change.

> Map syscall and register conventions, test number collisions and native
> entry exposure, and document the interception strategy and required
> changes. Reject an unsafe route even when ordinary programs succeed.

This phase tests one necessary condition for complete mediation. Does
the pinned dispatcher always choose the unknown-call handler for inputs
from the [fixed client](../OS-07-ELF-01/REPORT.md) and for the same Linux
call number with varied third arguments? The prior service interpreted
each instruction itself. Its success cannot answer this question.
Development inspected upstream source and disassembly and reproduced
the pinned kernel build before registration. Branch predictions are
known. This is a prospective functional cross-check, no blind evaluation.

## Subject and mapping

Use the [build receipt](../../SEL4-X64-BUILD-SCOPE-01/evidence.json)
for upstream seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`,
X64_verified.cmake, PC99 single core, KernelFastpath=OFF, non-MCS
(master API), no debug, printing, benchmarks or VT-x. Require the exact
generated configuration and ELF. In this archive inspect the following.

| Boundary | Contract and source |
| --- | --- |
| Linux x86-64 static client | SYSCALL, RAX number then result or negative errno, RDI/RSI/RDX/R10/R8/R9 arguments. RCX and R11 clobbered. The client uses at most four arguments. [Assembly](../OS-07-ELF-01/client.s) |
| Entry selection | src/arch/x86/kernel/boot.c selects init_syscall_msrs in src/arch/x86/64/kernel/vspace.c. LSTAR names handle_fastsyscall. SYSENTER is the alternative configuration. No assumption that INT, compatibility mode or another exception is mediated. |
| Native ABI | src/arch/x86/64/traps.S saves RCX as NextIP and R11 as flags. RDI is cap or badge, RSI message info, R10/R8/R9/R15 message words, RDX the syscall word. Native replies use the message ABI. Linux RAX alone cannot select a native operation. |
| Restart and dispatch | src/arch/x86/c_traps.c sets FaultIP to NextIP minus two. A completed Linux call must resume at NextIP with the Linux result. A restart needs explicit policy. c_handle_syscall passes the RDX word as RDI to slowpath. |
| Authority | src/api/syscall.c routes Call, Send and NBSend to invocation, Recv and NBRecv to receive, Reply and ReplyRecv to reply state and Yield to scheduling. Reaching the native dispatcher does not imply any particular capability, successful action or observable effect. |

The following diagram separates static correspondence from executed code.
Only the two outgoing slowpath branches are under instruction emulation.

```mermaid
flowchart TD
  A[Archived ELF register rows] --> C[Select RDX using linked entry ABI]
  B[Frozen boundary controls] --> C
  C --> D[Exact PC99 slowpath in Unicorn]
  D --> E[Stop at handleSyscall]
  D --> F[Stop at handleUnknownSyscall]
  G[Independent client predictions and master XML] --> H[Compare ordered PCs and argument]
  E --> H
  F --> H
```

## Frozen tests and decision

[Driver](run.py) and [identity checks](inputs.py) bind the base inputs
and exact protocol commit. Use the single service trace for 414243 in
[first.jsonl](../OS-07-ELF-01/raw/first.jsonl), 23 sites in order.
This is historical register input only. No second execution of the
file-service experiment. Preserve PC and RAX/RDI/RSI/RDX/R10. Follow
with all 13 ordered [controls](fixture.json), signed values reduced to
64 bits. Compare zero with each master selector at fixed RAX=0,
the lower neighbor, zero-extension and high bit, and vary RAX alone.
These are isolated register inputs, never issued to the host kernel.
The unit is one deterministic branch, 36 total, no statistical inference.

Execute the original ELF text LOAD at a constant slide, with a private
stack and only the selector argument live. Stop on entry to the first
callee within six instructions. No call body runs. The [checker](check.py)
uses [independent register predictions](../OS-07-ELF-01/audit.py),
API-master XML declaration order, the fixed instruction encodings and
linked PCs. It checks the entry handoff separately with objdump.
Shared trust includes source and ELF pins, build environment, Python,
the architectural calling convention and the emulator for the observed
trace. The checker cannot authenticate fabricated logs. Reject missing,
extra, duplicated, reordered, wrong-subject, changed-verdict, register,
site, argument and PC mutations.

Reject fault-only mediation for unrestricted inputs if any confirmed
case reaches handleSyscall. Expect all ordinary sites to take the other
branch and all eight native selectors to enter native dispatch. A
contradiction falsifies that prediction. Disagreement with XML, unavailable
build, incomplete rows, budget exhaustion or accepted corruption precludes
a validated verdict. Publish every failure. Even unanimous unknown
dispatch would establish only this finite necessary condition.

Keep c1 open pending a native entry and fault-reply test, all applicable
entry paths, actual restricted CSpace and reply rights, and independent
effects and register checks. A restricted thread mode would need to
intercept before any native fast or slow dispatch, preserve Linux state,
isolate the handler's authority and revise corresponding proofs. A VM
moves this boundary to guest supervision with separate machine assumptions.
Instruction interpretation costs emulation. Recompiling a wrapper changes
the source-compatibility question. No LLMLang kernel, boot, hardware,
timing comparison, proof or capability exercise is claimed.

## Reproduction and cost

Publish the exact protocol commit on the shared branch and independently
record its full SHA and reachability before using registered mode. Use a
clean detached checkout at that SHA. Run from this directory. Set SRC
to the archive from
[upstream](https://codeload.github.com/seL4/seL4/tar.gz/62e345c240a15671484530b4e6e069ce266c28d7),
TOOLS to the private unpacked [packages](../../SEL4-X64-BUILD-SCOPE-01/packages.json)
using the [system dependencies](../../RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction),
WHEEL to the [pinned Unicorn wheel](../OS-07-ELF-01/fixture.json),
and OUT to an empty external directory. Use absolute paths. Debian
x86-64, system Python 3.13.5, binutils 2.44. No network during testing.

```bash
set -eu
rev=$(git rev-parse HEAD)
mode=dev
# Only after publication confirmation, change mode to registered.
ulimit -v 3145728
timeout 180 /usr/bin/python3 -B run.py "$mode" "$rev" "$SRC" "$TOOLS" "$WHEEL" "$OUT/build" >"$OUT/raw.jsonl" 2>"$OUT/run.err"
timeout 30 /usr/bin/python3 -B check.py "$mode" "$rev" "$SRC" "$OUT/build" "$OUT/raw.jsonl" >"$OUT/check.json" 2>"$OUT/check.err"
cat "$OUT/check.json"
```

Development uses just selector 42, outside the series. Use fresh OUT
per mode. One registered build (-j2), one series and one audit, no
retries. Bound each process to 3 GiB virtual memory, reserve 1 GiB
scratch, wall limits 180 and 30 seconds. Preserve commands, versions,
exit codes, elapsed time including failures, stdout and stderr. Retain
the build locally for independent inspection or reproduce it from the
same pins. Report partial denominators and missing units separately.
Do not infer physical performance from these budgets.
