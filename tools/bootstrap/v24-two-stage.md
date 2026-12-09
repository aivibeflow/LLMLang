# Bound v24 two-generation proof

The runner authenticates the checked-in bound v24 package at
37f892bddf5784d157f67dae25dbc2eda120424a and snapshot
47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37.
It has a strict two-generation mode and two narrower controls. All modes
use the captured [31-definition closure](v24-link-closure.md) and
[legacy lowerer](v24-legacy-lowerer.md) receipts to verify their baseline
inputs. The package bundle comes from the legacy lowerer run or an exact
copy authenticated by the maintained reader.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_two_stage \
      --previous "$previous" --closure "$closure" --bundle "$bundle" \
      --captures "$captures" --reader "$reader" --rustc "$rustc" --linker "$linker" \
      --preflight --output "$output"

The preflight runs the actual bound compiler in an isolated process. It
authenticates the full-lowerer frame and the existing rewriter, checks that
the rewriter route still emits its known Rust, and requires the existing
compiler to refuse the full-lowerer request silently. A preflight receipt
reports an incomplete package regeneration.

## Standalone authored lowerer integration

Regenerate the standalone executable using the published native source at
0a7c2be794d52a2c090846292635f5bbfad04388. Give the preceding command
the options below in place of the preflight option. NATIVE is the published
runner's output directory including its receipt and both rewriter ELFs.

    --native-rewrite "$native" --native-rewrite-sha256 "$native_receipt_sha256"

The integration runs each authenticated standalone producer in Bubblewrap
with the complete 125,128-byte current frame on stdin. It checks the
124,869 emitted bytes against the published result, replaces the full
lowerer with those live bytes, and links the 32 active definitions. The
other 31 link inputs come from the previous authored closure. It checks
wrong-pin and truncated-frame refusal, omission of the full lowerer at
both optimization levels, raw Rust equality, and the 27 existing runtime
cases. It records whether the newly linked compiler can project its own
entry and full-lowerer source. This integration writes only the one-pass
receipt.

## Complete-set gate

For the two-generation proof, replace the preflight option with the
following options. STAGE1 contains compiler-O0 and compiler-O3. EVIDENCE is
the externally published receipt for those compilers accepting the full
lowerer through their own package emission operation.

    --stage1 "$stage1" --full-lowerer-evidence "$evidence" \
      --full-lowerer-evidence-sha256 "$evidence_sha256"

The evidence scope is adr016-v24-full-lowerer-emission-v1. The receipt
pins the snapshot, full-lowerer implementation, row_bytes, frame_sha256,
rust_sha256, native_revision, dependency snapshots, package emission
operation, and stage1_elf_sha256 for O0 and O3. The operation receives the
implementation, contract, signature and builtin/stdlib snapshot pins on
argv and one authenticated eight-field frame on stdin. It must emit one
complete Rust definition. The strict runner requires all 32 active
definitions plus the previously unlinked compiler rewriter 184ee038….
The bound entry emits llmlang_main, the rewriter emits
lower_authenticated_source, and each other definition uses
llmlang_source_ followed by its exact implementation ID.

The assembler strips every earlier compiler definition, including the
legacy checker module, before it can link an output. It admits the exact
host scaffold hash and enumerates its runtime dependency implementations.
The retained inputs are the host ABI and the pinned stdio, allocation and
syscall primitives. The reader authenticates frames and the host hashes
bytes for receipts. These functions do not supply compiler modules. Each
measured producer sees one current frame, its own executable, and the
three pinned dynamic loader/runtime files. No seed executable, source
cache or inherited temporary directory is mounted. There is no
per-module fallback. Missing or incompatible emission evidence prevents
a success receipt.

The Stage 1 input compiler emits all current package definitions and
rustc links its outputs into Stage 2. Stage 2 emits all the same
definitions from the same bundle and rustc links its own output into a
witness compiler. The runner compares raw module bytes and complete
assembled Rust in all passes and levels. It runs the 27 current-package
process cases for the published compiler and both generations it builds.
Each omission check requires the exact missing symbol. The previously
unlinked rewriter also has a host type assertion so its omission is
observable. This harness uses captured prerequisites and is independent
of the clean-checkout and 41-case package-suite gates.

## Verified checkpoint

A fresh run of the exact published native source used an existing
server binary. The authored entry, source body, generated producer
Rust and full-lowerer output all matched the publication. The prepared
standalone package snapshot and ELF fingerprints differed in this rerun.
Its authored-source and output parity checks are distinct from binary
reproducibility. Both linked compilers passed the 27 runtime cases and
all 64 individual omission builds across O0 and O3. The 15 shared
bootstrap conformance controls passed.

Each linked compiler projects the existing rewriter successfully.
Each refuses the authenticated own entry d96ac9d1… and full lowerer
820eee7c… with exit 1 and empty stdout/stderr through
project-launcher-projector. The missing-evidence and wrong-scope
controls produce no success receipt. The next dependency is an
authored package emission command in the actual bound compiler that
accepts those exact frames and emits linkable definitions for the
whole inventory. No two-generation success receipt was produced.

- Assembled Rust SHA-256 db5bc01a290f46ada12a6ec983aa0d3876d381919e4a1d2f002f7273af58429c
- Live one-pass receipt SHA-256 260a36569f487e02b231ee2507de7d0d059ce19f75a93ad90c8fcf00588bc905
- Recreated native producer receipt SHA-256 ab4a485edcc1e2365435aae2656f1cbade2ccc306fcbb75e34f0539b4b668f19
- Incomplete preflight receipt SHA-256 1078b273a4f95622fe459213e4c6ad33d48e648369f72abd08ce3b009047c1a5
