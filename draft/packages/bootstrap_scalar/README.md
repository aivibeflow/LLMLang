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

## Emit Rust from a committed scalar package

Build the server as shown above. Import `builtin`, `syscalls`, `stdlib`,
and this package into the server in that order. Build this package with
`build_package` for `linux-x86_64` and use its returned artifact as
`KERNEL`. The bridge consumes an ordinary committed SPG package directory
and a fully qualified interface name.

```sh
draft/build/server/target/debug/llmlang-bootstrap-scalar \
  /path/to/KERNEL /path/to/SPG_PACKAGE package.interface > scalar.rs
```

The bridge uses canonical package import and verifies snapshot identity and
scalar types through the existing server admission path. It opens an empty
catalog, so the input package must have no dependencies. The package's selected
binding version resolves the named interface for Linux x86-64. The selected
function must use edition `2.5.8.1.1`, zero to two `I32` parameters, and a
single `return try_arithmetic(expression);` with an `Option<I32>` result.
The expression may contain parameters, explicitly typed `i32` literals,
and binary `+`, `-`, and `*`. Literals use the checked-scalar source
syntax and operands lower in left-to-right evaluation order. The bridge
rejects explicit C exports and projections exceeding 256 LS1 records.

The bridge passes the LS1 bytes to the supplied kernel executable. On
success, stdout is the kernel's standalone Rust module. The kernel must
exit zero, emit more than whitespace to stdout, and leave stderr empty. Its
Rust ABI is `pub fn scalar(...) -> Option<i32>`, using parameters in signature
order.
An intermediate overflow returns `None`. SPG contracts and package interface
names remain package metadata. The bridge performs the usual structural
and type validation during import. Proof of behavioral contracts remains
the responsibility of the existing verification workflow.

On package admission or projection failure the bridge exits with status 1
and writes a diagnostic with the server error code to stderr. A kernel
failure also exits with status 1 and uses the `KernelFailed` diagnostic.
These failures emit no Rust on stdout. The caller supplies the trusted
kernel executable built from this package.

The bridge gives Stage 1 an input path for this fixture profile. Compiling
the kernel itself still requires a profile with byte slices, buffers,
loops, function calls, and stream I/O, as well as full package ABI and
diagnostic integration.

```sh
python3 -B draft/build/server/tests/bootstrap_scalar_bridge_e2e.py \
  draft/build/server/target/debug/llmlang-server \
  draft/build/server/target/debug/llmlang-bootstrap-scalar
```

The bridge test commits two SPG packages through MCP. It compiles and runs
Rust emitted from the eligible I32 interface, then checks the diagnostic
and empty stdout for the equivalent I64 interface.
