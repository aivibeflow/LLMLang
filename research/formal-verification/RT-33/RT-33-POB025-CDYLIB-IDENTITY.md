# Linked ELF identity of the POB-025 guarded-index library

- **Registry study** `backend-claim-correspondence`, criterion c3.
- **Experiment** POB025-CDYLIB-IDENTITY-01.
- **Baseline** `a8a5e16bb199a7408dc5252f22c5bfe46f695157`.
- **Evidence** Ordinary C-shared compilation and ABI execution, ELF inspection, and controlled compiler replays.
- **Decision status** Research evidence under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Question and experiment

The [guarded-index replay](../PROOF-OBLIGATION-BENCHMARK/POB025-GUARDED-INDEX.md)
recorded different complete O0 library digests even though
the selected implementation, returned values and artifact
size matched. The [preregistered follow-up](POB025-CDYLIB-IDENTITY-01/protocol.json)
asks whether the variation is visible to the loader, whether
code bytes change, and which compiler inputs explain the
observed difference. The previous [Rust archive study](RT-33-EXACT-RUST-METADATA-PATH.md)
measured metadata inside an rlib. This study measures the
actual C shared ELF, which has a different layout and loader.

The runner authors the same exact plain-contract fixture
and makes two ordinary builds at each optimization level
from one published snapshot. A forwarding subprocess records
the compiler request and byte-identical generated Rust before
invoking the pinned compiler. The capture points distinguish
the transient source file, working directory and compiler
output. The ABI observer loads each actual ELF through a
different scratch pathname and independently checks all 20
inputs for each of the three exports. It preserves the
original whole artifact digest.

The ELF parser records each named section and the exact bytes
in each file-backed load segment. GNU readelf independently
reconstructs the ordered load offsets, addresses and lengths.
A second experiment replays the captured O0 arguments, with
controlled paths and optional diagnostic path remapping.
The normal Toolchain invocations remain unchanged by the
replay option.

```mermaid
flowchart LR
    S["Exact stored package"] --> B["Two ordinary O0 and two O3 builds"]
    B --> A["60 ABI observations per ELF"]
    B --> E["Compare complete ELF, sections and loadable bytes"]
    B --> C["Capture identical generated Rust and compiler invocation"]
    C --> R["Replay O0 with one path changed"]
    R --> E
```

## Results

Each seed produced 240 correct ordinary returns. Within O0
the two 3,939,304-byte libraries differed in complete SHA-256.
Within O3 the two 3,550,392-byte libraries were identical.
For O0 the changing sections were `.rodata` and
`.note.gnu.build-id`. Both are allocated into read-only
load segments. The executable segment and `.text` section
matched within each O0 pair. Each O0 `.rodata` contained its
actual generated Rust path exactly once, and replacing that
one path by the same placeholder yielded identical
`.rodata` bytes. The ABI calls do not observe the path-bearing
data, so their agreement does not establish identical
loaded images.

| Direct O0 comparison | Whole ELF equal | Loadable file bytes and layout equal | Changing section contents |
| --- | --- | --- | --- |
| Exact repeat | Yes | Yes | None |
| Change only directory in source path, same path length | No | No | Build ID and read-only data |
| Change only directory in source path, one byte longer | No | No | Build ID, read-only data and relocation read-only data |
| Change only current working directory | Yes | Yes | None |
| Change only output pathname | Yes | Yes | None |
| Change source path and working directory | No | No | Build ID and read-only data |
| Change source root and working directory with common compiler remapping | Yes | Yes | None |

A same-length input pathname change suffices to reproduce
the ordinary pair's section difference. The compiler remap
comparison makes its two direct subjects identical. It is a
diagnostic comparison. The remapped output has a different
code digest from the unremapped direct output, and the direct
and ordinary O0 code digests also differ from each other.
This study assesses variation within each matched pair. It
does not resolve the cause of the cross-route code difference
or qualify remapped artifacts for reuse. A change confined to
metadata outside the loaded image cannot explain the normal
O0 pair.

## Reproduction and limits

The [runner](POB025-CDYLIB-IDENTITY-01/check.py) pins the source
inputs and Toolchain. It uses CPython 3.12.14, Rust 1.85.1, GNU
readelf 2.44 and Linux x86-64. The
[seed 37](POB025-CDYLIB-IDENTITY-01/37.json) and
[seed 91](POB025-CDYLIB-IDENTITY-01/91.json) receipts retain exact
generated-source digests, transient invocations, whole and
section digests, load layout and all ABI outcomes. Transient
paths change between runs. Both seeds reproduce the pairwise
comparisons and the ABI observations. They retain run-local
O0 image identities.

```sh
study=research/formal-verification/RT-33/POB025-CDYLIB-IDENTITY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" \
    "$(command -v rustc)" "$(command -v readelf)" > "$out/$seed.json" || exit 1
  diff -u <(jq -S '[.comparisons, [.ordinary[] | .observations]]' "$study/$seed.json") \
    <(jq -S '[.comparisons, [.ordinary[] | .observations]]' "$out/$seed.json") || exit 1
done
```

The finite comparisons have fixed counts and no timing claim.
The diagram and result table give the tested relations without
a chart. Hosted rendering and independent human review remain
pending. The [production correspondence criterion](../../research-management/registry/stage-1.json)
remains open. A follow-up would check the ordinary and direct
link sequences, including system-linker inputs and environment,
before using these artifacts in a certified correspondence claim.
