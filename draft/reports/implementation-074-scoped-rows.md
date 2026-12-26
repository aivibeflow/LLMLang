# Private Result rows for a scoped Linux read

Base `bdc4a3c57c3fdf9784cdabb5317a9397e1e9ff6f`.
[Source](../../tools/bootstrap/lexical_read.llmlang) ·
[Paired replay](../../tools/bootstrap/check_staged_read_entry.py) ·
[Reconstructed rows and checks](implementation-074-scoped-rows.json)

**The entry and helper now reach selection. The scoped application remains
unpublished.** The two function identities below describe an ordinary
in-memory candidate. Neither has an accepted verification run.

| Function | ImplHash | BodyHash |
| --- | --- | --- |
| main | `8d01f5be72af70da45add457374920e9bc83fc386063e8dd868c7f010112855f` | `26edba662747154a559a6b33ff29e32074454dc2f3fa04de7fc8b52d5bca5841` |
| lexical_read | `cdd20d91b516c17f691e72eba9da177078ad5452921f6d2dbc0b92e26a6a6637` | `f07e18fa1ec26c1ed33480dc2d2bc41b742a3a77e3b66d14a301eaae88562097` |

## What the edit checks

The [closed named projection](../src/library/named_function_text/scoped_read.rs)
matches the existing concrete LLMLang forms. The helper accepts a ByteSlice,
opens ReadOnly/OpenExisting, borrows a fresh six-byte initialized array
and the acquired File, and returns Unit or the retained transfer error.
The local entry consumes that Result, mapping success to 0 and error to 1.
The literal and six-byte extent belong to this example alone. The projector
rejects additional statements or different branches. Its two body forms
are private and have no published wire admission.

[Ordinary staging](../src/server/changes.rs) inserts the functions in a
clone, binds both interfaces and selects main. Named text keeps the local
spellings. Renaming the owner and array changes the reported text and
request digest while preserving BodyHash, ImplHash and the three unchecked
call obligations. The [candidate check](../src/server/memory_read/entry.rs)
reconstructs both rows, checks membership, recomputes the selection,
and replays the independent lexical, loop and affine checks on the parsed
helper with its five prefix bindings normalized. No evidence is inferred
from a body tag, source string or caller-supplied verdict.

The ordinary entry-only verification walk and target walk agree on 15
participants, including both application functions and 13 exact selected
provider functions. The local direct call is distinct from 13 explicit
package links. A separate retained requirement resolves
`stdlib.File.dispose` on the helper. The selected provider, contract,
signature and target must match for open, read and disposal. The three
ordinary unchecked compatibility rows cover the direct call, open and
read. Disposal is checked by the ownership and lifecycle paths. Neither
walking the graph nor computing obligation hashes discharges those rows.

## Remaining gate

The prior [conditional replay](implementation-074-read-interval.md)
tracks acquisition on success only, short progress, exact suffix reborrow
after interruption, prefix-preserving errors, EOF and owner consumption
on acquired exits. The kernel premises remain ASSUMED for applicable
synchronous Linux reads. Errno may change bytes in the passed suffix.
The closed-process environment premise stays **unapplied**. Checking the
hosted wrapper template and an empty initializer set cannot reconcile the
actual emitted calls, drops and startup/runtime participants. That requires
a checked lowering for both rows and evidence over the resulting execution
closure before any scoped admission. No generic File.read_exact, offset or
content isolation, progress, additional rights or retry limit follows.

The [workspace gate](../src/server/lib.rs) returns before revision change
and before any store write. [SPG admission](../src/library/spg.rs) rejects
even a correctly hashed candidate as a published function. The earlier
[proposed-node replay](implementation-074-staged-read-entry.md) describes
the base commit only. Its failed-edit interception and synthetic walk have
been removed.

## Reproduction

From the repository root with the ordinary Linux proof tools installed,
use a fresh destination for the paired replay.

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
binary=draft/build/server/target/debug/llmlang-server
cargo test --offline --locked --manifest-path draft/build/library/Cargo.toml --lib -- named_function_text::scoped_read
python3 -B tools/bootstrap/check_staged_read_entry.py "$binary" /tmp/scoped-replay
cmp /tmp/scoped-replay/entry.json draft/reports/implementation-074-scoped-rows.json
python3 -B draft/build/server/tests/unified_sum_calls_e2e.py "$binary"
```

Both stores independently restored the selected builtin, syscalls and
stdlib Git trees. Both reproduced query
`12ffa847f5a075dfaa3a78863c0362d31357226b69767a7123674355798bb03a`
after restart and passed 24 scoped controls. These include a missing
entry, wrong binding, stale revision, changed suffix, alias, early close,
retry reset and changed error progress. The test recomputes both identity
layers and all three obligation digests independently.

The separate `owned_control.forward` uses two ByteVec owners, early Result
exits and a local scalar call. Each store authored, verified, committed
and restored version
`2d2a6b226340c08cef6973e3ceb7efd2bd56e400a51804c20671a5d05fe96d90`
from clean Git and reverified the same Boogie source digest. Reusing a
moved owner failed. The no-op executable refused stale graph inputs.
Its native run and the ordinary sum-call suite’s Linux O0/O3 observations
are unchecked. The sum suite also refused seven malformed edits and five
verification/commit controls, including UNKNOWN on a weak guarantee.
None of those controls authorizes execution of the File candidate.

Three private library checks passed, including rejection at the published
record boundary. Twelve focused server checks passed with no ignored cases.

```sh
cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- \
  scoped_startup_rejects_arguments_and_other_results closed_read_rejects_unreviewed_scope \
  file_caller_conflicts synchronous_read_caller_controls exact_loan_access_extent loans_and_consumption \
  a_possible_loan_blocks accumulated_prefix_is_conditional all_return_frames_require \
  retry_then_eof_preserves unchanged_bytes_do_not_establish symbolic_read_exact_geometry
```
