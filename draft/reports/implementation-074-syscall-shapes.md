# Local source checks before syscall admission

This follows [the first projection](implementation-074-syscall-projection.md)
at `276af57e7b072e35df33ee96803284c724dbff10`. The [ordinary MCP
replay](../../tools/bootstrap/check_syscall_examples.py) uses the same
current proposals and the same historical call inventory. Each rejection
preserves the workspace revision. **No complete application has a unified
typed body, BodyHash, ImplHash, proof, publication or executable here.**
The historical records and provider selections are unchanged.

| Proposal | Source information now checked | First remaining ordinary refusal |
| --- | --- | --- |
| 0004 echo | The initializer has one checked zero byte and fixed type `[U8; 8192]`. Its object layout occupies 8,192 bytes. | Line 2, column 22. The scalar admission range is 1 to 256 initialized elements. |
| 0005 copy | Arity rejection, exact converter prototype and public contract, then `args[0]` into `source` and `args[1]` into `destination`. Each success moves the arm-local `path` and each error returns 2. | Checked pathname inputs require owned result cleanup and a checked continuation. |
| 0006 pipe | The signed pair still lowers. The next expression is a bare unsafe call to `pipe2`. | Line 3, column 8. No qualified selected interface and checked operand contract for `pipe2`. |
| 0007 child | The first literal decodes to `2f 62 69 6e 2f 73 68 00`. | Line 2, column 16. The eight-byte C string requires an exact ABI operand. It cannot initialize this scalar local. |
| 0008 TCP | The first initializer is a bare unsafe call to `socket`. | Line 2, column 20. No qualified selected interface and checked operand contract for `socket`. |

## Limits of the projection

The [fixed-array rules](../adr/implementation-073-075-sequences-loop-family.md)
and [bounded expansion](implementation-074-array-writes.md) are separate.
The scalar reader checks the U8 literal, unsigned length and addressable
layout before allocating elements. It constructs the existing array type
without expanding 8,192 copies. Only the bounded route emits ordinary
array literals. Object layout supplies neither a stack reservation nor
verification of dynamic accesses or foreign writes.

The two-path check uses the existing Linux requirement for
`stdlib.cstring_from_bytes`, `(input: ByteSlice) -> CStringResult`, contract
`39cf0682270133c09d7e3c11c2317291fe299581c404d75b242bf4fb2bd560f6`.
It checks the full statements in order, preserving binder names, input
indices and failure statuses. The missing prototype fails independently.
No scalar result type is substituted for the owned sum. Dropping the
first success on a second conversion failure, both path lifetimes through
openat, and subsequent descriptor cleanup still require evidence.

[ADR-067](../adr/067-utf8-constant-values.md) requires printable ASCII
source for C-string literals. The reader checks unsuffixed source and
decodes bytes with one terminator. The named printer retains the token.
Equivalent escapes have equal decoded bytes. There is no new wire identity,
ownership convention, argv representation or general literal-to-pointer
conversion.

The restored Linux selections contain nine typed wrappers. The existing
[operand checker](../../tools/bootstrap/regenerate_linux_io.py) checks
their named source, ordered seven-word calls, references and BodyHashes.
Read and write use exclusive and shared buffer operands with count at
operand 3. Openat uses a C-string address at operand 2. These facts apply
to the wrappers. They do not establish a caller loan. A bare operation
name cannot determine a package selection. No typed pipe2, poll, fork,
execve, exit, wait4, socket, bind, listen, getsockname, connect or accept
operation was inferred. The [outstanding requirements](../packages/profiles/linux-syscall-examples/README.md#why-the-five-program-packages-remain-labeled)
continue to apply. U005, U008, U009 and U012 remain partial.

## Focused controls

The five complete proposals, nine source variants and missing converter
prototype exercise the File and SQLite refusal paths. The variants include
an oversized byte and object, wrong argument index, mutable view, shadowing,
wrong success binder, changed unsafe identifiers and equivalent C escape.
The existing eight local probes verify 14 Boogie checks and test seven
process cases per store. The admitted fixed-array replay checks six
counterexamples per store and independently reconstructs BodyHash
`4c574058602fe5efd7bf5defdbb55ee19e0837f086a5e69abd15039a7b3eb252`.
It cross-restores File and SQLite publications and runs Linux x86_64
O0 and O3 witnesses. All native observations remain unchecked.

All 24 focused Rust checks passed, including five library checks,
17 server checks and two fresh staging tests spanning 440 named rows.
The inventory digest stayed
`291ce0a26fea183358f64a2eeb5dcc44ff553fb9cefc2d9b952bb1ae13a8a77f`.

Use fresh output directories with the normal proof tools on PATH.

```sh
(cd draft/build/server && cargo build --locked --features unified-conformance --bin llmlang-server)
server=draft/build/server/target/debug/llmlang-server
python3 -B tools/bootstrap/check_syscall_examples.py "$server" /tmp/shape-refusals --refusals-only
python3 -B tools/bootstrap/check_syscall_projection.py "$server" /tmp/shape-locals
python3 -B draft/build/server/tests/unified_array_updates_e2e.py "$server"
python3 -B draft/build/server/tests/named_catalog_inventory.py
(cd draft/build/library && cargo test --locked --lib -- c_literal_source compound:: foreign_tail_binds ordered_guard_round_trip)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib -- scalar_source:: checked_path_read)
(cd draft/build/server && cargo test --locked --features unified-conformance --lib named_reauthor -- --ignored)
```
