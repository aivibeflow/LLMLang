# Independent consumer audit of ordinary split-debug deliveries

**Study** `corpus-claim-evidence/c3,c4`. **Experiment** `SPLIT-DEBUG-CONSUMER-CLAIM-01`. **Baseline** `f26265f06552d5b84cd64d3db69ffda442ce066d`. **Affected criterion** `build-action-authority/c2`. The [scope](SPLIT-DEBUG-CONSUMER-CLAIM-01/scope.md) documents the split-debug checks at `3db116db`. The [revision audit](RT-00-RESEARCH-BASELINE-PINS.md#registration-history-in-pr-1090) could not verify advance registration at `f0ea2e4b`.

## Question and independent method

The original split-debug study checks the two delivered ELF files by hash, filename, GNU debuglink CRC and runtime output. Its direct comparison holds the unstripped input fixed while changing the packaging tool. This audit asks whether an ordinary consumer can resolve a source location using the fully delivered pair, and whether retaining the same executable bytes and output suffices when the debug companion is absent or wrong. It uses the exact checked-in syscall Hello World snapshot used in the original study and validates the archived Toolchain, compiler, tool image and SPG inputs before executing them. [Original split-debug report](../../toolchain-and-collaboration/RT-11/RT-11-SPLIT-DEBUG-ACTION-IDENTITY.md)

For each exact unstripped input the runner independently enumerates positive-size code symbols with GNU nm. It selects symbols whose start resolves to the generated Rust file `package.rs` under GNU addr2line. It checks each selected start and midpoint, counting duplicate addresses once. Each consumer resolves the resulting addresses in three locations. These are the exact unstripped input, the stripped executable with its companion discovered by the normal local rule, and the explicitly selected companion ELF. Using each consumer's own reference lets the comparison preserve differences in how GNU and LLVM display Rust function names. An offline negative control puts the other packager's real output under the expected companion filename in a temporary directory. Both companions in that control come from the same unstripped ELF. A separate control leaves the companion missing. Each original stripped primary is used byte-for-byte. [Runner](SPLIT-DEBUG-CONSUMER-CLAIM-01/check.py)

```mermaid
flowchart LR
    U["Exact unstripped ELF"] --> N["Choose generated symbol starts and midpoints"]
    U --> P["Ordinary GNU or LLVM split-debug delivery"]
    P --> M["Resolve with matching companion"]
    P --> X["Resolve with missing or crossed companion"]
    N --> M
    N --> X
    M --> C["Compare file, line and function to the unstripped reference"]
    X --> R["Compare lookup and native execution independently"]
```

Both paths sample the same generated address cohort. The crossed companion is the output of a different packaging tool on the exact same input.

## Recomputed claims

| Claim | Evidence class and reproduced outcome | Limit and falsifier |
| --- | --- | --- |
| Both ordinary debug consumers use the matched delivery | Executable interoperability observation. Eleven symbols give 21 unique addresses per cell. All five ordinary and four direct cells per seed resolve every address with both consumers. Each consumer exactly matches its own unstripped reference and explicit sidecar lookup. | A different or unresolved generated file, line or function at a sampled address would falsify the claim. The count covers 378 matched primary lookups and 378 explicit sidecar lookups per seed. |
| The two readers agree on generated source positions | Executable comparison. GNU and LLVM agree on filename and line in all 189 same-cell address comparisons per seed. For 15 of the 21 addresses in each cell, LLVM retains a trailing Rust hash in the function display that GNU omits. The displayed names agree after removing that suffix in the cross-consumer comparison. | A distinct source line or differently displayed basename would falsify the common position check. The retained path is the generated source basename. Original LLMLang source-span correspondence remains separate. |
| The observed execution survives incomplete or mispaired debug delivery, while useful lookup depends on the companion | Ordinary negative interoperability observation. Two packagers times two companion controls times two consumers times 21 addresses give 168 attempted locations per seed. None returns a generated source location. All four stripped programs still exit 0 with `Hello, world!` and empty stderr. The independent pair validator finds no matching companion identity in these controls. | Resolution of a source location or changed output in these exact controls would falsify the corresponding observation. The controls supply no production action-store or authorization evidence. |

Both seeds agree on the address and source-location relationships. For example, address `0x401290` resolves to `package.rs:77` for the matched pair and to an unknown position in the missing and crossed controls. Full paths from scratch builds are excluded from the source-position comparison. A table suffices for these categorical results and exact denominators. [Seed 37](SPLIT-DEBUG-CONSUMER-CLAIM-01/replay-37.json) · [Seed 91](SPLIT-DEBUG-CONSUMER-CLAIM-01/replay-91.json) · [Independent comparison](SPLIT-DEBUG-CONSUMER-CLAIM-01/evidence.json)

## Reproduction and remaining scope

Use the original prepared Linux x86-64 server, Rust 1.85.1, GNU objcopy, nm and addr2line 2.44, and LLVM objcopy and symbolizer 19.1.7. The raw observations pin complete tool image bytes and versions. The ordinary and direct primary and sidecar digests are exact within each replay. The consumer comparison uses local files and clears the debuginfod URL setting. The ordinary runtime and both symbolizers run against the fixture in disposable directories.

```sh
study=research/research-management/RT-00/SPLIT-DEBUG-CONSUMER-CLAIM-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" \
    --rustc "$(command -v rustc)" --gnu "$(command -v objcopy)" --llvm "$LLVM_OBJCOPY" \
    --nm "$(command -v nm)" --addr2line "$(command -v addr2line)" --symbolizer "$LLVM_SYMBOLIZER" \
    > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The consumer result extends the exact action comparison to downstream observability. Correct execution remains compatible with missing or incorrectly associated debugging information, so execution alone cannot stand for the complete delivery requirement. The ordinary action-store integration, authoritative dynamic tool dependencies, and admission of a complete cached delivery after an input change still need evidence. The audit leaves `build-action-authority/c2` and the corpus-wide criteria open. [Stage 3 registry](../registry/stage-3.json) · [Stage 0 registry](../registry/stage-0.json)
