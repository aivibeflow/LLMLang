# Caller storage and the internal read loop

The [foreign provider proposal](implementation-080-linux-loan-review.md)
remains pending. This checkpoint separates the facts available from a closed
caller from those that require a provider proof.

## Closed internal call

The [shared loop parser](../src/library/canonical_ast/file_read_exact_candidate.rs)
accepts a fresh local named `suffix` for the exclusive reborrow immediately
before the call. It checks the entire loop, including the sole use and all
exits. Both spellings store the original direct form. The File variant still
fails the foreign gate.

For [MemoryReader](../src/server/memory_read.rs), initialized, exclusive,
disjoint receiver and destination arguments are entry premises. A native
caller must satisfy them. The receiver holds only scalars. With progress p
below length n, the only destination passed is [p,n). The closed reader
stores exactly at p on progress and makes no destination store on its other
returns. It has no escape path for the reborrow. Retry takes a fresh loan at
the same p. Failure credits only the established prefix. The stronger
internal frame cannot be transferred to a Linux error return where the
unreported suffix could be dirty.

The derived site hash binds the entry and frame to the implementation,
obligation, plan, reader selection, arithmetic certificate and both solver
queries. Verification and native replay require one matching verified
reader body with the same solver, exact prefix rule and no primitive
assumptions. An empty roster, duplicate body or stale receipt cannot
discharge the loop. The published MemoryReader version remains
`fcfcbf07df4bf4eaf09424575a914ceb80c2cbce65ae4b013e03c9ddbd4ebb5e`.
The dependency edge and both solver query digests are unchanged.

## Refused Linux calls

The [local comparison](../src/server/foreign_loan/local.rs) uses the
ordinary libc authoring path. It checks a whole block with one initialized
owner of at most 16384 bytes, one bounded half-open view and one terminal
call. Other arguments are scalars. No second borrow, intervening use or
premature drop fits this form.

| Provider | Source facts checked at parameter 1 |
| --- | --- |
| read | Exclusive view of a repeated U8 array, count exactly equal to view length |
| write | Shared view of a byte literal, count exactly equal to view length |
| openat | Shared view containing one UTF-8 component of 1–255 bytes excluding dot and dot-dot, its first NUL and exactly seven further initialized bytes |

The pathname comparison fixes AT_FDCWD and O_CLOEXEC. It accepts either
O_RDONLY with zero mode or O_WRONLY with O_CREAT and O_EXCL and mode
0600 in the refused diagnostic. Padding must lie inside the view. It can contain nonzero bytes.
Neither general CString values nor argv acquire this guarantee.

`CHECKED_LOCAL_STORAGE_ONLY` appears inside a failed change alongside the
pinned refused review. It creates no stored body, pointer conversion,
capability or publication. ABI provenance, actual descriptor or namespace
applicability, interference exclusion, all-return confinement and release,
and production applicability remain open. The [isolated deployment](implementation-080-linux-io-conformance.md#isolated-deployment-replay) covers only the private VM fixture.

## Replay

Use the [focused replay](implementation-080-linux-loan-review.md#focused-replay)
environment and a fresh work directory. The optional libc checkout can
reuse the exact raw package from that replay.

```sh
python3 -Bu tools/bootstrap/check_local_loans.py "$server" "$catalog" "$work/local" --libc "$checkout"
LLMLANG_FILE_CATALOG="$catalog" cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib combined_linux_read_exact_returns -- --ignored
```

Each of File and SQLite checked eight local storage diagnostics, 34 invalid
blocks and six stale imports. The MemoryReader replay exercised 3190 cases
per export at O0 and O3 on each store. Source verification passed and
native artifact status remained `unchecked`. The archived proof test
exercised 17 additional damaged or missing dependency cases at both
consumers. Native observations grant no foreign authority.
