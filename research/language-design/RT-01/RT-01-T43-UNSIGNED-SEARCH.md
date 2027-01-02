# RT-01 T43 unsigned binary search

The [T43 assignment](../../../agent-test-tasks/examples/T43-binary-search.md) adapts [Dafny P02](../../formal-verification/RT-07/RT-07-DAFNY-P02-SIGNED-LOOP.md) from signed loop indices and I32 values to U64 indices and I64 values. The result is a tagged `Found(U64)` or `Missing`. A hit may identify any equal element. A miss excludes the entire admitted view. The extent is a stable nondecreasing sequence stored at contiguous readable addresses. The procedure has no write authority on that view.

The loop starts with the half-open interval [lo, hi) = [0, n). A nonempty interval probes `lo + (hi - lo) / 2`. When the value is below the key the next interval starts at the successor of the midpoint. When it is above the key the next interval ends at the midpoint. Keeping the midpoint in the lower-update branch would allow an unchanged singleton. Using `(lo + hi) / 2` directly would introduce an unnecessary overflowing intermediate in an unsigned arithmetic model.

```mermaid
flowchart LR
    I["Start with [0,n)"] --> E{"lo < hi?"}
    E -->|No| M["Return Missing"]
    E -->|Yes| P["Read midpoint"]
    P --> C{"Compare element and key"}
    C -->|Equal| F["Return Found(midpoint)"]
    C -->|Element is lower| L["Set lo to midpoint plus one"]
    C -->|Element is higher| H["Set hi to midpoint"]
    L --> E
    H --> E
```

The [Lean model](T43-UNSIGNED-SEARCH-01/Unsigned.lean) projects its observed trace to the existing P02 recurrence, and reuses P02's proof that all possible matches remain inside the active interval. It checks each observed probe against the active half-open interval and the original extent. Every continuation strictly decreases the width. The model includes an unchanged-memory result, an empty read trace, a duplicate hit and a miss. In the address proof, an admitted nonempty allocation has representable byte address for its final eight-byte element. Therefore the midpoint's element offset fits signed I64 for the pointer primitive even though the interval itself uses U64. The theorem checks the midpoint, increment and byte-address bounds under these premises.

The runner checks complete canonical body shapes, typed signatures and resolved enum references for the ordinary, instrumented and defective versions. The research binding records the exact ordinary subject, active scope and Lean models. The Toolchain reports `ASSUMPTIONS_RECORDED` for unsafe source. The trusted interpretation covers the recognized loop form, its memory preconditions and signed offset boundary. Native pointer validity, full lowering fidelity and a production quantified slice contract remain outside the checked source-to-model binding.

## Native observations and progress control

At O0 and O3, the ordinary and instrumented routes agree on all 30,030 sorted-array/key cases. The finite domain contains lengths 0–5, nine possible elements including both I64 limits, and fifteen query values. Each optimization records 6,435 hits, 23,595 misses and 1,980 hits on a key present more than once. The independent checker compares membership with a linear scan and validates every returned index. It also checks the instrumented route's 71,375 observed interval and midpoint triples per optimization, including strict continuation and the absence of subsequent probes after a hit. Each input buffer and its sentinels remain unchanged. Instrumentation writes the triples to a separate caller-provided observation buffer, immediately before the corresponding read. The uninstrumented native path supplies the independently observed results and frame. The trace does not claim to observe optimized machine load instructions.

The native negative control runs the same loop with `lo = middle` after a below-key comparison. Lean checks that the lower update repeats [0,1) on a singleton, while the reference reaches [1,1). With input [1] and key 2, the isolated native control reaches the call and exceeds its 1.5-second deadline at both optimizations. The repeated model state establishes nonprogress for this input. The native deadline is a bounded observation, without a timing comparison.

The [organizer-control replay](RT-01-T43-ORGANIZER-CONTROLS.md) covers all ten public key rows and checks both permitted central choices on the tied boundary, a real incorrect bound update and the repeated-interval control.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T43-UNSIGNED-SEARCH-01/run.py), [source template](T43-UNSIGNED-SEARCH-01/search.body.json) and [receipt](T43-UNSIGNED-SEARCH-01/evidence.json) retain the exact tool and subject identities, axiom sets, counts, representative traces and ordered observation digests. Lean reports only `propext`, `Classical.choice` and `Quot.sound` where needed. Counts are exhaustive within the finite domain.

```sh
fixture=research/language-design/RT-01/T43-UNSIGNED-SEARCH-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

Both seeds produced identical receipts. The diagram was checked against the loop and the proof branches. Hosted rendering was not tested.
