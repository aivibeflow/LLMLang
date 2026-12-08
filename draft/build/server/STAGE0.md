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

The profile rejects executable entry points, imported packages, foreign
calls and exports, constants, records, and proof-dependent lowering
such as `total_scalar`. The emitted code uses the existing native runtime
definitions. This prototype implements the host translation step of
Stage 0. Building a compiler authored in LLMLang and replaying its
output are separate Stage 1 and Stage 2 milestones.
