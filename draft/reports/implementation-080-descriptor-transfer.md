# Descriptor transfer at the Linux scalar boundary

Base commit `7f66acfd76cce976dfff762a11bcc9265d5d3952` retains the
[approved scalar catalog](implementation-080-scalar-approved.json)
`071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843`.
The [scalar publication receipt](implementation-080-scalar-publications.json)
continues to select the five integer wrappers and their libc callers.
On an ordinary return under the approved Linux v6.12 native x86-64 LP64
dispatch premises, dup and dup3 narrow success in 0..2147483647 and
leave current errno unchanged. Encoded errors in −4095..−1 produce −1
and store the positive errno under the existing exclusive current-slot
premise. The possible allocation and replacement effects grant no ownership.
Verification reports the missing descriptor relation separately as
`UNSUPPORTED` for these libc calls.

## Conditional composition of existing providers

[ADR-060](../adr/060-stdlib-io-sync-files.md) specifies the shared open
file description of a duplicated standard stream.
[ADR-065](../adr/065-affine-resource-contracts.md) admits the protected
File acquisition by fcntl on 0, 1 or 2 with F_DUPFD_CLOEXEC and minimum 3.
The [managed receipt](implementation-080-descriptor-transfer.json) binds
the original nine-wrapper import, stdlib version, bindings, obligations
and three supplemental queries returned by ordinary verification.

The verifier reconstructs the exact acquisition, checks the emitted fcntl
and primitive edges, and matches cleanup, explicit close and seek evidence
for the same record and layout. The six paths per standard stream assume
an earlier successful call, a stable standard slot and no interference.
Failure to duplicate issues no token. Failed flag inspection or incompatible
access cleans up the new token. Returning a File moves its fresh identity
to the caller, who can drop it, close it, or seek through an exclusive
borrow and then close it. Close consumes on success and error without retry.
The first owner remains available until its own cleanup. The standard
slot and unrelated owners are preserved. Position on seekable streams
is shared through the description, so there is no independent offset
frame for a peer. This checks a composition of selected providers.
It does not verify arbitrary application control flow.

## Missing external condition for a managed dup or dup3

A future adoption would need the following relation over a caller's
descriptor table on ordinary returns. No such transition is enabled here.

* Borrow a live source without conflicting loans. Exclude concurrent
  reassignment, close, reuse, signal interference and relevant competing
  writes through the operation and cleanup. For dup3 reserve a distinct
  requested slot exclusively, proving vacancy or holding its sole
  replaceable, unloaned owner.
* On success dup selects a previously vacant slot distinct from the source.
  Dup3 returns exactly the requested slot and atomically retires its
  displaced owner once if occupied, even for the same open file description.
  There is no separate close of the displaced number. Install a fresh
  generation distinct from all past acquisitions. Share the source
  description, position and status flags. The descriptor close-on-exec
  bit is clear for dup and follows the accepted dup3 flags 0 or O_CLOEXEC.
  Preserve the source and every other slot binding.
* On failure issue and retire nothing, preserving the tracked map.
  On later validation failure after success, release the new acquisition
  exactly once. Stale generations cannot consume a successor. No rollback
  of an already successful replacement follows.

The [independent model](../../tools/bootstrap/linux_descriptor_conditions.py)
checks 35 cases per store, with 12 satisfiable and 23 unsatisfiable.
Interval-only countermodels allow source aliasing, an occupied result,
a changed failure frame or a wrong dup3 destination. These demonstrate
missing information in the premise. The candidate checks assume the
proposed slot transition and test its consequences. Neither solver
examples nor native observations establish kernel correspondence.
There is no general foreign memory, loan, lock, file contents, metadata,
durability or progress guarantee. Linux read_exact remains gated.

## Focused replay

Use Linux x86-64 with Rust, Git, Python z3-solver and strace injection.

```sh
cargo build --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --bin llmlang-server
export PYTHONPATH=tools/bootstrap:draft/build/server/tests
server="$PWD/draft/build/server/target/debug/llmlang-server"
work=$(mktemp -d)
for kind in managed raw
do
  python3 -Bu tools/bootstrap/check_linux_descriptor_transfer.py "$server" "$work/$kind" "$kind" || exit 1
done
cargo test --locked --manifest-path draft/build/server/Cargo.toml \
  --features unified-conformance --lib -- native_resource::affine:: dependent_syscall::tests syscall_contracts::scalar
```

The [MCP test](../../tools/bootstrap/check_linux_descriptor_transfer.py)
authors and publishes each graph, imports fresh Git packages into cold
File and SQLite stores and repeats verification with generation cache hits.
Seven managed mutations per store challenge exact acquisition, move,
alias and close forms. These fail at source validation. Affine unit tests
exercise stale identities after reuse and conflicting loans directly.

The native O0 witnesses on Linux 6.18.64 exercise five managed runs
per store including shared seek, number reuse, incompatible access,
duplication failure, inspection failure and a single close attempt on
EINTR. Injected errors test control flow only. Seven integer calls per
store check errno, displaced and shared offsets, replacement of an
already shared description, and descriptor flags.
