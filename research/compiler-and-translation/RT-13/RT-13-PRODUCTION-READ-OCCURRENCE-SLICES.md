# RT-13 optimized LLVM and ELF read-occurrence slices

**Registry study ID:** `optimization-preservation`, criterion c2.

**Experiment:** `PRODUCTION-READ-OCCURRENCE-SLICES-01`

**Status:** Completed for three exact O3 exports and their finite inputs. The original criterion remains open.

**Baseline:** `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13`

**Evidence type:** Executable, independently interpreted artifact slices and finite Lean proof.

**Decision status:** No decision requested.

## Problem and hypotheses

The [ordinary read-occurrence experiment](RT-13-PRODUCTION-READ-OCCURRENCES.md) binds source and semantic program graph (SPG) to generated Rust and tests a linked C-callable artifact. Between generated Rust and the executable result, it leaves open which optimized code actually represents each reached read. The [registered follow-up](PRODUCTION-READ-OCCURRENCE-SLICES-01/protocol.json) checks this step for the exact existing fixture at O3. It tests whether independently interpreted optimized LLVM and linked x86-64 slices produce the same reached provider calls and packed result as native execution. A changed export slice under IR emission, an unresolved reached call or a mismatch on the declared cases would falsify the corresponding claim.

The preserving variant evaluates the same exact imported read twice. The node-only control reuses the first read result regardless of intervening writes. The logical-value control reads a second time only when an intervening write changes the final cell. The two controls distinguish effect-preserving execution from policies that compare only returned words and final state.

## Prior art and alternatives

The [historical symbolic checked-add study](RT-13-LLVM-CHECKED-ADD-SYMBOLIC-2026-11-25.md) checks exact O0 and O3 predicate claims for a different direct LLVM lowering and includes false witness controls. The [production checked-add follow-up](RT-13-PRODUCTION-CHECKED-ADD.md) joins the ordinary source, generated Rust and finite native observations. Its Lean callback-visibility theorem is abstract. The [existing occurrence model](RT-13-GRAPH-OCCURRENCE-PRESERVATION-2026-11-25.md) distinguishes graph edges from the evaluation of individual source occurrences. This follow-up checks provider call positions in the actual optimized output of the read-occurrence fixture. A full compiler proof would require a formal semantics for all intervening representations, linking, the machine and the provider bodies.

## Experiment and assumptions

```mermaid
flowchart LR
    S[Canonical bodies and exact SPG bindings] --> R[Identical captured generated Rust]
    R --> L[Ordinary link-only O3 ELF]
    R --> P[Ordinary O3 invocation with simultaneous IR and link output]
    P --> I[LLVM provider-call slices]
    P --> E[ELF export bytes and provider relocations]
    L --> E
    I --> A[Independent finite slice replay]
    E --> A
    A --> N[Compare with native packed result and journal]
    A --> K[Lean checks extracted finite schedules]
```

The ordinary authoring and build path is shared with the prior fixture. The compiler wrapper records the existing arguments. One fresh catalog receives those arguments alone. A second supplies `--emit=link,llvm-ir=...` in the same `rustc` invocation that links the executed ELF. The pinned compiler is Rust 1.85.1 with LLVM 19.1.7. Both normal calls use optimization level 3, position-independent code, checked integer overflow and aborting panic. The isolated C observer uses one cell and one ordered journal. The bounds are `before, after ∈ {0,1,2}` and `mode ∈ {0,1,2}`. Modes perform no write, one replacement write, or replacement followed by restoration. Each run executes 27 cases per export in each of the two ordinary ELFs.

The [capture](PRODUCTION-READ-OCCURRENCE-SLICES-01/capture.py) compares authored graph identities and exact Rust bytes with the earlier published fixture. It checks each exported symbol's extent in the ELF, maps its virtual extent to executable segment bytes, and checks that those bytes equal the disassembly byte stream. A returning external provider is modeled as a plain C call with exact journal behavior. At a reached x86 call, the [interpreter](PRODUCTION-READ-OCCURRENCE-SLICES-01/interpreters.py) decodes the RIP-relative displacement from the instruction bytes, resolves the GOT slot through the linked `R_X86_64_RELATIVE` entry, and checks its destination against a local provider symbol. It independently checks reached relative branch targets. The LLVM interpreter walks the captured basic blocks and tracks `phi` predecessors, arithmetic and provider calls. Both fail at an unsupported reached edge. The shared observer model comes from the prior pinned C source and actual native execution checks all packed results against it.

## Results

| Export | Code bytes and disassembled instructions per ELF | Scalar differences against preserving per 27 | Ordered journal differences per 27 |
| --- | ---: | ---: | ---: |
| Preserving | 175 bytes, 51 instructions | 0 | 0 |
| Node-only control | 169 bytes, 48 instructions | 6 | 27 |
| Logical-value control | 198 bytes, 59 instructions | 0 | 21 |

In both seeded runs, the three slices had identical bytes between link-only and simultaneous-IR builds. The 542 combined bytes include both reached and unreached code in the three symbol extents. Full ELF hashes differ between builds. The two exact archived IR modules also differ, including temporary source-path material in panic data, while the interpreted call and value ledger agrees. Exact whole-artifact, export-slice, IR and generated-source identities are preserved separately in [seed 37](PRODUCTION-READ-OCCURRENCE-SLICES-01/evidence-37.json) and [seed 91](PRODUCTION-READ-OCCURRENCE-SLICES-01/evidence-91.json).

The two interpreters reproduce the same packed result, ordered effects and sequence of provider calls at all 81 inputs per seed. Their individual call sites appear in the [extracted ledger](PRODUCTION-READ-OCCURRENCE-SLICES-01/ledger.json). The branch targets resolve without reaching panic code on those inputs. For example, with `(before, after, mode) = (0, 1, 2)` the preserving path includes `read(0), write(1), write(0), read(0)` in its observation. Both controls omit the final read while producing the same returned words and final cell. The effect-sensitive policy rejects both controls while scalar equality misses all logical-value cases and 21 node-only cases.

The [Lean template](PRODUCTION-READ-OCCURRENCE-SLICES-01/Schedule.lean.in) is instantiated only with extracted call schedules. Independently defined schedule and input functions verify all 81 entries, the exact 27-case domain per export and the two control counts. All five statements pass with [no axioms](PRODUCTION-READ-OCCURRENCE-SLICES-01/lean-axioms.txt). Lean checks the finite extracted data relation. The extraction and interpreters are ordinary Python code in the trusted chain.

| Scoped c2 obligation | Evidence and status |
| --- | --- |
| Connect source and graph to optimized artifact on the same examples | Exact SPG-to-Rust identities, simultaneous optimized IR and ELF capture, exact linked code bytes and four resolved provider entries. Two independent representations agree with native outcomes for all 81 fixture cases. |
| Explain which effect-changing controls each policy rejects | Scalar comparison detects 6 or 0 of 27. Ordered-journal comparison detects 27 or 21 of 27. The updated Lean proof checks the extracted schedules and counts independently of the scalar check. |
| Reproduce an independent end-to-end proof in CI | The [existing workflow](../../../.github/workflows/rt13-optimization-research-replay.yml) checks four historical graph and optimization ledgers. Its [saved hosted run](OPTIMIZATION-REPLAY-01/hosted-ci.json) succeeded on the earlier revision. The unchanged [historical replay](PRODUCTION-READ-OCCURRENCE-SLICES-01/local-historical-ci.txt) also passed locally. The current production slice checker has no hosted execution evidence. |

## Trusted steps and limitations

The exact source identities rely on ordinary MCP, SPG and compiler-input capture. The x86 mapping relies on GNU binutils for the disassembly and symbol/relocation listings, with a separate ELF extent and reached call/branch byte check. Remaining instruction semantics, ABI conventions, dynamic relocation as specified on Linux, and the terminating single-threaded provider model are trusted. The provider functions execute in the native tests. Their bodies are outside the machine interpreter. Panic paths and other target profiles are outside the declared scope. Neither interpreter is machine-verified.

The two control rows and the complete finite domain fit one categorical table. The previous study already plots those same count contrasts, and no new timing or uncertainty data were measured here.

## Reproduction and decision boundary

**Fixture:** [Protocol, source file hashes and compiler pins](PRODUCTION-READ-OCCURRENCE-SLICES-01/protocol.json).

**Tool versions:** CPython 3.12.14, Rust 1.85.1 with LLVM 19.1.7, GCC 14.2.0, GNU binutils 2.44 and Lean 4.36.0 at `611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9` on Linux x86-64. The prepared Toolchain server and tool executable hashes are retained in the capture.

**Expected output:** Eighty-one native cases per ordinary build, matching interpreted schedules and results, with five axiom-free finite Lean theorems. New whole ELF and IR digests can vary by environment while the audited slice ledger agrees.

```sh
study=research/compiler-and-translation/RT-13/PRODUCTION-READ-OCCURRENCE-SLICES-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/capture.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$RUSTC_1851" /usr/bin/objdump /usr/bin/readelf "$out/optimized-$seed.ll.gz" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/evidence-37.json" "$out/optimized-37.ll.gz" --second "$out/evidence-91.json" "$out/optimized-91.ll.gz" --ledger "$out/ledger.json" --lean-output "$out/Schedule.lean"
cmp "$study/ledger.json" "$out/ledger.json"
"$LEAN_436" -DwarningAsError=true "$out/Schedule.lean" > "$out/axioms.txt"
cmp "$study/lean-axioms.txt" "$out/axioms.txt"
```

Set the prepared solver environment as in the [earlier ordinary fixture](RT-13-PRODUCTION-READ-OCCURRENCES.md). The diagram was checked against observed calls and tool stages. Hosted rendering and independent human review remain pending.

## Draft impact

This work adds a checked finite bridge from generated LLVM to selected linked instructions on the same runnable reference cases. An independently validated source-to-artifact semantics chain and a hosted run remain required for c2. No rules, production compiler code or CI workflows change.
