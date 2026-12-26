# Linux syscall example entry evidence

**All five full entries remain refused.** Each archive has one main and
no additional private implementation. The [exact call matrix](implementation-080-entry-matrix.json)
records 30 historical caller-to-provider edges, including repeated use
of the same role by different programs. The clean File and SQLite replays
gave identical records. Seventeen current role matches select Linux
x86-64 bindings and one selects portable builtin.trap. Twelve are missing.
For each match the matrix gives the original and selected implementation,
current import version, scope, signature, interface and public and provided
contracts. Matching a role does not transfer an archived proof to it.

## Per-entry decision

| Main and current role matches | Local evidence | Earliest ordinary refusal | Remaining provider or caller obligations |
| --- | --- | --- | --- |
| [0004 echo](../examples/0004-syscall-echo/functions.json) 3/3 | Current prefix, suffix bounds, same-suffix EINTR, EOF and zero-write decisions. Prior diagnostic length and fd intent. | Non-scalar entry signature, with both diagnostic forms. | Type the mutable 8192-byte loop, its labeled error exits and conversion from owned to bounded diagnostic. Establish fresh initialization of each read result, exact stdout and stderr extents and release on every return. |
| [0005 copy](../examples/0005-syscall-copy/functions.json) 6/6 | Published copy_arity tests just the two-argument guard. Current prefix and second-open failure cleanup. Prior transfer and close priority. | After the guard the LaunchArgs parser expects a return, before source conversion. Both diagnostic forms fail. | Check both owned path conversions and NUL lifetimes, openat creation and error effects, fresh owners, the 16384-byte transfer and ordered closes including partial failures. Arbitrary input paths are outside the bounded ramfs proposal. |
| [0006 pipe](../examples/0006-syscall-pipe-poll/functions.json) 3/5 | [Prior conditional pair, timeout and settlement checks](implementation-080-pipe-frame.md). | Mutable fds binding and absent pipe2/poll pointer forms. | Whole two-slot loan, fresh pair identities, byte and poll frames, release across restart and exact close dispositions. |
| [0007 child](../examples/0007-syscall-child/functions.json) 1/5 | [Prior continuation and fresh wait report checks](implementation-080-child-frame.md). | Non-scalar entry signature. Only trap is selected. | Fork split, execve vector lifetimes and image replacement, exit divergence, wait4 full store on a matching child and exact settlement even on errors after reap. |
| [0008 TCP](../examples/0008-syscall-tcp-echo/functions.json) 5/11 | Exact linux_net constructor and size selection. New address extent, loopback fields, signed narrowing, fresh 19-byte receive prefix and conditional close depth. | Non-scalar entry signature and six unavailable socket roles. | Typed address conversion and in/out lengths, mutable buffer routes, nullable accept, distinct live owners, byte loans, every cleanup path and a network-enabled provider. |

The two existing constructor roles retain the selected Linux SysV declaration,
type and layout. The replay rejects the constructor-only version, wrong
role and wrong public contract. It also checks the original owned diagnostic
and bounded substitution separately. The output records the first failure
only. A parser error establishes no foreign effect.

## New local guarantees and limits

The [ordinary package](../packages/profiles/linux-syscall-examples/stream_frame)
has seven verified body and seven public refinement checks.
Its sole imported call uses the exact `syscall_example_ops.advance`
requirement. Its seven Linux bindings and the consumed provider binding
are compared at O0 and O3 across stores.

* `send_extent` exposes only the unsent part of a released current prefix.
  `receive_end` advances a 19-byte route only on a bounded positive result
  and matching store evidence. EINTR requires release and keeps the cursor.
  Initial zero fill cannot substitute for bytes from the current transfer.
* `copy_open_error` selects the original input error before any acquisition
  or the output error after consuming the input. The cleanup flag means
  consumption even on a returned close error. Zero means no eligible
  diagnostic from this decision, including when cleanup evidence is missing.
* `endpoint_frame` requires success, input capacity and reported length 16,
  16 produced address bytes, four length bytes and release of both loans.
  `loopback_fields` separately checks AF_INET, nonzero port, 127.0.0.1
  in little-endian storage and both zero padding words. These are proposed
  success conditions the original caller relies on without validating them.
* `socket_word` proves exact narrowing on −4095 through I32 maximum and
  rejects out-of-domain values with −1. The original casts require an
  independent range guarantee. `cleanup_depth` selects one, two or three
  distinct descriptor slots. Zero includes invalid combinations and
  confers no permission to discard a live owner.
* The [affine comparison](../src/server/native_resource/affine/stream_cleanup.rs)
  assumes distinct owners at successful acquisitions and checks close
  order and frame preservation. It rejects omitted, premature, repeated
  and conflicting consumption. Only the test uses these hypothetical
  owners. The [symbolic checks](../../tools/bootstrap/check_stream_edges.py)
  use source-pinned local equations for bounds, prefix induction, complete
  response comparison, output, final status and truncation. They assume
  count bounds, proper stores, preservation of earlier bytes and release.
  They neither derive those premises nor establish loop termination.

## TCP deployment and provider gap

On both existing v6.12 comparison builds `CONFIG_NET` is off. The six
x86-64 handlers for socket 41, connect 42, accept 43, bind 49, listen 50
and getsockname 51 each contain just a −ENOSYS result and return.
The success route cannot be witnessed by this selection. The Linux host
archive runs are separate observations.

For a network-enabled profile, require independently reviewed LP64
dispatch, no interposition, no conflicting aliases or descriptor-table
mutation, and no hook rewriting the endpoint. Include kernel entry and
possible thread blocking. Socket success must issue a fresh listener or
client for (AF_INET, SOCK_STREAM | SOCK_CLOEXEC, 0). Successful accept
with both optional outputs null must issue a distinct connected server.
Do not infer CLOEXEC on the accepted descriptor. Ordinary failures must
not issue owners. Bind, listen with backlog 1, getsockname and connect
require zero success or encoded errno, with ownership preserved.
The calls need their actual memory, connection and failure effects.

In [move_addr_to_user](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L274-L300)
the address copy is capped by caller capacity but the reported length
is the original size. The length store may fail after a copy.
[inet_getname](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/ipv4/af_inet.c#L797-L830)
also has a cgroup hook. Require exact success fields, disjoint aligned
storage, confinement and no retained pointers on all returns. On failure
ignore both outputs. Bind and connect borrow 16 initialized bytes.
Each data call requires its precise suffix and result domain, including
interruption, and no mutation of earlier bytes. Account for signals,
including SIGPIPE, without presuming a return. The second route sends
the original message again. Only a completely compared response is
forwarded to stdout. Require independent stdout authority and stability.
On every ordinary exchange exit consume server, client when present,
then listener regardless of earlier close errors. No new kernel, loan,
child or descriptor authority is registered. File.read_exact remains gated.

## Reproduce

Use the standard verification tools with z3-solver 4.13.3 and a fresh
work directory. The image argument uses the [pinned comparison build](implementation-080-pipe-frame.md#reproduce-and-inspect-the-remaining-gap).
Omit that argument for just the local equations.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
work=/tmp/llmlang-stream-frame
python3 -Bu tools/bootstrap/check_stream_frame.py draft/build/server/target/debug/llmlang-server "$work"
cmp "$work/file.json" draft/reports/implementation-080-entry-matrix.json
python3 -B tools/bootstrap/check_stream_edges.py --image "$out"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- stream_cleanup archived_localhost_echo archived_raw_copy archived_raw_echo
python3 -B tools/check_unified_coverage.py
```

The driver checks MCP author, verify and commit, seven failing changes
per store, clean Git restore, stale import and receipt controls and native
local witnesses. The archive tests exercise 0004, 0005 and 0008.
Native builds are unchecked. Earlier pipe and child proof counts are
excluded. The 602 labeled provider and example rows, 33 hosted rows
and prior unified selections are retained.
