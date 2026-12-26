# U135 · DecimalDigits record equation replay

The [previous linked result](implementation-073-075-cstring-replay.md)
left three direct checks in standalone Linux stdlib verification. They
share one [29,058-byte query](../build/server/tests/fixtures/decimal_record.smt2)
with the typed wire key
`ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11`.
The [paired observations](implementation-073-075-decimal-replay.json)
retain the full roles, proof keys, obligation hashes, run IDs, toolchain
digests, payload digests and publication projections.

## Current premises

* The implementation of `stdlib.decimal_digits(value: U64)` is
  `afaf780cb2106715d9358958447d42490396e8ba30fa2f62e0d6a919f0e85ef8`,
  body `cb2c91b86ad110b2bc2a85660cee613173f6d06b8d5326adc9bc1683bf6a56c5`,
  signature `524be8fbc94b4c387fb52dc660ac5d5f6af1670c9e0cf32c22656b45230e11a8`.
  The three roles select rule
  `54e1f3eb2fcf62f3cb64a10ecb9c525f9021cce7ffafe0c5473f5b7b2788df11`
  and contract `7acae13825412d0d98d8332c2dd50b2339bfc4d554834df08611aeb393b0a2f7`.
* The exact copyable `stdlib.DecimalDigits` type has identity
  `8fc06fabf4059090d3ebec8103b7a8208b02b8281eae2a3047f9c0aa592c32e7`,
  implementation `48942927b2643dfce0709bc0d866ff0303151f733d19bc656d0c5ad2337f2706`
  and x86-64 Linux layout
  `ef62982a40f4dbe836c8a1787bf01d1d2351f24795cdbad26c581663b5c04258`.
  Its 20 U8 fields run from `digit_19` through `digit_00` in order at
  offsets 0 through 19. Size and stride are 20, alignment is 1.
  There is no extra state invariant, padding or cleanup premise.
* Body conformance, public refinement and the call from
  `stdlib.write_decimal` to `stdlib.decimal_digits` have distinct jobs.
  The caller passes that result to `stdlib.write_decimal_digits`.
  The public and caller pins remain part of their respective jobs.
  The supplemental equation rows do not certify the surrounding writer,
  allocation, or I/O. All normal package obligations still apply.

## Independent rule

The [checker](../src/server/state_solver/decimal.rs) uses an exact grammar
for one mathematical integer with the two U64 range premises. A 224-byte
`llmlang-u64-decimal/v1` witness contains the 64 ASCII bytes of the
role-specific key and 20 little-endian U64 divisors. Each is positive,
the last is one, and each preceding divisor equals ten times its
successor under checked arithmetic. The checker reconstructs the exact
40 definitions and entire negated conjunction, including all 38
positive-divisor goals, 116 range predicates and 20 field equalities.
It consumes the entire wire within 32,000 bytes. Every argument and
both output maps must match.

For input x in [0, 2^64 − 1] each quotient is nonnegative and at most x.
The contract's guarded truncation on absolute values therefore agrees
with integer div. The leading quotient is at most nine. For consecutive
places p = 10d, write x = pq + r with 0 ≤ r < p. Then
floor(x/d) = 10q + floor(r/d). Thus 10q fits U64 and subtracting it
leaves 0 through 9 without underflow, including d = 1 where x appears
directly. Adding 48 gives 48 through 57, so every narrowing is exact.
This proves each conjunct for arbitrary U64 inputs and rules out the
asserted negation.

The key binds the current language and registry wire digest and the
whole job. Ordinary selected history additionally binds the role,
implementation, contract, rule, signature, layout projection and live
dependencies. Replay reruns the grammar and arithmetic checks. A miss
uses the existing solver and only a verified result with a checked
witness can issue a certificate. This route has no whole-job verdict
shortcut. Other record equations retain their original handling.
Signed, nested, foreign, allocator and ownership rules are unchanged.

## Measurements per store

| HTTP MCP operation | Import | Cold verify | Warm | Commit | Restart |
| --- | ---: | ---: | ---: | ---: | ---: |
| Previous reader on published stdlib | 0 | 3 | 0 | 0 | 0 |
| Current reader on published stdlib | 0 | 0 | 0 | 0 | 0 |
| Corrupt one divisor | 0 | 1 | 0 | 0 | 0 |
| Exchange two roles on the same wire | 0 | 2 | 0 | 0 | 0 |
| Current linked framing | 0 | 0 | 0 | 0 | 0 |

Counts are direct Z3 checks. The process may still receive version
probes. Initial publication on each store used three checks of the
same wire at commit. Current standalone replay saves three checks of
one distinct formula. Combined import was already zero. The linked
cold verifier rechecked 55 certificates. The intact standalone verifier
rechecked 13, including all three equations. The two invalid archives
regenerated only the affected roles and reused the checked local rows
after restart. Both stores preserved the stdlib projection and
`PARTIALLY_VERIFIED` status.

The SQLite publication supplies the four history files. All 290 prior
runs and 59 obligations remain. Ordinary commit produced 329 runs and
62 obligations, including the three new witnesses and one additional
existing sequence witness. File produced identical equation bytes and
obligations. Per-workspace tracing wrappers have distinct fingerprints,
and both issuer values are retained. Both readers consumed the same
SQLite export in each store. Package version, function and binding
identities and all nonhistory files are unchanged.

The original linked test processes saved all observations and then
rejected the count of 19 stdlib certificates because their validator
expected 18. The corrected validator accounts for the extra sequence
witness. The paired comparison passed on both full saved traces and
the direct solver inputs without repeating the measurements.

Nine focused Rust tests passed, including independent Z3 UNSAT on
the original and SAT on ten mutants covering quotient, multiplier,
ASCII offset, expected value, adjacent fields, divisor positivity,
quotient and byte bounds, negative input and a widened U64 maximum.
The checker refused a one-bit change at every payload byte and every
strict prefix. Other controls cover missing clauses, malformed types,
altered field maps, registry changes, missing layout and providers,
and stale contract, signature, role and caller pins.

## Reproduction

Use a fresh absolute work directory W. Build the locked server with
`--features unified-conformance --bin llmlang-server` at
`e8101c60bb82e17d6e831e3ef415b5d315795550` as OLD and at this revision
as NEW. Set PRIOR to the earlier Linux framing stdlib directory.
Use the repository's pinned tools and run from its root.

```sh
T=draft/build/server/tests
export PYTHONPATH=tools/bootstrap:$T:tools
driver=$T/record_certificates_target.py
for store in file sqlite; do
  python3 -B "$driver" publish "$W" --server "$NEW" --store "$store" --source "$PRIOR"
done
deps=draft/build/server/target/debug/deps
rustc --edition=2021 "$T/fixtures/damage_decimal_certificates.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" -o "$W/damage"
archive=$(cat "$W/publish-sqlite/source")
"$W/damage" "$archive" "$W/bad" >"$W/damaged-ids"
"$W/damage" "$archive" "$W/swap" --swap >"$W/swap-ids"
for mode in previous owner damaged swap linked; do
  binary=$NEW
  src=$archive
  if test "$mode" = previous; then binary=$OLD; fi
  if test "$mode" = damaged; then src=$W/bad; fi
  if test "$mode" = swap; then src=$W/swap; fi
  for store in file sqlite; do
    python3 -B "$driver" "$mode" "$W" --server "$binary" --store "$store" --source "$src"
  done
done
python3 -B "$driver" compare "$W"
cargo test --locked --manifest-path draft/build/server/Cargo.toml --lib -- \
  state_solver::decimal:: verification_runs::tests:: --include-ignored --test-threads=1
```
