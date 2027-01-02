# RT-01 T28 historical migration

[T28](../../../agent-test-tasks/examples/T28-historical-migration.md) converts a frozen store with mixed historical policies from a single net field to gross and applied rebate. Each order keeps its original pricing tag, including orders whose decompositions happen to match. The migration must also preserve the basket, stock, logical clock, deadlines, request replies and event history.

The SQLite candidate starts with one active old generation and an explicit write pause. In one transaction it creates the new order table, visits old rows by ascending order ID and validates each amount using that row's original policy. A valid row retains the same basket, membership, policy, state and deadline with two new numeric fields. A tag or quote error rolls the entire transaction back and returns the first invalid order ID. Only after the last valid row is staged does it change the active-generation pointer. The table and pointer commit together. The candidate's two plan formulas are local. A separate observer uses the exact archived [T14 native price streams](RT-01-T14-POLICY-CUTOVER.md) to calculate the original shares, reopens the database and reconstructs public net amounts from the new fields.

```mermaid
flowchart TD
    A["Old generation A and paused writes"] --> B["Read each order in ascending ID"]
    B --> V["Validate saved net under original policy"]
    V -->|Invalid| X["Roll back and return first invalid ID"]
    V -->|Valid| T["Stage the original fields and gross/rebate"]
    T -->|More rows| B
    T -->|Last row| C["Commit new table and active pointer together"]
    C --> R["Reopen and independently reconstruct history"]
    C --> I["Retry returns Ready from the existing generation"]
```

The diagram describes one transaction, including the order in which invalid data is considered. The worker can exit after any selected staging write, immediately before committing the switch or immediately after committing it. Independent database opens observe the same complete old or new state twice before the runner decides whether to retry.

## Findings

The fixture runs 81 trials. A complete 16-order mixed image uses three reproducible source insertion permutations. Additional trials cover two patterns of invalid rows and the empty store. Exactly 59 trials terminate the worker at staging, immediately before commit, or immediately after commit. All 55 interrupted precommit trials recover the old generation with the original public and unrelated state intact. Each can subsequently activate the complete new generation. All four postcommit interruption trials recover the full new generation. Its idempotent retry keeps the exact observed state.

| Case | Observation |
| --- | --- |
| Valid mixed image | A 606-cent two-unit nonmember order becomes gross 1,212 with rebate 100 under policy 1, and gross 1,212 with rebate 0 under policy 2. Both member decompositions retain rebate 101 and their distinct original tags. |
| Unknown tag at ID 9, wrong stored net at ID 2 | Returns `Invalid(2)` in all three insertion orders and retains A. |
| Only an unknown tag at ID 9 | Returns `Invalid(9)` in all three insertion orders and retains A. |
| Use only the current policy | Rejects the valid lowest legacy order, which the original-policy oracle accepts. |
| Overwrite a tag where both rebates agree | The observer detects the changed tag and wrong decomposition despite unchanged net. |
| Omit a row while flipping the pointer | The observer detects the incomplete generation and changed public history. |
| Rewrite the original reply journal | The observer detects a change to unrelated records despite correct order decomposition. |

After a successful migration of an empty store, a separate host action resumes writes, creates a fresh policy-2 reservation at 1,212 cents and preserves the earlier recorded failure. Interruption results cover this local layout and process-exit model. Durable behavior under device power failure, production type-level migration verification, broader service integration and sealed agent trials remain open.

## Reproduction

Use CPython 3.12.14 and SQLite 3.53.1. No remote service is required to consume the archived T14 native evidence. The [runner](T28-HISTORICAL-MIGRATION-01/run.py) and [migration worker](T28-HISTORICAL-MIGRATION-01/migrate.py) record exact source and stream identities in the [receipt](T28-HISTORICAL-MIGRATION-01/evidence.json). The [gzip JSON Lines stream](T28-HISTORICAL-MIGRATION-01/generated/migration.jsonl.gz) contains each trial's insertion order, old and reopened images, control failures and the fresh-reservation observation.

```sh
fixture=research/language-design/RT-01/T28-HISTORICAL-MIGRATION-01
out=$(mktemp -d)
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" --generated "$out/generated" > "$out/evidence.json"
cmp "$fixture/evidence.json" "$out/evidence.json"
diff -r "$fixture/generated" "$out/generated"
```

The counts describe exact trials at the observed process boundaries. Mermaid source was checked against the worker and observer paths. Hosted rendering was not tested.
