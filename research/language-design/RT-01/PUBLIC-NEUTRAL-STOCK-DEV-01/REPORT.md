# RT-01 neutral-record stock dev gate: first recovered run

The prospective [neutral-record study](../PUBLIC-NEUTRAL-RECORD-ROUTE-01/REPORT.md)
had qualified the native grammar only. This recovery reruns its two
pre-existing public Balance Transfer dev releases on the approved stock
Toolchain. It does not run a generation, a held-out operation, or a
semantic-versus-text comparison. No registry criterion is promoted.

## Exact custody and scope

- Source revision: 848245533bd2979ae7fc65f5af3157510a13f7b8; exact draft
  tree 42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea.
- Exact stock executable SHA-256:
  54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a.
  This is the executable identity in both the prior
  [ordinary runtime manifest](https://github.com/aivibeflow/LLMLang/blob/fbd4f09e73ca8dc04d18932b29c1ddc4dfc75127/research/language-design/RT-01/AGENT-INCUMBENT-READBACK-01/runtime-lock.json)
  and the original neutral gate pins. A single locked rebuild reproduced
  that identity. The archive survived an actual host reset and was restored
  byte-for-byte in a fresh directory. Archive and binary were not published.
- [Dev-only projector](dev_projection.py) reads exactly two JSON
  members and then stops. The gate, native judge and independent auditor
  are unmodified copies of the former study modules; the projector
  [receipt](dev-projection-receipt.json) records their precise bytes and
  the 256 retained dev file pins. No held-out fixture values are materialized.

## Observed independent gate results

| Existing public release | Baseline / coordinated change | Body-only, contract-only | Independent qualification |
| --- | --- | --- | --- |
| Success marker | Both PARTIALLY_VERIFIED_AND_TESTED; 14 ordinary process cases and 15 native observations per build | Both refused on the same 4 frozen CASE IDs; catalog unchanged | Passed |
| Funds-refusal marker | Both PARTIALLY_VERIFIED_AND_TESTED; 14 ordinary process cases and 15 native observations per build | Both refused on the same 2 frozen CASE IDs; catalog unchanged | Refused on the additional exit expectation, for both original and changed build |

Both ordinary coordinated candidates committed in the disposable loader,
each with four scalar body/refinement checks. Exact candidate snapshots:
success marker d36490e4f43e7491a6dd1f2631f6180b4c5a21d8b3e469fdd5ecfeb9cd0bcbf2;
refusal marker 306f15cd440b03f090a9304741888dd2001ac8ab2e1e7a71bd13fff4450330a1.
Each wrong one-unit candidate was explicitly refused; none was published.
These are eight control rows and 60 process executions across the four
baseline and positive builds, not 60 independent assignment cases.

The unchanged independent audit exited nonzero. For the exact additional
refusal input, both native binaries returned process exit **1**, empty stderr,
and the expected unchanged/new stdout strings. The previously frozen native
judge and separate auditor instantiate **every** extra row with expected
exit **0**. The ordinary 14-case process contract is separately passing:
this failure comes from the independent extra expectation, which is not
one of those ordinary process cases. It is not a model outcome or grounds
for discarding that failed gate. No production fixture, endpoint, program
expectation or frozen audit was altered on this first run.

[Sanitized receipts](sanitized-native-receipts.json) include the exact
read-only audit verdicts, ordinary status, selected candidate/unchanged
catalog, per-case native outcome bytes and wire commitments. The full
wire ledger remains private. The separately runnable [projection audit](audit_published.py)
checks the sanitized result and [summary](public-audit-summary.json); it is
not a replacement for the unchanged independent audit that refused the
extra-case mismatch. That private invocation's exact original ledger
commitment is recorded without publishing the contents.

## Reproduce

Make a copy of the original frozen neutral-record study in a pristine
environment. Use the required source revision and stock binary from its
exact original runtime pins. Prepare only the Balance Transfer dev source
and pinned dependencies, then project the original frozen tooling:

```sh
python3 -B dev_projection.py "$ORIGINAL_STUDY" "$OUT/frozen-dev"
python3 -B "$OUT/frozen-dev/gate.py" --source "$DEV_SOURCE" --server "$EXACT_SERVER" --scratch "$TEMP" --output "$OUT/private-raw.jsonl"
# This unchanged audit is expected to refuse the frozen extra exit mismatch.
python3 -B "$OUT/frozen-dev/audit_gate.py" "$OUT/private-raw.jsonl"
# Privately reconstructed projections should match categorical results.
python3 -B sanitize_receipts.py --frozen-dev "$OUT/frozen-dev" --private-raw "$OUT/private-raw.jsonl"
# Independently check the already published projection.
python3 -B audit_published.py | cmp - public-audit-summary.json
```

Private raw commitments, native artifact paths and timing may differ on a fresh
run. No claim of byte-identical local run logs or runtime performance is made.
The qualifying outcome is false under the original preregistration:
six of eight independently audited controls passed, and both additional
refusal-output exit checks failed the frozen expectation. c2/c3 remain open;
no held-out or model inference ran.
