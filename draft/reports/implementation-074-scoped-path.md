# Scoped Linux path before File acquisition

Base `7a03e93b84592b22ca6cf87da78c3dff61144e74`.
[Paired replay](implementation-074-scoped-path.json) ·
[Prior lowering](implementation-074-scoped-lowering.md)

**The private entry can use preallocated path storage during acquisition.**
The public `stdlib.io.open` and `stdlib.cstring_from_bytes` bodies, contracts,
bindings and selected package are unchanged. No scoped application was
published or executed.

## Scope and lifetime

The [private catalog](../src/server/memory_read/lowering.rs) selects
the exact Linux x86-64 File.open implementation and checks the staged
ByteSlice argument. The [path lowering](../src/server/file_open_native/scoped_path.rs)
accepts just the five bytes of `input`. Its immutable stack array contains
105, 110, 112, 117, 116 and one final zero. All six elements are initialized
U8s. There is no encoded text conversion, length narrowing, slicing or
unchecked C-string construction. Byte paths do not require UTF-8.

The selected owned conversion still runs with the real argument. Allocation,
its fatal failure path and the error result remain possible before opening.
The successful owner must match the entire terminated array. The sole
escaping value from this inner block is a checked shared CStr view of
the outer array. The owner goes out of scope before the flags and syscall.
The array and view have no destructor. This excludes a path allocation or
CString destructor from the live descriptor interval in this Rust source.
It does not certify the effects of the allocator or permit general early
destruction of user objects.

The [assembly check](../src/server/file_open_native.rs) requires the exact
preparation and compares every remaining statement against ordinary open.
It rechecks both borrowing regions and the actual selected wrappers.
The arguments are -100 I32, shared CStr, flags I32 and 438 U16. A failed
ENXIO acquisition uses the same view for stat. The 18 U64 metadata words,
close path and File disposition are unchanged. The private evidence binds
the original conditional query, entry, selected symbols and emitted item.
It has its own digest and cannot serve as the original open proof.

## Evidence boundary

The [constructor control](../../tools/bootstrap/check_scoped_path.py)
reapplies the selected named source. It rejects a different terminator,
insufficient capacity and a changed scan byte. The sequence checks cover
body conformance, public refinement and the call from open under the
listed primitive assumptions. The package remains PARTIALLY_VERIFIED.
The sequence rows report `solver_check: false`. No fresh solver proof is
claimed for these rows. The replay compares full fingerprints before
omitting local paths in the report.
Ordinary open remains CHECKED_CONDITIONAL. Only the existing library and
independent positive controls go through commit and clean Git recovery.

The [Linux harness](../../tools/bootstrap/scoped_path_witness.rs) inserts
the exact preparation statements into an isolated observation with a
tracking allocator and dynamically linked syscall bridge. It checks the
selected owner's deallocation before the call, the pointer into the array,
seven rejected inputs, ENOENT and open followed by close. The event count
covers the driver's allocator only. Neither the bridge nor the loader is
proved by these observations. Native execution is unchecked.

The entry still has zero verification runs. Hosted initialization, effects
of preparation before acquisition, panic, abort and exit participants
remain unresolved. No closed-process environment assumption is applied.
Generic File.read_exact remains refused.

## Reproduction

From the repository root with the existing Linux proof tools and a fresh
output directory, run

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_staged_read_entry.py draft/build/server/target/debug/llmlang-server /tmp/scoped-path-check
cmp /tmp/scoped-path-check/entry.json draft/reports/implementation-074-scoped-path.json
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- scoped_path scoped_lowering scoped_startup_rejects_arguments_and_other_results closed_read_rejects_unreviewed_scope file_caller_conflicts synchronous_read_caller_controls exact_loan_access_extent loans_and_consumption a_possible_loan_blocks accumulated_prefix_is_conditional all_return_frames_require retry_then_eof_preserves unchanged_bytes_do_not_establish symbolic_read_exact_geometry
```

All 16 filtered tests passed. Negative mutations cover length, width,
interior and missing terminators, changed pins, aliasing, retention and
owner escape. A one-off rustc metadata-only check accepted the instrumented
server's private unit with JSON-string SHA-256
`8ce2cc5b5e6dcc439680b86d30f9943ef8b48e963367589e2b7f926ca66f0791`.
The normal replay hashes the unit in memory without exporting it.

Both stores and restarts produced staged query
`ba27a65176cb2afeec77b7af539d745b0a8cd570a1f8ccc1306bfefb81cf2e7b`.
All 24 entry controls and three constructor mutations were refused per
store. Re-authoring reproduced stdlib
`7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`.
The O0 and O3 witnesses passed on both stores.
