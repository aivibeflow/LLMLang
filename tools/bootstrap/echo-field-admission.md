# Exact Echo package admission

This independent fixture admits the canonical `0002-echo.main` package
from `fb587274bde200c462db2ff2cacdd25fd4098f7b`. The Rust envelope
checks the requested interface, package snapshot, implementation,
contract and signature. It checks the authoritative v15 dump/index
pairs and declarations for Echo and its frozen dependency closure.
Echo depends on `builtin` 0.4.32 and `stdlib` 0.9.41. The latter also
depends on `syscalls` 39. The manifest and snapshot hashes bind these
versions and their transitive contents to the committed files.

The fixture reuses the SHA-256, frame-length, LZ4, typed-record and
field-export helpers from the Stage 0-emitted reader. Those LLMLang
helpers decode the same dump bytes the envelope authenticated, and the
envelope releases the complete selected function and signature frame
after checking all 128 files. The fixture owns package admission and
uses a separate executable. The existing Hello reader and live bootstrapped producer are independent of this fixture.

Run this with the pinned helper Rust from the existing
`bootstrap_hello_fields` bundle, the pinned native byte observer, and
the existing Rust 1.85.1 Linux x86-64 toolchain. The reader Rust can be
emitted from the saved bundle with the existing Stage 0. These commands
need no running server.

```sh
"$stage0" "$reader_bundle" > "$work/reader.rs"
PYTHONPATH=tools python3 -B -m bootstrap.echo_fields \
  --checkout "$PWD" --output "$work/echo-fields" \
  --reader-rust "$work/reader.rs" --native-observer "$observer" \
  --rustc "$rust_bin/rustc" --linker "$bootstrap_linker"
```

At O0 and O3 the proof compares the field bytes against a separate
native observer reading the unchanged function and signature dumps. The
observer is a comparison oracle. The fixture never reads its output
during package admission. Each level checks the original package and a
relocated copy. Its 15 rejection cases cover wrong identities, missing
or altered dependency files, a wrong stdlib version, a changed
binding index, a truncated contract table, an extra table, and a
symlinked signature. Every refusal has status 1 and empty streams.

## Lowering still needed

Echo passes opaque `LaunchArgs` to `stdlib::join(args, b' ')`. The
pinned join walks a `Sequence<ByteVec>` twice. The first pass computes
capacity with overflow guards. The second allocates and appends raw
argument bytes, inserting a space between each pair of arguments,
including empty ones. The entry then appends LF with `push_value`,
borrows the byte slice, and matches the results of opening stdout
and writing all bytes. The remaining lowering must preserve byte
ownership and iteration without UTF-8 decoding, allocation and
mutation behavior, empty-argument position, and the stdout error
branches. The fixture establishes field admission. Echo program
emission and runtime conformance remain pending.
