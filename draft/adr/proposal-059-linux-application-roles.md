# Review proposal for twelve Linux application calls under ADR-059

**D accepted** on 2026-12-26 at 19:43:49 MSK, as reviewed at
`fd0f47ac90991fc339db5b570c57fe9698af79f7`. See
[ADR-065](065-affine-resource-contracts.md) and
[ADR-059](059-linux-syscall-result-domains.md). On 2026-12-26 at 20:11:22
MSK the owner separately accepted the [narrow pipe2 and poll memory
axioms](052-ownership-and-memory-model.md). At 21:39:27 MSK the owner also
accepted the two narrow [0006 dispatch premises](059-linux-syscall-result-domains.md#conditional-dispatch-for-0006).
Other memory proposals here, process semantics and the other ten
correspondences remain pending.

Base `56619a18cd6f11a6baa47b4ade6094f9f69d0abb` of #1069.
These restrictions concern 0006–0008 only. All twelve calls remain
unsupported as current providers. D adds no registry entry, syscall
interface, implementation, kernel assumption, correspondence rule or
deployment approval.

## Boundary already established

[ADR-059](059-linux-syscall-result-domains.md) fixes the signed I64 boundary,
exact correspondence and result vocabulary. The approved read/write and
descriptor scopes remain separate from this proposal. The five comparison
contracts for dup, dup3, fchmod, fsync and ftruncate retain exactly digest
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`
and their existing limits. Neither those five nor the historical 358 rows
authorize these calls.

Inspect [the inventory](../reports/implementation-074-connect-guard.json)
under `inventory.current`, `inventory.separate_scalar_version` and
`inventory.missing`. Selected syscalls version
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
has nine roles (read, write, open, openat, close, fcntl, lseek, stat,
fstat). Empty public contracts do not supply the missing effects. The
[labeled declarations](../packages/syscalls/contract_rules.json) preserve
historical AbiResult identities. No selected current public contract or
implementation hash exists for any row below.

[Frame checks](../src/server/application_frames.rs) and their
[receipt](../reports/implementation-074-application-frames.json) compare
shapes, layouts and operands. The separate guard receipt covers scalar
length and cleanup predicates over supplied inputs. Neither establishes
a live loan or an actual kernel output. See the [pipe](../reports/implementation-080-pipe-frame.md),
[child](../reports/implementation-080-child-frame.md) and
[loopback](../reports/implementation-080-loopback.md) comparisons.
Historical native runs remain unchecked. No claims about a full application,
loop termination, ByteVec, presentation selection or another target follow.

## Exact proposed call surface

Use the [native table](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L19-L305)
and [register ABI](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L62-L77) of Linux v6.12
x86-64 LP64, little endian, excluding x32 and compat. The table below
is review notation for unsafe boundaries. It projects the inventory
signatures to I64, renaming `type` to `socket_kind`. Pointer, null,
array and continuation forms still need representability checks. This
does not introduce syntax. In particular I64 describes the raw word
slot even on paths where no result exists.

| RAX | Proposed signature in exact operand order |
| ---: | --- |
| 293 | `pipe2(fildes: MutPtr<I32>, flags: I32) -> I64` |
| 7 | `poll(ufds: MutPtr<pollfd>, nfds: U32, timeout_msecs: I32) -> I64` |
| 57 | `fork() -> I64` |
| 59 | `execve(filename: CString, argv: Nullable<NulTerminatedArray<CString>>, envp: Nullable<NulTerminatedArray<CString>>) -> I64` |
| 60 | `exit(error_code: I32) -> I64` |
| 61 | `wait4(upid: I32, stat_addr: Nullable<MutPtr<I32>>, options: I32, ru: Nullable<MutPtr<rusage>>) -> I64` |
| 41 | `socket(family: I32, socket_kind: I32, protocol: I32) -> I64` |
| 49 | `bind(fd: I32, umyaddr: MutPtr<sockaddr>, addrlen: I32) -> I64` |
| 50 | `listen(fd: I32, backlog: I32) -> I64` |
| 51 | `getsockname(fd: I32, usockaddr: MutPtr<sockaddr>, usockaddr_len: MutPtr<I32>) -> I64` |
| 42 | `connect(fd: I32, uservaddr: MutPtr<sockaddr>, addrlen: I32) -> I64` |
| 43 | `accept(fd: I32, upeer_sockaddr: Nullable<MutPtr<sockaddr>>, upeer_addrlen: Nullable<MutPtr<I32>>) -> I64` |

Propose a single direct call per wrapper to
`builtin.syscall(number: USize, arg0: USize, arg1: USize, arg2: USize, arg3: USize, arg4: USize, arg5: USize) -> I64`.
Pass the number above followed by the displayed arguments in RDI, RSI,
RDX, R10, R8, R9, padding unused slots with zero. Sign extend I32,
zero extend U32, preserve the valid native pointer word, encode null
as zero. No pointer authority follows from the word. Return RAX unchanged.
Check RCX/R11 clobbers, memory effects and ordering around the trap.
A scalar lowering is insufficient evidence for multiple or absent
continuations. If that lowering cannot express them safely, defer the
role for a separately reviewed primitive.

[Candidate primitive pins](../reports/implementation-073-075-linux-metadata-review.json)
to recheck at selection, with no imports in the builtin version, are

| Item | SHA-256 |
| --- | --- |
| Version | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| Interface | `ff770f6fb402b2334146450bfb7ee3957f549f88449acffab47e42818e26bb6d` |
| Signature | `5b53e40873ea7f6caa58df1c20539be37d31eae4bd0f3a318416c5ede81de014` |
| BodyHash | `c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd` |
| ImplHash | `7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037` |
| Ordinary required contract | `64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509` |
| Assumed primitive contract reference | `sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7` |
| Provider inputs | `8ea2092f2503f9c401dd559c51db86b0f57a91b7dec9e42467043de3fdceea2f` |

## Common proposed premises

**Dispatch and results.** Use ADR-059 v3 tags `native_linux_x86_64`,
`no_return_interposition` in order. Require a conforming build with each
operation enabled, ordinary dispatch after restart processing, no argument
or result substitution, tracing interference, policy redirection or BPF
rewriting of socket parameters or addresses. Kernel links pin
`adc218676eef25575469234709c2d87185ca223a`. The linked Linux man-pages
snapshot `0b390e80034f9e134560309840fc4053196523f9` supplies behavior
descriptions. Its libc error convention differs from the
[raw encoding](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/err.h#L18-L28).

Use these abbreviations for `value_range`, each with `can_fail=true`.
E is a signed I64 in [−4095,−1], S is E or 0 (`status`), F is E or
[0,2147483647] (`file_descriptor`). For poll and wait4 the same wide
nonnegative interval has meaning `event_count` and `process_id`
respectively. Narrower outcomes below require extra premises. Any other
ordinary word violates the premise. Check before narrowing or prove the
entire allowed range fits first. No libc errno slot, automatic retry or
exhaustive errno list. Examples of impossible words include −4096,
2147483648 for F and +1 for S.

**Scheduling and exits.** Each effects list below names possible operation
effects. Separately require [ADR-070](070-scheduling-effect-contracts.md)
`kernel_entry` and conservatively budget `thread_block` for all twelve,
including contention and teardown. Account for helpers and cleanup too.
No coroutine suspension permission, bounded duration or progress follows.
Default for every role is one attempt, including on
[EINTR](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/asm-generic/errno-base.h#L8), except wait4 as
specified. Kernel restart is part of the attempt. Unless a special
continuation is specified, ordinary return continues in the same caller.
Cleanup statements cover all returning branches, assuming ordinary
execution without fatal signals, cancellation, competing signal handlers
or nonlocal exits. A fatal path needs its own treatment.

**D — descriptors (accepted).** Apply [ADR-065](065-affine-resource-contracts.md)
fresh identities, moves, constrained borrows and branch joins. Additional conditional
issuers here are pipe2, socket and accept only, on success only. Bind to
the exact descriptor table and slot instance, with no concurrent close,
duplication, replacement, flag change, competing I/O or exec. Integers,
including a recycled number, confer no rights. Borrow for the named
operation only and return that loan before the next conflicting use.
No consuming call among the twelve on an ordinary descriptor return.
On invalid protocol state after error retain only cleanup rights.
Consume each acquired owner once through the selected Linux close even
on close error, never retry, attempt remaining cleanup and record failure.
Unknown disposition requires quarantine without reuse or inferred release.
Actual issuers still need checked contracts and protected storage. The checked
protected-storage acquisition profile covers openat and
fcntl(F_DUPFD_CLOEXEC) from slots 0–2 with minimum 3. Raw locals in
the examples cannot substitute for protected storage or establish
automatic cleanup.

**M — memory.** Apply [ADR-052](052-ownership-and-memory-model.md).
Require checked, nonwrapping byte extents in live stable allocations
with proper alignment, provenance and permissions. Read loans require
initialized bytes, including padding. Proposed outputs use disjoint
fully initialized writable allocations exclusively lent for the whole
operation. No alias access during exclusive use, conflicting mutation,
unmap, escape or reuse through a restart. Outside the named ranges,
require a frame condition against user-memory writes by the operation.
On E discard all output meaning even where stores occurred. Release only
after the final return and proof of no later access. Special image changes
are handled separately. A typed cast, stack location or matching size
cannot establish confinement, initialization or release.

**P — process state.** Restrict 0007 to one thread, private inherited
stack and valid TLS, no active foreign loans, pending cleanup, protected
affine resources, shared mutable application state, child handlers,
tracing, competing reapers, SIGCHLD suppression or automatic reap.
Require stable PID namespace, ordinary waitable child semantics and a
child-safe runtime path without inherited locks or hidden allocation.
An ambient descriptor allowlist and explicit inheritance/closure policy
are unresolved deployment inputs. No unrestricted fork of a language
frame is proposed.

**Declaration mapping.** For each row use its cited kernel and manual
sections for ADR-059 conditions, success, observable effects and errors.
Keep profile restrictions as explicit caller obligations, including
when the operating system would accept other inputs. Propose error kind
`none` for exit and `open` for the other eleven. Include all documented
failure conditions in any later packet. Representative cases for review
include exhaustion of descriptor slots (pipe2, socket, accept EMFILE),
poll interruption (EINTR), fork resource limits (EAGAIN), missing execve
path (ENOENT), no waitable child (wait4 ECHILD), bind address conflict
(EADDRINUSE), listen on an unsupported socket (EOPNOTSUPP), invalid
getsockname storage (EFAULT) and refused connect (ECONNREFUSED).
These include counterexamples outside the proposed preconditions.
Never rely on a kernel error to make an invalid loan safe.

## 0006 — two endpoints and one poll record

### pipe2 (293)

[D, M] S. Effects `allocate_descriptor`, `modify_user_buffer`,
`create_pipe`. Require flags exactly
[O_CLOEXEC](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/asm-generic/fcntl.h#L63) (524288) and exclusive
access to an aligned (4) contiguous pair of I32 initialized to [−1,−1].
Zero writes the full eight bytes and issues two distinct live blocking
endpoints, read at offset 0 and write at 4, both close-on-exec. Either
number may be zero. E issues neither. [Linux installation order](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/pipe.c#L939-L1043)
copies before installation and drops reservations on copy failure.
Do not rely on stronger [pipe(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/pipe.2#L44-L226) failure preservation for
an invalid destination. Reject a four-byte element loan alone,
overlap, swapped roles, equal outputs, or closing a partly copied slot.

### poll (7)

[D, M] `event_count`. Effects `modify_user_buffer`,
`suspend_calling_thread`. Require a live reader borrow, nfds=1 and
timeout 10 then 1000 milliseconds. Lend one exclusive
[pollfd](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/asm-generic/poll.h#L6-L39), size 8 alignment 4,
I32 fd at 0, I16 events=POLLIN (1) at 4, I16 revents=0 at 6.
The kernel can read all eight bytes and write only bytes [6,8).
Success 0 means zero revents and 1 means nonzero revents, including
possible error/hangup bits. Only the second call tests bit 0 for input.
No guarantee of a following read, elapsed bound or exclusive readiness.
E may still write revents. Retain both owners. Reject count 2, wrong
fd, success 2, treating POLLERR alone as input, or unlocking the frame
on an internal restart. [Linux poll](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/select.c#L973-L1099) stores
ufds in the restart block. Keep the loan across internal restarts until final
return under ADR-052. Exclude every explicit restart_syscall path that
could later reuse the released allocation. [Readiness semantics](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/poll.2#L29-L463)

Prove short-circuit order 0 events, write exactly one byte 0x78, one
event with POLLIN, read one matching byte. Any short count, EOF, errno
or mismatch fails without retry. After acquisition close writer then
reader on every returning path, even after the first close fails.
Only two successful closes and all checks passing give application 0,
otherwise 1. Exclude interfering readers and fatal SIGPIPE.

## 0007 — separate continuations

### fork (57)

[P] `fork_continuations`. Effect `create_process`. No arguments or
explicit user buffer. [Native fork](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/fork.c#L2868-L2880) uses
SIGCHLD. On E only the parent continues and acquires nothing. On
success the parent gets [1,2147483647] and one proposed pending-child
identity tied to this creation. The child gets zero and no such identity.
[Inheritance](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/fork.2#L31-L296) copies descriptor slots referring to shared open
file descriptions and normally gives separate copy-on-write private
memory. Require the actual stack, strings and pointer tables to survive
in the child at the expected addresses, excluding omitted or wiped
mappings. Revalidate provenance in each continuation. Reject a live
close obligation copied twice, parent execution of child-only code,
or a wait right reconstructed from a PID. No child scheduling order
or eventual execution guarantee.

### execve (59)

[P, M] `replace_process_image`. Effect `replace_process_image`.
Child only. Read-borrow exactly `/bin/sh\0` (8 bytes), an aligned (8)
32-byte argv with four LP64 slots pointing in order to `sh\0` (3),
`-c\0` (3), `exit 23\0` (8) and null, and an aligned eight-byte envp
containing null. Both table bases are non-null. Require all bytes and
nested targets live, immutable, initialized and bounded up to and including their
first NUL, with loans lasting through the last kernel access. Reject interior NUL, swapped
arguments, dangling pointees, missing final null or a null table.

[Success](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/execve.2#L30-L776) replaces the image without a return, ends the old
address space and closes CLOEXEC slots. Other allowed slots can persist.
No shell availability, exit status or environmental trust follows.
On ordinary E release the read loans and proceed only to exit(127).
[Failure after teardown](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/exec.c#L1858-L1942) can be fatal with no
return. Account separately for [the point of no return](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/exec.c#L1243)
and reject a synthesized success word or cleanup in a vanished frame.

### exit (60)

[P] `no_normal_return`. Effect `terminate_thread`. Child-only code
127 after returned execve failure. No buffer, errno, retry, normal
result or user cleanup edge. [Raw exit](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/exit.c#L1053-L1056)
uses `(error_code & 255) << 8` (0x7f00 here) and terminates the
calling thread. Only the single-thread premise permits treating this
as process exit. Kernel resource teardown gives no proof of language
destructors or close results. Reject substituting
[libc _exit or exit_group](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/_exit.2#L35-L126), a live owner requiring explicit
discharge, or child fallthrough into wait. Check the archive's trap
fallback separately without using it to justify noreturn.

### wait4 (61)

[P, M] `process_id`. Effects `wait_for_child`, `modify_user_buffer`.
Parent only. Require the matching pending positive PID, exclusive aligned
(4) initialized I32 status, options 0, null rusage (zero bytes).
On success require exactly that PID, consume the pending identity and
write all four status bytes. Under the no-tracing assumptions this is
a terminal event. For `(status & 0x7f) == 0` return
`(status >> 8) & 255` (0x1700 gives 23, 0x7f00 gives 127). A signaled
child is reaped but the application returns 1. Reject stopped/traced
events, zero (no WNOHANG), another PID or reading status on E.
[wait4](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/wait4.2#L55-L162) and [status interpretation](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/wait.2#L63-L621)

Only −4 permits retry, after releasing the loan, retaining the same
pending identity under the single-reaper premise and lending afresh.
[Linux do_wait precedes put_user](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/exit.c#L1816-L1886).
An EFAULT after reap cannot justify a second wait. On other E return
application failure, quarantine uncertain disposition (including
unexpected ECHILD), and deny a complete cleanup claim unless these
paths are excluded or reconciled. Reject an unconditional retaining
error contract. Repeated interruption or a running child can prevent
termination.

## 0008 — IPv4 loopback only

Use [ADR-068](068-network-byte-order-in-structure-layouts.md) and the
[Linux sockaddr_in](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/linux/in.h#L258-L268).
Require size 16 alignment 4, native family bytes 02 00, network-order
port at offset 2, address bytes 7f 00 00 01 at 4 and eight initialized
zero padding bytes at 8. Require a conforming IPv4 TCP loopback namespace,
no transparent proxy, address rewrite or competing connector for any
claim that the accepted peer is our client. Without isolation no such
pairing follows. Assume valid standard slots 0–2 reserved throughout,
including distinct writable stdout for the application. No external
connectivity guarantee.

### socket (41)

[D] F. Effects `allocate_descriptor`, `control_socket`. No user buffer.
Require [AF_INET](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/socket.h#L193) (2),
[SOCK_STREAM | SOCK_CLOEXEC](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/net.h#L65-L80) (524289),
protocol 0. Success issues one fresh blocking unconnected TCP owner
with CLOEXEC, first for listener preparation and later a separate
client. E issues none and retains any listener. Reject NONBLOCK,
reusing the listener as client, or granting authority from a positive
word without acquisition. [Implementation](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L1660-L1731)
and [socket(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/socket.2#L27-L457)

### bind (49)

[D, M] S. Effect `control_socket`. Borrow the fresh listener candidate
and read all 16 initialized bytes with port zero, length exactly 16.
Preserve provenance through the sockaddr cast. The historical mutable
pointer spelling authorizes no output. Zero establishes a local binding
with kernel-selected port, without updating caller memory. On E retain
the owner for close only. Reject wildcard address, length 15, uninitialized
padding, or reading the chosen port from the input. [Copy in](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L246-L256),
[bind path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L1857-L1876) and [bind(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/bind.2#L34-L205)

### listen (50)

[D] S. Effect `control_socket`. Borrow the successfully bound listener,
backlog exactly 1. No buffer. Zero permits listener operations and
retains the owner. E leaves cleanup only. The
[kernel cap](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L1883-L1913) means no minimum queue or
progress promise. Reject a client operand, backlog 0, accept after
error or treating a queued connection as a newly owned fd.
[listen(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/listen.2#L29-L146)

### getsockname (51)

[D, M] S. Effects `modify_user_buffer`, `observe_socket`. Borrow
the listening owner. Exclusively lend the initialized 16-byte address
and a disjoint aligned (4) I32 length initially 16. For input capacity
c and native returned size k, [copy out](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L274-L299)
on success supplies exactly the first min(c,k) address bytes and then
the full four-byte length k. Only that prefix has new meaning. For
[this IPv4 path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/ipv4/af_inet.c#L797-L829) propose k=16 with
the bound loopback address and nonzero assigned network-order port,
conditional on the no-hook premise. E may follow partial output.
Retain listener and discard both outputs on E.
[Call site](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L2106-L2136) and [getsockname(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/getsockname.2#L25-L78)

Require the guarded variant to stop before client acquisition unless
raw status is zero and the returned length is 16. Prove input capacity
independently. A four-byte capacity can report 16 on success while
supplying only four bytes. Reject that case, length 0, 15, 17 or −1,
aliasing the length into the address, or using stale fields after E.
Require the address facts above by separate premise or field checks.
The existing scalar guard alone cannot prove them.

### connect (42)

[D, M] S. Effect `control_socket`. Borrow the fresh client and take
a new read loan on the same complete, unchanged endpoint after both
output loans end. Pass constant 16. No writes to caller memory. Zero
permits connected I/O without guaranteeing delivery. E (including
EINTR) leaves connection state unspecified. Retain the owner only
for close. Reject retry on that socket, stale port zero, another
address, unchecked length or listener substitution.
[Implementation](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L2077-L2099) and [connect(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/connect.2#L32-L240)

### accept (43)

[D] F. Effects `allocate_descriptor`, `control_socket`,
`modify_user_buffer` in the general declaration. Borrow the listener
after client connect success. Require both pointer slots zero. No
output loan or user write for this pair. Success issues a distinct
connected server owner, retaining listener and client. Plain accept
does not request CLOEXEC or inherit listener file status flags.
Exclude concurrent exec. E issues nothing and retains existing owners
without guaranteeing queue preservation. Reject non-null or mixed
pairs, accept4 substitution, mistaken CLOEXEC or closing a failed
result. [Allocation and address path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L1915-L2010),
[zero flags](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/net/socket.c#L2036-L2040) and [accept(2)](https://github.com/mkerrisk/man-pages/blob/0b390e80034f9e134560309840fc4053196523f9/man/man2/accept.2#L32-L339)

For every returning path close acquired server, client, listener in that
order. Failure at client acquisition closes listener only. Accept error
closes client then listener. Any close error forces application failure.
The exchange still requires independent read/write evidence for the
19-byte message, two separate buffers and stdout. For each offset i
prove 0 ≤ i ≤ 19, request 19−i only when i < 19, advance only by a
positive count within that remainder and consume only initialized
prefixes. Retry −4 with unchanged offset and renewed loans, fail on
other E or zero, compare both completed buffers and finish stdout before
success. Reject skipping cleanup after a short transfer followed by
error. Blocking, SIGPIPE and unbounded interruption remain separate
obstacles to a total application proof.

## Evidence required before any selection

1. Reconstruct each named wrapper from its typed AST, preserve names
   on round trip and recompute canonical BodyHash and dependency-bound
   ImplHash. Resolve the exact version, target, signature, interface,
   imports, public, required and provided contracts and the single raw
   primitive edge including its assumed contract. The ordinary empty
   requirement hash cannot discharge that edge. Check actual generated
   operands and continuation lowering. Reject a stale primitive, swapped
   argument, wrong width, changed number, extra call or renamed lookalike.
2. Require a separate exact reviewed catalog digest for selected entries.
   Reproduce ADR-059's `syscall_contract_hash` over compact sorted-key
   JSON of [schema, target, wrapper ImplHash, primitive contract hash,
   syscall contract], including pinned ABI sources and assumptions in
   that contract. A matched boundary is `ASSUMED`. Missing, revoked or
   mismatched facts remain `UNSUPPORTED`. The legacy AbiResult range
   predicate supplies no I64 memory or authority rule. For example, the
   admitted poll interval contains 2, refuting a maximum of 1 from that
   interval alone. The proposed single-record refinement must separately
   prove it. Likewise the wide wait interval admits 0. No vacuous range
   proof for exit.
3. Prove the caller's value guards, frame conditions, acquisition and
   cleanup at every join, including error outputs, with exact SPG call
   compatibility and checked control flow. D, M and P are review labels,
   without new schema fields. Defer any unexpressible obligation. Preserve
   the independent termination gate. Replay positives and the rejection
   cases above through ordinary MCP on File and SQLite, including
   reopen, stale evidence and changed contract controls. Require matching
   current `verification_runs`, provenance, obligations and certificates
   wherever applicable. A stored VERIFIED label, injected result or
   native O0/O3 comparison cannot replace that evidence.

## Independent decisions

| Decision | Narrow choice for review | Consequence of deferral |
| --- | --- | --- |
| D | Accepted for the three named success paths, role-specific borrows and consuming Linux close. | Actual issuing providers and protected storage still required. |
| M | Only the ADR-052 pipe2 and poll ranges and final-return rules accepted here. Other proposals need separate decisions. | Defer affected pointer roles, including execve for nested reads. |
| P | Permit the restricted single-thread split, child-only image replacement and thread exit, and parent-only pending-child consumption? Require an inheritance manifest and resolve uncertain wait disposition separately. | Keep 0007 blocked even if scalar statuses match. |
| Individual correspondence | Mark each numbered row independently for preparation or deferral under the stated ABI, outcomes, effects and dependencies. Reserve adoption for exact wrapper and primitive evidence. | Unselected rows remain unsupported, including scalar listen. |

A decision on one premise leaves all other gates open. No blanket catalog
or application approval is requested.
