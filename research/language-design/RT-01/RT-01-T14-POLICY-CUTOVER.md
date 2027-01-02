# RT-01 T14 policy cutover

This public calibration tests whether a service can activate a replacement pricing package while preserving the decisions made under the prior policy. It combines an exact production Toolchain call with an external SQLite fixture. The active generation is the checkout and pricing pair selected for new reservations. Historical replay uses the original request journal. An order’s policy tag records which generation priced it.

The [public assignment](../../../agent-test-tasks/examples/T14-rolling-policy-change.md) starts from [T13 concurrent reservations](RT-01-T13-CONCURRENT-RESERVATIONS.md) and a [T12 durable image](RT-01-T12-DURABLE-EXPIRY.md). Here the two product rows, historical orders, journal and expiry log use T12’s schema. The initial image is constructed for this experiment. It includes the assignment’s held order and historical rejection, plus a previously expired order and its event. The fixture assumes one database, a serialized migration and a caller-managed pause. The admitted count is staged explicitly to test migration eligibility.

## Mechanism and comparison

Policy 1 offers ordinary buyers 100 cents at gross of at least 1,000 cents. Policy 2 offers 150 cents at gross of at least 1,500 cents. Both take the maximum of the ordinary offer and the member offer of floor(gross/12) capped at 250 cents. The runner publishes the old and new providers and checkouts in one catalog, then imports the four published packages into a fresh catalog. The new checkout’s contract translates the new provider clauses to net price. Production verification records the selected provider implementation and required contract. An old implementation and contract paired with dependency edition 2 fail authoring with `ValidationFailed`.

The fixture activates a new generation by committing the order policy column, a default tag of 1 for old rows and the active pointer together. New orders are written with explicit tag 2. One control commits the pointer in isolation. This checks whether recovery can detect that the logical generation and physical schema disagree. Keeping both package versions available supports rollback before activation and independent comparison. The service fixture selects exactly one of them for fresh work. Repricing historical orders or resetting their deadlines would change the observable history, so a frozen-image comparison checks those two alternatives directly.

```mermaid
flowchart LR
    Old["Policy 1 active"] --> Pause["Pause and check admitted count"]
    Pause --> Drain["Wait until count is zero"]
    Drain --> Stage["Stage tag column and policy 2 pointer"]
    Stage --> Before["Process exits before commit"]
    Before --> Restore["Reopen intact policy 1"]
    Stage --> Commit["Commit both changes"]
    Commit --> Reopen["Reopen complete policy 2"]
    Reopen --> Run["Replay old replies and price new orders"]
    Drain --> Partial["Control commits pointer alone"]
    Partial --> Refuse["Refuse mixed generation"]
```

The diagram is the bounded fixture protocol. Both successful routes reopen the database independently. The old route can resume policy 1, while the new route can run the public expiry and reservation sequence. A restarted successful migration checks its already-active state and leaves the observed image intact.

## Findings

| Observation | Result |
| --- | --- |
| Direct price checks | 640,016 native comparisons agree with an independent integer oracle. The workload is 40,001 gross values and two membership flags for each of two providers, two optimization settings and two catalogs. |
| Checkout call checks | All 32 native forwarding calls match. Four concrete inputs cover old and new threshold and member behavior in each edition, optimization setting and catalog. |
| Migration attempts while admitted count is nonzero | All eight fixture executions first refuse migration with `drain-required`. |
| Exit before the commit | Both catalogs recover a paused policy 1 with the original schema and frozen image. Policy 1 can resume at 1,112 cents for the original basket. |
| Exit after the commit and ordinary completion | Both recover a paused policy 2 with historical policy tags. Repeating the migration leaves the image unchanged. |
| Pointer-only control | Both catalogs observe a mixed generation and refuse to resume. |
| Historical mutation controls | A changed old quote and a reset old deadline each differ from the frozen image under every migration mode. The runner rolls back each deliberate change. |

The resumed service retrieves the original `Held(1112)` and shortage responses from the journal. At tick 2 the new hold of two units of A costs 1,212 cents and receives deadline 7. At tick 6 only the old hold expires, with deadline 6 and quote 1,112 cents still visible. Its event follows the preserved older event in sequence order. The subsequent six-unit order for B costs 1,350 cents. The final snapshot includes both new order tags and the unmodified tags on both historical orders. The receipt retains the actual stock, journal, event and order observations for the two successful recovery routes.

This establishes bounded consistency across versioned native pricing and one host transaction design. The verifier’s recorded call covers the scalar pricing and checkout binding. The SQLite migration and lifecycle are Python and SQL fixture behavior. Coverage is limited to the selected frozen image, controlled process exits, two checkout versions and this schema. The pause has logical boundaries at drain and activation. Wall-clock pause duration, actual T13 concurrent draining, filesystem power failure, clustered deployment, general migration verification and sealed agent trials remain open.

## Reproduction

Use Toolchain revision `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`, Boogie 3.5.5, Z3 4.13.3-1, .NET 8.0.419, Rust 1.85.1, CPython 3.12.14 and SQLite 3.53.1 on Linux x86-64. Provide the built research server and its verifier environment as described in [T05–T06](RT-01-T05-T06-PROVIDER-REPLAY.md#reproduce). The [runner](T14-POLICY-CUTOVER-01/run.py) records the exact server and [migration worker](T14-POLICY-CUTOVER-01/migrate.py) digests, source files, binding identities and outcomes in its [receipt](T14-POLICY-CUTOVER-01/evidence.json).

```sh
fixture=research/language-design/RT-01/T14-POLICY-CUTOVER-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER_RESEARCH" \
  --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

Each retained output stream ([policy 1](T14-POLICY-CUTOVER-01/generated/policy-1.words.gz), [policy 2](T14-POLICY-CUTOVER-01/generated/policy-2.words.gz)) holds 80,002 signed big-endian 64-bit rebates in increasing gross order with nonmember before member. Native comparisons cover the complete declared pricing domain in these configurations. The table reports finite outcomes and denominators, so no statistical chart is needed. The diagram was checked against the runner and worker branches. Hosted rendering was not tested.
