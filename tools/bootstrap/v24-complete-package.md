# Measure the complete bound v24 compiler package twice

This records the proof at 18e381df0b67b52fc15059d32dade5f73451a94c.
See the [support regeneration proof](v24-support-regeneration.md) for the
current command and its additional receipt inputs.

This proof uses the [partial package composition](v24-linked-row-policy.md)
as a baseline. The authored SPG exporter is published at
9f524f73bcda14e70a3d94c1724b50c79bdbe511. The separate measured frontend
proof at 88b2ffca38a5519407a2ede359b4c86620396e30 emits exporter and
selected-row admission Rust for each pass. This composition executes
the matching pass's authored exporter in read-only isolation and links
that pass's emitted admission module into its package compiler. The
current v24 package commands consume those frontend outputs. Their
own measured output set consists of the v24 package definitions.

The ordered bundle is sealed against the pinned Git tree, including the
authored exporter's exact bundle manifest bytes. Each pass's exporter
reads the bundle again and produces the same 32 complete selected frames. The
compiler checks the exact snapshot, operation, package and dependency
argv. The separately regenerated authored row provider admits the bound
entry and full lowerer. The existing field scanner stays on the legacy
route. The additional 29 definitions require the full frame SHA-256 and
exact implementation, signature and contract from the ordered exporter
manifest. This dispatch table is specific to the frozen package. It
does not implement SPG lookup or authenticate arbitrary packages.

The compiler's authored scanner and full lexer emit all 32 definitions.
After each measured pass the linker takes that pass's complete output
set and the same declared support. It does not fill missing definitions
from earlier Rust. The second measured executable runs from those first
outputs. The runner compares all raw module bytes and the complete
assembled Rust across both passes and both optimization levels. It
checks provider omission, individual definition omissions, wrong input
pins and stale body bytes, and the 27 established runtime cases.

The launcher extension, scanner, exact-frame dispatch table and
full-lexer adapter remain authored preparation inputs. The frontend
producer's route gate is separately prepared by the archived LLMLang
rewriter, with its body and Rust hashes recorded in the proof. A Stage
0-produced oracle supplies Rust ABI headers and host/runtime scaffolding.
The published frontend outputs perform snapshot and row selection in
the measured path. A cold build that regenerates the auxiliary route
and support remains open.

## Reproduce

CHECKOUT has the pinned policy, full-lowerer, exporter, and package Git
objects. BUNDLE contains the actual v24 package and its dependency
directories. FRONTEND is the published measured frontend proof directory
with its per-pass modules and executables. POLICY supplies the captured
authored rewriter executables for package support preparation.
ORACLE is seed-v24.rs from the [own-package proof](v24-own-package.md).

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_link_row_policy \
      --checkout "$checkout" --bundle "$bundle" \
      --frontend "$frontend" --frontend-sha256 "$frontend_sha" \
      --policy "$policy" --policy-sha256 "$policy_sha" \
      --oracle "$oracle" --rustc "$rustc" --linker "$linker" --output "$output"

## Recorded result

Each of the four measured passes executed its matching exporter on all
32 requests, emitted all 32 definitions and linked them. Complete Rust
matched across both passes and both optimization levels. Each pass
silently refused 70 malformed or stale requests. Both linked witnesses
matched all 27 runtime cases, including 22 semantic frames. All 64
definition omissions and both provider omissions failed linkage. A stale
frontend receipt digest failed before emission. The 35 shared tests passed.

- Ordered frame set SHA-256 5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6
- Complete linked Rust SHA-256 35e1fb967a5f3f25181016ab214fbfb4efcac5cc4bd923579e30b701eab33f59
- Same-pass frontend input receipt SHA-256 8cfb213b63468505816299711eb2bc21558d03362ba5f54a1ca3f972ff5693fb
- Complete package run receipt SHA-256 3e8f5437ef6cc64a3e2b9ed4094521f2aa5ad840b6029c8a945edcf0add3aded
