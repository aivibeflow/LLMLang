# RT-38 distinct VT-x and VT-d provider projections on PC99

The [X64 roadmap](RT-38-SEL4-X64-END-TO-END.md#4-staged-research-and-exit-criteria) requires separate evidence for CPU virtualization and device address translation. The [verified build-scope audit](RT-38-SEL4-X64-BUILD-SCOPE.md) records both features disabled. The [scoped SMP and DMA study](RT-38-SCOPED-SMP-DMA-REUSE-2026-11-25.md) gives conditional frame-reuse obligations. This pilot checks what toggling each feature actually changes in the pinned upstream PC99 configuration and its generated C interfaces. It asks whether a one-feature projection can carry exact interface evidence into the combined configuration.

VT-x is CPU virtualization. The CPU-side projection includes vCPU state, the VMCS (virtual machine control structure), EPT (extended page tables) and VPID (virtual-processor identifiers). VT-d is the device-side remapping profile. Its IOMMU (input/output memory management unit) controls device DMA (direct memory access) translation and maintains a separate IOTLB (I/O translation lookaside buffer). The test does not execute either provider.

## Method

The checker verifies every file of the seL4 17.0.0 source archive against the pinned Git tree at kernel commit `62e345c240a15671484530b4e6e069ce266c28d7`. A fresh CMake build directory starts from the upstream single-core non-MCS X64 PC99 preset for each row. All rows explicitly disable the fast path and kernel debug mode. The matrix requests all four combinations of `KernelVTX` and `KernelIOMMU` with verification-build mode both on and off. These eight rows also request 64-bit guests. Two additional rows keep verification-build mode off and disable 64-bit guests while selecting VT-x alone or both features. These rows isolate the effect of the subordinate guest setting.

```mermaid
flowchart LR
    Source["Pinned PC99 preset and source"] --> Matrix["Cross requested VT-x, VT-d and verification mode"]
    Matrix --> Cache["Compare realized cache, JSON and C macros"]
    Matrix --> C["Generate and preprocess kernel C"]
    C --> Bodies["Identify scoped provider bodies by source origin"]
    C --> Names["Check active invocation labels"]
    Names --> Ordinals["Emit exact numeric constants with the C compiler"]
    Bodies --> Evidence["Configuration and source evidence"]
    Ordinals --> Evidence
```

The experiment stops at generated C and the compiler's assembly representation of small integer constants. There was no kernel link, boot, device access or hardware virtualization instruction execution. Source membership is a useful audit input, but a file can appear in the CMake roster while its guarded bodies are absent. The checker uses GCC line markers to attribute actual definition signatures to their source files and excludes prototypes and call sites. The invocation-label check reads the preprocessed enum, then compiles a small constant-only probe from the generated header chain. The emitted integers are the ordinals in that profile.

## Observations

| Verification mode | Requested VT-x and VT-d | Realized | Selected provider bodies | Selected active X86 architecture labels |
| --- | --- | --- | ---: | ---: |
| On | Any of the four combinations | Both off | 0 | 0 |
| Off | Both off | Both off | 0 | 0 |
| Off | VT-x only | VT-x only | 5 CPU | 5 CPU |
| Off | VT-d only | VT-d only | 5 DMA | 3 DMA |
| Off | Both on | Both on | 5 CPU and 5 DMA | 5 CPU and 3 DMA |

All four verification-build rows configure successfully with both feature settings forced to internal `OFF`, including the explicit ON requests. They reproduce the earlier fast-path-disabled JSON and normalized C digests. When verification-build mode is off, the features project independently. The VPID configuration takes its enabled value 1024 with VT-x and its disabled value 0 otherwise. The RMRR (Reserved Memory Region Reporting) configuration takes its enabled value 32 with VT-d and its disabled value 1 otherwise. The 64-bit-guest flag stays off when VT-x is absent. Disabling 64-bit guests keeps the selected provider bodies while changing the labels in the separate x86-64-specific invocation enum.

The source roster keeps the same four files in every row. The CPU bodies come from `object/vcpu.c` and `kernel/ept.c`. The DMA bodies come from `object/iospace.c` and PC99's `intel-vtd.c`. The provider body projection follows the realized feature, including complete absence of all ten selected bodies in the verified and both-off controls.

## Implications for evidence composition

Adding VT-d while holding VT-x and 64-bit guests on shifts each of the five sampled VT-x invocation ordinals by three. For example, `X86PageMapEPT` moves from 44 to 47. Three VT-d labels enter the same enum before all five sampled VT-x labels.

Independently, enabling 64-bit guests adds two labels to the preceding x86-64-specific enum, which shifts the base of the X86 architecture enum. With VT-x alone, `X86PageMapEPT` moves from 42 to 44. The three sampled VT-d label numbers stay the same when VT-x is added with 64-bit guests off. They increase by two when 64-bit guests are also enabled. For example, `X86IOPageTableMap` moves from 39 in the device-only profile to 41 in the combined profile with 64-bit guests. The checker matches the two added guest labels to their source XML feature conditions and preprocessed enum membership.

A composition check has to bind the generated interface of the combined profile, together with its distinct CPU-side and device-side assumptions. A standalone provider receipt that consumes an exact invocation number therefore needs a fresh interface binding when the combined profile changes that number.

This result supports distinct provider and ABI scopes for X64-M6 and exact interface rebinding before the combined-profile work in X64-M7. It does not establish correct lowering or runtime behavior of any provider body, actual VM entry or exit, EPT/VPID semantics, DMA drain, IOTLB completion, isolation or actual support for these features on a particular host. It draws no AMD virtualization or remapping conclusions. The verified-profile observation here is exact input correspondence to the earlier LLMLang build receipt, with no Isabelle execution. X64-M6 and X64-M7 remain open.

## Reproduction

Use the same [pinned CMake, Ninja, compiler, and seL4 source inputs](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction) as the earlier PC99 build study. The [runner](X64-VIRTUALIZATION-PROJECTION-01/check.py) records source and tool identities, cache and generated option values, selected definitions, active invocation ordinals, and normalized C digests in the [receipt](X64-VIRTUALIZATION-PROJECTION-01/evidence.json). A private scratch directory is used for the extracted source and one generated row at a time. The checker reuses the historical normalization of temporary prefixes in preprocessor line metadata only. It uses the same relative directory role as the reference build so paths within those lines compare. Both hash seeds reproduce the receipt. No timing data was collected. The diagram was checked against the replay stages. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/X64-VIRTUALIZATION-PROJECTION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$SEL4_ARCHIVE" "$SEL4_TREE" "$BUILD_TOOLS" "$out" \
    > "$out/projection-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/projection-$seed.json" || exit 1
done
```
