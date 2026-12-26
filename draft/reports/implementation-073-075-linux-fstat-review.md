# Linux x86-64 fstat boundary review for PR 1069

## Disposition and identity

The active `File.open` path needs a checked way to obtain the type of the
object held by its acquired descriptor. Its archived implementation calls
`fstat` with a fixed writable metadata object. The existing dependent
byte-transfer route attaches extent to a count argument. This metadata
call carries only an address and needs extent and alignment from its
selected layout.

The following clauses are reviewed as conditional inputs for the exact
native Linux x86-64 metadata copy. ADR-059 still requires a separate
approval for the exact active wrapper and catalog digest. At
`21b1d66c`, active catalog entries cover read, write and the reviewed
descriptor operations, with a separate lseek correspondence. The
ordinary fstat wrapper, its fixed output operand and its caller proof
remain prerequisites to activation. [Result-domain decision](../adr/059-linux-syscall-result-domains.md)
· [Fixed ABI loan study](../../research/compiler-and-translation/RT-09/RT-09-FIXED-ABI-LOANS.md)

| Item | Scope |
| --- | --- |
| Modeled kernel source | Upstream Linux v6.12 commit `adc218676eef25575469234709c2d87185ca223a`, native x86-64 LP64, normal direct syscall dispatch and return, no entry or return substitution. A deployed kernel must be covered by the same scoped premise. |
| Exact operation | `fstat`, number 5, `sys_newfstat`, the U32 descriptor in RDI and the output address in RSI, signed I64 status in RAX. The four unused wrapper words in RDX, R10, R8 and R9 are zero. |
| Active primitive identity | `builtin.syscall` VersionHash `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc`, resolved implementation `7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`, provider inputs `8ea2092f2503f9c401dd559c51db86b0f57a91b7dec9e42467043de3fdceea2f`, interface `ff770f6fb402b2334146450bfb7ee3957f549f88449acffab47e42818e26bb6d`. The primitive dispatch and result transport are separate from the metadata operation premise. |
| Archived provenance | Archived syscalls fstat implementation `507db3c4e002153baf031401628a6fa66a0e0d43c55492db6bdc7b15111ba93f`, rule `788a70516207dcde6cc360ea13d224eef266f1cd5a924976fb0e6af093ddbb3f`, provided contract `64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`. A future active wrapper must acquire its own exact signature, body, contract, compatibility obligation, selected binding, and verification context identities. |

The upstream annotated v6.12 tag object
`06090c9b622a7e1f797e775db4c035e0d779b76e` points to the pinned commit. Its
Makefile declares 6.12.0. This checks repository reference and source
revision correspondence. GitHub's tag API reports `unknown_key` for the
signature, and no deployed kernel image was authenticated.
[Tag reference](https://api.github.com/repos/torvalds/linux/git/ref/tags/v6.12) · [Annotated tag object](https://api.github.com/repos/torvalds/linux/git/tags/06090c9b622a7e1f797e775db4c035e0d779b76e) · [Pinned Makefile](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/Makefile#L1-L6)

The kernel table registers number 5 at sys_newfstat. The native entry
passes RDI and RSI to the unsigned descriptor and output pointer and
stores the returned signed status in RAX. The two-argument kernel
prototype consumes no count. The wrapper preserves the raw status
before any libc-style translation to `-1` and a separate errno.
[Table](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/syscalls/syscall_64.tbl#L15-L18) · [Entry registers](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/entry_64.S#L62-L77) · [Kernel argument extraction](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/syscall_wrapper.h#L50-L59) · [Native dispatch](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/entry/common.c#L44-L88) · [newfstat](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L512-L521)

## Scoped kernel and caller clauses

1. **Caller obligation.** Supply a non-null user output base `p` with a live exclusive writable interval `[p, p + 144)`, naturally aligned to 8 bytes and valid for the synchronous call. The 8-byte alignment is a requirement of the chosen native struct layout and the typed caller guarantee. It is not a claim that x86-64 rejects any unaligned pointer. For File.open, an initialized 18-element U64 local provides the requisite byte extent and alignment after exact origin and reborrow checks. The fd is obtained from the caller's held descriptor capability when the caller claims identity of its file. Unsuccessful descriptor lookup can be exercised using an invalid descriptor and a valid output loan. [Native struct declaration and explicit padding](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L81-L112)
2. **Raw outcome.** On ordinary completed return, the signed raw status is
   zero or an encoded errno in `[-4095, -1]`. The x86 classifier applies
   `IS_ERR_VALUE` with `MAX_ERRNO=4095`. Invalid descriptor lookup yields
   `-EBADF`. On a successful lookup, the kernel forwards security-hook
   and filesystem callback status without clamping it, so the result
   proposition requires conforming hooks and filesystems whose errors
   follow the kernel errno convention and whose success supplies the
   requested basic metadata. The proposition also requires actual
   dispatch to the matching kernel handler without tracing or syscall
   user-notification substitution, alternate ABI, or emulation.
   [Native errno classifier](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/syscall.h#L47-L68) · [Threshold](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/err.h#L18-L28) · [VFS callbacks and descriptor lookup](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L136-L232) · [Seccomp substitution path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/kernel/seccomp.c#L1204-L1213)

   The four internal restart statuses `-ERESTARTSYS` (-512),
   `-ERESTARTNOINTR` (-513), `-ERESTARTNOHAND` (-514) and
   `-ERESTART_RESTARTBLOCK` (-516) lie inside the encoding interval and are
   excluded from modeled final results. Normal x86 userspace return
   handling resumes the call or produces an ordinary interruption status
   where applicable. This relation specifies no retry count, progress,
   or result on fatal/nonreturning paths.
   [Internal statuses](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/errno.h#L5-L18) · [Signal-delivery path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/kernel/signal.c#L264-L286) · [Return-to-userspace restart path](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/kernel/signal.c#L338-L363)

3. **Successful copy and mode.** With those external conditions, zero is
   returned only after VFS metadata resolution succeeds and
   `copy_to_user` reports zero bytes left. The native LP64 structure's 18
   declared fields cover its full 144-byte extent. The conversion
   initializes every field, including nanoseconds, and the target
   padding macro sets `__pad0` and `__unused[3]`. Thus all 144 bytes of the
   initialized UAPI representation are transferred on success. The
   caller consumes only the little-endian unsigned U32 `st_mode` at
   bytes `[p + 24, p + 28)`, equal to the mode from the VFS result for
   the object selected by descriptor lookup. The fact is scoped to
   that observation and gives no metadata snapshot or stability claim.
   [Native declaration and padding](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L81-L112) · [Timestamp fields](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/uapi/asm/stat.h#L5-L8) · [Conversion and copy](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L435-L472) · [Return condition](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L512-L521)

4. **Error output.** A negative status gives no initialized metadata, unchanged-byte, or initialized-prefix postcondition to the caller. Inside the output interval, bytes may remain unchanged or be partly overwritten. The caller discards the output on every negative status. The output copy can produce `-EFAULT` without implying that no stores occurred. The interval bounds errors, without specifying which are reachable. The generic conversion includes conditional `-EOVERFLOW` branches, and the final copy can return `-EFAULT`. [Metadata copy result](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L469-L472) · [User-copy contract](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L49-L82)
5. **Explicit copy footprint only.** The metadata marshalling path writes to user memory through `copy_to_user(p, &tmp, sizeof(tmp))`; the requested size is exactly 144 in this ABI. The copy helper contract forbids writes beyond its requested destination, so the direct metadata output copy may modify bytes only in `[p, p + 144)` on success or failure. The out-of-line implementation delegates to the same bounded inline operation and x86 forwards its requested size to `copy_user_generic`. This narrowly framed proposition does not state that all process memory and kernel state are preserved across a syscall. Signal delivery, tracing/interposition, instrumentation with extra writes, concurrent activity, unrelated filesystem effects and deployment correspondence remain outside its claim. At the source interface the copy uses the supplied pointer synchronously and does not store it for later use; independently checked caller/environment closure would still be required to use this in an executable theorem. [Explicit copy length](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/fs/stat.c#L469-L472) · [User-copy bounds](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L53-L61) · [Inline dispatch](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/include/linux/uaccess.h#L188-L225) · [Out-of-line dispatch](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/lib/usercopy.c#L23-L29) · [x86 copy forwarding](https://github.com/torvalds/linux/blob/adc218676eef25575469234709c2d87185ca223a/arch/x86/include/asm/uaccess_64.h#L138-L148)

The output obligation refers only to fstat. File.open's ENXIO path separately uses pathname-based stat and needs its own policy and proof. The fstat path still needs a typed caller proof of live exclusive storage, the exact lowered address and guarantee of a zero status before examining mode. Its archive's negative guard only suffices with the zero-or-negative proposition. Failure or wrong type after acquiring a File must follow its separately checked cleanup path.

```mermaid
flowchart LR
    Loan["Exclusive 144-byte destination aligned to 8"] --> Call["System call 5 with descriptor and base address"]
    Scope["Matching kernel and VFS, no interposition"] --> Call
    Call --> Lookup["VFS descriptor lookup"]
    Lookup --> Copy["Copy the native stat object"]
    Lookup --> Error["Negative status, discard metadata"]
    Copy --> Success["Status 0 after full copy, read st_mode at bytes 24 through 27"]
    Copy --> Error
```

The fixed extent belongs to the caller loan and the copy. The separate
status edge governs when the caller can read the mode.

## Active registry and remaining evidence

The existing ADR-059 status range can represent the scalar abstraction:
`value_range`, `min_success=0`, `max_success=0`, `can_fail=true` and
encoded errors `[-4095, -1]`. The four restart exceptions refine that
range for normal return. A consumer that needs their absence would
require an explicit premise representation beyond the interval. The
archived number-5 rule records the coarse `modify_user_buffer` and
`observe_file_metadata` effects for the archival primitive and contract.
Those effects do not express the fixed-layout loan or the mode
postcondition guarded by success. [Result-domain decision](../adr/059-linux-syscall-result-domains.md) · [Archived rules](../packages/syscalls/contract_rules.json)

The active descriptor review admits exact catalogued operations 2, 3,
72 and 257. Byte transfer and lseek have their own authorizations. The
fixed-output preflight validates the candidate operand geometry and
refuses selection. Using the fstat premise requires a selected ordinary
wrapper, a checked native layout and count-less ABI operand bound to
the exact raw provider, the proof of the exclusive live loan, and
authorization for the exact success, error and copy-frame conditions.
A matching historical record or layout does not supply those identities
or establish provider conformance. [Active syscall registry](../src/server/syscall_contracts.rs) · [Ordinary syscall correspondence](../src/server/dependent_syscall.rs) · [Refusal-only operand preflight](../src/server/fixed_output_diagnostic.rs)

## Independent benign functional detection

[The layout control](../build/server/tests/fixtures/linux_fstat_uapi.c) includes the target kernel UAPI headers and asserts number 5, width 144, alignment 8 and mode offset/width 24/4. [The native control](../build/server/tests/fixtures/linux_fstat_observation.c) directly invokes syscall 5 with ordinary, valid, canary-bracketed output storage. It observes zero and checks `st_mode` against libc's independently resolved fstat and known mode bits for a private regular file and a directory. The regular file is unlinked after opening so access via the held descriptor is visible. An invalid descriptor with the same valid storage observes raw `-EBADF`. The test never reads the output on failure. Adjacent canaries check the immediate boundary on all three observed paths. No deliberately inaccessible address or out-of-bounds operand is required.

```sh
fixtures="$PWD/draft/build/server/tests/fixtures"
work="$(mktemp -d)"
cc -std=c11 -Wall -Wextra -Werror -fsyntax-only "$fixtures/linux_fstat_uapi.c"
cc -std=c11 -Wall -Wextra -Werror -O0 "$fixtures/linux_fstat_observation.c" -o "$work/fstat-O0"
cc -std=c11 -Wall -Wextra -Werror -O3 "$fixtures/linux_fstat_observation.c" -o "$work/fstat-O3"
(cd "$work" && ./fstat-O0 && ./fstat-O3)
```

On Linux 6.18.64 x86-64 GNU/Linux with Debian GCC 14.2.0-19, the C layout compilation and both executables passed. Build IDs were `41709339bcab8dd22c6bda0a79c27105ca206fbe` at O0 and `d8f472a8cbd138ad37a0ef3acc6401e2a82424e5` at O3. These are bounded host observations of the scratch C probes. The probes exercised the running host kernel, whose correspondence to Linux revision `adc2186…` is unverified. The binaries are independent of the LLMLang wrapper. A future integration check should replay the same checks against the exact ordinary emitted artifact restored on File and SQLite at O0/O3, with the exact provider, call obligation and artifact identities. It must still reject missing/stale metadata authorization, incompatible target, and unproved output loans.

The next scope requires an ordinary wrapper with a checked fixed-size loan and exact provider registration, followed by the corresponding source and native checks for the File.open caller. [Assumption architecture](../../research/formal-verification/RT-36/RT-36-FORMAL-VERIFICATION-ASSUMPTIONS-AND-TRUST.md) · [Verification architecture](../adr/082-native-verification-ir-and-vcg.md)
