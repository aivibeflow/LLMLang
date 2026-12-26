# 0010 local managed transfer under the current logical model

Base `22171beeb2a0ebe5e28b4ca9c7d4fc758bcfa028`. The December 26 logical
structure decision supersedes the separate edition proposal. The current
[managed selection](../examples/profiles/managed/managed_balance_transfer)
contains three functions, three signatures, three interfaces, three
bindings, three C exports and seven selected structures. The package
has no imports. The prior managed variant was an authoring script.
There was no checked-in live managed selection to delete. Every function
in the new publication is bound. The old binary reader fixtures use
test-only authoring under `build/server/tests/historical`.

| Identity | SHA-256 |
| --- | --- |
| Binding version | `9d3e085e8118dee8c4ec24742a10064a5004651f825d89b9cd531a5fa3785c22` |
| Transfer signature | `b5a3057173c787d893807527568c9b97384b257807d23e1c60b1536c9bbd2bbb` |
| Transfer interface | `da03a7bfbade7243c86004fc1d6fd9791e4dfe3deb231145581299e5fed9ffda` |
| Transfer body | `c0db4cda74450a81d93bc3dae87666c8e4b5eb26974bb580cceb773eb658d45a` |
| Transfer implementation | `5a7bceb10c00bb93bc381f6a18d18b0a6934de989f8157c2c2244d627abc4082` |
| Guarded implementation | `ae49ab54cac5a89590328e6bacfea972f941a7f810992dbc9f0f0042d8980a1e` |
| Symbolic implementation | `bbd9211062385e29cfb937fbcd7be34e98d5fd48f1d67fb931656dc5bda329fa` |
| Runtime domain | `041369a6fc2515e28c103b8f9489f8ed62f4f45249874e27c14040a0fd0b4779` |
| Ledger declaration | `70cabe71962f2b27a8aea9dd78905e20f42c181f0241780d50290c5b3a0c131d` |
| Ledger layout | `b0c8212b2a9eb541c9994b3dea1c826f1fbab54ba178ef0df1da435f03cce920` |
| Receipt declaration | `88ae1ca34df4955b0496da1a9f5f27ea8a85616f38bee9d9290c9a7093cab461` |
| Receipt layout | `5f837af0e24d4fd4477e2c1eab26bab2646873546f87e4f621c55ea6863ffeb6` |
| Original runtime context, superseded by [writer checks](implementation-074-managed-protocol.md) | `138fe5b011b5ec12f57ef9c2ad5a8edc7fbb36ba3a144833d7547864631f15b1` |

## Evidence boundaries

* Ordinary MCP reconstructs the named transaction, checks slots and types,
  distinct role mappings, exact component layouts and the scope of every
  borrow. A single mutable local handle has one exclusive update. No
  operation can export it or install a second writer. Each of the five
  callbacks reads one scalar. Distinct reads of an externally shared
  region would need their own exclusion proof. The System V classifier
  independently resolves the receipt. Its 48-byte result uses a hidden
  pointer in RDI. The arguments follow in RSI, RDX, RCX and R8.
* Both static I64 operations use the existing state verifier, with
  three admission, two arithmetic and eight publication checks each.
  The amount-only function also verifies the public interval promise
  and refinement. Only these static shapes may use the proved guard
  projection. A guarded C export returns a direct Boolean.
* The U64 operation has the original empty function clauses and a runtime
  domain. MCP reports `CHECKED` and compatibility `DEFERRED`. The
  [author](../examples/0010-balance-transfer/managed.py) reads the exact
  staged semantic row before commit and again after clean import. The
  [application proof](../examples/0010-balance-transfer/prove_transfer.py)
  recomputes BodyHash, ImplHash and the selected context. It evaluates the
  actual predicates, role map, assignments in source order, checked
  arithmetic, edit decision, validation, resulting read version and
  each receipt constructor. The bounds cover all three U64 operands
  and either Boolean input. Z3 4.13.3 discharged 24 negated-goal queries,
  including an unconditional check of the refusal constructor even
  though initial admission succeeds on the ready path.
* The proof assumes the ADR-054 local runtime semantics. The runtime in
  `native_region_runtime.rs` copies the before state under a writer
  reservation. Only `Some(true)` followed by successful validation
  populates the lease's accepted slot. Drop publishes that slot or
  keeps the old state and releases the reservation. The runtime source
  digest participates in the checked context. There is no machine proof
  of the Rust implementation, mutex, C compiler or emitted object.
  The application proof runs outside the generic MCP verification cache.
  A direct MCP client bypassing the application author does not acquire
  these business guarantees. The typed path extension of `record_result`
  supports unconditional integer relations. Expressing this receipt
  publicly would require guarded alternatives over Boolean input,
  preflight and the runtime outcome. No such clause was added.

## Reproduction and observations

Build the locked unified-conformance server. Run
`draft/build/server/tests/unified_managed_transfer.py` with its binary.
Each store authors all three operations, verifies, commits, compares
the publication except run history, imports from clean Git, checks
source hashes and graph edges, and replays named text. Ten malformed
source proposals fail before staging. Six stale contexts and a modified
semantic body fail the application check. Seven source variants yield
solver models. For example, doubling destination instead of adding
amount overflows at destination 9223372036854775808 with source and
amount 1. Reading the wrong sibling on discard returns 2 instead of 1
for source 1, destination 2, amount 1 and injection enabled.

The Linux O0 and O3 observations are unchecked. Each build exercises
1,024 complete receipts, 48 symbolic balance calls and four C CLI cases.
The separate [existing CLI](../examples/profiles/linux-x86_64/0010-balance-transfer)
failed cold import with `call obligations disagree with the resolved source`.
Reauthoring with `tools/bootstrap/check_current_balance.py` replaced only
the obligation and run dumps and indices. File and SQLite agreed outside
run history. The original main implementation remains
`c14e4400d7b64da083bd1f2b28bde8608a6694838892513c0029bf691135a2ca`.
Both stores rejected the stale archive and passed 14 process cases at
each optimization level. That executable retains its distinct source
and conditional provider premises. Its entry does not call the managed
shared library.
