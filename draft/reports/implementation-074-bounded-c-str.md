# Checking a shared byte slice before borrowing a C string

Base `a944b8c1d0179c62954fa4375f02c6544a8fd570`.
[File and SQLite replay](implementation-074-bounded-c-str.json) ·
[MCP harness](../../tools/bootstrap/check_bounded_c_str.py)

The independent portable library `bounded` publishes one ordinary synchronous
`(bytes: ByteSlice) -> Bool` implementation. Callers can supply any valid
shared slice, including an empty slice. Its public postcondition is the
existing [scalar refusal rule](../src/library/canonical_ast/byte_program/refusal.rs)
`reject_unless(n0 == 64)`. A true result requires length 64. This is a
fixture-specific choice of an existing rule. It places no size limit on
the intrinsic or Linux read. A consuming caller cannot infer a terminator,
an address or a reusable view from this public contract.

```rust
{
    if slice::len(bytes) != 64 { return false; }
    match slice::as_c_str(bytes) { Some(_) => true, None => false, }
}
```

## Body and proof

The [named frontend](../src/library/named_function_text/bounded_c_str.rs)
retains the parameter spelling and regenerates the source from the checked
typed shape. Both operations use shared binding zero. The closed AST
excludes index calculations, aliases, callbacks, allocation, owned conversion
and view escape. An initialized shared slice is required by the parameter
type. This establishes no way to create such a slice from foreign storage.

[Sequence conditions](../src/server/sequence_proof/framing.rs) require
the complete exact shape. For nonnegative length other than 64 the guard
returns false. For length 64 each of 64 symbolic bytes ranges from 0
through 255. A nested first-zero scan returns index 64 when no byte is
zero. Z3 checks that success at index 63 agrees with a nonzero prefix
and final zero and cannot violate the public guard. The symbolic values
for other lengths are irrelevant and never accessed by the executable.
This internal property uses the adopted [borrowed conversion](../docs/lang.md).
No quantified public predicate was added.

[Native emission](../src/server/native.rs) checks both intrinsics in the
selected catalog. The [guarded lowerer](../src/server/guarded_byte_read.rs)
uses the original shared slice and a native length comparison before
`core::ffi::CStr::from_bytes_with_nul(bytes).is_ok()`. Only a Boolean
leaves the call. The solver does not verify Rust core or machine code.

## Results

Both stores recovered package
`740b68f835d598c860c37c7ade4035ffd3f691e9022a45fe8d7ed096a480607c`.
Two sequence checks cover body conformance and public refinement with one
shared solver query. The first verification ran Z3 once. The repeat used
one local hit. A separate daemon imported a clean Git checkout and ran
Z3 once again. No portable certificate or raw status supplied the result.
The harness compares all persisted run rows before and after recovery and
rehashes the three obligations. Seven run rows cover two body contexts
(including the sequence query) and one public refinement context.
The report omits local IDs and timestamps.

Seventeen edits were refused, including wrong extent, branch, operand,
contract, escaping or mutable use and callback injection. A substituted
expected build binding was refused separately. Both Linux x86-64 O0 and
O3 drivers observed 16,834 cases each per store with zero Rust allocator
events during the calls. The [driver](../../tools/bootstrap/bounded_c_str.rs)
uses slices starting at a nonzero offset, lengths 0 through 129, all 255
nonzero filler bytes and each possible interior zero. These observations
are unchecked. This library has no File, process or syscall authority.

## Reproduce

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_bounded_c_str.py draft/build/server/target/debug/llmlang-server /tmp/clean-bound
cmp /tmp/clean-bound/bounded.json draft/reports/implementation-074-bounded-c-str.json
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored bounded_c_str_rejects_changed_extent_and_nul_tests unified_source::tests scoped_path
```
