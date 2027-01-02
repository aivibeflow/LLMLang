# RT-01 T50 linked x86-64 range copy

The [T50 assignment](../../../agent-test-tasks/examples/T50-linked-range-copy.md) asks whether the exact [T42](RT-01-T42-OPERATIONAL-COPY.md) byte-copy proof survives native compilation and linking. The core is the unchanged typed Unit body. The supported System V export is its status-returning T42 wrapper, which returns zero on normal completion. The C ABI result does not add a memory effect. At entry RDI holds destination, RSI source and RDX the U64 byte count. The admitted state has live nonwrapping, disjoint buffers with the specified permissions, a valid disjoint saved return slot and the normal System V direction-flag and stack-alignment premises. The zero-length case permits inaccessible buffer addresses.

The normal Toolchain O3 route emits the linked ELF retained as [losslessly compressed bytes](T50-LINKED-COPY-01/generated/copy.elf.gz). The symbol is `llmlang_c_probe` at image-relative address `0x1100`. Its 198-byte entry has 61 reachable instructions and two internal back edges. The ELF reader independently finds the symbol and its executable load segment, extracts the exact bytes and checks the full relocation table. No relocation touches those bytes. Every branch target is inside the entry, and the routine calls no external helper, stub or PLT entry. The surrounding image's loader and library file identities are recorded separately. The [decoded entry](T50-LINKED-COPY-01/generated/entry.json) maps each image-relative address to the verified byte slice, instruction text and successors.

```mermaid
flowchart LR
    S["Replay exact T42 source theorem"] --> C["Compose with scalar-prefix and four-byte-block model"]
    E["Read ELF load segment, symbol and relocation table"] --> D["Check full entry decode and direct branch closure"]
    D --> M["Single-step loaded entry and observe addresses, return and ABI state"]
    C --> R["Same byte-copy contract in the admitted model"]
    M --> R
```

The optimized entry first copies `n mod 4` bytes using the scalar loop, then copies the remaining groups of four. Its unsigned register counter is represented modulo 2⁶⁴. For a block with `remaining ≥ 4`, the value `2 − remaining` controls pointer movement and the final loop exit. Lean checks the four comparison conditions at all admitted counts and proves that the block decomposition, complete memory result and ordered buffer access list equal the T42 operational model. It also checks a linear instruction-budget expression and a register-frame relation conditioned on the decoded volatile write set. The source proof is replayed from the exact published receipt. The machine-model proof, source proof and native observations remain separate evidence.

The binding identifies exact ELF bytes, source objects and model dependencies. An external x86 disassembler and a checked byte/CFG extraction identify the entry instructions. The mapping from all decoded x86 instructions and the relocated load state to the Lean block model is still **unsupported** as a kernel-checked correspondence. The arithmetic and frame proofs therefore apply under the declared interpretation. The finite native replay independently observes actual loaded instruction steps and the ABI return, rather than proving a universal machine theorem. The model assumes valid allocation permissions, immutable code, exclusive buffer access and standard processor semantics.

The [independent instruction-step replay](RT-01-T50-STEP-CORRESPONDENCE.md) adds a raw byte decoder and compares the corresponding register, flag and memory predictions against 17,004 hardware steps on the same ELF. It checks a Lean arithmetic lemma explaining the single unobserved internal branch.

## Linked observations and controls

The fixture uses the operating system to single-step only its own test child while running the real linked export. The observer shim sets known callee-saved registers and clears DF before the call. It reads back all 198 loaded entry bytes from the test child and checks the saved return address, records each effective buffer address and recognizes the final return by the saved program counter. On return it checks stack restoration, the original RBX, RBP and R12–R15 values, and the clear direction flag. The shim is a separate caller. It does not replace any part of the copied routine.

Across 63 native cases, including inaccessible zero-length pointers, byte-offset-three and byte-offset-seven unaligned buffers and right-edge guards, the observer matches 4,224 ordered buffer accesses across 17,004 stepped instructions. Every successful case restores the caller's stack position and callee-saved state. The C harness checks the copied result, read-only source and untouched destination surroundings. This is a finite sample of the actual load route.

| Changed artifact | Refusal and scoped observation |
| --- | --- |
| Reachable store operand | The ELF and entry identities change. The observer stops before executing the decoded write to the source frame at index zero. |
| Reachable branch displacement | The ELF and entry identities change. On an eight-byte call the observer finds the same instruction and register state after the modified back edge, following four copied bytes. |
| Loader relocation addend | The ELF and relocation identities change while the entry bytes match. The old binding is refused before loading that alternative image. The actual entry has no dependent relocation. |

The nonprogress control records a repeated instruction pointer and register state. Neither the guards nor the stored digest alone constitutes the proof of native access scope.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, rustc 1.85.1, GCC 14.2.0, GNU objdump and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T50-LINKED-COPY-01/run.py), [proof](T50-LINKED-COPY-01/Machine.lean) and [receipt](T50-LINKED-COPY-01/evidence.json) retain exact tool, loader and source identities, proof assumptions, decoded closure, observations and control outcomes. Lean reports `propext`, `Classical.choice` and `Quot.sound` where needed.

```sh
fixture=research/language-design/RT-01/T50-LINKED-COPY-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    "$(command -v cc)" "$(command -v objdump)" "$RUSTC" \
    --generated "$out/generated-$seed" --session "$out/session-$seed.json" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Fresh catalogs allocate different publication snapshot IDs. These are recorded in the [session receipt](T50-LINKED-COPY-01/sessions.json), outside the reproducible binding. The exact source objects, ELF and artifact observations reproduce byte-for-byte. The diagram was checked against the two proof tracks and the native observer. Hosted rendering was not tested.
