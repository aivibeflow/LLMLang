# Read the prepared renamed v24 compiler package

This opt-in probe takes the exact `bootstrap_rust_compiller` v24 package
from Git commit `d41a2a0e7d795b2bf4f58f38e0e5180cc56f96e6`, tree
`d33032e15c332eab2015444062264a845bce3c1f`, and checks snapshot
`44ad59677d62690155e6b20e7fcd61eaabb58a4d75bc6b5222f30662cb7e5d81`.
It verifies both Linux x86-64 bindings and the pinned builtin, syscalls,
and stdlib snapshots. The 129-file authority covers the explicit bundle
declaration and the ordered dump, index and metadata inputs from all four
packages.

The probe republishes the [existing authored exporter body](v24-spg-export-spg/functions.json)
through MCP with three profile substitutions for the package name,
snapshot and file authority. The original [v24 exporter proof](v24-spg-export.md)
retains its own inputs. The [existing host adapter](v24_spg_export_io.rs)
provides bounded reads, SHA-256 through the pinned C symbol and stdout.
The authored exporter consumes the checked binary dumps and indices and
returns the same eight length-prefixed fields. Canonical JSON views from
the immutable Git source provide the independent comparison for each
field. No expected row bytes enter the executable. This is an exact
prepared-directory test. The existing singleton reader modes and file
open policy keep their separate contracts.

## Run

Use an existing compatible MCP server, its matching rustc and Z3, and the
declared libcrypto file. The source commit must exist in the checkout's
object database. Run from the branch checkout and use a new output
directory. The probe builds and links the authored module through MCP
and rustc. It does not start Cargo.

```sh
PATH="$(dirname "$rustc"):$PATH" RUSTC="$rustc" Z3="$z3" \
  PYTHONPATH=tools:tools/bootstrap:draft/build/server/tests \
  python3 -B tools/bootstrap/v24_renamed_spg_export.py \
    --checkout "$PWD" --server "$server" --rustc "$rustc" \
    --crypto "$crypto" --crypto-sha256 "$crypto_sha256" \
    --output "$output"
```

The probe writes `renamed-export.json` after both optimization levels
pass. It records the precise bindings, dependency pins, per-file and
per-frame digests, authored implementation, tool identities and observed
link inputs and executables. A prepared exporter also has the existing
field-selection CLI. `BUNDLE` is the probe's `draft/packages` output
directory and the identity arguments come from the exact profile.

```text
prepared-exporter-O0 bundle-fields BUNDLE SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE
```

## Recorded result

At O0 and O3, all 32 selected frames matched canonical bytes, including
the 125,128-byte full lowerer. Each level refused 14 requests without
stdout or stderr. Controls include a changed source token inside the
compressed function dump, another dump mutation, changed index and
binding bytes, package metadata, dependency files, and the bundle
declaration. Request controls change the snapshot, package,
implementation, contract and signature.

- File authority SHA-256 `470c61c63ae543cf529ed3ddefb84ea0574477f988df888d63879b2e05f9db0d`
- Ordered frame SHA-256 `f914bb399af750e887d9bb1539837ef066622d3d334523210c8daebb2e1d45d4`
- Largest frame SHA-256 `9dc5d186bc943a610e932125837d3b9d5eebbf6e8da59056247f752106141681`
- Local receipt SHA-256 `dc57a8513467ac82918b912faee6156e689e55182be3e85cf7e3afc025c24537`

The measurements compare the field bytes. The MCP publication snapshot,
Rust archive and exporter ELF are recorded per run. This probe exercises
the reader boundary before C11 lowering and linking.
