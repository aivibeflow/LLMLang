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

## Local direct calls

Pass `PACKAGE_DIRECTORY ROOT_IMPL_HASH --closure IMPL_HASH ...` to the
same example. Include the root in the exact roster. The emitter traverses
the validated body of each local member and checks all referenced
implementations against that roster. Every admitted direct call requires
an exact contract, ordered parameter types, shared byte or scalar value
roles and a scalar result matching the callee. Byte strings and computed
byte arrays borrow block-local storage only through synchronous calls.
Failure propagates through the private status channel. Output is one JSON
object containing the root, typed call occurrences and a single C11 unit
with declarations and definitions sorted by implementation hash. This
mode has no cross-package resolver or general error-value ABI.

The [call check](check_c11_calls.py) uses the ordinary File catalog
build and a fresh File proof run with reopen, isolated checks and the
maintained ledger digest. It checks every typed call occurrence against
the semantic body and every distinct edge against the selected graph
and parser proof subjects. The scanner is shared by the binary parser
and operator selector. The unrelated field reader stays a separate
translation unit. A substituted scanner identity or extra roster member
must produce no output. Reversing the roster must reproduce every byte.

With the locked server and library dependencies and Z3 4.13.3 available,
build the example above, then run from the repository root

```sh
export CARGO_PROFILE_DEV_DEBUG=0
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server --bin llmlang-stage0
bin=draft/build/server/target/debug
work=$(mktemp -d)
python3 -B draft/build/server/tests/current_compiler_catalog_e2e.py check \
  "$bin/llmlang-server" "$work/catalog" --stage0 "$bin/llmlang-stage0"
python3 -B tools/bootstrap/check_c11_calls.py \
  draft/build/library/target/debug/examples/bootstrap_c11_leaf \
  "$bin/llmlang-server" "$work/catalog" "$work/calls"
```

The reference process uses the exact three member bodies from the
ordinary executable's package emission. The check validates the whole
output and each member digest before compiling the bodies with a byte
stream driver. It compares the two caller outputs with the C11 library
at O0 and O3. The C11 link binds local calls within the shared object.
The [unqualified diagnostic](c11-calls-diagnostic.json) records input, reference,
output and link identities. File paths and native hashes are host specific.
The compiler package remains partially verified and its native build
unchecked. Parser source lemmas do not prove C translation correctness.
This comparison does not reproduce a Rust self-build or a C11 compiler.

### Qualification blocker on the maintained package

At base `4771bd156ce1bc3174ce8e01e4a4b711ac267ab0` with Rust 1.91.1,
GCC 14.2.0 and Z3 4.13.3 the File catalog cold build produced a launcher
record with SHA-256
`d93da35167c366a01d6138f54878705c85db97b7046541aa3f4b69122a3b1de4`.
The maintained publication requires
`afc25b983affa5d28babe76ecfee2d3157335298adc91c75d0ce58a6752ee24f`.
Only the launcher field differed in the final catalog report. The ordinary
build and Stage 0 matched on 814,442 seed bytes. Both executables produced
631,525 identical compiler-owned Rust bytes. The full ledger stops at the
launcher check. The independent
solver workload check also expects 31 verdict lookups. The fresh and
reopened stores each observed 37, with 25 and zero fresh solver checks
respectively. The [paired investigation](c11-qualification.md) traces
six extra hits to changed stdlib premises and the local launcher difference
to linked File cleanup evidence. The original archived launcher hash remains
unreproduced. No launcher pin, proof workload or acceptance criterion was
changed.

The commands above are expected to fail qualification on that input.
Run the second check against the retained cold build directory to examine
the narrower diagnostic. It checks exact local call obligations and the
fresh, reopened and isolated parser results before comparing executable
outputs. Only after the publication and full File ledger match may the
checker write a qualified receipt. The diagnostic records 1,338 frames
and two caller results per frame at each level. The independent scanner
and field reader ABI controls also run at each level. These observations
do not close the catalog or self-build gate.
