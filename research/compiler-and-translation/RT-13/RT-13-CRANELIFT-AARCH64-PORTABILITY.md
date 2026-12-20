# RT-13 Cranelift JIT on the matched AArch64 guest

- **Study** `backend-mode-alternatives`, criterion c3
- **Experiment** RT13-CRANELIFT-AARCH64-PORTABILITY-01
- **Applicability revision** `3db116db5686e213c15240465a4b10269ee97a28`

The [shared LLVM guest comparison](RT-13-MODE-AARCH64-PORTABILITY.md)
runs three LLVM modes under AArch64 Linux-user emulation. This
[preregistered follow-up](CRANELIFT-AARCH64-PORTABILITY-01/protocol.json)
compares the independent Cranelift 0.116.1 JIT on the same
4,596-case checked-add workload and exact compiled guest driver.
It asks whether an alternative JIT can execute on the target and
preserve the same independently checked observations.

```mermaid
flowchart LR
    R["Cached Rust and official matching AArch64 standard library"] --> A["AArch64 Cranelift launcher"]
    A --> G["Guest materialization under QEMU"]
    G --> D["Same compiled C driver and independent oracle"]
    O["Previous LLVM ORC in the same guest profile"] --> D
    D --> C["Reference, reversed effects and separate timing intervals"]
```

The [build runner](CRANELIFT-AARCH64-PORTABILITY-01/build.sh) preserves
the earlier Cranelift function generator through the point of loading
and comparing finalized machine bytes. A small Rust adapter passes
its entry to the shared C driver. The pinned Rust 1.85.1 standard
library component came from the official release manifest and matched
the [exact archive digest](CRANELIFT-AARCH64-PORTABILITY-01/rust-target.json).
The guest support library and loader identities match the earlier
LLVM experiment. Both target builds use the locked archived Cargo
graph offline. The isolated package extraction needed the standard
merged-root `lib` alias for its glibc linker script. The observation
parser uses named result categories because C and Rust output buffers
flush in a different order in the same process.

| Measure | Cranelift AArch64 guest result |
| --- | --- |
| Full correctness | 4,596 cases per replay, identical to the independent oracle |
| Reversed effects | Refused before timing, exactly 3,661 mismatches per replay |
| Reference generated code | 152 bytes, same SHA-256 in both replays |
| Launcher and dependency identities | Same ELF across roots and three loaded libraries including the guest interpreter |
| Warm interval | 481.74 and 490.63 ms for 4,596,000 calls per sample |
| Materialization | 103.61 and 105.83 ms, including Cranelift engine and entry preparation |

![Cranelift and LLVM ORC intervals under AArch64 Linux-user emulation](CRANELIFT-AARCH64-PORTABILITY-01/guest-jit.svg)

The [comparison](CRANELIFT-AARCH64-PORTABILITY-01/compare.py) checks the
exact prior input, driver object, loader and acceptance checksums
against both new ledgers. The prior LLVM ORC warm observations are
472.90 and 551.62 ms. Its preparation path also includes LLVM IR
parsing and optimization. The in-process intervals describe different
preparation work. Both timing series use Linux-user emulation and two
observations per mode. They provide no physical throughput ranking.

## Reproduction and remaining scope

Use the [AArch64 guest acquisition
instructions](RT-13-MODE-AARCH64-PORTABILITY.md#reproduction-and-remaining-work),
the compiled tools from that report, an offline cache containing the pinned
Cargo packages, and the pinned Rust target archive. From the repository root
provide the absolute tools directory, guest root, Rust archive and a new
temporary build directory. The package manifest must resolve offline.

```sh
study=research/compiler-and-translation/RT-13/CRANELIFT-AARCH64-PORTABILITY-01
common=research/compiler-and-translation/RT-13/MODE-AARCH64-PORTABILITY-01
"$study/build.sh" "$PWD" "$TOOLS" "$GUEST" "$RUST_TARGET_ARCHIVE" "$WORK"
target="$WORK/target/aarch64-unknown-linux-gnu/release/llmlang-rt13-cranelift-probe"
taskset -c 4 python3 -B "$study/measure.py" --checkout "$PWD" --tools "$TOOLS" \
  --guest "$GUEST" --executable "$target" --driver "$WORK/common.o"
python3 -B "$study/compare.py" "$study"/replay{37,91}.json "$common"/replay{37,91}.json
```

The raw ledgers preserve the exact two independently built executables
and bridge observations. Fresh timing samples vary. The covered
alternative JIT now has matched native and emulated execution evidence.
Comparable alternative AOT modes on the second target and a wider
maintenance comparison remain open. The chart parses locally. Hosted
diagram rendering was outside verification.
