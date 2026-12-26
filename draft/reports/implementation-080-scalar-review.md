# ADR-059 scalar descriptor review request

**Pending.** Should the exact five-entry comparison catalog
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`
be accepted for correspondence with the five ordinary wrappers below
under the following premises? Approval would cover raw result intervals
and the listed possible effects only. It would confer no libc, ownership,
foreign memory, scheduling or durability proof. The server still refuses
all five. No trusted digest changed.

The [full identity vectors](implementation-080-linux-residuals.json)
under `pending.wrappers` include both historical and comparison pins,
ordinary signature, body, implementation, interface and obligation hashes.
The [independent receipt](implementation-080-scalar-review.json) records
the selected builtin, Rust projection digests, source blobs, definition
lines and solver results. All five original vectors reproduced.

## Proposed boundary text

Assume native Linux x86-64 LP64, standard dispatch without argument or
return interposition, the pinned declarations, and kernel, security and
filesystem implementations conforming to those declarations. Include
only ordinary userspace returns after restart processing. No x32,
compatibility entry, filter substitution, tracer injection, or promise
of eventual return. Interpret RAX as I64. Each result is either the
success below or an encoded errno in [-4095,-1]. No claim that every
point occurs. No narrower error set is needed. Effects are possible
effects, never an exhaustive frame.

| Number and operation | Argument words in order | Success | Comparison / ordinary ImplHash prefixes |
| --- | --- | --- | --- |
| 32 dup | U32 | Lowest available fd at allocation, 0 through I32 maximum, same open file description, close-on-exec clear | 0c6947df6 / 509362407 |
| 292 dup3 | U32, U32, I32 | Requested distinct newfd in the same range, atomically replacing any previous binding, close-on-exec according to flags | 403311d1d / 379b0a330 |
| 74 fsync | U32 | Zero, file synchronization reported successful | 937897341 / 024095648 |
| 77 ftruncate | U32, I64 | Zero, resize to requested nonnegative length on a supporting file, file offset unchanged | d61249685 / 33d59a2b0 |
| 91 fchmod | U32, U16 | Zero, mode change subject to masking, permissions and filesystem policy | 2184f4239 / cdb9e78d1 |

The exact raw builtin is 7ac885a1 in publication 6938aa72. Wrapper and
raw call use the empty function contract 64c40369. Boundary rows carry
the additional assumptions. Keep the historic versions immutable.
Use the current [ADR-059](../adr/059-linux-syscall-result-domains.md)
ABI and provenance header, no legacy remapping, and the five entries
keyed by their comparison identities. The checker reconstructs the
subset from the original full declaration rows and checks its digest.
It writes the five exact rules, ordinary bodies and call records to
`$work/descriptor-proposal.json` with admission disabled. The receipt
pins the export digest and each contract and rule hash pair.
No new grant follows from the nine existing conditional wrappers.

## Source trace

Linux [v6.12][kernel] is pinned to adc218676eef25575469234709c2d87185ca223a.
The [number table][table] lines 44, 304, 86, 89 and 103 match the rows.
[Entry][entry] and [dispatch][dispatch] select the x64 path.
[Wrappers][wrap] decode RDI, RSI, RDX, R10, R8 and R9. RCX and R11 are
clobbered. The proposed wrapper zero-fills unused registers, zero-extends
U32 and U16, sign-extends I32, and preserves all 64 length bits.
The kernel casts to each declared type via __SC_CAST. High bits of
narrow arguments need not be observed by the kernel. [Declarations][defs]
lines 375–376, 421, 433 and 511 agree. [Types][types] and
[POSIX types][posix] give unsigned short umode_t and signed long off_t.
[MAX_ERRNO][errno] supplies the error encoding. This definition alone
cannot prove that an arbitrary callback respects the interval.

* **dup.** [fs/file.c][file] lines 1379–1392 acquire the source via
  fget_raw, reserve with get_unused_fd_flags(0), install the reference
  or release it on failure. Lines 485–552 search the table and enforce
  limits. Lines 27–32 and 210–225 bound expansion by nr_open with an
  INT_MAX ceiling. Invalid source can return EBADF. Exhaustion and
  allocation failure can return EMFILE and ENOMEM.
* **dup3.** ksys_dup3 at lines 1321–1358 rejects unsupported flags and
  equality with EINVAL, checks RLIMIT_NOFILE and source validity, and
  maps expansion EMFILE to EBADF. [O_CLOEXEC][flags] is octal 02000000.
  do_dup2 at lines 1198–1241 can return EBUSY for a reserved slot.
  It installs under the files lock, releases the lock, and ignores the
  displaced file's filp_close result. [fs/open.c][open] lines 1516–1545
  include flush and POSIX lock removal. Neither close success nor
  isolation from concurrent descriptor reuse follows. See [dup(2)][dup].
* **fsync.** [fs/sync.c][sync] lines 180–221 route do_fsync(fd,0)
  through vfs_fsync and vfs_fsync_range. Missing fd and missing method
  yield EBADF and EINVAL. The method result is forwarded directly.
  [ext4_sync_file][ext4] illustrates EIO, journal and flush errors and
  advancing writeback error state. This is one implementation.
  [fsync(2)][fsync] does not guarantee containing-directory persistence.
* **ftruncate.** [fs/open.c][open] lines 156–208 reject negative
  lengths before fd lookup, check regular writable file, size and
  append restrictions and security policy. Lines 39–67 pass ATTR_SIZE,
  time and possible privilege removal to [notify_change][attr]. The
  latter forwards setattr errors. Account for discarded data, possible
  zero extension, timestamps, set-ID and capability removal and affected
  mappings. See [truncate(2)][truncate].
* **fchmod.** [fs/open.c][open] lines 636–682 take a temporary file
  reference, check mount and security policy, combine the S_IALLUGO
  portion with retained bits, and call notify_change with delegation
  retry. [chmod(2)][chmod] allows clearing set-group-ID even on success.
  Converting the historical U32 caller mode to U16 retains the low
  permission bits. It is not lossless for arbitrary U32 inputs.

## Conditional libc and ownership contract

For an exclusive current errno slot, assume no other writer or intervening
slot change. On encoded failure return I32 -1 and store the positive
negated errno. On success return the narrowed raw value and preserve the
slot. Reject any other raw word as outside the premise. Never negate
I64 minimum. The historical negative-only branch is justified only
inside the domain. Descriptor numbers passed from I32 preserve their
low 32 bits. Do not treat an invalid number as an owned handle.

For managed use, require live source authority and stable descriptor
table access across the call and state update, excluding concurrent
close, reassignment and signal-handler interference. Require replacement
authority over newfd for dup3. A successful duplicate creates a fresh
slot token sharing the open file description and offset. Retire the
displaced token exactly once, including when both slots already refer
to the same description. Other slots retain their tokens. Failure
leaves the caller's slot tokens unchanged under these assumptions.
No rollback of file contents, persistence, metadata or lock effects is
assumed. The model concerns one arbitrary slot and requires authority
from its caller. It cannot derive ownership from a C integer.

The [pure model](../../tools/bootstrap/linux_scalar_contracts.py) checks
register words against the typed AST, ordinary result conversion, errno
and this abstract transition. Z3 4.13.3 produced 33 unsatisfiable
counterexample queries and 47 satisfiable reachability or mutation
controls. These include I64 minimum, swapped dup3 descriptors, wrong
extension, lost offset bits, stale ownership and clobbered errno.
The [MCP checker](../../tools/bootstrap/check_linux_scalar_review.py)
replays named tails under the real provider. It compares Rust-generated
ordinary and comparison identities and the call obligation to independent
vectors. Five exact and fifteen malformed applications failed without
revision change. Twenty rehashed evidence substitutions were detected.
No code for these five calls was emitted or executed as an admitted
wrapper. Kernel conformance, compiler correctness and real caller
ownership are outside the model.

## Other 79 tails

The receipt gives every operation's source location and historical
return grouping. All 79 x64 table numbers and native SYSCALL_DEFINE
parameter lists matched, including both x86 I/O permission configs.
These are declaration checks. The following path review is selective.

* **36 status returns.** sync and sched_yield return zero in fs/sync.c
  and kernel/sched/syscalls.c. The other 34 allow errno. Separate
  credentials and namespaces, signals, scheduling, descriptor operations
  and memory policy. syncfs can advance the superblock writeback error
  cursor even on failure. fdatasync uses do_fsync(fd,1). fadvise64 can
  forward a filesystem callback. Disabled ioperm and iopl return ENOSYS.
* **15 descriptor returns.** Separate fresh allocation, duplication
  and cross-process acquisition. dup2 allows equal descriptors after
  validation. eventfd and eventfd2 share do_eventfd, timerfd_create
  checks clock and capability, and userfaultfd can fail a policy check.
  A common numeric interval gives no common ownership transition.
* **Seven identity observations.** kernel/sys.c lines 967–1017 use
  namespace-relative PIDs and mapped IDs. getppid can be zero. These
  seven are the smallest plausible next independent review group.
* **Four process group and session results.** Hold getpgrp,
  getpgid and getsid for a domain correction or an explicit visibility
  premise. [kernel/fork.c][fork] inherits group and session references
  even for a new namespace's child reaper. [kernel/sys.c][sys] uses
  pid_vnr and [kernel/pid.c][pid] returns zero for invisible IDs.
  Their historical minimum of one is unsafe to carry over unconditionally.
  setsid creates a session. setpgid belongs to the status group above.
* **Distinct results.** setfsuid and setfsgid return previous mapped IDs
  even on refusal. personality and umask return prior state. alarm
  returns rounded remaining seconds. getpriority uses the raw 1–40
  scale. Scheduler policy and priority queries differ from each other.
  IPC identifiers, protection keys, timer overrun counts and tee byte
  counts each need their own range and effects. [pause][pause] yields
  internal ERESTARTNOHAND. [Signal exit][signal] can restart or deliver
  EINTR. It is no ordinary zero-success operation.

## Next gate and reproduction

After owner review, pin a separate approved correspondence record for
the exact five and their provider, rerun negative graph and native
controls, then prove actual errno callers against the selected wrappers
before publication. Keep the three visibility-sensitive entries out
until separately corrected. No changes to hardware authority, foreign
loans, File read_exact, U147 or the final matrix follow from this review.

Supply clean Linux and man-pages source roots at the commits below and
a fresh work path. Use the unified-conformance server and Python z3-solver.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
LLMLANG_SYSCALL_PROJECTION_REPORT="$projection" cargo test --locked \
  --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib \
  all_shipped_syscall_consumers_agree_with_the_registered_boundaries
python3 -Bu tools/bootstrap/check_linux_scalar_review.py "$server" "$projection" \
  "$linux" "$manpages" "$work" draft/reports/implementation-080-scalar-review.json
```

[kernel]: https://github.com/torvalds/linux/commit/adc218676eef25575469234709c2d87185ca223a
[table]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl
[entry]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L50-L76
[dispatch]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/common.c#L42-L55
[wrap]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/syscall_wrapper.h#L56-L59
[defs]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/syscalls.h
[types]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/types.h#L24-L26
[posix]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/asm-generic/posix_types.h#L87
[errno]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/err.h#L18
[file]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/file.c
[flags]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/asm-generic/fcntl.h#L63
[open]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/open.c
[sync]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/sync.c
[ext4]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/ext4/fsync.c#L129-L180
[attr]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/attr.c#L378-L512
[fork]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/fork.c#L2553-L2561
[sys]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/sys.c#L1153-L1221
[pid]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/pid.c#L485-L502
[pause]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/signal.c#L4686-L4693
[signal]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/kernel/signal.c#L268-L352
[dup]: https://github.com/mkerrisk/man-pages/blob/091fbf1fef4808f0ccfe0ff8c333aedf833b8782/man2/dup.2
[chmod]: https://github.com/mkerrisk/man-pages/blob/091fbf1fef4808f0ccfe0ff8c333aedf833b8782/man2/chmod.2
[truncate]: https://github.com/mkerrisk/man-pages/blob/091fbf1fef4808f0ccfe0ff8c333aedf833b8782/man2/truncate.2
[fsync]: https://github.com/mkerrisk/man-pages/blob/091fbf1fef4808f0ccfe0ff8c333aedf833b8782/man2/fsync.2
