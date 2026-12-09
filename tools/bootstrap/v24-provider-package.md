# Collect the complete authenticated v24 package

The verified [field-scanner dispatch](v24-package-dispatch.md) remains
independent. This runner derives the exact 32 linked declarations from
the v24 package directory in the pinned source revision
37f892bddf5784d157f67dae25dbc2eda120424a. It verifies the checked-in
entry and run-frame bindings on x86-64/Linux, seals the package and its
dependency bytes against Git, and exports each row through the maintained
reader. Requests are ordered by implementation ID. The environment uses
the existing pinned Bubblewrap transport.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_provider_package \
      --checkout "$checkout" --bundle "$bundle" --reader "$reader" \
      --authenticate-only --output "$output"

BUNDLE contains the pinned bootstrap_scalar, builtin, syscalls and stdlib
directories. The output is a request receipt. It identifies the bound
entry, signature, linked name, full frame size and digest for each row.
It also covers the 125,128-byte full-lowerer frame and records the reader's
silent rejection of wrong signature and snapshot pins. This mode does
not run a compiler.

## Linked provider contract

Complete mode takes an authored provider already linked into the
measured compiler. The compiler's command and stdout contract are the
same as the field proof.

    project-v24-module SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE BUILTIN SYSCALLS STDLIB

Stdin carries the full authenticated selected frame. An accepted frame
emits one complete Rust definition with the package linkage symbol.
Wrong row content, signature, dependency pins or platform return status 1
with empty stdout and stderr. Native owns the linked selected-row
policy. This collector does not provide an alternative validator or
lowerer.

Replace --authenticate-only with --provider RECEIPT
--provider-sha256 RECEIPT_SHA256 and add the existing --previous,
--closure, --captures, --rustc, and --linker inputs from the
[two-stage harness](v24-two-stage.md). The provider receipt scope is
adr016-v24-authored-selected-row-package-launcher-v1. It declares
provider_revision, package_source, snapshot, entry, platform,
dependencies, operation, frames_sha256, full_frame_sha256 and
full_rust_sha256. The frames digest covers the concatenated selected
frames in request order.

Beside the receipt, the O0 and O3 directories each contain compiler,
compiler.rs and selected-row-provider.rs. Their exact hashes are in the
matching levels record under compiler_elf_sha256, compiler_rust_sha256
and provider_rust_sha256. The collector requires the pinned provider Rust
to appear in the pinned measured compiler source. Missing evidence
silently exits 1 before any output directory is created.

With valid evidence the runner sends all 32 rows to both saved
compilers, verifies one emitted linkage definition per request, checks
the published full-lowerer bytes, and compares raw per-module and
assembled Rust across optimization levels. It links only the emitted
definitions with the existing host-only scaffold and runs the prior
runtime and omission checks. It writes a distinct one-pass receipt only
after all the checks succeed. Two-stage evidence requires the separate
same-source rebuild.

## Recorded preflight

The maintained reader exported all 32 linked rows and rejected both
wrong-pin controls. The collector refused a missing provider, a changed
syscalls manifest, and an unrelated real tool receipt. All 15 shared
bootstrap controls passed.

- Ordered frame set SHA-256 5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6
- Bound entry d96ac9d1… frame size 4,625 bytes
- Full lowerer 820eee7c… frame size 125,128 bytes
- Local request receipt SHA-256 793d3081c910bafb0151faba33c1d38de8a4617c053b28a5fea93a558b27b1f1

The complete compiler path remains pending the authored provider linked
into a measured v24 executable. No package Rust emission or Stage 2
success was measured in this run.
