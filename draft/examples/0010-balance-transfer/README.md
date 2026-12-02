# 0010 — Balance Transfer (structure edition)

This SPG v11 package implements [Task 0010](../../../examples/0010-balance-transfer.md)
on the structure edition (`1.5.8.0.0`) with real `Account` values: the
transfer state lives in two owned `balance_transfer.Account` values under a
verified state contract, the balances move through explicit-receiver
operations, and the published candidate is written back through a verified
mutator. The user-visible behavior of the task is unchanged: the artifact
still reports `committed`/`insufficient funds`/`balance overflow` lines and
exit statuses for every scenario of the task.

## Build and run

Start the [MCP server](../../docs/bootstrap.md#build-and-run-native-examples)
on Linux x86-64. The package depends on the structure-edition builtin subset
[`draft/packages/builtin-classes`](../../packages/builtin-classes/README.md)
(`builtin` version `0.4.0`); import that package first, then import this
directory. Pass the second import's `snapshot_id` and the target
`linux-x86_64` to `build_package`. Run its returned artifact.

```console
$ /path/to/artifact 100 50 30
committed 70 80 1
$ /path/to/artifact 20 50 30
insufficient funds 20 50 0
```

## State and checks

The account state lives in `balance_transfer.Account { balance: U64 }` under
a structure contract whose invariant (`self.balance >= 0`, observed at the
operation exit) the Boogie/Z3 state contour proves for the construction, the
reader, the evaluator, the reconciliation check, and the publishing mutator.
The arithmetic model (classification, the guarded debit and credit, the
candidate reconciliation, and conservation over mathematical integers) stays
in the scalar contour: four total helpers (`classify`, `apply`, `step`,
`reconcile`) carry formally proven contracts. The executable path enforces
the same discipline at runtime through the `Account` operations
(`balance`, `evaluate`, `check_transfer`, `publish`), and the process cases
replay every task scenario against the built artifact.

```mermaid
flowchart LR
    A["Parse and validate arguments"] --> S["Construct two Account values"]
    S --> C["classify: sufficient funds and no overflow?"]
    C -->|refusal| R["Report the initial balances"]
    C -->|admitted| P["Compute candidate balances"]
    P --> Q["check_transfer: reconcile candidates with the journal entry"]
    Q -->|inconsistent| E["Report an internal consistency error"]
    Q -->|reconciled| B["publish both accounts"]
    B --> F["Report both balances and the journal entry"]
```

| Requirements | Implementation |
| --- | --- |
| R-0010-01 | Parse exactly three ASCII decimal arguments with guarded accumulation and require a positive amount. |
| R-0010-02 and R-0010-03 | The candidate balances come from the guarded arithmetic model; `Account.check_transfer` reconciles each candidate with its initial value and the journal entry before `Account.publish` writes them. |
| R-0010-04 | A refusal publishes nothing; the accounts keep their initial balances, and the report reads them back through `Account.balance`. Insufficient funds is classified before destination overflow. |
| R-0010-05 | Report the published state via `builtin.write` and propagate a report write failure as status 2. |

The [formal contracts](contract_rules.json) cover the classification, the
refusal and committed outcomes with per-account conservation over
mathematical integers, the candidate reconciliation, and the structure
invariant; [verification runs](verification_runs.json) record the discharged
obligations, and [process cases](contract_rules.json) replay the task
scenarios, including a combined balance above the unsigned range and a report
write failure. Process cases run through `verify_workspace` with
`run_process_cases: true`. [Verify the workspace](../../docs/server.md#verify-executable-contracts)

## Structure-edition notes

- The package name must be an identifier for the associated-operation
  convention (`balance_transfer.Account.balance`), so the package directory
  (`0010-balance-transfer`) and the package name (`balance_transfer`)
  intentionally differ; the example task identity lives in the directory.
- The program is an SPG v11 package: [structures.json](structures.json)
  carries the `Account` declaration, [structures' state
  contract](contract_rules.json) its invariant, and
  [verification_runs.json](verification_runs.json) the committed proof cache
  that a fresh import reuses without re-running the verifier.
- The managed journal and publication-failure fixture of the C07 gate
  (`draft/build/server/tests/mcp_e2e.py`, `check_managed_regions`) covers the
  atomic all-or-nothing variant of this scenario with bounded balances; this
  package keeps the task's full unsigned 64-bit range, which the managed
  fixture's bounded domain deliberately does not.
