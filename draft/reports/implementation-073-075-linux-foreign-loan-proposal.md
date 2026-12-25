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
