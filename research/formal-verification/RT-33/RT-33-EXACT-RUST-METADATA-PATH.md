# RT-33 — Path sensitivity of an exact native Rust archive

- **Status:** Reproduced bounded compiler-path experiment at two Python hash seeds.
- **Baseline:** Locked server from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, native x86-64 Linux archive, O3.

## Question

The [dual-ABI record experiment](RT-33-EXACT-LAYOUT-DUAL-ABI.md) obtained byte-identical ELF code members while the complete Rust archives changed across runs. This follow-up asks whether variation already exists in the generated Rust source or enters when the same input is compiled under different paths. The question matters for the [production correspondence gate](../../../PLAN.md#review-and-verification-gates), where agreement on runtime observations alone cannot bind a receipt to an exact binary.

## Prior art and sources

The [ordinary native compiler route](../../../draft/src/server/native.rs) writes its generated `package.rs` to a transient directory and launches the compiler there. The earlier artifact replay verified the same fixed-layout packet through both the Rust and C ABI build routes. It localized the reproducibility discrepancy to `lib.rmeta` among the inspected Rust archive members, leaving the trigger unknown. This experiment selects only its big-endian-port layout and O3 Rust route.

## Hypotheses and alternatives

Potential contributors include changed generated Rust, code generation, a changed external dependency declaration, the source pathname, the compiler working directory, and the output pathname. Comparing only complete archives cannot distinguish those causes. Comparing only their code objects would miss changes in metadata delivered to native Rust consumers. The experiment compares both surfaces and varies explicit paths while holding the exact source and relevant compiler invocation fixed.

## Model and assumptions

A pass-through wrapper observes the compiler arguments, working directory and input source before executing the pinned Rust compiler with unchanged arguments. Two ordinary builds reopen the same exact published snapshot in separate catalogs. Both generated sources are identical, at 10,463 bytes. Their compiler invocations differ only in the source and output path arguments, with the working directory set to the generated source's parent in both builds. There are no explicit external crate, library or search-path arguments in this invocation. The Rust sysroot and toolchain remain premises.

The direct controls replay the captured argument list using byte-identical source files in two paths. Separate controls change only the absolute input pathname, only the current working directory, or only the output directory. Further controls give the two distinct source roots a common logical path using the existing compiler option `--remap-path-prefix`. One remap comparison also moves the working directory with its source root, as the production compiler does. That intervention is applied only to the direct control, leaving the normal Toolchain commands unchanged.

```mermaid
flowchart LR
  S["Same published packet snapshot"] --> A["Two ordinary archive builds"]
  A --> T["Capture source bytes, arguments and cwd"]
  T --> U["Recompile while changing only one path"]
  T --> R["Recompile at two roots with a common logical path"]
  U --> E["Compare complete archive, lib.rmeta and ELF member"]
  R --> E
  A --> E
```

GNU `ar` extracts the metadata and code member for each artifact. The comparison uses exact bytes on all three surfaces. A literal search verifies whether the exact source pathname is visible in the metadata or code. That search does not decode the metadata schema.

## Results

| Pair compared | Whole archive equal | Rust metadata equal | ELF code member equal |
| --- | --- | --- | --- |
| Two ordinary same-snapshot builds | No | No | Yes |
| Identical direct invocation repeated | Yes | Yes | Yes |
| Change only absolute source pathname | No | No | Yes |
| Change only compiler working directory | No | No | Yes |
| Change only output directory | Yes | Yes | Yes |
| Two source paths mapped to one logical path | Yes | Yes | Yes |
| Two source roots and working directories mapped together | Yes | Yes | Yes |

Each ordinary archive's exact source pathname occurs once in its metadata and zero times in its ELF code member. The changed-source control contains its own input pathname. Both remapped controls contain the same logical source pathname. In the working-directory-only pair the full working directory strings are absent from the archive members. The byte difference there establishes path sensitivity under that control without identifying the metadata field or encoding that carries it.

Every ordinary and controlled code member matches the previously archived O3 code-member digest. The controlled pairs show that either source path or working directory changes suffice to reproduce metadata and archive variation for this source. Path remapping makes both measured pairs byte-identical in the direct experiment.

## Limitations and decision boundary

The comparison covers one fixed source, one Rust version and target, and the selected O3 archive route. It leaves additional nondeterminism, alternative Rust compilers, other dependency graphs and all reasons for the working-directory-only metadata difference open. The experiment does not modify the ordinary backend, its policy or its exact artifact identity. A code-object digest is evidence for the named member and cannot substitute for whole-archive identity when the archive is the claimed artifact. No timing data was collected.

## Draft impact and traceability

The result advances the [production evidence gate](../../../PLAN.md#review-and-verification-gates) alongside the [dual-ABI comparison](RT-33-EXACT-LAYOUT-DUAL-ABI.md). It supports recording source and compiler path context when evaluating reproducible Rust backend output under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md), with no change to gate status or archive policy.

## Reproduction

Use the same locked server, CPython 3.12.14, Rust 1.85.1 and GNU binutils 2.44 as the dual-ABI comparison. The [runner](EXACT-RUST-METADATA-PATH-01/run.py) uses an [argument-capture wrapper](EXACT-RUST-METADATA-PATH-01/capture-rustc.py) and writes the exact [generated input](EXACT-RUST-METADATA-PATH-01/generated.rs). Both observed seed runs reproduce that input and the [stable comparison receipt](EXACT-RUST-METADATA-PATH-01/evidence.json) byte for byte. The separately retained [observed digests](EXACT-RUST-METADATA-PATH-01/observed-digests.json) identify each sampled archive, metadata and code member. A new run can change raw path-bearing identities. The diagram was checked against the actual comparison order. Hosted rendering was not tested.

```sh
study=research/formal-verification/RT-33/EXACT-RUST-METADATA-PATH-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/run.py" "$LLMLANG_SERVER" "$RUSTC" "$(command -v ar)" \
    --generated "$out/source-$seed.rs" --raw "$out/raw-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/generated.rs" "$out/source-$seed.rs" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
