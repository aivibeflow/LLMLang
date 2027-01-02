# RT-13 inherited file cursors under LLVM and Cranelift

**Study** `backend-effect-portability`, experiment `INHERITED-CODEGEN-02`.
Conditional executable evidence, 2026-12-25. c1 retains its historical subset
and rollback result. **c2 remains open.** No language or ABI change proposed.

The [adapter trial](../INHERITED-DESCRIPTOR-ALIAS-01/REPORT.md) separated
shared cursor identity from file identity. The [stock trial](../RT-13-TARGET-SUPPORT-EVIDENCE-MATRIX-2026-11-25.md#stock-alias-and-ordered-effect-portability-slice)
measured a local frame. Here a single MCP snapshot actually seeks and closes
inherited descriptors through foreign bindings. Can switching machine-code
generators change the byte sequence, ownership observations or rejection stage?

## Registration and method

Baseline `research/registry-completion-wave-1` at
`1233bb1dc2c38873df7735e62ec8f39e9300a982`. Before observation, a push and
`git ls-remote` on `work-1098-effect-portability-dec25` confirmed
[9f23e4c80d35c58ad2e88059b96e88c8f0b3469c](https://github.com/aivibeflow/LLMLang/commit/9f23e4c80d35c58ad2e88059b96e88c8f0b3469c).
That commit froze [protocol and literal oracle](protocol.json),
[bodies](bodies.json), [provider](provider.c), [observer](probe.rs) and
[producer](run.py). The auditor was written after observation. No protocol
amendment. ADRs 052, 073 and 076 frame ownership, imports and capabilities.

The stock server creates, edits, commits and reimports one edition
2.5.8.1.1 package, then calls `build_package` in isolated states. The
universal functions pass scalar arguments to target-specific foreign
seek and close operations. Linux resolves a static C archive, Darwin
requires libSystem. The RUSTC launcher records the unmodified generated
source digest and selects the nightly machine backend for both library
and consumer. Both share LLMLang's Rust lowering, rustc frontend and
prebuilt standard library. Neither compiler setting qualifies a second
maintained LLMLang lowering. The server requests default and opt-level 3.
The flags do not imply equivalent optimizer passes.

For each fresh child the parent passes two read/write descriptors for
the same six bytes. The Rust observer calls the generated exports for
seek, tell and close. It supplies the read and positioned read directly
via libc. The parent observes final positions through retained descriptors
and rereads the file. A single wrong field refutes agreement for that case.
The negative build control withholds only the archive.

## c2 observations per run

| Target or control | Requests | Actual stage and result |
| --- | ---: | --- |
| Linux x86-64 | 4 | Four distinct rlibs with ELF64 x86-64 relocatables, four linked consumers, 16 child executions |
| macOS arm64 | 4 | BuildFailed during SDK discovery, missing xcrun. No package.rs capture, object or target execution |
| Linux AArch64, Linux RV64, wasm32-wasi, Windows x86-64 | 16 | UnsupportedProfile at selector, four requests apiece |
| Linux x86-64 missing provider | 4 | BuildFailed naming librtcursor.a before compilation |

Each row covers both compiler selections and both settings. Only the
Linux positives reached code generation. The Darwin emission prediction
failed at a host prerequisite common to both selections. The earlier
local-frame Mach-O receipt cannot establish emission for libSystem imports.
The successful imports/builds carry unchecked build status. No verifier
proof or resource typing follows from these scalar foreign calls.

| Topology and seek | B tell before / after first read and pread | B bytes before / after A close | Final parent A/B |
| --- | --- | --- | --- |
| Duplicate, 2 | 2 / 3 | c / d | 4 / 4 |
| Independent, 2 | 0 / 1 | a / b | 2 / 2 |
| Duplicate, 6 | 6 / 6 | EOF / EOF | 6 / 6 |
| Independent, 6 | 0 / 1 | a / b | 6 / 2 |

All 16 traces matched. Every positioned read returned a, each close
returned zero and both post-close seeks returned -1. The probe does
not inspect errno. The file remained abcdef. Equal final positions in
the independent seek-2 case alone would conceal distinct cursors.
These exhaustive fixture cases have no sampling interpretation.

[Raw attempts](raw.json) include the MCP operations, stored functions,
compiler versions, requests, artifact identities and traces.
[Independent audit](audit.py) compares the ordered roster and observations
to the frozen vectors and checks subject identities, object headers,
provider symbols and exact diagnostics. It rejects eight planted changes
including a changed count on identical inputs and a wrong byte with
unchanged terminal positions. The observed snapshot, function and source
digests pin the replay subject after collection. The oracle is independent
of those digests. [Summary](evidence.json).

A [second run](replay.json) rebuilt the server offline in a clean detached
worktree at the protocol commit. Both runs produced the same observations
and refusals (56 requests and 32 traces in total). The first auditor
required the original snapshot ID and rejected the replay. The snapshots
were respectively `a2587f00d2c03baf517235e667aa555a317038e21d210e6f02f092028c4d894a`
and `b52b79817d9d34a7870a0a81136b4232b5b06e59728b539bf698dee1b7bac35e`.
The server, library and consumer hashes also differed. All other recorded
fields matched, including stored function records and emitted source hashes.
The cause of identity variation is unresolved. The revised audit pins
both full raw files separately and checks the same snapshot throughout
each run. The explicit fresh mode compares the semantic observations
and pinned functions only within a newly identified snapshot. Neither
run establishes byte reproducibility or identical complete SPG tables.
No admission or execution rule changed.

## Reproduction and next gates

Use Linux x86-64, CPython 3.12.14, GCC 14.2.0, GNU ar 2.44 and the
repository's provisioned server build environment. From the report checkout
with the pinned draft trees, run the following commands.

```bash
set -euo pipefail
d=research/compiler-and-translation/RT-13/INHERITED-CODEGEN-02
rustup toolchain install nightly-2025-08-01 --profile minimal \
  --component rustc-codegen-cranelift-preview --target aarch64-apple-darwin
cargo +1.85.1 build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
out=$(mktemp)
python3 -B "$d/run.py" > "$out"
python3 -B "$d/audit.py" | cmp "$d/evidence.json" -
python3 -B "$d/audit.py" --fresh "$out" | cmp "$d/evidence.json" -
```

Priority is an Apple Silicon host with Command Line Tools and the matching
target Rust libraries. Keep the same snapshot and vectors, reach the real
SDK symbol check and inspect arm64 Mach-O before linking a native observer.
The current launcher only executes Linux and the auditor expects the
recorded SDK failure. Register the Darwin execution driver and its positive
oracle separately before running. Next require an independent maintained
language lowering and repeat the invalid-provider check for each applicable
binding. Revisit refused profiles as selectors become available. Browser,
embedded, concurrent access, automatic destruction and guest WASI handling
remain outside the tested scope.
