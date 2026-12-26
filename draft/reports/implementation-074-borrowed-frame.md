# Ordinary typed storage for the pipe and poll caller

Base `85d7961de656d746cadf5673802d9e081855879e`. The
[seven-function fixture](../build/server/tests/unified_borrowed_frame.py)
uses the current unified frontend, ordinary verification and native
library builds. It issues no descriptors and invokes no syscalls.

## Frontend change

A single shared or exclusive receiver can now return a direct scalar
member through the existing checked record observation path. For example,
`{ return p.revents; }` previously reached scalar parsing and failed
with “unified parameters must be scalar types”. An exclusive assignment
to that field already worked. The receiver uses the existing
`{"borrow":"exclusive","type":{"struct_impl_hash":"<pin>"}}`
descriptor or its shared counterpart. The observation records zero writes
and the exact read path. Field, result width, receiver role, nominal pin,
target, layout and state rules are checked. Canonical body hashing,
named-text replay and wire round trips reuse the ordinary record form.
Owned field projections keep their existing route.

A local flat scalar observation resolves the host layout as the existing
field writer does. It also checks uniqueness of the Linux layout for
that declaration and registration of the corresponding exact type.
Existing structure bindings and imported declarations stay on their
selection path. This adds no permission to read protected descriptors,
invoke foreign operations or construct owners.

## Paired results

File and SQLite authored the same package, imported the opposite
store's clean Git checkout as unchecked, restarted, compared all stored
tables and verified again. Identity was stable after reauthoring the
printed bodies. The pure fixture requires events equal to one and
checks the four read paths, including shared and exclusive observations
of revents. A changed writer that sets events to zero failed the
invariant and could not commit. Each store also rejected a stale
revision, missing registered type and 15 malformed or unsupported
requests. Some forms fail at parsing before an alias or extent check.

| Subject | SHA-256 identity |
| --- | --- |
| Publication | `f8d24fae32a46d2e106cb7d82033f9024707f71feeaa8dee44380cdac9a47b45` |
| Declaration | `579e20212f7104c51c02183a8c39d7da017b4b01e6c21b012127691cd1a33c14` |
| Layout | `8050ab7f5586546c1d8f06a6c0e106f5faaf1da7b03bb9053d665a2ad60d2b3c` |
| Type | `4e6bac7af8286c05c461e96556c67d295e660137c52aeb12c66d381bbf535d26` |

The registered Linux layout and native address witnesses agree on
size 8, alignment 4 and offsets 0, 4, 6 for I32, I16, I16. O0 and O3
exercised 25 signed value combinations per store and optimization level,
including clearing revents while retaining fd and events. Separate Rust
compile failures cover aliasing, a field substituted for the whole
record and a shared reference substituted for an exclusive one. These
native observations remain unchecked. The ordinary exclusive byte
buffer and record mutation regressions passed. The
[prior private root](implementation-074-pipe-root.md) replay was
byte-identical.

## Remaining boundary

The local initialized `[-1i32; 2]` admits typed element writes and
reads. The current callable profile has no exclusive whole-pair loan
adapted to a scoped syscall word. MCP rejects `&mut [I32; 2]`,
`WriteBlock<I32,2>` and this concrete `MutSequence<I32>` signature.
The SIMD I32 block is four lanes. The byte update provider is specific
to a mutable U8 slice. An array field layout alone supplies no value
or call permission under ADR-068. Neither an element borrow nor a
cast to a byte buffer supplies the missing typed pair.

For poll, the receiver can represent the whole record locally. The
scoped ABI operand grammar still lacks an exclusive exact record
address with this layout and revents-only output frame. The stat
adapter is specific to its own approved calls. The minimal additional
representation would bind a whole exclusive two-I32 place and an exact
exclusive record place respectively to the scoped call, with the
origin, lifetime through final return, extent, alignment and disjointness
checked before address conversion. No such foreign adaptation was
introduced. The [two dispatch decisions](implementation-074-pipe-dispatch-proposal.md)
remain pending independently. Neither fixture is a selected kernel
provider or evidence of issuance.

## Reproduction

```sh
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo test -j2 --locked --manifest-path draft/build/library/Cargo.toml --lib -- \
    named_function_text::record_mutation:: named_function_text::record_field:: canonical_ast::fixed_abi_loan::
cargo build -j2 --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
server=draft/build/server/target/debug/llmlang-server
for suite in unified_borrowed_frame unified_borrowed_update_e2e unified_record_mutation
do
    python -B "draft/build/server/tests/$suite.py" "$server"
done
work=$(mktemp -d)
python -B tools/bootstrap/check_pipe_root.py "$server" "$work/root"
cmp "$work/root/root.json" draft/reports/implementation-074-pipe-root.json
```

The library filter ran 24 tests successfully. No release matrix was run.
