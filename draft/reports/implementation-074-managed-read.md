# Scoped observations on logical 0010 records

From `0c850e61e467ad54619c5a6bd2a4bd68a7ef9360`, unified 2.5.8.1.1 only.
The isolated [MCP fixture](../build/server/tests/unified_managed_read.py)
uses the maintained Account, Journal and Ledger declarations and the seven
runtime domain rules in [managed.py](../examples/0010-balance-transfer/managed.py).
The CLI, historical exact-layout implementation and catalog stay unchanged.

## Scope and evidence

[ADR-054](../adr/054-structure-operations-and-object-behavior.md) admits a direct
synchronous projection of one runtime handle. A shared handle permits a mapped
U64, I64 or Boolean leaf, or a complete independent copyable scalar snapshot
in declaration order. An owned handle permits one scalar read through a
scoped shared borrow. Its local owner drops on return. The named tree
preserves binder spelling in text and fixes the exact handle type, result
and ordered physical paths in the semantic body. Graph edges include the
domain and logical records. Both body checking and lowering replay the
provider, mapping and callback and require selected Linux x86-64 SysV v1
host-order layouts. Each embedding is checked against its selected child
layout before sharing the visited declaration. A parent, resource, cleanup,
variant or attached contract remains outside this projection.

The report rebuilds `managed_observations` from the current package. Each
CHECKED row binds signature, implementation, empty contract, domain, role
mapping, mode, paths, target and selected declaration/type/layout triples.
Its context hash covers compact sorted JSON of an array containing
`llmlang-scoped-read/v1` and the row without that hash. All seven functions
remain in `no_behavioral_obligations`. No solver certificate or runtime
publication guarantee follows. A same-type sibling read can be valid with
an empty contract. Changing that path changes the implementation and context.

File and SQLite each applied, verified, committed, restored from a clean
Git checkout, rechecked and reauthored seven functions. Five shared reads
observe the two balances, entries, debit and credit separately. One owned
read observes the source balance. A single shared callback copies all five
fields. Five separate reads have no joint snapshot guarantee.

* Package `881f8bae0047a23aae9c86d22a7d9c85db37521217924ca8033cc640f151d557`
* Runtime domain `041369a6fc2515e28c103b8f9489f8ed62f4f45249874e27c14040a0fd0b4779`
* SHA-256 of the sorted compact implementation-to-observation map
  `ddf80e59be1105a77a3f526d3f89c7db41c5df7cebf54f1192b843b05e9de3cf`

Each store refuses 17 malformed bodies/signatures, a nonempty provider
promise, a non-host nested layout, a stale selection precondition and
withdrawal of the selected nested account. A valid same-type path change
gets fresh evidence. Boolean replay and forged identities are covered by
the library test. Linux x86-64 O0/O3 ordinary builds run on both stores.
Because handles have no C ABI, a forwarding rustc wrapper copies the
generated translation unit and invokes the original compiler unchanged.
A private test appended to the copy supplies admission and update checks
for the example and exercises the generated functions during staging,
after a bad credit and after acceptance. Separate compile controls reject
a swapped mapping brand and use after move. All native observations are
unchecked. The harness constructs the handle internally.

## Remaining boundaries

The [guarded proof](implementation-074-managed-status.md) requires explicit
I64 leaves, an I64 request, guarded arithmetic and successful publication
throughout the accepted range. The [U64 constructor proof](implementation-074-managed-receipt.md)
covers guarded arithmetic and visible receipt values independently. It
does not authorize a U64 static region update. The original runtime edit
can intentionally fail validation. [ADR-026](../adr/026-structure-contracts-and-invariant-verification.md)
retains the individual transaction-commit checks. No constant success
replacement, public rollback guarantee or atomicity theorem is introduced.
Unified execution of the full local admission, conditional edit, failure
and settlement sequence remains open. No edition, typed-path contract
or ownership policy changes here.

## Focused reproduction

From the repository root with the existing Rust and solver toolchain

```sh
(cd draft/build/library && CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --lib -- named_function_text::managed)
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --features unified-conformance --bin llmlang-server)
server=draft/build/server/target/debug/llmlang-server
python3 -B draft/build/server/tests/unified_managed_read.py "$server"
python3 -B draft/build/server/tests/unified_guarded_region.py "$server"
python3 -B draft/build/server/tests/unified_transfer_receipt.py "$server"
```
