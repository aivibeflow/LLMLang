# RT-38 FS base preservation through a stock PC99 timer interrupt

Study `x64-m1-machine-model/c3`, experiment `RT38-PC99-IRQ-FS-CONTEXT-01`.
The [revision audit](../../../research-management/RT-00/RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify advance registration at `80769061`.
The protocol specifies LLMLang baseline
`d2f666da4f4bb7cb84c3a8be6277c52367cf7df6`. The stock seL4 source is
`62e345c240a15671484530b4e6e069ce266c28d7` (17.0.0). The bounded experiment
supports FS base preservation in both sampled single-core emulated profiles.
Criterion c3 remains open. This evidence informs the proposed
[ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and method

Can an ordinary LAPIC timer interrupt save the running thread's FS base and
restore it before resuming that thread? The [prior timer study](../RT-38-SEL4-X64-PC99-TIMER-IRQ.md)
samples the interrupt frame, GPRs and page-table context. The
[syscall return study](../RT-38-SEL4-X64-SYSCALL-RETURN-FLAGS.md) samples
selectors and flags through a synchronous path. FS is separate architectural
state. User code can use the FS segment base to address thread-local storage
(TLS). A correct register frame and instruction pointer can still leave the
next FS-relative read dependent on an incorrectly preserved base.

The user fixture installs the base of its own aligned, immutable eight-byte
marker with `WRFSBASE`, then loops using `RDFSBASE` and a guarded
`%fs:0` load. The kernel's generated configuration enables the FSGSBASE
instructions and leaves the self TLS-base syscall disabled. The hardware
enable bit `CR4.FSGSBASE` is checked at observation points. The control
replaces five bytes of the user write with a five-byte NOP. Its guard skips
the FS-relative load if the observed base differs from the fixture address.
Both fixtures receive the natural local Advanced Programmable Interrupt
Controller (LAPIC) timer interrupt. The runner changes the user module and
the debugger's stop points only. It samples registers and reads a slot in the
live kernel thread control block (TCB) through the debugger.

```mermaid
flowchart LR
  U["User owns fixture bytes · WRFSBASE or NOP"] --> I["Natural LAPIC interrupt · vector 157"]
  I --> S["Kernel RDFSBASE and store into current TCB"]
  S --> R["Same TCB slot loaded and WRFSBASE executed"]
  R --> Q["IRETQ resumes ring three"]
  Q --> G{"RDFSBASE equals fixture address?"}
  G -->|Yes| M["Load marker from FS offset zero"]
  G -->|No| Z["Keep marker output zero"]
```

The diagram traces the sampled FS value. The exact stored offset is recovered
from the linked save and restore instructions. The user fixture's
`RDFSBASE`, conditional jump and segment-relative load are independently
decoded from its linked, file-backed bytes. Reusing the earlier inert user
module would exercise the timer with zero FS, which cannot discriminate a
missing save or restore. A request through a dedicated syscall would test a
different application boundary. Replaying the NOP control preserves fixture
layout and reaches the same interrupt boundary with the zero base.

## Checks and observations

| Check | Result in scope | Evidence and remaining boundary |
| --- | --- | --- |
| Linked scope and attribution | Both exact kernels bind vector 157, the prior interrupt stub and `IRETQ` to file-backed bytes. The FS read and write decode as `f3480faec2` and `f3480faed2`. The store and restore load encode the same displacement `0x2f0`. | The pinned source identifies the FS field and enabled instruction branch. The runner independently checks disassembly, ELF load segments and live checkpoints. The protocol pins exact source and inherited receipts. |
| Save, restore and user read | Both write runs capture `0x400028` in the kernel operand, then in TCB memory, then in the linked restore operand. After `IRETQ` the user read observes base `0x400028` and its marker `0x4653434f4e544558`. | Raw Bochs register excerpts and actual eight-byte memory windows. TCB address `0xffffff800f008400` is observed at the sampled save and restore points. Old FS word is zero in every run. |
| No-op control | Both runs take the same ordinary timer and return path with zero in the observed FS base and marker outputs. | Independently checked guard bytes branch around the FS-relative load when the zero read differs from the fixture address. The executable load segment changes by exactly five user opcode bytes. |
| Evidence falsifiers | Wrong slot displacement, incorrect saved word, incorrect restore operand and mismatched user marker each fail for each positive profile. | Eight refusals from offline substitutions into copied observations. See the [derived results](evidence.json) and [auditor](audit.py). |

| Exact kernel profile | User instruction | Saved FS word | User FS after IRQ | User marker | Resumed RIP |
| --- | --- | --- | --- | --- | --- |
| Upstream default | Write | `0x400028` | `0x400028` | `0x4653434f4e544558` | `0x400017` |
| Upstream default | NOP | `0x0` | `0x0` | `0x0` | `0x40000c` |
| Fastpath disabled | Write | `0x400028` | `0x400028` | `0x4653434f4e544558` | `0x400022` |
| Fastpath disabled | NOP | `0x0` | `0x0` | `0x0` | `0x400022` |

Both observer replays cover two profiles and two variants per seed, with one
interrupt per variant. The RIP differences across variants are valid positions
in the user loop. These are discrete state checks, so the table and trace
diagram carry the complete comparison without a measurement chart.

## Reproduction and scope

Exact boot configuration, firmware, Bochs and GRUB artifacts use the
[existing setup](../RT-38-SEL4-X64-BOCHS-BOOT.md). The [build scope receipt](../SEL4-X64-BUILD-SCOPE-01/evidence.json)
pins the unchanged kernels. The [protocol](protocol.json) records source
archive, tree and relevant source blob hashes and the inherited evidence
inputs. The emulator samples one vCPU with its configured Haswell model.
The runner records the kernel, user module, ISO and runtime artifacts and
archives debugger output and dumped bytes in the
[raw observation](raw-observation.json).

From this directory, supply the same input paths as the prior boot run along
with its exact source archive and tree receipt.

```sh
PYTHONHASHSEED=37 python3 -B check.py "$archive" "$tree" "$images" "$grub" "$bochs" --raw seed37.json
PYTHONHASHSEED=91 python3 -B check.py "$archive" "$tree" "$images" "$grub" "$bochs" --raw seed91.json
python3 -B audit.py seed37.json --compare seed91.json
python3 -B audit.py raw-observation.json
```

The repeat comparison removes the generated ISO container hash, which includes
packing timestamps, and compares the raw payload identities, linked facts and
checkpoints. Both runs share the Bochs engine and observer assumptions. The
separate auditor checks numerical state and the offline falsifiers against the
raw registers, linked encodings and memory dumps.

The result covers FS for one application thread, one marker address and one
ordinary interrupt per sampled boot. Wider context switching, GS base, nested
interrupts, other enabled instruction paths, an independently qualified
processor model and physical executions remain separate obligations. A next
model test can seed the observed user FS state and TCB slot, execute the exact
linked `RDFSBASE`, store, load, `WRFSBASE` and `IRETQ` sequence with the
sampled machine inputs, and independently compare each resulting state.
The wider c3 coverage and model correspondence gates require their own
evidence before the sampled FS transition can contribute to a closure claim.

## Evidence review

| Question | Basis |
| --- | --- |
| Is each observation linked to the pinned inputs? | Protocol, source blobs, exact ELF payloads, original vector receipt and linked fixture bytes. |
| Can the reported values be derived independently? | The audit parses the raw register text, byte windows and instruction encodings. |
| Is the evidence classified by boundary? | Source/ELF checks and executable emulator observations are identified separately above. |
| Would a wrong interpretation be detected? | The ordinary NOP control and four independent offline mutations per positive run discriminate the stated checks. |
| Does the proposed decision match the evidence? | This supplements the bounded M1 transition coverage and requests no adoption or criterion closure. |
