# Linux File transfers on wave 13

Base `543f9efcd2936a128b0bb0ad66b1ef838151e816`. ADR-059 and ADR-060 apply.
The current `linux-examples/stdlib` selection is
`7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314`.
The exact public, provided, signature, interface and implementation hashes
are in [the retry receipt](implementation-074-transfer-retry.json), under
`stdlib` and `syscalls`. The changes leave those identities and the
catalog unchanged.

| File operation | Selected implementation prefix | Evidence and limit |
|---|---|---|
| read | 90fe191633b6 | The single public rule `read_writes_prefix(dst)` covers successful reads. Body and public refinement depend on the Linux premise. |
| write | e32eed431d29 | Rule-free contract. The selected Linux body reports a positive count or WriteZero for nonempty success. |
| write_all | 2c724c22bc2c | Rule-free contract. Local source induction uses this exact writer, preserves the count on interruption and returns cumulative progress on error. Termination remains open. |
| read_exact | absent | Typed candidate only. Application fails before publication. |

In `draft/src/server/read_prefix.rs`, `derive` resolves the scoped binding,
checks its required interface and contract, then replays the wrapper and
primitive via `dependent_syscall.rs`. The new check compares the entire
reported result with the typed domain and requires Linux errno -4095 through
-1 and success 0 through min(request, 0x7ffff000). The minimum follows from
`ByteCountResult::ranges` in `syscall_contracts.rs`. The previous one-byte
probe in `write_all.rs` could not distinguish a cap of one or loss of EINTR.
Both transfer bodies now require exactly one -4 arm for Interrupted and
exclude shadowing, additional values and an Interrupted fallback.
This checks source and provider correspondence, without a runtime guard
for a kernel violating its assumptions. Portable callers receive only
the required public contract. The Linux facts stay local to the pinned
implementations.

## Remaining decision

`memory_read.rs::project` checks the exact selected reader, typed suffix
and outcome branches. `memory_read/file_progress.rs` checks scalar arithmetic
including the unchanged cursor. `foreign_loan.rs::pending` records a refused
review request. The comparisons under `write_all.rs`'s test-only
`read_exact_loop_comparison` cannot authorize a call.

For cursor p after a short read, a subsequent errno provides no success
frame. Scalar equality of p across an interruption cannot exclude a write
before p or access after the suffix is reborrowed. The minimal question
for the owner is whether a specific synchronous Linux read may borrow
only the live initialized suffix on **every** return, with no retained or
deferred access, provided the caller proves exclusive access, provenance,
extent, descriptor applicability and isolation through observation.
Leave contents within the suffix unspecified on errno. Even an affirmative
decision limited to the proposed stable ramfs descriptor and 16 KiB review
bound would require proof of those conditions at the call site. The general
File signature supplies neither restriction. No general admission,
termination, retry limit, durability or descriptor authority follows.

## Reproduction

Run from repository root with the Linux test prerequisites including
strace and Z3. Use a fresh output directory.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --manifest-path "$manifest" --features unified-conformance --lib -- file_transfer_domain exact_read_and_write_boundaries half_open_split_covers_geometry retry_must_not_use_positive_step bounded_wide_arithmetic modeled_read_exact_controls countermodels_for_bad_steps empty_reader_roster
out=$(mktemp -d)/retry
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_transfer_retry.py draft/build/server/target/debug/llmlang-server "$out"
diff -u draft/reports/implementation-074-transfer-retry.json "$out/retry.json"
```

File and SQLite clean Git restores agreed, including the five exact call
edges (two File-to-wrapper, two wrapper-to-primitive and one local writer).
Both stores rejected six mutations per transfer, six candidate loop changes,
five write_all changes, stale imports and swapped read/write implementation
pins. The fresh receipt SHA-256 was
`57dfca0d9b49cdf8d28a627acacff6bff2782af6d77426893dcdd2bdb01f2797`.
The expected diff from the historical receipt is limited to the three
descriptor fields `providers.close`, `providers.close_query` and
`providers.open_query`. No historical receipt was replaced.

Linux O0/O3 observations are unchecked. Separate read calls on a six-byte
destination reported 2, Interrupted, 2, EOF at offsets 0, 2, 2, 4.
The write_all trace with injected EINTR retried the same pointer and
four-byte extent, then returned EFBIG as Other with four bytes reported.
Without injection it stopped at two bytes. These observations cannot
establish a memory frame, eventual progress, atomicity or durability.
