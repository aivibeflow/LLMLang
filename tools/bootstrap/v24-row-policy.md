# Regenerate the selected-row policy for the bound v24 compiler

The provider admits two selected records from the frozen v24
[compiler package](https://github.com/aivibeflow/LLMLang/tree/37f892bddf5784d157f67dae25dbc2eda120424a/draft/packages/bootstrap_scalar): the x86-64
Linux entry d96ac9d1… and the full lowerer 820eee7c…. The proof derives the
real package and ordered dependencies from Git tree
94f63ff4fc52da2d74bb5c09c2524a22435120d8 at
37f892bddf5784d157f67dae25dbc2eda120424a. The exact row bytes flow from
the existing reader at execution time. The policy package contains
identities, lengths, and digests of accepted rows.

## Compiler handoff

Keep the existing `project-v24-module` command and its linkage dispatch.
For the two selected identities, pass the raw command arguments and row
through the generated `v24_row_policy::admit(&[u8]) -> Vec<u8>` module
before the existing source projection. The input consists of a
four-byte little-endian argument count, followed by four-byte
little-endian argument lengths and the corresponding raw argument
bytes in order. Append the raw 32-byte SHA-256 calculated over the
complete observed stdin row, followed by that same row. The input
reader caps its read at 125,129 bytes, including one overflow byte.
The command arguments are:

    project-v24-module SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE BUILTIN SYSCALLS STDLIB

Use the maintained stage SHA-256 primitive in the compiler. The standalone
proof uses a separately pinned host libcrypto SHA-256 symbol. The primitive
must hash the exact row bytes it passes to the selected-row module.

An empty vector is a refusal. A nonempty result is the original
eight-field row, complete and unchanged. LLMLang checks the exact
command, snapshot, package, ordered dependency pins, implementation,
contract, and signature. It verifies the row digest and byte count,
then checks field lengths and identities, including the entry's
platform fields, the lowerer's empty platform fields, and the exact
stored signature text. The consumer owns the existing lowering and
emits the linkage definition. The field scanner stays on its existing
route.

## Provenance

| Component | Producer and responsibility |
| --- | --- |
| SPG exporter | The Stage 0-built maintained `bundle-fields` executable opens the bundle, checks package and dependency snapshots, selects indexed implementation and signature records, decodes SPG rows, and frames their fields. It remains a compiler-policy dependency. |
| Selected-row admission | The checked-in [policy SPG](v24-row-policy-spg/functions.json) is lowered by `lower_authenticated_source` from the captured authored producer. The standalone verifier links and invokes that emitted function at both optimization levels. |
| Raw host operations | The test adapter frames raw argv, reads bounded stdin, calls the pinned SHA-256 primitive, writes raw stdout, and maps refusal and I/O failure to process status. |
| Package launch and source lowering | The package compiler owns those operations. Integrating this provider into both complete v24 package compiler generations requires the independent launcher composition. |

The legacy v22 stdin adapter does argument and digest comparisons and
eight-field splitting in Rust. The older v24 standalone admission and
rewriter contain authored policy, and their measured executables were
built by Stage 0. This provider moves the checks into one regenerable
module with the package command's ABI. The proof retains the external
SPG exporter, so the clean v24 gate must still classify that policy as
Stage 0-built. It also leaves binding dispatch and the full package
launcher proof to the existing composition.

## Reproduce

Use the existing measured Pass 2 producer Rust and its matching live
receipt, the maintained reader, and the pinned host tools. The runner
writes the generated linkable module in `O0/selected-row-provider.rs` and
`O3/selected-row-provider.rs`, its process receipts, and separate ELF hashes to a new output directory.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 tools/bootstrap/v24_row_policy.py \
      --checkout "$checkout" --output "$output" \
      --live-receipt "$live" --live-receipt-sha256 "$live_sha" \
      --capture "$producer" --capture-level O0 --capture-pass 2 \
      --reader "$reader" --reader-sha256 "$reader_sha" \
      --rustc "$rustc" --linker "$linker" \
      --crypto "$crypto" --crypto-sha256 "$crypto_sha"

Add `--server "$server" --z3 "$z3"` to replay the policy's canonical
publication and compare the selected frame and implementation to
the checked-in one. The replay records its own snapshot because the
package snapshot also covers the verification-run records.

The [standalone proof](v24_row_policy.py) checked both O0 and O3 against
the genuine exporter stream. Both admitted the 4,625-byte entry and
the 125,128-byte lowerer byte-for-byte. Each row and optimization level
passed 21 silent process refusals, including wrong snapshot, signature,
each dependency, dependency ordering, wrong platform, changed source under the same pins,
malformed field data, cross-row
substitution, truncation, and overflow. Omitting the regenerated policy
failed linkage at both optimization levels. Emitted Rust matched across
the levels.

- Frozen policy snapshot `5ad467db01b1d87969a5375cef8466e960402f1d86b3c8ad4b6b2c1dc2674aa4`
- Policy source body SHA-256 `00a4aea6095e528fffaf646fa9d1b1c94da881d215f4fd9061c4c3d2d528233b`
- Generated Rust SHA-256 `776e0d74c7aff7df08aa94e58155c6b3e0bfe1f7aeb6114740f32a39e83a573f`
