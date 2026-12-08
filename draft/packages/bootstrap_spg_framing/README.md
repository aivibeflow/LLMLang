# Bootstrap SPG function and signature input

This prototype checks the framing and decodes the LZ4 blocks of existing
SPG table dumps in LLMLang. It reads one `.dump` file from stdin using
Linux x86-64 `stdlib::io`. The source blocks are stored in the SPG
function records and can be inspected in [functions.json](functions.json).

The scanner checks the current dump magic `LLSPG\x0b\r\n` and walks
the 40-byte frame headers described by the [persistence implementation](../../src/library/spg.rs).
Each header starts with a little-endian unsigned 32-bit compressed length
and raw length, followed by 32 bytes holding the record hash. The scanner
checks the existing limits of 1 through 1,052,704 compressed bytes and
1 through 1,048,576 raw bytes, then consumes exactly the declared payload
length. The decoder supports literal runs, extended lengths, and repeating
matches with overlapping source and destination. It checks every input
and output span, enforces the [LZ4 block format's final-sequence constraints](https://github.com/lz4/lz4/blob/v1.10.0/doc/lz4_Block_format.md#end-of-block-conditions),
and requires
the decoded size to equal the frame header. A 4 KiB read buffer, a 40-byte
header, and two reusable buffers at the declared frame limits bound memory
independently of the dump length.

Status 0 means EOF was reached at a frame boundary and all encountered
payloads decoded successfully. An empty table is valid. Status 1 means
malformed framing or an invalid LZ4 block, and status 2 means I/O failed.
The program writes no output.

## Typed function wire input

Pass one table name, `functions` or `function_signatures`, to check the
corresponding canonical v15 wire records after decompression. The caller
selects the table from the package, since the dump does not carry a table
discriminator. With no argument the program checks framing and LZ4 only.
The typed modes preserve the same exit statuses and silent output.

| Table | Required length-delimited fields in wire order |
| --- | --- |
| `functions` | 2 implementation hash, 4 source body, 5 provided contract hash, 6 signature hash, 7 architecture, 8 OS |
| `function_signatures` | 1 signature hash, 2 signature text |

The typed decoder checks field keys, presence, bounded minimal length
encodings, UTF-8, and lowercase hexadecimal hash spelling. The six
function fields cover the source arm of v15 `FunctionRecord`. Foreign
function bodies, unknown fields, and duplicate or out-of-order fields are
rejected. Empty target fields must still be present. The decoder keeps
byte spans into the LZ4 output so the source, signature, and target bytes
are available exactly as stored.

The next admission steps are checking the record hashes and ordering,
matching the table indexes, admitting the package manifest and snapshot
selection, and resolving the signature, binding, and dependency pins.
Compiling the kernel's own source also requires support for its function
calls, branches, loops, byte slices, buffers, and I/O.

## Native MCP check

Use Linux x86-64, Rust 1.85.1, a native linker, and liblz4 available to
Python for the independent test oracle. Put Z3 4.13.3 on `PATH` or set
`Z3` to its executable path for the standard I/O proofs used by the
native build.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
python3 -B draft/build/server/tests/bootstrap_spg_framing_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

The test imports the canonical package and its pinned dependencies, builds
through MCP, and pipes real SPG and synthetic fixtures through the native
artifact. A temporary MCP workspace reuses the same decoder and exposes the
completed bytes to compare against liblz4. For typed records it compares
the selected field bytes and presence against MCP `inspect_spg` on imported
packages. Append another `.dump` file to the command for the LZ4 comparison,
or a v15 SPG package directory for the typed function and signature checks.
