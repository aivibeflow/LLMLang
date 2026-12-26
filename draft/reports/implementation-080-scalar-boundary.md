# Linux scalar adapter replay

Base `1df22615228fa68a5a742cc356cb2323ff9d3e53`. This check uses the exact
[combined descriptor selection](implementation-080-linux-descriptors.json)
and [approved five-entry packet](implementation-080-scalar-approved.json)
under [ADR-059](../adr/059-linux-syscall-result-domains.md).
The separate five- and nine-wrapper imports remain independent selections.
No semantic body, public relation, provider pin, previous proof or receipt changed.

## Production check

`draft/src/server/native.rs` calls `errno_adapter::Plan::check_assembled`
after native assembly. The existing body comparison alone could miss swapped
same-width parameters, such as oldfd and newfd in dup3. The check now also
compares the signature of each emitted adapter against its operation,
including ordered names, widths, callable safety and checked result type.
The ten operations comprise seven descriptor adapters and the current
errno location, load and store. This is an emission check. It supplies no
additional kernel or storage premise.

| Selected syscall | Success | Possible effect | libc operand detail |
| --- | --- | --- | --- |
| dup | 0 through 2147483647 | allocate descriptor | fd as U32 |
| dup3 | 0 through 2147483647 | allocate and possibly close descriptor | old and new as U32, signed I32 flags |
| fsync | 0 | synchronize file | fd as U32 |
| ftruncate | 0 | change file size | signed I64 length |
| fchmod | 0 | change file mode | low 16 bits of U32 mode |
| close | 0 | possibly close descriptor | fd as U32 |
| lseek | signed I64 model | change file offset | signed I64 offset, whence as U32 |

The five scalar rules require the approved native Linux v6.12 x86-64 LP64
dispatch and ordinary return assumptions. The errno branch selects the active
task or fallback thread slot, stores the negated word for -4095 through -1
and returns -1. All other admitted words bypass storage. The separate seek
model forwards the entire signed word outside this interval, including
I64 minimum. The slot requires exclusive access and stable selection.
Pointer-origin checks do not discharge those premises.

## Checks

Run from the repository root with Rust, Git, Python z3-solver and strace
with injection available. Each invocation uses a fresh checkout.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- errno_adapter::tests scalar_descriptor_vectors scalar_catalog_does_not lseek_source_projects
out=$(mktemp -d)
for store in file sqlite
do
  PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_linux_descriptors.py draft/build/server/target/debug/llmlang-server "$out/$store" --store "$store"
done
```

Five focused Rust tests passed. File and SQLite each reconstructed the
semantic BodyHash and ImplHash of 14 wrappers and ten errno bodies, 14
primitive call obligations and 27 adapter obligations. Each adapter query
is tied to the selected provider and required contract. All seven descriptor
provider reports matched the wrapper replays. The five scalar correspondence
hashes changed when the effects were removed in memory. The independent
scalar model ran 65 register, result and counterexample checks per store,
stopping before the descriptor token model.

Each store refused 42 malformed errno bodies, seven swapped provider
receipts and stale imports. Linux O0 and O3 ran the ordinary success and
error cases plus 17 injected endpoints per level per store. These are
unchecked observations. Injected results exercise conversion only and
fall outside the no-interposition assumption. The libc report stays
partially verified with 20 conditional checks and 20 pointer-origin checks.

## Caller boundary and outstanding premises

The [combined stdlib selection](implementation-080-descriptor-consumers.json)
replayed 51 reached bindings. Eight were raw wrappers (stat, fstat, read,
write, close, lseek, openat and fcntl). No libc adapter or new five-entry
scalar wrapper was reached. The 20 portable stdlib rows, including two
unselected alternatives, had zero recorded call-compatibility edges.
There is no positive portable scalar consumer in this selection.
The exact Linux adapter checks establish conditional body conformity and
public refinement only. A future portable caller would need a compatible
required public contract. It cannot import the provider's platform facts.

The recorded fcntl command groups supply no arbitrary-command adapter.
Open and openat require path evidence, read and write have separate
buffer premises, and stat and fstat have separate metadata premises.
None gains a new libc contract. Managed dup still lacks fresh acquisition
from a borrowed source. Managed dup3 still lacks atomic replacement with
destination authority. Both reports retain UNSUPPORTED for these relations.
No rollback, lifetime, durability, progress or general foreign-memory
guarantee follows. The [File read_exact gate](implementation-074-file-transfer-gate.md)
remains unchanged.
