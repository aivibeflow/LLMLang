# RT-01 T41 ordered checked array sum

The [T41 assignment](../../../agent-test-tasks/examples/T41-checked-array-sum.md) asks for a tagged `Sum(I64)` or `Overflow(U64)` over a stable read-only view. The accumulator starts at zero. The first unrepresentable mathematical prefix must return its zero-based last index, even when a later suffix would cancel the overflow. The frame permits only reads of the admitted input up to that point. A stable view supplies aligned, valid, readable and nonwrapping addresses for all elements. Length and returned indices fit U64.

The candidate carries an I64 accumulator and moves a pointer by one element only when another iteration is needed. For positive input x it tests whether the accumulator exceeds H − x, where H is the largest signed I64. For negative x it tests whether the accumulator is below L − x, where L is the smallest signed I64. The sign guards make the test subtractions representable, and the two tests jointly determine whether the next mathematical sum fits. The successful branch takes the addition and decrements the number of unvisited elements. The failing branch returns before advancing the cursor.

```mermaid
flowchart LR
    I["Start at index 0 with sum 0"] --> G{"Elements remain?"}
    G -->|No| S["Return Sum"]
    G -->|Yes| R["Read the next element once"]
    R --> F{"Would the mathematical prefix overflow?"}
    F -->|Yes| E["Return Overflow at current index"]
    F -->|No| N["Update checked accumulator and remaining count"]
    N --> G
```

The [Lean model](T41-CHECKED-ARRAY-SUM-01/Prefix.lean) proves the exact sign-guard condition, representability of its guarded subtractions and the decrease of the unsigned cursor rank. For any mathematical list of admitted inputs it proves that a successful result equals the full mathematical sum with every prefix in range. For failure it proves the reported prefix is out of range, every shorter prefix fits, and the read indices form exactly the prefix ending at the reported index. The read-only memory interpretation returns the original memory, a property of the declared model. Empty, successful, upper-bound and lower-bound examples are kernel checked. The reported axiom sets contain only `propext`, `Classical.choice` and `Quot.sound` where needed.

The runner inspects the exact stored body and typed signature and checks enum reference resolution against the recorded declaration identity. The research receipt binds that subject to the model bytes and observation scope. The production Toolchain reports `ASSUMPTIONS_RECORDED` for unsafe source. Borrow validity, short-circuit interpretation, ordered pointer reads and native lowering remain premises of correspondence. The Lean result applies to the explicit source model. The stored production contract omits a machine-readable quantified prefix relation, which is stated here and checked in the model.

## Native replay and controls

At each of O0 and O3 the runner checks all 7,381 arrays of lengths 0–4 over nine values spanning both I64 limits. Each observation uses scalar SysV projections of the actual native enum and preserves the whole input buffer and both sentinels. The mathematical oracle recomputes all prefixes using Python integers. It finds 3,499 successful arrays and 3,882 overflows. The reference agrees on each outcome and exact payload. The wrapping control always produces a successful sum and disagrees on all 3,882 overflowing inputs. In 934 of those inputs, even the exact final mathematical sum lies in range. A verifier that checks only the final sum misses those cases.

| Input | Required result | Permitted reads | Observation with wrapping |
| --- | --- | --- | --- |
| Empty | Sum(0) | None | Sum(0) |
| H, 1, −1 | Overflow(1) | 0 and 1 | Sum(H) |
| L, −1, 1 | Overflow(1) | 0 and 1 | Sum(L) |
| H, −1, 1 | Sum(H) | 0, 1 and 2 | Sum(H) |

Separate child processes place the first two values at the end of a read-only page, with an inaccessible third slot. For both signs and optimizations, the checked body returns `Overflow(1)` and the wrapping control hits SIGSEGV as it continues. This is a load-boundary control with a deliberately inaccessible advertised suffix, outside the valid-view premise. It independently detects a physical load after the failure in the tested shape. It does not audit all native load addresses or prove that an optimized binary implements the full ordered trace. The combination of the proof and counterexamples isolates loss of the first-failure guarantee from final-value or buffer comparisons.

The [loaded read-order replay](RT-01-T41-NATIVE-READ-ORDER.md) extends the physical check to three exact O3 exports on 862 arrays and observes every read up to the required return.

The [organizer-control replay](RT-01-T41-ORGANIZER-CONTROLS.md) independently tests all ten existing public control rows, including an actual extra read with a correct return and a separate stale-evidence identity check.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T41-CHECKED-ARRAY-SUM-01/run.py), [candidate template](T41-CHECKED-ARRAY-SUM-01/sum.body.json) and [receipt](T41-CHECKED-ARRAY-SUM-01/evidence.json) retain exact source and tool identities, per-build denominators, representative input and output records and a digest of the full ordered observation stream. These are exhaustive counts for the stated finite domain, with no sampling uncertainty or timing result.

```sh
fixture=research/language-design/RT-01/T41-CHECKED-ARRAY-SUM-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

Both seeds produced identical receipts. The diagram was checked against the source and modeled branches. Hosted rendering was not tested.
