# Upstream seL4 X64 Kernel_Config theory generation

[X64-M0](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) depends on the kernel settings imported by the upstream abstract and design sessions. The [CSpec preprocessing study](RT-38-SEL4-X64-CSPEC-INPUT.md) checks the generated C input. This follow-up runs the separate upstream `config` target and checks that its generated Isabelle/HOL definitions correspond to the intended profile. It also asks whether changing a command-line profile argument invalidates a completed `config` target when the build directory is reused.

## Method

The experiment verifies all 1,010 regular kernel source blobs at seL4 commit `62e345c240a15671484530b4e6e069ce266c28d7` and four exact l4v recipe blobs at `12c300e75bb0ca0c82f76496fafacd7e614c0aba`. It runs `make L4V_ARCH=X64 config` in three fresh recipe directories with default, one-domain and fast-path-disabled settings. The upstream Makefile selects CMake's `no-compiler.cmake` configuration route. CMake still identifies the installed C compiler. This target generates headers and theory text without compiling a kernel image. The runner parses the generated theory independently of the upstream generator. It compares the domain count, priority count and word size with both the generated header and JSON, checks the x86-64 and VT-x definitions, and checks the two configurations previously used to build the [PC99 ELF artifacts](RT-38-SEL4-X64-BUILD-SCOPE.md).

```mermaid
flowchart LR
  Pins["Pinned kernel source and l4v recipes"] --> Make["Make config in a profile-specific directory"]
  Make --> CMake["CMake configuration headers and JSON"]
  CMake --> Theory["Generate Kernel_Config.thy"]
  CMake --> Reader["Independent configuration and definition checks"]
  Theory --> Reader
  Theory -.-> Sessions["Later Isabelle session builds"]
  Make --> Reuse["Change domain argument in the existing default directory"]
  Reuse --> Stale["Observe unchanged 16-domain theory"]
```

The separate configuration target is cheaper to replay than the full upstream CSpec route. Comparing its output with the earlier compiled profile checks the artifact identity shared by the two routes. Starting from a completely fresh configuration directory provides a baseline for the reuse control. The control tests only the direct `config` invocation under the observed dependency graph.

## Findings

| Configuration | `numDomains` value | `CONFIG_FASTPATH` definition | Total definitions |
| --- | ---: | --- | ---: |
| Default PC99 | 16 | `True` | 37 |
| Fresh `INPUT_NUM_DOMAINS=1` | 1 | `True` | 37 |
| Fresh `KERNEL_CMAKE_EXTRA_OPTIONS=-DKernelFastpath=OFF` | 16 | Absent | 36 |

The default and fast-path-disabled JSON digests exactly equal the corresponding prior kernel build digests. Among the 37 parsed default definitions, the one-domain variant changes only `numDomains`. The fast-path-disabled variant removes only the `CONFIG_FASTPATH` definition. Both variants retain x86-64, 64-bit words, 256 priorities and `config_VTX = False`. The receipt preserves all parsed definition names, types and values. An omitted constant and a constant defined as false are distinct theory inputs.

In the reused default directory, invoking the same target with `INPUT_NUM_DOMAINS=1` reports `Nothing to be done for 'config'`. The complete theory file remains byte-identical at 16 domains. The fresh build produces 1 domain. The l4v rule's completion marker is named for the architecture preset. The command-line value change leaves its declared file prerequisites unchanged in this control. For LLMLang proof-input binding, the generated digest and the interpreted profile are therefore both relevant. The experiment leaves higher-level l4v and CI directory-management behavior unmeasured.

This is a replay of upstream configuration and theory generation, with zero Isabelle sessions. Theory imports were checked as text. Isabelle parser acceptance, UMM type generation, checked bitfield proofs and X64 abstract/design/C refinement all remain open. The theory status does not extend the [upstream proof scope](RT-38-SEL4-X64-UPSTREAM-BASELINE.md) to the fast path.

## Reproduction

Prepare `$out/source.tar.gz`, `$out/tree.json` and `$TOOLS` as in the [PC99 build audit](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction). The [runner](SEL4-X64-KERNEL-CONFIG-01/check.py) records the pinned recipes, exact tool versions and identities and the generated evidence in the [receipt](SEL4-X64-KERNEL-CONFIG-01/evidence.json). Theory digests replace only four scratch-path prefixes and the generator's copyright year in its leading comment. All definitions and imports remain literal. Raw bytes are compared for the reuse control. Both seeds produced identical receipts. The diagram was checked against the recipe commands; hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-KERNEL-CONFIG-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/source.tar.gz" "$out/tree.json" "$TOOLS" \
    > "$out/kernel-config-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/kernel-config-$seed.json" || exit 1
done
```
