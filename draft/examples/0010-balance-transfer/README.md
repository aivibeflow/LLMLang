# 0010 — Balance Transfer

This SPG v9 package implements [Task 0010](../../../examples/0010-balance-transfer.md).
The program body is stored as `canonicalBody` in [functions.json](functions.json).
The package exports `main(args: LaunchArgs) -> ExitStatus` and pins
`builtin` version `0.3.5` for writing the report and diagnostics.
It uses `stdlib` version `0.6.4` for input validation and option handling.

## Build and run

Start the [MCP server](../../docs/bootstrap.md#build-and-run-native-examples)
on Linux x86-64. Call `import_package` with `draft/packages/builtin`,
`draft/packages/stdlib-0.6.3`, and `draft/examples/0010-balance-transfer` in
that order. Pass the example import's
`snapshot_id` and the target `linux-x86_64` to `build_package`. Run its
returned artifact.

```console
$ /path/to/artifact 100 50 30
committed 70 80 1
$ /path/to/artifact 20 50 30
insufficient funds 20 50 0
```

## State and checks

The initial state contains both input balances and an empty journal. The
program computes a candidate debit, credit, and journal entry. Before
selecting the candidate state, it reconciles both balance changes against
the entry and checks that the recorded debit equals the recorded credit.
This establishes conservation without adding the two balances in machine
arithmetic. Each refusal reports the initial state.

```mermaid
flowchart LR
    A["Initial balances and empty journal"] --> P["Prepare both balance changes"]
    P -->|Funds or range check fails| R["Report the initial state"]
    P -->|Both checks pass| C["Reconcile balances and journal entry"]
    C -->|Checks pass| F["Report both balances and one journal entry"]
    C -->|Check fails| E["Report an internal consistency error"]
```

| Requirements | Implementation |
| --- | --- |
| R-0010-01 | Parse exactly three ASCII decimal arguments with checked accumulation and require a positive amount. |
| R-0010-02 and R-0010-03 | Prepare both balances and the journal entry, then reconcile the debit and credit before selecting the new state. |
| R-0010-04 | Return the initial state on failed subtraction or addition, in that order. |
| R-0010-05 | Report the selected state via `builtin.write` and propagate a report write failure as status 2. |

The [formal contracts](contract_rules.json) cover the resulting balances,
the journal reconciliation, conservation over mathematical integers, and
the refusal conditions in their specified priority order. The main
entry calls a total helper that formally proves the positive-amount
precondition before calling the balance update. The entry point's input
validation rejects zero before considering a transfer.
Process cases check the published state and report bytes for the task
scenarios, including a combined balance above the unsigned range and
a report write failure. [Verify the workspace](../../docs/server.md#verify-executable-contracts)
