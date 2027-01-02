# RT-13 source-origin maintenance across Debug, Release and JIT modes

- **Registry study** `backend-mode-alternatives`, c3.
- **Experiment** RT13-MODE-ORIGIN-REFRESH-01.
- **Baseline** `bd87b16ad9690f912fdb02d22f63f78a082d2fdb`.
- **Evidence** Actual compiler, linker and JIT replay, with exact origin carriers and output identities.
- **Decision status** Exploratory following [ADR-016](../../../draft/adr/016-compiler-bootstrap.md) and the architecture boundaries in [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and scope

The [matched mode study](RT-13-MATCHED-BACKEND-MODES.md)
already compares semantic results, linked callback origins and
fresh-process costs. One maintenance discriminator remained.
When an edit moves an existing source location while preserving
the source meaning, which mode-specific records must be
updated, and which compiled artifacts can the existing
pipeline reuse unchanged? This matters to LLMLang because a
reused binary can still execute correctly after an edit while
a stale origin map points the user to the wrong revision of
the source.

The [protocol](MODE-ORIGIN-REFRESH-01/protocol.json) inserts a
comment and blank line just before the second callback in
the fixed checked-add fixture. The original callback lines
are 2 and 7. The edited source has the same position-free
syntax tree and moves the second callback to line 9. Existing
profile generators produce a shared LLVM IR file, separate
GCC C++ with explicit line directives, and generated Rust
with an origin map from the generated file to the fixture.
The prepared ORC test consumes that same shared LLVM IR.
The Cranelift test uses its fixed lowering and supplies
machine bytes without a source-origin observation.

```mermaid
flowchart LR
    A["Comment and blank line move callback from 7 to 9"] --> B["Refresh one shared LLVM location"]
    A --> C["Refresh one GCC line directive"]
    A --> D["Refresh one external Rust map row"]
    B --> E["LLVM O0/O3 native rebuild and ORC IR input"]
    C --> F["GCC Debug native rebuild"]
    D --> G["Reuse Rust object, ELF and detached DWARF"]
    E --> H["Check linked native callback origins and ordered behavior"]
    F --> H
    G --> H
```

The native origin checks in the last box cover the four AOT
routes. ORC contributes a changed shared input and observed
behavior. Neither prepared JIT probe supplies a linked
source-origin result.

## Results

Each of six profiles runs 4,596 independent arithmetic and
ordered-effect checks on both revisions per replay. The
signed-add oracle computes status, the prefilled output slot
on overflow, and the ordered callback payloads separately.
It reproduces the historical trace for all 55,152
observations per replay. A separate source-line scanner
uses the explicit callback tokens, independent of the AST
metadata generator, and the origin resolver reads the
actual linked callback instruction PCs.

| Profile | Origin carrier change | AOT output identities changed | ELF bytes before → after | Detached debug bytes before → after |
| --- | --- | --- | ---: | ---: |
| Shared LLVM Debug O0 | One LLVM location, shared | Object, ELF | 17,144 → 17,144 | — |
| GCC C++ Debug Og | One GCC line directive | Object, ELF | 20,112 → 20,104 | — |
| Shared LLVM Release O3 | Same LLVM location | Object, ELF, DWARF | 16,296 → 16,296 | 9,352 → 9,360 |
| Generated Rust Release O3 | One external map row | None | 16,336 → 16,336 | 11,816 → 11,816 |

![Changed exact object, executable and detached debug identities by AOT mode](MODE-ORIGIN-REFRESH-01/artifact-changes.svg)

The chart counts whole output artifacts whose SHA-256 changes.
Their byte sizes can stay equal. Seven AOT output identities
change following three distinct logical carrier replacements.
The shared LLVM location is counted once across both AOT
uses and ORC. All four AOT `.text` section digests and both
callback instruction PCs per profile are preserved across
the edit.

Under the edited source's expectation, all four original
artifact/map pairings still resolve the second callback to
line 7. In LLVM Release, the old detached file fails the new
executable's debuglink CRC check. In Rust Release, the
original separate debug file remains valid for the
byte-identical ELF. Changing its external map alone resolves
the same machine PCs to the new source lines. A separate
clean build reproduces the retained object, executable and
detached debug file. That demonstrates an available reuse
path within this fixture rather than relying on the fresh
build as evidence of maintenance avoided. It does not
measure automatic caching or qualification of the external
map in a source debugger.

ORC accepts the refreshed LLVM IR and preserves all case
observations. Cranelift produces the same 452-byte CLIF
record and 174-byte machine buffer under both executions
of the fixed lowering. This confirms the reported
footprint for the prepared engines but supplies no JIT
origin registration or debugger-step observation.

## Reproduction and remaining work

Use the [matched mode environment](RT-13-MATCHED-BACKEND-MODES.md#reproduction-and-quality-gate-review)
with CPython 3.12.14, LLVM 19.1.7, GCC and G++ 14.2.0,
Rust 1.85.1, GNU binutils 2.44, and the previously prepared
LLVM ORC and Cranelift binaries. Both replays ran on Linux
6.18.64 x86-64 pinned to logical CPU 4. The
[ledger](MODE-ORIGIN-REFRESH-01/evidence.json) retains exact
tool and input identities, source bytes, metadata diffs,
linked-origin and code identities and observations. Both
Python hash seeds reproduce it byte for byte. The
[summary](MODE-ORIGIN-REFRESH-01/summary.json) recomputes the
action and byte counts without requiring the build tools.

```sh
study=research/compiler-and-translation/RT-13/MODE-ORIGIN-REFRESH-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" taskset -c 4 python3 -B "$study/check.py" --checkout "$PWD" \
    --cc /usr/bin/gcc --cxx /usr/bin/g++ --rustc "$RUSTC_1851" \
    --opt "$LLVM19_BIN/opt" --llc "$LLVM19_BIN/llc" \
    --objcopy /usr/bin/objcopy --objdump "$LLVM19_BIN/llvm-objdump" \
    --dwarfdump "$LLVM19_BIN/llvm-dwarfdump" --addr2line "$LLVM19_BIN/llvm-addr2line" \
    --readelf /usr/bin/readelf --orc "$ORC_PROBE" --cranelift "$CRANELIFT_PROBE" \
    > "$out/$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/$seed.json" || exit 1
done
python3 -B "$study/summarize.py" "$study/evidence.json" --chart "$out/artifact-changes.svg" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
cmp "$study/artifact-changes.svg" "$out/artifact-changes.svg"
```

These are counts and byte identities for a comment-only edit
on one fitted target. The experiment does not measure
engineer time, semantic-source edits, repeated hot path
timings or artifact repair in place. The current result
distinguishes where a source-map update may avoid native
packaging work. Broader [c3](../../research-management/registry/stage-6.json)
still needs comparable materialization and throughput
observations, cross-target execution, and a maintained JIT
origin observation. A next maintenance check should move and
rewrite a real operation in a maintained program, trace
which outputs are regenerated and observe actual debugger
navigation against both source revisions. The chart
reproduces from the ledger and its SVG parses locally.
Hosted Mermaid rendering and separate human review remain
pending.
