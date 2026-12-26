# Finite shared C-string checks

Base `23805bba4be62768902bbbe053efc9a469fdceaa`.
[Paired evidence](implementation-074-finite-c-str.json) ·
[Previous 64-byte case](implementation-074-bounded-c-str.md)

Each independent library accepts a live initialized shared `ByteSlice`.
The checked body compares the length with one exact constant before calling
`slice::as_c_str` on that same binding. All other lengths return false.
The payload does not escape. Width one accepts only a single zero byte.
These are four supported bodies, with no language-wide size limit.

| Exact body guard | Existing public necessary condition | Native cases per store and level |
|---|---|---:|
| 1 | `reject_unless(1 <= n0 <= 64)` | 769 |
| 8 | `reject_unless(1 <= n0 <= 64)` | 2,554 |
| 16 | `reject_unless(1 <= n0 <= 64)` | 4,594 |
| 64 | `reject_unless(n0 == 64)` | 16,834 |

The range is a postcondition on true results. It adds no caller length
precondition. Neither rule exports NUL placement, an address or a loan.
The smaller implementations share a public rule. Their typed guard
constants, body identities, implementation identities and SMT queries are
distinct. This work adds no public predicate or File authority.

[Named replay](../src/library/named_function_text/bounded_c_str.rs) compares
the full signature, guard and match against a typed shape and preserves the
parameter name. [Lowering](../src/server/guarded_byte_read.rs) checks the
rule, scope and intrinsics and uses the decoded width. The
[sequence check](../src/server/sequence_proof/framing.rs) asks for a violation
of the public necessary condition or any disagreement between a first-zero
scan and the conjunction of exact length, zero-free prefix and terminal
zero. All initialized bytes range independently over 0 through 255.
The empty prefix at width one needs no byte before the terminator.

The [harness](../../tools/bootstrap/check_bounded_c_str.py) checks ordinary
apply, verify, commit, clean Git import and reverification. It compares
stored runs and bindings and independently hashes the obligations and
function identities. It checks wrong-guard, escape, changed-result,
incorrect public rule and stale build inputs. The
[Linux driver](../../tools/bootstrap/bounded_c_str.rs) exercises offset
slices, all nonzero filler values, every interior NUL position and missing
terminators. Native observations are unchecked.

Both stores produced identical reports. Each width yielded two verified
sequence checks, three persisted obligations and seven run rows after the
two verifies and commit. A cold run started one Z3 check, warm reuse
avoided that check and a separate clean Git import started one again.
No certificate or raw status replaced the fresh check. The 64-byte
evidence matched the prior file byte for byte. The smaller widths each
rejected 22 bad edits and the original rejected 17, in addition to stale
build controls. Both O0 and O3 runs observed zero allocator events during
the tested calls.

## Reproduction

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap
CARGO_PROFILE_DEV_DEBUG=0 cargo build --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --bin llmlang-server
python3 -Bu tools/bootstrap/check_bounded_c_str.py draft/build/server/target/debug/llmlang-server /tmp/new-finite --finite
cmp /tmp/new-finite/finite.json draft/reports/implementation-074-finite-c-str.json
cmp /tmp/new-finite/bounded.json draft/reports/implementation-074-bounded-c-str.json
CARGO_PROFILE_TEST_DEBUG=0 cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored bounded_c_str_rejects_changed_extent_and_nul_tests unified_source::tests scoped_path
```

## Certificate boundary at ac60e2d0

[Measured counters](implementation-074-finite-certificates.json) agree on File
and SQLite. For each guard, direct Z3 checks were 1 cold, 0 warm, 0 commit,
1 on first verification after unchecked Git import, 0 after daemon restart
with local state, and 1 with a changed environment. Changing 1 to 8 under
the same range rule also required one fresh check. The restart hit the
local verdict cache. No package solver checks were avoided. All seven
run rows per package lacked certificates and survived import unchanged
including their toolchain digests. The previous identities, obligations
and query digests above still apply.

Neither current producer issues a witness for these integer first-zero
scans with XOR. The checker test uses an actual supported valuation as
a positive control, corrupts its witness, and tries it against each scan
both unchanged and with a substituted query prefix. No CStr certificate
exists to swap. No trust rule changes.

```sh
PYTHONPATH=draft/build/server/tests:tools/bootstrap python3 -B tools/bootstrap/check_finite_certificates.py draft/build/server/target/debug/llmlang-server /tmp/new-finite-check
cargo test --offline --locked --manifest-path draft/build/server/Cargo.toml --features unified-conformance --lib -- --include-ignored bounded_c_str_certificate bounded_c_str_rejects_changed_extent
```
