# RT-01 T44 unsigned in-place range sort

The [T44 assignment](../../../agent-test-tasks/examples/T44-in-place-sorting.md) asks for an in-place sort of [lo, hi) inside a live I64 allocation. It grants access only to that half-open interval. A valid call uses U64 offsets with lo ≤ hi ≤ length, an aligned, nonwrapping address span and exclusive access to the selected cells. The routine must preserve exact multiplicities, terminate on every admitted range and leave surrounding memory untouched throughout the call.

The candidate extends the [P03 selection-pass model](../../formal-verification/RT-07/RT-07-DAFNY-P03-ORDERED-PASSES.md) to unsigned offsets and I64 values. At each head position it scans the suffix to its right and retains the first minimal cell. It conditionally swaps the retained cell with the head using two saved values, then advances the head. The implementation uses a constant number of scalar temporaries. Selection sort has quadratic comparison cost in the range length and uses at most one swap per pass. That cost trade-off keeps the trace and update proof small. The assignment makes no claim that this is the best runtime algorithm for typical data.

```mermaid
flowchart LR
    A["head starts at lo"] --> B{"head precedes hi?"}
    B -->|No| E["Return Unit"]
    B -->|Yes| S["Compare the next suffix value with the retained candidate"]
    S --> M["Choose the first minimum of the active suffix"]
    M --> W["If distinct, read both cells and write the two saved values"]
    W --> H["Advance head"]
    H --> B
```

The read and write model identifies the next suffix probe and candidate read as separate events. Lean checks that the chosen index agrees with the prior P03 recurrence and that every event in a pass and across any sequence of passes stays in [lo, hi). The whole-range trace theorem allows the read state to change by pass. Every pass still obeys the same grant. The reused P03 ordered-store theorem then supplies the exact swap and outside frame. Its full-sort theorem gives nondecreasing order and permutation, which preserves the count of each I64 value. The remaining outer width and inner suffix each decrease strictly. The unsigned specialization proves the active increments and signed pointer offsets fit under the admitted address and U64 premises. Empty ranges generate no pass. A singleton compares no suffix element and performs no swap.

The replay inspects exact production bodies and typed signatures at all four routes, then binds the ordinary body to these model files. The native subject returns Unit and a separate C ABI wrapper returns status. The production Toolchain records `ASSUMPTIONS_RECORDED` for the unsafe source. The correspondence assumes the declared source interpretation, valid exclusive borrowing and compiler lowering. The authored Toolchain contract does not encode quantified access and multiset obligations. Those are explicit in the research model.

## Memory observations and faults

The replay checks all 10,791 cases per route and optimization for every selected subrange of arrays of length 0–4 over five values including both I64 limits. For the ordinary and monitored reference routes, the entire native array matches an independent Python sort, with matching frequency maps and unchanged guards. The monitor records 26,410 reads and 6,360 writes per optimization from the instrumented body. A separate Python pass interpreter checks the address, value and position of every event. The ordinary body supplies an independently observed completed result. Its machine loads and stores are not collected by the monitor.

The duplicate-store control writes the minimum into both swapped locations. It produces a sorted range with wrong multiplicity on 2,405 cases per optimization, starting with [1,0] becoming [0,0]. Lean checks the corresponding fault on [2,1]. A separate checked example shows that two already sorted outputs can agree on length, element set and sum while differing in the count of 1.

The restored-neighbor control reads the position before the granted range, overwrites it and restores it. Final arrays, outside frames and sentinels match the reference over the entire matrix. Ordered observations detect its unauthorized accesses in 4,150 cases per optimization. The control records the operations in the instrumented source route. It does not assert whether an optimizer would eliminate unobserved dead stores from an uninstrumented clone. The checked access frame deliberately concerns intermediate events as well as the completed memory.

The [ten public organizer controls](RT-01-T44-ORGANIZER-CONTROLS.md) separately check restored frame violations, scoped proof reuse, and the result of delegating to an allocating helper.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [candidate](T44-UNSIGNED-SORT-01/sort.body.json), [Lean model](T44-UNSIGNED-SORT-01/Trace.lean), [runner](T44-UNSIGNED-SORT-01/run.py) and [receipt](T44-UNSIGNED-SORT-01/evidence.json) retain model and subject identities, exact axiom reports, full stream digests, access counts and representative observations. Lean reports only `propext`, `Classical.choice` and `Quot.sound` where needed. Counts are exhaustive for the finite input matrix.

```sh
fixture=research/language-design/RT-01/T44-UNSIGNED-SORT-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

The two hash seeds produced identical receipts. The diagram was checked against the declared control flow and trace. Hosted rendering was not tested.
