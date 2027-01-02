# RT-01 T32 bounded FIFO channel

[T32](../../../agent-test-tasks/examples/T32-bounded-fifo-queue.md) specifies two finite producers and two consumers sharing a two-slot buffer. The fourth accepted item closes the channel atomically. Consumers can still read buffered items after closure and see End only after the buffer is empty.

The production Toolchain verifies and publishes one scalar reply decision for put and one for take. The generator reads the exact typed Contract IR clause that requires success and negates its disabling condition to obtain each TLA+ eligibility predicate. The finite state template separately defines how a successful action updates accepted producer counts, the buffer, closure and the observed sequence of consumers. The independent sequence model handles all operation replies and derives successful-state edges itself.

```mermaid
flowchart LR
    A["Verified put and take reply contracts"] --> G["Project successful-action guards"]
    G --> T["Assemble finite FIFO state transitions"]
    T --> C["TLC checks safety and fair draining"]
    S["Independent reply and sequence oracle"] --> E["Compare all TLC states and labeled edges"]
    C --> E
    A --> N["Compiled native guards under bounded host races"]
```

The diagram separates the generated guard projection from the authored state updates. Failed calls leave all state unchanged and appear as stuttering steps in the TLA model. Consumer identities are retained in successful observation records so the two removal actions have distinct observable successors.

## Findings

The TLC safety run and independent graph agree on all 287 states and 366 edges, including 122 puts and 244 takes. The safety invariant accounts for producer order, buffer capacity and exact conservation of the successful put sequence as the concatenation of taken items and the current buffer. Progress succeeds under weak fairness of each successful producer append and of the combined removal action.

Taking from the wrong end produces a TLC safety counterexample. The checker independently confirms that the taken sequence followed by the buffer no longer equals the sequence posted. With removal fairness omitted, TLC gives a stuttering loop at a full buffer. Both append actions are disabled there, so continued stuttering obeys the remaining producer fairness. This reduced check targets eventual relief of a full buffer.

The two native builds agree on all 15 scalar status inputs each, including Full versus Done priority, Empty while open and End after closure. The separate host fixture runs overlapping producer calls for the last slot and consumer calls for the last item. Each optimization checks a free race and two controlled acquisition orders for each operation. Each of those six histories has a serial witness compatible with the invoked calls. The [second-run overlap receipt](T32-BOUNDED-FIFO-01/overlap-replay.json) preserves the observed replies and witnesses at both hash seeds. This fixture checks specific overlapping host calls using the native decision guards. General translation of state updates from SPG, LLMLang native channel behavior and its scheduler's fairness remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T32-BOUNDED-FIFO-01/run.py) saves the exact bindings, contract projections, graph counts, native decisions and actual fault witnesses in its [receipt](T32-BOUNDED-FIFO-01/evidence.json). The [generated model and configurations](T32-BOUNDED-FIFO-01/generated/) are independently runnable.

```sh
fixture=research/language-design/RT-01/T32-BOUNDED-FIFO-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
jq -S 'del(.overlap)' "$fixture/evidence.json" > "$out/reference.json"
jq -S 'del(.overlap)' "$out/evidence.json" | cmp "$out/reference.json"
diff -r "$fixture/generated" "$out/generated"
```

The independently expected invariants and serial witnesses are checked on every run. Exact receipt comparison omits the separately archived host schedules. The diagram was checked against the projection and model paths. Hosted rendering was not tested.
