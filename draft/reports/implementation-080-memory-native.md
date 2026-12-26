# Native execution of the closed MemoryReader publication

From 9eddec32fdaa06dd6554bfdc50e958ff1d646a72, the
[ordinary MCP runner](../../tools/bootstrap/check_memory_read_exact.py)
reproduced the [source publication](implementation-080-read-exact.md)
and built both functions with the production Linux x86-64 backend.
The [receipts](implementation-080-memory-native.json) record package
fcfcbf07, reader 7f8218ba, loop dfbe5939 and edge 823f46ca in full.
The publication has no imports. Native verification remains unchecked.

## Build boundary

Build replays the stored named text against its canonical body, signature,
contract, selected local reader and exact call obligation. The structural
Result path carries the call into dependency traversal and keeps the
original obligation context. The implementation translates the validated
length intrinsic, lossless USize and U64 casts and pinned call. The rest
of the persisted block supplies control flow, stores, retry and returns.
Rust receives exclusive references to the scalar record and mutable byte
slice. Only the unfilled suffix is reborrowed. No raw pointer or foreign
call participates. Both transfer loops use the same exact TransferError
layout and induction arithmetic. File write_all retains its separately
checked writer, cleanup and native failure channel.

The backend requires the verified reader and induction reports even on
warm builds. It reconstructs the provider rule, queries, plan, edge and
six arithmetic certificates. The closed parser and source proof still
limit admissible forms. The lowering and Rust compiler remain trusted
for this execution experiment.

## Checks

Each store imported the committed Git snapshot into two fresh sessions.
An O0 build before explicit verification populated two proof entries.
In the other session verification started two direct solver checks,
then O0 and O3 builds each replayed their exact build inputs. File and
SQLite agreed on build inputs at each optimization level. Generated
source was identical across the four builds. Library and executable
hashes differed across stores and are recorded separately.

The oracle links the emitted library and calls its exported symbols.
For each export it checks 3,136 small cases and 54 boundary cases.
These exercise empty buffers, EOF, one-shot interruption, coincident
failure, partial counts, untouched bytes, lengths through 65,537 and
remaining input through U64 maximum. The four builds and an alternate
O0 reader produced 31,900 successful call comparisons.

Warm verification hit both verdicts with zero solver starts. Unchanged
reauthoring reused both. Switching the byte field changed both
implementations, the edge and publication. Even with identical SMT
query digests the new plan needed two checks. Damaged verdicts also
forced two checks. Swapping obligations failed import. Warm builds
refused stale versions, a replaced provider binding, wrong optimization
inputs and an unbound i686 target. The focused report test mutates
actual cached evidence and checks duplicate and mismatched proofs.

## Other selections

The separate Linux stdlib fda3e677 retained its 42 selected bindings
covering 41 of 42 historical names and identical O0 inputs. Linux
File read_exact still lacks all-return suffix confinement, loan release
and isolation evidence. No external authority was granted.

The [composed recovery](implementation-080-stdlib.md) was repeated with
the same numbers and framing inputs and fresh consumers, stdio and
launcher receipts. SQLite restored 271 implementations and 262
selected bindings in 13 packages including its own 25-row stdlib.
Versions, imports, exports, selections and build inputs matched the
previous run. Only verification obligations, run histories and their
indices changed for libc, bootstrap_scalar_stdio and 0001-hello-world.
The launcher frame receipt changed. Its generated Rust and helper
receipt matched. Checks included 41 framing cases and 12,223 F80 cases.

The separate instruction replay returned UNKNOWN during consumer
verification under concurrent load. The isolated replay with identical
limits passed. It exercised 65,536 EXTRQ control pairs and recomputed
21 boundary hashes for 13 providers. Approval remains pending with
no linked receipt. U147, the final matrix and Darwin execution remain open.

## Reproduction

Use a unified-conformance server, the Linux stdlib catalog from the
[stdlib run](implementation-080-stdlib.md) and a fresh absolute work path.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -Bu tools/bootstrap/check_memory_read_exact.py "$server" "$work" --linux-catalog "$catalog"
export LLMLANG_MEMORY_ARCHIVE="$work/snapshot/checkout/stdlib"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance \
  --lib -- --ignored reject_stale_native_stream_proofs
```
