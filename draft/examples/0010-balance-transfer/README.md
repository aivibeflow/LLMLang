# 0010 — Balance Transfer

[Task 0010](../../../examples/0010-balance-transfer.md) transfers an unsigned
amount between two accounts. The [published package](package.pb) owns the
accounts, the journal and the transaction. The [command-line driver](managed_cli.c)
validates its arguments and prints the result returned through the C ABI.

## Behavior and guarantees

| Requirement | Implementation |
| --- | --- |
| R-0010-01 | Accept exactly three unsigned ASCII decimal arguments. Check overflow during parsing and reject a zero amount. |
| R-0010-02 | Stage the debit, credit and one journal entry in a private candidate ledger. |
| R-0010-03 | Check both balance deltas against the journal at commit. The [application proof](prove_transfer.py) checks conservation over mathematical integers even when the sum exceeds U64. |
| R-0010-04 | Check funds before destination capacity. A refused update leaves the initial balances and empty journal intact. |
| R-0010-05 | Print the outcome, final balances and entry count. Invalid input and output failures return status 2. |

The [authoring code](managed.py) binds the state contract to the account
and journal declarations. Setting the transfer API's failure flag stages a
mismatched journal credit. The contract rejects that candidate. The CLI
always supplies false. Its three arguments are the source balance,
destination balance and amount.

The package also exposes two signed contract checks. The guarded check fixes
the balances at 100 and 50 and accepts amounts from 1 through 100. The
symbolic check additionally requires source at least 100 and destination in
0 through 9223372036854775707. The CLI accepts any U64 balance and
requires a positive U64 amount.

## Build on Linux x86-64

Use the repository Python environment with the Z3 bindings, a C17 compiler
and the [server toolchain](../../docs/server.md#build-and-connect).
Run these commands at the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
work=$(mktemp -d)
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/mcp_client.py tools/list --server "$server" --state-dir "$work/build" > /dev/null
python3 -B draft/examples/0010-balance-transfer/build_managed.py \
  --package draft/examples/0010-balance-transfer \
  --version-hash c58deffc1b8c45a0bee24f104fe96ae1e03477a657aac577d10d2783f251662d \
  --build-state "$work/build" --output "$work/driver" --optimize
"$work/driver/0010-balance-transfer" 100 50 30
```

Expected output is `committed 70 80 1`. Keep the executable with its shared
library. To publish from source, start another server with a fresh state
directory and pass that directory with `--author-state` in place of the
package and version arguments. Use a new output directory for each build.

## Verification

[The integration test](../../build/server/tests/unified_managed_transfer.py)
recreates the selection, imports a clean copy and exercises the C ABI and CLI
at O0 and O3. The driver checks 24 application queries and ten ordered
writer checks against the selected layout, emitted protocol and runtime.
For each signed variant it checks three admission rules, two arithmetic
steps and eight publication rules against the selected contract and layout.
The source proof assumes the local region semantics in ADR-054. Native
execution is tested directly and carries no general runtime proof.
