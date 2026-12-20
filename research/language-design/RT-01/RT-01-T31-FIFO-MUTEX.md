# RT-01 T31 FIFO mutex

[T31](../../../agent-test-tasks/examples/T31-fifo-mutex.md) requires a FIFO queue, exact owner generations and completion under explicit fairness. Each of three clients can issue up to two tokens. A token identifies its client and round. A claim is enabled only when the mutex is free and that client is at the queue head. A release requires an exact token presented by its owning client.

The production Toolchain verifies and publishes three scalar guards for request, claim and release. The generator reads each exact integer Contract IR result-zero implication, removes the result literal and emits the same eligibility predicate in TLA+. A fixed typed state template defines the queue, owner, request counts, issued order and retired tokens. Its state updates are authored separately from the verified guard contracts. The independent enumerator starts at an empty mutex, explores every legal transition and computes each full successor. The runner compares actual TLC states and labeled edges, including the complete FIFO evidence from issue order.

```mermaid
flowchart LR
    S["Verified SPG scalar guards"] --> G["Generate exact TLA eligibility predicates"]
    G --> T["Combine with the finite queue and ownership updates"]
    T --> C["TLC safety and fair progress"]
    O["Independent FIFO successor enumerator"] --> E["Compare concrete states and labeled edges"]
    C --> E
    S --> N["Compare compiled guard decisions and host mutex trace"]
```

The diagram separates contract-to-guard projection, finite state-model checks and a native host trace. The TLA state changes are successful operations. Failed calls correspond to no change in that model. The finite guard matrix and host observation preserve selected failure replies separately.

## Findings

TLC matches all 1,423 reachable states and 2,034 labeled edges, consisting of 882 requests, 576 claims and 576 releases. Safety passes without fairness. Eventual release of every issued token passes with weak fairness for each client's continuously enabled claim and valid release. Requests remain optional. A bypass that permits a later waiter to claim violates the FIFO invariant. Removing release fairness yields an actual stuttering witness with an owner present. At that state every retained claim action is disabled, so the witness respects the remaining fairness clauses.

The native guard matrix checks 598 valid input tuples at each optimization, including presented generations that cannot match the current release right. A separate Python-lock host fixture runs two concurrent claim calls through the actual native guards. Their invocation intervals overlap, A receives its head token and B returns Wait. Both serial orders explain the observed calls. Another client cannot present A's token, A's second request queues after B, and its first token cannot release its second ownership. O0 and O3 agree on these observations.

These results support the declared bounded state model, the generated scalar eligibility predicates and the separate host trace. The full state update template is manually authored. A general typed-SPG transition translator, refinement of an actual LLMLang concurrent mutex and fairness of a native scheduler remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with Boogie 3.5.5, Z3 4.13.3-1 and Rust 1.85.1 as in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC runs with one worker, seed 5503 and fingerprint polynomial 0. The [runner](T31-FIFO-MUTEX-01/run.py) retains the production Contract IR, exact binding identities, model digests, native calls and normalized TLC witnesses in the [receipt](T31-FIFO-MUTEX-01/evidence.json). The [generated model and four configurations](T31-FIFO-MUTEX-01/generated/) can also be passed directly to TLC.

```sh
fixture=research/language-design/RT-01/T31-FIFO-MUTEX-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the projection, model comparison and host paths. Hosted rendering was not tested.
