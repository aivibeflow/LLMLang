# Returning Linux File read on the current transfer selection

Base `1df22615228fa68a5a742cc356cb2323ff9d3e53`. This supersedes the
kernel question in the [earlier transfer report](implementation-074-file-transfer-gate.md).
The [paired summary](implementation-074-conditional-read-frame.json)
records exact hashes, obligations and observations. No live package,
public rule or language version changed.

## Boundary

[ADR-059](../adr/059-linux-syscall-result-domains.md) supplies a kernel
**ASSUMED** fact for synchronous Linux read. [ADR-052](../adr/052-ownership-and-memory-model.md)
retains the caller obligations. [ADR-060](../adr/060-stdlib-io-sync-files.md)
retains reported progress and prefix preservation. Public
`read_writes_prefix(dst)` still has a success frame only. No portable
caller acquires these extra Linux facts. The raw C pointer review and the
write and openat proposals are separate.

The ordinary failed edit first reconstructs the named, typed candidate
in [memory_read.rs](../src/server/memory_read.rs). It checks the closed
guard, receiver and suffix, no-update retry and owned result branches.
The site includes allocation-relative bounds for a valid Linux Rust byte
slice. The signed pointer displacement limit concerns representable
allocation geometry. Neither 16 KiB nor ramfs is required. The underlying
byte-count cap applies to a single successful return.

[The application error path](../src/server/lib.rs#L1006) attaches a
separate [returning-call check](../src/server/memory_read/file_frame.rs).
It resolves the unchanged workspace reader again, replays its stored call
obligation, wrapper and builtin, and checks the exact approved
correspondence before considering the axiom. Missing or stale evidence
cannot authorize an edit. The scalar certificate alone leaves confinement
and release unproved. Only the separate conditional result consumes the
kernel assumption. There is no stored File loop proof or reusable
`VERIFIED` verdict.

## What follows

For an arbitrary byte in the live allocation, normal return confines
writes to the lent suffix and ends foreign access. At the next observation
caller isolation rules out additional writes. If the cursor was `p`,
the history at indices below `p` survives. Positive progress extends
that history with exactly the reported bytes. On interruption the next
reborrow uses the same offset and remaining extent. EOF or terminal error
returns the existing count after release. Empty completion needs no loan.
The File receiver remains borrowed by the caller. These steps establish
partial correctness for returning calls under the listed premises.

The server ran 18 frame queries and 12 history queries. Eight violation
queries were unsatisfiable. The other 22 were satisfiable controls for
missing premises, unreported bytes and possible dirty suffixes. Separate
tests exercise omitted allocation offsets, wrong start and extent,
alias writes, retention without writes, deferred writes and an extent
above 16 KiB. No observation of unchanged memory can establish release.

**Ordinary File.read_exact remains refused.** The general signature and
current candidate representation do not attach proofs of a stable live
allocation and provenance, disjoint exclusive storage, applicable stable
synchronous descriptor and isolation through observation. A future
admission path must bind these witnesses to the typed site and transfer
them across every reborrow and exit. The comparison-only loop cannot be
installed as a production body. No new loop syntax, retry bound or
termination guarantee is implied.

There is no consecutive-stream claim. In a separate unchecked Linux
control, writing `abcdef` to a temporary file, rewinding and reading
two bytes each from the original descriptor, a duplicate and the
original yielded `ab`, `cd`, `ef`. Distinct numbers shared one open
file description. A stronger claim would require separate position
and content isolation.

## Reproduce

Run from the repository root with the existing Linux test prerequisites.

```sh
manifest=draft/build/server/Cargo.toml
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path "$manifest" --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path "$manifest" --features unified-conformance --lib -- \
  synchronous_read_caller_controls all_return_frames_require_separate_foreign_premises \
  accumulated_prefix_is_conditional unchanged_bytes_do_not_establish retry_then_eof_preserves \
  file_transfer_domain exact_read_and_write_boundaries half_open_split_covers_geometry \
  retry_must_not_use_positive_step bounded_wide_arithmetic modeled_read_exact_controls \
  countermodels_for_bad_steps empty_reader_roster
out=$(mktemp -d)/retry
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -Bu tools/bootstrap/check_transfer_retry.py draft/build/server/target/debug/llmlang-server "$out"
python3 tools/bootstrap/read_frame_summary.py "$out/retry.json" | diff -u draft/reports/implementation-074-conditional-read-frame.json -
```

All 13 focused Rust tests passed. Both stores loaded clean Git checkouts, verified the selected bodies and
obligations, committed the unchanged stdlib, restarted and reproduced
the refusal and provider evidence. The direct and locally reborrowed
forms agreed. Controls rejected stale imports, swapped read/write pins,
six loop mutations, six mutations per transfer and five writer mutations.
The two stores produced equal full receipts. The local Z3 4.13.3 frame
query was `331b39c6ee7df3b7a02ef944b8ce5d207fc718d12337ede628984960c682cf7b`.
The portable summary omits the machine-specific solver fingerprint and
enclosing digest after checking it.

Linux O0/O3 observations are unchecked. The private caller of the
selected reader saw 2, Interrupted, 2, EOF at offsets 0, 2, 2, 4.
The separately selected writer stopped on EFBIG with two bytes, or
four after the injected interruption and retry. No full release matrix
or Darwin execution was attempted.
