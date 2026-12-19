# RT-00 — Archived paths identified by their producers

The [all-file-type audit](RT-00-RECEIPT-ALL-FILE-TYPES.md) found equal-content candidates for 189 fields but had no evidence that these paths were the ones selected by the archived runners. This follow-up asks which source paths can be recovered from the actual manifest-writing expressions. It covers eleven selected receipts with inspectable Python path construction in five research directions. It contributes to [PLAN §0.2](../../../PLAN.md#02-establish-research-quality-and-decision-rules), where evidence provenance and validity of the underlying claims are separate questions.

The checker uses the original study tree, `6361ff9c47719d6feb24b5839236895a4e2dd55b`. It reads the exact manifest-producing expression and relevant assignments from each pinned Python source. It interprets only the selected syntax for construction of path lists, alias maps and labels. Three explicit cross-module bindings follow the named imported file to its declared path constant. The one wildcard is evaluated against regular Git blobs in the specified adjacent directory. The verifier does not import the producer modules or run the experiments. It independently hashes every selected blob, compares the complete label/digest map to its archived receipt, and requires every previously unresolved selected field to match the reconstructed path.

```mermaid
flowchart LR
    P["Pinned producer and source declarations"] --> M["Reconstruct label-to-path map"]
    M --> G["Read each named archived Git blob"]
    R["Original archived receipt"] --> C["Compare complete field labels and digests"]
    G --> C
    A["Earlier equal-content candidates"] --> D["Record the path selected by the producer"]
    C --> D
```

The declaration route identifies a source role before the comparison to equal-content candidates. In JIT shared conformance, the archived `cranelift-checked-add/Cargo.lock` and the adjacent JIT materialization lockfile have identical bytes. The producer selects the former through its `JIT` directory binding and `files` list. A digest-only method cannot resolve that selection.

| Direction | Previously ambiguous fields with a verified path |
| --- | ---: |
| Compilers and translation | 5 |
| Language design | 4 |
| Packages and ecosystem | 10 |
| Runtime and systems | 34 |
| Toolchain, build, storage and collaboration | 8 |
| **Total** | **61** |

All 61 fields in the eleven complete selected maps agree with the archived receipts. Most labels represent paths relative to a research directory, a directory-and-filename pair, or a fixed alias from the runner. In the merge-resolution case, the table maps a study name to an expected value, and the reader explicitly loads that adjacent study's `evidence.json`.

This is a static source-role result. It does not locate identical content in an unarchived working directory, prove any original command ran, reproduce native or proof outcomes, or verify the material claims of those reports. A different selected path, archived blob, or receipt field would falsify the corresponding binding. The selection of small, inspectable producers leaves 128 of the prior 189 content-only candidates open. A different method, such as following historical file names or captured build inputs, may be necessary for the other receipts. No project semantics or quality gate is adopted.

## Reproduction

Use Git 2.56.1, CPython 3.12.14 and the repository history. The [checker](RECEIPT-PRODUCER-PATHS-01/check.py) reads immutable Git blobs. The [receipt](RECEIPT-PRODUCER-PATHS-01/evidence.json) preserves exact producer statements, labels, alternative equal-content paths and selected archive identities.

```sh
study=research/research-management/RT-00/RECEIPT-PRODUCER-PATHS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$study/check.py" > "$out/evidence-$seed.json" || exit
    cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produced byte-identical receipts. The diagram was inspected against the checker. Hosted rendering and rerunning the source experiments were outside this audit.

The [extended producer map audit](RT-00-RECEIPT-PRODUCER-MAPS.md) resolves a disjoint cohort of 86 of the 128 roles that remained open after this checkpoint.
