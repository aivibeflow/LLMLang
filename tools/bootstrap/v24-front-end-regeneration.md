# Regenerate the v24 front-end policy modules through the public producer

The two stored policies have the exact signature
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
build-time oracle for the two exact input records.

The additional gate is prepared by running the archived LLMLang
rewriter on the gate's authored source. It belongs to this test
extension and is recorded separately from the two modules emitted by
the full producer. No Stage 0 policy compiler or exporter runs in the
measured path. This proof does not establish that the complete v24
package launcher regenerates or links the preparation gate. It leaves
the independent package dispatcher and linker untouched.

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
`O3-pass2` each contain `exporter-policy.rs` and
`selected-row-provider.rs`. The first file is the complete emitted
exporter definition, with SHA-256
`9c7430f1a28b445b5b5feb810301c840904bdc2bdd2610daf7288d1f5e317360`.
The second is the complete emitted admission definition in the existing
linkage module, with SHA-256
`776e0d74c7aff7df08aa94e58155c6b3e0bfe1f7aeb6114740f32a39e83a573f`.
Use the existing [exporter](v24-spg-export.md) and
[admission](v24-row-policy.md) ABI. The receipt tracks each original
producer capture, its extended ELF, module bytes and separate runtime
adapter ELFs.

The four producers emitted identical raw Rust for each stored policy.
Each policy request passed 13 silent refusals per producer. Existing
checker emission matched the live receipt. Omitting either emitted
module or the preparation gate failed the required link. Each
producer's linked exporter and admission pair passed the exact entry
and full-lowerer frames byte-for-byte and refused a wrong signature.
