# ADR-016 Stage 0 Rust emitter

Use Rust 1.85.1 with the `x86_64-unknown-linux-gnu` target, a Linux x86-64
host, and the host C compiler and linker. Prepare the dependencies from
[Cargo.lock](Cargo.lock) once with `cargo +1.85.1 fetch --locked --manifest-path
draft/build/server/Cargo.toml`. From the repository root, build and emit
with the prepared inputs.

```sh
cargo +1.85.1 build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-stage0
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/spg-package > generated.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu --crate-type rlib generated.rs
```

The input directory contains `package.json`, `manifest.json`, and the
canonical SPG tables for one snapshot with a selected binding version.
The `functions.json` dump can help inspect the source. Stage 0 reads the
SPG records, validates the snapshot and function bodies, resolves the
selected bindings, then writes a Rust translation unit to stdout. It
reports input errors on stderr, exits nonzero, and emits no source for
rejected input. Invoke `rustc` separately on successful output.

This profile accepts dependency-free edition 2.5.8.1.1 libraries with
portable bindings and synchronous checked scalar functions over `Bool`
and fixed-width integer types. It supports the existing scalar control
flow, comparison, checked arithmetic, and exact scalar calls.
Checked scalar functions return Rust `Result` with `LlmlangError`.
Arithmetic overflow and division by zero remain distinct outcomes across
Rust optimization levels. The scalar `try_arithmetic` profile emits
`Option` with overflow mapped to `None`. Find an export's Rust symbol
by prefixing its selected implementation hash with `llmlang_source_`.

The library profile rejects foreign imports and exports, local constants and
records, and proof-dependent lowering such as `total_scalar`.

## Translate the compiler kernel

The executable profile uses the existing hosted Linux x86-64 Rust backend.
The default profile admits one public binding for ordinary `main` and
safe synchronous local source. The hosted profile also accepts multiple
public bindings when the caller supplies the exact selection described
below.
It uses the checked-in `builtin`, `syscalls`, and `stdlib` snapshots and
the normal native graph validation and verification gates. Provide Z3 4.13.3
through the `Z3` environment variable or on `PATH` for the native build's
byte-sequence checks.

For the compiler kernel, prepare a directory with copies of the four
canonical SPG directories and a file named `stage0-bundle.json`.
All paths in the index are relative to the bundle and must resolve within it.
Use the root package's snapshot ID from its `package.json`. Keep system
snapshots in dependency order.

```json
{
  "profile": "llmlang.stage0.linux-x86_64.v1",
  "package": {
    "path": "bootstrap_scalar",
    "snapshot_id": "c95714c74986c4e26be49b15fcc712f501fdf3ca4eb3dc4f6c0d6d2dceac3fae"
  },
  "dependencies": [
    {
      "path": "builtin",
      "snapshot_id": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"
    },
    {
      "path": "syscalls",
      "snapshot_id": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661"
    },
    {
      "path": "stdlib",
      "snapshot_id": "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c"
    }
  ]
}
```

Pass the absolute bundle directory as the single CLI argument. The generated
Rust uses the hosted Rust linker and standard library.

```sh
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/bundle > stage1.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu -C overflow-checks=yes stage1.rs -o stage1
python3 -B draft/build/server/tests/stage0_kernel_e2e.py draft/build/server/target/debug/llmlang-stage0
```

### Select the public bindings of a hosted kernel

Pass `--binding-selection` with a JSON file when the authenticated hosted
snapshot has several public interfaces. This input is separate from
`stage0-bundle.json`, so the maintained reader can check the same bundle.

Use `entry_point` to name the package's ordinary `main`. List each public
interface from the snapshot's selected binding version once under
`bindings`, with its exact implementation and required contract hashes.
This option accepts one exact Linux x86-64 binding per interface. The root
and dependency snapshots are still loaded and authenticated before
emission.

The version 14 compiler snapshot
`fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d`
uses this selection:

```json
{
  "entry_point": "bootstrap_scalar.main",
  "bindings": [
    {
      "interface": "bootstrap_scalar.main",
      "implementation": "97780a27183ca557d43a57d5a957e5306ee8831f4522be2cb389c280a2087182",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    },
    {
      "interface": "bootstrap_scalar.run_frame",
      "implementation": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
      "required_contract": "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    }
  ]
}
```

```sh
llmlang-stage0 /absolute/path/to/v14-bundle --binding-selection /absolute/path/to/selection.json > stage1.rs
python3 -B draft/build/server/tests/stage0_kernel_e2e.py /absolute/path/to/llmlang-stage0 \
  --multi-binding-kernel /absolute/path/to/v14-sources/draft/packages/bootstrap_scalar
```

Use the canonical version 14 package from
`f682269b5a4f64608e5ab5c26a2290826429e98e` for that regression. It checks
explicit selection and pin failures, confirms identical emitted Rust when
the selection order and bundle location change, and compiles and runs the
result on scalar, guard, and local-call frames.

The compiled kernel takes experimental LS1 records on stdin and emits Rust
on stdout. To rebuild itself in Stage 2, it needs package and snapshot
admission, binding and dependency resolution, and lowering for its own
function calls, branches, loops, slices, byte buffers, and I/O. Its current
LS1 instruction set covers straight-line checked scalar arithmetic.

## Translate the freestanding SPG reader

Use bundle profile `llmlang.stage0.linux-x86_64.freestanding.v1` for
the LLMLang-authored `bootstrap_spg_framing` reader. Prepare its canonical
SPG snapshot as the bundle's root package. Use the same three system
snapshot IDs and dependency order as the hosted bundle. Supply the
reader's own snapshot ID from its `package.json`, and resolve the Z3
4.13.3 executable through `Z3` for native verification. Stage 0 applies
the same package validation and safe synchronous source checks to both
executable profiles. It checks that the backend produces the runtime
selected in the bundle profile and that the output requires no extra
native link inputs.

Build emitted Rust with the Linux x86-64 native backend's freestanding
flags. Set `bootstrap_linker` to the absolute path of the declared
linker driver.

```sh
draft/build/server/target/debug/llmlang-stage0 /absolute/path/to/reader-bundle > reader.rs
rustc +1.85.1 --edition=2021 --target x86_64-unknown-linux-gnu \
  --crate-type bin --crate-name llmlang_native \
  -C target-cpu=x86-64 -C debuginfo=2 -C overflow-checks=yes \
  -C panic=abort -C relocation-model=static -C link-arg=-nostartfiles \
  -C link-arg=-static -C "linker=$bootstrap_linker" reader.rs -o reader
./reader < draft/packages/stdlib/functions.dump
```

To check the complete path, build the Stage 0 binary as above and run the
smoke test with `readelf` available. Pass the canonical reader package
from the reader checkout.

```sh
python3 -B draft/build/server/tests/stage0_spg_reader_e2e.py \
  draft/build/server/target/debug/llmlang-stage0 \
  /absolute/reader-checkout/draft/packages/bootstrap_spg_framing \
  --linker "$bootstrap_linker"
```

The smoke test checks byte-for-byte repeat emission, profile and dependency
pin rejection, and a binary with no ELF interpreter or shared library
dependencies. It feeds the checked-in `stdlib/functions.dump` to the
reader and expects status 0. It then removes the final byte of the dump
and expects status 1. Both cases must produce empty stdout and stderr.
These checks cover the seed-built reader's dump framing and decoding.
Stage 2 additionally requires typed row and snapshot admission, binding
resolution, and compiler lowering.
