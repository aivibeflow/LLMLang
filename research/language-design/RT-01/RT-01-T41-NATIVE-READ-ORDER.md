# RT-01 T41 — Loaded read order at the first overflowing prefix

The [ordered checked sum](RT-01-T41-CHECKED-ARRAY-SUM.md) returns `Sum(I64)` when all prefixes fit and `Overflow(U64)` with the first failing index otherwise. For example, with `H` the largest signed 64-bit integer, `[H, 1, -1]` must return `Overflow(1)` after reading indices 0 and 1. The final mathematical sum fits, but the second prefix does not. The existing Lean model checks this source rule and the original native experiment tests outcomes and protected suffixes. This follow-up compares the exact loaded machine read sequence with the prefix rule.

## Loaded subject and method

The production Toolchain publishes the same stored enum body and three scalar projections, then builds the normal O3 Linux x86-64 shared library. The observer invokes the tag, sum and overflow-index exports separately. Each call gets a stable, aligned, read-only array. An empty array receives the address of a protected page, so any read would violate its premise. The entire nonempty array is readable, including any suffix that follows an overflow.

The ELF reader finds each exported symbol in the executable load segment and checks the disassembly's instruction boundaries against the file bytes. It checks that no relocation touches the entry bytes. At invocation the local observer confirms the whole loaded entry against those exact bytes, then single-steps the fixture's child. It calculates the effective address of every executed data-memory instruction from the pre-step registers and requires it to be the next eight-byte element. The return address and restored stack are checked separately. A call into an external helper, a hidden read/write operation, or an extra read after the expected prefix would reject the trace before returning.

```mermaid
flowchart LR
    A["Stable I64 array"] --> M["Compute mathematical prefix sums"]
    M --> P["Predict tag, payload and permitted read indices"]
    E["Exact published O3 ELF"] --> H["Observe the loaded export one instruction at a time"]
    P --> C["Compare every ordered read and the returned value"]
    H --> C
```

The diagram shows the independent source oracle and the loaded observation. The observer classifies executed memory operands using the archived assembly and does not reinterpret final buffer contents as evidence of read order.

## Results

| Observation | Count |
| --- | ---: |
| Distinct arrays | 862 |
| Arrays with first-prefix overflow | 356 |
| Calls over the three projections | 2,586 |
| Single-stepped instructions | 197,992 |
| Observed I64 reads | 11,181 |
| Readable suffix positions skipped after overflow, counted per projection | 3,852 |

The workload enumerates all arrays of lengths zero through three over the original nine-value alphabet. Directed arrays of lengths 4, 7, 16, 31, 64 and 257 place an upper or lower overflow near the beginning, middle or end, or exercise a successful full traversal. Each projection returns the expected field and reads exactly the prescribed ordered prefix, including the overflowing element. No observed call enters the linked panic path.

Two builds retain the same three entry byte streams and identical normalized observations. Their complete ELF hashes differ. The [retained comparison](T41-NATIVE-READ-ORDER-01/artifact-comparison.json) locates all differences in the build ID and the temporary `package.rs` diagnostic path in read-only data. Both complete files are archived. The comparison therefore preserves exact per-build subjects while using the entry and trace identities for repeatability.

The [loaded arithmetic replay](RT-01-T41-LOADED-ARITHMETIC.md) checks the corresponding guard layouts and proves the arithmetic premise for avoiding the residual panic branch.

These results cover the selected finite arrays, the three exact O3 entries and the ordinary loaded path. They do not prove arbitrary optimized code, all native input lengths, correspondence for O0, concurrent mutation semantics, or universal unreachability of the panic path. The [original source theorem](RT-01-T41-CHECKED-ARRAY-SUM.md) and its unsafe-source assumptions retain their declared scope.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use the Toolchain server at `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Rust 1.85.1, GCC 14.2.0, GNU objdump 2.44, CPython 3.12.14 and Linux x86-64 with permission to single-step the fixture's own child. The [runner](T41-NATIVE-READ-ORDER-01/check.py), [receipt](T41-NATIVE-READ-ORDER-01/evidence.json) and [artifact directory](T41-NATIVE-READ-ORDER-01/generated/) retain the exact source bindings, loaded entries, compressed complete ELFs and every normalized input and observation as compressed JSON Lines. Seeds 37 and 91 reproduce the normalized outputs. The diagram was inspected against the code. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T41-NATIVE-READ-ORDER-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LLMLANG_SERVER_RESEARCH" "$RUSTC" \
  "$(command -v cc)" "$(command -v objdump)" "$out/generated" > "$out/evidence.json"
cmp "$study/evidence.json" "$out/evidence.json"
cmp "$study/generated/entries.json" "$out/generated/entries.json"
cmp "$study/generated/trace.jsonl.gz" "$out/generated/trace.jsonl.gz"
python3 -B "$study/compare.py" "$study/generated/ordered_sum-37.elf.gz" \
  "$study/generated/ordered_sum-91.elf.gz" > "$out/archived-comparison.json"
cmp "$study/artifact-comparison.json" "$out/archived-comparison.json"
```
