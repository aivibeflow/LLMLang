# RT-00 PC99 report relationships and module identity

- **Research item:** [PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus), RT-00.
- **Status:** Completed for the build, boot qualification, Bochs handoff, Yield and page-walk reports at the pinned checkpoint.
- **Outcome:** The two exact kernel ELF identities are continuous. The Bochs report overstates the cross-emulator identity of the complete user module.
- **Baseline:** `e74323c3d7ea385937b599436bc3249ab0d704d5`.
- **Evidence type:** Executable comparison of Git-pinned sources and receipts.
- **Decision status:** No decision requested.
- **Updated:** 2026-12-19.

## Problem and existing source evidence

The [companion architecture review](RT-00-COMPANION-ARCHITECTURE.md) already assesses the four English/Russian document pairs, including the concept's partial translation and later alignment on ADR-082 and ADR-083. All eight files exactly match the reviewed publication. The earlier scope and limitations still apply, so this study turns to the newer PC99 report relationships.

The [Bochs handoff report](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-BOOT.md) describes its use of the same upstream kernel ELF images, GRUB handoff and module bytes as the [QEMU boot qualification](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOOT-QUALIFICATION.md). This audit asks which identities actually transfer, whether later reports repeat or extend the observations, and what this means for the evidence cited under X64-M1.

## Scope, method and alternatives

The replay joins the five reports' receipts by the two kernel profiles, then compares the exact digest of each ELF, GRUB script and user module at the same comparison boundary. A module is the entire file passed by GRUB. Its loadable program occupies a subsection. A module can retain the same compact ELF prefix while its complete bytes and length change. The original media builder explicitly checks that padding adds only zero bytes. The [prior independent claim audit](RT-00-LATE-VERIFICATION-CLAIMS.md) separately rebuilt the inert probe and reproduced both digests.

A relationship inferred from the same profile name, an emulator label or shared language can miss changes in media. This audit uses the exact fields and source assertions instead. A fresh emulator run could test repeatability of the observations, while the distinction here concerns the identity recorded for the original experiment.

```mermaid
flowchart LR
    A["Two exact kernel ELF identities"] --> Q["QEMU exact-profile qualification with compact probe"]
    A --> B["Bochs handoff with padded inert probe"]
    D["Separate QEMU diagnostic kernel"] --> P["QEMU diagnostic handoff with padded inert probe"]
    P -->|same padded module| B
    B --> W["Fresh physical reads with the exact boot media"]
    A --> Y["Yield and no-call variants with different modules"]
```

The initial emulator observations and follow-ups share the named kernel identities only along the edges from the exact build. The padded module joins the diagnostic QEMU media and Bochs boot media. That edge does not carry the diagnostic kernel identity.

## Results

| Relationship | Exact comparison and affected claim |
| --- | --- |
| QEMU exact-profile checks → Bochs handoff | The two ELF hashes and the GRUB script digest agree. QEMU's exact runs packaged the 4,592-byte compact inert module; Bochs packaged the same compact prefix padded to 12,582,912 bytes. Module hashes differ in both profiles. The exact-profile QEMU report still records the early PCID refusal. Bochs supplies an additional successful endpoint on the exact kernels in a different CPU/emulator and media configuration. The pair does not isolate the impact of changing only the emulator. |
| QEMU diagnostic handoff → Bochs handoff | The padded inert module and GRUB script have the same hash. Both raw diagnostic kernel hashes differ from the two exact kernel hashes. The diagnostic ring-three endpoint and the PCID-enabled Bochs endpoint remain separate observations. |
| Bochs handoff → Yield replay | The two exact kernel hashes and GRUB script carry forward. The call and no-call modules each have a distinct digest from the inert module and from one another. The kernel breakpoint is present only for the call variant in each profile. This adds one syscall and user ABI return boundary to the evidence. |
| Bochs handoff → page-walk replay | The [page-walk runner](../../runtime-and-systems/RT-38/SEL4-X64-PC99-PAGE-WALK-01/check.py) requires exact equality to the earlier Bochs boot media receipt and pins its raw trace. The physical reads preserve the same expected probe address and CR3. The [Yield report](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-BOCHS-YIELD.md) supplies contextual evidence for a different user/handler sequence. Its receipt is outside the page-walk input map. |

The module claim applies to both upstream-default and fast-path-disabled configurations. A precise replacement for the ambiguous wording is: “Both exact kernel files, the GRUB script and the compact probe are shared with the QEMU qualification. Bochs uses a padded module identical to the one in the QEMU diagnostic route.” The original receipts preserve both whole-module hashes and distinguish the two routes.

## Limitations and decision boundary

The claims above are source and receipt correspondence observations. A reconstructed media comparison does not replay execution, establish correctness of either emulator's hardware model, or prove physical PC99 behavior. Early feature rejection, bounded user mode, one syscall return and independent decoding of one captured translation each concern a different boundary. The reports therefore remain distinct even when they reuse exact artifacts. At the checkpoint [X64-M1](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) is open and [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md) remains proposed. This review does not change their scope or any draft file.

## Reproduction and traceability

**Fixture:** [comparison receipt](PC99-REPORT-RELATIONSHIPS-01/evidence.json) with the exact source blobs, source lines and media identities.

**Tool versions:** Git 2.56.1 and CPython 3.12.14 on Linux.

**Expected output:** exit code 0 when the [runner](PC99-REPORT-RELATIONSHIPS-01/check.py) independently resolves the Git sources, verifies the positive digest matches, rejects whole-module equality for the exact-profile routes, and reproduces the archived comparison.

```sh
study=research/research-management/RT-00/PC99-REPORT-RELATIONSHIPS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --verify "$study/evidence.json" || exit 1
done
```

Q1 traceability, Q2 inspectable method, Q3 evidence classification, Q4 negative comparison and Q5 decision boundary pass for the scoped documentary review. No private fixture, emulator execution or hosted diagram rendering was used.
