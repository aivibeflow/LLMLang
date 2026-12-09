# Authored exporter for the frozen v24 SPG bundle

This exporter replaces the SPG authentication and row-selection policy for
the exact v24 compiler package at source
37f892bddf5784d157f67dae25dbc2eda120424a and snapshot
47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37.
The standalone executable accepts the same request as the maintained
exporter.

    bundle-fields BUNDLE SNAPSHOT PACKAGE IMPL CONTRACT SIGNATURE

The output is the existing eight-field frame. Each field starts with its
four-byte little-endian byte count. The fields are implementation, source
body, contract, signature ID, architecture, operating system, declared
signature ID, and signature text. This is the input format of the
[v24 selected-row provider](v24-row-policy.md) and the independent
package compiler command.

## Authentication and selection

The runner derives the canonical file inventory from the pinned Git
tree. It includes the bundle manifest and the manifests, selection
metadata, binary dumps and indexes for the compiler package followed by
the builtin, syscalls and stdlib dependencies. The authored module
checks the frozen authority digest of those length-framed file bytes in
their prescribed order. The exact snapshot and package fields are also
checked on each request. Debug dumps are test fixtures outside the
runtime authority.

The [stored LLMLang exporter](v24-spg-export-spg/functions.json) parses
the two authenticated index files. Their
keys are storage record hashes. For each indexed offset it checks the
record's hash header and decompresses the bounded LZ4 block. It
matches the decoded implementation or signature ID, then checks the
requested contract and signature and serializes the selected fields.
The decoder caps raw records at 131,072 bytes, covering the current
124,909-byte uncompressed full-lowerer record. The proof supplies the
canonical dump and index bytes directly from the bundle directory. The
index supplies the offsets and the records supply the output bytes.

The Rust adapter performs raw positional argument framing, bounded
regular-file reads, SHA-256 and stdout. The standalone proof uses a
separately pinned SHA-256 symbol in libcrypto. The emitted exporter
accepts a trusted primitive that computes the digest over the exact
envelope bytes it passes to the policy. The stage integration can use
its declared maintained SHA-256 primitive. This profile authenticates
one frozen authority and does not compute generalized SPG snapshots
for new packages. An unlisted file has no authority over the output.

## Reproduce

Use the exact live receipt and measured Pass 2 producer Rust, a
maintained exporter executable and the approved host paths. Run with
the full frozen Git object available.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 tools/bootstrap/v24_spg_export.py \
      --checkout "$checkout" --output "$output" \
      --live-receipt "$live" --live-receipt-sha256 "$live_sha" \
      --capture "$producer" --capture-level O0 --capture-pass 2 \
      --reader "$reader" --reader-sha256 "$reader_sha" \
      --rustc "$rustc" --linker "$linker" \
      --crypto "$crypto" --crypto-sha256 "$crypto_sha"

The maintained exporter is the comparison oracle. The runner checks its
32 selected frames in implementation-ID order against the independently
recorded ordered suite SHA-256
5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6.
Both regenerated exporter executables then read the same canonical
package and dependencies and emit the same frames. The optional server
and Z3 arguments request fresh canonical publication through cached MCP.
The verifier compares the selected implementation and frame with the
stored package. It records the replay snapshot separately because the
snapshot also covers the verification-run records.
The runner saves command records, emitted Rust and separate ELF hashes.

At both levels, the verifier measured 32 byte-identical rows and 14
silent refusals, covering wrong snapshot, package, implementation,
contract and signature requests, changed indexes and dumps, and
changed dependency and bundle metadata. The exporter module Rust SHA-256
is 9c7430f1a28b445b5b5feb810301c840904bdc2bdd2610daf7288d1f5e317360.

This proof covers the standalone replacement boundary. The independent
two-generation package linker still needs to invoke it in place of
Stage 0 bundle-fields before claiming that the measured compiler stages
run without any Stage 0-produced exporter policy.
