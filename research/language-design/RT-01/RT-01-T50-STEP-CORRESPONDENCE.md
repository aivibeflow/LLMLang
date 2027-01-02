# RT-01 T50 — Independent step checks for the linked copy entry

The [linked T50 copy study](RT-01-T50-LINKED-COPY.md) binds one optimized ELF entry to its stored source, checks ordered memory addresses in the loaded routine, and proves a separate copy-loop model. This follow-up tests one missing connection. Do the exact instruction bytes predict what the operating system reports after each hardware step? It adds bounded source-to-native evidence for [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) and retains the existing T50 permission, nonoverlap, address and System V ABI premises.

## Exact subject and comparison

The reader decompresses the unchanged ELF and finds its 198-byte entry using the existing ELF reader. A new small decoder consumes raw x86-64 bytes and independently reconstructs all 61 reachable instruction boundaries and direct branch targets. It handles the register, immediate, memory and branch encodings used by this entry. A REX prefix extends the register selectors and controls the interpretation of low-byte registers. ModRM and SIB bytes specify the addressed register operands, scaling and indexing. The decoder refuses instruction forms outside the subset it implements.

```mermaid
flowchart LR
    E["Stored ELF and loaded entry bytes"] --> D["Decode exact instruction field layout"]
    D --> S["Predict next registers, flags, PC and memory event"]
    H["Existing caller and hardware single-step"] --> V["Observe actual next registers, flags, PC and memory"]
    S --> C["Compare predictions with observed step"]
    V --> C
    D --> P["Check remaining branch premise in Lean"]
```

The comparison chooses instructions from raw bytes. The original disassembly supplies a separate check of instruction boundaries, operation names and successors. Before each hardware instruction, the observer predicts the next program counter, all 16 integer registers, the tracked flags and any buffer byte read or write. It reads a stack return target only at the unchanged entry return slot. Predicted reads and writes must lie in the corresponding admitted buffer. The retained observer separately checks the loaded bytes, ordered addresses, the System V ABI return and the copy's final buffer state. Predictions never change memory or registers in the tester child.

## Results and limit

| Observation | Result |
| --- | ---: |
| Retained input and placement cases | 63 |
| Matched before-to-after instruction transitions | 17,004 |
| Distinct executed instruction starts | 61 of 61 |
| Observed internal edges | 65 of 66 |
| Source bytes read and destination bytes written | 2,112 each |
| Return-slot reads | 63 |

For every hardware step, the instruction-level prediction agrees on the program counter, general-purpose registers, carry, parity, zero, sign, overflow and direction flags. The model excludes the auxiliary carry flag. It checks the actual destination byte after each predicted store. The independent trace reproduces the entire archived address and control-flow stream digest. Fixed arithmetic controls distinguish wraparound carry, sign-extended immediates, clearing the upper half of a 32-bit register destination and the REX low-byte mapping.

The one unobserved internal edge is at image-relative `0x1154`, whose unsigned below-four branch would reach `0x11c3`. The checked predecessor chain reaches this compare only after the input was nonzero and its low two bits were clear. The [Lean lemma](T50-STEP-CORRESPONDENCE-01/ImpossibleBranch.lean) proves that an unsigned 64-bit word satisfying those predicates cannot be below four. The byte decoder verifies the particular predecessor instructions and branch displacements. Their interpretation is part of the scoped ISA model and is corroborated by the hardware samples. This is a kernel check of the unsigned arithmetic implication. A kernel theorem that connects every exact instruction byte to the copy specification remains open.

The bounded evidence covers this exact ELF, host architecture and normal entry state. It does not establish general x86 decoding, arbitrary loaded binaries, fault behavior, concurrent access, semantics for every processor flag, or compiler correctness. An unexpected register or flag, changed destination byte, changed entry bytes, or execution of the excluded branch under these premises would falsify the corresponding result.

The [public organizer-control replay](RT-01-T50-ORGANIZER-CONTROLS.md) uses this exact ELF in nine reference executions and checks six byte or manifest changes separately from reference correctness.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, kernel 6.18.64, CPython 3.12.14, GCC 14.2.0 and Lean 4.36.0. The [decoder and step model](T50-STEP-CORRESPONDENCE-01/isa.py), [runner](T50-STEP-CORRESPONDENCE-01/check.py) and [receipt](T50-STEP-CORRESPONDENCE-01/evidence.json) retain exact source and tool hashes, frequency counts, observations and the Lean axiom list. The runs at hash seeds 37 and 91 reproduce byte-identical receipts. The diagram was inspected against the actual stages. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T50-STEP-CORRESPONDENCE-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$(command -v cc)" "$LEAN" > "$out"
cmp "$study/evidence.json" "$out"
```
