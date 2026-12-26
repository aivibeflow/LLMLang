# Bounded Linux I/O verification packet

**Decision pending. Keep File read_exact refused.** Apply only the four
[review rows R, W, O and release](implementation-080-linux-loan-review.md#proposed-group-decision)
and their [exact identities](implementation-080-linux-loan-review.md#identity-and-present-authority).
The scalar approvals remain separate. No input below grants permission or
installs code. The minimum File case needs R and its release, independently
of W and O.

## Exact offline input

On Linux x86-64 use GCC Debian 14.2.0-19, binutils 2.44, GNU make, the
usual kernel build prerequisites including bc, flex, bison, libelf and
OpenSSL development headers, Python 3 and Z3 4.13.3. Start in the repository
with a fresh output path and the upstream archive.

```sh
rev=adc218676eef25575469234709c2d87185ca223a
curl -fSL "https://codeload.github.com/torvalds/linux/tar.gz/$rev" -o "$work/source.tar.gz"
bash tools/bootstrap/build_linux_io_review.sh "$work/source.tar.gz" "$work/v612"
LC_ALL=C python3 tools/bootstrap/check_linux_io_image.py "$work/v612/build" > "$work/image.json"
sha256sum "$work/image.json"
```

| SHA-256 input or result | Digest |
| --- | --- |
| v6.12 archive | `8787cc90ca7740ab7c955b6fad83010dc600f14a6d94511b548703e4f0f40caa` |
| .config | `c5ddc841f60a52b9facfccc91adbc6d0bd9140b7963aeb8a0833ef7e4c3ce497` |
| vmlinux | `6cb2774eb586283e7c15db8747dc49e4b56e431d3cbe32aedd80d529ad6b05fe` |
| image.json | `874710c0320ed8e9da58d7ea7cda853f0b61543cbb3ec0bfa9fa9abd8eca7492` |

Both clean builds matched. The [recipe](../../tools/bootstrap/build_linux_io_review.sh)
fixes tinyconfig, LP64, MMU, ELF and initrd. Audit, userfaultfd, modules,
SMP, ftrace, kprobes, AIO and io_uring are off. EXPERT selects DEBUG_KERNEL
and the image has PERF_EVENTS and a syscall tracing entry. Deployment must
still exclude active instrumentation. This comparison image was never booted.

## What was checked

The [offline inspector](../../tools/bootstrap/check_linux_io_image.py)
emits symbol addresses and decimal offsets for 33 functions. Thirty independent
field mutations failed their byte checks. Separate changes to the configuration
and to a return instruction path failed the whole-file pins. These are
structural checks against the [source audit](implementation-080-linux-loan-review.md#pinned-source-audit).
Only three acyclic wrappers have their direct call sequences enumerated,
assuming normal callee return and exploring both branch arms.

* Dispatch for 0, 1 and 257 matches both the compiled jump table and the
  syscall table. Entry, SYSRETQ, IRETQ, EINTR and the two instruction-pointer
  rewinds are present. Each ksys wrapper has two call sequences, fd lookup
  alone or lookup, VFS and fdput_pos. Regular ramfs selects the generic
  iterators with null legacy methods and simple write_begin and write_end.
* R and W each have two FSRM alternatives. The first, for ITER_UBUF, is
  at `_copy_to_iter+0x57` or `copy_page_from_iter_atomic+0xb2`.
  The five-byte REP MOVSB site has a type 3 fixup at the following
  instruction and a non-FSRM call replacement. The type switch selects the
  saved-IP fixup. The checker locates residual subtraction, read progress
  before the EFAULT choice, write rollback, progress preference and both
  prefault byte fixups. The second copy site is for iovecs, outside scope.
* O adds O_LARGEFILE. The five do_sys_openat2 sequences cover flag failure,
  getname failure, fd reservation failure, failed open and install. Each
  sequence after successful getname ends in putname. Embedded threshold
  4064 exceeds the maximum 255-byte component. The word load at
  `strncpy_from_user+0x45` fixes up to +0x98, the byte load at +0x8b
  to +0xa2. getname_flags stores uptr and initializes a reference.
  putname can return with references remaining.

**Conditional arithmetic.** Four integer lemmas check REP residual and
offset bounds, rollback, aligned prefault probes and the last pathname
word. Z3 returned sat, unsat, sat for each premise set, its conjunction
with a violation and the violation with one bound omitted. These rely on
the modeled chunk clamp, architectural copy behavior, valid addresses
without wrap and first NUL. They prove no instruction semantics or release.

## Caller and provider replay

Run the [focused replay](implementation-080-linux-loan-review.md#focused-replay)
and [local checks](implementation-080-local-loans.md#replay) with a cold
combined catalog. The tested three-package checkout came from ordinary
MCP authoring, import and Git export of builtin, syscalls and stdlib
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.
The staged Rust replay checks the archive, reader, return layout, seven
outcome paths and countermodels for confinement, deferred access and
interference. Its forged all-return claim fails. The three-package replay
manifest had SHA-256
`6b02e09d518308c9429d573f9247ae541a14548ec9f496b586be62140c24a79b`.
Setting `LLMLANG_READ_EXACT_FRAME_REVIEW` to a fresh file for that replay
captured 18 frame checks and conditional prefix induction at
`ce5e9b60ab9c855835e203c5164433a64dcc8f4df0adfb06df4ef4b2fbb1c526`
with admission false. A larger catalog changes receipt-dependent hashes.

File and SQLite both rejected direct and named suffix calls at diagnostic
`531ac1443dc6ab19d2d3f74ae67c19ad93711d0e4a30280adbc0fb9321c344cb`.
Five checked inequality sums bound the suffix start and count given a
representable live range, progress strictly below length and length at most
16384. The empty case makes no call. Eight scoped storage diagnostics per
store cover exact source shapes including creation and boundary cases.
All 34 invalid variants and six stale imports per store failed. No local
comparison publishes a foreign call.

**Native observations.** Linux 6.18.64 on overlayfs ran the private
[adapter harness](../../tools/bootstrap/linux_loan_witness.rs) with the
actual syscall and errno exports. Nine tests passed, including a bounded 16384-byte
round trip, short read, EOF, errno, rejected owners and out-of-profile
nonblocking controls. The independent MemoryReader ran 3190 cases per
export at O0 and O3 on each store. Native behavior remains unchecked.

## Evidence still required before admission

1. Bind the running instance to the exact image, effective FSRM REP sites,
   no hooks, interposition, signals touching loans or asynchronous delegates,
   and the reviewed stable regular ramfs object or private directory. Exclude
   mappings, replacement, links, mount crossings and concurrent flag changes.
2. Establish or explicitly adopt only the selected row's all-return frame
   and release for that instance. Cover early errors, faults, restart through
   final return, all iterator or filename consumers, aliases, outstanding
   pins and callbacks. R preserves the unreported suffix on success only.
   Permit dirty loan bytes on error and credit none. W and O preserve the
   allocation and read only the specified range. A putname call or a
   successful copy alone cannot establish this.
3. Require a verified caller to supply live initialized storage, non-null
   in-allocation provenance even for zero count, disjoint errno, receiver
   and result storage, and isolation through observation. O needs provenance
   for seven bytes beyond NUL through lowering. A shortened CStr does not
   supply that evidence. File lacks a length bound and descriptor class.
   Restrict actual call sites or verify bounded splitting before using R.
   Any adoption still requires an exact authorized registry change and fresh
   caller and provider verification. No general ownership or liveness follows.
