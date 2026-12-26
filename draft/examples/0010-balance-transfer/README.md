# 0010 — Balance Transfer

This SPG package implements [Task 0010](../../../examples/0010-balance-transfer.md)
in LLMLang `2.5.8.1.1`.
The program body is stored as `canonicalBody` in [functions.json](functions.json).
The package exports `main(args: LaunchArgs) -> ExitStatus`. It uses
`stdlib` binding version `0.9.42` for input validation, option handling, and writing
reports and diagnostics through `stdlib::io`.

## Build and run

Start the [MCP server](../../docs/bootstrap.md#build-and-run-native-examples)
on Linux x86-64. Call `import_package` with `draft/packages/builtin`,
`draft/packages/syscalls`, `draft/packages/darwin_io`,
`draft/packages/stdlib`, and `draft/examples/0010-balance-transfer` in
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
| R-0010-05 | Report the selected state through `stdlib::io::stdout()` and `stdlib::io::write_all` and propagate a report write failure as status 2. |

The [formal contracts](contract_rules.json) cover the resulting balances,
the journal reconciliation, conservation over mathematical integers, and
the refusal conditions in their specified priority order. The main
entry calls a total helper that formally proves the positive-amount
precondition before calling the balance update. The entry point's input
validation rejects zero before considering a transfer.
Process cases check the published state and report bytes for the task
scenarios, including a combined balance above the unsigned range and
a report write failure. [Verify the workspace](../../docs/server.md#verify-executable-contracts)

## Managed transaction variant

The [MCP authoring fixture](managed.py) publishes the same transfer as a
managed transaction with logical structure signatures. Each transfer starts with two
`Account` values and an empty journal. The domain contract checks the
initial journal on admission and checks the candidate balances and
journal at commit. A successful update publishes both balances and one
reconciled entry. The failure fixture stages the two balance changes and a
mismatched journal credit. The contract refuses publication, so the region
still holds both original balances and an empty journal.

The [writer checks](../../reports/implementation-074-managed-protocol.md)
bind ten conditional state obligations to the emitted runtime and transfer.
The driver checks this evidence alongside the 24 application queries.
Runtime compatibility remains deferred.

### Build the current Linux x86-64 driver

Use a unified-conformance server and the repository Python environment
with Z3. Use fresh author and build catalogs.

```sh
work=$(mktemp -d)
server=draft/build/server/target/debug/llmlang-server
python3 draft/build/server/mcp_client.py tools/list --server "$server" --state-dir "$work/author" > /dev/null
python3 draft/build/server/mcp_client.py tools/list --server "$server" --state-dir "$work/build" > /dev/null
python3 draft/examples/0010-balance-transfer/build_managed.py \
  --author-state "$work/author" --build-state "$work/build" --output "$work/driver" --optimize \
  > "$work/publication.json"
"$work/driver/managed-transfer" 100 50 30
```

The author checks the exact staged semantic body, the seven domain
predicates and the 26 guarded transaction checks before committing.
The build daemon imports the package into an independent store, repeats
the checks and requests that exact binding version during the build.
Before linking the C driver against the generated header, it compares
the emitted writer protocol, function ABI, selected layouts and all ten
ordered writer checks with the workspace evidence. The server can solve
afresh or reuse matching local runs. The driver excludes local run
identifiers from the comparison and from the portable report. Keep
the executable and shared library together. The output JSON records the
logical result declaration, binding version, implementation identities
and application query digests. The `writer` and `writer_checks` fields
under `evidence` record the conditional protocol and its premises.

### Replay the selected package

Start a fresh build daemon, then run the following command.

```sh
python3 draft/build/server/mcp_client.py tools/list --server "$server" --state-dir "$work/replay" > /dev/null
python3 draft/examples/0010-balance-transfer/build_managed.py \
  --package draft/examples/profiles/managed/managed_balance_transfer \
  --version-hash 9d3e085e8118dee8c4ec24742a10064a5004651f825d89b9cd531a5fa3785c22 \
  --build-state "$work/replay" --output "$work/replayed"
```

The main API reports 2 for zero, 1 for insufficient funds, 3 for
destination overflow, 4 for refusal and 0 for success. The C driver
rejects zero before calling it. The failure injection argument exercises
discard of a private candidate. The five separate reads use a local
handle with no other writers.

The guarded export accepts amounts 1 through 100 with fixed balances
100 and 50. The symbolic export also requires source at least 100 and
destination in 0 through 9223372036854775707. Both use signed I64 inputs.
The [source checks](prove_transfer.py) are application checks conditional
on the runtime. The main API has no public conditional receipt clause.
See the [verification report](../../reports/implementation-074-logical-transfer.md).
