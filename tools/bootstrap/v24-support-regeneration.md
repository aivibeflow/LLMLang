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

## Checkout source and enclosing-run preparation

The exact scanner, full lexer and package launcher bodies are now stored
under [v24-support-source](v24-support-source). The runner authenticates
all three source byte streams before opening the output directory. The
scanner maps authored forms and authenticated call operands into Rust.
The full lexer tokenizes and emits the bound full-lowerer definition.
The package launcher authenticates requests and dispatches them to the
compiler. These are compiler logic outside the 32-definition v24 package.
The scanner derives from the stored rewriter row, which is also outside
the bound 32-definition closure. The other two derive from the
full-lowerer lexer and bound entry sources listed above.

The SPG publication command wraps the same checked bytes in three
portable functions that return static byte slices. These carrier
functions have their own SPG identities. Their typed SPG bodies contain
the support source as byte data. The measured support compiler consumes
the checked source bytes directly.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_support_source \
      --checkout "$checkout" --bundle "$bundle" --server "$server" \
      --z3 "$z3" --output "$source_publication"

The command uses a pinned existing MCP server and Z3. It checks the three
source digests, dependency snapshots, exact carrier rows, resulting
snapshot and the receipt digest covering all 47 package files. The
published SPG snapshot is
`fe8740b28396d822736650267aff0ef1cfecbc59326605f598016cf5d3188594`.
The receipt SHA-256 is
`c596b84af60f2d5bfe2f568a572d4fa5e78baeae3cf1a8d078a4938e89f096c6`.

To use outputs generated by the enclosing run, pass the published
frontend directory next to its live receipt. The proof checks that the
live receipt is the one named by that frontend and that the second live
producer linked the first live producer's emitted rewriter. It relinks
that exact verified rewriter span for initial support generation and
retires the warmup executables before package measurement. Pinned Stage
0 regenerates the ABI oracle in the same output directory. The package
assembler removes the oracle's active compiler definitions before
linking. The comparison hash table contains the 32 prior output hashes.

    PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=tools python3 -m bootstrap.v24_link_row_policy \
      --checkout "$checkout" --bundle "$bundle" \
      --frontend "$live_root/v24-frontend" --frontend-sha256 "$frontend_sha" \
      --fresh-live "$live_root/live-cycle.json" --stage0 "$stage0" --z3 "$z3" \
      --rustc "$rustc" --linker "$linker" --output "$output"

The compatibility command above still accepts the pinned earlier oracle
and policy evidence. The enclosing-run entry point uses the native
frontend and its enclosing authored outputs. This branch exercises
that interface against the recorded native live run. A complete cold
orchestration that generates those native artifacts and invokes the
package proof in one run remains a separate check.

SPG republishing produced byte-identical package directories under
Python hash seeds 17 and 91 from different worktrees. Appending one byte
to the full lexer caused both commands to return status 1 before
publishing a receipt.

Two executions of the enclosing-run entry point used different
worktrees and Python hash seeds 29 and 91. The complete measured
compiler and witness Rust matched across those paths, both passes and
O0/O3. The witnesses each matched 27 raw cases and rejected omission of
each of the 35 emitted definitions. The shared 35 conformance tests
passed.

- Linked witness Rust SHA-256 `8ab974aad92e38f38b0bad98003ef1158a63126783be261810d10c69aceedf45`
- First package receipt SHA-256 `52ccf4bf5738b5d37037e8b4bf2fb4b2985253f3dbfd00a2eac7d9e32f5cedf6`
- Second package receipt SHA-256 `ff1ade7db676ff8a5953b6b8dfa3a13fafd7724178e49094dc85c5b28dfe01ab`
