# HISTORY-ROWS-03 · The editor could commit after aggregate refusal

[smt-32-37-integration c3](../../../research-management/registry/stage-2.json)
remains open. **One matched pair passed the registered comparison.**
Both sessions recovered from a selected-domain refusal by submitting an
exact-budget typed preview. In the exhaustion session the recorded preview
also survived a subsequent aggregate refusal. The next operation after reading
that report was an ordinary commit. Both commits rechecked the two current
Boolean certificates without inheriting the preview meter. Both complete
package reports remained **PARTIALLY_VERIFIED**.

## Authority and provenance

The [original inconclusive pair](../HISTORY-ROWS-01/REPORT.md) remains
unchanged. The coordinator confirmed independent feasibility review of
[HISTORY-ROWS-02](../HISTORY-ROWS-02/REPORT.md) at
b4b37fcc577822494853a7b32dfd715f7c3311db. Its direct child
[registration](https://github.com/aivibeflow/LLMLang/commit/b54465855e2799e0f8cc0a8a426393614df03f47)
was committed at 17:05:34 UTC on 2026-12-27. The coordinator then authorized
this exact single pair before [preflight](evidence/preflight.log) at
17:06:34 UTC. The message timestamp was unavailable. The public branch,
clean checkout, tree 6d6638b7ff8a9a1e07e2a352b316457211d7c341, parent,
[manifest](manifest.json), five Git inputs, tools and retained locked
server matched. The [prior build](../HISTORY-ROWS-02/evidence/history02-build.log)
produced server SHA-256
`81691767a375ac35de9872d37927cb39bb4c74a497c014daad919ea66b1dbc4e`.

The [registered commands and flow](protocol.md) ran once from /workspace/history
with BIN=/workspace/history02-build/debug/llmlang-server and
OUT=/workspace/history03-run. The [collector](collect.py) used sequential
fresh loopback daemons with disposable states. No retries, substitutions,
new auxiliary solver, excluded attempts, timeouts or missing units.
[Start](evidence/start.utc) 17:06:37.501309535 and [end](evidence/end.utc)
17:07:14.595624605 UTC give 37.094315070 s of 600 s.
[Exit 0](evidence/status), [empty stderr](evidence/stderr).

## Observed comparison

Numbers below refer to application RPCs within each arm, excluding initialization.
The [raw JSONL](evidence/raw.jsonl.gz) has a header on line 1, control on
lines 2–48, exhaustion on lines 49–100 and a summary on line 101. Each
request and reply is separate. There are also five local outcomes and two
publications. Limits are selected and aggregate valuation rows, respectively.

| Operation | Control | Exhaustion |
| --- | --- | --- |
| Import, edit to 0.9.42-history02, issue and discover, read and inspect | 1–10, two fresh proofs | 1–10, two different fresh proof IDs |
| Typed first at 1/6, read and inspect | 11–14, BooleanReplayLimit | 11–14, BooleanReplayLimit |
| Typed first at 2/6, read and inspect | 15–18, local unsat, six reserved | 15–18, local unsat, six reserved |
| Wire zip at 4/5 | Omitted as designed | 19–20, BooleanHistoryLimit |
| Read previous report | 19, unchanged | 21, unchanged |
| Commit, read, inspect and retain publication | 20–22, committed | 22–24, committed |
| Completed RPCs, sum and maximum of durations | 22/22, 17.351487738 s, 5.561596408 s | 24/24, 18.369101223 s, 5.253554376 s |

The typed client negotiated the schema on every attempt. Each of the three
refusals returned the expected code and no structured evidence. Both selected
refusals preserved the unmetered discovery report. Open workspace views
agreed through the successful metered preview. The aggregate refusal preserved
the complete parsed report including its six-row counter. The refusal itself
exposed no exact reservation total. Neither commit included an intervening
verification or edit after the final report read. Their stored reports agreed
with the respective commit statistics and omitted the meter. Publication paths
and snapshots differed between arms as permitted. No timing inference is
drawn from these sequential calls.

## Offline verification and boundaries

The [post-run audit](audit.py) reads the ordered records without importing the
collector or client. It reuses JSON and hash utilities from the preceding audit.
It derives [exact pins](evidence/audit.json) from each publication, verifies
their run and obligation hashes against the fixed context, recomputes wire
keys and witness bytes, and checks fresh issuance and every subsequent replay.
All four run IDs were distinct and absent from both the imported and prior
published histories. All 46 requests, replies, negotiated limits, client
outcomes, report comparisons and commit checks agreed. This is a separate
calculation by the collecting worker. The earlier independent sign-off covered
feasibility only.

The original 8,064,943 bytes are stored losslessly using gzip -n. The audit
checks the [original checksums](evidence/SHA256SUMS), including raw JSONL SHA-256
`5cf2a4b9e46a4ac1e944ee34858b8ced42dc30aeff81a4d1c2294dfa90e746c0`.
Reproduce just the offline calculation from the repository root.

```sh
D=research/formal-verification/RT-33/HISTORY-ROWS-03
python3 -B "$D/audit.py" | diff -u "$D/evidence/audit.json" -
```

The local typed argument is specified by the frozen driver. Only wire requests
and local results are observable in this transcript. Trust remains in capture,
the host, the fixed context basis and prior interpretation of these wires.
There was no open workspace inspection between aggregate refusal and commit.
The pair cannot establish rollback of hidden caches, exact work on failure,
bounded preview recovery after aggregate exhaustion, or behavior on other
profiles or under concurrency. [Client cancellation](../SEQUENCE-REPLAY-01/REPORT.md)
can occur after preview publication. True in-flight interruption still requires
the [server cancellation contract](protocol.md#cancellation-prerequisite-and-outstanding-c3-scope).
No production change, criterion closure or policy adoption follows.
