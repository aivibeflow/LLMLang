# RT-26 — Cancellation on the poll that consumes a delegated result

**RESUMED-READ-01 · runtime-budget-settlement · c2 and c3 open.**
Executable research on #1098 at 1233bb1dc2c38873df7735e62ec8f39e9300a982.
No decision requested. The [wiring review](../RT-26-MAINTAINED-PROVIDER-WIRING.md)
and [quota review](../EXECUTOR-PRODUCTION-QUOTA-REACHABILITY-01/REPORT.md)
still apply. The three [source inputs](inputs.sha256) also match main
153976c60f209f761da543f3a8b7e3e3760287f9. This uses the maintained
task_run_cancellable_pair_i64 executor with a test-only managed read binding.
No production LLMLang read route was added or tested.

## Which event determines spend?

The [prior pair experiment](../RT-26-MANAGED-MOVABLE-QUOTA-CANCEL.md)
cancelled during a worker wait. Here we also let A resume and request
cancellation in the same poll just before or after consuming its result.
ADR-056 and ADR-057 count API bytes including defined error prefixes.
The diagram isolates the new comparison after B's denial under a five-byte root.

~~~mermaid
sequenceDiagram
    participant W as Delegate
    participant A as A resumed
    participant Q as Executor and read ledger
    W->>Q: Two-byte candidate from four-byte datagram
    alt Cancel before taking receipt
        A->>Q: Request cancellation
        Q-->>A: Acknowledged with three held
        A->>Q: Poll read
        Q-->>A: OffloadUnavailable and discard
    else Take receipt first
        A->>Q: Poll read
        Q-->>A: Two bytes delivered and charged
        A->>Q: Request cancellation and retry invocation
        Q-->>A: Two still charged
    end
~~~

The [original protocol](protocol.md) was pushed at
4b1774394c71d65eb6581b173e7b6c924d4f7f77 and fixture at
feec740159609095b602f9798c5ef1c245be903f. The [first attempt](failed.txt)
passed early and stopped at O0 late, probe.rs:158 unwrap returned
OffloadUnavailable. Remaining arms and O3 were unrun. The original late
prediction was false. The [executor](../../../../draft/src/server/native_local_tasks.rs#L603-L615)
checks cancellation while taking the blocking receipt under the queue lock.
The [adapter](../../../../draft/src/server/mediated_read.rs#L376-L386)
then exits before taking the waiter. Thus the same error seen when
offload cannot start can also follow a completed callback. Replay here
distinguishes Discarded from NeverStarted.

Both saved test logs omit the final blank line from the Rust test runner.

The follow-up protocol and fixture at e62d542a0e9ac2865edc5a5a09f1de17527d754e
were pushed and read back before repeating all arms. [Raw rows](raw.txt)
give one run at O0 and one at O3 per schedule. Both agree. Pairs are
root held/spent logical bytes. All ten B:1 requests for three were
refused at 3/0 and stayed refused on replay. Fresh B:3 delivered three.

| Schedule | Runs | At acknowledgment | After A | Final | A outcome |
|---|---:|---|---|---|---|
| early | 2 | 3/0 | 0/0 | 0/3 | Peer cancels during wait, B:2 denied too |
| late, partial | 4 | 3/0 | 0/0 | 0/3 | Success and error candidates discarded |
| after, after_partial | 4 | 0/2 | 0/2 | 0/5 | Success and error prefixes each charged once |

The delivered cases leave three available before B:3. No arm demonstrates
acknowledgment while held followed by delivery. Keep c2 open. Next test
a supported cancellation-capable migrated read entry with authenticated
terminal identity, including foreign and conflicting terminal attempts.
Require the same balance checks and distinguish cancellation winning
from delivery winning.

## c3 scope and independent check

[Probe](probe.rs) P rows bracket each user future poll in thread CPU ns.
A and B retain their queue and slot completion across polls, checked at
both ends. B cannot bind A. D rows bracket callback work through result
construction. A:1 and B:3 are inferred by serialized entry, gating,
payload and child totals. The callback has no active task and receives
no authenticated task token. The provider and error injection are research
code. The executor, binding checks, quota ledger and Linux calls are live.

| Measure | Recorded coverage across ten follow-up runs | Authority and overshoot |
|---|---|---|
| Logical | 38 bytes across 14 deliveries, zero observed excess over five per pair | Real task and ledger checks under fixture cfg, no deployment guarantee |
| Poll CPU | A 18 polls totaling 1,088,112 ns, B 30 totaling 467,420 ns | Pinned worker only, excludes scheduler and drop cleanup |
| Delegate CPU | A 10 callbacks totaling 1,155,751 ns, B 10 totaling 412,836 ns | Distinct threads from poller, includes instrumentation, no CPU enforcement |
| UDP | 20 four-byte loopback dequeues, 80 payload bytes | Socket access only, no physical traffic bound |
| Virtual and resident | 20 private 8192-byte mappings, two 4096-byte page bits sampled before and after one touch each | Process mapping access only, no RSS, peak or ownership enforcement |

All nonlogical overshoot bounds are unknown. CPU totals describe this
sample only. No timing comparison or uncertainty estimate is warranted.
Next require runtime-issued delegate correlation across migration with
independent dispatch capture and live per-provider lease checks.

[Audit](audit.py) rebuilds charges from prescribed API bytes, checks
child and root counts, poll sequences, nonoverlap per thread, callback
payloads and page masks and rejects nine corruptions. It shares the
probe's event labels and assertions and cannot authenticate fabricated
logs. The table shows exact counts more directly than a timing chart.
Diagram order was checked against traces. Hosted rendering was untested.

## Reproduce

Linux x86-64 6.18.64, rustc 1.85.1, Python 3.12.14, no random seed.
Keep the published fixture commit reachable for the pinned checksum check.
Run from repository root with loopback enabled.

~~~sh
d=research/runtime-and-systems/RT-26/RESUMED-READ-01
python3 -B "$d/audit.py" "$d/raw.txt"
out=$(mktemp)
bash "$d/run.sh" > "$out" && python3 -B "$d/audit.py" "$out"
~~~
