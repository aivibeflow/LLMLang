# ADR-016 clean-checkout acceptance checkpoint

The inventory uses the same package pins and process contract reader as
`bootstrap.native_example_cases`. It reads the pinned v22 fixture tree
`45e67021fc940288d39cedc54ad9c3cd744fb19e` at
`fb587274bde200c462db2ff2cacdd25fd4098f7b`. It uses Git objects for the
three examples and the pinned `builtin`, `stdlib`, and `syscalls` packages and requires no previous compiler, receipt, or target
directory. Prepare the Git objects before disconnecting the network.

```sh
git fetch --no-tags origin fb587274bde200c462db2ff2cacdd25fd4098f7b
PYTHONPATH=tools python3 -B -m bootstrap.native_clean_inventory \
  --checkout "$PWD" > adr016-example-inventory.json
```

Exit 1 means the fixture tree was verified and acceptance is blocked.
The JSON includes all 41 checked-in cases, package and file hashes,
`passed: false`, and an empty stage invocation list. Exit 2 means the
inventory itself could not verify its inputs. This command never runs a
compiler.

## Build inputs and existing prerequisites

This audit pins the published v24 linked-fixture proof at
`af788c56e35c086f0e92804a859f3d6bef144a35` and its compiler source
`c4fcd134c24bfb78ab421ee99313b4bfae37500d`. The input categories below
apply to that profile.

| Step | Required before the current command | Clean-machine treatment |
| --- | --- | --- |
| Host and source preparation | Rust 1.85.1, target standard library, declared Linux x86-64 linker/sysroot, offline locked Cargo dependencies, Git fixture objects, Z3 4.13.3 and bubblewrap for these proof commands | Pin the executable bytes, runtime libraries, flags and source tree. Boogie 3.5.5 is used by the native seed Calculator baseline. |
| Authenticated bundle | `native_source_bundle` consumes `--seed-receipt` from the Stage 0 suite. Optional `--reader-build-receipt` reuses generated reader Rust and ELF. `verify_bundle` checks the bundle at paths recorded from the preparation directory. | Run Stage 0 and build the reader in this run, with fresh target and artifact directories. Keep receipt and adjacent artifacts at the paths just recorded. |
| Offline seed | `native_offline_seed` consumes the authenticated bundle and requires `--cargo-target` or `--reuse-stage0-receipt`. | Use an empty target and build the Rust Stage 0 with locked offline dependencies. Record seed ELF and emitted Rust as compiler artifacts. |
| v24 reference preparation | `native_experimental_lowerer` requires `--server` even with `--offline-seed-receipt`. The audited preparation called native MCP `build_package` for the SPG observer at snapshot `ca8de2a9db1c4f9891ae420f17eef895c4925bba8d892502e4b8dde2ce7d3695` and the O0 stdio archive at `8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f`. The optional O3 stdio handoff reused a pre-existing archive. | Replace or build the declared Rust preparation inputs from pinned checkout sources in the same run. The observer is seed-owned. The stdio archive is a separate runtime link input. Record its producer and digest even when derived offline. |
| v24 historical inputs | The parent validator bundle, archived v21 checker bundle and v23 active-checker evidence are supplied as receipts. The v22 authored-input receipt additionally requires sibling `authored.rs` and the recorded O0/O3 carrier ELFs. Several checks reopen absolute artifact paths. | Derive these proof inputs in the new work directory or remove each dependency where the live path supersedes it. Copying receipts or supplying the cached ELFs cannot establish clean lineage. |
| v24 warmup and measured passes | Warmup links the Stage 0-emitted checker rewriter and the first measured producer uses the initial field reader. The experiment links a 91,675-byte authored reader frame through host Rust. Direct stdin accepts at most 16,384 bytes and the whole frame is rejected there. | Attribute the initial rewriter and field reader to Stage 0. Use the direct authenticated source transport in the live proof. Record each linked module's immediate producer, Rust hash and executable hash separately. |

## Authored-stage example admission

The published native seed receipt records 5 Hello World, 9 Echo and 27
Calculator runtime matches. In the v22 gate probe, the generated reader
refused selected-field export for all three packages. The seed observer
provided the fields for the isolated gate, and all four gate invocations
per package refused with exit 1 and empty stdout and stderr. The v22
launcher also refused the first package-directory invocation for Hello
World. These are compile-gate outcomes. Calculator division by zero and
division overflow are runtime cases after successful compilation.

Before reporting the suite as passed by both authored stages:

1. Provide the same package-directory-to-Rust command for both
   executables. Its authored admission path must bind the example's
   canonical entry and its frozen dependency snapshots.
   Extend authenticated field export and the lowering/profile where
   each package actually requires it. A seed observer fallback cannot
   establish authored acceptance.
2. From a fresh Stage 0 build, derive Stage 1, then use that recorded
   executable to build the exact same compiler source and dependency
   bytes for Stage 2. Verify the two executables against those build
   receipts before using the example runner. Its two-stage mode compares
   outputs but assumes the separate lineage proof.
3. Run the existing two-stage mode below. Require the emitted Rust to
   match byte-for-byte and all 41 observations to match across stages.
   Keep compiler rejections in their own receipt. Expected program
   errors and I/O sink failures still belong to the runtime suite.
   Separately run the same compiler-positive and compiler-negative
   cases required by ADR-016.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_example_cases \
  --checkout "$PWD" --output "$work/examples-authored" \
  --stage1 "$work/stage1" --stage2 "$work/stage2" \
  --rustc "$rust_bin/rustc" --linker "$bootstrap_linker" \
  --z3 "$bootstrap_z3" --cargo-home "$cargo_home"
```

The inventory preserves the empty arguments and the exact input and
stream contracts of the priority cases.

| Case | Input | Expected runtime result |
| --- | --- | --- |
| T-0002-05 | Two empty arguments | Exit 0, stdout hex `200a`, empty stderr |
| T-0003-05 | Stdin `-7 / 2` followed by LF | Exit 0, stdout hex `2d330a`, empty stderr |
| T-0003-06 | Stdin `1 / 0` followed by LF | Nonzero exit, empty stdout, stderr `division by zero` followed by LF |
| T-0003-08 | Stdin `-9223372036854775808 / -1` followed by LF | Nonzero exit, empty stdout, stderr `arithmetic overflow` followed by LF |
