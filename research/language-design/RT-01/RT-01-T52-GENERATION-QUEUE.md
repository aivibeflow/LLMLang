# RT-01 T52 generation-checked publication queue

The [T52 assignment](../../../agent-test-tasks/examples/T52-concurrent-queue.md) extends the [T32 bounded channel](RT-01-T32-BOUNDED-FIFO.md) to delayed publication and cancellation. Three producers each reserve at most one sequence. Sequence `n` occupies slot `n mod 2`, so sequence 2 reuses the first physical slot. A token proves both producer identity and generation. A pending head blocks delivery even if the tail has published. A cancelled tail still occupies its slot until there is no earlier live head.

The production verifier checks three exact scalar SPG guards for resolution, successful removal and cancellation trimming. The resolution gate requires equal owner and generation and a pending slot. Its Contract IR becomes a TLA+ guard. The other projections permit a take only for a published slot and a trim only for a cancelled slot. Separately authored state updates store the issued sequence, physical slots and participant phase. A successful take removes the selected producer and appends the winning consumer to the ordered log in one transition. At most two cancelled markers can be trimmed.

```mermaid
flowchart LR
    A["Producer reserves the next generation"] --> P["Pending in its physical slot"]
    P -->|Exact token and publish| Q["Published slot"]
    P -->|Exact token and cancel| X["Cancelled marker"]
    P -->|Old or mismatched token| N["Return Stale with no state change"]
    Q -->|Only at the head| T["Claim and append one ordered delivery"]
    X -->|Only at the head| F["Trim consecutive cancelled markers"]
    T --> F
    F --> R["Physical slot can accept a later generation"]
```

The [Lean model](T52-GENERATION-QUEUE-01/Slot.lean) checks token equality, the fact that consecutive outstanding generations have distinct physical slots, and the rejection of an old generation after reuse. It also checks that two physical trim attempts match the logical leading-cancelled removal for capacity two, and that only a published head can be taken. The binding retains the exact production Contract IR and the mathematical interpretation. The Lean checks are against the stated queue fragment. The whole typed state update and native machine lowering are outside the verified correspondence.

## Finite and native results

TLC and an independently authored logical FIFO enumerator agree on all 980 reachable states and 1,452 labeled transitions, including all eight fixed publication/cancellation assignments. The graph has 384 reservation, 624 resolution and 444 successful take transitions. The safety invariant checks that slots represent the exact live suffix of reservation order, that the ordered delivery log contains every published member of the retired prefix and that state changes never accept a stale token.

Under weak fairness of each producer's reservation and resolution and the collective take action, TLC checks that all three producers complete and the queue drains. Dropping resolution fairness produces a stuttering execution with a pending head. The slot-only control commits a stale resolution after reuse and violates the safety invariant. TLC stops that control at a 345-state search prefix.

At each native optimization the runner checks all 576 token-guard inputs and four states for each of the other guards. The threaded host uses physical slots and joins the state and log updates inside one critical section. Separate traces preserve a cancelled tail behind a pending head, refuse a new reservation while both slots are occupied, then trim both cancelled markers when the head resolves. In the race scenario Q publishes before P, P cancels, and R reuses slot zero. The old P token is rejected without any visible change. Either consumer can win Q while the other sees Waiting on R; the host later delivers R. The forced schedules exercise both real winning orders, and the [free-run observations](T52-GENERATION-QUEUE-01/overlap-replay.json) retain actual consumer identities across the two reproductions. These are thread observations through the native scalar guards and a host lock, without a lock-free or broader production implementation claim.

The [public organizer-control replay](RT-01-T52-ORGANIZER-CONTROLS.md) checks all ten exact public schedules with both optimization levels and checks the same parked state in TLC with and without only P resolution fairness.

## Reproduce

Use Linux x86-64, CPython 3.12.14, Lean 4.36.0, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T52-GENERATION-QUEUE-01/run.py), [model and configurations](T52-GENERATION-QUEUE-01/generated/) and [receipt](T52-GENERATION-QUEUE-01/evidence.json) retain exact tool identities, guards, axiom reports, graph totals, native directed observations and TLC failure traces.

```sh
fixture=research/language-design/RT-01/T52-GENERATION-QUEUE-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" "$LEAN" \
    --generated "$out/generated-$seed" --overlap "$out/overlap-$seed.json" > "$out/evidence-$seed.json"
  cmp "$fixture/evidence.json" "$out/evidence-$seed.json"
  diff -r "$fixture/generated" "$out/generated-$seed"
done
```

Both seeds reproduce the primary receipt and generated artifacts. Free-race winners are recorded separately from deterministic evidence. The diagram was checked against the state graph and host traces. Hosted rendering was not tested.
