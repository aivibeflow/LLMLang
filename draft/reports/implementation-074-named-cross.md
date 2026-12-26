# Named codec on Linux x86_64 and emulated Linux AArch64

This U011 and U014 check uses the [selected inventory](implementation-074-named-catalog.json)
at `31ff268a129ac656c5336d8ceaa332c2578390b6`. It covers the 25 named
product selections and four named test fixtures. All 17 historical
selections (602 labeled occurrences) remain outside this named decoder.
Each run checks that the independent inventory still matches its ledger.

The earlier named corpus replay ran on Linux x86_64. The same production
Rust reader and writer now run as two different ELF binaries. The
AArch64 build runs under QEMU user mode on Linux x86_64. Neither binary
executes LLMLang code from the selections. A record's architecture and
OS are inputs to its implementation identity and are never set to the
codec host. An unscoped implementation can still rely on scoped providers.

All 440 occurrence records agreed byte for byte. The streams contain
3,820,539 bytes of canonical ASTs and 1,116,449 bytes of exact named source
before JSON escaping. The shared stream SHA-256 is
`d716828b136644289e08c088bcfe9e227bf4c9c68e72e815f30d99de05911fcd`.
The first pair of runs and the repeat with `LC_ALL=C` produced identical
JSON receipts with SHA-256
`959329cfa77907c504dbdbb66a412a67082f34e99e540e252088bb5591524a5a`.
The independent inventory digest remains
`291ce0a26fea183358f64a2eeb5dcc44ff553fb9cefc2d9b952bb1ae13a8a77f`.

## Scope and identities

| Stored scope | Occurrences | Distinct ImplHashes | Distinct BodyHashes |
| --- | ---: | ---: | ---: |
| Product, unscoped | 213 | 169 | 169 |
| Product, Linux x86_64 | 194 | 149 | 149 |
| Product, macOS AArch64, declarations only | 10 | 10 | 9 |
| Fixtures, unscoped | 5 | 5 | 5 |
| Fixtures, Linux x86_64 | 18 | 18 | 18 |
| Total | 440 | 351 | 347 |

The [receipt](implementation-074-named-cross.json) lists the exact
ImplHash to BodyHash pairs for all unscoped product families and gives
per-selection, scope and package/body-kind digests. The 213 occurrences
span 13 selections. The 65 stdlib occurrences represent 21 identities.
The other families are libm (110), bootstrap_rust_compiller (12),
syscall_example_ops (8), bootstrap_spg_framing (5), balance_ops and
calculator_ops (4 each), libc (3), builtin (1) and syscall_entry_flow (1).
Across these rows there are 178 statement bodies, 26 sequence providers,
four vector extensions, three vector pushes and two checked byte programs.

## Method and checks

The [Rust harness](../src/library/record/named_cross.rs) checks the stored
FUNCTIONS dump hash, decompresses the actual LZ4 frames, requires the
named arm without an AST and invokes the strict Protobuf decoder. Its
re-encoding must be identical to the input wire bytes. The harness uses
the production semantic encoder on the reconstructed AST and checks both
hashes. No AST cache, solver run or provider replacement participates.

The [Python driver](../build/server/tests/named_cross_codec.py) requires
different compiled host headers and compares the full remaining streams
byte for byte. Each line includes the exact source and canonical AST
bytes, identity columns, wire digest, selection path and refusal labels.
It independently extracts source, pins and metadata with system liblz4,
canonicalizes JSON, and recomputes signature, BodyHash and scoped ImplHash
using the original domains. Python does not implement a second LLMLang
semantic parser. The SHA-256 of the compared stream excludes only the
host header. Summary digests use compact sorted UTF-8 JSON arrays of
ordered occurrence descriptions, retaining duplicates.

Per host, the reader rejects 1,999 mutations. Each row loses the text
version, uses version 2, substitutes a BodyHash and substitutes an
ImplHash in four separate trials. Further trials remove package
references (112), scalar references (115), adapter references (9)
and clone trap references (3). These counts concern record mutations,
not the number of individual call sites.

The [scalar normalization test](../src/library/named_function_text/ordinary_scalar.rs)
checks all 15 selected syscall_example_ops and syscall_entry_flow helpers
on each host. Comments, tabs and CRLF at the parser input reproduce the
same named record, including exact pins. The stored-text reader rejects
the same trivia as noncanonical. Renaming the local `limit` to
`available` in the selected echo helper retains the renamed spelling
and gives the same canonical AST bytes. Neither spelling is published.
This leaves the independent presentation choice open.

## Reproduction

Use Rust 1.85.1, the locked library dependencies, Python 3 with
liblz4, the GNU AArch64 cross compiler and target libc, and qemu-user.
The observed toolchain used Debian GCC 14.2.0, QEMU 10.0.13 and Python
3.12.14. On a standard Debian installation the cross packages are
`gcc-aarch64-linux-gnu`, `libc6-dev-arm64-cross` and `qemu-user`.
The run here extracted packages into a private directory and supplied
its sysroot to GCC and its target libc directory to QEMU. The following
uses standard installed paths.

```sh
rustup target add aarch64-unknown-linux-gnu
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -L /usr/aarch64-linux-gnu -s 67108864"
python3 -B draft/build/server/tests/named_cross_codec.py
```

The driver runs two focused tests per host. Pass `--output PATH` for a
candidate receipt. With `--compare X86 ARM` the driver only validates
saved streams from the Rust test's `LLMLANG_NAMED_REPLAY` output.
That comparison alone supplies no evidence of fresh execution.

The scope excludes native AArch64 hardware, Darwin execution, big-endian
and 32-bit hosts, other compiler versions, general source normalization,
target repinning, runtime correctness and new foreign authority. The
cross-host evidence applies to this corpus and these builds only.
