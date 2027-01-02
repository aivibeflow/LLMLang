# RT-01 T39 consensus reconfiguration

[T39](../../../agent-test-tasks/examples/T39-consensus-reconfiguration.md) changes membership from ABC to BCD while choosing one command for slot 2. The slot-1 prefix stays fixed. Each prepare and accept phase needs two distinct old members and two distinct new members. B and C alone satisfy both. A and B satisfy only the old majority. A chosen value is defined by historical acceptances, even when the learner has yet to receive a certificate.

The production Toolchain verifies a joint-quorum predicate and a ballot gate that requires an installed prefix and ballot at least the current promise. The generator projects their exact Contract IR into TLA+ guards. A separate state template records durable prepares, receipt of first promise responses, an immutable value chosen by each proposer, durable acceptances at both ballots and a learner result. Durable prepares and their eventual receipt are distinct actions. D remains unable to prepare or accept until it installs the fixed prefix.

For this two-ballot slice, a site that has made a ballot-2 promise cannot add any later ballot-1 acceptance. Before the ballot-2 proposer freezes its value, ballot 2 has no acceptances. Thus, at that freeze, membership in the original durable acceptance set at each first promise respondent determines whether that response reports X. This projection preserves the highest accepted value available at this stage. The learner step abstracts collecting a certificate as choosing from the historical acceptance set when it contains a joint quorum.

```mermaid
flowchart LR
    D["D installs the original slot-1 prefix"] --> P["Durable local promises"]
    P --> R["First promise responses form a joint quorum"]
    R --> F["Freeze highest accepted value or proposer's candidate"]
    F --> A["Persist ballot-specific acceptances"]
    A --> Q["Joint historical acceptance quorum chooses the value"]
    Q --> L["Learner receives a certificate and installs BCD"]
```

The diagram separates historical choice from installation. The independent enumerator reconstructs complete eligibility and successors for separate and racing ballots. The SQLite fixture records actual site promises and historical votes and passes received certificates to a separate learner.

## Findings

Each ballot alone yields 386 reachable states and 1,065 distinct transitions, with all states and labeled edges matching the independent reference. With both ballots enabled, TLC and the independent reference match all 107,920 states and 367,658 distinct transitions. The raw graph contains 443,114 edge rows. The quorum and certificate gates preserve one chosen value under all modeled interleavings.

The mutation that ignores accepted values at ballot 2 produces two different chosen values in the actual TLC witness. The reduced progress model starts either without prior acceptances or with a previous ballot-1 certificate. It allows the reliable suffix involving B, C, the ballot-2 proposer and learner. With weak fairness of their prepare, response, acceptance and learner steps, it reaches installation in the 26-state model. Removing promise delivery fairness produces a stuttering witness where both required members have promised and the proposer has not frozen a value.

Both native optimization settings compare all 16 subsets against an independent overlapping-majority predicate. In the durable fixture, D refuses both phases while missing slot 1 and rejects a mismatched prefix. B and C durably accept X at ballot 1. When A, C and D provide the next joint quorum, the higher ballot selects X. Fresh SQLite readers preserve earlier votes after later promises. The learner ignores a duplicated single-site response, installs from ballot 2, and accepts the delayed ballot-1 certificate for the same command without changing the result. The fixture also refuses an attempted different value at an already accepted ballot.

The finite state model abstracts certificate collection as availability of a joint historical quorum. It does not enumerate partial learner reply queues or all reply-overtaking histories of a general Paxos implementation. The reliable suffix covers only the stated ready pair and one slot. General SPG state-update translation, a distributed deployment and sealed agent trials remain open.

## Reproduction

Use Linux x86-64, CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1` with the [pinned verifier environment](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). TLC uses one worker, seed 5503 and fingerprint polynomial 0. The [runner](T39-CONSENSUS-RECONFIGURATION-01/run.py) retains exact Contract IR, sources, graph counts, native masks, durable observations and TLC witnesses in the [receipt](T39-CONSENSUS-RECONFIGURATION-01/evidence.json). The [generated model and configurations](T39-CONSENSUS-RECONFIGURATION-01/generated/) remain directly runnable.

```sh
fixture=research/language-design/RT-01/T39-CONSENSUS-RECONFIGURATION-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The diagram was checked against the finite transitions and durable fixture paths. Hosted rendering was not tested.
