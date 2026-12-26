# Synchronous read_exact with a concrete memory reader

Starting from 62138aad2ccb216be33b45b3b79f3aea35475066, the
[ordinary MCP run](implementation-080-read-exact.json) publishes a
separate source-only stdlib with two implementations. It verifies the
[ADR-060](../adr/060-stdlib-io-sync-files.md) loop for an exclusive
MemoryReader. The [prior Linux selection](implementation-080-stdlib.md)
still covers 41 of 42 historical names. These packages have different
receiver types and cannot be combined by name.

## Source and proof boundary

The runner takes the historical f6b04326 loop, retains its rule-free
function contract, changes the nominal receiver, uses the active
TransferError, and spells the size conversion USize. Its reader exposes
the exact read_writes_prefix(dst) rule e32822e5. Both functions have
ordinary x86-64 Linux bindings in the internal publication. No File
handle, kernel call, foreign import or native export participates.
The active loop wire form is distinct from the historical comparison
and from the File candidate. The closed parser checks the exclusive
suffix, typed count, match order, retry, record construction and final
Ok unit. The related write_all loop keeps its own writer and contract.
The two loops share the arithmetic induction checker.

The concrete stream supplies one repeated byte per successful call.
Five scalar fields describe remaining length, the point of a one-shot
interruption, the access failure point, and two possible source bytes.
The selected implementation fixes which byte it reads. An empty request
returns EmptyRequest. With no remaining input the reader returns Eof.
Interruption clears its trigger without progress. InvalidAccess returns
before a store. The only store writes index zero of a nonempty exclusive
suffix and the reader returns Bytes(1). The source cannot store a
reference, call an unknown function, spawn, cancel or suspend. Neither
the scalar record nor the nominal result carries a loan. This proves
release by construction under the language's exclusive borrow rules.

The server derives a versioned call obligation from the local provider,
source body, contracts, and ordered transitions. Named text and the
canonical AST must agree. The solver adapter checks a counterexample
query for the provider and another for the loop. At an arbitrary index
below the cumulative count, current bytes equal the history of successful
reads. The base prefix is empty. The step records exactly one byte on
progress, preserves earlier bytes on every branch, retries interruption,
returns the current count with UnexpectedEof or InvalidAccess, and
finishes only at the requested length. No termination claim is made.
The proof depends on the closed projections, condition generator,
ordinary sequence solver and exact cache checks. Six linear certificates
are reconstructed and checked on each request. The runner independently
checks their sums. The array and control-flow results are solver verdicts.
The durable certificate replay counter remains zero.

## Controls and recovery

The two source queries miss on first verification and hit on the warm
request. Cold File and SQLite daemons import an independent Git checkout
and each solve both again. Copying the cache into a fresh authoring
session hits twice for unchanged source. Selecting the other byte
changes the reader, loop, call obligation and publication. Both queries
miss despite equivalent universally quantified byte conditions.
Corrupting both verdicts also forces two checks. Swapping the obligation
table between publications fails recovery. Rebinding the reader alone
fails without advancing the workspace.

The runner rejects ten source mutations and a wrong nominal result.
The server tests find countermodels for eight altered transitions and
require the exact provider's verified body even on a loop cache hit.
A bounded Rust harness uses the two stored texts with matching nominal
names and checks both direct-call pins. It compares 3,136 cases per
reader against a closed-form oracle for count, failure, untouched
bytes, interruption state and remaining input. This observation does
not establish native compilation. Ordinary native builds of this
new source profile explicitly refuse.

The previous 44-row stdlib recovered with 42 unchanged Linux selections
and identical O0 build inputs. Its actual reader passes the typed loop
projection and fails the [foreign provider gate](implementation-073-075-linux-transfer-review.md#open-read_exact-prefix-frame-on-returning-errors).
The successful prefix rule alone cannot establish write confinement
to the suffix on all returns, release of access before return, or
absence of interference between calls. No Linux read_exact publication,
foreign authority or hardware approval was added. Runtime sources
and the launcher's and portable libm's selections were unchanged.
The full cold matrix, U147 and Darwin execution remain open.

## Reproduction

Build the unified-conformance server and supply the prior stdlib
runner's catalog directory and a fresh output path.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -Bu tools/bootstrap/check_memory_read_exact.py "$server" "$work" --linux-catalog "$catalog"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance \
  --lib -- memory_read write_all:: structural_result::
```
