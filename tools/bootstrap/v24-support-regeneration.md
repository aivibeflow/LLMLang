# Regenerate v24 compiler support in the measured package passes

This proof extends the [complete 32-definition package result](v24-complete-package.md).
The measured executable emits three additional support definitions via
the package launcher's authenticated support operation.

    project-v24-support SNAPSHOT PACKAGE ROLE SOURCE_SHA256 SIGNATURE BUILTIN SYSCALLS STDLIB

Stdin supplies the exact authored support body and stdout carries the
complete linked Rust definition. The launcher validates the snapshot,
package, dependency order, role, source digest and signature before
calling its authored scanner. The descriptor is immutable byte data.
It does not contain executable Rust modules or emitted Rust templates.
An arbitrary body carrying the same arguments is refused.

The three support bodies are derived inputs with explicit source
identities. They have their own body digests and linkage symbols in the
receipt. The derived bodies do not introduce new stored SPG identities.

| Role | Linkage | Authenticated source |
| --- | --- | --- |
| Scanner | lower_authenticated_source | The v24 stored rewriter 184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9, with the current package's authenticated call operands and pinned ABI headers. |
| Full lexer | v24_lower_full | The authored lexer at 0a7c2be794d52a2c090846292635f5bbfad04388 adapted to the byte-vector ABI for the exact full-lowerer 820eee7c… frame. |
| Package launcher | llmlang_package_entry | The bound x86-64/Linux entry d96ac9d1… plus the exact package frame manifest and the authenticated support operation. |

The pinned Stage 0 oracle supplies immutable signature/type information
and host/runtime scaffolding. The assembler removes its 32 active
package function bodies and the old main before composition. The
bootstrap support definitions are produced by the archived authored
rewriter and the prepared scanner. Pass 2 receives the support bytes
actually emitted by Pass 1. The linked witness receives the support
bytes actually emitted by Pass 2. The compiler loader keeps those
origins separately from Rust byte equality. Removing each live support
definition must fail linkage.

The frontend input is the matching native proof published at
64c6c91cea391ee4a5ca3fa612b704c5e0311213. Its first archived authored
warmup produces the route gate and retires before frontend measurement.
The second frontend pass links the first measured producer's emitted gate.
This package proof verifies those gate artifacts and their ancestry,
runs each pass's matching authored exporter, and links its matching
admission module. The gate runs upstream in the frontend producer,
separately from the package support regeneration. The measured package
inputs use the authored exporter. Host argv and SHA-256 remain declared
runtime inputs.

## Reproduce

Run the [complete package command](v24-complete-package.md) with the
native gate-regeneration proof directory and its receipt SHA-256 as the
FRONTEND inputs. Add --baseline BASELINE, where BASELINE is the receipt
of the published complete-package proof before support regeneration.
The pinned baseline checks exact Rust for all 32 package definitions.
The runner also checks whole linked Rust parity, support omissions,
negative support requests and the 27 previous raw runtime cases.

This is a measured package and support cycle with declared preparation.
The clean-checkout gate remains separate.

## Recorded result

Each O0 and O3 pass emitted 32 package definitions and the three
support definitions. All 32 package definition hashes matched the
pinned prior receipt. The complete linked Rust was byte-identical in
both passes at both optimization levels. Each pass returned status 1
with empty stdout and stderr on 85 malformed requests, including 15
support requests. The linked witnesses matched all 27 raw runtime
results, including the 22 semantic cases. Removing any of the 35
requested definitions or the row admission module failed linkage at
both optimization levels. The 35 shared bootstrap tests passed.

- Linked Rust SHA-256 `8ab974aad92e38f38b0bad98003ef1158a63126783be261810d10c69aceedf45`
- Measured receipt SHA-256 `37a378e66368d6eac359038ddcc662279cfc19026315b82c233944bd4fce8c48`
- Frontend receipt SHA-256 `eb7ae2390030102979101401c873721201659599814ac4c271a404509f0688ae`
- Preparation policy receipt SHA-256 `b217fe15c94b6d89d39bc915a6780e09f09687e8e3d9f74017d466bc381c641b`
- Baseline receipt SHA-256 `3e8f5437ef6cc64a3e2b9ed4094521f2aa5ad840b6029c8a945edcf0add3aded`
