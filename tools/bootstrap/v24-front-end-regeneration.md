# Regenerate the v24 route gate and front-end policy modules

The three stored policies have the exact signature
`(input: ByteSlice) -> ByteVec`, signature ID
`c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2`,
and plain contract
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
Their direct dependency snapshots are builtin
`d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f`
and stdlib
`8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c`,
in that order. These are the policy source dependencies. The v24 package
being compiled has its separate builtin, syscalls and stdlib pins.

| SPG package | Snapshot | Implementation | Eight-field frame SHA-256 |
| --- | --- | --- | --- |
| [bootstrap_v24_spg_export](v24-spg-export-spg/functions.json) | `85c84c4b772cc49cd6a7c79c95da56b9e89ef2d571dea93827b6ecf136b79dcb` | `007cf0386cdbe058a864468195f69ce1ac4c9fb2980da5e7ff6acfad7e1b46f0` | `ca375036fd158b1204ce858b0138c7cb586d3918a3c339c9bbaffde1e0e3e607` |
| [bootstrap_v24_row_policy](v24-row-policy-spg/functions.json) | `5ad467db01b1d87969a5375cef8466e960402f1d86b3c8ad4b6b2c1dc2674aa4` | `ad46d2129bace8c369cc3e1f0aea2fca60e35f3bad0b51392b8bc5a7c8be6c11` | `89f542379c906b38bbdf350264beee5c97300fbe6060d1f92498ea371cef65ef` |
| [bootstrap_v24_frontend_route_gate](v24-front-end-route-gate-spg/functions.json) | `24cd11e91fbed95126b78a0b13e8744aed005284122792917bd6801929e96d71` | `b0c894ff72357b43b9a107308b9c0d3ba13167491fdfca5bc38396e2efee9a0e` | `5fff844fcec911562601cbdf330fc91dd59ddccd65ddfde4be0bab394b31e2b9` |

## Measured producer and host boundary

The runner verifies the complete Pass 1 and Pass 2 Rust captures at O0
and O3 against the live receipt. It relinks each capture with an
additional stdin operation. The original command remains callable as
before. The new path invokes the captured LLMLang rewriter from inside
the full producer executable.

    project-v24-front-end-policy SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE BUILTIN STDLIB

Stdin holds the exact selected SPG frame. The host copies argv and
bounded stdin bytes, computes their frame SHA-256 via the immutable
measured archive, and writes stdout. The authored gate checks the
request, digest, row fields and signature and sends the admitted source
to the captured rewriter. Checked-in SPG dumps supply the source. The
verification runner uses the existing portable SPG decoder as a
build-time oracle for the three exact input records.

The gate is compiler policy. It decides which implementation can reach
the rewriter and provides the admitted signature and source. Its own
row pin is supplied in an immutable, 164-byte link descriptor, avoiding
a source hash that depends on itself. That data contains the package
snapshot, implementation ID, binary row SHA-256 and frame length.
The host adapter prepends the descriptor in memory. Command-line
arguments and stdin cannot replace it. The authored gate compares
the requested identity, argument pins and observed row digest.

Each optimization level has one warmup. The archived LLMLang rewriter
emits a gate from the exact stored row's body, and its warmup ELF is
removed before linking Pass 1. The full Pass 1 producer invokes the
public route with the complete authenticated gate frame. Pass 2 reads
the gate definition emitted by the measured Pass 1 ELF, checks its
hash, and links it. Pass 2 invokes the same public route to regenerate
the gate again. Both passes also regenerate the exact exporter and
admission packages. The receipt distinguishes the initial warmup from
the measured producer-to-producer handoff. The gate needs the warmup
because it must already be linked to admit its own regeneration
command.

No Stage 0 compiler or exporter is executed in this proof. It exercises
the front-end cycle on the complete captured producers. The independent
v24 package dispatcher and linker retain ownership of package integration.

## Reproduce and compose

Use the captured producer Rust from the established live cycle and the
immutable SHA archives and prior checker frames from the corresponding
suite directory. Pass verified receipt digests and the pinned loaded
libcrypto SHA-256 primitive used by the standalone runtime adapters.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 tools/bootstrap/v24_frontend_regeneration.py \
      --checkout "$checkout" --output "$output" --captures "$captures" \
      --live-receipt "$live" --live-receipt-sha256 "$live_sha" \
      --suite "$suite" --suite-receipt "$suite_receipt" --suite-receipt-sha256 "$suite_sha" \
      --rustc "$rustc" --linker "$linker" --crypto "$crypto" --crypto-sha256 "$crypto_sha"

The result directories `O0-pass1`, `O0-pass2`, `O3-pass1`, and
`O3-pass2` each contain `exporter-policy.rs`,
`selected-row-provider.rs`, `route-gate-definition.rs` and
`front-end-policy-gate.rs`. The initial output directory also holds
`trusted-route-gate.rs`, the common immutable descriptor.
The exporter file contains the complete emitted definition with SHA-256
`9c7430f1a28b445b5b5feb810301c840904bdc2bdd2610daf7288d1f5e317360`.
The provider file is the complete emitted admission definition in the existing
linkage module, with SHA-256
`776e0d74c7aff7df08aa94e58155c6b3e0bfe1f7aeb6114740f32a39e83a573f`.
Use the existing [exporter](v24-spg-export.md) and
[admission](v24-row-policy.md) ABI. The receipt tracks each original
producer capture, its extended ELF, module bytes and separate runtime
adapter ELFs.

The gate definition Rust SHA-256 is
`df636b6c6f73df611b4ed10f0ba6e00064c4e5495269a91943955f20997a5bc3`.
All four producers emitted identical Rust for all three stored rows.
Each request passed 14 silent refusal controls per producer, including
wrong identity, wrong operation, altered frame and crossed policy row.
A Pass 2 executable with a changed immutable gate digest refused the
original gate frame at each level. Omitting any of the three modules
failed the required link. Existing checker emission matched the live
receipt, and each linked exporter/admission pair passed the exact
entry and full-lowerer frames and refused a wrong signature.
