# Portable numeric forwarding across widths

Cold verification of seven isolated groups completed **74/74** on each
store with both builds. The two F32 root names each fell from 42 to 2
caller solver starts. End-to-end wall time varied substantially. The
[measurement record](implementation-080-modular-widths.json) retains
every cold proof row, obligation hash, publication, per-phase verdict
hits, direct starts, times and rejected models. The baseline was
`f856bab4dbc57793ada33d65ab3df3960ca45bc2` and the candidate was
`bc86f5f2210119d6357ede208fa8f0b82d222cef`.

## Selection and evidence

The local portable table has 58 names and 35 distinct implementations.
Twelve names across ten implementations have public result guarantees.
The [earlier F64 experiment](implementation-080-modular-sqrt.md)
covers the provider selected by both `sqrt_f64` and `sqrt`. Only the
former spelling ran there. This experiment covers the other ten names
and four inline controls. Each wrapper returns the named call on its
one unchanged argument, with the provider's provided contract as its
own promise. The driver stages the exact transitive subset from the
current plan, then adds the wrappers before the first verification.
Each alias gets a separate workspace because aliases lower to the same
semantic body.

| Group | Public relation | Verified rows | Cold direct starts per store, before → after |
|---|---|---:|---:|
| sqrt_f32 | Five guarantees | 5 | 173 → 133 |
| sqrtf | Same F32 pin | 5 | 173 → 133 |
| from_f64_f16 and to_f64_f16 | Rounding and exact widening with exceptional cases | 10 | 26 → 26 |
| Six to_bits and from_bits at 16, 32 and 64 bits | Exact representation | 30 | 78 → 78 |
| sqrt_f16 and sqrtf16, separately | Empty | 5 each | 61 → 61 each |
| from_f32_f16 and to_f32_f16 | Empty | 14 | 42 → 42 |

Both directions of F16/F64 conversion and all six bit casts already
use the selected relation with identical public and provided hashes.
Each caller takes two starts. There is no extra implication to elide.
The other 46 names across 25 implementations have empty guarantees.
The four inline controls above retain no bound result premise. In
particular, the earlier SQLite F16 timeout did not recur in these
isolated runs. The F16 caller still takes 26 checks and the historical
staged result stands.

## Exact implication

The pinned F32 provider `7082350e90` and caller `d5866b0a42` each
owe contract `3026dad953`. The edge requires `b6329f39da`.
The provider body, its public refinement, the edge refinement,
caller body and caller public refinement remain separate. Only
the caller body receives the selected triple. Its input domain,
definedness and call preconditions retain their normal checks.

For a unary F32 body with one bound triple, no exact expansions or
primitive assumptions, and multiple goals mentioning a root, the
scheduler tries the typed conjunction once. It asserts all existing
guarded public call constraints and the caller domain together with
the negation of all caller guarantees taken jointly. The application
still uses its actual operand. Only UNSAT proves the implication.
The two-second probe shares the existing deadline. SAT or uncertainty
falls through to per-rule checking and the existing inline diagnostic
path. Predicate spelling controls scheduling only.

All 41 original conjuncts remain, including 37 guarded equalities
and the exact negative, NaN payload, signed zero and positive infinity
requirements. The five public rules suffice, including the guarantee
of equality when the root is not NaN. No transfer of the provider's
body verdict or new assumption is involved.

## Timing and controls

The seven groups together used 614 → 534 cold direct starts per store.
Warm, commit and process restart each had 74 verdict hits and zero
starts per store and build. The publication hashes, obligation IDs
and cold rows agreed across all four combinations.

| Cold measurement in seconds | File before → after | SQLite before → after |
|---|---:|---:|
| sqrt_f32 caller solver | 1.8811 → 0.0802 | 1.7813 → 0.1305 |
| sqrtf caller solver | 1.9899 → 0.0654 | 1.6904 → 0.1161 |
| sqrt_f32 whole verification | 11.239 → 12.512 | 11.611 → 15.758 |
| sqrtf whole verification | 12.855 → 10.239 | 12.044 → 14.983 |
| Seven whole verifications | 32.529 → 32.122 | 31.856 → 45.415 |

The provider still started 68 checks. Its File sqrt_f32 solver time
rose from 8.291 to 11.424 seconds. Wall time includes machine contention.
A fresh simultaneous baseline/candidate repeat of sqrt_f32, swapping
CPU assignment between stores, measured 11.902 → 9.413 seconds on
File and 25.337 → 13.441 on SQLite. The caller again used 42 → 2
checks on each. The narrow finding is a reduction in caller proof
work. End-to-end speed and provider deadline headroom remain variable.

The driver rejects stale expected bindings after restart. F32 root
replacement and a direct call substituting the public hash for the
provided hash fail without a revision change. On each store the
following incorrect claims failed both the public attempt and the
inline recheck. Commit was refused. The models agree across builds.

| Case | Input bits | Incorrect result | Actual result |
|---|---|---|---|
| sqrt(4) claimed as 4 | 40800000 | 40800000 | 40000000 |
| sqrt(-value) promised as sqrt(value) at 4 | 40800000 | 40000000 | ffc00000 |
| Halfway above 1 rounds up | 3ff0020000000000 | 3c01 | 3c00 |
| Immediate successor rounds down | 3ff0020000000001 | 3c00 | 3c01 |
| Negated minimum half subnormal widens positive | 0001 | 3e70000000000000 | be70000000000000 |

The midpoint is 1 + 2⁻¹¹. The lower neighbor has even significand.
The last case widens −2⁻²⁴ exactly. Rejection models come from the
actual body, independently of the unsuccessful summarized attempt.

## Reproduction

Build the unified-conformance server with Z3 4.13.3 and the locked
release profile at opt-level 1 with 256 codegen units. From the
repository root, set SERVER to the executable and OUT to a fresh
directory. Add `--baseline` for the earlier binary. The same driver
can run both builds. The initial baseline used separately invoked
post-publication controls. The paired repeat used the final driver.

```sh
for store in file sqlite
do
  for arm in sqrt16 sqrtalias16 sqrt32 sqrtalias convert empty words
  do
    python -B tools/bootstrap/check_modular_widths.py \
      "$SERVER" "$OUT/$store-$arm" "$store" "$arm"
  done
done
```

Each process writes the per-request journals, responses, pins and
obligations. For caller timing, split the cold journal at each
`floating contract obligations` event. Align the last N groups with
the N returned checks in order. Count Z3 events and sum elapsed
nanoseconds for the caller body rows. The total across those groups
must equal the request's direct-start count. Counters for individual
solver processes, proof certificates and CI are outside this comparison.

The focused floating_native and floating_terms Rust test filters
passed 10/10 with ignored tests included. The unified coverage check
also passed. This scope excludes mixed-package replay, hardware paths
and historical libm verification.
