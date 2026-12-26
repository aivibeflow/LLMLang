# U135 · Selected bootstrap compiler frame offsets

The File and SQLite baseline starts one direct Z3 check during compiler
import. Its 1,053-byte wire has typed digest
`83d7d22cc4ed7a79967881189572066290b5b0575ccbf75b66965d9969245991`.
The first workspace verify already benefits from a local receipt.
A direct check counts a solver request, independent of version probes
or process creation. The observed baseline solver durations were 86.10 ms
on File and 85.82 ms on SQLite, including local scheduling and tracing.
These times support no estimate of an end-to-end compiler speedup.

## Selected checks

The [publication](../build/server/tests/fixtures/compiler_publication.json)
contains 35 Linux compiler functions under unchanged VersionHash
`316b7414f7158e8aa24baf338015e2122d25689f54409987a2faf3f59c1a6e8d`.
Its exact native stdlib import is
`8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918`.

* The six previous runs concern call compatibility. Two verified
  `project_helper` runs share obligation
  `a6f90d6dcbd9ceeaf0d831933fd74384a4e5325d0e8fb92f1c9a4d86f8a32562`.
  The current `append_bytes` body already replays the provider proof for
  `0564c2d5ea55615a4c6d8867550386d088423abc5ad67861c116af88efaba627`.
  Its caller refinement consumes the same local equation within this
  verification pass. The new witness does not certify either call.
* The remaining four compiler runs and both scalar stdio runs have
  status `PROVED_UNDER_ASSUMPTION`. The latter package verifies as
  `ASSUMPTIONS_RECORDED` with zero direct queries. Those paths gain no
  certificate. The [previous framing measurements](implementation-073-075-decimal-replay.md)
  already had zero direct requests on that sibling.
* The original checked layout job was verified, but the old history
  omitted its equation entirely. Its fresh supplemental obligation
  references layout implementation
  `e73407dc02d4c2c0644b34e186a58d2eac39d07c5179fe86afee709efbc6546c`,
  body `246af525d052d995242c13824ce545d272bf0146480b897f4c55a7e720d21ac8`.
  All three functions have the exact empty function contract
  `64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509`.
  The [existing adapter](../src/server/frame_layout.rs) still checks
  the named body against its typed projection, direct target, safe
  synchronous convention and ordered direct calls to `stride`
  (`37de9364406ac9ae8346eb35557242d30784be671f5a2d6ece265a380c28f0a3`)
  and `signed_read`
  (`7e78603ed7132d8b439a73660e497eab5f9fbee3197ef57f8c4bdbfd9ff812cd`).

## Exact theorem

The [independent checker](../src/server/sequence_proof/layout.rs)
accepts only the complete integer query printed there. Even the
definition bodies, assertion order and whitespace participate in the
comparison. The 578-byte `llmlang-frame-offsets/v1` payload is the
64-byte ASCII proof key and 257 little-endian 16-bit end offsets.
The key binds the exact language and registry query to the original
role, implementation, body, contract and both ordered providers.
The normal history projection also checks the selected resolution.
A local receipt between scoped import and workspace verification
contains a complete independently rechecked witness. A raw status
cannot replay this route.

For count c in [1, 256], nonnegative length L and mathematical integers
i and e, the invariant requires 0 ≤ i ≤ c, e = 4 + 5i and e ≤ L if
i > 0. These premises come from the current formula.

1. At i = 0, e = 4 works even for the empty slice.
2. If i < c then 0 ≤ i ≤ 255 and i + 1 ≤ c. The checker enumerates
   this entire domain. At each index the offset equals 4 + 5i in
   [4, 1279], the last byte is offset + 4 in [8, 1283], and last + 1
   in [9, 1284] equals the next entry. The index strictly increases.
   Each intermediate is representable in I32. Exactly when the step
   premise includes an in-range last byte, last < L implies last + 1 ≤ L
   by integer discreteness. No success premise is assumed on a failed read.
3. On exit i = c ≥ 1 gives 0 ≤ e ≤ L. The only length comparisons
   remaining are e < L and e = L. The two order classes L = e and
   L > e exhaust this half-line. Representatives e and e + 1 decide
   those comparisons for arbitrary L. The failed in-range test therefore
   coincides exactly with length equality.

This discharges the negated conjunction for every admitted input.
The proof concerns this existing induction equation alone. It adds no
loop, ownership, allocation, foreign-call or termination rule. Conditional
frame transfers, write-loop termination and full launcher correctness
remain outside this check.

## Evidence and controls

| Per store, direct solver checks | Compiler import | First verify | Warm | Commit | Restart |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous reader and publication | 1 | 0 | 0 | 0 | 0 |
| Issue on previous publication | 1 | — | — | 0 | — |
| Reimport new publication | 0 | 0 | 0 | 0 | 0 |
| One corrupted end offset | 1 | — | — | — | — |
| DecimalDigits proof in layout run | 1 | — | — | — | — |

Both invalid archives retain the same run, obligation, issuer and status.
Only the witness changes. The mismatched format is skipped before the
offset checker. Corrupted offsets reach the checker and fail. Every
fallback sends the same one wire. The published intact run
`1d3dd28bf30e39d7f8ed63b6cbba9c5a529d36fbaa81a9fb5ebde8e85cc9d220`
replays on both stores. Total savings amount to one unique check
per clean compiler import. The package stays `PARTIALLY_VERIFIED`.
No full launcher or release matrix was run.

The [paired results](implementation-073-075-frame-offsets.json) retain
the full prior run IDs, selected providers, exact counts per
operation, proof key, issuer digests and certificate digest. The
supplemental obligation is
`dead79ddb1a63dbad81a2b702972d3bc58812c52ac8be24432cb4093982faf73`.
Its typed proof key is
`b4b8193e4975fe28b9861ad1113007d1eb93349306ca38cf56111bb5cdc6a592`.
The key for the equation and the obligation hash for the particular
resolution have separate roles under [ADR 069](../adr/069-package-verification-run-history.md).

Both stores issued identical witnesses while preserving six old runs
and all 62 old obligations. The ordinary SQLite export supplies the
published history. It contains 63 obligations and ten runs. The one new
equation needs its own identity because none of the old obligations
represented it. Only its run carries proof bytes. The other three new
runs are ordinary call outcomes. Nonhistory files match byte for byte.
The two compiler history dump digests and row counts in the publication
fixture reflect this export.

Ten focused Rust tests passed. The controls use the real selected plan and package history,
including missing dependencies, swapped provider roles, changed
contracts, implementation, body, role and registry. They reject each
strict witness prefix, an extra byte, a one-bit mutation at each of
578 positions and changed or oversized syntax. Z3 returned UNSAT on
the original and SAT on 16 modified statements. The native stride
error control confirms rejection before reading in that test case.

## Reproduction

Use absolute paths for W (fresh directory), OLD and NEW (locked
`llmlang-server` binaries built with `--features unified-conformance`
on Linux x86-64 at `d9ef42b35f0d4e598da932593166128ee593e2b0` and
this revision). The exact old package is restored outside the tree.
Fresh runs may have different IDs and tracing-wrapper fingerprints.

```sh
set -eu
T=draft/build/server/tests
export PYTHONPATH=tools/bootstrap:$T:tools
driver=$T/compiler_layout_certificates_target.py
mkdir -p "$W/prior"
git archive d9ef42b35f0d4e598da932593166128ee593e2b0 draft/packages/bootstrap_rust_compiller |
  tar -xf - -C "$W/prior"
prior=$W/prior/draft/packages/bootstrap_rust_compiller
for store in file sqlite; do
  python3 -B "$driver" previous "$W" --store "$store" --binary "$OLD" --source "$prior"
  python3 -B "$driver" publish "$W" --store "$store" --binary "$NEW" --source "$prior"
done
archive=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["package_path"])' "$W/publish-sqlite/commit")
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$T/fixtures/damage_frame_certificate.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$W/damage"
"$W/damage" "$archive" draft/packages/profiles/linux-framing/stdlib "$W/bad" "$W/swap"
for store in file sqlite; do
  python3 -B "$driver" current "$W" --store "$store" --binary "$NEW" --source "$archive"
  for mode in bad swap; do
    python3 -B "$driver" "$mode" "$W" --store "$store" --binary "$NEW" --source "$W/$mode"
  done
done
python3 -B "$driver" compare "$W"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  --test-threads=1 frame_layout:: sequence_proof::layout:: verification_runs::tests::
```
