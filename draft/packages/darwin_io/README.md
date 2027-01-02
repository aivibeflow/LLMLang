# Darwin I/O

This package declares the macOS AArch64 interfaces for file descriptors,
metadata and thread-local error access. Import the directory through
`import_package`. The only [external dependency](imports.dump) is the
`System` shared library. The loader resolves its symbols on macOS.

| Operation | Interfaces |
| --- | --- |
| Acquire, duplicate and release descriptors | `open`, `duplicate`, `close` |
| Transfer data and set the offset | `read`, `write`, `lseek` |
| Inspect descriptors and paths | `get_flags`, `stat`, `fstat` |
| Access the error slot | `errno_location` |

The [bindings](bindings.dump) and [declarations](functions.dump) specify
the target, signatures, and the selected `System` symbols. The
[contract rules](contract_rules.dump) declare effects for native calls,
including acquisition and release of descriptors and the prefix written
by a successful read.

Package authors define wrapper signatures, bodies, and contracts in SPG.
Publication requires the server to verify each supported obligation. A
declared native effect supplies a premise only when it is admitted by the
verification policy. Building against these declarations requires the
target SDK. Testing operating system behavior requires macOS AArch64.
