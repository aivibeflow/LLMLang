# Bootstrap SPG dump framing

This prototype implements the first streaming admission step for existing
SPG table dumps in LLMLang. It reads one `.dump` file from stdin using
Linux x86-64 `stdlib::io`. The source blocks are stored in the SPG
function records and can be inspected in [functions.json](functions.json).

The scanner checks the current dump magic `LLSPG\x0b\r\n` and walks
the 40-byte frame headers described by the [persistence implementation](../../src/library/spg.rs).
Each header starts with a little-endian unsigned 32-bit compressed length
and raw length, followed by 32 bytes holding the record hash. The scanner
checks the existing limits of 1 through 1,052,704 compressed bytes and
1 through 1,048,576 raw bytes, then consumes exactly the declared payload
length. A 4 KiB read buffer and a 40-byte header buffer bound the memory
used for framing. Status 0 means EOF was reached at a frame boundary,
including a table with only its magic. Status 1 means malformed framing
and status 2 means I/O failed. The program writes no output.

This step recovers physical record boundaries. A source reader must still
decompress the LZ4 block, decode the typed Protobuf row, and check its
canonical encoding, Content Hash, table key order, and index. Building the
kernel's own package also requires reading its manifest and snapshot
selection, resolving binding and dependency pins, and lowering the
kernel's functions, branches, loops, byte slices, buffers, and I/O.

## Native MCP check

Use Linux x86-64, Rust 1.85.1 and a native linker. Put Z3 4.13.3 on
`PATH` or set `Z3` to its executable path for the standard I/O proofs
used by the native build.

```sh
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server
python3 -B draft/build/server/tests/bootstrap_spg_framing_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

The test imports the canonical package and its pinned dependencies, builds
through MCP, and pipes real SPG and synthetic boundary fixtures through the
native artifact. Append a path to another `.dump` file, such as the kernel's
`functions.dump`, to check its framing in the same run.
