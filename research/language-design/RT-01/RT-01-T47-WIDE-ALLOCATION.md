# RT-01 T47 wide signed settlement and allocation

The [T47 assignment](../../../agent-test-tasks/examples/T47-rounded-allocation.md) extends [T18 nearest-even conversion](RT-01-T18-CURRENCY-SETTLEMENT.md) to signed I64 amounts, positive U32 rates and 1–64 weighted recipients with distinct U32 IDs. The conversion rounds the exact total once. If it lies outside I64, the adapter returns overflow and leaves the result buffer untouched. Otherwise it partitions the magnitude across recipients, applies the total's sign and returns shares in original input order. Stable numeric IDs break remainder ties across permutations.

For magnitude `M`, weight `wᵢ` and weight sum `W`, the floor share is `floor(M wᵢ / W)` and the exact remainder is `M wᵢ mod W`. The remaining units go one each to the largest remainders. A derived rank counts recipients with a larger remainder or the same remainder and a smaller ID. This computes the same priority as sorting with that comparator while leaving inputs immutable. The fixture recomputes remainders in the rank loop. It uses constant scalar work space and quadratic recipient comparisons; a future cached-remainder implementation could reduce the number of wide divisions.

```mermaid
flowchart LR
    N["Split I64 magnitude and U32 rate product into two limbs"] --> D["Divide exactly by streaming 96 bits"]
    D --> E["Compare doubled remainder and choose the even midpoint"]
    E --> O{"Rounded signed total fits I64?"}
    O -->|No| X["Return Overflow with no output writes"]
    O -->|Yes| Q["Compute floor shares and exact remainders"]
    Q --> R["Award leftovers by remainder and ascending ID"]
    R --> F["Apply sign and emit shares in input order"]
```

The low 32-bit digit of the magnitude and the high part multiply the U32 factor separately. The carry from the first product joins the upper U64 limb; the lower limb contributes only its low 32 bits during division. The bit recurrence keeps a remainder below the divisor. The sum of 64 U32 weights fits below 2³⁸, so doubling the largest legal remainder and adding a bit fits U64. The positive rounded bound is 2⁶³−1; the negative bound is magnitude 2⁶³. Computing the magnitude of a negative amount as `-(amount + 1) + 1` in two signed/unsigned steps avoids negating the minimum I64 directly.

The [Lean model](T47-WIDE-ALLOCATION-01/Wide.lean) checks the limb decomposition and bounds, the Euclidean invariant across any finite bit stream, nearest-neighbor choice and even half ties. It checks the asymmetric signed bounds on explicit cases. For arbitrary weight lists it relates the sum of floors and remainders to the total, proves that nonzero leftovers are fewer than positive remainders and that an exact bonus mask conserves the magnitude. The exchange inequality explains why moving a bonus from a lower remainder to a higher one reduces total absolute error; equal remainders leave the error unchanged. Numeric IDs determine that tie. A kernel proof of the source's full rank-to-optimal-quota correspondence remains open.

The runner binds the exact Toolchain bodies, types and helper identities to this model. A changed rounding helper makes the old research binding inapplicable even with the same allocation caller text. The production verifier records `ASSUMPTIONS_RECORDED` for native unsafe source. The lexical binding does not certify a general checked decoder or machine-level representation of the complete allocation function. View validity, U32 input bounds and exact source-to-model correspondence remain premises.

## Native replay

Each variant checks 1,863 inputs per optimization and repeats every case with input order reversed. The independent oracle uses exact fractions. For up to six recipients it enumerates admissible floor-or-ceiling vectors summing to the total and minimizes exact total absolute error, then prefers the lexicographically greatest vector in the chosen ID order. Larger cases use the exact marginal error of awarding a unit. The reference includes 1,736 successful inputs with the exhaustive quota-vector oracle, 294 midpoint conversions, 279 cases with a weight sum above U32 and 230 source products above U64. It returns overflow in 114 cases and leaves output untouched. Directed inputs include both I64 limits, common factors and 64 recipients. With amount 5 at rate 1/2, IDs 8, 3 and 5 in input order receive `[0,1,1]`.

| Variant | Wrong result per optimization | Boundary isolated |
| --- | ---: | --- |
| Exact wide conversion and ascending ID | 0 | All tested signs, quotas and overflow statuses agree. |
| Descending ID at equal remainder | 447 | Correct rounded totals and sums can hide incorrect recipient shares. |
| Round midpoint toward zero | 140 | A different rounding dependency changes the total in valid and directed cases. |

The runner checks input immutability, both output guards, the no-write overflow boundary and exact signed share conservation. A reordered input preserves each ID's share. Native agreement covers the finite matrix. The model's general arithmetic lemmas still require a production correspondence proof to apply to arbitrary executions.

The [organizer-control replay](RT-01-T47-ORGANIZER-CONTROLS.md) tests all ten public rows at both optimizations and distinguishes an independently built ties-away helper under the same allocator source.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [source templates](T47-WIDE-ALLOCATION-01/), [runner](T47-WIDE-ALLOCATION-01/run.py) and [receipt](T47-WIDE-ALLOCATION-01/evidence.json) retain exact source and tool identities, axioms, denominators, directed observations and full result-stream digests. Lean reports only `propext`, `Classical.choice` and `Quot.sound` where needed. Counts are exhaustive for the stated case matrix.

```sh
fixture=research/language-design/RT-01/T47-WIDE-ALLOCATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

Both hash seeds produced identical receipts. The diagram was checked against the division, rounding and allocation stages. Hosted rendering was not tested.
