# Linux File caller obligations at the exact read site

Base `825e6511821f02164218fecf1fd27bb6ae8496cd`. Ordinary MCP still
refuses the proposed File.read_exact edit. The [paired receipt](implementation-074-read-caller.json)
records a conditional composition on the failed edit, with
`admitted=false`. No new package, capability, verification run or
authority is issued by this diagnostic.

## Checked implications

* [The replay](../src/server/memory_read/file_frame.rs) first authenticates the
  [returning read](implementation-074-synchronous-read.md). The synchronous
  kernel premises remain **ASSUMED**. They apply even on errno, which may
  dirty any byte in the lent suffix. Earlier reported bytes survive under
  caller isolation. Only reported success advances the cursor.
* [The storage check](../src/server/native_resource/affine/read_site/storage.rs)
  ties the typed receiver, exclusive destination and slice length to
  the actual reader operands and selected syscalls.read WriteBuffer
  parameter 1 with count 2. For a valid initialized exclusive parent at
  allocation offset b, length n and cursor p below n, the child covers
  [b+p,b+n). Four unsatisfiable violation queries cover extent,
  identical EINTR retry, next suffix after release and exit bounds.
  Six satisfiable controls allow a different allocation at equal offsets,
  expiration, alias, missing initialization, excess length or retention
  when a corresponding premise is removed.
* [The protected resource check](../src/server/native_resource/affine/read_site.rs)
  replays selected open, read, close and disposal against the same File
  layout and raw primitive. It also checks the nominal result layouts.
  In a separate affine state simulation, a successful acquisition moves
  once. The exclusive receiver is suspended during the child call. Both
  backedges restore it. Empty completion and returning calls release
  the receiver before caller disposal or consuming close. Close error
  cannot authorize another consumption. Tests reject an outstanding owner,
  ambiguous disposition, conflicting borrow and reuse after consumption.

## Missing attachment and narrow decision

[The candidate](../src/library/canonical_ast/file_read_exact_candidate.rs)
receives an existing mutable File and byte slice. Its body has no
acquisition or storage origin to check. The selected [open implementation](../src/server/file_open_native.rs)
can check a regular file, but the shared File type carries no evidence
of those options or subsequent descriptor stability. A protected owner
alone cannot exclude external close, rebind or status flag changes.
The [other scoped buffer form](../src/library/canonical_ast/file_buffer.rs)
has different pins and read-to-end semantics. It cannot establish this
call. The [staging gate](../src/server/read_exact_staged_plan.rs) stays closed.

**Proposed owner decision, still pending.** Should the first supported
caller be a closed lexical scope with a checked successful selected
ReadOnly/OpenExisting regular non-direct open (no append or truncate)
and a fresh initialized exclusive byte array or proven isolated subrange?
Require evidence at the call site of that origin, no competing descriptor
replacement or mode changes through use, and stable disjoint storage
through observation. Require scope exit to dispose or consume exactly
once. Reject any unproved environment premise. A caller assertion or a
receipt cannot substitute for those checks. This would leave the generic
entry refused. No guarantee of stream position, consecutive file contents,
termination, retry limit or durability follows.

## Reproduction

Use Linux x86-64 with the normal proof tools, strace and ptrace access to
the test child. The exact comparison includes the local solver fingerprint
digest and enclosing hashes. Other installations should replay the queries
and compare their outcomes separately.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path "$manifest" --features unified-conformance --lib -- file_caller_conflicts synchronous_read_caller_controls exact_loan_access_extent loans_and_consumption a_possible_loan_blocks accumulated_prefix_is_conditional all_return_frames_require retry_then_eof_preserves unchanged_bytes_do_not_establish symbolic_read_exact_geometry
out=$(mktemp -d)/retry
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_transfer_retry.py draft/build/server/target/debug/llmlang-server "$out"
python3 tools/bootstrap/read_frame_summary.py "$out/retry.json" | diff -u draft/reports/implementation-074-conditional-read-frame.json -
python3 -c 'import json,sys; r=json.load(open(sys.argv[1])); print(json.dumps({k:r[k] for k in ("caller","regular")},indent=2,sort_keys=True))' "$out/retry.json" | diff -u draft/reports/implementation-074-read-caller.json -
```

Ten focused tests passed. File and SQLite independently imported clean
Git packages, rejected the candidate and wrong suffix edits without a
revision change, verified selected providers twice, checked exported SPG
obligations and stale imports or swapped bindings, committed unchanged
stdlib and reproduced the receipt after restart. The prior frame summary
matched exactly.

The [private Rust caller](../../tools/bootstrap/file_read_site.rs) used
actual selected exports at O0 and O3 on each store. All 24 regular-file
runs were **unchecked**. Empty, complete, EOF, short then EOF, injected
EINTR after two bytes then EOF, and injected EIO after two bytes each
closed once. The separate pipe test observed 2, EINTR, 2, EOF at offsets
0, 2, 2, 4. Neither harness establishes a maintained LLMLang caller.
