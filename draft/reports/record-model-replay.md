# Local model reuse across ordinary typed record calls

The [focused MCP test](../build/server/tests/record_model_replay.py) uses
the existing [pairs and client sources](implementation-074-typed-result-paths.md).
It restores both packages from independent Git checkouts, verifies and
commits each, then replaces the provider with a compatible implementation
of the signed increment. It checks the stale direct edge and stale import
refusals. Repinning preserves the client VersionHash and wrapper ImplHash.
The selected provider, import, body context and call obligation change.

[Exact measurements](record-model-replay.json) agree on File and SQLite.
The provider, replacement, client and wrapper identities match the original
publication. Each row counts a single request after setup. The trace
matches every direct Z3 check against the server counter. Distinct wires
count assertion blocks plus check-sat within that request. Each digest
excludes the reset, response marker and dynamic solver options. These
digests locate statements and never authorize reuse.

| Request | Direct Z3 | Distinct wires | Local model hits | Other verdict hits |
| --- | ---: | ---: | ---: | ---: |
| Cold pairs verify | 23 | 18 | 0 | 0 |
| Pairs commit | 6 | 4 | 5 | 6 |
| Client verify after pairs | 16 | 13 | 5 | 1 |
| Client commit | 6 | 4 | 5 | 5 |
| Restart with three damaged receipts | 9 | 7 | 2 | 5 |
| Warm client verify | 6 | 4 | 5 | 5 |
| Repinned client verify | 17 | 13 | 5 | 0 |
| Repinned commit or restart verify and subsequent commit, each | 6 | 4 | 5 | 5 |
| Changed environment verify | 22 | 18 | 0 | 0 |
| Changed environment commit | 6 | 4 | 5 | 5 |
| Separate step draft | 13 | 10 | 0 | 0 |
| Changed Start invariant verify | 10 | 7 | 3 | 0 |
| Changed Start commit | 6 | 4 | 5 | 2 |

All measured requests generated and replayed zero certificates and issued
zero Boogie batches. Five distinct model jobs are due each time. Count
hits by subtracting the actual named model solves and check against the
total local verdict counters. No declaration acquired a function owner.

The [fixture](../build/server/tests/fixtures/damage_record_models.rs)
truncates the Cell receipt. It also recomputes valid local integrity
digests for an equal pair violating Start's strict inequality and for
swapped left and right provenance in the Start composition. The solver
rechecks exactly those three jobs. Changing the local environment misses
all five models and all five other verdicts. A separate unpublished pair
of drafts changes Start to require exactly (-2, 7). Only Start and its
composition need new models. Cell, Finish and its composition still apply.

Six warm checks remain. The three parameterized construction occurrences
each ask whether the input assumptions are satisfiable (wire 7cc08ff4
for the original step), then check distinct left, right and root goals.
These are function construction queries. They fall outside the closed
initializer witness route. Equal wire text alone does not merge their
obligations. This checkpoint changes no verifier authority or product rows.

## Reproduction

The measurements and commands above and below describe checkpoint
`be7ee6f4328b475ae64a1a2eca021a60c84ec721`. The current fixture checks
the [request-local SAT delta](record-input-reuse.md) against that baseline.

Use the [debug server setup](static-initializer-calls.md#reproduction)
with Z3 4.13.3. Keep the Linux test trace in the temporary directory.

```sh
deps=$debug/deps
rustc --edition=2021 "$tests/fixtures/damage_record_models.rs" -L dependency="$deps" \
  --extern llmlang_spg="$(ls -t "$deps"/libllmlang_spg-*.rlib | head -1)" \
  --extern serde_json="$(ls -t "$deps"/libserde_json-*.rlib | head -1)" \
  --extern sha2="$(ls -t "$deps"/libsha2-*.rlib | head -1)" -o "$work/models"
strace -f -s 4096 -e write -o "$work/trace" python3 -B "$tests/record_model_replay.py" \
  "$debug/llmlang-server" "$work/models" >"$work/stats"
python3 -B "$tests/record_model_replay.py" --trace "$work/trace" "$work/stats" >"$work/result.json"
cmp "$work/result.json" draft/reports/record-model-replay.json
```
