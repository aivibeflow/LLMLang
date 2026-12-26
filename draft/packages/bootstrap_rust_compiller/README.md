# Linux bootstrap compiler

Use the unified-conformance server on Linux x86-64. Import the published
[builtin, syscalls and stdlib](../profiles/linux-framing) in that order,
then import this directory. Build by package name with target
`linux-x86_64`, the expected VersionHash and the exact import below.

- VersionHash `316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d`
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
is 813,996 bytes. The two resulting processes each emit the same 630,611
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
Rust was 813,996 bytes, the prepared runtime 194,492 bytes and the owned
module 630,611 bytes. Both generations rejected nine altered bundles on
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

The host checks these pins before passing the exact original MCP submission
to each compiler's `project-guard` and `project-helper` commands. The commands
check the supplied keys against the frame. They do not authenticate arbitrary
source against an ImplHash. The stored canonical form uses `(length < capacity)`
and `1i32`, while the projector accepts the submitted `length < capacity`
and `1_i32`. Both stages reject the canonical frame, mismatched keys, an
unsupported operator and truncation. Each produces the expected LSX and
401 identical Rust bytes for the submitted source. Rustc links the Stage 2
output directly with a driver that checks 49 pairs including signed extremes.

Whole-package compilation remains sealed. The file and member checks in
[`compile_members`](../../src/server/bootstrap_package_runtime.rs) require
the compiler's own exact archive. Both stages reject the independently
restored package bundle. This exercise covers a new source within the existing
I32 projection grammar. It does not provide general archive compilation or
change the compiler's conditional verification status.

## Authoring

Use fresh paths for each phase. The stock launcher is an intermediate
comparison. Only the hosted launcher is selected in this publication.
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
