# RT-38 exact PC99 instruction census and boot FPU control

Study `x64-m1-machine-model/c3`, experiment
`RT38-PC99-M1-TRANSITION-CENSUS-01`, updated 2026-12-20. The LLMLang
baseline is `ee8451e2919dfa917ed6f3fb5e605456544cc9e3`. The protocol was committed before
measurement at `068b70a6f0b03861b4d79ec6ad62194e902a7e24`.
The two stock ELFs derive from seL4 17.0.0
`62e345c240a15671484530b4e6e069ce266c28d7`. The evidence combines
static artifact inspection and bounded executable observations. X64-M1/c3
remains open under the proposed [ADR-084](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Question and scope

[X64-M1](../RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria)
asks for an executable privileged ISA model and a proof or explicit
exclusion for each reachable form and transition. Existing reports establish
individual checkpoints, and the protected scopes are easy to conflate.
This census asks how many of a predefined set of linked instruction forms
actually appear at a measured PC, what evidence is still missing for each
stratum, and whether the exact boot path can extend the former XSETBV
feature observation to XSAVE and XRSTOR at the first saved FPU context.

The [protocol](protocol.json) fixes 57 local form categories across nine
families and eleven raw archives. The program independently disassembles
only 64-bit `.boot` and `.text` using GNU objdump. It verifies the opcode
and virtual-to-physical mapping against exact `PT_LOAD` bytes. For each
Bochs line with a reported PC and opcode, it records the precise source
artifact and JSON pointer and separates user code, mixed startup mode,
unselected linked code and selected linked sites. The fixed profile
generation receipts identify the single-core, non-MCS, PCID-enabled
artifacts and the sole default/override setting difference in fast path.

This inventory is a bounded instruction roster. ADR-076 feature admission
instead constrains the resolved program/provider closure. A reusable
PC99 admission manifest would need full control-flow reachability and a
qualified model over the exact loaded bytes. Counting the decoded image
is useful for missing-work triage, while dynamic full traces alone would
likewise leave unsampled branches. The [proposed proof gates](../../../../draft/adr/084-sel4-x64-end-to-end-verification.md)
keep those obligations explicit. [ADR-076](../../../../draft/adr/076-target-profile-capability-bitset.md)

```mermaid
flowchart LR
  E["Pinned kernel ELF and generated feature flags"] --> S["Independent disassembly and PT_LOAD byte/PA check"]
  O["11 exact archived Bochs trace receipts"] --> J["Join reported PC, opcode, ring and physical mapping"]
  F["New ordinary boot XSAVE/XRSTOR witness"] --> J
  S --> J
  J --> A["Observed linked PCs and scoped state effects"]
  J --> U["Static sites and untested transition strata"]
  A --> M["Future checked system-model replay and reachable closure"]
  U --> M
```

The diagram shows why some observations supply a linked PC while others
supply an independently checked effect. The final model gate requires the
effect and coverage argument together. The counts below concern unique
instruction addresses per ELF, with repeated trace observations retained
separately as provenance.

## Instruction and configuration census

Both ELFs have **448 selected linked sites**, covering **28 of the 57**
preregistered forms in the two sections. **12 sites per image** appear in
the earlier archives. The new FPU control adds **2 sites per image**,
leaving **434 sites** without a matched PC in this corpus. The combined
14 sites represent 12 normalized form categories.

| Family | Forms in roster | Present linked forms | Linked sites | Archived sites | Sites with new control |
| --- | ---: | ---: | ---: | ---: | ---: |
| Descriptor state | 8 | 4 | 4 | 1 | 1 |
| Feature/control MSR | 7 | 5 | 50 | 5 | 5 |
| Control registers | 3 | 3 | 336 | 0 | 0 |
| Translation invalidation | 2 | 1 | 9 | 1 | 1 |
| Entry and return | 6 | 3 | 9 | 2 | 2 |
| Segment bases | 4 | 4 | 10 | 3 | 3 |
| Floating-point context | 11 | 3 | 18 | 0 | 2 |
| Interrupt flags and explicit trap opcodes | 8 | 5 | 12 | 0 | 0 |
| Virtualization forms outside this profile | 8 | 0 | 0 | 0 | 0 |
| Total per ELF | 57 | 28 | 448 | 12 | 14 |

The static decoder identifies 25,026 instruction lines in default and
25,017 in fastpath-disabled. These totals include forms outside the
preregistered roster. The 111 and 114 raw lines, respectively, include
23 and 24 selected sightings, 37 and 39 unselected linked sightings,
6 mixed-startup sightings per profile and 45 user-fixture sightings per
profile. The six mixed-startup addresses match exact ELF load bytes
outside the 64-bit denominator. Register snapshots can establish an
effect even when the executing control-register instruction is outside
the two sections, as shown by the [early long-mode case](../PC99-LONG-MODE-01/REPORT.md).

The preserved full generated configuration reproduces both original
configuration digests. It selects `SYSCALL`, PCID, xAPIC, instruction
FSGSBASE and base XSAVE with mask 3. It excludes SYSENTER, legacy FXSAVE,
the XSAVEOPT, XSAVEC and XSAVES variants, VT-x and IOMMU. Fourteen
listed forms mapped to those disabled configuration routes are also
absent from the selected static sections. The two explicit AMD virtualization
forms in the roster are absent as well. Together with exact configuration,
this distinguishes configured exclusions from linked-but-unsampled forms.
The default fast-path flag is enabled, but the sampled Yield continues
through its regular syscall path. The flags-disabled exception and
signal fast paths contribute no positive path claim. [Derived site and feature receipt](evidence.json)

## New ordinary FPU witness

The prior [XSAVE admission pilot](../RT-38-SEL4-X64-XSAVE-BOOT.md) checked
CPUID, CR4.OSXSAVE, XCR0 and the feature-absent refusal. This boot test
lets the unchanged kernel initialize the idle thread and single-steps the
linked base XSAVE and XRSTOR with the same inert module. At each issue point,
`R14=0xffffffff80a20400` is 64-byte aligned, `EDX:EAX=3` and
`XCR0=3`. Code bytes `410fae26` and `410fae2e` advance to their
exact linked four-byte successors, then the guest reaches its user marker.

| Measured quantity | Both exact images |
| --- | --- |
| XSAVE area and enabled components | 576 bytes, x87 and SSE |
| Bytes unequal to the pre-save area | 6 of 576 |
| Buffer equality | Immediately saved bytes exactly equal the bytes before XRSTOR |
| Saved x87 control / status words | `0x037f` / `0x0000` |
| Saved MXCSR and mask | `0x1f80` / `0xffff` |
| XSTATE_BV and XCOMP_BV | `0` / `0` |

The independent auditor decodes the standard area offsets and compares
the saved values with separate Bochs FPU-register output. The captured
header identifies components in their initial state. The initial values
stay equal across the same-state restore. This is a control for boot
initialization and instruction completion. A noninitial x87/XMM value
across a real thread switch and lazy FPU fault/owner handling remain open.
The runner uses read-only memory inspection and performs no register or
guest-memory writes. [Raw FPU receipt](fpu-raw.json)

## Transition strata and remaining proof

| Stratum | Evidence in this corpus | Required beyond the sample |
| --- | --- | --- |
| Initial mode and descriptor state | Six low-mode checks outside the denominator, first higher-half step, one linked LTR at the 64-bit sample, one IST-backed ordinary IRQ. | Full GDT/IDT loads and privilege-dependent rules, descriptor error behavior and reachability. [Long mode](../PC99-LONG-MODE-01/REPORT.md) · [TSS and IST](../PC99-TSS-IST-01/REPORT.md) |
| IRQ, exception and return paths | 256 linked vector stubs per ELF, one sampled routine for timer vector 157, zero sampled slots of the 32-entry architectural exception/reserved range. Timer IRETQ and user register frame are observed. | Reachable exception routing and error codes, nested delivery and return with separately qualified preconditions. A CPUID feature refusal is an ordinary checked branch. [Timer](../RT-38-SEL4-X64-PC99-TIMER-IRQ.md) |
| Syscall privilege and CPU context | One regular SYSCALL/Yield/SYSRET round trip, three boot writes to STAR/LSTAR/FMASK, FS save/restore and one GS-read PC appearance. | GS-register state effects, other dispatch and ABI cases, reachable direct and indirect fast-path coverage. A next-PC record at RDGSBASE establishes an observed PC. [Return flags](../RT-38-SEL4-X64-SYSCALL-RETURN-FLAGS.md) · [FS context](../PC99-IRQ-FS-CONTEXT-01/REPORT.md) |
| Address translation and invalidation | One user 4-KiB page and one absent null lookup, two startup aliases through one 2-MiB leaf, PCID-tagged user state, and linked type-2 INVPCID operand and completion. | Runtime fault delivery from other address classes, wider permissions and PCID scope, actual invalidation effect and full concrete translation relation. [Page walk](../RT-38-SEL4-X64-PC99-PAGE-WALK.md) · [INVPCID](../RT-38-SEL4-X64-PC99-INVPCID.md) |
| Floating-point state and features | Positive XSETBV admission, coherent feature-absent boot refusal, new same-area initial-state XSAVE/XRSTOR pairing. | Live noninitial state, actual thread switches, alternate enabled instruction forms if any later profile selects them, and model-checked state transfer. [Admission](../RT-38-SEL4-X64-XSAVE-BOOT.md) |

The checklist still requires binding these and other reachable instruction
forms to a checked system-view model. The [candidate-model source audit](../RT-38-X64-MODEL-SOURCE-SCOPE.md)
pins ACL2 X86ISA and a related Sail translation. Neither executable was
present on the measured executor. Published source and application-view
examples support candidate selection. System-view qualification, an
independent architecture comparison and a checked reachable instruction,
fault, context, MMU and trap relation remain open. A next bounded model run
can import the saved 576-byte area, initial x87/SSE states, CR0, CR4, XCR0,
RAX, RDX, R14 and exact linked PC, and compare the two successors and the
same-area initial-state round trip. Matching those observed endpoints
would advance one proof premise within its scope.

## Reproduction and quality review

The [census and auditor](audit.py) use CPython and the recorded GNU objdump.
The [FPU runner](fpu.py) uses the exact stock ELFs, GRUB tools, inert probe
and Bochs binaries from the [original boot setup](../RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction).
The replay under hash seeds 37 and 91 was byte-identical, with raw digest
`0024a1dff4f57ade8ac40a221ae960512d6a7ff092910095ee6830711627eb82`.
The audit refuses seven offline mutations per image covering ELF identity,
mapping, PC, mask, alignment, saved memory and restore successor. The
trust boundary includes the original artifact receipts, disassembler,
the emulator setup, GRUB media tools and Bochs debugger. The table
and graph present categorical observations and counts without a performance
chart.

```sh
PYTHONHASHSEED=37 python3 -B fpu.py "$images" "$grub_tools" "$bochs_tools" --raw seed37.json
PYTHONHASHSEED=91 python3 -B fpu.py "$images" "$grub_tools" "$bochs_tools" --raw seed91.json
python3 -B audit.py "$images" seed37.json --compare seed91.json > replay.json
cmp evidence.json replay.json
python3 -B audit.py "$images" fpu-raw.json
```
