# RT-38 PC99 SYSCALL and SYSRETQ flags and selectors

**Registry study** `x64-m1-machine-model`, criterion c3.

**Experiment** `RT38-PC99-SYSCALL-RETURN-FLAGS-01`.

**Baseline** Repository `cb892961ffb18600f0ce3cfc7f08d733d96b3e1b`
and upstream seL4 `62e345c240a15671484530b4e6e069ce266c28d7`.

**Evidence** Exact linked instructions, bounded debugger observations
and independent interpretation of the raw register records.

**Decision status** Exploratory under proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and method

The [earlier syscall replay](RT-38-SEL4-X64-BOCHS-YIELD.md)
observes the C handler and the resumed caller.
The [timer replay](RT-38-SEL4-X64-PC99-TIMER-IRQ.md)
checks a different privilege path that saves registers in an
interrupt frame and restores them with IRETQ. This experiment
asks how the processor-side SYSCALL and SYSRETQ instructions
use the kernel's startup register values on the same two exact
PC99 images. It samples the instruction after each step so that
ordinary handler prologue instructions cannot account for the
observed change at the boundary.

STAR provides kernel and user segment selector bases. LSTAR
holds the first kernel instruction for the selected long-mode
entry. FMASK identifies the bits cleared in live RFLAGS on
SYSCALL. RCX and R11 retain the caller's next instruction
address and flags, respectively. The [protocol](PC99-SYSCALL-RETURN-FLAGS-01/protocol.json)
fixes the linked and executable checks before measurement.
The unchanged original Yield and equal-width no-op probes
supply the two routes. The experiment moves no register
values through the debugger.

```mermaid
sequenceDiagram
  participant B as Pinned PC99 boot
  participant U as User probe
  participant C as Processor
  participant K as Kernel
  B->>C: Initialize STAR, LSTAR and FMASK
  U->>C: Execute ordinary SYSCALL
  C->>K: Save next RIP and flags, apply entry selectors and mask
  K->>C: Reach stock SYSRETQ with the saved user projection
  C->>U: Restore RIP, user selectors and flags
```

The transition arrows describe the two sampled instruction
boundaries. The C dispatch and scheduler internals were outside
this experiment.

## Observations

Both images execute three `WRMSR` instructions in the linked
`init_cpu` path. The runner samples `ECX` and the low 32 bits of
each `EDX:EAX` half before the write. After one step it samples
the linked successor. Independent source decoding gives STAR
`0x002b000800000000`, LSTAR `0xffffffff80807778` and FMASK
`0x257fd5`. The linked LSTAR directly names `handle_fastsyscall`.
These are observed write operands and retirements. The study
does not separately execute a readback of the MSRs.

| Checkpoint | RIP | CS / SS | Live RFLAGS | RCX / R11 |
| --- | --- | --- | --- | --- |
| User before SYSCALL | `0x40001b` | `0x2b / 0x33` | `0x202` | `0 / 0` |
| First kernel instruction after one step | `0xffffffff80807778` | `0x08 / 0x10` | `0x002` | `0x40001d / 0x202` |
| Before the linked SYSRETQ | `0xffffffff80807c36` | `0x08 / 0x10` | `0x046` | `0x40001d / 0x202` |
| User immediately after one SYSRETQ step | `0x40001d` | `0x3b / 0x33` | `0x202` | `0x40001d / 0x202` |

Bit 9 is the interrupt-enable flag. The initial `0x202` contains
that bit. The applied FMASK clears it in the live entry state
while R11 retains the full sampled user value. On return,
RFLAGS follows the saved R11 projection. The sampled kernel
instruction immediately before return has different live flags.
The cached selector privileges change from user to kernel and
back. At the next user checkpoint the original stub has
restored the stack pointer, preserving the returned flag and
selector values.

Each image also executes the equal-width no-op on the same
root task. Its next instruction runs with the existing
user selectors, flags, RCX and R11, and the kernel SYSRETQ
breakpoint is never reached. Four offline record changes per
positive profile test the observation matcher. Altering the
LSTAR operand, the live entry interrupt flag, the saved flag
word or the return code selector is refused.

The [raw debugger records](PC99-SYSCALL-RETURN-FLAGS-01/raw-observation.json)
retain exact register lines and opcode encodings at the observed
stops. The [independent audit](PC99-SYSCALL-RETURN-FLAGS-01/audit.py)
redecodes them without reusing the first matcher. Its
[audit receipt](PC99-SYSCALL-RETURN-FLAGS-01/audit-evidence.json)
reconstructs both selector pairs, direct addresses and flag
values. It computes the MSR operands from the raw word pairs.
The [main receipt](PC99-SYSCALL-RETURN-FLAGS-01/evidence.json)
also binds the complete archived kernel and media digests.

## Reproduction and scope

Prepare the two exact ELFs and tools from the
[linked Yield replay](RT-38-SEL4-X64-YIELD-DISPATCH.md#reproduction)
and the [Bochs input setup](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
Use CPython 3.12.14, GNU binutils 2.44 and Bochs 3.0 on
Linux x86-64, with the archived GRUB inputs. The runner
pins the eight upstream Git blobs, previous receipts, actual
debugger and emulation tools and exact kernel bytes. It uses
the existing media recipe with sparse zero ranges and
independent ISO extraction. Each seed executes four boots,
one per image and probe combination.

```sh
study=research/runtime-and-systems/RT-38/PC99-SYSCALL-RETURN-FLAGS-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$SEL4_SOURCE" "$PC99_IMAGES" "$GRUB_TOOLS" "$BOCHS_TOOLS" "$out" \
    --raw "$out/raw-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
  cmp "$study/raw-observation.json" "$out/raw-$seed.json" || exit 1
done
python3 -B "$study/audit.py" > "$out/audit.json"
cmp "$study/audit-evidence.json" "$out/audit.json"
```

Both seeded receipts and raw debugger projections are
byte-identical. The table and sequence diagram express the
scoped observations without a timing chart. Hosted Mermaid
rendering remains unchecked.

The result provides exact observations for ordinary privilege
transitions in one emulator and CPU profile. It covers the
sampled legal flags on one user thread. The hardware platform,
selected formal ISA model, remaining flag combinations, fault
behavior and other transition families require separate evidence.
The next gate is to compare these same encoded operations and
initial states with the independently selected machine model.
[X64-M1 c3](../../research-management/registry/stage-6.json)
remains open.
