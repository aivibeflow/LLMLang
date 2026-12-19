# RT-01 T48 sequential and chunked account equivalence

The [T48 assignment](../../../agent-test-tasks/examples/T48-equivalent-implementations.md) asks whether a capped account can use chunk summaries without changing the balance or ordered events. Credits and debits have U32 magnitudes. Each command proposes a mathematical balance in an account bounded by zero and a U32 capacity. A valid proposal emits its absolute index and new balance. The first invalid proposal emits the indexed reason and stops, preserving the previous balance. The initial balance is admitted. Chunk boundaries may be placed anywhere, including around empty chunks.

A summary records the net and the minimum and maximum prefix deltas, including the empty prefix. For net `n`, lower `l` and upper `u`, the next summary's bounds translate by the first summary's net. The concatenation is `(n₁+n₂, min(l₁,n₁+l₂), max(u₁,n₁+u₂))`. Opening balance `b` safely admits a chunk exactly when `b+l ≥ 0` and `b+u ≤ capacity`. A valid chunk emits each applied event without rechecking limits. A failed certification scans only the failing chunk for its first invalid command. Looking only at net would accept a profitable or neutral chunk whose intermediate prefix exceeds capacity.

```mermaid
flowchart LR
    A["Current balance and absolute input index"] --> S["Inspect chunk net and both prefix extrema"]
    S --> C{"All prefix balances are within bounds?"}
    C -->|Yes| P["Emit ordered Applied events and advance index"]
    P --> A
    C -->|No| F["Evaluate this chunk until its first invalid command"]
    F --> R["Emit the indexed reason and return the last valid balance"]
```

The native representation encodes signed net as the difference of separate U64 credit and debit totals. Lower and upper extrema are stored as nonnegative deficit and surplus. Each monotone total fits U64 since length and magnitude are bounded by 2³²−1. The summary routine subtracts the smaller running total from the larger and updates the corresponding extremum. Merge translates only nonnegative magnitudes and subtracts only after a bound check. On a valid command path, a balance plus one signed U32 command fits I64. Input, chunk lengths and event storage occupy separate valid spans.

The [Lean proof](T48-CHUNK-EQUIVALENCE-01/Chunks.lean) checks summary composition, the U64 encoding of merge, soundness and completeness of the certification test, and full observational equivalence for every partition of mathematical commands. It includes the exact relative and absolute order of rejected and applied events. Both recurrences finish over finite input. The checked width lemmas cover the admitted total and individual command bounds. The formal result concerns the stated semantics and encoded merge; a production decoder and a checked native lowering simulation are outside this study. The runner inspects both exact production subjects and their helper graph. The Toolchain reports `ASSUMPTIONS_RECORDED` for unsafe source. Both entry points are exported separately in the same native package; the chunked route uses the sequential stepper only for a failing chunk.

## Native observations and controls

At each optimization and variant, the runner checks 83,926 constituent summaries and their successive merges over 24,775 stream partitions. It independently interprets both full traces over 395,950 cases, with 287,622 reference rejections. The reference balances, reason tags and indexed observations all agree. The matrix includes zero capacity, zero amounts, empty chunks, both U32 extremes for command magnitudes and net-zero invalid chunks. With balance 4 and capacity 5, `[+2,−2]` gives only `Rejected(0, High)` and retains 4.

| Control | Changed observations per optimization | Changes with the same final balance |
| --- | ---: | ---: |
| Check only the chunk's net | 35,578 | 17,290 |
| Reverse the successful event trace | 108,124 | 108,124 |

The large signed-delta boundary is reproduced symbolically. A zero prefix is followed by 2³¹+2 credits of 2³²−1. The first nonzero command already exceeds capacity 5. The complete chunk delta is above signed I64 and still below U64. The native merge operates on the exact aggregate constituent summaries for both signs, including a neutral-prefix composition. This checks the wide arithmetic without materializing billions of commands. The concrete sequential first-failure behavior is independently checked on the finite input matrix.

The [organizer-control replay](RT-01-T48-ORGANIZER-CONTROLS.md) checks all ten public cases and shows both native bodies agreeing on an incomplete trace when their shared fallback omits the rejection.

## Reproduce

For comparisons with the published receipt, use the [archived scripts and templates](RT-01-FORMAL-PILOT-QUALIFICATION.md#template-storage-and-historical-replay) at `e6e13777`. Current runs record different input file hashes.

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0 and Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [source templates](T48-CHUNK-EQUIVALENCE-01/), [runner](T48-CHUNK-EQUIVALENCE-01/run.py) and [receipt](T48-CHUNK-EQUIVALENCE-01/evidence.json) retain exact tools, source and dependency identities, Lean axiom reports, representative traces, denominators and ordered stream digests. The axioms are `propext`, `Classical.choice` and `Quot.sound` where needed.

```sh
fixture=research/language-design/RT-01/T48-CHUNK-EQUIVALENCE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
done
```

Both runs produced identical receipts. The diagram was checked against the native paths and Lean cases. Hosted rendering was not tested.
