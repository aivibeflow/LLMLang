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
`draft/packages/stdlib/0.9.42`, and `draft/examples/0010-balance-transfer` in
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
managed transaction in edition 2.5.8.1.1. Each transfer starts with two
`Account` values and an empty journal. The domain contract checks the
initial journal on admission and checks the candidate balances and
journal at commit. A successful update publishes both balances and one
reconciled entry. The failure fixture stages the two balance changes and a
mismatched journal credit. The contract refuses publication, so the region
still holds both original balances and an empty journal.

### Build a relocatable exact managed driver

On Linux x86-64, start two local MCP daemons with separate state
directories. The author catalog needs a fresh state for managed package
version `2.0.0`. The build catalog should be fresh so the import and
native proof path can run independently. Configure the server and
solvers as in [Build and connect](../../docs/server.md#build-and-connect).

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

The command publishes verified exact SPG through MCP, imports only the
binary dumps, indices and manifests into the build daemon, verifies the
imported guarded proofs and result type, and links `managed-transfer`
against that snapshot's shared library. A build catalog that cannot verify
the import produces no bundle. The author catalog retains its publication.
It prints the snapshot ID, result type hash and output paths as JSON.
Omit `--optimize` to build at O0. Keep the executable and shared library
together when moving the bundle. This is the supported exact managed
example. The checked-in LLMLang executable remains the v15 baseline.

### Replay the same exact publication

The bundle includes the binary publication under `package/`. Keep the
snapshot ID printed by the original command. To build that publication
in a fresh catalog, use its retained package directory and snapshot ID.

```sh
snapshot_id=$(python3 -c 'import json, sys; print(json.load(sys.stdin)["snapshot_id"])' < "$work/publication.json")
python3 draft/build/server/mcp_client.py tools/list --server "$server" --state-dir "$work/replay" > /dev/null
python3 draft/examples/0010-balance-transfer/build_managed.py \
  --package "$work/driver/package" --snapshot-id "$snapshot_id" \
  --build-state "$work/replay" --output "$work/replayed"
"$work/replayed/managed-transfer" 100 50 30
```

Replay verifies the imported workspace, checks the selected guarded
providers' proof results, and reads the exact C result type from the
imported transfer signature. Both builds retain the same snapshot and
receipt bytes. A separate publish can have a different snapshot ID
because it records its own verification timestamps.

### Author or build the managed package directly

Call `publish(call, exact=True)` with an MCP client method that accepts a tool
name and argument object. This publishes version `2.0.0` in edition
`2.5.9.1.1` with exact Linux x86-64 System V layouts. `publish(call)`
publishes version `1.1.0` in the legacy edition. It returns the committed snapshot metadata and the
exact result structure revision. In a fresh server, import the returned
`package_path` and build that snapshot with target `linux-x86_64` and
`artifact_kind` set to `c_shared`. Compile the [C driver](managed_cli.c)
with the generated header, result revision and shared library. For
example, after setting `header`, `result_revision`, and `artifact` to
those values, run the following command.

```sh
cc -std=c17 -include "$header" \
  -DTRANSFER_RESULT="llmlang_record_${result_revision}" \
  draft/examples/0010-balance-transfer/managed_cli.c "$artifact" -o managed-transfer
./managed-transfer 100 50 30
```

The driver handles input parsing and reporting, including write failures.
The general transfer checks its domain during admission and publication.
The exact variant pins the type and layout in its managed region and
records those pins in static proof evidence.
The [native suite](../../build/server/tests/native_build_e2e.py) uses the
same CLI cases for both entry points and tests the full journal and
rollback through an independently compiled C client. It builds and runs
the managed variant with optimization both disabled and enabled.

The same package also exports `llmlang_c_managed_transfer_guarded` with
C signature `bool llmlang_c_managed_transfer_guarded(int64_t amount)`.
It starts each call with signed balances of 100 and 50 and an empty journal.
Amounts from 1 through 100 enter the transaction. The function returns
`true` on commit and `false` when the guard or transaction refuses it.
The server proves admission, both checked balance operations and publication
for the whole accepted interval before commit. Admission and publication
also check the contracts at runtime. In v16, a separate function contract
requires the boolean result to match the amount guard. Its proof depends
on admission, arithmetic and publication under the pinned domain and layout.
A contract that excludes amount 100 fails with that amount as a witness.

The native suite imports the exact committed snapshot into a fresh server
using its binary SPG dumps, indices and manifests. The CLI and C probe run
from that import. The suite opens a workspace and checks the exact static
domain, Account and journal role pins, and proof phases. Rebinding the
guarded export to a candidate with a zero journal credit preserves its
public contract but fails verification and commit with a staged ledger
witness. The original package and the binary-only copy remain byte-identical
to their respective inputs.
A C client built against the generated header calls the guarded export for
every allowed amount and rejects zero, 101 and both signed extremes at O0
and O3. A separately authored candidate with a staged zero journal credit
fails verification and commit. The proof reports the input and staged ledger
that violate the journal rules.

`llmlang_c_managed_transfer_symbolic(int64_t source, int64_t destination,
int64_t amount)` applies the same verified transfer to caller-provided
balances and returns a C `bool`. Its guards require a source of at least
100, a destination between zero and `INT64_MAX - 100`, and an amount
from 1 through 100. The proof covers all combinations admitted by those
guards. The C client exercises their boundaries and the largest
representable credit. For a wrong journal credit, the server rejects
commit and reports the concrete input, initial state and staged state.

### Transporting record declarations to v16

Run the transport check with servers that support the v15 and v16 package
profiles, respectively.

```sh
python3 -B draft/build/server/tests/managed_layout_migration.py "$v15_server" "$v16_server"
```

The check publishes and imports the original transfer package through MCP,
reads its seven declared records, and publishes equivalent v16 declarations
with host-order System V layouts and exact nested layout pins. A fresh MCP
import must preserve field order, scalar signedness, and each nested
declaration and layout. An independent C compiler measures size, alignment,
stride, offsets, and padding for the v15 declarations. The check compares
those measurements with the imported v16 layout descriptors and refuses a
ledger that pins a journal layout as its source account. The same native
suite publishes and executes both editions through the authoring fixture.
For v16 it also verifies the effect of replacing only the runtime domain
with one that caps the destination balance. The independent C caller
observes rollback above the cap and publication at the cap.
