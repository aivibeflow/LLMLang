# RT-01 T51 public organizer-control replay

**Status:** Bounded native and model experiment for [PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption).

The [T51 task](../../../agent-test-tasks/examples/T51-concurrent-bank-ledger.md) uses two clients, each with one requested transfer. A client can read balances and their revision, then attempt to publish. If the revision changed, it must discard its snapshot and retry. A current attempt commits an immutable receipt and advances the revision even when it refuses the transfer. The [joint ledger study](RT-01-T51-JOINT-LEDGER.md) compares the whole two-client graph with a real SQLite adapter and verified native decision code. This replay checks the ten [public organizer rows](../../../agent-test-tasks/secret.md#t51-concurrent-bank-ledger) in persistent sequences of transactions, including historical receipt queries and weakened progress.

Each row starts with a fresh SQLite ledger. Between steps the same ledger persists, and the observer compares balances, revision, pending/ready/done phases, saved views and full receipt history with the pre-existing independent transition model. The scalar native decision is rebuilt and its exact typed source and contract identities are checked against the original fixture. The comparator also checks hand-transcribed public receipts and the schedule-specific retry counts. This design distinguishes revision equality from observational equality of balances, and current projection from immutable history.

```mermaid
flowchart LR
    S["Read current balances and revision"] --> C{"Revision still matches at publish?"}
    C -->|No| T["Discard saved view and retry"]
    C -->|Yes| D["Native decision checks funds before capacity"]
    D --> R["SQLite commits new revision and immutable receipt"]
    R --> Q["Read a receipt using its stored balances"]
    R --> P["TLC selected input checks eventual completion"]
    P --> F["Compare full fairness and fairness without X publish"]
```

The native decision runs on the saved view only after the revision check. The SQLite boundary commits the receipt with the revision. The receipt query and the temporal check independently observe properties of that state machine. The TLC path starts from the named row 10 input and explores the inherited model's transitions.

## Results

The nine completed or interrupted concrete schedules and the row 10 finite prefix produced 47 observed steps. The alternate publication order in row 05 added six more. Both alternatives were replayed as explicit schedules rather than a wall-clock race.

| Row | Observed result |
| --- | --- |
| T51.01 | X records Insufficient at 1 with (2,4). Y posts at 2 with (4,2). Insufficient takes precedence over Full. |
| T51.02 | X's Full receipt leaves balances unchanged at (4,4) but advances the revision from 0 to 1. Y's stale publish retries, then posts at 2 with (5,3). |
| T51.03 | Y posts at 1 with (4,1). X retries and posts at 2 with (1,4) instead of recording its old refusal. |
| T51.04 | Y posts at 1 with (3,2). X retries and records Insufficient at 2. A query for Y still returns its revision-1 receipt. |
| T51.05 | Exactly one retry in each of the two publication orders. The respective first receipts have (1,5) and (5,1), and each history separately ends at (3,3). |
| T51.06 | X records Insufficient at 1 with (0,0). Y retries into pending with no receipt or saved view. |
| T51.07 | Y and then X record Full at revisions 1 and 2. A real SQLite trigger suppressing revision advancement on refusal leaves the first receipt at 1 while the current revision stays 0. |
| T51.08 | X posts at 1 with (0,4) and Y retries. Disabling the stale gate in the fixture instead publishes Y's stale (1,3), which conserves total but disagrees with the serial decision and receipt relation. |
| T51.09 | The ledger ends at (2,2). The stored X receipt returns (1,3) at 1. Executing a substituted SQL query returns the current (2,2) with the old revision, a concrete failure of receipt observation. |
| T51.10 | Y's receipt is Posted at 1 with (2,2). X is ready with that exact snapshot. TLC finds completion under full weak fairness and a stutter at that exact state after removing only X publish fairness. |

For row 10, the two TLC runs each generated 15 states, of which 12 were distinct, with no queued states remaining. The fairness-sensitive counterexample has no additional receipt. The native/SQLite witness and the TLC stutter state agree on all fields. The temporal result is about the inherited finite transition relation under the specified fairness. It does not guarantee scheduling or completion in a deployed runtime.

For LLMLang, the experiment supports using an exact publication rule and immutable receipt projection as distinct proof obligations. A balance-only guard misses a refusal that advances history, and a total-conservation theorem permits both the stale publish and the wrong historical view. The change to query text is tested as a concrete counterexample to the intended observation. This replay does not exercise a production receipt-proof admission API, establish general SQLite concurrency or fault durability, or select any normative language rule. It uses public development cases only.

## Reproduction

Use the [locked Toolchain replay environment](RT-01-T51-JOINT-LEDGER.md#scope-and-reproduction), CPython 3.12.14, SQLite 3.53.1, OpenJDK 21.0.13 and TLC 2.19 from TLA+ 1.7.4. The [runner](T51-ORGANIZER-CONTROLS-01/check.py), [selected TLA+ wrapper](T51-ORGANIZER-CONTROLS-01/Selected.tla) and [machine-readable receipt](T51-ORGANIZER-CONTROLS-01/evidence.json) retain the exact inputs and normalized traces at source pin `a0361d7e65eea50854cb29fe4348a030b884f22c`. The receipt pins the typed subject and tools. It excludes the transient fresh ELF digest, whose build path can vary.

```sh
fixture=research/language-design/RT-01/T51-ORGANIZER-CONTROLS-01
out=$(mktemp -d)
for seed in 37 91; do
    PYTHONHASHSEED="$seed" python3 -B "$fixture/check.py" \
        "$LLMLANG_SERVER_RESEARCH" "$TLC_JAR" > "$out/evidence-$seed.json" || exit
    cmp "$fixture/evidence.json" "$out/evidence-$seed.json" || exit
done
```

Both hash seeds produced byte-identical normalized receipts. The diagram was reviewed against the native and model flows. Hosted rendering was not tested.
