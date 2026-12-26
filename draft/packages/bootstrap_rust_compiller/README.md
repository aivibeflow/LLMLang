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

The 35 functions have 63 stored obligations and 10 verification runs.
One [frame-layout certificate](../../reports/implementation-073-075-frame-offsets.md)
covers the selected scan's bounded arithmetic and exit condition.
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
is 813,993 bytes. The two resulting processes each emit the same 630,611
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
