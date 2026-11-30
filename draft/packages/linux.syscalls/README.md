# Native Linux syscalls SPG package

This Linux x86-64 library uses repository profile `llmlang.spg.tables.v11`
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

The [toolchain registry](../../src/server/syscall_contracts.json) records
20 declarations for the Linux v6.12 x86-64 catalog. The outcome and
effect claims come from pinned [Linux man-pages 5.13](https://github.com/mkerrisk/man-pages/tree/091fbf1fef4808f0ccfe0ff8c333aedf833b8782)
and referenced ABI declarations. Each entry cites its own documentation
and the syscall number table. The registry assumes native dispatch
and conformance to the documented behavior.

| Wrapper class | Wrappers | Declared outcome and effects |
| --- | --- | --- |
| Descriptor I/O | `read`, `write` | Success returns a byte count through `min(count, 0x7ffff000)`. `read` requires writable memory, and `write` requires readable, initialized bytes. The call may transfer data and advance the file offset. |
| Process and thread identity | `getpid`, `getppid`, `gettid` | Read a PID or TID without an error outcome. `getppid` can return zero when the parent is in another PID namespace. |
| Credentials | `getuid`, `geteuid`, `getgid`, `getegid` | Read the corresponding unsigned 32-bit ID without an error outcome. |
| Scheduling priority | `getpriority`, `setpriority` | Return the raw Linux nice encoding `1..40` or success status zero, respectively. The setter may change scheduling priority. |
| File and descriptor state | `close`, `fsync`, `fdatasync`, `ftruncate`, `fchmod` | Success returns zero. The operations may release a descriptor, synchronize file data and metadata or only required metadata, change file size, or change mode bits. |
| Memory mappings | `mmap`, `munmap` | Success returns a user mapping address or status zero, respectively. The absolute x86-64 address bound includes five-level paging. |
| Termination | `exit`, `exit_group` | No normal return. `exit` terminates the calling thread and `exit_group` terminates its thread group. |
| Other bound operations | 335 wrappers | Unmodeled. `fcntl` and `ioctl` need contracts selected by command. |
| Dedicated continuations | `rt_sigreturn`, `vfork`, `uretprobe` | Unmodeled. The generic ABI path supplies no continuation semantics. |

For returning operations that can fail, the errno envelope is `[-4095, -1]`,
and negating the raw word yields the positive errno number. Each range is an
overapproximation. Effects and memory premises are recorded declarations,
and normal-return checks do not establish resource state or liveness.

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
[Contract and revocation rules](../../adr/059-linux-syscall-result-domains.md)
