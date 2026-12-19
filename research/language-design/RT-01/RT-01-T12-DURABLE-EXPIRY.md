# RT-01 — Public T12 crash recovery for sequenced expiry events

[T12](../../../agent-test-tasks/examples/T12-crash-recovery.md) asks for durable commits of clock, order, stock, journal and event history, with acknowledgement after commit. This fixture feeds exact observations from the [T11 native expiry study](RT-01-T11-EXPIRY-COMPOSITION.md) through a local SQLite adapter and tests actual process exits at defined boundaries. It supplies a public crash-recovery preflight for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

## Method

The selected histories cover a same-key retry as its hold expires, two orders expiring at a common deadline, a conflicting request that must expire orders before replying, and a deadline beyond the allowed input horizon. Each of the 21 command prefixes is reconstructed from the checked T11 graph and independently compared with its archived native observation. The fixture initializes a fresh database with the committed prefix and runs one additional operation in a child process.

The SQLite database uses WAL and `synchronous=FULL`. A transaction stages clock, both stock records, both order records, original journal payloads and replies, and new events with increasing sequence numbers. A second process reads the restored state after the worker exits. Another restart checks that observation again. The fixture then retries the same request, or repeats the same tick for `advance`, and twice reopens the final state. Replay at the already committed tick uses the durable first request and event history. A retry needing fresh effects uses the independently checked T11 transition payload. This arrangement checks the storage adapter and its acknowledgement order separately from computing the domain transition.

```mermaid
flowchart LR
    P["Initialize SQLite from a committed T11 prefix"] --> B["Stage clock, domain records, journal and events"]
    B --> D["Commit SQLite transaction"]
    D --> A["Acknowledge reply and newly appended event sequence"]
    B --> X["Process exit before commit"]
    D --> Y["Process exit before acknowledgement"]
    X --> R["Reopen and check full state"]
    Y --> R
    A --> R
    R --> T["Retry at the same tick and verify two further reads"]
```

The diagram locates the effects visible at each failure boundary. The tests use `os._exit` in their own child process. This exercises ordinary SQLite crash recovery and avoids a graceful database close path. The fixture tests the visibility of the exact committed event list to readers. It makes no claim about delivery to an external subscriber.

## Results

| Stop or control | Cases | Recovered prefix | Original acknowledgement |
| --- | ---: | --- | --- |
| Before starting the transaction | 21 | Prior | None |
| After staging domain rows before journal writes | 21 | Prior | None |
| After staging the complete batch before commit | 21 | Prior | None |
| After commit before acknowledgement | 21 | Includes the operation | None |
| After acknowledgement | 21 | Includes the operation | Present |
| Normal exit | 21 | Includes the operation | Present |

All 126 matrix cases reproduce the exact prefix and the correct retry reply, order state, stocks and event history on the subsequent reads. In the public hold control, the precommit exits leave the order missing and the journal empty. In the postcommit expiry control, the repeated tick retains the already sequenced event and produces no duplicate. The two-order case retains ascending order IDs and monotonically assigned event numbers.

The first fault control acknowledges a hold before committing its batch. The worker exits and the recovered state has neither the hold nor its journal row, exposing an acknowledged missing write. The second control commits the journal separately and exits before publishing stock and order updates. The recovered journal contains the reservation, while stock and orders remain at the earlier state. This hybrid matches neither legitimate prefix. A final-state check of the journal alone would miss that discrepancy.

This is a bounded single-worker runtime check with deterministic process faults. Filesystem and device durability under power loss, multiple simultaneous writers, external delivery, and an end-to-end verified persistence adapter remain open. SQLite and storage behavior are assumptions beyond the observed process recovery. No participant runs or sealed cases were evaluated.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. The [runner](T12-DURABLE-EXPIRY-01/run.py), [worker](T12-DURABLE-EXPIRY-01/ledger.py), [receipt](T12-DURABLE-EXPIRY-01/evidence.json) and [compressed case observations](T12-DURABLE-EXPIRY-01/generated/recovery.json.gz) bind selected T11 traces, SQLite source ID, exact recovered states and fault outcomes. Each archived history records the original request position and committed prefix, observed reply and event history, and the retry outcome. Seeds 37 and 91 produce identical evidence. The diagram was checked against the process and transaction boundaries. Hosted rendering was not exercised.

```sh
fixture=research/language-design/RT-01/T12-DURABLE-EXPIRY-01
out=$(mktemp -d)
PYTHONHASHSEED=91 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```
