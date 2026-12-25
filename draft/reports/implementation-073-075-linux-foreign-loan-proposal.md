# U147 foreign buffer review request

**Pending external review.** Nothing here grants a provider premise.
Keep 0004, 0005 and read_exact out of ordinary publication until the
applicable evidence is accepted and the caller obligations replay.

## Exact scope

The selected native Linux x86-64 syscalls package
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`
imports only builtin
`6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`.
All three interfaces have public contract
`64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
Their boundary evidence is separate from that empty contract. See the
[descriptor and transfer tables](implementation-073-075-linux-transfer-review.json)
and the [existing return counterexamples](implementation-073-075-readiness.md#read-return-evidence).

| Selected call | ImplHash |
| --- | --- |
| `read(fd: U32, buf: WriteBuffer<count>, count: USize) -> I64` | `ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627` |
| `write(fd: U32, buf: ReadBuffer<count>, count: USize) -> I64` | `65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c` |
| `openat(dfd: I32, path: CString, flags: I32, mode: U16) -> I64` | `16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06` |

## Requested decision per call

For an allocation of length N, the caller supplies a live range
[i, i+n) with 0 ≤ i ≤ N and 0 ≤ n ≤ N−i. The caller proves address
validity, initialized inputs, exclusive writable access or stable shared
read access, and absence of independent writers for the duration.
Neither the descriptor nor the path may introduce another writable
alias to that allocation. Interference by signals, concurrent aliases
or external mappings needs its own exclusion or proof.

1. **Read** may modify only the n loaned bytes. Preserve both allocation
   margins on every return. Retain the selected success rule for k
   returned bytes, 0 ≤ k ≤ n, preserving [i+k, i+n) including the whole
   range on EOF. On errno the loan itself may be dirty. A retry cannot
   use its contents as newly read bytes.
2. **Write** may read the supplied n bytes and may change no byte of
   that allocation. Include partial writes from interior suffixes and
   single diagnostic writes. A zero count grants no byte access.
3. **Openat** needs a stable initialized pathname through its first
   NUL. Require no writes and a reviewed bound on reads within the
   supplied storage. If the implementation needs padding, specify and
   prove the extra readable extent before admission. For 0005 limit this
   to AT_FDCWD, O_RDONLY | O_CLOEXEC with mode 0 or
   O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC with mode 0600.
4. **Each call** ends the foreign loan before control returns. No
   retained pointer, pending copy, delegated access or later read or
   write through the loan may survive. Cover success, short progress,
   zero, EINTR, EAGAIN and every other returning error. A later close
   cannot discharge an earlier loan.

Reviewers should identify supported kernels, descriptor classes, flags
and source evidence separately for each guarantee. Exclude interposition,
asynchronous or retaining devices and unreviewed descriptor kinds.
Inherited stdin/stdout/stderr and arbitrary paths do not themselves
establish those restrictions. A narrower approval requires a caller
proof of the restriction or continued refusal.

After approval, bind the exact scoped premises to new verification
receipts. Check 0004's 8192-byte loop and 0005's 16384-byte loop for
retry, partial progress, zero write, bounded diagnostics and initialized
slices. Prove fallible path construction and release, close the input on
second-open failure and check both close paths on transfer exit. The
separate raw libc pointer interfaces also require explicit provenance,
extent, alias and null/count contracts. No new syscall selection or
historical publication change is requested.

## Primary source trace for a restricted candidate

Consider upstream Linux v6.6 at
`ffc253263a1375a65fa6c9f62a893e9767fbebfa`, native x86-64, MMU,
synchronous buffered I/O on regular ramfs files only. Exclude O_DIRECT,
DAX, shared file mappings, concurrent descriptor replacement, tracing,
audit, instrumented copies, loadable hooks and asynchronous access.
Require separate private initialized user storage. For the two openat
modes above require a stable trusted ramfs directory, a single ordinary
component resolving there, no links or mount transitions, and at most
256 bytes including NUL plus seven readable initialized padding bytes.
This is a request for review, with no inference about the kernel running
the fixture or about arbitrary inherited descriptors.

* The [entry register map][entry] and [syscall table][table] give
  RAX numbers 0, 1 and 257, then RDI, RSI, RDX and R10 for the first
  four arguments. [MAX_ERRNO][errno] is 4095. This corroborates the
  existing error interval and supplies no memory guarantee.
* [VFS read and write][rw] bound the count and dispatch through the
  selected file operations. In the iterator branches [new_sync_read][sr]
  and [new_sync_write][sw] construct stack iterators for the supplied
  range and reject queued completion. The [ramfs MMU operations][ramfs]
  select the generic read and write iterators. The synchronous return
  check alone does not exclude retained pointers.
* [Buffered reads][read] copy folios into the iterator and advance by
  the number copied. [Buffered writes][write] bound each copy by page
  remainder and iterator count, prefault the source, and call
  [copy_page_from_iter_atomic][atomic]. [Iterator advancement][iter]
  clamps the requested size. Its [user copies][copy] use raw_copy_to_user
  or raw_copy_from_user on the normal checked path. The [uaccess
  specification][uaccess] explicitly forbids fetching or storing beyond
  either area and requires the uncopied destination suffix to stay
  unchanged. This local requirement is stronger evidence than an observed
  short read. It still needs composition over retries, prefaults, faults,
  interrupts, architecture-specific implementations and all early exits.
* [Openat][open] calls getname before descriptor installation and
  putname afterward. [getname_flags][name] copies the string but also
  stores the original user address in result->uptr and calls audit_getname.
  [The string copier][nul] can load an unsigned long before testing for
  zero. Masking post-NUL bytes in the copy does not bound the original
  load to the logical string. The extra seven bytes cover that word in
  the proposed short-path model. A language-level CStr view alone does
  not prove permission for wider reads through its derived pointer.
  Review the actual pointer provenance through the ABI, lifetime of every
  filename reference and absence of deferred readers before acceptance.

Outstanding evidence includes a reviewed kernel configuration and path
from every permitted entry to every return, proof that no observer keeps
the user address or can access it afterward, and a way for callers to
establish descriptor class, path scope, and noninterference. In particular
these restrictions do not follow from 0004's stdio arguments or 0005's
arbitrary argv. No general Linux, pipe, socket or device premise follows.

[entry]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/arch/x86/entry/entry_64.S#L68-L77
[table]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/arch/x86/entry/syscalls/syscall_64.tbl#L11-L268
[errno]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/include/linux/err.h#L18-L28
[rw]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/read_write.c#L450-L649
[sr]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/read_write.c#L379-L393
[sw]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/read_write.c#L481-L495
[ramfs]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/ramfs/file-mmu.c#L41-L50
[read]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/mm/filemap.c#L2617-L2832
[write]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/mm/filemap.c#L3932-L4096
[atomic]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/lib/iov_iter.c#L569-L601
[iter]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/lib/iov_iter.c#L117-L160
[copy]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/lib/iov_iter.c#L162-L198
[uaccess]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/include/linux/uaccess.h#L35-L59
[open]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/open.c#L1406-L1455
[name]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/fs/namei.c#L129-L206
[nul]: https://github.com/torvalds/linux/blob/ffc253263a1375a65fa6c9f62a893e9767fbebfa/lib/strncpy_from_user.c#L28-L78
