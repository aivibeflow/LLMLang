# Bootstrap scalar Rust emitter

This experimental ADR-016 compiler kernel is an LLMLang-native package.
Its three function bodies are stored in the SPG tables and readable in
[functions.json](functions.json). The entry reads standard input to EOF,
validates the entire input, and then emits a Rust module to standard output.
The kernel uses the existing LLMLang compiler and the standard Linux x86-64
I/O and byte-buffer support.

## LS1 scalar representation

LS1 represents one straight-line function with zero to two I32 parameters,
one to 256 I32 instructions, and the last instruction as the function result.
The four-byte header consists of ASCII `LS1` followed by the parameter count
as a raw byte. Each instruction is five bytes and its position gives it a
zero-based index. All numeric fields are raw bytes.

| Opcode | Four operand bytes | Instruction |
| --- | --- | --- |
| `p` | Parameter index, 0, 0, 0 | Read a parameter. Its index must be less than the parameter count. |
| `c` | I32 bits, most significant byte first | Load a signed two's-complement constant. |
| `+`, `-`, `*` | Left index, right index, 0, 0 | Apply checked add, subtract, or multiply. Both operand indexes must be less than the current instruction index. |

The input ends at the last instruction. The length, header, opcode, padding,
and operand checks reject malformed or unsupported inputs. Exit status 0
means Rust was emitted. Status 1 means the input was rejected and stdout is
empty. Status 2 means a stream operation failed.

The emitted function is named `scalar` and returns `Option<i32>`.
Instructions execute in record order and the first arithmetic overflow yields
`None`. This includes overflow in an instruction whose result is unused.
Local names use the two lowercase hexadecimal digits of the instruction
index. The module is independent of the build path, clock, and process
environment.

LS1 is an experimental projection boundary for a scalar backend. Connecting
it to the Stage 1 command requires projecting eligible validated SPG functions
into these records, matching the emitted function to the package ABI and
diagnostic conventions, and expanding the profile to cover the kernel's own
LLMLang source. The package currently builds through the existing Rust server.

## Run the source-specific checks

Use Linux x86-64 with Cargo, rustc, a native linker, and GNU objcopy.
The server uses Z3 for the byte-sequence checks during publication and build.
Put Z3 4.13.3 on `PATH` or set `Z3` to its executable path.
Run from the repository root.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml
python3 -B draft/build/server/tests/bootstrap_scalar_e2e.py \
  draft/build/server/target/debug/llmlang-server
```

The test imports the checked-in package through MCP, builds it, executes its
native entry point against positive and negative inputs, checks exact and
repeatable emission, and compiles and executes the emitted Rust.
