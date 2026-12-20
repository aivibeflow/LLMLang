# RT-13 separate GNU Debug and Rust Release on AArch64

- **Study** `backend-mode-alternatives`, criterion c3
- **Experiment** RT13-SEPARATE-AOT-AARCH64-01
- **Applicability revision** `dcfbc6680f71f4a2845737456602857d93d42d26`

The [native six-mode comparison](RT-13-MATCHED-BACKEND-MODES.md)
compares shared LLVM modes with GNU C++ Debug, generated Rust Release
and Cranelift. The shared modes and
[Cranelift](RT-13-CRANELIFT-AARCH64-PORTABILITY.md) already ran as actual
AArch64 code inside the pinned Linux-user guest. This
[protocol](SEPARATE-AOT-AARCH64-01/protocol.json) tests the two remaining
AOT routes with the same checked-add workload, exact guest ABI and shared
callback driver. It also checks whether their distinct debug packaging
continues to support linked source attribution.

```mermaid
flowchart LR
    I["Identical source and typed reference"] --> G["GNU C++ Debug with embedded DWARF"]
    I --> R["Generated Rust Release with detached DWARF"]
    G --> E["Exact AArch64 ELFs in one guest ABI"]
    R --> E
    E --> O["Compare all 4,596 outputs and ordered effects"]
    E --> D["Resolve actual linked callback instructions"]
```

Both stages use the earlier source emitters and the same
[guest runtime](RT-13-MODE-AARCH64-PORTABILITY.md) with no host package
installation. The [runner](SEPARATE-AOT-AARCH64-01/run.py) checks the
AArch64 ELF machine field and observes the exact guest loader closure.
Every positive mode matches the 4,596 independent status, output
and ordered effect observations in both roots. Each reversed-effect
control rejects before timing with exactly 3,661 mismatches. The two
original preparations time 4,596,000 calls per mode and root,
18,384,000 emulated calls in total.

| Guest AOT mode | Original warm interval, seed 37 / 91 | Actual callback instruction addresses | Recovered source lines |
| --- | ---: | --- | --- |
| GNU C++ Debug | 551.02 / 560.04 ms | `0x210b24`, `0x210b58` | 2 and 7 |
| Generated Rust Release | 531.70 / 497.42 ms | `0x210b1c`, `0x210b30` | 2 and 7 from generated lines 9 and 13 |

GNU embeds DWARF. Rust uses a 10,352-byte detached companion whose
GNU debuglink name and CRC are independently checked. Removing that
companion leaves both source origins unresolved. A crossed companion
fails the CRC check. The valid companion resolves both actual indirect
call instructions, and the generated-source map identifies the same
two fixture lines as GNU Debug.

The two original GNU Debug ELF digests differ. The
[prefix-map follow-up](SEPARATE-AOT-AARCH64-01/debug-path-protocol.json)
maps the guest include root at compile time. Both mapped builds then
produce identical GNU Debug executable bytes and preserve all calls,
origin locations, dependencies and oracle outcomes. The Rust executable
and its detached companion agree across both original and mapped
roots. The original GNU source path output includes a valid DWARF
discriminator for the second callback, which the checker parses
separately from the line number.

The two observations per mode and the two mapped repeats are
Linux-user emulator durations. They preserve a matched measurement
boundary without estimating physical AArch64 performance or pooled
native speed. Cross-target support, artifact maintenance and timing
remain distinct observations.

## Reproduction

Acquire the GNU cross-toolchain with
[`acquire-gnu.py`](SEPARATE-AOT-AARCH64-01/acquire-gnu.py)
and its [locked package records](SEPARATE-AOT-AARCH64-01/gnu-packages.json).
The amd64 index digest is bound by the
[archived signed Debian release](MODE-AARCH64-PORTABILITY-01/debian-trixie.InRelease).
The packaged cross compiler is GNU 14.2.0. Reuse the pinned guest sysroot,
LLVM 19.1.7 linker and inspection tools, QEMU 10.0.13 and the isolated
Rust 1.85.1 sysroot from the [Cranelift guest experiment](RT-13-CRANELIFT-AARCH64-PORTABILITY.md).
Run from two independently extracted guest roots.

```sh
study=research/compiler-and-translation/RT-13/SEPARATE-AOT-AARCH64-01
out=$(mktemp -d)
for seed in 37 91; do
  case "$seed" in
    37) guest=$GUEST37; rust_sysroot=$RUST_SYSROOT37 ;;
    91) guest=$GUEST91; rust_sysroot=$RUST_SYSROOT91 ;;
  esac
  for flavor in replay normalized; do
    flags=()
    if [ "$flavor" = normalized ]; then flags+=(--normalize); fi
    PYTHONHASHSEED="$seed" taskset -c 4 python3 -B "$study/run.py" \
      --checkout "$PWD" --tools "$TOOLS" --guest "$guest" --gnu "$GNU" \
      --rust-sysroot "$rust_sysroot" "${flags[@]}" > "$out/$flavor$seed.json" || exit 1
  done
done
python3 -B "$study/compare.py" "$study"/replay{37,91}.json "$study"/normalized{37,91}.json \
  | cmp "$study/summary.json" -
```

The [receipt](SEPARATE-AOT-AARCH64-01/summary.json) recomputes exact origins,
comparison denominators, launcher identity counts and separate emulated
timings. Hosted Mermaid rendering was outside validation. This study
supplies the cross-target alternative AOT evidence for the bounded
comparison. Whole-language cost, physical performance and interactive
source-debugger behavior require separate evidence.
