# Linux x86-64 loan decision for the pinned provider

**Pending review. No new foreign assumption is active.** This supplements
the [v6.6 proposal](implementation-073-075-linux-foreign-loan-proposal.md)
on base `92b052d5cdba7fbbe350cd54a429d079dce674a3`. The decision concerns
three returning operations under [ADR-059](../adr/059-linux-syscall-result-domains.md)
and one [ADR-060](../adr/060-stdlib-io-sync-files.md) consumer.
The five scalar result decisions confer no memory authority.

See the [exact image and remaining approval packet](implementation-080-linux-io-conformance.md) for the compiled comparison and caller replay.

## Proposed group decision

Review R, W and O together for one environment. Record accept, reject or defer
**separately** for each row and for release. Defer all pending configuration,
return-path and lifetime review. Even acceptance would still require caller
evidence, a separately authorized exact registry change and fresh receipts.
There is no permissive fallback for other operations or descriptor kinds.

Use only upstream [v6.12 native entry][entry] at
`adc218676eef25575469234709c2d87185ca223a`, x86-64 MMU, untagged user
addresses, FSRM selected, ordinary dispatch without argument or result
interposition. Require a fixed reviewed kernel build, no tracing, emulation,
audit, injected faults, userfaultfd, instrumentation, custom hooks, asynchronous
delegation or alternate copy paths. For transfers require a stable regular
ramfs descriptor with the corresponding access, synchronous buffered I/O,
no direct I/O, DAX, mappings, concurrent replacement or flag changes.
Allow an interior range of 0 through 16384 bytes per call. This covers the
sizes in 0004 and 0005 only. No descriptor classification follows from stdio.

| Row | Loan and requested effect on **every** ordinary return |
| --- | --- |
| R · read (0) | Exclusive initialized WriteBuffer at parameter 1 with extent parameter 2. Confine stores to that exact range. On success retain the reviewed prefix and unchanged suffix including zero. On error permit dirty bytes anywhere inside. |
| W · write (1) | Stable shared ReadBuffer at 1 with extent 2. Read only within the loan, preserve the whole allocation. Prefaults and rejected copies can read beyond the reported count within that loan. |
| O · openat (257) | Stable shared pathname at 1, one nonempty ordinary component other than dot or dot-dot, first NUL within 256 bytes, seven more initialized readable bytes, preserve the allocation. Limit reads to this padded range. |
| Release · R/W/O | No retained loan pointer, deferred access, callback, pin or outstanding copy on success, short count, zero, interruption, would-block or any other normal return. Include restart paths up to the actual user-visible return. |

O additionally requires AT_FDCWD in a stable private ramfs directory,
no links or mount crossings, and either O_RDONLY with O_CLOEXEC and mode
zero, or O_WRONLY with O_CREAT, O_EXCL, O_CLOEXEC and mode 0600. Require a
regular file on success. Account for the kernel's O_LARGEFILE addition.
Arbitrary argv, unclassified File, pipes, sockets and devices remain outside.

The caller proves live initialized storage, pointer provenance through
lowering, non-null even at zero count, in-allocation bounds without wrap,
and disjointness from errno, receiver and result locations. Zero count
licenses no byte access. Exclude independent mutation by aliases, signals,
other threads, shared mappings or external agents through the next observation.
Exclude independent readers of the exclusive loan. The provider must still
establish confinement and release. An exclusive source borrow cannot certify
kernel behavior. A descriptor number or return word establishes none of these
environment facts.

## Identity and present authority

Use the [transfer packet](implementation-073-075-linux-transfer-review.json)
combined digest `269d4ad89de945f181888db1cfa0b006ea045d2048fa04b3c4fc814978606998`.
The packet's adapter ImplHashes and ordinary implementations are distinct.
The [MCP check](../../tools/bootstrap/check_linux_loans.py) compares the
ordinary binding, prototype, ABI role, primitive obligation and reviewed
correspondence with the respective transfer or descriptor catalog.
The exact syscalls version is
`e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d`.
Its builtin version is
`6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`,
with syscall implementation
`7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`.

| Row | Ordinary ImplHash |
| --- | --- |
| R | `ee30be7192c42af4629e78a1e56f32b68c6d21f1df37be1d25039d0746b91627` |
| W | `65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c` |
| O | `16ed5b5bd490177652aaecbef79ed4815a697e760cc999b8caf381ecff601d06` |

The three refused request hashes below identify the exact proposed review
subjects. They cannot serve as proof receipts. The File site must refer to R.

| Row | Review query |
| --- | --- |
| R | `3ecaeb67ee6583fc75bbd7812d0bdd3f32a7ff3bc38a71f56aea86d94187bf2a` |
| W | `f54b225623bc3d0b40f73bc0a436364407426b55dc5082051138119064024484` |
| O | `17d2fe85088c6d1bb5d3ee1288967065ad23d215dcf17f6e491d131b13b00c6f` |

The [authoring check](../src/server/foreign_loan.rs) can authenticate local
requirements and compare exact pins. Its review hash identifies a refused
request. It grants nothing and cannot replace graph resolution. The separate
[File site](../src/server/memory_read.rs) commits to the source, signature,
selected local reader and request hash. Its File receiver at parameter 0 is
exclusive and the exclusive destination suffix is parameter 1. For the closed
MemoryReader the verifier replays the exact implementation identity, full
named body, nominal declarations and canonical branch tree before constructing
conditions. Only the progress arm stores one byte at suffix index zero.
The receiver holds scalars and there is no escape or external call beyond
intrinsic length. The normal target, intrinsic, proof and native gates remain.

The two paths have different evidence. Only the source-replayed path
can supply the current induction plan.

```mermaid
flowchart TD
    A[Exact reader binding and prefix contract] --> B{Receiver and source}
    B -->|MemoryReader| C[Replay closed branches and byte store]
    C --> D[Check provider and loop conditions]
    D --> E[Replay proof and native binding]
    B -->|File| F[Check exact exclusive suffix site]
    F --> G[Identify pending read review]
    H[Raw libc read, write or openat] --> I[Identify pending operation review]
    G --> J[Refuse publication]
    I --> J
```

## Pinned source audit

* The [table][table] and [entry][entry] place the user pointer in RSI and
  count or flags in RDX. [VFS][vfs] can reject before dispatch, cap the
  count, call a legacy method or choose an iterator. The synchronous helpers
  create a local request and [single user buffer][ubuf] with direction DEST
  for R and SOURCE for W. Their queued-result assertion alone cannot rule
  out retention. [ramfs inode creation][inode] and [operations][ops] select
  the generic iterator implementations for regular files.
* R follows [buffered filemap_read][read] through the [folio bridge][folio]
  and [page loop][page]. At each [user step][step] the length is
  [clamped][clamp] to remaining count. If a chunk of length m leaves u
  uncopied, the next offset advances by m−u and remaining decreases equally.
  [Usercopy][copy] and the [raw copy contract][raw] support the local bound
  and unchanged tail. The file loop accumulates copied bytes before handling
  short copy and returns accumulated progress preferentially over an error.
  This supports a conditional induction over contiguous chunks.
* W [prefaults and copies][write]. The [prefault helper][fault] bounds
  the requested span and [fault_in_readable][gup] probes the first byte
  and page starts. [Atomic copy][atomic] reaches the same iterator bound
  in the opposite direction. The generic loop can revert an iterator
  and retry. [ram_aops][ram] returns the copied count at write_end and
  zeroes a short tail in the file folio, hence the disjointness condition.
  Both directions depend on [x86 raw copy][arch]. Restrict review to the
  REP MOVSB alternative and require fault and exception-table review for
  that build. No claim about the other assembly alternatives follows.
* O [validates flags, obtains a name and releases a reference][open].
  [getname_flags][name] handles allocation and copy failures and may copy
  again for long names. Require the short limit below the build's embedded
  threshold. [Word loads][nul] precede the zero test and a fault can fall
  back to byte loads. Masking copied bytes cannot undo the load. A CStr
  ending at NUL supplies no provenance for padding. The filename also keeps
  uptr. [Audit reuse and registration][audit] compare the original address
  and can increment the reference count. [putname][put] frees only on the
  last decrement. This explains why release needs an independent argument
  even when all observed bytes are unchanged.

These local steps do not close every early exit, fault, restart, notification
or lifetime path. Next review the selected kernel configuration and compiled
copy path, enumerate every consumer of the iterator and filename across
normal exits, and supply deployment evidence for descriptor class, stable
namespace, noninterference and padded pointer provenance. No native probe
establishes universal applicability.

## What the loop may count

For owner size N, destination [b,b+n) and reported progress p, require
0 ≤ p < n and b+n ≤ N before dispatch. R lends exactly [b+p,b+n).
Both margins and [b,b+p) must survive **every** return. Positive k ≤ n−p
appends exactly k reported bytes and advances p by k. EOF returns
UnexpectedEof with p. EINTR retries from p. Other errors return the mapped
cause and p. An earlier failed attempt can dirty the unreported suffix even
if a subsequent EOF preserves its immediate input. No error path credits
those bytes. Empty requests succeed without a loan. This is partial
correctness and makes no termination or stream snapshot claim.
The [conditional controls](../src/server/read_exact_provider.rs) distinguish
unbounded writes, retained access without visible effects and interference.
EOF preservation alone cannot discharge any of them.

## Focused replay

Use a fresh work directory, Rust 1.85.1 and Z3 on Linux x86-64. Set
`server` to the built unified-conformance binary and `catalog` to the
combined File catalog from the base regeneration with `--linux-open`.

```sh
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- read_exact memory_read
python3 -Bu tools/bootstrap/check_memory_read_exact.py "$server" "$work/memory"
LLMLANG_MEMORY_ARCHIVE="$work/memory/snapshot/checkout/stdlib" \
  cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib reject_stale_native_stream_proofs -- --ignored
python3 -Bu tools/bootstrap/check_linux_loans.py "$server" "$catalog" "$work/loans" --file-control
```

The checks independently recompute review digests, replay actual approved
correspondences and reject single-import substitutions for all four sites.
The private native harness exercises a wider set of descriptors as controls.
It does not establish the proposed environment. The SMT cases include a
dirty interrupted suffix followed by immediate EOF or short progress and EOF.
Neither case requires that a particular Linux filesystem produce that trace.

[entry]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L50-L78
[table]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L12-L269
[vfs]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/read_write.c#L478-L748
[ubuf]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uio.h#L365-L377
[inode]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/ramfs/inode.c#L60-L77
[ops]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/ramfs/file-mmu.c#L41-L50
[read]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/mm/filemap.c#L2610-L2834
[folio]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uio.h#L186-L203
[page]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/iov_iter.c#L349-L376
[step]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/iov_iter.h#L24-L36
[clamp]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/iov_iter.h#L291-L301
[copy]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/iov_iter.c#L17-L59
[raw]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L40-L61
[write]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/mm/filemap.c#L4015-L4189
[fault]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/iov_iter.c#L90-L117
[gup]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/mm/gup.c#L2218-L2246
[atomic]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/iov_iter.c#L460-L491
[ram]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/libfs.c#L960-L999
[arch]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/uaccess_64.h#L110-L149
[open]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/open.c#L1399-L1448
[name]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L129-L211
[nul]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/strncpy_from_user.c#L28-L86
[audit]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/auditsc.c#L2198-L2246
[put]: https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L265-L283
