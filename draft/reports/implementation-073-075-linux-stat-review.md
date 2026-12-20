# Linux x86-64 pathname stat boundary review for File.open

## Exact scope and provenance

The reviewed conditional scope is pathname syscall `stat` number 4 on Linux x86-64 LP64 and the `File.open` branch reached after the scoped `openat` returns ENXIO. It assumes normal direct syscall dispatch and return with no argument/result interposition and the standard VFS result convention of the modeled kernel. The modeled source is upstream Linux v6.12, commit `adc218676eef25575469234709c2d87185ca223a`. The [descriptor metadata review](implementation-073-075-linux-fstat-review.md#disposition-and-identity) records the same release tag and source pin. A deployment claim needs matching kernel and linked/loaded provider scope. The archived rule supplies provenance. Deployment and active catalog admission require separate correspondence to the exact ordinary wrapper, kernel and selected provider.

| Item | Identity or requirement |
| --- | --- |
| Archived wrapper | `(filename: CString, statbuf: MutPtr<stat>) -> AbiResult`, signature `e2609e3bd3736bab5ef8ed0ba95b88f6a3c379ef9aafa07203fd87a78818a622`, implementation `69fbc5a1878bb32d9bd16aab579c45d7c5df6ab95a84b9100ac3cdc43f2d912e` |
| Archived wrapper binding and rule | Linux x86-64 `syscalls.stat` interface `cb5159f39960c567e83dbfe3f2df04771dc91676c0906df935e427c65b9f50df`, syscalls VersionHash `12e672b313d44ffbf5cb3b6525a5a09a19e7089f281ce5372303e90792ee13df`, rule `9508e082956045eeb2283c5d1f2be6aec9293c61e6430140a4dab13771970ae9` |
| Archived compatibility | File.open → stat `ad1bf8557188c22abde783cd916ba939a1f7d7181e640a2ebbf0626acc2707a2`, stat → archived raw builtin `503cead3be10d9889a9a15adbab4a3747c0a967ec39c54b58c5a68a3ff08d979`, common required contract `64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509` |
| Checked C-string dependency in the archive | `stdlib.cstring_from_bytes` implementation `b4199476d83affc7e4b6f99a177496bdb6113947095c888f1331a40bfc42bcba`, File.open → conversion obligation `5b0c559d36cc1fd867932eec966b8b34bfced6ea07006867d87cafbed1aaeef3` |
| Exact restamped primitive | Active builtin VersionHash `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`, implementation `7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`, provider inputs `8ea2092f2503f9c401dd559c51db86b0f57a91b7dec9e42467043de3fdceea2f`. This scoped ABI transport is already separate from the pathname contract. |
| Register plan | Number 4 in RAX, shared C-string base in RDI, fixed exclusive output base in RSI, zero padding in RDX/R10/R8/R9, signed raw I64 status in RAX. RCX and R11 are clobbered. |

Linux registers `sys_newstat` at 4. The source signature explicitly separates `const char __user *filename` and `struct stat __user *statbuf`. [Syscall table](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L15-L18) · [Entry register definition](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L62-L77) · [newstat](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L474-L483)

## Separate caller obligations

**Input at raw word 0.** Supply a non-null live stable shared readable C-string allocation of (n+1) initialized bytes, with its first NUL at index (n). A checked owner remains live from address conversion through ordinary return. File.open's existing checked conversion rejects an embedded NUL in its ByteSlice rather than silently truncating the language path. It appends the NUL to a successful owned copy. At the fallback occurrence, derive the borrow from that exact existing owner, keep it live across the earlier open attempt and the later stat call, and exclude intervening writes/escape from the LLMLang caller. The input terminator is not the output extent and there is no raw count operand. [C-string conversion](../src/library/canonical_ast/c_string.rs) · [Archive caller comparison](../src/server/stdio_open_probe/comparison.rs)

The kernel's semantic lookup input ends at the first NUL. The pinned `getname_flags` copies into kernel storage, first with its inline-record limit and where needed with `PATH_MAX` (4096 including NUL). Empty input (first byte NUL) is rejected with ENOENT in this no-LOOKUP_EMPTY profile. If no NUL occurs in the first 4096 accessible input bytes, the path-copy branch returns ENAMETOOLONG, subject to earlier copy/allocation failure. Thus a live owned C-string longer than this bound can be passed as a valid initialized allocation and rejected. Proving mere callable safety does not require assuming that every caller path fits or that 4095 bytes guarantees a successful lookup. The word-at-a-time implementation can load a machine word spanning the NUL, then masks the suffix and falls back to bytewise reads on a fault. Do not claim that the physical read footprint ends at NUL or invent a padded input requirement for the shared C-string. [Kernel name ingestion](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L118-L212) · [Linux UAPI limit](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/uapi/linux/limits.h#L10-L14) · [Word and byte reads](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/strncpy_from_user.c#L23-L92)

The pathname copy consumes the input synchronously for this normal lookup and does not write through the input pointer. Its reference-counted kernel filename can temporarily store the original user pointer identity in audit metadata. The scoped source claim is about lookup using the kernel copy and the caller keeping its user allocation live through return, not a blanket statement that the address is never stored or that an audited system emits no records. The normal syscall audit-exit path releases its retained name references. [Pointer identity and kernel name](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L200-L212) · [Audit name lookup and retention](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/auditsc.c#L2197-L2245) · [Normal audit exit and reset](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/auditsc.c#L2049-L2083) · [Audit name release](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/auditsc.c#L928-L943)

**Output at raw word 1.** Supply another live, non-null, exclusive writable region of 144 bytes, naturally aligned to 8 bytes, at the base of its allocation. The 8-byte condition is the selected C-layout and caller contract. Derive the initialized `[U64; 18]` whole reborrow, with complete live-loan origin and lifetime facts and no alias with the borrowed input allocation. Do not infer separation merely from differing pointer values or from both operands having the same raw machine width. The size obligation is derived from the selected UAPI struct layout, not PATH_MAX or the language path length. [Linux LP64 struct stat](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L81-L112)

## Lookup, result and effects

A valid C-string establishes the pathname input and its lifetime. It
does not establish successful traversal or metadata access. The
readable owner is the same one used for the open attempt, but filesystem
and lookup context can change between operations. The fixed output loan
is fresh and disjoint for the later call. Kernel read granularity
beyond the NUL and the caller's proof that input allocation and mutable
output cannot alias are separate issues. The latter cannot use an
assumption about kernel byte-load granularity.

- **Lookup semantics.** `vfs_stat` uses `AT_FDCWD` and zero caller flags. `vfs_fstatat` adds `AT_NO_AUTOMOUNT`. The lookup sets `LOOKUP_FOLLOW` because the caller did not select `AT_SYMLINK_NOFOLLOW`, and leaves `LOOKUP_EMPTY` unset. Relative names start from the current working directory of this lookup. Absolute names use the task root in its mount/namespace context. A resolved final symlink follows to its target, where ordinary lookup permits. Access, links, loop limits, roots and namespace changes, symlink replacement, and filesystem failures can affect the second lookup. File.open's ENXIO fallback therefore obtains an independent later pathname observation. It cannot prove which object caused the prior error, equate this result to descriptor-based fstat, or guarantee path or metadata stability. Also avoid upgrading the implementation flag `AT_NO_AUTOMOUNT` into a global claim that no other operation could change mount or filesystem state. [vfs_stat flags](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/fs.h#L3352-L3363) · [Lookup flags and pathname path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L234-L245) · [vfs_fstatat](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L294-L345) · [Relative and absolute starting points](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L2478-L2503) · [Final component handling](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/namei.c#L1886-L1899)
- **Raw result.** Under native LP64 ordinary completed dispatch, conforming VFS, filesystem and security hooks, and no argument or result substitution, the signed I64 result is zero or an encoded errno in `[-4095, -1]`. The range follows the native error encoding, while the pathname lookup and metadata paths must obey the VFS result convention. `newstat` forwards pathname/VFS errors without normalization and uses `cp_new_stat` only after lookup succeeds. The same four x86 internal restart statuses excluded in the descriptor review remain internal on normal return. This result relation assigns no exhaustive reachable errno set, termination or retry guarantee. [Native errno classifier](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/syscall.h#L47-L68) · [VFS result convention and path lookup](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L285-L344) · [newstat result forwarding](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L474-L483) · [Normal return and restart scope](implementation-073-075-linux-fstat-review.md#scoped-kernel-and-caller-clauses)
- **Successful copy.** Zero means lookup, conversion and the entire native 144-byte copy completed. The pinned native layout and conversion initialize every byte of the UAPI representation. The caller needs only the little-endian unsigned U32 mode at output bytes `[24, 28)` from the VFS result of the final pathname lookup. [Mode conversion and copy](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L435-L483) · [Native declaration and padding initialization](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L81-L112)
- **Failure and narrow frame.** A negative result grants no initialized, unchanged, or guaranteed-prefix property for the output. Discard it. The marshalling routine only requests `copy_to_user(statbuf, &tmp, sizeof(tmp))`, so its direct user writes are bounded by that exact output region on both success and failure, including possible partial copy. That source boundary does not bound every process or kernel effect of pathname lookup, such as audit, revalidation, signal delivery or unrelated changes. The input and output arguments carry different access capabilities despite identical native pointer widths. [Direct output copy](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L469-L483) · [Linux user-copy bounds](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L49-L61)

The archived caller reaches this branch only for raw `openat` result
`-ENXIO` (`-6`). It allocates a distinct buffer and uses the same converted
pathname. Its short-circuit guard checks the new status is exactly zero
before masking the mode. Success with a nonregular mode yields
`NotRegularFile`. Success with a regular mode and every metadata error
yield `Other`. No descriptor was acquired by the failed open, and this
branch neither returns a File nor retries acquisition. The successful
acquisition branch instead uses fstat on the held descriptor, with
its own classification and cleanup. [Exact archived branch check](../src/server/stdio_open_probe.rs)

The active publication gate remains closed. The historical opaque
`MutPtr<stat>` lacks an exact selected structure layout row. The current
unbound UAPI layout and count-less fstat address diagnostic provide
geometry evidence only, and the diagnostic expects a U32 descriptor in
raw word 0. An active stat rule needs the exact ordinary pathname
wrapper with a checked shared C-string in raw word 0, a separate fixed
exclusive output in raw word 1, selected target layout, matching raw
primitive binding and obligation, and a reviewed pathname provider
premise. The ordinary caller proof must check owner lifetime and
disjoint live loans at the exact fallback occurrence, zero-status
dominance of the mode read, and the classification without transferring
any fact about the earlier target. The active descriptor review covers
different numbers. Separate fstat approval would supply neither the
C-string operand correspondence nor pathname conformance.
[Fixed ABI loan scope](../../research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md) · [Refusal-only fstat operand diagnostic](../src/server/fixed_output_diagnostic.rs) · [Active registry](../src/server/syscall_contracts.rs)

```mermaid
flowchart TD
    Input["Stable shared C-string through first NUL"] --> Lookup["Independent pathname lookup after ENXIO"]
    Lookup --> Copy["Convert and copy metadata"]
    Lookup --> Reject["Negative status, discard metadata"]
    Output["Separate exclusive 144-byte output loan"] --> Copy
    Copy --> Reject
    Copy --> Result["Status 0, test final object's mode"]
```

The pathname lookup follows the final symlink in its own lookup context.
The output mode describes that lookup, while the earlier open error
retains its original scope. The two loans have the same pointer width
and different access requirements.

## Independent observations

The existing archive/restamped metadata witness covers symlink retargeting, separate held-descriptor observation, a missing path, raw status and output canaries. The archived File.open witness also classifies a private Unix-domain socket via the ENXIO fallback and checks descriptor count on these rejections. [Archive witness](../src/server/stdio_open_probe.rs) The [independent C control](../build/server/tests/fixtures/linux_stat_cstring_observation.c) exercises the input-specific branches with valid complete storage at both operands. It resolves a relative symlink path from a private directory with live bytes after the first NUL, checks the returned mode against libc's independent target metadata result, and observes ENOENT on an empty path and ENAMETOOLONG for a stable C string whose first NUL is at index PATH_MAX. It checks adjacent guards on all cases and does not inspect the output on errors. It calls number 4 via libc's generic syscall adapter and therefore observes libc's `-1/errno` failure interface, not the raw signed I64 error channel already observed by the existing native comparison.

```sh
fixture="$PWD/draft/build/server/tests/fixtures/linux_stat_cstring_observation.c"
work="$(mktemp -d)"
cc -std=c11 -Wall -Wextra -Werror -O0 "$fixture" -o "$work/stat-O0"
cc -std=c11 -Wall -Wextra -Werror -O3 "$fixture" -o "$work/stat-O3"
(cd "$work" && ./stat-O0 && ./stat-O3)
```

Both passed on observed Linux 6.18.64 x86-64 GNU/Linux with Debian GCC 14.2.0-19. Build IDs are `2837813407612cd0bd7061b6327e4596581c1293` (O0) and `7181b3f67a886f810fd24db99d59dcf36aa0a809` (O3). These are benign host observations independent of LLMLang linking and do not attest the pinned kernel revision. The active rule and caller proof remain separate gates. [Descriptor metadata review](implementation-073-075-linux-fstat-review.md)
