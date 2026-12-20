# RT-13 real descriptor lifecycle through raw Linux syscalls

**Study ID:** `RT13-REAL-DESCRIPTOR-RAW-LINUX-01`

**Registry criterion:** [`backend-effect-portability/c2`](../../research-management/registry/stage-6.json)

**Status:** Completed for the raw Linux x86-64 and AArch64 descriptor variants.

**Baseline:** `f25984aa44fd6294f31c4b1700fb23e963d99f24`

**Evidence type:** Executable and linked artifact inspection

**Decision status:** No change to the compiler, runtime, target selection or LLMLang specification.

## Problem and hypotheses

The [hosted Linux replay](RT-13-REAL-DESCRIPTOR-LINUX-USER.md) covers libc descriptor calls on AArch64 and RV64GC with QEMU Linux user mode. The historical [raw Linux ABI study](../../runtime-and-systems/RT-10/RT-10-LINUX-SYSCALL-ARCHITECTURES-2026-11-25.md) checks low-level read, write and exit from freestanding ELF on native x86-64 and user-emulated AArch64. This experiment asks whether the same real-file descriptor lifecycle preserves its full observations through direct Linux syscall instructions and without libc. A difference in syscall outcome, control order, cleanup, file bytes or result would falsify agreement for the corresponding target and case.

## Completion criteria

The [preregistration](REAL-DESCRIPTOR-RAW-LINUX-01/criteria.json) pins the architecture-specific ABI, optimization intents, inherited cases and independent checks before execution.

| Criterion | Observation | Scope |
| --- | --- | --- |
| C1 · Exact ABI and frozen inputs | Both static ELF64 machine variants had no interpreter, dynamic segment, needed library or undefined symbol. Disassembly matched the declared syscall numbers, instruction and number register for each adapter. | Clang and LLD 19.1.7 with native x86-64 and emulated AArch64 Linux ABIs. |
| C2 · Complete ordered effects | All 28 ordinary cases per replay match the independent Python oracle and the exact prior Linux raw case records after translating raw negative errno. | Seven cases per ELF with two architectures and O0/O2. |
| C3 · Independent trace and link refusal | Twelve traced launches per replay confirmed the actual file open, write, close and `fcntl` decisions. LLD rejected the wrong-machine entry object. | Native strace for x86-64 and QEMU guest trace for AArch64. |
| C4 · Independent roots and scope | Two separate roots produced identical four ELF digests, full case observations and tracer dispositions. | One host kernel and guest emulation configuration. |

## Prior art and alternatives

The [first descriptor study](RT-13-REAL-DESCRIPTOR-LIFECYCLE.md) checks actual files through Linux libc and Node WASI. It supplies the shared model and previous raw user-space observations. This experiment follows the architecture separation of the prior raw ABI study and adds open, close and fcntl to the exercised syscall set. The earlier raw ABI fixture used LLVM 23.1.1. The new experiment measures a toolchain variant with LLVM 19.1.7, a different case population and exact new artifact identities. Running only the libc executable on both targets would leave direct instruction selection, ELF startup and raw errno untested.

## Formal model and assumptions

The case runner creates a real file in an isolated directory. The freestanding process uses raw `openat` to obtain a descriptor and applies the shared contract. An admitted length in `[0, 3]` attempts one write of that prefix of `abc`, then a close even after a failed write. An invalid length returns status 4 and performs no write or close in the operation. A separate `fcntl(F_GETFD)` probe checks whether the descriptor is live. The fixture then closes any descriptor that remains owned by the harness.

Bit 0 of the operation result marks a write failure or incomplete transfer. Bit 1 marks a close failure. A Linux syscall returning `-9` carries raw EBADF. The runner compares it with errno 9 in the original libc sample and checks the independent model with the same errno vocabulary. The fixed-width 64-byte receipt travels on process stdout. The Python runner separately reads actual payload bytes from the real file. Startup, probe and final harness cleanup have distinct observations. The tests use regular files and controlled missing/read-only descriptors.

```mermaid
flowchart LR
  cases["Pinned file cases and Python oracle"] --> c["One freestanding C workload"]
  c --> x["x86-64 syscall adapter, native Linux"]
  c --> a["AArch64 svc adapter, QEMU Linux user"]
  x --> file["Actual host file and descriptor outcomes"]
  a --> file
  x --> sx["Native strace"]
  a --> sa["Guest syscall trace"]
  file --> cmp["Compare raw receipt, actual bytes and previous libc observations"]
  cases --> cmp
  sx --> order["Check external syscall order"]
  sa --> order
```

The compiler and LLD produce static ELF in both lanes. x86-64 exercises the kernel ABI natively. AArch64 exercises guest instructions and syscall translation to the same host kernel through QEMU Linux user mode.

## Experiments and method

**Fixture:** [Freestanding C](REAL-DESCRIPTOR-RAW-LINUX-01/contract.c), [entry and syscall adapters](REAL-DESCRIPTOR-RAW-LINUX-01/syscalls.S), [runner](REAL-DESCRIPTOR-RAW-LINUX-01/run.py), and the [unchanged earlier case inventory](REAL-DESCRIPTOR-LIFECYCLE-01/criteria.json), [Python oracle](REAL-DESCRIPTOR-LIFECYCLE-01/run.py), and [observations](REAL-DESCRIPTOR-LIFECYCLE-01/evidence.json).

**Tool versions:** Debian Clang, LLVM objdump, LLVM nm and LLD 19.1.7, GNU readelf 2.44, strace 6.13, QEMU AArch64 Linux user 10.0.13, Python 3.12.14 and host Linux x86-64 kernel 6.18.64.

**Expected output:** Zero exit and a [JSON receipt](REAL-DESCRIPTOR-RAW-LINUX-01/evidence.json) with all case outcomes and exact artifact digests matching across two temporary build roots. Each root checks 28 ordinary and 12 traced launches. Running the wrong-machine linker case must fail before it emits an ELF.

Both target builds use `-ffreestanding -fno-builtin -fno-stack-protector -fno-pie` and O0 or O2. LLD emits an executable from exactly the C workload and assembly entry. The C record initializes its wire slots explicitly. An initial probe with aggregate initialization caused Clang to emit an undefined `memset` at O0 and was refused by the no-undefined link before any artifact execution.

| ABI operation | x86-64 syscall number | AArch64 syscall number |
| --- | ---: | ---: |
| openat | 257 | 56 |
| write | 1 | 64 |
| close | 3 | 57 |
| fcntl | 72 | 25 |
| exit | 60 | 93 |

The x86-64 adapter loads the number into `eax` and moves the fourth C call argument from `rcx` to syscall register `r10` for `openat`. AArch64 loads the number into `x8` and uses the C argument registers for these calls. The runner checks the linked instructions and immediates with objdump. It then runs the whole process and compares its independent observations. The initial file open, selected descriptor activity, and diagnostic receipt write are distinct in the traces. Both independent tracers were available.

## Results and evidence classification

| Execution profile | Intent | Ordinary cases per replay | Traced cases per replay | Exact ELF bytes |
| --- | --- | ---: | ---: | ---: |
| x86-64 native Linux | O0 | 7 | 3 | 2,240 |
| x86-64 native Linux | O2 | 7 | 3 | 1,720 |
| AArch64 QEMU Linux user | O0 | 7 | 3 | 2,424 |
| AArch64 QEMU Linux user | O2 | 7 | 3 | 1,768 |

The ordinary case outcomes are experimental results for the selected artifacts. File size and lack of dynamic dependencies are measurements on those artifacts. They do not establish general throughput, program size, or a portability guarantee. The categorical counts and exact traces are retained in the ledger.

### Negative results and controls

Write on a read-only descriptor returns raw `-9` and still allows close. Selecting an absent descriptor returns raw `-9` on write, close and probe. Invalid lengths return 4 and cause no operation-phase write or close. The trace of the invalid writable case shows open, a live probe and then harness cleanup.

The skipped-close control preserves status 0 and the bytes `abc`. The native and guest traces independently show `openat → write → probe → close` with probe success, because only the harness releases the descriptor after measuring it. In the ordinary traced case the order is `openat → write → close → probe`, and the probe returns EBADF. LLD separately refused the AArch64 entry object in the x86-64 link.

## Limitations and remaining target evidence

The experiment extends the [target matrix](RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md) rows `x86_64-linux-raw` and `aarch64-linux-raw` with an actual descriptor lifecycle via the prepared LLVM 19.1.7 profile. The latter still relies on QEMU user-mode translation rather than an AArch64 kernel and physical board. This is a bounded pair of backend target profiles for the same workload. The embedded, atomic, JavaScript-only, and Windows rows still need their separately identified resource tests. The [hosted follow-up audit](REAL-DESCRIPTOR-LINUX-USER-01/matrix-audit.json) records the other rows and does not serve as new raw execution evidence. The control corpus does not cover concurrent descriptor swaps, real short progress, close errors on live descriptors, LLMLang source lowering, or broader kernel syscall semantics.

## Decision boundary and draft impact

[PLAN §6.2](../../../PLAN.md#62-backend-selection-and-cross-backend-validation) gains matched raw-ABI evidence for a real descriptor workload. `backend-effect-portability/c2` remains partial across the wider target matrix. No new production backend, default architecture or runtime assumption is selected here.

## Reproduction and quality-gate review

The command relies on prepared tools and the unchanged predecessor fixture files. The runner makes two temporary roots and verifies exact artifact and observation equality within the invocation.

```sh
fixture=research/compiler-and-translation/RT-13/REAL-DESCRIPTOR-RAW-LINUX-01
python3 -B "$fixture/run.py" --clang "$CLANG19" --clang-libraries "$CLANG_LIBS" \
  --linker "$LLD19" --readelf /usr/bin/readelf --objdump "$LLVM19_BIN/llvm-objdump" \
  --nm "$LLVM19_BIN/llvm-nm" --strace /usr/bin/strace --qemu-aarch64 "$QEMU_AARCH64" \
  > /tmp/rt13-raw-linux.json
cmp "$fixture/evidence.json" /tmp/rt13-raw-linux.json
```

Receipt equality requires the same tools and host version fields. A blocked native ptrace attempt can be reported as a controlled trace limitation while the native executable still runs untraced. Q1–Q5 were self-reviewed for exact traceability, method, claim scope, controls and decision boundary. The independent Python and syscall-trace checks address different observations. Separate researcher review remains pending.
