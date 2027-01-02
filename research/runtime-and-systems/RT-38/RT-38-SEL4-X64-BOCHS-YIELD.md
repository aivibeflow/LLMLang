# RT-38 one seL4_Yield kernel entry and return in both pinned PC99 images

The [Bochs boot study](RT-38-SEL4-X64-BOCHS-BOOT.md) confirms that both pinned PC99 images enter user mode with PCID enabled. An inert user loop only checks the initial handoff. This experiment asks whether the existing seL4 syscall ABI can enter the exact linked kernel, switch to its translation context and return to the requesting user thread. The probe invokes the named `seL4_Yield` scheduling operation. One booted user thread runs in the emulator, so the experiment makes no claim about how a different runnable thread is selected.

## ABI and controls

The runner derives the syscall identifier from the pinned upstream XML ordering and independently reads the generated kernel header. Both give signed syscall number `-7`. The x86-64 SYSCALL ABI passes that number in RDX. The inline implementation saves the user stack pointer from RSP to RBX, performs `syscall` and copies RBX back to RSP on return. The [probe](SEL4-X64-BOCHS-YIELD-01/probe.S) follows that sequence with an aligned user stack address within its mapped probe page and a fixed marker in R15. It adds no stack memory access.

The debugger places breakpoints before the call, at the exact ELF symbol for `c_handle_syscall`, at the next user instruction and after the user stub restores RSP. The no-call control replaces the two-byte syscall instruction with a two-byte no-op. Both probes share the same recorded instruction addresses and the expected stack restoration. A successful control must reach the later user breakpoint without visiting the handler breakpoint.

```mermaid
sequenceDiagram
  participant U as User probe
  participant CPU as Emulated x86-64 entry
  participant K as Pinned kernel handler
  U->>CPU: SYSCALL with RDX = -7
  CPU->>K: Ring 0 and kernel translation context
  K-->>U: Return to next user instruction
  U->>U: Restore RSP from saved RBX
```

Each breakpoint binds the instruction, privilege, process-context tag and chosen registers. CR3 contains the page-table root and, with PCID enabled, a 12-bit process-context tag. The ring check uses both the code selector's low privilege bits and the cached descriptor's privilege. The test treats kernel entry, return to user code and completion of the ABI stub as distinct observations. Seeing the last user instruction alone cannot establish that the kernel handled the call.

## Observed transitions

| Checkpoint on both exact images | Observed state |
| --- | --- |
| User instruction at `0x40001b` | Ring 3, selector `0x002b`, `RDX = -7`, stack `0x400ff0` saved in RBX, user CR3 `0x0f001001` with PCID 1. |
| Exact `c_handle_syscall` symbol | Ring 0, selector `0x0008`, same syscall number and R15 marker, kernel stack, and kernel CR3 `0x00a1e000` with PCID 0. RCX identifies the next user instruction. |
| First user instruction after the call at `0x40001d` | Ring 3, selector `0x003b`, original user CR3 and R15, saved stack pointer still in RBX. The sampled RSP at this boundary is zero. |
| After the user stub's copy at `0x400020` | Ring 3 and RSP restored to `0x400ff0`, with the same user translation context and marker. |
| Two-byte no-op control on each image | No handler breakpoint visit. The three user breakpoints retain selector `0x002b`, the original user CR3 and stack, and the original RCX. |

The two image profiles use different linked handler addresses, both looked up from their exact ELF symbol table. The observed user selectors differ at initial entry and syscall return, while both have ring-three descriptor privilege. This reinforces the distinction between returning to the requesting user context and reproducing every machine register bit for bit. The userspace stub owns the final RSP restoration. The no-op control shows that a successor instruction can execute without a corresponding trap observation.

This is one repeatable context transition at the ordinary `seL4_Yield` ABI. It does not exercise IPC fast paths, interrupt delivery, user exception returns, address-space shootdowns, concurrent runnable threads or a physical processor. It supplies an exact artifact observation for X64-M1. Machine-model adequacy, wider trap and MMU qualification and source refinement proofs remain open.

## Correspondence to X64-M1

[X64-M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) combines several obligations. The table maps this run to specific parts of that item. In each checked row, the matched ELF identity is a premise. The separate kernel breakpoint in each image is resolved from that image's symbol table, so the observation identifies the real linked entry even when the link address changes.

| X64-M1 obligation | What this run can establish | What a further check must distinguish |
| --- | --- | --- |
| Syscall ABI | The generated ABI value reaches the linked handler in RDX. The return reaches the instruction after `syscall`, and the stub restores the saved RSP. | Other syscall numbers and argument registers, error returns and IPC fast paths. |
| Trap and context | The same user marker crosses a ring 3 to ring 0 to ring 3 transition on both images. The paired no-op retains the user path without a handler visit. | Interrupts, exceptions and a yield that selects a different runnable thread. |
| MMU and TLB | The handler uses the sampled kernel CR3 with PCID 0 and the returning thread resumes with the original user CR3 and PCID 1. | Page translation and permission judgments, cached-entry lifetime and cross-core invalidation. The separate [page walk](RT-38-SEL4-X64-PC99-PAGE-WALK.md) reconstructs one translation from physical words, and the [INVPCID run](RT-38-SEL4-X64-PC99-INVPCID.md) observes issue and completion of one boot instruction. |
| Boot, features and ELF | The test exercises both identified images after the [PCID-enabled boot](RT-38-SEL4-X64-BOCHS-BOOT.md), with the same selected emulated CPU profile. | Broader feature and ELF closure, independent instruction semantics for all reachable forms, and correspondence to physical PC99. |

The emulator, debugger and generated build inputs remain premises of this execution evidence. Running the same probe on two kernel configurations checks that the finding survives that configuration change. The no-op comparison isolates the presence of the call within each configuration. Qualification of the selected ISA model requires separate evidence from these observations. The [linked Yield dispatch replay](RT-38-SEL4-X64-YIELD-DISPATCH.md) follows the selected case and its scheduler call sites on both exact images.

## Reproduction

Use CPython 3.12.14, the pinned C build environment, GRUB and Bochs 3.0 from the [prior exact boot study](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The [runner](SEL4-X64-BOCHS-YIELD-01/check.py) reads earlier LLMLang artifacts at `8e56c4b1868c2d12cc3ea59edb40cf824d22fb34`, rebuilds both seL4 ELF files and verifies their archived identities before replay. The [receipt](SEL4-X64-BOCHS-YIELD-01/evidence.json) retains exact source, package, ELF and ABI evidence. The [debugger record](SEL4-X64-BOCHS-YIELD-01/raw-observation.json) preserves the observed breakpoint register text. Hosted diagram rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-BOCHS-YIELD-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" \
    "$BUILD_TOOLS" "$BOOT_TOOLS" "$BOCHS_TOOLS" \
    --raw "$out/yield-debugger-$seed.json" > "$out/yield-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/yield-$seed.json" || exit 1
done
```
