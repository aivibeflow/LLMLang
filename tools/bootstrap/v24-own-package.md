# Bound v24 own-package probe

This independent package-directory probe authenticates the exact
`bootstrap_scalar` v24 files and its `builtin`, `syscalls` and
`stdlib` dependencies against
`37f892bddf5784d157f67dae25dbc2eda120424a`. It checks the two platform
bindings and invokes the pinned offline Rust Stage 0 with the package's
actual `bootstrap_scalar.main` binding `d96ac9d1…` and its
`bootstrap_scalar.run_frame` binding. The generated seed Rust must
repeat byte-for-byte. The maintained field reader exports the complete
typed SPG rows from the staged package. No prior historical
`command_main` row is substituted.

| Retained path from the bound entry | Exact implementation |
| --- | --- |
| Native entry | `d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb` |
| Legacy checker, called by the entry | `557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0` |
| Full checker, called by the entry | `6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3` |
| Full lowerer, called by the full checker | `820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1` |
| Legacy lowerer, called by the legacy checker | `b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af` |

The probe reuses the byte-exact authored rewriter and field reader
components from both measured producer captures. The rewriter accepts
the current legacy checker's signature and emits its Rust. The host
splice removes the exact seed-generated legacy checker definition and
links the regenerated module. The small ABI bridge checks and forwards
the original legacy-lowerer call to the retained v24 implementation.
It performs no source rewriting.

At O0 and O3 the actual bound entry reaches the replacement through a
real `project-projector` guard request. Its emitted Rust matches the
unmodified Stage 0 build. Omitting the regenerated module fails the
link, and both executables reject the truncated guard frame. In a
separate replay the hybrid and seed also matched all 22 original
compiler-frame observations at each optimization level. The
regenerated checker Rust is
`d2716b86bacfa5e52dff992f18c6f30f3adfef820860ed18883ec1f319767af3`.
The package gate refuses altered binding and dependency files, and the
reader and seed refuse incorrect pins and binding selections.

The current rewriter refuses the four other closure signatures. The
full lowerer's complete frame is 125,128 bytes, beyond the existing
91,675-byte exact live receiver profile. The bound entry, full checker,
full lowerer and legacy lowerer in this hybrid still come from the
same-run Rust Stage 0 emission. The Stage 0 binary, maintained field
reader, captured measured producer Rust and stdio archives are pinned
inputs. This proof covers the actual own-package entry with one
regenerated reachable helper. Full authored-pipeline closure remains
open.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.v24_own_package \
  --checkout "$PWD" --package "$packages/bootstrap_scalar" --dependencies "$packages" \
  --output "$work/v24-own-package" --captures "$captures" --live-receipt "$live_receipt" \
  --stage0 "$stage0" --reader "$reader" --rustc "$rust_bin/rustc" \
  --linker "$bootstrap_linker" --z3 "$bootstrap_z3"
```

Use an exact copy of the four package directories from the pinned Git
tree. The historical source-command and 41-case package proofs use their
separate entry points.
