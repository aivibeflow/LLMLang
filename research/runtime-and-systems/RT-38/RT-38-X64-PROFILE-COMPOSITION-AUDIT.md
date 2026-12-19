# RT-38 exact PC99 profile and evidence composition audit

[X64-M7](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) requires a common subject and an explicit composition argument for the combined SMP, virtualization and DMA profile. The proposed [ADR-084](../../../draft/adr/084-sel4-x64-end-to-end-verification.md) treats exact artifact identity, replay, machine semantics, policy and assumptions as separate requirements. This audit asks which current receipts share an exact subject, which attach to a different phase or profile, and whether the existing VT-x/VT-d configuration can actually realize a two-core request with the same scheduler domains.

## Completion criteria and evidence

**Study ID:** `X64-PROFILE-COMPOSITION-AUDIT-01`

| Criterion | Falsifying outcome | Result and exact evidence | Remaining scope |
| --- | --- | --- | --- |
| M7-A · Reconcile each proposed evidence link with its pinned subject | A reused digest differs or an out-of-scope transfer is accepted. | The [independent comparison](X64-PROFILE-COMPOSITION-AUDIT-01/evidence.json) checks 58 links and refuses all nine scope mutations. | Check executable startup, physical observations and security policy on the realized combined target. |
| M7-B · Measure topology selection with virtualization requests held fixed | Realized core, domain or feature values disagree between cache and generated output. | Five CMake settings agree with generated JSON and header. At 16 domains the two-core request realizes one core, while the one-domain request realizes two. | Bind a newly built and loaded ELF to a qualifying proof profile before composing evidence. |

## Cross-artifact method

At LLMLang checkpoint `6d6e606ba6760c435a40229f0ab42b470db39d92`, the checker independently resolves 58 declared digest links across 30 pinned inputs. It checks the l4v revision, seL4 source, generated theory configuration, kernel ELF, media, selected execution states and invocation numbers through the recorded relationship relevant to each observation. The earlier [PC99 relationship audit](../../research-management/RT-00/RT-00-PC99-REPORT-RELATIONSHIPS.md) already establishes compact versus padded probe identities. This study uses those boundaries and adds later loader, INVPCID, dispatch, SMP model and virtualization evidence to the profile comparison. The two original build profiles remain distinct throughout the replay.

```mermaid
flowchart LR
  S["Upstream theorem declarations, generated inputs and official CI"] --> G["Replay and source-refinement obligation"]
  E["Two exact single-core ELF identities"] --> L["GRUB handoff and loaded intervals"]
  L --> P["Same inert media in separate user, INVPCID and page-walk observations"]
  E --> Y["Different media for Yield and its no-call control"]
  C["Combined configure-only result"] --> R["Combined binary, model and policy still needed"]
  M["Conditional two-core ordering model"] --> R
  G --> R
```

The arrows show the identity checks and the remaining obligations. In particular, the loader and user milestones share inputs and remain separate runs. Treating every stage as one execution would require a state relation that the present receipts do not establish.

| Evidence boundary | What carries through | What remains outside the transfer |
| --- | --- | --- |
| M0 upstream preparation | The same pinned l4v commit appears in source declarations, generated proof inputs and six official CI success records. The generated default and fast-path-disabled `Kernel_Config` settings match the corresponding exact build inputs. | No independently run Isabelle session or composed source theorem is available for these artifact identities. The published upstream scope is C functional correctness without fast path. The official CI metadata does not recover the exact release job inputs. |
| M1/M3 exact images and initial RAM | Nine recorded kernel references per profile match its whole ELF digest. The Bochs loader, INVPCID and inert user observations use the same media. The fresh page walk pins that media and matches its CR3 and probe PCID. A separate load proof checks the conditional union of the observed segment intervals. | The loader entry has paging off and RIP at the ELF entry. The user endpoint has paging on and a different RIP. Neither a matched input nor the load relation discharges the intervening startup transitions, loaded objects beyond those checked intervals, independent ISA qualification or physical PC99 conformance. |
| Yield and fast path | For each image the Yield and dispatch studies agree on the call and no-call media and 48 common register fields at the four syscall checkpoints. The dispatch control reaches only the three user checkpoints. | Yield uses a different module from the inert probe and executes one regular syscall. The configured fast-path bit in the default image supplies no executed fast-path observation or theorem. The QEMU exact route has another module identity and the diagnostic endpoint uses its own separately built profile. |
| M5 conditional SMP | The two-core ordering model pins the same upstream kernel revision and names the exact source order exercised by its abstract oracle. | Its completion marker and the real platform's invalidation, delivery and ownership are separate premises. The two booted PC99 images were single-core. |
| M6 separate and combined providers | VT-x and VT-d each select matching generated provider bodies outside build verification mode. A combined projection exists and changes sampled invocation numbers relative to stand-alone configurations. | Provider availability, exact interfaces, hardware feature realization, global policy and a checked combined source-to-binary theorem remain distinct. The combined projection was configured and preprocessed with one core. |

An executable comparison accepts the exact loaded kernel and inert module match and rejects nine proposed scope transfers. The rejected comparisons include the other fast-path image, either alternate module, substituting loader state for the user endpoint, using a one-domain theory for the reference configuration, substituting the one-core provider projection for SMP, carrying old VT-x ordinals into the combined enum, promoting source preparation to checked proof and accepting a configuration as a binary theorem. The precise missing or unequal fields are in the receipt. These comparisons are controls for this audit, with no new production admission rule.

## Fresh combined topology configuration

Five clean configure-only runs use the same seL4 17.0.0 kernel source and tools as the archived [VT-x and VT-d projection](RT-38-X64-VIRTUALIZATION-PROJECTION.md). All request VT-x, VT-d and 64-bit guest support with fast path and debug mode off. The first four cross one and two requested cores with one and 16 scheduler domains outside verification-build mode. The last row repeats the two-core, one-domain request with verification-build mode on. The checker compares CMake cache entries with generated JSON and the SMP header flag.

| Scheduler domains | Requested cores | Verification-build mode | Realized cores / SMP | Realized VT-x / VT-d |
| ---: | ---: | --- | --- | --- |
| 16 | 1 | Off | 1 / off | on / on |
| 16 | 2 | Off | 1 / off | on / on |
| 1 | 1 | Off | 1 / off | on / on |
| 1 | 2 | Off | 2 / on | on / on |
| 1 | 2 | On | 2 / on | off / off |

The two 16-domain rows match the exact earlier M6 combined configuration JSON. CMake succeeds even when it masks the two-core request as an internal, unavailable value of 1. The pinned `config.cmake` declares the one-domain prerequisite for `KernelMaxNumNodes`. With one domain, changing the core request from one to two changes just the realized core count and SMP flag. Comparing the 16-domain combined profile with the realized two-core profile changes those two fields, `NUM_DOMAINS` from 16 to 1, and `NUM_DOMAIN_SCHEDULES` from 100 to 2. Separately, turning on verification-build mode preserves the realized two-core setting but forces both feature switches off. The verification setting and CMake exit status are therefore insufficient indicators of the actual combined profile or its proof scope.

## Implications and limits

The two-core combined configuration is a concrete candidate with a different scheduler context from the archived M6 combined case. A later composition proof needs an exact ELF and resolved SPG for that context, checked startup and machine relations, actual SMP rendezvous and guest/device behavior, and an explicit policy and observation model. The audited source and bounded model results can guide those obligations but do not fill them. The candidate was never linked, booted, run on physical hardware or examined by Isabelle. X64-M7 remains open. No timing samples were taken.

## Reproduction

Use the [pinned PC99 build environment](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction) with the exact kernel source archive and Git tree. The [runner](X64-PROFILE-COMPOSITION-AUDIT-01/check.py) binds historical inputs through the immutable LLMLang checkpoint and records current source and tool identities. The [receipt](X64-PROFILE-COMPOSITION-AUDIT-01/evidence.json) records every projected option change, archive input digest, checked predecessor-link count and refusal field. Both hash seeds reproduce the receipt. The Mermaid source was reviewed against the evidence paths. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/X64-PROFILE-COMPOSITION-AUDIT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" "$BUILD_TOOLS" "$out" \
    > "$out/composition-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/composition-$seed.json" || exit 1
done
```
