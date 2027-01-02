# RT-01 T34 readers–writer lock

[T34](../../../agent-test-tasks/examples/T34-readers-writer-lock.md) requires exclusive writers and permits concurrent readers in the leading reader group. A queued writer blocks later readers. Each of two readers and two writers may request once and progress through queued, holding and finished states.

The production Toolchain verifies and publishes scalar guards for requesting, granting a reader, granting a writer and releasing. The model generator projects each successful eligibility predicate from its exact verified Contract IR result-zero clause. A separate state template defines ordered issue and queue sequences, holders and per-client phase updates. The independent reference derives replies and successors from queue prefixes and roles, without consuming the generated guards.

```mermaid
flowchart LR
    P["Exact verified SPG eligibility contracts"] --> T["Generate TLA+ guards for four operations"]
    T --> S["Explore bounded queue, roles and holder states"]
    R["Independent queue-order and role model"] --> C["Compare all observed TLC states and successors"]
    S --> C
    P --> N["Compare native guards and separate host histories"]
```

The diagram distinguishes the generated eligibility predicates from the separate state-update template and host calls. The finite model represents failed actions as stuttering. The native and host observations compare explicit error replies and retained state.

## Findings

The model and independent graph agree on all 545 reachable states and 944 transitions. These are 376 requests, 284 grants and 284 releases. In 22 states both readers hold the lock at the same time, so the workload distinguishes a lock that serializes all reads. TLC checks safety without fairness. Under weak fairness for each client's grant and release, every queued request eventually finishes.

| Formal control | Result |
| --- | --- |
| Permit a reader to bypass a queued writer | TLC finds a later reader holding while the earlier writer remains queued. |
| Permit a writer when one reader still holds | TLC finds a concurrent reader and writer holder. |
| Omit writer X's grant fairness | TLC finds a stuttering state with X at the head, no holder, and all retained grant and release actions disabled. |

The 40 scalar cases per optimization agree across native builds. Separate native-guard host histories compare 21 sequential calls per build, including the public queue orders, reverse reader release and a repeated denied release. Three overlapping pairs per build cover a reader grant with a writer request, both leading readers' grants, and simultaneous writer grants. An independent serial order explains all replies and visible rows. When the two writers race, only the queued head can acquire.

The finite evidence establishes the scoped guards, transition graph, explicit fairness and host histories. The state-update template remains manually authored. General translation of state transitions from SPG, native LLMLang lock implementation, and progress for a deployed dispatcher remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Supply Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` and the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T34-READERS-WRITER-01/run.py) preserves exact source and contract digests, native observations and actual TLC witnesses in its [receipt](T34-READERS-WRITER-01/evidence.json). The [generated model and configurations](T34-READERS-WRITER-01/generated/) are directly runnable.

```sh
fixture=research/language-design/RT-01/T34-READERS-WRITER-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the source projection and comparison paths. Hosted rendering was not tested.
