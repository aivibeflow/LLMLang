# RT-01 T41 — Checked arithmetic guards in the loaded sum

The [T41 native read replay](RT-01-T41-NATIVE-READ-ORDER.md) observed exact early return and read order in three optimized exports. Each export also contains a machine overflow branch to Rust's failure handler. The tests never took that branch. This study checks the arithmetic reason: under the modeled x86-64 signed comparison and addition rules, the checked guard path prevents signed overflow before it reaches that branch. It extends [PLAN §1.3.2](../../../PLAN.md#review-and-verification-gates) at one exact arithmetic lowering.

## Read the instructions before stating the proof

The checker rereads two archived production ELFs and verifies their three function entries against the disassembly and stored byte identities. The tag, total and overflow-index projections use different registers for the current element and accumulator. The checker assigns those roles, checks the exact instruction sequences and validates the signed conditional branch encodings and their targets. In each entry, the accumulator starts at zero. After the first addition, the next element reaches the addition only when its upper and lower overflow checks both allow it.

```mermaid
flowchart TD
    I["First element, accumulator zero"] --> L["Check the negative lower threshold"]
    N["Later element"] --> U["Check the positive upper threshold"]
    U -->|In range| L
    U -->|Overflow| E["Return overflow projection"]
    L -->|Overflow| E
    L -->|In range| A["Add within signed I64 range"]
    A --> C["Check residual hardware overflow flag"]
    C -->|Clear by arithmetic proof| R["Return or advance"]
```

Here, an in-range result from either directional check means the corresponding bound is satisfied. The other bound is checked on its own path. The first element can omit the upper guard because signed addition to zero is always representable.

For a word `value`, the negative guard computes the register expression `HIGH - value + 1` modulo $2^{64}$, where `HIGH` is the largest signed I64. If `value` is negative, the final word interpreted as signed equals `LOW - value`. The intermediate subtraction can wrap. The comparison uses the final result, and the flag from the intermediate arithmetic is overwritten. The positive guard uses the signed interpretation of `HIGH - value` only when the input is positive. Its two Boolean operands are combined before the equality test controlling the return. Cursor increments do not change either guard's carried value.

The [Lean proof](T41-LOADED-ARITHMETIC-01/Guards.lean) uses exact signed machine words, integer bounds and the defined value of signed addition overflow. It proves the effective thresholds, both guard equivalences, and that their disjunction matches the arithmetic overflow flag. It also proves that a successful machine addition has the exact signed mathematical result and that adding the first element to zero cannot overflow. Lean checks all seven statements using only the three standard logical axioms. The proof applies for every pair of I64 accumulator and element values under the stated instruction model.

| Exact entry | Lower-guard offset | Add offset | Upper-guard offset | Residual panic block offset |
| --- | ---: | ---: | ---: | ---: |
| Overflow index | 32 | 51 | 69 | 102 |
| Tag | 32 | 51 | 65 | 101 |
| Sum | 32 | 51 | 65 | 100 |

Offsets are bytes from each symbol entry. Both archived ELF images match the same layout. The designated panic block is physically present. The model result follows from the guard predicates and initialization, while the evidence that these are the predicates executed by this instruction sequence comes from the exact assembly validation.

The study checks these local arithmetic paths. The x86 semantics used by the checker are a declared interpretation of the captured instructions. General kernel-checked decoding and translation, all native pointer and cursor behavior, and other builds or optimization levels remain open. The separately retained 2,586 native call traces supply finite read-order and result observations.

## Composition with the checked source prefixes

The [composition](T41-LOADED-ARITHMETIC-01/Composition.lean) connects the normalized signed-word operation to the earlier source theorem. It proves that, for any list of I64 words, scanning words with the decoded overflow condition and successful machine addition gives exactly the same outcome and read-index list as applying the mathematical source model to the signed interpretations of those words. The theorem then inherits the first-failure property and exact successful sum from the source proof.

```mermaid
flowchart LR
    B["Validated machine guard operands and branches"] --> W["Signed-word prefix model"]
    W --> M["Equal outcomes and ordered indices in Lean"]
    S["Source list interpreted as signed integers"] --> M
    C["Two checked cursor encodings"] --> A["Equal next byte address under admitted bounds"]
```

The overflow-index export compares the current zero-based index against `length - 1` and addresses its next element as `base + 8 * index + 8`. The tag and total exports carry the next index, compare it with `length` and use `base + 8 * next_index`. Lean checks that the completion predicates agree and that both modulo-address expressions give the same in-range byte address on advancement. The theorem's view premise requires `base + 8 * length ≤ 2^64` in mathematical arithmetic. This admits an allocation whose exclusive end is the top of the address space.

The proof connects the normalized word and cursor model to the mathematical source theorem. Binding that model to the actual ELF still uses the scoped instruction matcher and its stated x86 interpretation. It leaves a kernel proof of the exact decoded binary against a full operational machine semantics open. The five composition statements and the ordinary axiom sets are retained in the [composition receipt](T41-LOADED-ARITHMETIC-01/composition.json).

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, GNU objdump 2.44 and Lean 4.36.0. The [runner](T41-LOADED-ARITHMETIC-01/check.py) and [receipt](T41-LOADED-ARITHMETIC-01/evidence.json) preserve exact input hashes, checked entry layouts and all reported theorem axioms. Hash seeds 37 and 91 yield the same receipt. The diagram was inspected against the capture and guard matcher. Hosted rendering was not exercised.

```sh
study=research/language-design/RT-01/T41-LOADED-ARITHMETIC-01
out=$(mktemp)
PYTHONHASHSEED=91 python3 -B "$study/check.py" "$LEAN" "$(command -v objdump)" > "$out"
cmp "$study/evidence.json" "$out"
PYTHONHASHSEED=91 python3 -B "$study/compose.py" "$LEAN" "$(command -v objdump)" > "$out"
cmp "$study/composition.json" "$out"
```
