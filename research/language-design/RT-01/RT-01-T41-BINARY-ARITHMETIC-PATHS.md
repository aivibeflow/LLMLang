# RT-01 T41 — Byte-decoded arithmetic paths in the archived O3 sum

- **Registry study** optimization-preservation, additional evidence for c2.
- **Experiment** T41-BINARY-ARITHMETIC-PATHS-01.
- **Baseline** ee8451e2919dfa917ed6f3fb5e605456544cc9e3.
- **Evidence** Exact archived production artifacts and loaded traces, independent raw-byte and source-prefix replay, and separate Lean checks of flags and selected instruction encodings.
- **Decision status** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md).

## Source, artifact and question

The ordered checked sum returns an exact I64 total if every prefix fits. Otherwise it returns the first failing index and reads no later element. The [source study](RT-01-T41-CHECKED-ARRAY-SUM.md) checks that rule over mathematical integers and records the original Toolchain’s exact canonical body and unsafe-source assumption. The [loaded read-order study](RT-01-T41-NATIVE-READ-ORDER.md) traced three actual O3 exports. The [loaded arithmetic study](RT-01-T41-LOADED-ARITHMETIC.md) matched disassembled operands and targets to normalized guard and prefix lemmas. The [protocol](T41-BINARY-ARITHMETIC-PATHS-01/protocol.json) and results first appear together in the published history at `ad8b3581`. The earlier local ID `0b76e78d` is unavailable, leaving the initial freeze order unverified. The experiment tests whether a separate raw-byte interpretation predicts every recorded branch, payload and ordered read on those same executable cases.

The runner matches the frozen source template to the original authored body digest and then verifies the stored canonical body with its resolved enum hash. It compares the implementation hash with the full loaded trace receipt and checks the three stored call obligations back to that exact implementation. The stored signature is a stable read-only I64 pointer and a U64 element count. The original Toolchain classified the unsafe-source premise as assumed. The three scalar exports are projections of the same authored tagged result. The package’s archived graph identities and historical build association provide the source-to-ELF provenance in this run. No new build re-establishes that provenance.

~~~mermaid
flowchart LR
    S["Exact canonical body, historical graph and runtime premise"] --> O["Independent mathematical prefix oracle"]
    S --> A["Two retained full O3 ELF artifacts"]
    A --> D["Dynamic symbols and raw x86 byte decoder"]
    D --> M["Registers, flags, branch offsets and ordered reads"]
    D --> K["Lean checks extracted jumps and SETG bytes"]
    K --> G["Lean flags agree with normalized source guard"]
    O --> C["Compare payloads and reads with archived calls"]
    M --> C
    G --> C
~~~

The [ELF reader](T41-BINARY-ARITHMETIC-PATHS-01/elf.py) maps each dynamic function symbol to one file-backed executable load segment and checks relocation placement. The [independent machine interpreter](T41-BINARY-ARITHMETIC-PATHS-01/x64.py) decodes opcode, register, addressing mode, SIB (scale, index, base) and relative-branch bytes directly. The archived disassembly boundaries corroborate decoded widths. They do not drive instruction execution. The interpreter treats a read outside the admitted aligned array, a read of an unspecified register, an unknown opcode or entry into the residual panic block as grounds for refusing a reference trace. It models the SysV argument and return registers and indexed array reads. It stops at the panic block’s first instruction and leaves external panic logic and general stack/loader semantics to the historical observer.

## Exact finite replay and controls

Each retained ELF is replayed over 862 distinct arrays, with 820 arrays from exhaustive lengths zero through three over the original nine-value alphabet and 42 directed longer cases. The independent source oracle accumulates with unbounded integers and stops before changing the accumulator on its first out-of-range sum. Per retained ELF the three exports agree with every archived payload, ordered element read and executed instruction offset. Array addresses are interpreted relative to a stable aligned model base. The historical observation supplies the loaded entry-byte and normalized read identities.

| Projection | Calls per retained ELF | Matched instruction steps | Matched I64 reads | Unvisited suffix elements |
| --- | ---: | ---: | ---: | ---: |
| Tag | 862 | 66,334 | 3,727 | 1,284 |
| Total | 862 | 65,324 | 3,727 | 1,284 |
| Index | 862 | 66,334 | 3,727 | 1,284 |
| All three | 2,586 | 197,992 | 11,181 | 3,852 |

The two retained complete ELF digests differ, while the three symbol slices and this normalized replay agree. No reference case reaches the residual panic block. The [receipt](T41-BINARY-ARITHMETIC-PATHS-01/evidence.json) retains the whole-file and symbol extents and hashes, per-projection totals, the reconstructed observation-stream digest and the outcomes of the three detached controls. The original normalized per-call data remains in the [historical artifact directory](T41-NATIVE-READ-ORDER-01/generated/).

| Detached byte-model control in total export | Input | Original and changed payload | Original and changed read indices | Policies detecting the change |
| --- | --- | --- | --- | --- |
| Lower comparison JL → JLE | [−9,223,372,036,854,775,808] | −9,223,372,036,854,775,808 → 0 | [0] → [0] | Scalar and scalar-plus-effects |
| Positive threshold SETG → SETGE | [9,223,372,036,854,775,806, 1] | 9,223,372,036,854,775,807 → 0 | [0, 1] → [0, 1] | Scalar and scalar-plus-effects |
| Completion JE → JNE | [0, 0] | 0 → 0 | [0, 1] → [0] | Scalar-plus-effects |

Only the interpreter receives the modified byte sequences as in-memory data. The receipt records each changed byte and offset separately from the scalar and effect decisions.

## Kernel checks and trust limits

The [flag proof](T41-BINARY-ARITHMETIC-PATHS-01/BinaryFlags.lean) checks the signed-comparison correction from wrapped subtraction sign and signed overflow. It checks the sign-bit identities used for ADD and SUB overflow and proves that the selected normalized lower and upper guard predicates jointly match both signed-add overflow and the existing source guard for all pairs of signed 64-bit words. Its seven statements use only propext, Classical.choice and Quot.sound. This extends the earlier normalized source composition by checking the flag threshold decisions rather than taking signed comparison as the starting point.

The [byte-derived Lean input](T41-BINARY-ARITHMETIC-PATHS-01/Captured.lean) checks 18 captured relative condition encodings and targets, the six captured SETG encodings and their register destinations, and refusal of the altered SETGE encoding by the narrow SETG decoder. These three statements have no axiom dependencies. The [kernel receipt](T41-BINARY-ARITHMETIC-PATHS-01/lean.json) binds the exact extracted bytes and Lean inputs to the observed proof reports. The ELF reader and byte transport are Python trust dependencies. Lean does not establish that every decoded instruction is implemented correctly in the Python interpreter, prove the whole ELF loading and ABI chain, or qualify the compiler. The finite replay covers the original traced calls and the separately named data-only controls.

## Reproduction and remaining work

Use Linux x86-64, CPython 3.12.14 and Lean 4.36.0 at 611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9. Set LEAN to the pinned executable. The replay reads both already retained ELFs, archived source/SPG provenance and historical normalized observations. It requires no ptrace call, live Toolchain or compiler invocation to produce new ELF bytes. The digest-checked reader verifies the 12 archived inputs using the original receipt pinned by SHA-256. A fresh checkout needs no earlier PR Git objects. Both seeds give identical current outputs. The [comparison](T41-HOSTED-REPLAY-01/verify_hosted.py) checks the historical hosted archive first, then requires the original results with just the reviewed reader digest and the resulting capture hash updated.

~~~sh
study=research/language-design/RT-01/T41-BINARY-ARITHMETIC-PATHS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$out/Captured-$seed.lean" > "$out/replay-$seed.json"
    cmp "$study/Captured.lean" "$out/Captured-$seed.lean"
    PYTHONHASHSEED=$seed python3 -B "$study/replay_lean.py" "$PWD" "$LEAN" "$out/Captured-$seed.lean" "$out/replay-$seed.json" > "$out/lean-$seed.json"
    python3 -B "$study/../T41-HOSTED-REPLAY-01/verify_hosted.py" --compare "$out/replay-$seed.json" "$out/lean-$seed.json"
done
~~~

[Criterion c2](../../research-management/registry/stage-2.json) remains open. A general independently checked end-to-end proof still needs trustworthy source and SPG extraction through optimization and linking, a model of actual loaded instructions and their environment, and hosted CI evidence. This run adds a second, instruction-level interpretation and narrower kernel facts for arithmetic and branches on the exact existing executable cases.
