# RT-01 explicit exit for the two ordinary dev controls

This is a separate rerun of the stock ordinary dev gate. The
[first result](../REPORT.md) and its private-ledger commitment remain
unchanged: that run failed the independent extra-refusal exit check.
The failed and corrected results are not pooled.

## Prospective correction and independent source

The [correction protocol](correction-protocol.json) was reachable at
1ae44f3849f5903e69999fb306924ad6f0ec2ee7 before this run.
The immutable [Balance Transfer specification](https://github.com/aivibeflow/LLMLang/blob/848245533bd2979ae7fc65f5af3157510a13f7b8/examples/0010-balance-transfer.md#L26-L43)
defines arguments in order and exit codes for valid transfers. The extra
success input 10, 7, 3 can debit 3 and safely credit it, so commits and
exits 0. The refusal input 2, 7, 3 precedes any overflow assessment
because 2 < 3, so refuses and exits 1. Both derivations use frozen input
arguments and the pre-existing specification, not either candidate
artifact or an observed exit. The correction leaves those input bytes
and all stdout/stderr checks intact.

The [projection](apply_correction.py) adds an explicit expected exit to
the two extra rows and replaces the one shared literal in each of the
native and independent observation judges. It verifies the exact
specification bytes and that deleting the new metadata recreates the
original dev fixtures exactly. The gate, original Toolchain, ordinary
project packages, formal proofs, edit candidates, arm and case lists,
and public contract expectations are unchanged.

The separate [regression tests](test_extra_exit_independent.py)
[accepted four explicit expected observations](explicit-exit-regression.json),
then rejected four altered exit codes (including zero on the refusal
row), four altered stdout values and four altered stderr values before
any corrected native acquisition. The modeled test data exercise the
independent checker; they are not live or ordinary Toolchain evidence.

## Corrected ordinary observations

The same eight ordinary controls ran on the exact recovered stock ELF
(54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a).
The amended independent raw audit passed every row. Its
[summary](corrected-ordinary-dev-summary.json) is separate from the
[private-ledger projections](corrected-sanitized-receipts.json) and their
[public audit](corrected-public-audit-summary.json).

| Development release | Baseline and coordinated positive | Extra native exit (both) | Body-only and contract-only |
| --- | --- | ---: | --- |
| Success marker | Each PARTIALLY_VERIFIED_AND_TESTED, 14 ordinary ProcessCases, 15 independent native observations | 0 | Each rejected on four expected CASE IDs; catalog unchanged |
| Funds-refusal marker | Each PARTIALLY_VERIFIED_AND_TESTED, 14 ordinary ProcessCases, 15 independent native observations | 1 | Each rejected on two expected CASE IDs; catalog unchanged |

Four independent verifier check rows had body/refinement verified in
each control, not a claim of comprehensive verification. Both complete
candidates committed in disposable stock catalogs; their exact result
snapshots are:

- Success: 589609d91158cfa20f242e74294bc7f3a6447fa576ee43a062a1e0c7fb4b1f54.
- Refusal: 93132c36f73d9f528d5e4745091636e7c441212b4011edb074d35b6da6381f6d.

All 60 process executions of accepted baseline or positive artifacts
matched the corresponding independent public stdout/stderr/status
checks. The four stock unit-omission refusals recorded no published
native candidate. These are four builds on the same existing project,
not 60 independent task families. The exact corrected private log
commitment is
0b157478d1aecd66b02972afd1a57d9a718749d68ea702fa9699ea5822835a9c;
the previous failed private ledger commitment is unchanged. Both raw
ledgers remain private. No executable or private custody identifier is
distributed here.

## Reproduce

First follow the [original dev-only projection](../REPORT.md#reproduce)
with the initial frozen study and exact stock Toolchain. In a separate
directory use the published correction and the same public, pinned
specification:

```sh
python3 -B apply_correction.py "$OUT/frozen-dev" "$DEV_SOURCE/examples/0010-balance-transfer.md" "$OUT/explicit-exit-dev"
python3 -B test_extra_exit_independent.py "$OUT/explicit-exit-dev" | cmp - explicit-exit-regression.json
python3 -B "$OUT/explicit-exit-dev/gate.py" --source "$DEV_SOURCE" --server "$EXACT_SERVER" --scratch "$TEMP" --output "$OUT/private-corrected.jsonl"
python3 -B "$OUT/explicit-exit-dev/audit_gate.py" "$OUT/private-corrected.jsonl" > "$OUT/corrected-audit.json"
python3 -B sanitize_corrected.py --corrected-dev "$OUT/explicit-exit-dev" --private-raw "$OUT/private-corrected.jsonl" --independent-summary "$OUT/corrected-audit.json"
python3 -B audit_corrected_public.py | cmp - corrected-public-audit-summary.json
```

Fresh exact subject revisions and private ledger digests may differ;
verify categorical proof/process results, native stdout/stderr and exit
observations, and exact authored tool pins. In particular, reproducing
the original *failure* does not count as a reproduction of the amended
pass. The two stages remain distinct.

**Boundary:** This closes only the corrected stock ordinary dev-control
gate for the two released development IDs. No model was loaded or
sampled, and no held-out input was read or run. There is no broader c2/c3
closure, semantic-versus-text result, or behavioral comparison.
