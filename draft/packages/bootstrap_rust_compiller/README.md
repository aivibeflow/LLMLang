# Linux bootstrap compiler

Use the unified-conformance server on Linux x86-64. Import the published
[builtin, syscalls and stdlib](../profiles/linux-framing) in that order,
then import this directory. Build by package name with target
`linux-x86_64`, the expected VersionHash and the exact import below.

- VersionHash `6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704`
- `stdlib:native_package` at `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`

[Framing](../bootstrap_spg_framing/README.md) and
[stdio](../bootstrap_scalar_stdio/README.md) use those same providers.
The compiler selects stdlib directly. Importing the two sibling packages
is unnecessary for this build.

## Rebuild evidence

The [publication record](../../build/server/tests/fixtures/compiler_publication.json)
maps every replacement to the prior ImplHash and records the current
implementation, semantic body, contract and regenerated named text digest.
It includes two additional bindings, `reserve_output` and `convert_reserved_output`. The 33 superseded rows
remain solely in the [v24 comparison fixture](../../build/server/tests/fixtures/bootstrap_rust_compiller/README.md).
The historical kernel, equivalence classifier and stale-link controls
depend on its complete snapshot. Its rewriter is still an input to
authenticated source authoring. Projector literals that recognize old
frames or emit historical Rust are part of that protocol.

The 35 functions have 62 stored obligations and six verification runs.
The package build reports `unchecked`. Frame ownership and transfer
proofs are conditional. Write-loop termination remains unproved. The linked launcher evidence covers
the selected source, provider calls and generated Rust. It does not
establish complete verification of all transitive provider behavior.
The following targeted check uses fresh File state and O0. Pass
`--store sqlite` with another work directory for SQLite. It imports
clean Git copies, rejects stale stdlib selection, checks all 35 bodies
and 49 selected bindings, and compares independent Stage 0 Rust with
the MCP build. It links that Rust, tests exact and incorrect version
requests on both executables, compares their package emissions and
executes a projected capacity helper with malformed input controls.
The process controls also test allocation denial, command projections
and successful single and paired frames. The standalone Stage 0 output
is 814,450 bytes. The two resulting processes each emit the same 631,525
bytes for the compiler package. These are different stages of translation.

```sh
manifest=draft/build/server/Cargo.toml
tests=draft/build/server/tests
cargo build --locked --manifest-path "$manifest" --features unified-conformance --bins
server=draft/build/server/target/debug/llmlang-server
stage0=draft/build/server/target/debug/llmlang-stage0
work=$(mktemp -d)
python3 -B "$tests/current_compiler_catalog_e2e.py" check "$server" "$work/check" --stage0 "$stage0"
```

## Same-revision self-build

For the maintained File store and Linux x86-64 O0 selection, extend the
check above with a separately built runtime extractor and verifier. After
preparing the locked Rust 1.85.1 dependencies and verification tools, run
from the repository root with a fresh work directory.

```sh
cargo build --locked --offline --manifest-path draft/build/library/Cargo.toml --example link_bootstrap_owned
cargo build --locked --offline --release --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server --bin llmlang-stage0
bin=draft/build/server/target/release
work=$(mktemp -d)
python3 -B draft/build/server/tests/current_compiler_catalog_e2e.py check \
  "$bin/llmlang-server" "$work/check" --stage0 "$bin/llmlang-stage0" \
  --store file --self-build-linker draft/build/library/target/debug/examples/link_bootstrap_owned
cd "$work/check/selfbuild"
cmp owned.rs reproduced-0.rs
cmp owned.rs reproduced-1.rs
cat inputs.d
```

The [current replay](../../build/server/tests/current_compiler_catalog_e2e.py)
first checks the existing publication, binding and launcher receipts.
Stage 0 finishes and the MCP server closes before the
[self-build](../../build/server/tests/current_compiler_selfbuild.py).
The preparation tool checks the original unit digest, strips all 35 seed
implementations and their re-exports, and records token digests for the
checked launcher and File transaction. The retained runtime supplies the
selected dependencies, checked error and vector ABI, byte argument adapter,
and the archive reader with exact physical file pins and call tickets.
It has a single include for the compiler-owned module. These dependencies
and the Rust admission code remain trusted inputs.

The fresh self-build directory starts with the Stage 1 executable, the
sealed source bundle and the prepared runtime receipt. The compiler
receives the bundle directory itself. Its stdout becomes owned.rs without
rewriting. The verifier checks the complete function roster and hosted
token commitments and emits no source. The driver also requires the
published output digest and independently requests every selected member
in binding order. Rustc dependency output must list only runtime.rs and
owned.rs. The resulting Stage 2 receives the same package twice. Each
response must reproduce owned.rs byte for byte. The digest comparisons
concern emitted Rust, with no requirement on executable byte identity.

The [rebuild receipt](../../build/server/tests/fixtures/compiler_selfbuild.json)
pins the handoff and each of the 35 emitted definitions independently.
The File run restored 49 bindings. The generated `compiler-calls.json`
accounts for 53 edges within the compiler and 39 to stdlib. The selected
runtime also depends on four syscall and two builtin bindings. The seed
Rust was 814,450 bytes, the prepared runtime 194,511 bytes and the owned
module 631,525 bytes. Both generations rejected nine altered bundles on
the check and compile routes, a wrong version and the wrong member scope.
The tool rejected a changed seed, changed runtime receipt, missing or
duplicated frame and changed hosted return. The stock process tests
exercise byte frames, projection, allocation denial and I/O failures.

This establishes the current sealed compiler's Rust rebuild for this
Linux selection only. It does not rebuild the runtime or dependencies
from LLMLang, admit arbitrary package graphs or change the conditional
ownership and transfer proofs.

## Independent source after self-build

From the repository root, reuse the File O0 self-build directory above.
This check takes no Stage 0 executable and makes no MCP build requests.

```sh
python3 -B draft/build/server/tests/current_compiler_independent_e2e.py \
  "$bin/llmlang-server" "$work/check/selfbuild" "$work/independent"
cmp "$work/independent/stage1.rs" "$work/independent/stage2.rs"
```

The test creates a disposable portable package with one public function
`held_guard.spare(length: I32, capacity: I32) -> I32`. It returns one if
`length < capacity` and zero otherwise. This differs from the compiler's
capacity helper at equality. MCP proves the two cases and public refinement,
commits, imports a fresh Git checkout and verifies again. Reversing the
comparison fails verification and commit. The
[receipt](../../build/server/tests/fixtures/compiler_independent.json)
pins both text representations, the semantic identities, binding, obligations,
verification query and expected Rust. No catalog row is added.

The host checks both frames against the same verified receipt before either
compiler sees them. The restored frame comes directly from the named record
after checking the archived bytes, signature, semantic body, implementation,
contract, selected binding, obligations and query. The original submission
has `if length < capacity` and `1_i32`. The stored printer emits
`if (length < capacity)` and `1i32`. The new LLMLang operand guard tracks the
opening parenthesis, requires its matching delimiter and chooses one literal
spelling for both branches. It still accepts only the two parameter names,
strict less-than and return bits zero or one for this signature.

Each generation projects both spellings to the same LSX and 401 identical
Rust bytes. Rustc links the **stored** Stage 2 output directly with a driver
that checks 49 pairs including signed extremes. Both stages reject changed
keys, unmatched delimiters, an unsupported operator, a changed binding name,
wrong literals, mixed spelling and truncation. The projector compares supplied
keys with frame fields. The host independently rejects a changed body under
matching keys, a stale query or a different version before projection.

Whole-package compilation remains sealed. Both stages reject the independent
package bundle. [The archive reader](../../src/server/bootstrap_package_runtime.rs)
checks every sealed file and [the entry builder](../../src/server/bootstrap_package_entry.rs)
selects the member roster, native symbols, exact call tickets and supported
ABI from the compiler build. Accepting another archive would require its own
authenticated member and provider selection, signature and call tickets
and a supported entry ABI. This change adds no such package authority.

## Authoring

Use fresh paths for each phase. The stock launcher is an intermediate
comparison. Only the hosted launcher is selected in this publication.
The stock helper remains the comparison input. In a fresh File store
[hosted publication](../../build/server/tests/current_compiler_guard.py)
stages its 34 named dependencies in call order. It replaces the operand guard
and its row projector, then authors the launcher against the new owned frame.
The other 32 implementations keep their identities. The authoring controls
check both literal branches against the counted writes, run 32 native operand
cases and 192 wrong-width cases, and reject five altered guard proposals.
Preserve the generated archive and its exact verification run records.
A new authoring run can have different timestamps and physical seals.

```sh
cargo build --locked --manifest-path draft/build/library/Cargo.toml --example owned_linux_launcher
python3 -B "$tests/current_compiler_catalog_e2e.py" prepare "$server" "$work/base"
LLMLANG_ACTIVE_RENDERER_PACKAGES="$work/base/catalog/packages" \
LLMLANG_GUARDED_RENDERER_TEST_SOURCE="$work/guard.txt" \
  cargo test --manifest-path "$manifest" --locked --lib \
    active_frame_renderer_vector_links_use_verified_current_publications -- --ignored
python3 -B "$tests/bootstrap_current_unified_regenerate.py" compiler \
  "$server" "$work/stock" "$work/base" "$work/guard.txt"
python3 -B "$tests/current_compiler_catalog_e2e.py" publish "$server" "$work/hosted" \
  --intermediates "$work/stock" --launcher-tool draft/build/library/target/debug/examples/owned_linux_launcher
python3 -B "$tests/current_compiler_catalog_e2e.py" check "$server" "$work/replay" \
  --stage0 "$stage0" --authored "$work/hosted/receipt.json"
```

## Four verified inputs in a separately sealed self-build

Use the same tools as above from the repository root with a fresh output
directory. This is one Linux x86-64 File O0 comparison.

```sh
python3 -B draft/build/server/tests/current_compiler_widths_e2e.py \
  "$bin/llmlang-server" "$work/widths" --stage0 "$bin/llmlang-stage0" \
  --self-build-linker draft/build/library/target/debug/examples/link_bootstrap_owned
```

Ordinary MCP publishes and restores a disposable `scalar_inputs` package.
Its four exact stored bodies become additional public members of a temporary
compiler version **before** the archive is sealed. The same implementations,
signatures, semantic bodies, named bytes and contracts must survive a second
publication and Git restore. The [comparison receipt](../../build/server/tests/fixtures/compiler_widths.json)
pins the two package versions, scalar verification query, both sets of body
and public refinement obligations, shared call obligation, selected members
and Rust output. The build records the physical seed and handoff digests in
`selfbuild/receipt.json` for that run. Publication metadata can vary.

The existing hosted callable route supports these typed forms. Stage 1
rebuilds all 39 selected members and Stage 2 must reproduce the concatenation.
The original 35 emissions retain their existing digests. Both stages also
emit the four members separately from the sealed bundle. Each native driver
checks every U8 input pair for `byte_step` and the exact reverse-argument
call in `step_reverse`, plus 64 pairs each for U64 absolute difference and
I32 maximum. Reordering arguments fails the caller contract. Changing them
under the old archive identity also fails admission.

This exercises a direct implementation and required-contract ticket inside
one selected compiler version. Neither compiler accepts the independent
package as a new compilation unit. Supporting that would still require the
separate authenticated archive and entry ABI described above. The scalar
proofs are verified, the composed package remains partially verified and
the native compiler build remains unchecked. No compiler source, runtime
authority or maintained package selection changes.
