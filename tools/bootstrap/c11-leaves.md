# C11 emission for closed bootstrap parser members

This [Rust seed example](../../draft/build/library/examples/bootstrap_c11_leaf.rs)
uses the normal unified package loader, resolves the exact named signature,
checks the semantic function identity and consumes its validated typed body.
It emits one Linux x86-64 translation unit per requested implementation.
The emitter has no parser-member table. Calls and unsupported nodes fail
before any translation is printed. This is a B1 backend increment under
[the bootstrap plan](../../plan-bootstrap.md), outside the hosted Rust
self-build and the historical prepared C11 replay.

The private test ABI passes shared bytes as a pointer and a 64-bit length,
bounded by INT64_MAX. The caller supplies readable storage for that length
and a disjoint writable result slot. Empty spans may have a null pointer.
False status leaves the result untouched. A normal parser rejection instead
returns true and writes the source-defined sentinel. The emitter evaluates
guarded expressions in order, checks arithmetic and bounds before use,
and never calls memcmp on empty spans.

From the repository root with locked dependencies available, run

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked \
  --manifest-path draft/build/library/Cargo.toml --example bootstrap_c11_leaf
python3 -B tools/bootstrap/check_c11_leaves.py \
  draft/build/library/target/debug/examples/bootstrap_c11_leaf /path/to/new-output
```

The [check](check_c11_leaves.py) selects the two call-free parser members
from the [maintained publication](../../draft/build/server/tests/fixtures/compiler_publication.json).
The [package coverage](../../draft/packages/bootstrap_rust_compiller/README.md)
records their selection and proof scope. This check exercises the C ABI and
source-to-executable correspondence. It repeats emission, rejects an absent
implementation and the direct caller quoted_pin, then links both fresh
objects into a shared library per optimization level. It checks the byte
pairs and field windows from the [parser oracle](../../draft/build/server/tests/fixtures/compiler_parser_oracle.rs)
plus empty spans, short input, mismatches and invalid ABI arguments.

The [receipt](c11-leaves-receipt.json) records SHA-256 digests for inputs,
generated sources, objects, GCC linker trace entries in order and shared
libraries on Debian x86-64 with rustc 1.91.1 and GCC 14.2.0. Binary hashes
depend on the local toolchain. The source package comes from
`e17fe973eabb4f0c0ae835b42e82eadbe1450c65`. The checker writes a fresh
receipt only after both levels pass. This does not re-establish graph
reachability or proofs, compare a fresh Rust stage, admit a complete package,
or provide the LLMLang translator, launcher or B2C self-rebuild.
