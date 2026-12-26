# Whole-place Linux 0006 operands

Base `17e38ac4360c96701520324d192910b4e7e4259b`. The two conditional
[dispatch assumptions](../adr/059-linux-syscall-result-domains.md#conditional-dispatch-for-0006)
are accepted. **Both ordinary wrappers remain refused.** No application,
kernel operation, provider binding or catalog entry was published.

## Exact selected experiment

Run `python -B tools/bootstrap/check_pipe_pod.py SERVER FRESH_DIRECTORY`
with a unified-conformance server. File and SQLite restored the Linux
example graph from clean Git. Each checked the selected builtin syscall
`7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037`,
then staged both declarations, layouts and registered types in the open
syscalls workspace. The ordinary tails used the existing exclusive
borrow descriptor with the respective actual nominal declaration hash.

| Tail | Parameters in order |
| --- | --- |
| `{ builtin::syscall(293, place, flags) }` | exclusive PipeSlots, I32 |
| `{ builtin::syscall(7, place, count, timeout) }` | exclusive PollFd, U32, I32 |

Both yielded `InvalidArguments` with `unified parameters must be scalar types`.
For each tail the shared, other nominal type, wrong number, partial field,
repeated place and swapped operands also failed without changing revision.
These 14 refusals per store occur before foreign permission checking. A
separate forged builtin pin failed with `MissingDependency`.

The ordinary [scoped call projector](../src/library/canonical_ast/scoped_syscall.rs)
has no 293 or 7 prototype. [AbiOperand](../src/library/canonical_ast/package_call.rs)
has no address for a nominal record. The [validator](../src/library/canonical_ast/dependent_call.rs)
and [native lowering](../src/server/native/dependent_tail.rs) require the
specific stat output, C string or dependent byte extent. A count of one
pollfd is not a byte count. Pipe flags cannot serve as an extent. The
stat output is eighteen U64 words. Reusing any of these forms would
misdescribe the checked loan.

## Positive storage control

Both stores verified and committed the same pure five-function package
`88457b0ea77dc1cfaead7925debc12b164fa7020126f14a3e7a7bab9da79cfd4`.
The control PipeSlots declaration
`f7199d6a541d54dd525ce772eddc61175c20b45a1499ec5b3f685f0f793a81f3`
has layout `49fd67bdce3affad9289e36462909efe1826b0c4905e52efda71d2cebdb3b923`.
Both exclusive member observations bind the registered type and layout.
The reflexive state predicate allows all I32 contents. This copyable
scratch record carries no ownership or validity claim.

The two I32 fields occupy offsets 0 and 4. PollFd uses I32, I16, I16 at
0, 4, 6. Each layout is eight bytes, stride eight, alignment four, no
padding. Separate O0 native observations confirmed addresses, disjoint
storage, initialization to -1 and clearing five revents values. Rust
rejected the field, wrong same-size record and live alias substitutions
on each store. Native observations are unchecked. No syscall was run.
The base [conditional lowering and root checks](../../plan-adr.md#u123127-conditional-kernel-decision-for-0006)
cover modeled errno paths, stale graph and explicit restart refusals
separately. They establish no correspondence for these new records.

## Minimal representation decision requested

Permit a closed whole-record address adaptation in the ordinary scoped
ABI only for these two tails. Keep the existing named borrow signature.
Bind the direct exclusive operand at slot zero to the exact registered
declaration, layout, type, target and one of two frame roles. Encode
that distinction in canonical validation, hashing and replay. Require
the two-I32 POD as one complete initialized output place and the exact
poll record as one initialized input with write range [6,8). Never
materialize an address as a source value. No field, cast, subrange,
other record, general pointer or new array syntax is needed.

Require the selected primitive and exact wrapper proof, RAX number,
RDI whole base, RSI sign-extended flags 524288 or zero-extended count 1,
RDX zero or sign-extended timeout 10 or 1000, remaining argument words
zero, original clobbers and memory ordering. Check stable exclusive origin
through final return including internal restart and no later explicit
process restart access. Require the existing error discard, separate
protected D issuance, reader applicability and consuming cleanup proofs.
Absent any of these checks, keep the operation unavailable.
