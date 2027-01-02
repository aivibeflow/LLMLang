# Upstream seL4 X64 bitfield definition theories

[X64-M0](../../../PLAN.md#651-sel4-x86-64-end-to-end-verification-rt-38-extension) depends on a C-to-Isabelle build chain with distinct generated artifacts. The [CSpec preprocessing audit](RT-38-SEL4-X64-CSPEC-INPUT.md) produces the exact C input and the [configuration replay](RT-38-SEL4-X64-KERNEL-CONFIG.md) produces the independent kernel settings theory. This study tests the bitfield definition targets, which are part of the upstream CSpec build. It asks which outputs can be reproduced on the pinned sources before the Isabelle-generated UMM artifact exists, and whether the definition text depends on the tested domain and fast-path settings.

## Method

The runner verifies all 1,010 kernel source files at seL4 revision `62e345c240a15671484530b4e6e069ce266c28d7`. It binds the two Makefile recipe blobs and `mk_umm_types.py` at l4v revision `12c300e75bb0ca0c82f76496fafacd7e614c0aba`. It uses the upstream l4v Makefile to produce a fresh CSpec input and then calls the three named `_defs.thy` Ninja targets. The three profiles are stock PC99, one domain, and fast path disabled. The previous normalized C digest is verified for stock and one-domain profiles. The runner checks raw byte equality across profiles for each definition file, their declared theory names and the relative `KernelState_C` import destination. The parsed command counts are lexical counts of top-level markers. They do not measure proof size or coverage.

```mermaid
flowchart LR
  Source["Pinned kernel bitfield sources and l4v recipe"] --> Build["Configure and generate CSpec C input"]
  Build --> Prune["Generate preprocessed bitfields and C prune input"]
  Prune --> Defs["Three definition theory files"]
  Build --> UMM["Isabelle C parser supplies umm_types.txt"]
  UMM --> Proofs["Three proof-generation targets"]
  Defs --> Full["Complete kernel_theories target"]
  Proofs --> Full
```

The definition route has a smaller dependency set than the full build. The proof-generation route needs a Universal Memory Model (UMM) description from the C parser. The source script invokes Isabelle to generate it. The runner deliberately leaves the UMM input absent, queries each proof target's declared dependency and compares the result with the direct `kernel_theories` failure. It supplies no replacement input and exercises no proof-skip option.

## Findings

| Theory file | Bytes | Record declarations | Definition declarations | Lemma declarations |
| --- | ---: | ---: | ---: | ---: |
| `generated/arch/object/structures_defs.thy` | 116,582 | 58 | 142 | 87 |
| `generated/plat_mode/machine/hardware_defs.thy` | 247 | 0 | 0 | 1 |
| `generated/sel4/shared_types_defs.thy` | 2,336 | 3 | 3 | 1 |

The three normalized C artifacts differ across the profiles. Each of the three generated theories is byte-identical across those profiles. The small hardware file still imports `KernelState_C` and contains a lemma declaration. In all three profiles Ninja finds the same `umm_types.txt` dependency for every queried proof target. The full target exits with code 1 and names `hardware_proofs.thy` as its first missing dependency consumer. The exact output paths and file digests are in the receipt.

For LLMLang, definition text alone cannot identify the kernel configuration or certify that the corresponding C proof pipeline ran. A reproduction should bind configuration, C input, UMM artifact and exact checker scope. The observed byte equality concerns these three configurations. No Isabelle parser or proof session ran, no proof-generation theory was produced, and no generated kernel code was executed.

## Reproduction

Prepare `$out/source.tar.gz`, `$out/tree.json` and `$TOOLS` as in the [PC99 build audit](RT-38-SEL4-X64-BUILD-SCOPE.md#reproduction). The [runner](SEL4-X64-BITFIELD-DEFS-01/check.py) checks both upstream pins, rebuilds the raw target artifacts and compares the [receipt](SEL4-X64-BITFIELD-DEFS-01/evidence.json) across seeds 37 and 91. Tool versions and executable identities are recorded there. The diagram was inspected against the Make and Ninja relationships. Hosted rendering was outside local validation.

```sh
study=research/runtime-and-systems/RT-38/SEL4-X64-BITFIELD-DEFS-01
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/source.tar.gz" "$out/tree.json" "$TOOLS" \
    > "$out/bitfield-defs-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/bitfield-defs-$seed.json" || exit 1
done
```
