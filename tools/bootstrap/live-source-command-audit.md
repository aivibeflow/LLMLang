# Audit the live ADR-016 source-command cycle

This checkpoint covers source revision
`37f892bddf5784d157f67dae25dbc2eda120424a`, tree
`94f63ff4fc52da2d74bb5c09c2524a22435120d8`. It uses the existing native
proof entry point in
`draft/build/server/tests/bootstrap_scalar_net_projection_e2e.py`.
The live mode takes an existing native server, the complete reader
checkout at `d083ad2854822d63fdd47c87dd30e4514d8c1f13`, the reader
receipt with its adjacent bundle, Rust and gate executables, the
maintained field exporter, and the pinned `v22_runtime_input.rs`.
The independent rerun reused these inputs and Rust 1.85.1.
It did not rebuild the native daemon.

With these inputs prepared, run the original command from the pinned
checkout. Use a fresh output directory and pin the receipt and receiver
digests from their producing run.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_net_projection_e2e.py \
  "$server" "$reader_checkout" --receipt "$work/live.json" \
  --authored-lowerer-input-receipt "$carrier_receipt" \
  --authored-lowerer-input-receipt-sha256 "$carrier_sha256" \
  --live-lowerer-receiver "$receiver_rust" \
  --live-lowerer-receiver-sha256 e7c3658d473c0f7d86df0a25becdd16fa4b7a8794e4a036683d1e804567a7e50 \
  --live-field-reader "$field_exporter"
```

Audit the receipt against the exact Git tree and its expected hash.

```sh
PYTHONPATH=tools python3 -B -m bootstrap.native_live_receipt \
  --checkout "$PWD" --receipt "$work/live.json" --receipt-sha256 "$live_receipt_sha256"
```

The audit compares the two measured generations at O0 and O3. It checks
the four producer links from the preceding producer, the 19 launcher
projector links from the current producer and seven launcher runtime
links from the preceding launcher. It checks the retired-seed hash set
against the recorded warmup, generated producer, launcher, probe,
exporter and gate executables. The run's preparatory compiler modules
have separate provenance.

For the lowerer, the maintained exporter, LLMLang-authored gate and
producer form one runtime pipeline. The accepted row is 91,675 bytes,
SHA-256
`a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e`.
The producer rejects changed, truncated and oversized live rows,
along with incorrect contract, signature and dependency pins. The two
small checker and rewriter fixtures still appear in the measured
producer. The launcher has no linked row fixture.

For further omission checks, retain both `producer-O<level>-<pass>.rs`
and `compiler-O<level>-<pass>.rs` under the proof's `seed-free`
directory before it removes the temporary directory. Save the O0 and
O3 stdio `.rlib` files from the proof's native preparation and name them
distinctly. Pass that directory as `--capture` with `--rustc`. The
auditor checks the full captured bytes and compiler module spans against
the receipt. It compiles the launcher again with each module removed
and records the observed outcome. The original proof supplies each
producer module's omission and the receiver omission.

The proof covers 44 producer cases, 24 launcher projections and 22
compiler frames per measured pass. ELF hashes record process identities.
The rerun and published receipt each match generated Rust byte-for-byte
within their own measured cycle. The complete producer assembly hash
differs between those two invocations. The harness reassembles its
authenticated modules using Python set iteration. This checkpoint
makes no cross-invocation assembly or ELF reproducibility claim.
The independently relinked launchers also returned identical exit
statuses and output bytes for the 22 compiler frames in all four
pass and optimization combinations. Clean-checkout lineage and authored adoption of the shared
41-case package suite remain pending.
