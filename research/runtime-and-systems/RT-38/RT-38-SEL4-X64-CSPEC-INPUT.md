# Upstream seL4 X64 CSpec preprocessing

[X64-M0](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) requires replaying the upstream abstract, design and C refinement chain. The [upstream CI audit](RT-38-SEL4-X64-UPSTREAM-CI.md) records successful official jobs for the default and one-domain X64 configurations, while their exact replay inputs remain unresolved. This experiment runs the pinned upstream recipe that prepares the C input in both domain configurations. It checks the handoff to the later CSpec tooling and shows why the exact domain setting belongs in the proof-input identity.

## Recipe and comparison

The l4v checkout is represented by its exact `spec/cspec/c/Makefile` and `kernel.mk` at `12c300e75bb0ca0c82f76496fafacd7e614c0aba`. Each retrieved recipe is checked against its Git blob identifier. The runner checks all 1,010 regular files in the kernel source archive against the tree for seL4 `62e345c240a15671484530b4e6e069ce266c28d7`, using the prior [build audit](RT-38-SEL4-X64-BUILD-SCOPE.md) helper at its recorded revision. The Makefile runs with `L4V_ARCH=X64`, a fresh `KERNEL_BUILD_ROOT` and that exact `SOURCE_ROOT`. The one-domain run adds `INPUT_NUM_DOMAINS=1`. Both builds target the PC99 platform.

```mermaid
flowchart LR
    Source["Pinned seL4 source and l4v recipes"] --> Make["Make target kernel_all.c_pp"]
    Make --> Ninja["CMake preset and Ninja preprocessing"]
    Ninja --> Output["kernel_all_pp.c and exact recipe copy"]
    Source --> Direct["Direct CMake and Ninja build"]
    Direct --> Compare["Compare C bytes and complete generated configuration"]
    Output --> Compare
    Output -.-> Proof["Separate CSpec generation and Isabelle replay"]
```

The runner checks that the upstream target invokes `kernel_all_pp_wrapper` and copies `kernel_all_pp.c` byte-for-byte to `kernel_all.c_pp`. It also runs CMake directly with the upstream `X64_verified.cmake` preset, using `-DKernelNumDomains=1` for the alternate build. A direct build is simpler for reproducing the C artifact. Running both paths checks how l4v selects the build inputs and avoids assuming that the direct preset models that selection. Cross-build comparison replaces the exact scratch source and build directory prefixes only in preprocessor line markers. Any occurrence of those prefixes outside such a marker fails the comparison. All generated configuration fields are compared as parsed JSON objects, including fields beyond those tabulated below.

## Findings and remaining obligations

| l4v domain setting | Generated `NUM_DOMAINS` | Generated `FASTPATH` | Normalized C bytes | SHA-256 |
| --- | ---: | --- | ---: | --- |
| Default | 16 | true | 800,158 | `8eb449515db88dd56fa7cb8b8023c988df227267535777a7173c57040e4562ac` |
| `INPUT_NUM_DOMAINS=1` | 1 | true | 800,142 | `586b54cd7e95e4a0323bb68f97e68d99a1fd3d9911900121ab364196d8795ec4` |

The two recipes agreed with their direct CMake equivalents, and the normalized C artifacts differed between domain settings. Both fixtures retain the generated fast-path setting. The [upstream baseline](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) separately identifies its proof exclusion. LLMLang evidence that transfers an upstream proof still needs to bind the exact domain profile and theorem exclusions even if both source builds use the same named preset.

The [independent claim audit](../../research-management/RT-00/RT-00-SMT-X64-CLAIM-AUDIT.md) explains why the stock preprocessed C digest differs from the one published in the earlier kernel build study. One regenerated C artifact reproduces both digests when each study's line-marker normalization is applied.

The [bitfield definition replay](RT-38-SEL4-X64-BITFIELD-DEFS.md) extends this C-input check through the three independently buildable definition targets and pins the separate UMM dependency for proof generation.

This replay stops before UMM type and kernel theory generation and records zero Isabelle sessions. Exact official CI manifests and per-session logs are still unresolved. The two local inputs characterize the pinned open-source recipe under the recorded tools. They establish neither parity with every official job option nor a C refinement theorem. No generated kernel code was executed. No timing metrics were collected. The diagram reflects the recipe and comparison boundaries. Hosted Mermaid rendering was outside local validation.

## Reproduction

Prepare the kernel archive, Git tree metadata and temporary package root `TOOLS` as in the [build audit](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction). The [runner](SEL4-X64-CSPEC-INPUT-01/check.py) also retrieves and verifies the two pinned l4v blobs. The [receipt](SEL4-X64-CSPEC-INPUT-01/evidence.json) records tool versions, relevant executable digests, source counts and comparison results. GNU Make 4.4.1 invokes the pinned CMake 3.31.6 and Ninja 1.12.1 environment. Both Python hash seeds produced the same receipt.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-CSPEC-INPUT-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/source.tar.gz" "$out/tree.json" "$TOOLS" \
    > "$out/cspec-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/cspec-$seed.json" || exit 1
done
```
