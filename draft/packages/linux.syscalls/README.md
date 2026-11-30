# Native Linux syscalls SPG package

This Linux x86-64 library uses repository profile `llmlang.spg.tables.v10`
and language version `1.5.7.0.0`. It includes a manifest and a Protobuf/LZ4 dump,
Content Hash index, and debug ProtoJSON file for each of the thirteen tables.
Package metadata selects version `v6.12`, the pinned Linux kernel tag. Every
binding references that version and specifies `arch: "x86_64", os: "linux"`.
Each implementation carries the same target in `functions`.

The function table contains the 358 native declarations from the pinned
[archived Linux syscall source](https://github.com/aivibeflow/LLMLang/blob/744aaf3f98e357a5375b55a67a538d7295d3608c/packages/linux.syscalls/provider/src/native.llmlang).
Each `canonicalBody` stores the LLMLang body block with a call to
`builtin::syscall`. The manifest selects [builtin](../builtin/README.md)
version `0.3.0`. Each declaration pins the `builtin.syscall` interface and
contract. The unbound signal restorer also calls `builtin.trap`. During lowering, the server
converts typed operands to ABI words and fills unused slots with zeros.
Parameter and result types
are stored in `function_signatures` and referenced by `functionSignatureHash`. The
355 unsafe interfaces bind directly to those implementations. The
`stackless`, `restorer`, and `kernel` entries remain unbound because they
use dedicated continuation profiles. The function table has no wrapper rows.

Import the `builtin` dependency before importing or building this package through
MCP. Imports and builds report `unchecked`. Open a workspace and use
`verify_workspace` for the reachable call and assumption evidence.

## Recorded syscall boundaries

The [toolchain registry](../../src/server/syscall_contracts.json) records two
scoped assumptions for Linux v6.12 on native x86-64. Success for both is a
returned byte count between zero and `min(count, 0x7ffff000)`, inclusive.
Failure uses a raw signed word in `[-4095, -1]`; its negation is the positive
errno number. The interval conservatively admits errno numbers without
enumerating the errors for every file type and environment.

| Wrapper class | Wrapper | Caller memory premise | Declared effects |
| --- | --- | --- | --- |
| Descriptor input | `read` | `buf` is writable for `count` bytes. | Reads the descriptor, may modify the buffer and advance the file offset. |
| Descriptor output | `write` | `buf` contains `count` readable, initialized bytes. | Reads the buffer, writes to the descriptor and may advance the file offset. |
| Other returning and process-control operations | 353 bound wrappers | Unmodeled. | Unmodeled. |
| Dedicated continuations | `rt_sigreturn`, `vfork`, `uretprobe` | Unmodeled. | The generic ABI path supplies no continuation semantics. |

The registry pins the immutable [Linux v6.12 commit](https://github.com/torvalds/linux/tree/adc218676eef25575469234709c2d87185ca223a)
and per-entry source locations. The syscall table supplies the numbers,
`ksys_read` and `ksys_write` route through the VFS routines, and
`include/linux/fs.h` defines the `MAX_RW_COUNT` cap for the 4 KiB x86-64
base page. `include/linux/err.h` supplies the errno envelope.
The model assumes conforming file operations and normal dispatch without
syscall argument or result substitution. It supplies no checked buffer
proof, full-transfer guarantee, EOF classification, restart policy,
descriptor-state transition, liveness guarantee, or POSIX conformance proof.

`syscall_boundaries` shows the exact wrapper, linked raw primitive
assumption, and incoming call obligations. The current
[syscall hello-world](../../examples/0009-syscall-hello-world/README.md)
pins `write`. Earlier revisions reported the underlying primitive
assumptions. The aggregate remains `ASSUMPTIONS_RECORDED`, and the
report now identifies the operation-specific assumption and its caller.
A public or caller-required
`ensures abi_result_range(-4095, 2147479552)` is checked as interval
containment under that assumption. The [native MCP test](../../build/server/tests/native_build_e2e.py)
rejects `abi_result_range(-4095, 0)` at publication with the model witness
`result = 1`. It also repins hello-world to a release carrying the wider
contract and checks its `call_refinement` evidence.
[Contract and revocation rules](../../adr/051-linux-syscall-result-domains.md)
