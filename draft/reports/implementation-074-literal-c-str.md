# Borrowed path validation with preinitialized bytes

Base `447f6525ca293f58612587b1edba794828c77fe4`.
[Ordinary MCP evidence](implementation-074-literal-c-str.json) ·
[Reproduction](../../tools/bootstrap/check_literal_c_str.py)

**A library can now verify the discriminant of a borrowed literal C-string
conversion. The closed File program remains refused.** The independent
`pathview` fixture is authored through unified MCP. It has no imports, no
process entry and no descriptor. No selected catalog, provider, language
version, kernel assumption or public File contract changed.

## What was admitted

The [named frontend](../src/library/named_function_text/c_str_match.rs)
recognizes this existing [shared byte operation](../docs/lang.md) in an
ordinary synchronous `() -> Bool` function.

```rust
{ match slice::as_c_str(b"input\0") { Some(_) => true, None => false, } }
```

The sole arm payload is discarded. The literal is already initialized
immutable storage. A valid view cannot outlive its backing, escape to a
callback or be used to claim a pointer or descriptor right. The
[typed expression](../src/library/canonical_ast.rs) retains the byte string
and exact length even when another string has the same Boolean result.
The printer starts from that typed body. Named replay, signature checks,
ordinary wire recovery and identity rehashing must agree. A spelling of
the p byte as `\x70` recovers the same implementation.

[Proof lowering](../src/server/unified_source.rs) independently checks the
named AST and reduces this closed discriminant to nonempty storage with a
zero final byte and a zero-free prefix. Ordinary scalar obligations check
the postcondition and refinement. [Rust emission](../src/server/native.rs)
checks the selected intrinsic and applies `core::ffi::CStr::from_bytes_with_nul`
to the full literal. It returns the success bit directly. There is no
path allocation, owned conversion, raw pointer or syscall in this body.
The proof relies on correct frontend reduction. It does not verify the
Rust library or allocator.

File and SQLite published identical version
`7bdf0616cde35378d2f067c743e057c61d8c088f04258eeb55a6327d11e4e9c3`.
Each replay verifies the nine functions before commit, imports a fresh
Git checkout into another daemon and verifies again. It compares the
complete published and restored functions, bindings, obligations and runs.
The report retains 18 obligation identities and the count of 36 run rows.
Run IDs and times are local. The proof comparison uses actual reports,
inhabited domains, exact implementation and contract identities.

Four results are true, including just the sentinel and non-UTF-8 bytes.
Five are false for empty storage, absent NUL, interior NUL, extra NUL or
data after the NUL. Eleven malformed or out-of-scope forms are refused.
The negative close, descriptor and callback controls establish exclusion
from this form only. A false promise for an interior NUL yields a confirmed
source counterexample and commit refusal. Substitution of the other valid
path's binding in expected build inputs fails. Both Linux x86-64 O0 and
O3 drivers observe all nine results and zero Rust allocator events between
the first and last calls. Native observations are unchecked.

## Why no closed-process read

* [ADR-032](../adr/032-program-package-main.md) leaves initial direct
  profiles open. The Linux freestanding branch in
  [native.rs](../src/server/native.rs) selects ordinary main.
  [native_start.rs](../src/server/native_start.rs) aligns the stack,
  initializes the runtime, invokes syscall 13 to change SIGPIPE handling
  and terminates via syscall 231 on ordinary return, setup failure or
  panic. Those internal participants need checked applicability and effects.
  A no-std binary alone supplies no such evidence.
* The selected [File.open](../src/server/file_open_native.rs) is lowered
  with `requires_std`. Its [constructor](../src/library/canonical_ast/file_open_active.rs)
  is the owned `stdlib.cstring_from_bytes`. The
  [private stack experiment](implementation-074-scoped-path.md) retained
  the pre-acquisition allocation. The borrowed discriminant supplies no
  alternative File binding. Raw openat's numeric range cannot replace the
  checked protected acquisition, mode checks and consuming disposal.
* [ADR-052](../adr/052-ownership-and-memory-model.md) requires the complete
  internal graph before the external noninterference premise can apply.
  [ADR-059](../adr/059-linux-syscall-result-domains.md) scopes the kernel
  axioms to synchronous read. Neither establishes ownership from raw I64,
  startup, exit, panic behavior or progress. The existing
  [entry gate](../src/server/memory_read/entry.rs) stays closed.

A future route needs a checked startup and termination selection and an
allocation-free protected acquisition path preserving metadata checks and
cleanup on every normal branch. This work authorizes neither.

## Focused reproduction

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_literal_c_str.py draft/build/server/target/debug/llmlang-server /tmp/new-literal-replay
cmp /tmp/new-literal-replay/literal.json draft/reports/implementation-074-literal-c-str.json
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/library/Cargo.toml --lib -- literal_c_str_match named_layout_size scoped_read_identity
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- unified_source::tests scoped_path scoped_lowering scoped_startup_rejects_arguments_and_other_results closed_read_rejects_unreviewed_scope file_caller_conflicts synchronous_read_caller_controls exact_loan_access_extent loans_and_consumption a_possible_loan_blocks accumulated_prefix_is_conditional all_return_frames_require retry_then_eof_preserves unchanged_bytes_do_not_establish symbolic_read_exact_geometry
```
