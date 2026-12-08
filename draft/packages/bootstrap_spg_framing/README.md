# Bootstrap SPG dump framing and LZ4 decoding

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

This step recovers opaque record bytes. A source reader must still decode
the typed Protobuf row and check its canonical encoding, Content Hash,
table key order, and index. Building the kernel's own package also requires
reading its manifest and snapshot selection, resolving binding and
dependency pins, and lowering the kernel's functions, branches, loops,
byte slices, buffers, and I/O.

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
completed bytes to compare against liblz4. Append a path to another `.dump`
file, such as the kernel's `functions.dump`, to include it in the comparison.
