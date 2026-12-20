# RT-01 T52 public organizer-control replay

**Status:** Bounded native and model experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The [T52 concurrent queue task](../../../agent-test-tasks/examples/T52-concurrent-queue.md) has two slots and monotonically assigned reservation numbers. A producer can publish or cancel later. A token binds both producer and generation, the reservation number that distinguishes two uses of the same slot. A pending head prevents a take of a published tail. Cancelled markers are removed only when they reach the head. This replay checks all ten [public organizer rows](../../../agent-test-tasks/secret.md#t52-concurrent-queue) with the [existing physical queue and exact verified scalar guards](RT-01-T52-GENERATION-QUEUE.md). It asks whether the logical projection, generation check and fairness assumptions account for the most easily confused outcomes.

The host calls the freshly verified native guards at O0 and O3 under its existing lock. It compares every successful step to an edge in the independent logical FIFO graph. Replies such as Waiting, Full, Empty and Stale must preserve the complete state. Two consumer threads start together in each of the two forced winning orders; the harness orders their lock entry so both outcomes can be checked deterministically. The liveness subtest starts TLC from the exact blocked state observed natively in row 10 and compares otherwise identical fairness assumptions.

```mermaid
flowchart LR
    P["Physical queue: generation, owner, and state"] --> H{"What occupies the head?"}
    H -->|Pending| W["Waiting, unchanged state"]
    H -->|Cancelled| T["Trim only the cancelled prefix"]
    H -->|Published| D["One consumer takes, one log append"]
    P --> G{"Does the resolution token match?"}
    G -->|No| S["Stale, unchanged state"]
    G -->|Yes| U["Publish or cancel this generation"]
    W --> F["Compare completion with P resolution fairness present or absent"]
```

The host executes the transitions above with native checking of the selected slot state. The TLC branch uses the reachable pending-head state as its starting point and keeps reservation, take, and the other resolution fairness conditions fixed.

## Results

At each optimization the runner observes 67 directed steps, four threaded take attempts, and two blocked action probes at the parked state. Both optimization levels produce identical normalized observations.

| Public row | Observed result |
| --- | --- |
| T52.01 | D and C first see Waiting. After P publishes, D takes P and C takes Q. |
| T52.02 | R first sees Full at next sequence 2 while Q's cancellation is behind P. C takes P and trims Q. R then reserves sequence 2 in slot zero. |
| T52.03 | Cancelling P after Q frees both slots. D sees Empty. R reserves at 2, publishes, and C takes R. |
| T52.04 | C takes P, and R reuses slot zero. Replaying P is Stale. D takes Q and C sees Waiting on the pending R. |
| T52.05 | With only P deliverable, each forced consumer winner takes P once and the other sees Empty. Each run logs exactly the winning consumer. |
| T52.06 | R reserves 0, P reserves 1, and Q reserves the reused slot at 2. The log is D taking R, C taking P, then D taking Q. |
| T52.07 | Cancelling Q exposes published R. The repeated cancellation is Stale, C takes R, and D sees Empty. |
| T52.08 | Replaying P's token is Stale with pending R intact. A local host control using slot readiness alone instead accepts the old token and changes R's slot to published. That edge is outside the reference graph. |
| T52.09 | The real take is Waiting behind P. An explicitly altered projection that retains only the published tail makes Q appear at the head and would offer an illegal take. |
| T52.10 | After P and Q reserve and Q publishes, R sees Full and C sees Waiting. TLC accepts a stutter from this exact state only when P's resolution fairness is removed. |

The exact row 10 TLC wrapper explores 28 distinct states and generates 36 states under each fairness profile. Full fairness checks eventual draining without error. The weakened profile returns a temporal-property violation and retains a stuttering witness whose complete state agrees with the native prefix. The removed fairness obligation is specifically `WF_vars(Resolve(1))`.

For LLMLang, slot ownership and generation are both needed when applying a saved capability to mutable storage. Counting deliveries or enforcing final capacity alone would miss the early publication in row 08 and the projected out-of-order take in row 09. The host control is deliberately substituted for one verified guard, and the projection control is a separate interpretation of the same state. The evidence covers the locked two-slot fixture, an enumerated model and the specified native schedules. It does not establish lock-free behavior, arbitrary scheduler guarantees, a general production correspondence theorem, or a language decision. The public development rows remain outside sealed evaluation.

## Reproduction

Use the [locked Toolchain replay environment](RT-01-T52-GENERATION-QUEUE.md#reproduce), CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. The [runner](T52-ORGANIZER-CONTROLS-01/check.py), [parked-state model](T52-ORGANIZER-CONTROLS-01/Parked.tla) and [receipt](T52-ORGANIZER-CONTROLS-01/evidence.json) retain the model and tool identities, every directed transition, and the exact public rows at `2b26f744402f0b9c1d773636b9b8de4f3af9c517`.

```sh
fixture=research/language-design/RT-01/T52-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds reproduced byte-identical evidence. The diagram was checked against the implementation and the model. Hosted rendering was not tested.
