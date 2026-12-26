# U148 · Linux ABI word integers

The ordinary unified scalar path at `945ab1f5f933ee83e145a068f64d181177a34802`
was tested on Linux x86-64 with Rust 1.85.1. Its base is
`50671aae5615bd80af067419c2546ba82904aa4e`.

## Scope

The [ABI registry](../src/library/structure_layout/abi_profile.rs) selects
Linux i686 SysV v1 (32 bits, four-byte size and alignment) and Linux x86-64
SysV v1 (64 bits, eight-byte size and alignment). The i686 build accepts
closed unified scalar word functions and uses the Rust Linux musl target.
It grants no i686 foreign import, syscall, pointer or runtime ABI support.
macOS has no registered word width and fails word resolution.

Named text retains `IWord` and `UWord`. The AST and BodyHash use `iword`
and `uword` independently of target. The fixed 64-bit `USize` keeps
`usize`, and `ISize` remains reserved. A [receipt](../src/library/target_word/ordinary.rs)
records implementation and body hashes, both layouts and the ordered conversion
ranges. Proof conversions require a conservative range that fits the target.
Runtime narrowing retains the ordinary contract and overflow check.
The supported expressions include integer bindings, literals, conversions,
comparisons and checked arithmetic in straight-line scalar bodies.
Unmodeled effects, calls and branching in word bodies fail closed.

[Verification](../src/server/word_verification.rs) specializes the typed
signature and conversion sites after checking the named AST. Portable
functions require both profiles. Scoped functions require the matching ABI.
Each distinct input set is checked through the scalar backend with separate
cache paths. The report retains the per-instance inputs and checks.
Build replay compares the complete selected receipts in `expected_build_inputs`.

## Reproduction and observations

From the repository root, with the server test environment, Rust target
`i686-unknown-linux-musl` and QEMU user-mode i386 available, run

```sh
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --manifest-path draft/build/library/Cargo.toml --lib target_word
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --manifest-path draft/build/library/Cargo.toml --lib structure_layout::abi_profile
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --manifest-path draft/build/library/Cargo.toml --lib signature::tests
cd draft/build/server
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --features unified-conformance --bin llmlang-server
python3 -B tests/unified_target_word_e2e.py target/debug/llmlang-server --qemu-i386 qemu-i386
```

Seven word tests, one ABI selection test and two signature tests passed.
The [HTTP MCP test](../build/server/tests/unified_target_word_e2e.py) authored,
verified and committed six portable functions, then imported the Git checkout
in a fresh File daemon. VersionHash
`b0282b20d08a231f6d69be29c26ce828f6d73dc1555d4de5061436f35b101406`
and the exact rows survived. Both unoptimized builds replayed their inputs.
The witnesses linked the published rlibs, checked typed endpoints, checked
addition and overflow, and confirmed that converting the maximum U64 at
runtime fails only on i686. The scoped U64 maximum proof passed on x86-64
and failed on i686. Missing or altered width, ABI version, subject and
range inputs failed build replay. The existing `unified_size_spelling_e2e.check_frontend`
also passed with VersionHash
`4254caa71213d81e2a60d113ff379f32c86d1307fc3c03b4466c0eb7cfe4f69b`.

The x86-64 witness ran natively. The host rejected native ELF32 execution,
so the i686 witness ran under QEMU 10.0.13. These observations cover the
tested witnesses and solver checks. Physical i686 execution, full platform
conformance, the File/SQLite optimization matrix and final CI remain outside
this run.
