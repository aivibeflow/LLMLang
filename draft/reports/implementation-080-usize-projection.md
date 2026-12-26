# U148 and U149 · Fixed-size callback diagnostic

Base `b9beb99bca60e6c70b6565e86fe520615d2ef465`. The
[cast audit](implementation-080-wave11-word-casts.md) found an incorrect
target requirement in `dependency_upgrade/effects.rs::intermediates`.
Under [ADR-080](../adr/080-target-abi-word-integers.md), `USize` is
unsigned and fixed at 64 bits. The diagnostic now says
`unsupported callback intermediate type USize (fixed 64-bit)`.
The callback fragment still refuses the operation. The internal `usize`
tag, historical source spelling, signature rules, foreign boundaries and
target-dependent `IWord` and `UWord` rules are unchanged.

## Selected publications

Both publications import the same `linux-framing/builtin`. Each must
be loaded in its own catalog. The following paths are relative to
`draft/packages/profiles`.

| Syscalls directory | VersionHash | Changed summaries | New function_features.pb SHA-256 |
| --- | --- | --- | --- |
| linux-framing/syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` | 3 of 9 | `7bafce1b10b38f71d07d8d4e24c1da44436cc72f3503c897b5d86634667a3b7f` |
| linux-descriptors/syscalls | `d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1` | 8 of 14 | `82054bf4b85c0b77d80f27a0de3a0a9f33e3d1dd1347ea66c4633c10ab397fd8` |

The shared three are close, fcntl and lseek. The descriptor selection adds
dup, dup3, fchmod, fsync and ftruncate. These are 11 occurrences of eight
implementations. Only the diagnostic differs between the baseline and
new feature rows. Their keys, analysis contexts, incomplete status and
absent direct features agree. Both former indexes failed ordinary import.
Fresh imports with only this derived file omitted in private copies
regenerated identical bytes on File and SQLite. All other files matched.
The MCP test pins full pre-change raw table digests including the 9 and 14
compatibility obligations. Neither syscall package contains verification
runs. No version, contract, binding, manifest, BodyHash, ImplHash or table
index changed. No row became obsolete.

## Which evidence changes

`publication.rs::capability_graph_in` hashes selected summaries, including
their diagnostics. The [per-directory fixture](../build/server/tests/fixtures/usize_feature_graphs.json)
records the affected ImplHashes and both Linux x86-64 graph digests.
The Rust test uses the production target walk over the five profiles
selecting these packages and skips the unrelated libm selection.
It computes the previous digest by substituting the prior diagnostic
only in a private copy of the graph. Direct before and after builds also
confirmed the two syscall digests. This is a graph inventory, separate
from solver verification and native execution.

| Roots | Count | Changed selected summaries |
| --- | ---: | --- |
| Both variants of applications 0001, 0002, 0003 and 0010, plus both variants of bootstrap compiler, framing and stdio | 14 | close, fcntl |
| Five stdlibs and the framing syscalls package | 6 | close, fcntl, lseek |
| Core libc | 1 | close, lseek |
| Descriptor libc | 1 | All descriptor changes except fcntl |
| Descriptor syscalls | 1 | All eight |
| Both 0009 selections, builtin, balance_ops and calculator_ops | 5 | None |

Invalidate old graph-dependent build and eligibility receipts for the 23
changed roots. Recompute any refinement consuming the changed digest.
The two 0009 graphs call only write in syscalls. Each retained its own
digest and refused the other selection's build inputs despite equal
application VersionHashes. Previously published historical wave reports
remain bound to their original binaries and inputs.

## Focused reproduction

From repository root, build the unified-conformance server and run

```sh
export PYTHONPATH=draft/build/server/tests
b=draft/build/server/target/debug/llmlang-server
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib usize_feature_consumers -- --ignored
python3 -B "$PYTHONPATH"/unified_usize_projection_e2e.py "$b"
python3 -B "$PYTHONPATH"/unified_target_word_e2e.py "$b" --qemu-i386 "$(command -v qemu-i386)"
python3 -B "$PYTHONPATH"/current_word_inventory.py
work=$(mktemp -d)
python3 -B tools/bootstrap/current_core_providers.py "$b" "$work/core"
for store in file sqlite
do
  python3 -B tools/bootstrap/check_linux_descriptors.py "$b" "$work/descriptors-$store" --store "$store"
done
```

For explicit reissue, run `tools/bootstrap/rebuild_function_features.py`
with the binary, a fresh output directory, then two `--package DIRECTORY VERSION`
pairs in dependency order. Use the builtin and syscall pins in
[maintained_feature_profiles.json](../build/server/tests/fixtures/maintained_feature_profiles.json).
Repeat separately for the other selection.

The core and descriptor replays retained exact proof fields and refreshed
the consumed archive and build fingerprints. Both stores refused stale
inputs and retained the existing read_exact and loan gates. Linux native
builds remain unchecked. The target suite also checked x86-64 and emulated
i686 word limits, overflow and stale ABI evidence. The wire audit covered
625 unified rows, 640 bindings and 663 indexes. No Darwin or release
matrix was run.

## Derived build fingerprints and compiler bundle

The [core fixture](../build/server/tests/fixtures/core_publication.json)
and [descriptor provider receipt](implementation-080-linux-descriptors.json)
consume build fingerprints and archive checksums. The latter calls the
non-history archive checksum `semantic_files`. It includes the sidecar
even though it is outside the selected manifest preimage. Previous wave
snapshots and the fixed historical `expand_size_catalog.py` input archive
retain their old digests. Reissue private copies before current admission.

The [descriptor consumers](implementation-080-descriptor-consumers.json)
check exact native bindings and proof summaries for the 43-row stdlib
and applications 0001, 0002, 0003, 0009 and 0010. The
[bootstrap](implementation-080-descriptor-bootstrap.json) and
[executable](implementation-080-descriptor-executables.json) receipts
also fingerprint build inputs. Recompute the two stdio optimization
levels and both 49-binding compiler and 73-binding framing variants at
O0. The application and bootstrap fixtures can be checked using
`tools/bootstrap/check_descriptor_consumers.py`,
`check_descriptor_bootstrap.py` and `check_descriptor_executables.py`.
This lane used targeted replay of shipped inputs, without reauthoring
the applications or compiler.

`bootstrap_package_entry.rs` includes the size and digest of every
bundle file in generated Rust. Both compiler builds therefore change
`generated_source_sha256` as well as `capability_graph_digest`.
The descriptor compiler built on the base reproduced
`e0696fe32c33a78f834789886952b581d6671aa42bf3be7067ff744c04fc1a51`.
Both updated stores produced
`7e0ac060a7ded7da137a2a7ebdfdbd56d170f2ba715cfaf8280db3e4f0f12b7b`.
The remaining input fields agreed exactly. To check the bundle boundary,
use each of these three builds with `--check-package BUNDLE VERSION` on
each of their clean Git bundles, using the matching package VersionHash.
Only `syscalls/function_features.pb` changed. The old build accepted the
old bundle alone. Both current builds accepted both new bundles and
rejected the old one. This is a native compatibility observation.

The ordinary compiler's clean File and SQLite builds and independent
Stage 0 agreed on 814,450 Rust bytes, SHA-256
`541d6a996be30df6133053422a7988df8f47e0231514cabc920cda135f3c31b1`.
Substituting just the old syscall sidecar length (4,079 instead of
4,100) and its digest in a disposable copy of that seed reproduced
the previous seed hash. The launcher proof fingerprint stayed
`b0fc3466d9cabcc17cf4574bbed3124a893c0802eafdd4b8cca8df3e258cdb1c`.
The [same-revision hosted check](../packages/bootstrap_rust_compiller/README.md#same-revision-self-build)
uses the new seed and 194,511-byte runtime. The updated
[self-build receipt](../build/server/tests/fixtures/compiler_selfbuild.json)
changes only seed, runtime and handoff. The 35 owned member hashes
and the 631,525-byte owned output remain the same. Stage 2 reproduced
the output twice. This is the restricted hosted check, with no extension
of the compiler input language or verification authority.
