# Scoped File caller through the Rust emitter

Base `f49fd9e695341ff894db7bc8b931340ae960becc`.
[Paired evidence](implementation-074-scoped-lowering.json) ·
[Reproduction](../../tools/bootstrap/check_staged_read_entry.py) ·
[Prior private rows](implementation-074-scoped-rows.md)

**The application now lowers in memory. Publication remains refused.**
The private replay uses the [production lowering catalog](../src/server/lib.rs)
and [native emitter](../src/server/native.rs) with only the staged main as
an executable root. It produces no runnable artifact. The application rows,
provider pins, assumption scope and public contracts are unchanged.

## Source and ownership checks

[Lowering](../src/server/memory_read/lowering.rs) resolves the direct call
from the typed scrutinee and resolves the two retained package references
from the selected owner graph. The transient plan carries only the two
local identities and checked TransferError layout. The normal provider
path replays File.open, read, C-string construction, syscall wrappers and
disposal. The selected Linux x86-64 geometry is 16 bytes aligned to 8 for
TransferError, with cause and transferred at offsets 0 and 8. ReadOutcome
is 16 bytes aligned to 8 and IoError is 4 bytes aligned to 4.

[Assembly checks](../src/server/memory_read/lowering/assembled.rs) parse
the returned Rust unit and compare the wrapper, actual entry, helper
signature and statements, linked provider symbols, File Drop and consuming
release. The two walks and output agree on 15 function identities. The 17
distinct emitted call pairs comprise 13 package links, main to helper,
open to the path constructor and two path-local byte helpers. Repeated
calls to one target share a pair. Drop is a separate lifecycle requirement.

The acquired owner moves to the helper only after successful metadata
checks. The emitting open provider owns the earlier post-acquisition error
exits. A short positive count advances the cursor. EINTR retries at that
cursor after the child borrow ends. EOF and other errors retain earlier
progress. The kernel frame permits changes inside the suffix on errno.
The helper's checked outer error channel propagates through `?`, with
scope disposal on return. The caller unwraps that outer channel separately
from matching the owned Result. No assertion about termination, unwinding,
file position or consecutive content follows.

## Three exact implications

[Compatibility replay](../src/server/memory_read/lowering/compatibility.rs)
checks the calls actually returned by the emitter against the private
obligations. It rebuilds both context and obligation keys and rederives
contract preimages and rule membership. Each required contract equals
the selected provided contract. The implication therefore follows by
identity for every outcome.

| Edge | Requires | Postcondition on each side |
| --- | --- | --- |
| main to lexical_read | none | none |
| lexical_read to stdlib.io.open | none | none |
| lexical_read to stdlib.io.read | none | `read_writes_prefix(dst)` |

This check requires no external environment assumption. It proves only
contract compatibility. The private `unchecked_obligations` rows retain
their original status. There are zero verification runs, and no proof
of either application body is published. The separate conditional suffix
and ownership checks still depend on the scoped execution premises.

## Exact remaining boundary

The emitted runtime prefix must consist of the six recorded source units
immediately followed by the checked hosted wrapper. The source inventory
records explicit calls and method sites, including C-string conversion,
allocation, checked extent assertion, raw syscall dispatch, abort and
unwrap. The full source digest and exact primitive runtime digest bind
these observations. Merely including a unit does not imply it executes.

The current hosted entry cannot establish non-interference by the host
startup and system runtime. The generated path constructor allocates
before open. Destruction of its CString can reach the allocator after
acquisition. Error, panic, abort and process exit paths need their actual
execution scopes reconciled as well. No checked runtime effect summary
here proves that all such participants preserve the FD table and flags
through disposal. The external-agent assumption excludes only outside
interference for a verified closed process. It cannot justify these
internal calls. A subsequent proof must cover the reachable runtime paths
or establish their exclusion from the live interval before applying that
assumption. Generic File.read_exact remains outside this pilot.

## Reproduction

Use the ordinary Linux proof tools and a fresh output directory.

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
binary=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_staged_read_entry.py "$binary" /tmp/scoped-lowering
cmp /tmp/scoped-lowering/entry.json draft/reports/implementation-074-scoped-lowering.json
python3 -B draft/build/server/tests/unified_sum_calls_e2e.py "$binary"
cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- \
  scoped_lowering scoped_startup_rejects_arguments_and_other_results closed_read_rejects_unreviewed_scope \
  file_caller_conflicts synchronous_read_caller_controls exact_loan_access_extent loans_and_consumption \
  a_possible_loan_blocks accumulated_prefix_is_conditional all_return_frames_require \
  retry_then_eof_preserves unchanged_bytes_do_not_establish symbolic_read_exact_geometry
```

File and SQLite each reproduced query
`8352a54aaaff85027b435a17398b712db6cc46079ce324d2a974ecba94a6887b`
after restart. The paired test independently rehashes all three contexts
from the unchanged workspace manifest, checks changed provider inputs and
local contract controls, checks empty workspace function and proof tables
and exercises 24 refusals. The supported owned-buffer Result control
verified, committed and reverified from clean Git on both stores. The
separate executable and sum-call O0/O3 native observations are unchecked.

A one-off Linux rustc metadata-only check passed for the emitted unit with
JSON-string SHA-256
`157910635df226a33b9effd543f76e81666760cb97bf40ed7dd0963d5b56900f`.
The private application was never executed. The paired harness recomputes
that digest in memory. It does not export the translation unit.

All 15 filtered Rust checks passed. The assembly controls mutate recorded
application fragments, isolate disposal and release, and reject opaque
call forms. The full positive assembly is generated by the paired replay.
