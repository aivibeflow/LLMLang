# RT-38 boot-time XSAVE admission on both pinned PC99 images

- **Research item:** RT-38 / X64-M1
- **Registry study ID:** `x64-m1-machine-model`
- **Experiment ID:** `RT-38-X64-XSAVE-BOOT-01`
- **Status:** Completed for the experiment scope. X64-M1 remains open.
- **Outcome:** Supported within scope.
- **Decision status:** No decision requested.
- **Baseline:** LLMLang `ed47c9fde55b0fa52cc119adaf37ef195a5fb6af` (PR 1090 branch snapshot). seL4 17.0.0 `62e345c240a15671484530b4e6e069ce266c28d7`.
- **Evidence type:** Mixed source, linked bytes and executable observation.
- **Updated:** 2026-12-19
- **Normative boundary:** Exploratory evidence for the proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md).

## Problem and hypotheses

The earlier [INVPCID replay](RT-38-SEL4-X64-PC99-INVPCID.md) captured XCR0 equal to 1 during kernel address-space setup. The [inert ring-three handoff](RT-38-SEL4-X64-BOCHS-BOOT.md) later captured XCR0 equal to 3. These were separate runs. This study tests which linked boot instruction changes XCR0, what admits it, and whether the observed change agrees with the generated configuration. It covers the two exact single-core images from the [PC99 build study](RT-38-SEL4-X64-BUILD-SCOPE.md).

The positive hypothesis is that each image checks the XSAVE feature bit in CPUID leaf 1, sets CR4.OSXSAVE and executes its linked XSETBV with the configured x87 and SSE mask. It should move XCR0 from 1 to 3 before reaching the existing probe. The negative hypothesis is that a consistent Bochs profile that clears that feature bit follows the linked early refusal on the same fast-path-disabled kernel and media.

## Completion criteria and evidence

The [protocol](SEL4-X64-XSAVE-BOOT-01/protocol.json) fixes the historical inputs, criteria and falsifiers before disassembly or boot observations.

| Criterion ID and observable test | Expected outcome or falsifier | Observed result and scope | Evidence link and independent check | Remaining work and next test |
| --- | --- | --- | --- | --- |
| C1 · Bind XSAVE admission and XSETBV to both exact linked ELFs. | Both source and linked branches match the expected configured route. A digest difference, mismatched load bytes or unresolved instruction location falsifies the test. | Both images contain CPUID and XSETBV in `Arch_initFpu` at the same linked addresses and use the archived configuration for this branch. | [Receipt](SEL4-X64-XSAVE-BOOT-01/evidence.json). Git blob identifiers, archived generated-configuration hashes and file-backed PT_LOAD bytes independently constrain the extracted source, profile and GNU disassembly. | Check remaining reachable FPU instruction forms against a candidate system-level ISA model. |
| C2 · Observe feature admission, XSETBV retirement and the inert marker. | Observe the feature, OS enable, operands, new XCR0 and exact successor. A mismatch or missing marker falsifies the positive route. | Both images issue XSETBV with ECX=0 and EDX:EAX=3. XCR0 changes from 1 to 3 at the linked successor. Both reach the original ring-three marker. | [Debugger checkpoints](SEL4-X64-XSAVE-BOOT-01/raw-observation.json). Source and configuration predict the mask independently of Bochs. Older traces independently bound the preceding and subsequent boot phases. | Exercise state save/restore and fault behavior, and compare against a qualified system model or physical platform. |
| C3 · Reach a feature-off refusal and check altered observations. | A consistent feature-off profile that reaches the leaf check should follow its linked refusal. Any altered positive record accepted by the matcher falsifies the record control. | Same fast-path-disabled image and media, with XSAVE and its dependent Bochs AVX features excluded, reaches the refusal instruction. All six altered records are refused. | [Raw negative and receipt](SEL4-X64-XSAVE-BOOT-01/raw-observation.json) and [control results](SEL4-X64-XSAVE-BOOT-01/evidence.json). Only the Bochs CPU profile changes in the executed negative control. Record controls run offline. | A second execution backend with a consistent feature-off model would independently test the same refusal path. |

## Prior art and alternatives

The [earlier GRUB qualification](RT-38-SEL4-X64-BOOT-QUALIFICATION.md) recorded a QEMU XSAVE diagnostic with a separately built image. The current refusal trace follows the branch in the exact archived fast-path-disabled kernel using the same media as its positive run. The [machine model source study](RT-38-X64-MODEL-SOURCE-SCOPE.md) describes the ACL2 and Sail candidates. An accepted definition of privileged instruction semantics would allow this observation to be compared with a model under identical machine inputs. A physical trace or a second configured emulator would provide an additional execution comparison. An offline disassembly alone binds the instructions to their files and leaves actual register effects unresolved.

## Formal model and assumptions

XSAVE denotes the x86 extension for saving selected processor state components. XCR0 selects the components managed by the extension. Mask 3 enables x87 and SSE. CR4.OSXSAVE is the operating-system enable control for the extension. Here the configuration selects the generic XSAVE variant, mask 3 and a 576-byte context bound. The source expectations come from the pinned [FPU initialization source](https://github.com/seL4/seL4/blob/62e345c240a15671484530b4e6e069ce266c28d7/src/arch/x86/machine/fpu.c) and four source blobs recorded in the receipt.

The diagram shows the checked route at the points sampled by the debugger. The observed refusal point precedes XSETBV. The positive route includes the sampled size comparison and the later inert user marker.

```mermaid
flowchart LR
  ELF["Pinned image and generated profile"] --> Leaf["CPUID leaf 1 at Arch_initFpu"]
  Leaf -->|XSAVE advertised| Enable["OSXSAVE set, XCR0 selected, mask 3"]
  Leaf -->|XSAVE clear| Refusal["Linked early refusal instruction"]
  Enable --> Step["XSETBV step: XCR0 changes from 1 to 3"]
  Step --> Size["CPUID leaf 0x0d compared with 576-byte bound"]
  Size --> Marker["Existing inert user marker, XCR0 equals 3"]
```

The executable checks assume the pinned CPU model and firmware, correct debugger readback, and a repeatable boot from the exact kernel and probe bytes. The checker separates those assumptions from the source and ELF checks. The diagram makes no statement about hidden FPU state or saved context layout.

## Experiments and method

- **Fixture:** [Generated default configuration](SEL4-X64-XSAVE-BOOT-01/default-configuration.json), exact default and fast-path-disabled ELF files from the [build receipt](SEL4-X64-BUILD-SCOPE-01/evidence.json), pinned source archive and Git tree, and the [previous Bochs media and inert marker](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). The single literal FASTPATH edit to the default JSON reproduces the published fast-path-disabled configuration hash.
- **Tool versions:** CPython 3.12.14, Bochs 3.0 with pinned firmware and plugins, GNU binutils 2.44 and util-linux `script` 2.41.5 on x86-64 Linux. [The receipt](SEL4-X64-XSAVE-BOOT-01/evidence.json) carries exact tool hashes.
- **Expected output:** Exit 0 with both positive profiles, one same-image feature-off negative, one emulator-configuration refusal and six refused record mutations. Both checked-in JSON outputs reproduce byte-for-byte.

The runner checks exact source, tooling, previous receipts and generated configuration hashes. GNU objdump locates instruction addresses and forms in the linked function. A separate calculation from each ELF's file-backed load segments extracts the raw bytes at the linked addresses. The media builder rewrites the generated ISO with sparse zero ranges and verifies its full logical bytes against the generator output. The prior GRUB checker independently extracts the boot payloads and reproduces the archived kernel and probe identities. This keeps the per-run ISO allocation below 2 MiB. The debugger reads registers, sets instruction breakpoints and single-steps with the original guest program.

Set these paths to the pinned [build and Bochs inputs](RT-38-SEL4-X64-BOCHS-BOOT.md#reproduction). Supply the archived ELF files as `upstream-default.elf` and `fastpath-disabled.elf` under `KERNEL_ELF_DIR`. Run from the repository root.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-XSAVE-BOOT-01
scratch=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" \
    "$SEL4_ARCHIVE" "$SEL4_TREE" "$KERNEL_ELF_DIR" "$GRUB_TOOLS" "$BOCHS_TOOLS" \
    "$scratch" --raw "$scratch/debugger-$seed.json" > "$scratch/evidence-$seed.json"
  cmp "$study/evidence.json" "$scratch/evidence-$seed.json"
  cmp "$study/raw-observation.json" "$scratch/debugger-$seed.json"
done
```

## Results and evidence classification

| Claim ID | Claim | Primary class | Scope and bounds | Evidence pointer | Falsifier or missing evidence |
| --- | --- | --- | --- | --- | --- |
| XS-01 | Both images bind the same admission and XSETBV instructions to `Arch_initFpu`. | Experimental result | Two exact linked ELF files with matched generated profiles. | [Instruction and source entries](SEL4-X64-XSAVE-BOOT-01/evidence.json) | Different ELF digest, file bytes or symbol extent. |
| XS-02 | Both positive boots observe CR4.OSXSAVE enabled and XCR0 moving from 1 to 3. | Observation | Two profiles in one pinned Bochs environment. | [Raw before and after checkpoints](SEL4-X64-XSAVE-BOOT-01/raw-observation.json) | Different preconditions, operand, successor, XCR0 or user endpoint. |
| XS-03 | The consistent restricted CPU profile reaches the linked refusal with the feature bit clear. | Observation | Same fast-path-disabled ELF and media, with the dependent feature family also excluded. | [Raw CPUID and refusal checkpoints](SEL4-X64-XSAVE-BOOT-01/raw-observation.json) | Positive checkpoint reached with that negative profile. |
| XS-04 | The checker rejects all three altered positive records per profile. | Experimental result | Six mutations of archived observations. | [Control results](SEL4-X64-XSAVE-BOOT-01/evidence.json) | Any accepted changed feature bit, retirement PC or XCR0 mask. |

Both positive CPUID leaf-1 reads return ECX `0x77faf3bf`, including XSAVE bit 26. The pre-XSETBV snapshot has ring-zero CS, CR4.OSXSAVE set, and XCR0 equal to 1. The bytes `0f 01 d1` at `0xffffffff8010be3d` select XSETBV. One step reaches `0xffffffff8010be40` with XCR0 equal to 3. Both later compare CPUID leaf `0x0d` EBX equal to 576 bytes with the configured context bound at `0xffffffff8010be44` and reach the same inert marker at `0x40000a` with XCR0 still equal to 3.

### Negative results, rejected options and UNKNOWN

The feature-off run returns ECX `0x43fae3bf` in leaf 1 and reaches the refusal instruction at `0xffffffff8010be70` with CR4.OSXSAVE still clear. The debugger stops before this instruction. Excluding XSAVE alone leaves AVX enabled and Bochs rejects that inconsistent CPU model before guest execution with exit 1. The executed control therefore excludes `xsave,xsaveopt,avx,avx2,avx_f16c,avx_fma`. This isolates the observed gate outcome on unchanged kernel bytes and leaves causal claims about single-feature CPU changes open. Offline controls flip the observed feature bit, modify the post-step XCR0, or modify the retirement address and each fails the positive observation matcher.

## Limitations and threats to validity

The two Python hash seeds test receipt reproducibility. They use the same emulator, CPU model and instrumentation. The two kernel profiles differ in their FASTPATH setting and share the XSAVE configuration and observed function bytes. Hardware behavior, formal ISA correspondence, user FPU instructions, lazy context switching, save and restore, MXCSR behavior, size-limit failure and exceptional delivery remain untested. The earlier INVPCID and user snapshots are separate executions tied to the same artifacts. The readback relies on Bochs register and debugger semantics. Sparse allocation is a workspace constraint, with no performance or storage benchmark inferred from these runs.

## Decision boundary and recommendation

This experiment provides a small exact positive and negative boot trace for the FPU/XSAVE part of X64-M1. It can serve as a differential fixture for a candidate system-level machine model. A disagreement on feature admission, the XCR0 write or the linked refusal would trigger review of that model, the emulator and the pinned configuration. Full privileged instruction closure still requires a selected model, an exact loaded-image correspondence argument and independently corroborated machine behavior.

## Draft impact and traceability

The [X64 research roadmap](RT-38-SEL4-X64-END-TO-END.md) assigns reachable FPU/XSAVE coverage to X64-M1 under KRN-02 through KRN-06. This result adds two observed positive routes and one exercised refusal to the [PLAN X64-M1 entry](../../../PLAN.md), with the broader ISA, ABI and boot obligations still open. The proposed ADR-084 remains exploratory.

## Reproduction and quality-gate review

The two hash seeds reproduced both the structured receipt and the raw debugger JSON byte-for-byte. Q1 pass for traceability to the preregistered protocol and roadmap. Q2 pass for the inspectable method and pinned source, profile, ELF and tool identities. Q3 pass for classifying source, linked-byte and execution evidence separately. The ELF load-byte check is independent of objdump, and media extraction is independent of boot execution. Q4 pass for the executed feature refusal and six record falsifiers. Q5 pass for keeping the one-emulator observation within its scope and retaining formal and hardware correspondence as open. The Mermaid flow was checked against the observed paths. Hosted rendering and separate reviewer sign-off are pending.
