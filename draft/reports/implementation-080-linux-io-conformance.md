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
still exclude active instrumentation. The [isolated replay](#isolated-deployment-replay) below boots this image only under QEMU.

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

## Isolated deployment replay

Use the [runner](../../tools/bootstrap/check_linux_io_boot.py) on the build
above with the same combined catalog and server. Use Rust 1.85.1, static
glibc development files and the kernel build's gen_init_cpio. Set `qemu`
to the x86-64 emulator, `firmware` to the QEMU data directory containing
linuxboot_dma.bin and `bios` to SeaBIOS bios-256k.bin. The observed run used
Debian QEMU 10.0.13+ds-0+deb13u1 and SeaBIOS 1.16.3-2, unpacked locally
with the existing QEMU common files. No host installation or KVM is needed.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
python3 -Bu tools/bootstrap/check_linux_io_boot.py "$server" "$catalog" \
  "$work/v612/build" "$work/boot" "$qemu" "$firmware" "$bios"
```

Two builds yielded the same bzImage SHA-256
`3b8cb71caf642d7d254e4fb0ceb4138452dbda98e8fa20263dd6b73dc877bc92`.
A one-byte mutation failed before launch. The runner requires the offline
report digest, authors the six-function libc through MCP, imports the clean
Git checkout and rebuilds the pinned exports independently on File and
SQLite. Both stores run the File refusal controls and nine native host tests.
The private static link isolates duplicate Rust symbols by keeping just
the four errno and close bridge entry points global. The [record](implementation-080-linux-io-boot.json)
includes per-run hashes of the link inputs, executable and initrd. Those
artifacts can differ across builds even with identical package identities.
Compare the exact sources, refusal plans and observations across stores.

Each store booted three one-vCPU x86-64 TCG guests with the same kernel
and its own unchanged initrd. There was no guest disk, network or host
filesystem share. The tiny kernel lacks a console. The runner reads the
[PID 1 fixture](../../tools/bootstrap/linux_io_init.rs) result from registers
at CPL 3, pauses the VM and samples physical memory via private QMP. It
checks the full banner, user ceiling `0x7fffffffefff`, the word test, clamp
and iterator arithmetic bytes, and the patched STAC and CLAC around both
user-buffer sites. Bytes below are in memory order.

| CPU and command line | Guest result | R at 0x10c0b77 | W at 0x10c1502 |
| --- | --- | --- | --- |
| max,-fsrm | status 1 before mount or I/O fixture | e8343c0400 | e8a9320400 |
| max,+fsrm | status 0, mask 63 | f3a40f1f00 | f3a40f1f00 |
| max,+fsrm with clearcpuid=580 | status 0, mask 63, outside profile | e8343c0400 | e8a9320400 |

Only the middle row selected REP MOVSB. Both other rows contain relative
calls to rep_movs_alternative. The final control shows why CPUID and even
a successful round trip cannot identify the actual kernel alternative.
These are post-run code observations under the trusted local emulator,
without instruction tracing or independent attestation.

The six mask bits cover a fresh mode-0700 ramfs mount with distinct device
and statfs magic 0x858458f6, exact exclusive creation and EEXIST, zero and
16384-byte writes, interior reads including short count and EOF, full-size
read with guards, and a 255-byte component. The single process checks regular
file type, device, one link, CLOEXEC, access flags and count before transfers.
Wrong direction, device, invalid fd, oversized count, wrong modes, missing
EXCL, invalid component and insufficient padding are refused locally.
The checks cover this fixed private sequence only. The real File loop
remains unpublished.

## Conditional compiled arithmetic

The [64-bit queries](../../tools/bootstrap/linux_io_bounds.smt2) separately
check the unsigned chunk clamp, residual subtraction and count update,
bounded progress, addresses and the little-endian first-zero detector.
Z3 produced four unsat results for violations and four sat results for
feasibility or controls. Given a nonwrapping live interval, progress p,
remaining length n−p, clamped chunk m and residual u in [0,m], the iterator
advances by m−u and the new count equals n minus the new progress. Each
index below m lies in the loan. This includes zero count and full residual.
Dropping the residual or no-wrap bound admits counterexamples. For all
64-bit words the lowest marked bit identifies the first NUL, or zero if
absent. Later bits can overmark. Together with the integer word bound this
explains why the seven bytes beyond NUL matter.

The model assumes forward REP semantics, correct fault residuals and the
specified iterator entry. It does not prove translation or enumerate
external consumers. Neither CPUID, bytes nor arithmetic excludes deferred
access. The existing File countermodels still admit prefix corruption
without confinement, release or isolation on each outcome.

## Evidence still required before admission

1. For any production use bind the running instance to the exact image, effective FSRM REP sites,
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
