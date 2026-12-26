# Current libm proof groups

The [prior selected run](implementation-080-selected-float.md) left
233 of 388 current IDs deferred (67 bodies, 80 public refinements and
86 call checks). Those were scheduling exclusions. They were not 233
solver timeouts. This exercise keeps the complete linux-core libm
publication `a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`.

## Scope and accounting

Group the selected implementations by operation and close transitively
over every outgoing compatibility edge from the actual imported graph.
Schedule each closure independently through the existing conformance
focus option. Use the original guards and exact inline lowering or an
earlier verified provider summary in that request. Never feed a group's
results to another group. The helper leaves can be checked without
proving their callers. No server, timeout or contract changes.

The [ledger](implementation-080-selected-groups.json) records exact
run IDs for additional checks on each store, the full closures, direct
summaries and pending rules. The comparison checks all 388 obligation
IDs and toolchain, the selected provider contracts, earlier summary
proofs and separate caller, body and public endpoints. It counts a
new ID once when checked on both stores. Unscheduled floating jobs
must stay UNKNOWN. Every positive workspace remains UNKNOWN overall.
These independent observations never create a combined receipt or a
committable package.

| Closure | Additional common IDs | File starts / wall s | SQLite starts / wall s |
|---|---:|---:|---:|
| Bits, signs, classifications, F16/F32 conversions and roots | 65 | 303 / 23.524 | 303 / 28.720 |
| F80 integer conversions and truncation | 19 | 92 / 12.873 | 92 / 16.139 |
| Checked F80 integer conversions | 16 | 95 / 13.587 | 95 / 13.380 |
| F32 rounding | 19 | 116 / 12.177 | 116 / 12.844 |
| F16, E4M3FN, E5M2 truncation and dependencies | 24 | 128 / 9.217 | 128 / 15.771 |
| Ceiling | 23 | 142 / 13.377 | 143 / 22.042 |
| Floor including separate completion below | 23 | 145 / 22.419 | 145 / 33.264 |
| Ties to even | 26 | 387 / 32.895 | 387 / 26.485 |
| Eight private square-root helpers | 7 | 391 / 126.959 | 388 / 134.065 |

These nine fresh verify calls per store total 1,799 direct Z3 starts
in 267.028 s File and 1,797 in 302.710 s SQLite, including incomplete
attempts. Wall times exclude import. Repeated dependencies count toward
starts. The SQLite floor group hit the verification limit on F64
`2f4ab809`. A separate request on that revision checked all 47 jobs
(142 additional starts, 15.348 s, 58 misses). Summary availability
varied on floor and ceiling. The ledger keeps distinct derivations
even when the obligation IDs match.

SQLite checked seven helpers together. On the odd-limb F80 leaf
`1b230379`, the guard with both significand bits in mask
`0x6000000000000000` set hit the time limit proving the square-root
significand. A matched fresh singleton retained the complete leaf
including that guard and passed on both stores (21 starts each,
21.519 s File and 22.272 s SQLite). Including the singleton and floor
completion gives 1,820 starts / 288.547 s File and 1,960 starts /
340.330 s SQLite, excluding cache and mutation controls.

**223 additional IDs, 378 of 388 cumulatively checked on both stores.**
The ten remaining UNKNOWN IDs are the F64 and F80 root provider
bodies (`f90f7f39`, `2dc8e188`) and their four outgoing compatibility
checks each. These dense roots and edges were deliberately deferred.
The eight helper proofs do not establish the callers' actual argument
conditions or the root result. Public refinement cannot stand in for
either body. No F80 forwarding proof was attempted. No other missing
premise or unsupported form surfaced in the selected groups.

## Controls

* Warm words verification had 80 verdict hits and zero starts on each
  store. A separate restart launch missed all 80 and started 303 checks
  again on each (30.078 / 42.017 s). The original zero-start restart
  assertion failed. The harness now records the fallback. Its cause
  remains undetermined.
* Fresh control scopes used 55 starts per store. Stale provider pins
  conflicted and wrong F80 operand type and arity failed validation
  without changing revision. Rebinding F32 sqrt to same-signature abs
  yielded 21 hits and one miss, five fresh starts and a rejected public
  guarantee. Both models gave input `0x80000001` and result `0x00000001`.
  Commit failed.
* Six offline ledger mutations were refused (toolchain, ID, missing
  run, direct provider, provided contract and promotion of an excluded
  job). Unified coverage passed. No release matrix was run.

## Reproduction

Use the locked unified-conformance release server and Z3 4.13.3 as in
the prior selected run. Use fresh output directories. Deadlines and
cache availability can vary. Run the singleton controls sequentially.

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap:tools
for arm in "" --followup --helpers --odd
do
  for store in sqlite file
  do
    python -B tools/bootstrap/check_selected_float_groups.py \
      "$SERVER" "$OUT/$store" "$store" $arm
  done
done
python -B tools/bootstrap/compare_selected_float_groups.py "$OUT" "$OUT/report.json"
```
